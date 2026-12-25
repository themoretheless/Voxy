//! A tree of boxes that finds triangles near a box or along a ray.

use super::point::Grid;

#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    pub low: Grid,
    pub high: Grid,
}

impl Bounds {
    const EMPTY: Self = Self {
        low: [i64::MAX; 3],
        high: [i64::MIN; 3],
    };

    pub fn around(points: impl IntoIterator<Item = Grid>) -> Self {
        points.into_iter().fold(Self::EMPTY, |bounds, point| {
            bounds.join(&Self {
                low: point,
                high: point,
            })
        })
    }

    fn join(&self, other: &Self) -> Self {
        Self {
            low: std::array::from_fn(|i| self.low[i].min(other.low[i])),
            high: std::array::from_fn(|i| self.high[i].max(other.high[i])),
        }
    }

    pub fn touches(&self, other: &Self) -> bool {
        (0..3).all(|i| self.low[i] <= other.high[i] && other.low[i] <= self.high[i])
    }

    /// Whether the ray may touch the box.
    fn in_way(&self, from: [f64; 3], direction: [f64; 3]) -> bool {
        let (mut start, mut end) = (0f64, f64::INFINITY);
        for i in 0..3 {
            // One grid unit more than the box covers all rounding.
            let near = (self.low[i] as f64 - 1.0 - from[i]) / direction[i];
            let far = (self.high[i] as f64 + 1.0 - from[i]) / direction[i];
            start = start.max(near.min(far));
            end = end.min(near.max(far));
        }
        start <= end
    }
}

struct Node {
    bounds: Bounds,
    /// A range of `order` in a leaf, otherwise the two next nodes.
    range: [u32; 2],
    leaf: bool,
}

pub(super) struct Boxes {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

impl Boxes {
    pub fn new(bounds: &[Bounds], items: Vec<u32>) -> Self {
        let mut boxes = Self {
            nodes: Vec::with_capacity(items.len() / 2 + 1),
            order: items,
        };
        if !boxes.order.is_empty() {
            let end = boxes.order.len();
            boxes.divide(bounds, 0, end);
        }
        boxes
    }

    fn divide(&mut self, bounds: &[Bounds], start: usize, end: usize) -> u32 {
        let items = &mut self.order[start..end];
        let all = items
            .iter()
            .fold(Bounds::EMPTY, |all, i| all.join(&bounds[*i as usize]));
        let index = self.nodes.len();
        self.nodes.push(Node {
            bounds: all,
            range: [start as u32, end as u32],
            leaf: true,
        });
        if items.len() > 4 {
            let axis = (0..3)
                .max_by_key(|i| all.high[*i] - all.low[*i])
                .unwrap_or(0);
            let half = items.len() / 2;
            items.select_nth_unstable_by_key(half, |i| {
                bounds[*i as usize].low[axis] + bounds[*i as usize].high[axis]
            });
            let first = self.divide(bounds, start, start + half);
            let second = self.divide(bounds, start + half, end);
            self.nodes[index].range = [first, second];
            self.nodes[index].leaf = false;
        }
        index as u32
    }

    fn visit(&self, enter: impl Fn(&Bounds) -> bool, mut found: impl FnMut(u32)) {
        let mut open = Vec::with_capacity(32);
        open.extend((!self.nodes.is_empty()).then_some(0u32));
        while let Some(index) = open.pop() {
            let node = &self.nodes[index as usize];
            if !enter(&node.bounds) {
                continue;
            }
            if node.leaf {
                for item in &self.order[node.range[0] as usize..node.range[1] as usize] {
                    found(*item);
                }
            } else {
                open.extend(node.range);
            }
        }
    }

    pub fn near(&self, bounds: &Bounds, found: impl FnMut(u32)) {
        self.visit(|node| node.touches(bounds), found);
    }

    pub fn along(&self, from: [f64; 3], direction: [f64; 3], found: impl FnMut(u32)) {
        self.visit(|node| node.in_way(from, direction), found);
    }
}
