//! Divides one flat triangle along given lines.

use super::point::{Grid, Map, Plane, Point, Points, turn, turn_grid};
use std::collections::VecDeque;

const NONE: u32 = u32::MAX;

/// What a line in a triangle comes from. This gives the exact point where two
/// lines cross.
#[derive(Clone, Copy, Debug)]
pub(super) enum Line {
    /// The cut by the plane of another triangle.
    Cut(Plane),
    /// An edge that lies in the plane of the triangle.
    Edge([Grid; 2]),
}

pub(super) struct Triangulation {
    plane: Plane,
    view: [usize; 2],
    /// Numbers in `Points`, and one triangle that uses each.
    points: Vec<u32>,
    home: Vec<u32>,
    known: Map<u32, u32>,
    pub corners: Vec<[u32; 3]>,
    /// The neighbour and the line across from each corner.
    pub beside: Vec<[u32; 3]>,
    line: Vec<[u32; 3]>,
    lines: Vec<Line>,
    last: u32,
}

impl Triangulation {
    pub fn new(plane: Plane, corners: [u32; 3]) -> Self {
        Self {
            view: plane.view(),
            plane,
            points: corners.to_vec(),
            home: vec![0; 3],
            known: corners.iter().copied().zip(0..).collect(),
            corners: vec![[0, 1, 2]],
            beside: vec![[NONE; 3]],
            line: vec![[NONE; 3]],
            lines: Vec::new(),
            last: 0,
        }
    }

    pub fn triangle(&self, index: usize) -> [u32; 3] {
        self.corners[index].map(|corner| self.points[corner as usize])
    }

    pub fn is_line(&self, triangle: usize, side: usize) -> bool {
        self.line[triangle][side] != NONE
    }

    fn turn(&self, all: &Points, a: u32, b: u32, c: u32) -> i32 {
        let point = |i: u32| &all.all[self.points[i as usize] as usize];
        turn(self.view, point(a), point(b), point(c))
    }

    /// The corner of the triangle that is not on this edge.
    fn off(&self, triangle: u32, edge: [u32; 2]) -> usize {
        (0..3)
            .find(|i| !edge.contains(&self.corners[triangle as usize][*i]))
            .expect("an edge has two points")
    }

    fn corner(&self, triangle: u32, point: u32) -> usize {
        self.corners[triangle as usize]
            .iter()
            .position(|p| *p == point)
            .expect("the triangle has the point")
    }

    fn set(&mut self, at: u32, corners: [u32; 3], beside: [u32; 3], line: [u32; 3]) {
        let index = at as usize;
        if index == self.corners.len() {
            self.corners.push(corners);
            self.beside.push(beside);
            self.line.push(line);
        } else {
            self.corners[index] = corners;
            self.beside[index] = beside;
            self.line[index] = line;
        }
        for corner in corners {
            self.home[corner as usize] = at;
        }
    }

    fn set_neighbour(&mut self, of: u32, edge: [u32; 2], new: u32) {
        if of != NONE {
            let side = self.off(of, edge);
            self.beside[of as usize][side] = new;
        }
    }

    /// Adds a point that is in the triangle or on its border.
    pub fn insert(&mut self, all: &Points, number: u32) -> u32 {
        if let Some(known) = self.known.get(&number) {
            return *known;
        }
        let point = self.points.len() as u32;
        self.points.push(number);
        self.home.push(0);
        self.known.insert(number, point);
        let (triangle, on) = self.find(all, point);
        match on {
            None => self.split_inside(all, triangle, point),
            Some(side) => self.split_side(all, triangle, side, point),
        }
        point
    }

    /// The triangle with the point, and the side if the point is on one.
    fn find(&mut self, all: &Points, point: u32) -> (u32, Option<usize>) {
        let sides = |this: &Self, triangle: u32| -> [i32; 3] {
            let corners = this.corners[triangle as usize];
            std::array::from_fn(|i| {
                this.turn(all, corners[(i + 1) % 3], corners[(i + 2) % 3], point)
            })
        };
        let mut triangle = self.last;
        // Where to start in each triangle varies, so that the walk cannot circle.
        for step in 0..4 * self.corners.len() + 16 {
            let side = sides(self, triangle);
            let away = (0..3)
                .map(|i| (i + step) % 3)
                .find(|i| side[*i] < 0 && self.beside[triangle as usize][*i] != NONE);
            let Some(away) = away else {
                self.last = triangle;
                return (triangle, side.iter().position(|s| *s == 0));
            };
            triangle = self.beside[triangle as usize][away];
        }
        let triangle = (0..self.corners.len() as u32)
            .find(|t| sides(self, *t).iter().all(|s| *s >= 0))
            .expect("the point is in the triangle");
        (triangle, sides(self, triangle).iter().position(|s| *s == 0))
    }

    fn split_inside(&mut self, all: &Points, triangle: u32, point: u32) {
        let index = triangle as usize;
        let ([a, b, c], beside, line) = (self.corners[index], self.beside[index], self.line[index]);
        let (second, third) = (self.corners.len() as u32, self.corners.len() as u32 + 1);
        self.set(
            triangle,
            [a, b, point],
            [second, third, beside[2]],
            [NONE, NONE, line[2]],
        );
        self.set(
            second,
            [b, c, point],
            [third, triangle, beside[0]],
            [NONE, NONE, line[0]],
        );
        self.set(
            third,
            [c, a, point],
            [triangle, second, beside[1]],
            [NONE, NONE, line[1]],
        );
        self.set_neighbour(beside[0], [b, c], second);
        self.set_neighbour(beside[1], [c, a], third);
        self.improve(
            all,
            vec![(triangle, point), (second, point), (third, point)],
        );
    }

    fn split_side(&mut self, all: &Points, triangle: u32, side: usize, point: u32) {
        let index = triangle as usize;
        let [top, a, b] = std::array::from_fn(|i| self.corners[index][(side + i) % 3]);
        let [below, by_b, by_a] = std::array::from_fn(|i| self.beside[index][(side + i) % 3]);
        let [split, line_b, line_a] = std::array::from_fn(|i| self.line[index][(side + i) % 3]);
        let (second, third) = (self.corners.len() as u32, self.corners.len() as u32 + 1);
        let (under_a, under_b) = if below == NONE {
            (NONE, NONE)
        } else {
            (below, third)
        };
        let mut check = vec![(triangle, point), (second, point)];
        // The old triangle keeps `a`, the new one gets `b`.
        self.set(
            second,
            [top, point, b],
            [under_b, by_b, triangle],
            [split, line_b, NONE],
        );
        self.set(
            triangle,
            [top, a, point],
            [under_a, second, by_a],
            [split, NONE, line_a],
        );
        self.set_neighbour(by_b, [top, b], second);
        if below != NONE {
            // The triangle below is `bottom, b, a`.
            let far = self.off(below, [a, b]);
            let bottom = self.corners[below as usize][far];
            let [to_a, to_b] = [1, 2].map(|i| self.beside[below as usize][(far + i) % 3]);
            let [line_to_a, line_to_b] = [1, 2].map(|i| self.line[below as usize][(far + i) % 3]);
            self.set(
                below,
                [bottom, point, a],
                [triangle, to_a, third],
                [split, line_to_a, NONE],
            );
            self.set(
                third,
                [bottom, b, point],
                [second, below, to_b],
                [split, NONE, line_to_b],
            );
            self.set_neighbour(to_b, [bottom, b], third);
            check.extend([(below, point), (third, point)]);
        }
        self.improve(all, check);
    }

    /// Whether the two triangles at this side form a convex shape, whose other
    /// diagonal could be used.
    fn can_flip(&self, all: &Points, triangle: u32, side: usize) -> Option<(u32, usize)> {
        let index = triangle as usize;
        let other = self.beside[index][side];
        if other == NONE || self.line[index][side] != NONE {
            return None;
        }
        let [top, a, b]: [u32; 3] = std::array::from_fn(|i| self.corners[index][(side + i) % 3]);
        let far = self.off(other, [a, b]);
        let bottom = self.corners[other as usize][far];
        (self.turn(all, top, a, bottom) > 0 && self.turn(all, top, bottom, b) > 0)
            .then_some((other, far))
    }

    /// Replaces the side by the other diagonal. `triangle` then has
    /// `top, a, bottom` and the other one `top, bottom, b`.
    fn flip(&mut self, triangle: u32, side: usize, other: u32, far: usize) {
        let (index, across) = (triangle as usize, other as usize);
        let [top, a, b]: [u32; 3] = std::array::from_fn(|i| self.corners[index][(side + i) % 3]);
        let bottom = self.corners[across][far];
        let (top_b, top_a) = (
            self.beside[index][(side + 1) % 3],
            self.beside[index][(side + 2) % 3],
        );
        let (line_b, line_a) = (
            self.line[index][(side + 1) % 3],
            self.line[index][(side + 2) % 3],
        );
        // The other triangle is `bottom, b, a`.
        let (low_a, low_b) = (
            self.beside[across][(far + 1) % 3],
            self.beside[across][(far + 2) % 3],
        );
        let (line_low_a, line_low_b) = (
            self.line[across][(far + 1) % 3],
            self.line[across][(far + 2) % 3],
        );
        self.set(
            triangle,
            [top, a, bottom],
            [low_a, other, top_a],
            [line_low_a, NONE, line_a],
        );
        self.set(
            other,
            [top, bottom, b],
            [low_b, top_b, triangle],
            [line_low_b, line_b, NONE],
        );
        self.set_neighbour(low_a, [a, bottom], triangle);
        self.set_neighbour(top_b, [top, b], other);
    }

    /// Turns long thin triangles around a new point into better ones. Speed
    /// depends on this, correctness does not.
    fn improve(&mut self, all: &Points, mut check: Vec<(u32, u32)>) {
        while let Some((triangle, point)) = check.pop() {
            let Some(side) = self.corners[triangle as usize]
                .iter()
                .position(|p| *p == point)
            else {
                continue;
            };
            let Some((other, far)) = self.can_flip(all, triangle, side) else {
                continue;
            };
            let at = |p: u32| {
                let near = all.all[self.points[p as usize] as usize].near;
                [near[self.view[0]], near[self.view[1]]]
            };
            let [a, b] = [1, 2].map(|i| at(self.corners[triangle as usize][(side + i) % 3]));
            let (top, bottom) = (at(point), at(self.corners[other as usize][far]));
            // The angles at both ends of the diagonal add up to over 180 degrees.
            let angle = |p: [f64; 2]| {
                let (pa, pb) = ([a[0] - p[0], a[1] - p[1]], [b[0] - p[0], b[1] - p[1]]);
                (pa[0] * pb[1] - pa[1] * pb[0])
                    .abs()
                    .atan2(pa[0] * pb[0] + pa[1] * pb[1])
            };
            if angle(top) + angle(bottom) > std::f64::consts::PI + 1e-6 {
                self.flip(triangle, side, other, far);
                check.extend([(triangle, point), (other, point)]);
            }
        }
    }

    /// The triangles around a point, each with the corner that is the point.
    fn around(&self, point: u32) -> Vec<(u32, usize)> {
        let start = self.home[point as usize];
        let mut fan = Vec::with_capacity(8);
        for step in [1, 2] {
            let mut triangle = start;
            loop {
                let corner = self.corner(triangle, point);
                if step == 1 || triangle != start {
                    fan.push((triangle, corner));
                }
                triangle = self.beside[triangle as usize][(corner + step) % 3];
                if triangle == start {
                    return fan;
                }
                if triangle == NONE {
                    break;
                }
            }
        }
        fan
    }

    /// Adds a line between two inserted points. Where it crosses an older line,
    /// both get a new point.
    pub fn draw(&mut self, all: &mut Points, from: u32, to: u32, line: Line) {
        let number = self.lines.len() as u32;
        self.lines.push(line);
        let (mut from, to) = (self.known[&from], self.known[&to]);
        while from != to {
            from = self.draw_part(all, from, to, number);
        }
    }

    fn draw_part(&mut self, all: &mut Points, from: u32, to: u32, number: u32) -> u32 {
        let mut start = None;
        for (triangle, corner) in self.around(from) {
            let [a, b] = [1, 2].map(|i| self.corners[triangle as usize][(corner + i) % 3]);
            let (side_a, side_b) = (self.turn(all, from, to, a), self.turn(all, from, to, b));
            // `a` or `b` can be exactly on the line, ahead or behind.
            for (point, side, other, across) in [(a, side_a, side_b, 2), (b, side_b, side_a, 1)] {
                let ahead = if across == 2 { other > 0 } else { other < 0 };
                if side == 0 && ahead {
                    self.mark(triangle, (corner + across) % 3, number);
                    return point;
                }
            }
            if side_a < 0 && side_b > 0 {
                start = Some((triangle, corner));
            }
        }
        let (mut triangle, mut side) = start.expect("the line leaves its first point");
        let mut crossed = VecDeque::new();
        let end = loop {
            let [a, b] = [1, 2].map(|i| self.corners[triangle as usize][(side + i) % 3]);
            let old = self.line[triangle as usize][side];
            if old != NONE {
                let point = self.meet(self.lines[old as usize], self.lines[number as usize]);
                let point = all.add(point);
                debug_assert!(!self.known.contains_key(&point));
                let local = self.points.len() as u32;
                self.points.push(point);
                self.home.push(0);
                self.known.insert(point, local);
                self.split_side(all, triangle, side, local);
                return from;
            }
            crossed.push_back([a, b]);
            let next = self.beside[triangle as usize][side];
            let far = self.off(next, [a, b]);
            let point = self.corners[next as usize][far];
            // `a` is right of the line and `b` left. The next triangle is `far, b, a`.
            side = match self.turn(all, from, to, point) {
                0 => break point,
                1 => (far + 1) % 3,
                _ => (far + 2) % 3,
            };
            triangle = next;
        };
        let mut changed = Vec::new();
        while let Some([a, b]) = crossed.pop_front() {
            let (triangle, side) = self.side_of(a, b).expect("the points are joined");
            let Some((other, far)) = self.can_flip(all, triangle, side) else {
                crossed.push_back([a, b]);
                continue;
            };
            self.flip(triangle, side, other, far);
            let [top, _, bottom] = self.corners[triangle as usize];
            let crosses = |p: u32| p != from && p != end && self.turn(all, from, end, p) != 0;
            if crosses(top)
                && crosses(bottom)
                && self.turn(all, from, end, top) != self.turn(all, from, end, bottom)
            {
                crossed.push_back([top, bottom]);
            } else {
                changed.push([top, bottom]);
            }
        }
        let (triangle, side) = self.side_of(from, end).expect("the points are joined");
        self.mark(triangle, side, number);
        for [a, b] in changed {
            // Another improvement may have replaced the edge.
            if let Some((triangle, side)) = self.side_of(a, b) {
                let point = self.corners[triangle as usize][side];
                self.improve(all, vec![(triangle, point)]);
            }
        }
        end
    }

    fn side_of(&self, a: u32, b: u32) -> Option<(u32, usize)> {
        self.around(a).into_iter().find_map(|(triangle, corner)| {
            let corners = self.corners[triangle as usize];
            if corners[(corner + 1) % 3] == b {
                Some((triangle, (corner + 2) % 3))
            } else {
                (corners[(corner + 2) % 3] == b).then_some((triangle, (corner + 1) % 3))
            }
        })
    }

    fn mark(&mut self, triangle: u32, side: usize, number: u32) {
        let index = triangle as usize;
        if self.line[index][side] != NONE {
            return;
        }
        self.line[index][side] = number;
        let other = self.beside[index][side];
        if other != NONE {
            let edge = [1, 2].map(|i| self.corners[index][(side + i) % 3]);
            let far = self.off(other, edge);
            self.line[other as usize][far] = number;
        }
    }

    fn meet(&self, first: Line, second: Line) -> Point {
        match (first, second) {
            (Line::Cut(a), Line::Cut(b)) => Point::on_planes([&self.plane, &a, &b]),
            (Line::Edge(edge), Line::Cut(plane)) | (Line::Cut(plane), Line::Edge(edge)) => {
                Point::on_edge(edge, edge.map(|end| plane.distance(end)))
            }
            (Line::Edge(edge), Line::Edge([a, b])) => {
                Point::on_edge(edge, edge.map(|end| turn_grid(self.view, a, b, end)))
            }
        }
    }
}

/// Triangles that fill closed outlines in the plane. Holes are outlines inside
/// of others, in any direction. The corner numbers count through all outlines.
/// `None` if outlines touch or cross.
pub(crate) fn polygon(outlines: &[Vec<[i64; 2]>]) -> Option<Vec<[u32; 3]>> {
    let mut points = Points::default();
    let far = 4 * outlines
        .iter()
        .flatten()
        .flatten()
        .map(|x| x.abs() + 1)
        .max()?;
    let around = [[-far, -far, 0], [far, -far, 0], [0, far, 0]];
    let corners = around.map(|corner| points.add(Point::grid(corner)));
    let mut triangles = Triangulation::new(Plane::through(around)?, corners);
    let rings: Vec<Vec<(u32, Grid)>> = outlines
        .iter()
        .map(|outline| {
            let ring = outline.iter().map(|[x, y]| [*x, *y, 0]);
            ring.map(|at| (points.add(Point::grid(at)), at)).collect()
        })
        .collect();
    let count = points.all.len();
    if count != 3 + rings.iter().map(Vec::len).sum::<usize>() {
        return None;
    }
    for (number, _) in rings.iter().flatten() {
        triangles.insert(&points, *number);
    }
    for ring in &rings {
        for (i, (from, a)) in ring.iter().enumerate() {
            let (to, b) = ring[(i + 1) % ring.len()];
            triangles.draw(&mut points, *from, to, Line::Edge([*a, b]));
        }
    }
    if points.all.len() != count {
        return None;
    }
    // Each line on the way in from the outside switches between full and empty.
    let mut full = vec![None; triangles.corners.len()];
    let outside = triangles.home[0];
    full[outside as usize] = Some(false);
    let mut open = vec![outside];
    while let Some(triangle) = open.pop() {
        for side in 0..3 {
            let next = triangles.beside[triangle as usize][side];
            if next != NONE && full[next as usize].is_none() {
                let same = !triangles.is_line(triangle as usize, side);
                full[next as usize] = full[triangle as usize].map(|here| here == same);
                open.push(next);
            }
        }
    }
    let inside = (0..full.len()).filter(|i| full[*i] == Some(true));
    Some(
        inside
            .map(|i| triangles.triangle(i).map(|number| number - 3))
            .collect(),
    )
}
