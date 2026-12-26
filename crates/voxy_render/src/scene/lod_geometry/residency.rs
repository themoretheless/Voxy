//! One optional-index budget for all visible parts and cameras. Requests
//! from different parts of a model can have unrelated level counts.
use super::{SceneLodGeometry, SceneRenderer};
use std::collections::{BTreeMap, BTreeSet};

struct Candidate<K> {
    key: K,
    round: usize,
    level: usize,
    bytes: u64,
    saved: u64,
    resident: bool,
}

impl SceneRenderer {
    /// Share an index budget between *distinct* streaming bundles, keyed by
    /// their asset and part identities. Supply current total live geometry
    /// bytes (including all these bundles once). Nonstreaming and base
    /// geometry are mandatory, even if they already exceed the budget.
    ///
    /// Returns resulting total live bytes and deferred requests. Evict stale
    /// levels before admission so the transient peak fits too. If admission
    /// fails the original geometry remains available to every view.
    pub fn reconcile_lod_levels<'a, K: Ord + Clone>(
        &self,
        device: &wgpu::Device,
        bundles: impl IntoIterator<Item = (K, &'a mut SceneLodGeometry)>,
        requests: &BTreeMap<K, BTreeSet<usize>>,
        mut live: u64,
        budget: u64,
    ) -> (u64, BTreeSet<(K, usize)>) {
        let mut bundles: BTreeMap<_, _> = bundles
            .into_iter()
            .filter(|(_, b)| b.streaming_source.is_some())
            .collect();
        let mut mandatory = live;
        let mut candidates = Vec::new();
        for (key, bundle) in &bundles {
            let base = bundle.level(0).expect("resident base");
            mandatory =
                mandatory.saturating_sub(bundle.allocation_bytes() - base.allocation_bytes());
            let Some(levels) = requests.get(key) else {
                continue;
            };
            for (round, &level) in levels.range(1..).rev().enumerate() {
                let Some(metadata) = bundle.level_metadata(level) else {
                    continue;
                };
                candidates.push(Candidate {
                    round,
                    key: key.clone(),
                    level,
                    bytes: u64::from(metadata.index_count) * 4,
                    saved: u64::from(base.index_count().saturating_sub(metadata.index_count)),
                    resident: bundle.level(level).is_some(),
                });
            }
        }
        // First cover one request per bundle, then extra camera/instance
        // levels. Prefer indices saved per byte, breaking ties by residency.
        candidates.sort_unstable_by(|a, b| {
            a.round
                .cmp(&b.round)
                .then_with(|| {
                    (u128::from(b.saved) * u128::from(a.bytes))
                        .cmp(&(u128::from(a.saved) * u128::from(b.bytes)))
                })
                .then_with(|| b.resident.cmp(&a.resident))
                .then_with(|| a.key.cmp(&b.key))
                .then_with(|| b.level.cmp(&a.level))
        });
        let mut available = budget.saturating_sub(mandatory);
        let mut admitted = BTreeMap::<K, BTreeSet<usize>>::new();
        let mut pending = BTreeSet::new();
        for c in candidates {
            if c.bytes <= available {
                available -= c.bytes;
                admitted.entry(c.key).or_default().insert(c.level);
            } else {
                pending.insert((c.key, c.level));
            }
        }
        for (key, bundle) in &mut bundles {
            let keep = admitted.get(key);
            let before = bundle.allocation_bytes();
            for level in 1..bundle.level_count() {
                if !keep.is_some_and(|s| s.contains(&level)) {
                    let _ = bundle.evict_level(level);
                }
            }
            live = live.saturating_sub(before - bundle.allocation_bytes());
        }
        for (key, levels) in admitted {
            let bundle = bundles.get_mut(&key).expect("admitted bundle");
            for level in levels {
                let before = bundle.allocation_bytes();
                let limit = before.saturating_add(budget.saturating_sub(live));
                if self.ensure_lod_level(device, bundle, level, limit).is_err() {
                    pending.insert((key.clone(), level));
                }
                live = live.saturating_add(bundle.allocation_bytes() - before);
            }
        }
        (live, pending)
    }
}
