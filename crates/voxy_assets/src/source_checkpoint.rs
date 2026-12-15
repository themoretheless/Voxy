//! Exact source invalidation index, including failed attempts and absent optional watches.
use super::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceReadsCheckpoint {
    pub output: AssetId,
    pub published: Vec<AssetId>,
    pub attempted: Vec<AssetId>,
    /// Absent optional probes watched for creation. Version 1 checkpoints folded
    /// these into `attempted`; version 2 persists them separately.
    pub optional: Vec<AssetId>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceDependenciesCheckpoint {
    pub version: u32,
    pub max_outputs: usize,
    pub max_edges: usize,
    pub outputs: Vec<SourceReadsCheckpoint>,
}
impl SourceDependencies {
    #[must_use]
    pub fn checkpoint(&self) -> SourceDependenciesCheckpoint {
        SourceDependenciesCheckpoint {
            version: 2,
            max_outputs: self.max_outputs,
            max_edges: self.max_edges,
            outputs: self
                .outputs
                .iter()
                .map(|(output, reads)| SourceReadsCheckpoint {
                    output: output.clone(),
                    published: reads.published.iter().cloned().collect(),
                    attempted: reads.attempted.iter().cloned().collect(),
                    optional: reads.optional.iter().cloned().collect(),
                })
                .collect(),
        }
    }
}
impl SourceDependenciesCheckpoint {
    /// Rebuilds a staged invalidation index without changing any live owner.
    /// Version 1 predates explicit optional-watch storage: its absent optional
    /// probes remain folded in `attempted` and are replaced by the next failed
    /// record (legacy behavior). Version 2 preserves optional watches separately.
    /// # Errors
    /// Rejects versions, duplicate/empty IDs and aggregate policy limits.
    pub fn prepare(
        &self,
        max_outputs: usize,
        max_edges: usize,
    ) -> Result<SourceDependencies, DependencyError> {
        if self.max_outputs > max_outputs
            || self.max_edges > max_edges
            || self.outputs.len() > self.max_outputs
        {
            return Err(DependencyError::Capacity);
        }
        if !matches!(self.version, 1 | 2) {
            return Err(DependencyError::InvalidId);
        }
        let mut index = SourceDependencies::new(self.max_outputs, self.max_edges);
        let mut edges = 0_usize;
        for saved in &self.outputs {
            if saved.output.0.is_empty() || index.outputs.contains_key(&saved.output) {
                return Err(DependencyError::InvalidId);
            }
            let collect = |ids: &[AssetId]| -> Result<BTreeSet<AssetId>, DependencyError> {
                let mut set = BTreeSet::new();
                for id in ids {
                    if id.0.is_empty() || !set.insert(id.clone()) {
                        return Err(DependencyError::InvalidId);
                    }
                }
                Ok(set)
            };
            let reads = Reads {
                published: collect(&saved.published)?,
                attempted: collect(&saved.attempted)?,
                optional: collect(&saved.optional)?,
            };
            edges = edges
                .checked_add(reads.count())
                .ok_or(DependencyError::Capacity)?;
            if edges > self.max_edges {
                return Err(DependencyError::Capacity);
            }
            index.outputs.insert(saved.output.clone(), reads);
        }
        Ok(index)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn inputs(id: &str, ok: bool) -> ImportInputs {
        let mut inputs = ImportInputs::new(1, 4);
        let _ = inputs.read(AssetId(id.into()), |_, _| {
            if ok {
                Ok(vec![1])
            } else {
                Err("missing".into())
            }
        });
        inputs
    }
    #[test]
    fn failed_attempt_edges_and_following_replacement_survive_restore() {
        let output = AssetId("tone".into());
        let mut original = SourceDependencies::new(2, 4);
        original
            .record(
                output.clone(),
                &inputs("published.wav", true),
                ImportOutcome::Published,
            )
            .unwrap();
        original
            .record(
                output.clone(),
                &inputs("missing.cfg", false),
                ImportOutcome::Failed,
            )
            .unwrap();
        let saved = original.checkpoint();
        let mut restored = saved.prepare(2, 4).unwrap();
        assert_eq!(restored.checkpoint(), saved);
        for key in ["published.wav", "missing.cfg", "other"] {
            let changed = [AssetId(key.into())];
            assert_eq!(
                original.affected(changed.clone()),
                restored.affected(changed)
            );
        }
        let replacement = inputs("new.wav", true);
        original
            .record(output.clone(), &replacement, ImportOutcome::Published)
            .unwrap();
        restored
            .record(output, &replacement, ImportOutcome::Published)
            .unwrap();
        assert_eq!(original.checkpoint(), restored.checkpoint());
        assert!(
            restored
                .affected([AssetId("missing.cfg".into())])
                .is_empty()
        );
        assert!(saved.prepare(1, 4).is_err());
        let mut bad = saved.clone();
        bad.outputs[0].attempted.push(AssetId("missing.cfg".into()));
        assert!(bad.prepare(2, 4).is_err());
        let mut bad = saved;
        bad.max_edges = 1;
        assert!(bad.prepare(2, 4).is_err());
    }
    #[test]
    fn optional_watches_survive_round_trip_failed_records_and_later_creation() {
        let output = AssetId("mesh".into());
        let model = AssetId("mesh.gltf".into());
        let sidecar = AssetId("mesh.gltf.import.json".into());
        let mut watched = ImportInputs::new(2, 4);
        watched.read(model.clone(), |_, _| Ok(vec![1])).unwrap();
        watched
            .probe_optional(sidecar.clone(), |_, _| Ok(None))
            .unwrap();
        let mut original = SourceDependencies::new(1, 4);
        original
            .record(output.clone(), &watched, ImportOutcome::Published)
            .unwrap();
        let saved = original.checkpoint();
        assert_eq!(saved.version, 2);
        assert_eq!(saved.outputs[0].published, vec![model.clone()]);
        assert!(saved.outputs[0].attempted.is_empty());
        assert_eq!(saved.outputs[0].optional, vec![sidecar.clone()]);
        let mut restored = saved.prepare(1, 4).unwrap();
        assert_eq!(restored.source_ids(), original.source_ids());
        assert_eq!(restored.affected([sidecar.clone()]), vec![output.clone()]);
        // A failed attempt that never probes the sidecar must retain the optional watch.
        let mut failed = ImportInputs::new(2, 4);
        let _ = failed.read(model.clone(), |_, _| Err("unreadable".into()));
        original
            .record(output.clone(), &failed, ImportOutcome::Failed)
            .unwrap();
        restored
            .record(output.clone(), &failed, ImportOutcome::Failed)
            .unwrap();
        for index in [&original, &restored] {
            assert_eq!(index.source_ids(), vec![model.clone(), sidecar.clone()]);
            assert_eq!(index.affected([sidecar.clone()]), vec![output.clone()]);
            assert_eq!(index.affected([model.clone()]), vec![output.clone()]);
        }
        assert_eq!(original.checkpoint(), restored.checkpoint());
        // Creating the sidecar later invalidates through the restored watch.
        let mut created = ImportInputs::new(2, 4);
        created.read(model.clone(), |_, _| Ok(vec![1])).unwrap();
        created.read(sidecar.clone(), |_, _| Ok(vec![2])).unwrap();
        original
            .record(output.clone(), &created, ImportOutcome::Published)
            .unwrap();
        restored
            .record(output.clone(), &created, ImportOutcome::Published)
            .unwrap();
        for index in [&original, &restored] {
            assert_eq!(index.affected([sidecar.clone()]), vec![output.clone()]);
            assert!(index.checkpoint().outputs[0].optional.is_empty());
        }
        assert_eq!(original.checkpoint(), restored.checkpoint());
    }
    #[test]
    fn legacy_version_one_checkpoint_keeps_folded_attempted_watch_behavior() {
        let output = AssetId("mesh".into());
        let model = AssetId("mesh.gltf".into());
        let sidecar = AssetId("mesh.gltf.import.json".into());
        let legacy = SourceDependenciesCheckpoint {
            version: 1,
            max_outputs: 1,
            max_edges: 4,
            outputs: vec![SourceReadsCheckpoint {
                output: output.clone(),
                published: vec![model.clone()],
                attempted: vec![sidecar.clone()],
                optional: Vec::new(),
            }],
        };
        let mut restored = legacy.prepare(1, 4).unwrap();
        assert_eq!(restored.source_ids(), vec![model.clone(), sidecar.clone()]);
        assert_eq!(restored.affected([sidecar.clone()]), vec![output.clone()]);
        // Legacy version 1 folded watches are replaced by the next failed record.
        let mut failed = ImportInputs::new(1, 4);
        let _ = failed.read(model, |_, _| Err("missing".into()));
        restored
            .record(output, &failed, ImportOutcome::Failed)
            .unwrap();
        assert!(restored.affected([sidecar]).is_empty());
    }
    #[test]
    fn checkpoint_optional_ids_obey_identity_and_edge_budgets() {
        let output = AssetId("mesh".into());
        let model = AssetId("mesh.gltf".into());
        let sidecar = AssetId("mesh.gltf.import.json".into());
        let mut watched = ImportInputs::new(2, 4);
        watched.read(model, |_, _| Ok(vec![1])).unwrap();
        watched
            .probe_optional(sidecar.clone(), |_, _| Ok(None))
            .unwrap();
        let mut index = SourceDependencies::new(1, 4);
        index
            .record(output, &watched, ImportOutcome::Published)
            .unwrap();
        let saved = index.checkpoint();
        assert!(saved.prepare(1, 1).is_err());
        let mut tight = saved.clone();
        tight.max_edges = 1;
        assert!(matches!(
            tight.prepare(1, 4),
            Err(DependencyError::Capacity)
        ));
        let mut duplicate = saved.clone();
        duplicate.outputs[0].optional.push(sidecar);
        assert!(duplicate.prepare(1, 4).is_err());
        let mut empty = saved.clone();
        empty.outputs[0].optional.push(AssetId(String::new()));
        assert!(empty.prepare(1, 4).is_err());
        let mut wrong_version = saved;
        wrong_version.version = 3;
        assert!(wrong_version.prepare(1, 4).is_err());
    }
}
