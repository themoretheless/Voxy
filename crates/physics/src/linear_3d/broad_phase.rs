//! Sweep on the axis of greatest separation. Static triangles never form
//! pairs with one another. Canonical part order fixes contact tie breaking.
use super::*;

const MAX_PAIRS: usize = 262_144;

#[derive(Clone, Copy)]
struct Span {
    index: usize,
    owner: usize,
    lo: V,
    hi: V,
}

impl Span {
    fn new(index: usize, owner: usize, a: V, b: V, half: V) -> Result<Self, Error> {
        let mut lo = [0.; 3];
        let mut hi = [0.; 3];
        for i in 0..3 {
            let margin = 64. * f64::EPSILON * (a[i].abs().max(b[i].abs()) + half[i]);
            lo[i] = a[i].min(b[i]) - half[i] - margin;
            hi[i] = a[i].max(b[i]) + half[i] + margin;
        }
        if !finite3(lo) || !finite3(hi) {
            return Err(Error::Overflow);
        }
        Ok(Self {
            index,
            owner,
            lo,
            hi,
        })
    }

    fn overlaps(self, other: Self) -> bool {
        self.owner != other.owner
            && (0..3).all(|i| self.lo[i] <= other.hi[i] && self.hi[i] >= other.lo[i])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Pair(pub(super) usize, pub(super) usize);

#[derive(Default)]
pub(super) struct Candidates {
    spans: Vec<Span>,
    mobile: Vec<Span>,
    fixed: Vec<Span>,
    pub(super) pairs: Vec<Pair>,
}

impl Candidates {
    // Any pair touching at either endpoint is also a swept candidate.
    // Recheck only these pairs, keeping their stable solver order.
    pub(super) fn endpoint(&mut self, world: &World<'_>) -> Result<(), Error> {
        self.spans.clear();
        self.bounds(world, 0.)?;
        self.pairs
            .retain(|p| self.spans[p.0].overlaps(self.spans[p.1]));
        Ok(())
    }

    pub(super) fn rebuild(&mut self, world: &World<'_>, dt: f64) -> Result<(), Error> {
        self.spans.clear();
        self.pairs.clear();
        self.fixed.clear();
        self.mobile.clear();
        self.bounds(world, dt)?;
        if self.spans.len() < 2 {
            return Ok(());
        }
        // The typed part array already has canonical order. For small
        // worlds the direct pass avoids sorting and active-list storage.
        if self.spans.len() <= 24 {
            for i in 0..world.dynamic {
                for other in &self.spans[i + 1..] {
                    if self.spans[i].overlaps(*other) {
                        self.pairs.push(Pair(i, other.index));
                    }
                }
            }
            return Ok(());
        }
        let axis = self.axis();
        self.spans.sort_unstable_by(|a, b| {
            a.lo[axis]
                .total_cmp(&b.lo[axis])
                .then(a.index.cmp(&b.index))
        });
        for &span in &self.spans {
            Self::visit(span, axis, &mut self.mobile, &mut self.pairs)?;
            if span.owner == 0 {
                self.fixed.push(span);
            } else {
                Self::visit(span, axis, &mut self.fixed, &mut self.pairs)?;
                self.mobile.push(span);
            }
        }
        self.pairs.sort_unstable();
        Ok(())
    }

    fn bounds(&mut self, world: &World<'_>, dt: f64) -> Result<(), Error> {
        for (i, part) in world.parts.iter().enumerate() {
            let m = world.motions[part.owner];
            let start = add(m.center, part.offset);
            let end = if dt == 0. || part.owner == 0 {
                start
            } else {
                add(
                    std::array::from_fn(|k| m.velocity[k].mul_add(dt, m.center[k])),
                    part.offset,
                )
            };
            self.spans
                .push(Span::new(i, part.owner, start, end, part.shape.envelope())?);
        }
        for (i, t) in world.triangles.iter().enumerate() {
            let lo = std::array::from_fn(|k| t.a[k].min(t.b[k]).min(t.c[k]));
            let hi = std::array::from_fn(|k| t.a[k].max(t.b[k]).max(t.c[k]));
            self.spans
                .push(Span::new(world.parts.len() + i, 0, lo, hi, [0.; 3])?);
        }
        Ok(())
    }

    fn visit(
        span: Span,
        axis: usize,
        active: &mut Vec<Span>,
        pairs: &mut Vec<Pair>,
    ) -> Result<(), Error> {
        active.retain(|other| other.hi[axis] >= span.lo[axis]);
        for other in active {
            if span.overlaps(*other) {
                if pairs.len() == MAX_PAIRS {
                    return Err(Error::ContactLimit);
                }
                pairs.push(Pair(
                    span.index.min(other.index),
                    span.index.max(other.index),
                ));
            }
        }
        Ok(())
    }

    fn axis(&self) -> usize {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut width = [0.; 3];
        for s in &self.spans {
            for i in 0..3 {
                lo[i] = lo[i].min(s.lo[i]);
                hi[i] = hi[i].max(s.hi[i]);
                width[i] += s.hi[i] - s.lo[i];
            }
        }
        let score = |i: usize| (hi[i] - lo[i]) / width[i].max(f64::MIN_POSITIVE);
        (0..3)
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or(0)
    }
}
