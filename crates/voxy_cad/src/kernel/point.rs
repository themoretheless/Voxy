//! Exact points and planes.

use super::int::Int;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A vertex of the input, in grid units.
pub(crate) type Grid = [i64; 3];

/// How far `Point::near` may be from the point itself, in grid units, with
/// room to spare. Coordinates have up to 34 bits and `f64` has 53.
const NEAR: f64 = 1.0 / 65536.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Plane {
    pub normal: [i128; 3],
    pub offset: i128,
    /// The longest axis of the normal, and the size of the normal.
    pub axis: usize,
    pub size: f64,
}

pub(super) fn minus(a: Grid, b: Grid) -> [i128; 3] {
    std::array::from_fn(|i| i128::from(a[i]) - i128::from(b[i]))
}

pub(super) fn cross(a: [i128; 3], b: [i128; 3]) -> [i128; 3] {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

pub(super) fn dot(a: [i128; 3], b: Grid) -> i128 {
    (0..3).map(|i| a[i] * i128::from(b[i])).sum()
}

impl Plane {
    /// `None` if the corners are on one line.
    pub fn through([a, b, c]: [Grid; 3]) -> Option<Self> {
        let normal = cross(minus(b, a), minus(c, a));
        let axis = (0..3).max_by_key(|i| normal[*i].unsigned_abs())?;
        (normal[axis] != 0).then(|| Self {
            normal,
            offset: dot(normal, a),
            axis,
            size: normal.iter().map(|n| (*n as f64).abs()).sum(),
        })
    }

    /// Positive in front of the plane.
    pub fn distance(&self, point: Grid) -> i128 {
        dot(self.normal, point) - self.offset
    }

    pub fn side(&self, point: &Point) -> i32 {
        let near = (0..3)
            .map(|i| self.normal[i] as f64 * point.near[i])
            .sum::<f64>()
            - self.offset as f64;
        if near.abs() > self.size * NEAR + (self.offset as f64).abs() * 1e-14 {
            return if near > 0.0 { 1 } else { -1 };
        }
        ((0..3).fold(Int::ZERO, |sum, i| {
            sum + Int::from(self.normal[i]) * point.at[i]
        }) - Int::from(self.offset) * point.scale)
            .sign()
    }

    /// The two axes that show the plane from its front, counterclockwise.
    pub fn view(&self) -> [usize; 2] {
        let (u, v) = ((self.axis + 1) % 3, (self.axis + 2) % 3);
        if self.normal[self.axis] > 0 {
            [u, v]
        } else {
            [v, u]
        }
    }
}

/// `at / scale`, with a positive scale.
#[derive(Clone, Debug)]
pub(super) struct Point {
    pub at: [Int; 3],
    pub scale: Int,
    pub near: [f64; 3],
}

impl Point {
    pub fn new(at: [Int; 3], scale: Int) -> Self {
        let (at, scale) = if scale.sign() < 0 {
            (at.map(|x| -x), -scale)
        } else {
            (at, scale)
        };
        debug_assert!(scale.sign() > 0);
        Self {
            near: at.map(|x| x.ratio(&scale)),
            at,
            scale,
        }
    }

    pub fn grid(point: Grid) -> Self {
        Self {
            at: point.map(Int::from),
            scale: Int::from(1i64),
            near: point.map(|x| x as f64),
        }
    }

    /// Where the edge meets something from which its ends have these signed
    /// distances. The distances must have opposite signs.
    pub fn on_edge([a, b]: [Grid; 2], [from_a, from_b]: [i128; 2]) -> Self {
        let whole = Int::from(from_a - from_b);
        let part = Int::from(from_a);
        let along = minus(b, a);
        Self::new(
            std::array::from_fn(|i| Int::from(a[i]) * whole + Int::from(along[i]) * part),
            whole,
        )
    }

    pub fn on_planes(planes: [&Plane; 3]) -> Self {
        let normals = planes.map(|plane| plane.normal.map(Int::from));
        let cross = |a: [Int; 3], b: [Int; 3]| -> [Int; 3] {
            std::array::from_fn(|i| {
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                a[j] * b[k] - a[k] * b[j]
            })
        };
        let pairs: [[Int; 3]; 3] =
            std::array::from_fn(|i| cross(normals[(i + 1) % 3], normals[(i + 2) % 3]));
        let sum = |f: &dyn Fn(usize) -> Int| f(0) + f(1) + f(2);
        Self::new(
            std::array::from_fn(|axis| {
                sum(&|plane| Int::from(planes[plane].offset) * pairs[plane][axis])
            }),
            sum(&|axis| normals[0][axis] * pairs[0][axis]),
        )
    }

    pub fn middle(points: [&Self; 3]) -> Self {
        let others: [Int; 3] =
            std::array::from_fn(|i| points[(i + 1) % 3].scale * points[(i + 2) % 3].scale);
        Self::new(
            std::array::from_fn(|axis| {
                (0..3).fold(Int::ZERO, |sum, i| sum + points[i].at[axis] * others[i])
            }),
            others[0] * points[0].scale * Int::from(3i64),
        )
    }

    pub fn order(&self, other: &Self, axis: usize) -> std::cmp::Ordering {
        let near = self.near[axis] - other.near[axis];
        if near.abs() > NEAR {
            return near.total_cmp(&0.0);
        }
        (self.at[axis] * other.scale - other.at[axis] * self.scale)
            .sign()
            .cmp(&0)
    }

    fn is(&self, other: &Self) -> bool {
        (0..3).all(|axis| self.order(other, axis).is_eq())
    }
}

/// The turn from `ab` to `c` as seen along two axes: positive to the left.
pub(super) fn turn([u, v]: [usize; 2], a: &Point, b: &Point, c: &Point) -> i32 {
    let (abu, abv) = (b.near[u] - a.near[u], b.near[v] - a.near[v]);
    let (acu, acv) = (c.near[u] - a.near[u], c.near[v] - a.near[v]);
    let near = abu * acv - abv * acu;
    let spread = abu.abs() + abv.abs() + acu.abs() + acv.abs();
    if near.abs() > spread * NEAR + spread * spread * 1e-15 + NEAR {
        return if near > 0.0 { 1 } else { -1 };
    }
    let minor =
        |p: &Point, q: &Point, x: usize, y: usize| -> Int { p.at[x] * q.at[y] - p.at[y] * q.at[x] };
    (minor(a, b, u, v) * c.scale + minor(b, c, u, v) * a.scale + minor(c, a, u, v) * b.scale).sign()
}

/// The same for grid points, with the exact size.
pub(super) fn turn_grid([u, v]: [usize; 2], a: Grid, b: Grid, c: Grid) -> i128 {
    let (ab, ac) = (minus(b, a), minus(c, a));
    ab[u] * ac[v] - ab[v] * ac[u]
}

/// The turn from the edge `ab` to `c`.
pub(super) fn turn_edge([u, v]: [usize; 2], a: Grid, b: Grid, c: &Point) -> i32 {
    let edge = minus(b, a);
    let (eu, ev) = (edge[u] as f64, edge[v] as f64);
    let near = eu * (c.near[v] - a[v] as f64) - ev * (c.near[u] - a[u] as f64);
    let size = eu.abs() + ev.abs();
    let reach = (c.near[u] - a[u] as f64).abs() + (c.near[v] - a[v] as f64).abs();
    if near.abs() > size * NEAR + size * reach * 1e-15 {
        return if near > 0.0 { 1 } else { -1 };
    }
    let from = edge[u] * i128::from(a[v]) - edge[v] * i128::from(a[u]);
    (Int::from(edge[u]) * c.at[v] - Int::from(edge[v]) * c.at[u] - Int::from(from) * c.scale).sign()
}

/// Keys here are small numbers, so a multiplication mixes them well enough.
#[derive(Default)]
pub(super) struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }
    fn write_i64(&mut self, value: i64) {
        self.write_u64(value as u64);
    }
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

pub(super) type Map<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;

/// All points of a cut. Equal points have the same number however they were made.
#[derive(Default)]
pub(super) struct Points {
    pub all: Vec<Point>,
    cells: Map<[i64; 3], Vec<u32>>,
}

impl Points {
    pub fn add(&mut self, point: Point) -> u32 {
        // An equal point can be in the next cell if this one is near the border.
        let range: [[i64; 2]; 3] = point.near.map(|x| {
            [
                (x - 2.0 * NEAR).floor() as i64,
                (x + 2.0 * NEAR).floor() as i64,
            ]
        });
        for x in range[0][0]..=range[0][1] {
            for y in range[1][0]..=range[1][1] {
                for z in range[2][0]..=range[2][1] {
                    if let Some(known) = self.cells.get(&[x, y, z])
                        && let Some(same) = known.iter().find(|i| self.all[**i as usize].is(&point))
                    {
                        return *same;
                    }
                }
            }
        }
        let number = self.all.len() as u32;
        self.cells
            .entry(point.near.map(|x| x.floor() as i64))
            .or_default()
            .push(number);
        self.all.push(point);
        number
    }
}
