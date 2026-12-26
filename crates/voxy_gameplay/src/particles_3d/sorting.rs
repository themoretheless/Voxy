//! Shared painter's-order sorting for 3D particle quads.
//!
//! The editor, native player and browser player each build one global list of
//! visible particle quads per frame. This module is the single source of that
//! ordering so all three hosts interpret [`ParticleRenderer3D::sort_mode`],
//! [`ParticleRenderer3D::sorting_fudge`] and the live particle index
//! identically.
//!
//! Painter order runs from the first painted quad (bottom / back) to the last
//! painted quad (top / front). Every visible particle contributes one
//! [`ParticleSortItem`]:
//!
//! * [`ParticleSortMode3D::ByDistance`] (default, legacy): descending
//!   `ndc.z + sorting_fudge`; larger depth is farther and is painted first.
//!   A positive fudge pushes the particle farther back (painted earlier), a
//!   negative fudge pulls it closer (painted later) — Unity's
//!   `sortingFudge` direction.
//! * [`ParticleSortMode3D::None`]: stable emission/live-particle order, i.e.
//!   ascending particle index (no reorder).
//! * [`ParticleSortMode3D::OldestInFront`]: age ascending, so the oldest
//!   particles are painted last / on top.
//! * [`ParticleSortMode3D::YoungestInFront`]: age descending, so the youngest
//!   particles are painted last / on top.
//!
//! Ties are always broken by ascending live-particle index (emission order).
//! `sorting_fudge` only biases the depth key; the age/emission modes ignore
//! it because depth does not take part in their ordering.
//!
//! A frame may mix renderers (and therefore sort modes) per emitter. The
//! global list is grouped by sort mode in the declaration order
//! `by_distance`, `none`, `oldest_in_front`, `youngest_in_front`; inside a
//! group that mode's ordering (then the index tie-break) applies. Grouping
//! avoids comparing incommensurate depth, age and index scales and makes the
//! mixed-mode result deterministic. With every emitter on the default
//! `by_distance` mode this is exactly the legacy far-to-near order.

use std::cmp::Ordering;

use super::{ParticleRenderer3D, ParticleSortMode3D};

/// One visible particle's painter-order inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleSortItem {
    /// Live particle index in emission order. Final deterministic tie-break.
    pub index: usize,
    /// Clip-space `ndc.z` from the shared render geometry (larger = farther).
    pub depth: f32,
    /// Live particle age in seconds (`Particle3D::age`).
    pub age: f32,
    /// Sort mode resolved from the particle's emitter renderer.
    pub sort_mode: ParticleSortMode3D,
    /// Depth bias resolved from the particle's emitter renderer.
    pub sorting_fudge: f32,
}

impl ParticleSortItem {
    /// Builds the sort item for live particle `index` with the given projected
    /// `depth`, `age` and same-owner [`ParticleRenderer3D`].
    #[must_use]
    pub fn new(index: usize, depth: f32, age: f32, renderer: ParticleRenderer3D) -> Self {
        Self {
            index,
            depth,
            age,
            sort_mode: renderer.sort_mode,
            sorting_fudge: renderer.sorting_fudge,
        }
    }

    /// A legacy `by_distance` item with no fudge (`index` is the caller's
    /// stable traversal counter), used for quads that have no particle
    /// renderer of their own.
    #[must_use]
    pub fn by_distance(index: usize, depth: f32) -> Self {
        Self::new(index, depth, 0.0, ParticleRenderer3D::default())
    }

    /// `by_distance` effective depth. When the fudge is zero the raw depth is
    /// returned unchanged so the legacy `total_cmp` ordering (including the
    /// `-0.0` / `0.0` distinction) stays bit-identical.
    fn effective_depth(self) -> f32 {
        if self.sorting_fudge == 0.0 {
            self.depth
        } else {
            self.depth + self.sorting_fudge
        }
    }

    /// Mixed-mode precedence: the declaration order of [`ParticleSortMode3D`].
    fn mode_rank(self) -> u8 {
        match self.sort_mode {
            ParticleSortMode3D::ByDistance => 0,
            ParticleSortMode3D::None => 1,
            ParticleSortMode3D::OldestInFront => 2,
            ParticleSortMode3D::YoungestInFront => 3,
        }
    }

    /// Total painter order (bottom/back first). Mirrors the documentation on
    /// this module; every branch is a total order over its key, so the
    /// comparator is transitive even with NaN or non-finite inputs.
    fn compare(self, other: Self) -> Ordering {
        let rank = self.mode_rank().cmp(&other.mode_rank());
        if rank != Ordering::Equal {
            return rank;
        }
        let primary = match self.sort_mode {
            // Legacy far-to-near: larger effective depth is painted first.
            ParticleSortMode3D::ByDistance => {
                other.effective_depth().total_cmp(&self.effective_depth())
            }
            // Stable emission order: only the index tie-break below applies.
            ParticleSortMode3D::None => Ordering::Equal,
            // Oldest painted last: age ascending.
            ParticleSortMode3D::OldestInFront => self.age.total_cmp(&other.age),
            // Youngest painted last: age descending.
            ParticleSortMode3D::YoungestInFront => other.age.total_cmp(&self.age),
        };
        if primary != Ordering::Equal {
            return primary;
        }
        self.index.cmp(&other.index)
    }
}

/// Sorts `items` into painter order (first painted / bottom to last painted /
/// top) using each item's own [`ParticleSortItem`] (its emitter's sort mode
/// and sorting fudge) and the particle index as the deterministic tie-break.
///
/// The order is a total order, so the result does not depend on the input
/// order or on the sort implementation: mixed renderers are sorted globally
/// with their per-particle settings. A frame of default `by_distance` items is
/// ordered exactly like the legacy stable descending-depth sort.
pub fn sort_particles<T>(items: &mut [T], mut sort_item: impl FnMut(&T) -> ParticleSortItem) {
    items.sort_by(|left, right| sort_item(left).compare(sort_item(right)));
}

/// Sorts bare [`ParticleSortItem`]s in place into painter order (bottom to
/// top). Convenience for callers that need only the ordering key.
pub fn sort_particle_items(items: &mut [ParticleSortItem]) {
    items.sort_by(|left, right| left.compare(*right));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ParticleSortMode3D::{ByDistance, None as NoSort, OldestInFront, YoungestInFront};

    fn item(index: usize, depth: f32, age: f32, mode: ParticleSortMode3D) -> ParticleSortItem {
        ParticleSortItem {
            index,
            depth,
            age,
            sort_mode: mode,
            sorting_fudge: 0.0,
        }
    }

    fn order(mut items: Vec<ParticleSortItem>) -> Vec<usize> {
        sort_particle_items(&mut items);
        items.into_iter().map(|item| item.index).collect()
    }

    #[test]
    fn by_distance_is_legacy_far_to_near_with_index_ties() {
        // Larger ndc.z is farther and painted first; equal depths keep index order.
        let items = vec![
            item(0, 0.2, 0.0, ByDistance),
            item(1, 0.8, 0.0, ByDistance),
            item(2, 0.5, 0.0, ByDistance),
            item(3, 0.8, 0.0, ByDistance),
        ];
        assert_eq!(order(items), vec![1, 3, 2, 0]);
    }

    #[test]
    fn by_distance_matches_the_legacy_stable_depth_sort() {
        // Includes -0.0/0.0 so the raw-depth path must not normalize the sign.
        let depths = [0.5_f32, -0.0, 0.0, 0.25, 0.5, -0.0, 0.75, 0.5];
        let items = depths
            .iter()
            .enumerate()
            .map(|(index, depth)| item(index, *depth, 0.0, ByDistance))
            .collect::<Vec<_>>();
        let mut newly_sorted = items.clone();
        sort_particle_items(&mut newly_sorted);
        let mut legacy = items.clone();
        legacy.sort_by(|left, right| right.depth.total_cmp(&left.depth));
        assert_eq!(newly_sorted, legacy);
        assert_eq!(
            newly_sorted
                .iter()
                .map(|item| item.index)
                .collect::<Vec<_>>(),
            vec![6, 0, 4, 7, 3, 2, 1, 5]
        );
    }

    #[test]
    fn sorting_fudge_biases_the_by_distance_key_both_ways() {
        let mut positive = vec![
            {
                let mut item = item(0, 0.4, 0.0, ByDistance);
                item.sorting_fudge = 1000.0;
                item
            },
            item(1, 0.5, 0.0, ByDistance),
        ];
        // Positive fudge pushes item 0 farther back: painted before the nearer
        // raw depth even though its unfudged depth was smaller.
        sort_particle_items(&mut positive);
        assert_eq!(
            positive.iter().map(|item| item.index).collect::<Vec<_>>(),
            vec![0, 1]
        );

        let mut negative = vec![
            {
                let mut item = item(0, 0.8, 0.0, ByDistance);
                item.sorting_fudge = -1000.0;
                item
            },
            item(1, 0.2, 0.0, ByDistance),
        ];
        // Negative fudge pulls item 0 closer: painted after the farther item.
        sort_particle_items(&mut negative);
        assert_eq!(
            negative.iter().map(|item| item.index).collect::<Vec<_>>(),
            vec![1, 0]
        );

        // Fudge is measured in ndc.z units and can make two different raw
        // depths tie; the index then decides deterministically.
        let mut tied = vec![item(0, 0.6, 0.0, ByDistance), {
            let mut item = item(1, 0.4, 0.0, ByDistance);
            item.sorting_fudge = 0.2;
            item
        }];
        sort_particle_items(&mut tied);
        assert_eq!(
            tied.iter().map(|item| item.index).collect::<Vec<_>>(),
            vec![0, 1]
        );
        tied.reverse();
        sort_particle_items(&mut tied);
        assert_eq!(
            tied.iter().map(|item| item.index).collect::<Vec<_>>(),
            vec![0, 1]
        );
    }

    #[test]
    fn fudge_has_no_effect_on_age_or_emission_order_modes() {
        let base = vec![
            item(0, 0.1, 0.9, OldestInFront),
            item(1, 0.9, 0.1, OldestInFront),
            item(2, 0.5, 0.5, OldestInFront),
        ];
        assert_eq!(order(base.clone()), vec![1, 2, 0]);
        for fudge in [-1000.0_f32, -1.0, 1.0, 1000.0] {
            let fudged = base
                .iter()
                .map(|item| ParticleSortItem {
                    sorting_fudge: fudge,
                    ..*item
                })
                .collect::<Vec<_>>();
            assert_eq!(order(fudged), vec![1, 2, 0], "fudge {fudge}");
        }
        let none = [
            item(0, 0.1, 0.9, NoSort),
            item(1, 0.9, 0.1, NoSort),
            item(2, 0.5, 0.5, NoSort),
        ];
        for fudge in [-1000.0_f32, 1000.0] {
            let fudged = none
                .iter()
                .map(|item| ParticleSortItem {
                    sorting_fudge: fudge,
                    ..*item
                })
                .collect::<Vec<_>>();
            assert_eq!(order(fudged), vec![0, 1, 2], "fudge {fudge}");
        }
    }

    #[test]
    fn none_preserves_emission_order_whatever_the_depth_and_age() {
        let items = vec![
            item(0, 0.1, 0.9, NoSort),
            item(1, 0.9, 0.1, NoSort),
            item(2, 0.5, 0.5, NoSort),
        ];
        assert_eq!(order(items.clone()), vec![0, 1, 2]);
        let mut reversed = items;
        reversed.reverse();
        // Even a reversed input is normalized back to emission (index) order.
        assert_eq!(order(reversed), vec![0, 1, 2]);
    }

    #[test]
    fn oldest_in_front_paints_the_oldest_last_with_index_ties() {
        let items = vec![
            item(0, 0.1, 0.9, OldestInFront),
            item(1, 0.9, 0.1, OldestInFront),
            item(2, 0.5, 0.5, OldestInFront),
        ];
        // Youngest (0.1 s) first, then 0.5 s, oldest (0.9 s) painted last/top.
        assert_eq!(order(items), vec![1, 2, 0]);
        let ties = vec![
            item(0, 0.1, 0.2, OldestInFront),
            item(1, 0.9, 0.2, OldestInFront),
            item(2, 0.5, 0.1, OldestInFront),
        ];
        assert_eq!(order(ties), vec![2, 0, 1]);
    }

    #[test]
    fn youngest_in_front_paints_the_youngest_last_with_index_ties() {
        let items = vec![
            item(0, 0.1, 0.9, YoungestInFront),
            item(1, 0.9, 0.1, YoungestInFront),
            item(2, 0.5, 0.5, YoungestInFront),
        ];
        // Oldest (0.9 s) first, then 0.5 s, youngest (0.1 s) painted last/top.
        assert_eq!(order(items), vec![0, 2, 1]);
        let ties = vec![
            item(0, 0.1, 0.2, YoungestInFront),
            item(1, 0.9, 0.2, YoungestInFront),
            item(2, 0.5, 0.1, YoungestInFront),
        ];
        assert_eq!(order(ties), vec![0, 1, 2]);
    }

    #[test]
    fn mixed_sort_modes_sort_globally_in_mode_group_order() {
        // Groups: by_distance (far->near), none (index), oldest (age asc),
        // youngest (age desc); index is the final tie-break everywhere.
        let items = vec![
            item(0, 0.4, 0.9, YoungestInFront),
            item(1, 0.8, 0.1, OldestInFront),
            item(2, 0.2, 0.5, ByDistance),
            item(3, 0.9, 0.9, NoSort),
            item(4, 0.7, 0.5, OldestInFront),
            item(5, 0.6, 0.1, YoungestInFront),
            item(6, 0.5, 0.2, ByDistance),
            item(7, 0.1, 0.1, NoSort),
        ];
        let expected = vec![6, 2, 3, 7, 1, 4, 0, 5];
        assert_eq!(order(items.clone()), expected);
        // Independent of the input order (a total order, no sorting luck).
        let mut shuffled = items;
        shuffled.rotate_left(3);
        shuffled.reverse();
        assert_eq!(order(shuffled), expected);
    }

    #[test]
    fn sort_particles_uses_each_payloads_own_sort_settings() {
        // Payloads are arbitrary; only their own sort item decides the order.
        let mut values = vec![
            ("c", item(2, 0.1, 0.0, ByDistance)),
            ("a", item(0, 0.9, 0.0, ByDistance)),
            ("b", item(1, 0.5, 0.0, ByDistance)),
        ];
        sort_particles(&mut values, |value| value.1);
        assert_eq!(
            values.iter().map(|value| value.0).collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
    }

    #[test]
    fn new_copies_only_the_renderers_sort_settings() {
        let renderer = ParticleRenderer3D {
            sort_mode: YoungestInFront,
            sorting_fudge: -12.5,
            min_particle_size: 4.0,
            max_particle_size: 8.0,
            ..ParticleRenderer3D::default()
        };
        let sort = ParticleSortItem::new(7, 0.25, 0.5, renderer);
        assert_eq!(
            sort,
            ParticleSortItem {
                index: 7,
                depth: 0.25,
                age: 0.5,
                sort_mode: YoungestInFront,
                sorting_fudge: -12.5,
            }
        );
        let legacy = ParticleSortItem::by_distance(3, 0.75);
        assert_eq!(legacy.sort_mode, ByDistance);
        assert_eq!(legacy.sorting_fudge, 0.0);
        assert_eq!(legacy.index, 3);
        assert_eq!(legacy.depth, 0.75);
    }
}
