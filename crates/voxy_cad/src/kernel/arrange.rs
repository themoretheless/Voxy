//! Cuts all solids of an expression by each other and keeps the outer surface.

use super::boxes::{Bounds, Boxes};
use super::cross::{Meeting, clip, meet};
use super::int::Int;
use super::point::{Grid, Map, Mix, Plane, Point, Points, cross, dot, minus, turn_edge, turn_grid};
use super::triangulate::{Line, Triangulation};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::BuildHasherDefault;

/// A closed surface. Triangles are counterclockwise from the outside.
pub(crate) struct Leaf {
    pub corners: Vec<Grid>,
    pub triangles: Vec<[u32; 3]>,
    /// A number for each triangle that the result keeps.
    pub faces: Vec<u32>,
}

/// The result in grid units.
#[derive(Default)]
pub(crate) struct Cut {
    pub corners: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub faces: Vec<u32>,
}

struct Face {
    solid: u32,
    corners: [Grid; 3],
    plane: Plane,
    tag: u32,
}

#[derive(Default)]
struct Marks {
    points: Vec<u32>,
    lines: Vec<(u32, u32, Line)>,
    /// Triangles of other solids in the same plane.
    flat: Vec<u32>,
}

struct Piece {
    face: u32,
    corners: [u32; 3],
    beside: [u32; 3],
}

const NONE: u32 = u32::MAX;

/// Each meeting of two triangles is kept, so this limits the memory.
const MEETINGS: usize = 4_000_000;
const STOPPED: &str = "the work was stopped";

fn pair(a: u32, b: u32) -> u64 {
    u64::from(a.min(b)) << 32 | u64::from(a.max(b))
}

/// `keep` tells whether a place belongs to the result, from whether it is
/// inside of each solid. `stop` is asked again and again and ends the work.
pub(crate) fn evaluate(
    leaves: &[Leaf],
    keep: &dyn Fn(&[bool]) -> bool,
    stop: &dyn Fn() -> bool,
) -> Result<Cut, &'static str> {
    let mut faces = Vec::new();
    for (solid, leaf) in leaves.iter().enumerate() {
        for (triangle, tag) in leaf.triangles.iter().zip(&leaf.faces) {
            let corners = triangle.map(|i| leaf.corners[i as usize]);
            faces.push(Face {
                solid: solid as u32,
                corners,
                plane: Plane::through(corners).ok_or("a detail is too small")?,
                tag: *tag,
            });
        }
    }
    let bounds: Vec<Bounds> = faces.iter().map(|f| Bounds::around(f.corners)).collect();
    let mut points = Points::default();
    let marks = mark(&faces, &bounds, &mut points, stop)?;
    let (pieces, lines) = divide(&faces, &marks, &mut points, stop)?;
    let trees = Trees::new(leaves.len(), &faces, &bounds);
    let place = |inside: &[bool]| (!stop()).then(|| keep(inside));
    select(&faces, &marks, &points, &pieces, &lines, &trees, &place).ok_or(STOPPED)
}

fn mark(
    faces: &[Face],
    bounds: &[Bounds],
    points: &mut Points,
    stop: &dyn Fn() -> bool,
) -> Result<Vec<Marks>, &'static str> {
    let mut marks: Vec<Marks> = faces.iter().map(|_| Marks::default()).collect();
    let tree = Boxes::new(bounds, (0..faces.len() as u32).collect());
    let mut near = Vec::new();
    let mut meetings = 0;
    for (i, face) in faces.iter().enumerate() {
        near.clear();
        tree.near(&bounds[i], |j| {
            if faces[j as usize].solid > face.solid {
                near.push(j as usize);
            }
        });
        if stop() {
            return Err(STOPPED);
        }
        for &j in &near {
            let other = &faces[j];
            let meeting = meet((face.corners, &face.plane), (other.corners, &other.plane));
            meetings += usize::from(!matches!(meeting, Meeting::Apart));
            if meetings > MEETINGS {
                return Err("the shapes cut each other in too many places");
            }
            match meeting {
                Meeting::Apart => {}
                Meeting::Flat => {
                    let gap = gap(face, other);
                    if gap == Ordering::Less {
                        continue;
                    }
                    for (here, there) in [(i, j), (j, i)] {
                        let (inside, edges) = (&faces[here], &faces[there]);
                        for side in 0..3 {
                            let edge = [side, (side + 1) % 3].map(|k| edges.corners[k]);
                            let ends = clip(inside.corners, inside.plane.view(), edge);
                            let mut ends: Vec<u32> =
                                ends.into_iter().map(|end| points.add(end)).collect();
                            ends.sort_unstable();
                            ends.dedup();
                            debug_assert!(ends.len() <= 2);
                            if let [a, b] = ends[..] {
                                marks[here].lines.push((a, b, Line::Edge(edge)));
                            }
                            marks[here].points.extend(ends);
                        }
                        if gap == Ordering::Greater {
                            marks[here].flat.push(there as u32);
                        }
                    }
                }
                Meeting::Line(low, high) => {
                    let low = points.add(low);
                    let high = high.map(|high| points.add(high));
                    for (here, there) in [(i, j), (j, i)] {
                        marks[here].points.push(low);
                        if let Some(high) = high {
                            marks[here].points.push(high);
                            let line = Line::Cut(faces[there].plane);
                            marks[here].lines.push((low, high, line));
                        }
                    }
                }
            }
        }
    }
    Ok(marks)
}

/// For two triangles in one plane: `Less` if they are apart, `Equal` if they
/// only touch and `Greater` if they overlap.
fn gap(first: &Face, second: &Face) -> Ordering {
    let mut gap = Ordering::Greater;
    for (inside, other) in [(first, second), (second, first)] {
        let view = inside.plane.view();
        for i in 0..3 {
            let (a, b) = (inside.corners[i], inside.corners[(i + 1) % 3]);
            // The corner of the other triangle that is farthest inwards.
            let deepest = other.corners.map(|corner| turn_grid(view, a, b, corner));
            gap = gap.min(deepest.into_iter().max().cmp(&Some(0)));
        }
    }
    gap
}

type Pairs = HashSet<u64, BuildHasherDefault<Mix>>;

fn divide(
    faces: &[Face],
    marks: &[Marks],
    points: &mut Points,
    stop: &dyn Fn() -> bool,
) -> Result<(Vec<Piece>, Pairs), &'static str> {
    let mut pieces: Vec<Piece> = Vec::with_capacity(faces.len());
    let mut lines = Pairs::default();
    let mut grid: Map<Grid, u32> = Map::default();
    // Edges between two faces, by solid and direction.
    let mut borders: Map<(u32, u64), u32> = Map::default();
    let mut repeated = Vec::new();
    for (index, (face, marks)) in faces.iter().zip(marks).enumerate() {
        let corners = face.corners.map(|corner| {
            *grid
                .entry(corner)
                .or_insert_with(|| points.add(Point::grid(corner)))
        });
        let mut parts = Triangulation::new(face.plane, corners);
        // Neighbours in space first keeps the search for each point short.
        let mut added = marks.points.clone();
        added.sort_unstable();
        added.dedup();
        for point in added {
            if stop() {
                return Err(STOPPED);
            }
            parts.insert(points, point);
        }
        for (from, to, line) in &marks.lines {
            if stop() {
                return Err(STOPPED);
            }
            parts.draw(points, *from, *to, *line);
        }
        let first = pieces.len() as u32;
        for part in 0..parts.corners.len() {
            let corners = parts.triangle(part);
            let mut beside = parts.beside[part];
            for side in 0..3 {
                let (a, b) = (corners[(side + 1) % 3], corners[(side + 2) % 3]);
                if parts.is_line(part, side) {
                    lines.insert(pair(a, b));
                }
                if beside[side] == NONE {
                    let key = (face.solid, u64::from(a) << 32 | u64::from(b));
                    if borders.insert(key, first + part as u32).is_some() {
                        repeated.push(pair(a, b));
                    }
                } else {
                    beside[side] += first;
                }
            }
            pieces.push(Piece {
                face: index as u32,
                corners,
                beside,
            });
        }
    }
    // Where one solid touches itself, neighbours are not clear.
    lines.extend(repeated);
    for piece in &mut pieces {
        for side in 0..3 {
            if piece.beside[side] == NONE {
                let (a, b) = (piece.corners[(side + 1) % 3], piece.corners[(side + 2) % 3]);
                let key = (
                    faces[piece.face as usize].solid,
                    u64::from(b) << 32 | u64::from(a),
                );
                piece.beside[side] = borders.get(&key).copied().unwrap_or(NONE);
            }
        }
    }
    Ok((pieces, lines))
}

/// Tells whether a point is in a solid.
struct Trees<'a> {
    faces: &'a [Face],
    solids: Vec<(Bounds, Boxes)>,
}

impl<'a> Trees<'a> {
    fn new(count: usize, faces: &'a [Face], bounds: &[Bounds]) -> Self {
        let mut own: Vec<Vec<u32>> = vec![Vec::new(); count];
        for (i, face) in faces.iter().enumerate() {
            own[face.solid as usize].push(i as u32);
        }
        let solids = own
            .into_iter()
            .map(|own| {
                let around = Bounds::around(own.iter().flat_map(|i| faces[*i as usize].corners));
                (around, Boxes::new(bounds, own))
            })
            .collect();
        Self { faces, solids }
    }

    fn contains(&self, solid: usize, point: &Point) -> bool {
        let (around, tree) = &self.solids[solid];
        let near = point.near;
        if (0..3)
            .any(|i| near[i] < around.low[i] as f64 - 1.0 || near[i] > around.high[i] as f64 + 1.0)
        {
            return false;
        }
        // Another direction is needed only if a ray meets an edge exactly.
        for turn in 0..64 {
            let direction = [
                1_000_003 + 7919 * turn,
                1789 + 104_729 * turn,
                3571 - 15_485 * turn,
            ];
            let mut around = 0;
            let mut clear = true;
            tree.along(near, direction.map(|x| x as f64), |i| {
                if clear {
                    match self.passes(&self.faces[i as usize], point, direction) {
                        Some(side) => around += side,
                        None => clear = false,
                    }
                }
            });
            if clear {
                return around > 0;
            }
        }
        false
    }

    /// 1 if the ray leaves through the triangle, -1 if it enters, `None` if it
    /// meets the border.
    fn passes(&self, face: &Face, from: &Point, direction: Grid) -> Option<i32> {
        let slope = dot(face.plane.normal, direction).signum() as i32;
        if slope == 0 {
            return (face.plane.side(from) != 0).then_some(0);
        }
        let ray = direction.map(i128::from);
        let mut sides = [0; 3];
        for (i, result) in sides.iter_mut().enumerate() {
            let (a, b) = (face.corners[i], face.corners[(i + 1) % 3]);
            // The volume of the ray and both ends of the edge, seen from the point.
            let [p, q]: [[f64; 3]; 2] =
                [a, b].map(|c| std::array::from_fn(|k| c[k] as f64 - from.near[k]));
            let part = |k: usize| {
                let (l, m) = ((k + 1) % 3, (k + 2) % 3);
                direction[k] as f64 * (p[l] * q[m] - p[m] * q[l])
            };
            let near = part(0) + part(1) + part(2);
            let size = |v: [f64; 3]| v.iter().map(|x| x.abs()).sum::<f64>();
            let (p, q, d) = (size(p), size(q), size(direction.map(|x| x as f64)));
            *result = if near.abs() > d * ((p + q) * 1e-4 + p * q * 1e-14) {
                if near > 0.0 { 1 } else { -1 }
            } else {
                let turned = cross(minus(b, a), ray);
                let whole = dot(cross(a.map(i128::from), b.map(i128::from)), direction);
                ((0..3).fold(Int::from(whole) * from.scale, |sum, k| {
                    sum - Int::from(turned[k]) * from.at[k]
                }))
                .sign()
            };
        }
        if sides.contains(&1) && sides.contains(&-1) {
            return Some(0);
        }
        if sides.contains(&0) {
            return None;
        }
        // Ahead of the point if it is behind the plane in the ray's direction.
        Some(if face.plane.side(from) * slope < 0 {
            slope
        } else {
            0
        })
    }
}

fn select(
    faces: &[Face],
    marks: &[Marks],
    points: &Points,
    pieces: &[Piece],
    lines: &Pairs,
    trees: &Trees<'_>,
    keep: &dyn Fn(&[bool]) -> Option<bool>,
) -> Option<Cut> {
    let mut cut = Cut::default();
    let mut numbers: Map<u32, u32> = Map::default();
    let mut seen = vec![false; pieces.len()];
    let mut patch = Vec::new();
    let count = trees.solids.len();
    for start in 0..pieces.len() {
        if seen[start] {
            continue;
        }
        // All pieces up to the next lines are on the same side of everything.
        seen[start] = true;
        patch.clear();
        patch.push(start);
        let mut next = 0;
        while let Some(piece) = patch.get(next).map(|i| &pieces[*i]) {
            next += 1;
            for side in 0..3 {
                let beside = piece.beside[side];
                let (a, b) = (piece.corners[(side + 1) % 3], piece.corners[(side + 2) % 3]);
                if beside != NONE && !seen[beside as usize] && !lines.contains(&pair(a, b)) {
                    seen[beside as usize] = true;
                    patch.push(beside as usize);
                }
            }
        }
        let size = |piece: &Piece| {
            let [a, b, c] = piece.corners.map(|i| points.all[i as usize].near);
            let side = |p: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| p[i] - a[i]) };
            let (b, c) = (side(b), side(c));
            (0..3)
                .map(|i| (b[i] * c[(i + 1) % 3] - b[(i + 1) % 3] * c[i]).powi(2))
                .sum::<f64>()
        };
        let sample = patch
            .iter()
            .map(|i| &pieces[*i])
            .max_by(|a, b| size(a).total_cmp(&size(b)))
            .expect("a patch has a piece");
        let middle = Point::middle(sample.corners.map(|i| &points.all[i as usize]));
        let face = &faces[sample.face as usize];
        let own = face.solid as usize;
        // Whether both sides of the patch are in each solid.
        let (mut front, mut back) = (vec![false; count], vec![false; count]);
        let mut known = vec![false; count];
        (back[own], known[own]) = (true, true);
        let mut first = own;
        for other in &marks[sample.face as usize].flat {
            let other = &faces[*other as usize];
            let solid = other.solid as usize;
            let corners = other.corners;
            let view = other.plane.view();
            if !known[solid]
                && (0..3).all(|i| turn_edge(view, corners[i], corners[(i + 1) % 3], &middle) >= 0)
            {
                let axis = face.plane.axis;
                let same = (face.plane.normal[axis] > 0) == (other.plane.normal[axis] > 0);
                (front[solid], back[solid], known[solid]) = (!same, same, true);
                first = first.min(solid);
            }
        }
        if first != own {
            continue; // The same patch of that solid decides.
        }
        for solid in 0..count {
            if !known[solid] {
                front[solid] = trees.contains(solid, &middle);
                back[solid] = front[solid];
            }
        }
        let (front, back) = (keep(&front)?, keep(&back)?);
        if front == back {
            continue;
        }
        for piece in &patch {
            let piece = &pieces[*piece];
            let [a, b, c] = piece.corners.map(|corner| {
                *numbers.entry(corner).or_insert_with(|| {
                    cut.corners.push(points.all[corner as usize].near);
                    cut.corners.len() as u32 - 1
                })
            });
            cut.triangles.push(if back { [a, b, c] } else { [a, c, b] });
            cut.faces.push(faces[piece.face as usize].tag);
        }
    }
    Some(cut)
}
