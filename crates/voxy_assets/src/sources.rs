//! Source-to-output invalidation, independent of compiled asset dependency order.
use crate::{AssetId, DependencyError, ImportInputs};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportOutcome {
    Published,
    Failed,
}
#[derive(Default, Debug)]
struct Reads {
    published: BTreeSet<AssetId>,
    attempted: BTreeSet<AssetId>,
    /// Absent optional probes: watched for creation but not required inputs.
    optional: BTreeSet<AssetId>,
}
impl Reads {
    fn watched(&self) -> impl Iterator<Item = &AssetId> {
        self.published
            .iter()
            .chain(&self.attempted)
            .chain(&self.optional)
    }
    fn count(&self) -> usize {
        self.watched().collect::<BTreeSet<_>>().len()
    }
}
/// A single owner records accepted import outcomes after ticket validation.
/// Failed attempts retain the last published inputs and replace earlier failures.
/// No OS watcher or job dispatcher is owned here.
#[derive(Debug)]
pub struct SourceDependencies {
    change: crate::AssetChangeToken,
    outputs: BTreeMap<AssetId, Reads>,
    max_outputs: usize,
    max_edges: usize,
}
impl SourceDependencies {
    /// Observes published/failed source mappings, removals and fresh restores.
    #[must_use]
    pub const fn change_token(&self) -> crate::AssetChangeToken {
        self.change
    }
    #[must_use]
    pub fn new(max_outputs: usize, max_edges: usize) -> Self {
        Self {
            change: crate::AssetChangeToken::fresh(),
            outputs: BTreeMap::new(),
            max_outputs,
            max_edges,
        }
    }
    /// Records every observed source, including missing/failed reads and absent
    /// optional probes watched for creation.
    /// Call only for the current attempt: this index does not validate tickets.
    /// # Errors
    /// Rejects invalid output IDs and capacity overflow without changing mappings.
    pub fn record(
        &mut self,
        output: AssetId,
        inputs: &ImportInputs,
        outcome: ImportOutcome,
    ) -> Result<(), DependencyError> {
        let replacement = self.replacement(&output, inputs, outcome)?;
        self.change = crate::AssetChangeToken::fresh();
        self.outputs.insert(output, replacement);
        Ok(())
    }
    /// Preflight a record against native graph quotas and a watcher's distinct
    /// source capacity, including one mandatory source outside the graph.
    /// Does not modify mappings or the change token. Caller must retain exclusive
    /// ownership until `record`/publication; no IO or ticket validation occurs.
    /// # Errors
    /// Rejects invalid identities and output/edge/distinct-source quota overflow.
    pub fn check_record_sources(
        &self,
        output: &AssetId,
        inputs: &ImportInputs,
        outcome: ImportOutcome,
        max_sources: usize,
        required_source: Option<&AssetId>,
    ) -> Result<(), DependencyError> {
        if required_source.is_some_and(|id| id.0.is_empty()) {
            return Err(DependencyError::InvalidId);
        }
        let replacement = self.replacement(output, inputs, outcome)?;
        let mut sources: BTreeSet<_> = self
            .outputs
            .iter()
            .filter(|(id, _)| *id != output)
            .flat_map(|(_, reads)| reads.watched().cloned())
            .collect();
        sources.extend(replacement.watched().cloned());
        sources.extend(required_source.cloned());
        if sources.len() > max_sources {
            return Err(DependencyError::Capacity);
        }
        Ok(())
    }
    fn replacement(
        &self,
        output: &AssetId,
        inputs: &ImportInputs,
        outcome: ImportOutcome,
    ) -> Result<Reads, DependencyError> {
        if output.0.is_empty() {
            return Err(DependencyError::InvalidId);
        }
        if !self.outputs.contains_key(output) && self.outputs.len() >= self.max_outputs {
            return Err(DependencyError::Capacity);
        }
        let observed: BTreeSet<_> = inputs.observations().keys().cloned().collect();
        let optional: BTreeSet<_> = inputs.optional_watches().iter().cloned().collect();
        let replacement = match outcome {
            ImportOutcome::Published => Reads {
                published: observed,
                attempted: BTreeSet::new(),
                optional,
            },
            ImportOutcome::Failed => {
                let retained = self.outputs.get(output);
                let mut optional = retained.map(|r| r.optional.clone()).unwrap_or_default();
                optional.extend(inputs.optional_watches().iter().cloned());
                Reads {
                    published: retained.map(|r| r.published.clone()).unwrap_or_default(),
                    attempted: observed,
                    optional,
                }
            }
        };
        let existing = self.outputs.get(output).map_or(0, Reads::count);
        let total: usize = self.outputs.values().map(Reads::count).sum();
        if total - existing + replacement.count() > self.max_edges {
            return Err(DependencyError::Capacity);
        }
        Ok(replacement)
    }
    /// Returns sorted, deduplicated outputs that read any changed source.
    /// Feed these outputs into `AssetDependencies::affected` for transitive imports.
    #[must_use]
    pub fn affected(&self, changed: impl IntoIterator<Item = AssetId>) -> Vec<AssetId> {
        let changed: BTreeSet<_> = changed.into_iter().collect();
        self.outputs
            .iter()
            .filter(|(_, r)| r.watched().any(|id| changed.contains(id)))
            .map(|(id, _)| id.clone())
            .collect()
    }
    /// Sorted distinct sources, including failed reads from current attempts and
    /// absent optional probes.
    #[must_use]
    pub fn source_ids(&self) -> Vec<AssetId> {
        self.outputs
            .values()
            .flat_map(|r| r.watched().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    /// Removes all source observations for a deleted output.
    pub fn remove(&mut self, output: &AssetId) {
        if self.outputs.remove(output).is_some() {
            self.change = crate::AssetChangeToken::fresh();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn id(s: &str) -> AssetId {
        AssetId(s.into())
    }
    fn inputs(source: &str, failed: bool) -> ImportInputs {
        let mut inputs = ImportInputs::new(1, 1);
        let _ = inputs.read(id(source), |_, _| {
            if failed {
                Err("missing".into())
            } else {
                Ok(vec![1])
            }
        });
        inputs
    }
    #[test]
    fn failures_watch_missing_inputs_and_preserve_last_good_sources() {
        let mut index = SourceDependencies::new(2, 4);
        index
            .record(
                id("mesh"),
                &inputs("geometry", false),
                ImportOutcome::Published,
            )
            .unwrap();
        index
            .record(id("mesh"), &inputs("include", true), ImportOutcome::Failed)
            .unwrap();
        assert_eq!(
            index.affected([id("include"), id("geometry")]),
            vec![id("mesh")]
        );
        index
            .record(id("mesh"), &inputs("other", true), ImportOutcome::Failed)
            .unwrap();
        assert!(index.affected([id("include")]).is_empty());
        assert_eq!(
            index.affected([id("geometry"), id("other")]),
            vec![id("mesh")]
        );
        index
            .record(
                id("mesh"),
                &inputs("replacement", false),
                ImportOutcome::Published,
            )
            .unwrap();
        assert!(index.affected([id("geometry"), id("other")]).is_empty());
        assert_eq!(index.affected([id("replacement")]), vec![id("mesh")]);
        index.remove(&id("mesh"));
        assert!(index.affected([id("replacement")]).is_empty());
    }
    #[test]
    fn capacity_rejection_preserves_mapping_and_compiled_plan_is_transitive() {
        let mut index = SourceDependencies::new(1, 1);
        index
            .record(
                id("mesh"),
                &inputs("geometry", false),
                ImportOutcome::Published,
            )
            .unwrap();
        assert_eq!(
            index.record(id("mesh"), &inputs("include", true), ImportOutcome::Failed),
            Err(DependencyError::Capacity)
        );
        assert_eq!(
            index.record(
                id("scene"),
                &inputs("geometry", false),
                ImportOutcome::Published
            ),
            Err(DependencyError::Capacity)
        );
        let mut graph = crate::AssetDependencies::new(2, 1);
        graph.declare(id("mesh")).unwrap();
        graph.declare(id("scene")).unwrap();
        graph.set(&id("scene"), [id("mesh")]).unwrap();
        assert_eq!(
            graph.affected(index.affected([id("geometry")])).unwrap(),
            vec![id("mesh"), id("scene")]
        );
        assert!(index.affected([id("unknown")]).is_empty());
    }
    #[test]
    fn source_watch_admission_counts_distinct_ids_and_required_source_without_mutation() {
        let mut index = SourceDependencies::new(2, 8);
        index
            .record(id("a"), &inputs("shared", false), ImportOutcome::Published)
            .unwrap();
        index
            .record(id("b"), &inputs("shared", false), ImportOutcome::Published)
            .unwrap();
        let mut next = ImportInputs::new(2, 2);
        for source in ["shared", "new"] {
            next.read(id(source), |_, _| Ok(vec![1])).unwrap();
        }
        let token = index.change_token();
        index
            .check_record_sources(&id("a"), &next, ImportOutcome::Published, 2, None)
            .unwrap();
        assert_eq!(
            index.check_record_sources(
                &id("a"),
                &next,
                ImportOutcome::Published,
                2,
                Some(&id("manifest"))
            ),
            Err(DependencyError::Capacity)
        );
        index
            .check_record_sources(
                &id("a"),
                &next,
                ImportOutcome::Published,
                3,
                Some(&id("manifest")),
            )
            .unwrap();
        assert_eq!(
            index.check_record_sources(&id("a"), &next, ImportOutcome::Published, 3, Some(&id(""))),
            Err(DependencyError::InvalidId)
        );
        assert_eq!(index.source_ids(), vec![id("shared")]);
        assert_eq!(index.change_token(), token);
        index
            .record(id("a"), &next, ImportOutcome::Published)
            .unwrap();
        assert_eq!(index.source_ids(), vec![id("new"), id("shared")]);
    }
    #[test]
    fn source_watch_admission_retains_failed_attempt_union_and_native_graph_quotas() {
        let mut index = SourceDependencies::new(2, 3);
        index
            .record(id("a"), &inputs("old", false), ImportOutcome::Published)
            .unwrap();
        index
            .record(id("b"), &inputs("shared", false), ImportOutcome::Published)
            .unwrap();
        let next = inputs("new", false);
        let token = index.change_token();
        index
            .check_record_sources(&id("a"), &next, ImportOutcome::Published, 2, None)
            .unwrap();
        assert_eq!(
            index.check_record_sources(&id("a"), &next, ImportOutcome::Failed, 2, None),
            Err(DependencyError::Capacity)
        );
        index
            .check_record_sources(&id("a"), &next, ImportOutcome::Failed, 3, None)
            .unwrap();
        assert_eq!(
            index.check_record_sources(&id("c"), &next, ImportOutcome::Published, 100, None),
            Err(DependencyError::Capacity)
        );
        let mut too_many = ImportInputs::new(3, 3);
        for source in ["x", "y", "z"] {
            too_many.read(id(source), |_, _| Ok(vec![1])).unwrap();
        }
        assert_eq!(
            index.check_record_sources(&id("a"), &too_many, ImportOutcome::Published, 100, None),
            Err(DependencyError::Capacity)
        );
        assert_eq!(index.source_ids(), vec![id("old"), id("shared")]);
        assert_eq!(index.change_token(), token);
    }
    #[test]
    fn optional_absent_watches_invalidate_count_once_and_obey_capacity() {
        let mut watched = ImportInputs::new(2, 4);
        watched.read(id("model.obj"), |_, _| Ok(vec![1])).unwrap();
        watched
            .probe_optional(id("model.obj.import.json"), |_, _| Ok(None))
            .unwrap();
        let mut index = SourceDependencies::new(2, 4);
        index
            .record(id("mesh"), &watched, ImportOutcome::Published)
            .unwrap();
        assert_eq!(
            index.affected([id("model.obj.import.json")]),
            vec![id("mesh")]
        );
        assert_eq!(
            index.source_ids(),
            vec![id("model.obj"), id("model.obj.import.json")]
        );
        index
            .check_record_sources(&id("mesh"), &watched, ImportOutcome::Published, 2, None)
            .unwrap();
        assert_eq!(
            index.check_record_sources(&id("mesh"), &watched, ImportOutcome::Published, 1, None),
            Err(DependencyError::Capacity)
        );
        // A second publication replaces the optional watch set.
        index
            .record(
                id("mesh"),
                &inputs("replacement.obj", false),
                ImportOutcome::Published,
            )
            .unwrap();
        assert!(index.affected([id("model.obj.import.json")]).is_empty());
        assert_eq!(index.source_ids(), vec![id("replacement.obj")]);
    }
    #[test]
    fn failed_attempts_retain_previous_optional_watches_until_recording_succeeds() {
        let mut published = ImportInputs::new(2, 4);
        published.read(id("mesh.gltf"), |_, _| Ok(vec![1])).unwrap();
        published
            .probe_optional(id("mesh.gltf.import.json"), |_, _| Ok(None))
            .unwrap();
        let mut index = SourceDependencies::new(1, 8);
        index
            .record(id("mesh"), &published, ImportOutcome::Published)
            .unwrap();
        let mut failed = ImportInputs::new(3, 4);
        failed.read(id("mesh.gltf"), |_, _| Ok(vec![1])).unwrap();
        let _ = failed.read(id("missing.bin"), |_, _| Err("missing".into()));
        failed
            .probe_optional(id("new.bin.import.json"), |_, _| Ok(None))
            .unwrap();
        index
            .record(id("mesh"), &failed, ImportOutcome::Failed)
            .unwrap();
        assert_eq!(
            index.source_ids(),
            vec![
                id("mesh.gltf"),
                id("mesh.gltf.import.json"),
                id("missing.bin"),
                id("new.bin.import.json")
            ]
        );
        assert_eq!(
            index.affected([id("mesh.gltf.import.json")]),
            vec![id("mesh")]
        );
        let mut recovered = ImportInputs::new(2, 4);
        recovered.read(id("mesh.gltf"), |_, _| Ok(vec![2])).unwrap();
        index
            .record(id("mesh"), &recovered, ImportOutcome::Published)
            .unwrap();
        assert_eq!(index.source_ids(), vec![id("mesh.gltf")]);
        for removed in [
            "mesh.gltf.import.json",
            "missing.bin",
            "new.bin.import.json",
        ] {
            assert!(index.affected([id(removed)]).is_empty());
        }
    }
    #[test]
    fn shared_sources_count_once_and_route_to_sorted_dependent_models() {
        let mut first = ImportInputs::new(3, 8);
        first.read(id("a.gltf"), |_, _| Ok(vec![1])).unwrap();
        first.read(id("shared.png"), |_, _| Ok(vec![2])).unwrap();
        first.read(id("manifest"), |_, _| Ok(vec![3])).unwrap();
        let mut second = ImportInputs::new(3, 8);
        second.read(id("b.gltf"), |_, _| Ok(vec![4])).unwrap();
        second.read(id("shared.png"), |_, _| Ok(vec![2])).unwrap();
        second.read(id("manifest"), |_, _| Ok(vec![3])).unwrap();
        let mut index = SourceDependencies::new(2, 6);
        index
            .record(id("b"), &second, ImportOutcome::Published)
            .unwrap();
        index
            .check_record_sources(&id("a"), &first, ImportOutcome::Published, 4, None)
            .unwrap();
        assert_eq!(
            index.check_record_sources(&id("a"), &first, ImportOutcome::Published, 3, None),
            Err(DependencyError::Capacity)
        );
        index
            .record(id("a"), &first, ImportOutcome::Published)
            .unwrap();
        assert_eq!(index.source_ids().len(), 4);
        assert_eq!(
            index.affected([id("shared.png"), id("manifest"), id("shared.png")]),
            vec![id("a"), id("b")]
        );
    }
}

#[path = "source_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::{SourceDependenciesCheckpoint, SourceReadsCheckpoint};
