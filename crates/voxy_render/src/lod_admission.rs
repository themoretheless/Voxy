//! Which optional LOD levels fit one geometry budget.

/// One optional certified LOD index candidate under the shared geometry budget.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LodAdmissionCandidate<K> {
    pub round: usize,
    /// The model, or one part of it; also the tie-break order.
    pub key: K,
    pub level: usize,
    pub bytes: u64,
    pub saved: u64,
    pub resident: bool,
}

/// Deterministic optional-level admission result under one LOD budget.
#[derive(Debug, Eq, PartialEq)]
pub struct LodAdmissionPlan<K> {
    pub admitted: Vec<(K, usize)>,
    pub pending: Vec<(K, usize)>,
    pub remaining: u64,
}

/// Orders optional levels by view round, byte-saving ratio, residency, key and
/// level, then admits them with hysteresis-free greedy budget accounting.
#[must_use]
pub fn plan_lod_admission<K: Ord + Clone>(
    candidates: &mut [LodAdmissionCandidate<K>],
    headroom: u64,
) -> LodAdmissionPlan<K> {
    candidates.sort_by(|left, right| {
        left.round
            .cmp(&right.round)
            .then_with(|| {
                (u128::from(right.saved) * u128::from(left.bytes))
                    .cmp(&(u128::from(left.saved) * u128::from(right.bytes)))
            })
            .then_with(|| right.resident.cmp(&left.resident))
            .then_with(|| left.key.cmp(&right.key))
            .then_with(|| right.level.cmp(&left.level))
    });
    let mut remaining = headroom;
    let mut admitted = Vec::new();
    let mut pending = Vec::new();
    for candidate in candidates.iter() {
        if candidate.bytes <= remaining {
            remaining -= candidate.bytes;
            admitted.push((candidate.key.clone(), candidate.level));
        } else {
            pending.push((candidate.key.clone(), candidate.level));
        }
    }
    LodAdmissionPlan {
        admitted,
        pending,
        remaining,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(
        round: usize,
        asset: &str,
        level: usize,
        bytes: u64,
        saved: u64,
        resident: bool,
    ) -> LodAdmissionCandidate<String> {
        LodAdmissionCandidate {
            round,
            key: asset.into(),
            level,
            bytes,
            saved,
            resident,
        }
    }

    #[test]
    fn lod_admission_prefers_view_round_saving_residency_and_asset_order() {
        let mut candidates = vec![
            // A later view round cannot outrank an earlier round even with a
            // much larger saving ratio, but it still precedes later round 1 work.
            candidate(1, "z", 1, 1, 1000, false),
            candidate(1, "a", 2, 8, 100, false),
            // Same ratio (100/8 vs 50/4), but resident wins over non-resident.
            candidate(0, "b", 1, 4, 50, false),
            candidate(0, "c", 1, 4, 50, true),
            // Higher saving ratio wins within the same round.
            candidate(0, "d", 1, 10, 500, false),
            // Same ratio and round, resident=false: asset name then level order.
            candidate(0, "e", 2, 8, 100, false),
            candidate(0, "e", 1, 8, 100, false),
        ];
        let plan = plan_lod_admission(&mut candidates, 28);
        assert_eq!(plan.remaining, 1);
        assert_eq!(
            plan.admitted,
            vec![
                ("d".into(), 1),
                ("c".into(), 1),
                ("b".into(), 1),
                ("e".into(), 2),
                ("z".into(), 1),
            ]
        );
        assert_eq!(plan.pending, vec![("e".into(), 1), ("a".into(), 2)]);
    }

    #[test]
    fn lod_admission_handles_zero_and_exact_headroom() {
        let mut candidates = vec![
            candidate(0, "a", 1, 12, 3, false),
            candidate(0, "b", 1, 12, 3, false),
        ];
        let plan = plan_lod_admission(&mut candidates, 12);
        assert_eq!(plan.admitted, vec![("a".into(), 1)]);
        assert_eq!(plan.remaining, 0);
        assert_eq!(plan.pending, vec![("b".into(), 1)]);

        let mut candidates = vec![candidate(0, "a", 1, 1, 1, false)];
        let plan = plan_lod_admission(&mut candidates, 0);
        assert!(plan.admitted.is_empty());
        assert_eq!(plan.pending, vec![("a".into(), 1)]);
        assert_eq!(plan.remaining, 0);
    }

    #[test]
    fn lod_admission_orders_equal_candidates_by_the_whole_key() {
        let part = |asset: &str, part, level| LodAdmissionCandidate {
            round: 0,
            key: (asset.to_owned(), part),
            level,
            bytes: 4,
            saved: 4,
            resident: false,
        };
        let mut candidates = vec![
            part("b", None, 1),
            part("a", Some(2), 1),
            part("a", Some(1), 1),
            part("a", None, 1),
            part("a", None, 2),
        ];
        let plan = plan_lod_admission(&mut candidates, 16);
        assert_eq!(
            plan.admitted,
            vec![
                (("a".into(), None), 2),
                (("a".into(), None), 1),
                (("a".into(), Some(1)), 1),
                (("a".into(), Some(2)), 1),
            ]
        );
        assert_eq!(plan.pending, vec![(("b".into(), None), 1)]);
    }
}
