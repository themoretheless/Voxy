//! Solids and the operations on them.

use crate::kernel::{Leaf, evaluate};
use crate::model::Model;
use crate::profile::{Profile, sides};
use crate::{Result, error, positive, snap};
use std::f64::consts::TAU;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// The most operations inside each other, so that going through them needs no
/// more than a normal stack.
const DEPTH: u32 = 1000;
/// The most triangles of all shapes together before they are cut.
const TRIANGLES: usize = 500_000;

/// A description of a solid. Copies are cheap, since they share their parts.
#[derive(Clone, Debug)]
pub struct Solid {
    node: Arc<Node>,
    depth: u32,
    /// Shapes that are used twice count twice, as they do in the kernel.
    triangles: usize,
}

#[derive(Debug)]
enum Node {
    Shape(Shape),
    Join(Vec<Solid>),
    Common(Vec<Solid>),
    /// The first without all others.
    Cut(Vec<Solid>),
    Place(Solid, Place),
}

#[derive(Debug, Default)]
struct Shape {
    corners: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    faces: Vec<u32>,
}

/// Rows of a matrix with the shift in the last column.
#[derive(Clone, Copy, Debug)]
struct Place([[f64; 4]; 3]);

impl Place {
    const NONE: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]);

    fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        self.0
            .map(|row| row[0] * point[0] + row[1] * point[1] + row[2] * point[2] + row[3])
    }

    /// First `inner`, then `self`.
    fn after(&self, inner: &Self) -> Self {
        Self(self.0.map(|row| {
            std::array::from_fn(|column| {
                let shift = if column == 3 { row[3] } else { 0.0 };
                (0..3).map(|i| row[i] * inner.0[i][column]).sum::<f64>() + shift
            })
        }))
    }

    fn mirrors(&self) -> bool {
        let [a, b, c] = self.0;
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
            < 0.0
    }
}

/// How a place belongs to the result, over the solids of the kernel.
enum Rule {
    Leaf(usize),
    Join(Vec<Rule>),
    Common(Vec<Rule>),
    Cut(Vec<Rule>),
}

impl Rule {
    fn holds(&self, inside: &[bool]) -> bool {
        match self {
            Self::Leaf(leaf) => inside[*leaf],
            Self::Join(rules) => rules.iter().any(|rule| rule.holds(inside)),
            Self::Common(rules) => rules.iter().all(|rule| rule.holds(inside)),
            Self::Cut(rules) => {
                rules[0].holds(inside) && !rules[1..].iter().any(|rule| rule.holds(inside))
            }
        }
    }
}

impl Shape {
    fn quad(&mut self, [a, b, c, d]: [u32; 4], face: u32) {
        self.triangles.extend([[a, b, c], [a, c, d]]);
        self.faces.extend([face; 2]);
    }
}

impl Solid {
    fn new(node: Node) -> Self {
        let (depth, triangles) = match &node {
            Node::Shape(shape) => (0, shape.triangles.len()),
            Node::Join(solids) | Node::Common(solids) | Node::Cut(solids) => {
                solids.iter().fold((0, 0_usize), |(depth, sum), solid| {
                    (depth.max(solid.depth), sum.saturating_add(solid.triangles))
                })
            }
            Node::Place(solid, _) => (solid.depth, solid.triangles),
        };
        Self {
            node: Arc::new(node),
            depth: depth.saturating_add(1),
            triangles,
        }
    }

    /// Tells whether the solid is small enough to be built. Descriptions that
    /// come from a file should be checked after each step.
    ///
    /// # Errors
    /// Too many operations inside each other, or too many triangles.
    pub fn check(&self) -> Result<()> {
        if self.depth > DEPTH {
            return error(format!(
                "a solid can have at most {DEPTH} operations inside each other"
            ));
        }
        within_reach(self.triangles)
    }

    /// How much this step alone keeps in memory, in triangles or solids.
    #[must_use]
    pub fn weight(&self) -> usize {
        match &*self.node {
            Node::Shape(shape) => shape.triangles.len(),
            Node::Join(solids) | Node::Common(solids) | Node::Cut(solids) => solids.len(),
            Node::Place(..) => 1,
        }
    }

    /// A box on the ground, centred in X and Y, with rounded upright edges.
    ///
    /// # Errors
    /// The sizes must be positive and the corners must fit.
    pub fn block([x, y, z]: [f64; 3], radius: f64) -> Result<Self> {
        Self::extrude(&Profile::rectangle(x, y, radius)?, z)
    }

    /// # Errors
    /// The sizes must be positive.
    pub fn cylinder(radius: f64, height: f64) -> Result<Self> {
        Self::extrude(&Profile::circle(radius)?, height)
    }

    /// # Errors
    /// The height and at least one radius must be positive.
    pub fn cone(bottom: f64, top: f64, height: f64) -> Result<Self> {
        if bottom < 0.0 || top < 0.0 {
            return error("a radius must not be negative");
        }
        let mut outline = vec![[0.0, 0.0], [bottom, 0.0], [top, height], [0.0, height]];
        outline.dedup();
        Self::revolve(&Profile::polygon(outline)?)
    }

    /// A ball around the origin.
    ///
    /// # Errors
    /// The radius must be positive.
    pub fn sphere(radius: f64) -> Result<Self> {
        positive("a radius", radius)?;
        let count = sides(radius) / 2;
        let mut outline: Vec<[f64; 2]> = (0..=count)
            .map(|i| {
                let (sin, cos) = (TAU / 2.0 * i as f64 / count as f64).sin_cos();
                [radius * sin, -radius * cos]
            })
            .collect();
        (outline[0][0], outline[count][0]) = (0.0, 0.0);
        let numbers = vec![0; outline.len()];
        turned(&outline, &numbers, sides(radius))
    }

    /// Pulls a profile up from the ground.
    ///
    /// # Errors
    /// The height must be positive, and outlines must not touch or cross.
    pub fn extrude(profile: &Profile, height: f64) -> Result<Self> {
        positive("a height", height)?;
        let fill = profile.fill()?;
        let mut shape = Shape::default();
        let count = profile.corners();
        for z in [0.0, height] {
            let points = profile.outlines.iter().flat_map(|o| &o.points);
            shape.corners.extend(points.map(|p| [p[0], p[1], z]));
        }
        let up = count as u32;
        for [a, b, c] in &fill {
            shape.triangles.push([*a, *c, *b]);
            shape.triangles.push([a + up, b + up, c + up]);
            shape.faces.extend([0, 1]);
        }
        let (mut start, mut face) = (0, 2);
        for (outline, solid) in profile.outlines.iter().zip(profile.solid_sides(&fill)) {
            let len = outline.points.len() as u32;
            for i in 0..len {
                let (a, b) = (start + i, start + (i + 1) % len);
                let (a, b) = if solid { (a, b) } else { (b, a) };
                shape.quad([a, b, b + up, a + up], face + outline.sides[i as usize]);
            }
            start += len;
            face += outline.sides.iter().max().map_or(0, |last| last + 1);
        }
        Ok(Self::new(Node::Shape(shape)))
    }

    /// Turns a profile around Z. Its first axis is the distance from Z, its
    /// second one the height.
    ///
    /// # Errors
    /// The profile must be one outline that does not cross the axis.
    pub fn revolve(profile: &Profile) -> Result<Self> {
        let [outline] = &profile.outlines[..] else {
            return error("only a profile without holes can be turned");
        };
        profile.fill()?;
        let widest = outline.points.iter().map(|p| p[0]).fold(0.0, f64::max);
        if outline.points.iter().any(|p| p[0] < 0.0) {
            return error("a turned profile must not cross its axis");
        }
        // Start at the axis, if the outline reaches it, to leave that side out.
        let len = outline.points.len();
        let on_axis = |i: usize| outline.points[i % len][0] == 0.0;
        let sides_on_axis = (0..len).filter(|i| on_axis(*i) && on_axis(i + 1)).count();
        let points_on_axis = (0..len).filter(|i| on_axis(*i)).count();
        if points_on_axis > 0 && (sides_on_axis != 1 || points_on_axis != 2) {
            return error("a turned profile must touch its axis along one side");
        }
        let start = (0..len)
            .find(|i| on_axis(*i) && on_axis(i + 1))
            .map_or(0, |i| i + 1);
        let turned_points: Vec<_> = (0..len)
            .map(|i| outline.points[(start + i) % len])
            .collect();
        let numbers: Vec<_> = (0..len).map(|i| outline.sides[(start + i) % len]).collect();
        turned(&turned_points, &numbers, sides(widest))
    }

    /// # Errors
    /// At least one solid is needed.
    pub fn join(solids: Vec<Self>) -> Result<Self> {
        many(solids, Node::Join)
    }

    /// What all solids have in common.
    ///
    /// # Errors
    /// At least one solid is needed.
    pub fn common(solids: Vec<Self>) -> Result<Self> {
        many(solids, Node::Common)
    }

    /// Takes the other solids away.
    #[must_use]
    pub fn cut(self, others: Vec<Self>) -> Self {
        let mut all = vec![self];
        all.extend(others);
        Self::new(Node::Cut(all))
    }

    fn placed(self, place: Place) -> Self {
        Self::new(Node::Place(self, place))
    }

    #[must_use]
    pub fn moved(self, by: [f64; 3]) -> Self {
        let mut place = Place::NONE;
        for (row, by) in place.0.iter_mut().zip(by) {
            row[3] = by;
        }
        self.placed(place)
    }

    /// Turns the solid around an axis through the origin, counterclockwise when
    /// the axis points at the viewer.
    #[must_use]
    pub fn turned(self, axis: Axis, degrees: f64) -> Self {
        // Quarter turns stay exact.
        let quarter = degrees / 90.0;
        let (sin, cos) = if quarter.fract() == 0.0 {
            [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][quarter.rem_euclid(4.0) as usize % 4]
        } else {
            degrees.to_radians().sin_cos()
        };
        let u = (axis as usize + 1) % 3;
        let v = (axis as usize + 2) % 3;
        let mut place = Place::NONE;
        (place.0[u][u], place.0[u][v]) = (cos, -sin);
        (place.0[v][u], place.0[v][v]) = (sin, cos);
        self.placed(place)
    }

    /// Mirrors the solid across the plane through the origin that this axis
    /// is perpendicular to.
    #[must_use]
    pub fn mirrored(self, axis: Axis) -> Self {
        let mut place = Place::NONE;
        place.0[axis as usize][axis as usize] = -1.0;
        self.placed(place)
    }

    /// # Errors
    /// Parts must be within 32 m, and nothing may be too small to represent.
    pub fn build(&self) -> Result<Model> {
        self.build_unless(&|| false)
    }

    /// Like [`Self::build`], but gives up soon after `stop` says so.
    ///
    /// # Errors
    /// Also if it was stopped.
    pub fn build_unless(&self, stop: &dyn Fn() -> bool) -> Result<Model> {
        self.check()?;
        let mut leaves = Vec::new();
        let rule = self.collect(&Place::NONE, &mut leaves)?;
        let keep = |inside: &[bool]| rule.holds(inside);
        match evaluate(&leaves, &keep, stop) {
            Ok(cut) => Ok(Model::new(cut)),
            Err(message) => error(message),
        }
    }

    fn collect(&self, place: &Place, leaves: &mut Vec<Leaf>) -> Result<Rule> {
        let all = |solids: &[Self], leaves: &mut Vec<Leaf>| -> Result<Vec<Rule>> {
            solids.iter().map(|s| s.collect(place, leaves)).collect()
        };
        Ok(match &*self.node {
            Node::Join(solids) => Rule::Join(all(solids, leaves)?),
            Node::Common(solids) => Rule::Common(all(solids, leaves)?),
            Node::Cut(solids) => Rule::Cut(all(solids, leaves)?),
            Node::Place(solid, inner) => solid.collect(&place.after(inner), leaves)?,
            Node::Shape(shape) => {
                let corner = |point: &[f64; 3]| {
                    let [x, y, z] = place.apply(*point);
                    Ok([snap(x)?, snap(y)?, snap(z)?])
                };
                let mirrored = place.mirrors();
                let turn = |[a, b, c]: &[u32; 3]| {
                    if mirrored { [*a, *c, *b] } else { [*a, *b, *c] }
                };
                // Faces of different shapes get different numbers, and later
                // shapes have the higher ones.
                let last = leaves.last().and_then(|leaf| leaf.faces.iter().max());
                let first = last.map_or(0, |last| last + 1);
                leaves.push(Leaf {
                    corners: shape.corners.iter().map(corner).collect::<Result<_>>()?,
                    triangles: shape.triangles.iter().map(turn).collect(),
                    faces: shape.faces.iter().map(|face| face + first).collect(),
                });
                Rule::Leaf(leaves.len() - 1)
            }
        })
    }
}

fn within_reach(triangles: usize) -> Result<()> {
    if triangles > TRIANGLES {
        return error(format!("a solid can have at most {TRIANGLES} triangles"));
    }
    Ok(())
}

fn many(mut solids: Vec<Solid>, node: fn(Vec<Solid>) -> Node) -> Result<Solid> {
    match solids.len() {
        0 => error("at least one solid is needed"),
        1 => Ok(solids.remove(0)),
        _ => Ok(Solid::new(node(solids))),
    }
}

/// Turns an outline around Z. If it starts and ends on the axis, it is open there.
fn turned(outline: &[[f64; 2]], numbers: &[u32], count: usize) -> Result<Solid> {
    within_reach(outline.len().saturating_mul(2 * count))?;
    let mut shape = Shape::default();
    let mut rings = Vec::with_capacity(outline.len());
    for [radius, z] in outline {
        let start = shape.corners.len() as u32;
        let on_axis = *radius == 0.0;
        rings.push((start, on_axis));
        for i in 0..if on_axis { 1 } else { count } {
            let (sin, cos) = (TAU * i as f64 / count as f64).sin_cos();
            shape.corners.push([radius * cos, radius * sin, *z]);
        }
    }
    let closed = !rings[0].1;
    for i in 0..outline.len() - usize::from(!closed) {
        let ((low, low_point), (high, high_point)) = (rings[i], rings[(i + 1) % rings.len()]);
        for step in 0..count as u32 {
            let next = (step + 1) % count as u32;
            let (a, b) = (low + step, low + next);
            let (c, d) = (high + next, high + step);
            match (low_point, high_point) {
                (true, true) => return error("a turned profile lies on its axis"),
                (true, false) => shape.triangles.push([low, c, d]),
                (false, true) => shape.triangles.push([a, b, high]),
                (false, false) => {
                    shape.quad([a, b, c, d], numbers[i]);
                    continue;
                }
            }
            shape.faces.push(numbers[i]);
        }
    }
    Ok(Solid::new(Node::Shape(shape)))
}
