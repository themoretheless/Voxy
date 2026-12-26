//! Editor-owned adapters keep native asset identities codec-neutral.
use serde::{Deserialize, Serialize};
use voxy_assets::{
    AssetId, SourceDependenciesCheckpoint, SourceFingerprint, SourcePollerCheckpoint,
    SourceReadsCheckpoint,
};
/// Hash the exact wire payload after enforcing the enclosing byte budget.
pub(crate) fn envelope<T: Serialize>(
    state: &T,
    magic: [u8; 8],
    max_bytes: usize,
) -> Result<Vec<u8>, EditorError> {
    let limit = max_bytes
        .checked_sub(40)
        .ok_or("checkpoint header exceeds policy")?;
    let body =
        voxy_assets::serialize_compact_json_bounded(state, limit).map_err(|e| e.to_string())?;
    let mut bytes = Vec::with_capacity(40 + body.len());
    bytes.extend_from_slice(&magic);
    bytes.extend_from_slice(blake3::hash(body.as_bytes()).as_bytes());
    bytes.extend_from_slice(body.as_bytes());
    Ok(bytes)
}

pub(super) mod ids {
    use super::*;
    pub fn serialize<S: serde::Serializer>(ids: &[AssetId], s: S) -> Result<S::Ok, S::Error> {
        ids.iter().map(|id| &id.0).collect::<Vec<_>>().serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<AssetId>, D::Error> {
        Ok(Vec::<String>::deserialize(d)?
            .into_iter()
            .map(AssetId)
            .collect())
    }
}
pub(super) mod recipes {
    use super::*;
    use std::collections::BTreeMap;
    pub fn serialize<S: serde::Serializer>(
        map: &BTreeMap<AssetId, Option<String>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        map.iter()
            .map(|(id, value)| (&id.0, value))
            .collect::<Vec<_>>()
            .serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<AssetId, Option<String>>, D::Error> {
        let entries = Vec::<(String, Option<String>)>::deserialize(d)?;
        let mut result = BTreeMap::new();
        for (id, value) in entries {
            let id = AssetId(id);
            if result.contains_key(&id) {
                return Err(serde::de::Error::custom("duplicate audio recipe"));
            }
            result.insert(id, value);
        }
        Ok(result)
    }
}
pub(super) mod sources {
    use super::*;
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wire {
        version: u32,
        max_outputs: usize,
        max_edges: usize,
        outputs: Vec<(String, Vec<String>, Vec<String>)>,
        // Version 2 keeps absent optional watches out of `attempted`. Omitted when
        // empty so checkpoints without optional watches keep the legacy byte shape;
        // legacy version-1 payloads default this list to empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        optional: Vec<(String, Vec<String>)>,
    }
    pub fn serialize<S: serde::Serializer>(
        state: &SourceDependenciesCheckpoint,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        Wire {
            version: state.version,
            max_outputs: state.max_outputs,
            max_edges: state.max_edges,
            outputs: state
                .outputs
                .iter()
                .map(|r| {
                    (
                        r.output.0.clone(),
                        r.published.iter().map(|id| id.0.clone()).collect(),
                        r.attempted.iter().map(|id| id.0.clone()).collect(),
                    )
                })
                .collect(),
            optional: state
                .outputs
                .iter()
                .filter(|r| !r.optional.is_empty())
                .map(|r| {
                    (
                        r.output.0.clone(),
                        r.optional.iter().map(|id| id.0.clone()).collect(),
                    )
                })
                .collect(),
        }
        .serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<SourceDependenciesCheckpoint, D::Error> {
        let w = Wire::deserialize(d)?;
        let mut outputs: Vec<SourceReadsCheckpoint> = w
            .outputs
            .into_iter()
            .map(|(output, published, attempted)| SourceReadsCheckpoint {
                output: AssetId(output),
                published: published.into_iter().map(AssetId).collect(),
                attempted: attempted.into_iter().map(AssetId).collect(),
                optional: Vec::new(),
            })
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        for (output, optional) in w.optional {
            if !seen.insert(output.clone()) {
                return Err(serde::de::Error::custom("duplicate optional watch output"));
            }
            let Some(entry) = outputs.iter_mut().find(|entry| entry.output.0 == output) else {
                return Err(serde::de::Error::custom(
                    "optional watch for unknown output",
                ));
            };
            entry.optional = optional.into_iter().map(AssetId).collect();
        }
        Ok(SourceDependenciesCheckpoint {
            version: w.version,
            max_outputs: w.max_outputs,
            max_edges: w.max_edges,
            outputs,
        })
    }
}
pub(super) mod watcher {
    use super::*;
    #[derive(Serialize, Deserialize)]
    enum Fingerprint {
        Unknown,
        Unavailable,
        Content([u8; 32]),
    }
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wire {
        version: u32,
        max_sources: usize,
        max_file_bytes: usize,
        cursor: usize,
        sources: Vec<(String, Fingerprint)>,
    }
    pub fn serialize<S: serde::Serializer>(
        state: &SourcePollerCheckpoint,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        Wire {
            version: state.version,
            max_sources: state.max_sources,
            max_file_bytes: state.max_file_bytes,
            cursor: state.cursor,
            sources: state
                .sources
                .iter()
                .map(|(id, f)| {
                    (
                        id.0.clone(),
                        match f {
                            None => Fingerprint::Unknown,
                            Some(SourceFingerprint::Unavailable) => Fingerprint::Unavailable,
                            Some(SourceFingerprint::Content(hash)) => Fingerprint::Content(*hash),
                        },
                    )
                })
                .collect(),
        }
        .serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<SourcePollerCheckpoint, D::Error> {
        let w = Wire::deserialize(d)?;
        Ok(SourcePollerCheckpoint {
            version: w.version,
            max_sources: w.max_sources,
            max_file_bytes: w.max_file_bytes,
            cursor: w.cursor,
            sources: w
                .sources
                .into_iter()
                .map(|(id, f)| {
                    (
                        AssetId(id),
                        match f {
                            Fingerprint::Unknown => None,
                            Fingerprint::Unavailable => Some(SourceFingerprint::Unavailable),
                            Fingerprint::Content(hash) => Some(SourceFingerprint::Content(hash)),
                        },
                    )
                })
                .collect(),
        })
    }
}

// Shared quiescent catalog wire format for audio and model publications.
use crate::EditorError;
use voxy_assets::{AssetCatalogCheckpoint, AssetStatus, CatalogEntryCheckpoint};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CatalogWire {
    version: u32,
    revision: u64,
    max_assets: usize,
    max_pending: usize,
    entries: Vec<EntryWire>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryWire {
    asset: String,
    revision: u64,
    published_revision: u64,
    status: StatusWire,
    publication: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum StatusWire {
    Ready,
    Dirty,
    Failed(String),
}
impl TryFrom<AssetCatalogCheckpoint> for CatalogWire {
    type Error = EditorError;
    fn try_from(c: AssetCatalogCheckpoint) -> Result<Self, EditorError> {
        let entries = c
            .entries
            .into_iter()
            .map(|e| {
                Ok(EntryWire {
                    asset: e.asset.0,
                    revision: e.revision,
                    published_revision: e.published_revision,
                    publication: e.publication,
                    status: match e.status {
                        AssetStatus::Ready => StatusWire::Ready,
                        AssetStatus::Dirty => StatusWire::Dirty,
                        AssetStatus::Failed(error) => StatusWire::Failed(error),
                        AssetStatus::Loading => {
                            return Err("asset import barrier not reached".into());
                        }
                    },
                })
            })
            .collect::<Result<_, EditorError>>()?;
        Ok(Self {
            version: c.version,
            revision: c.revision,
            max_assets: c.max_assets,
            max_pending: c.max_pending,
            entries,
        })
    }
}
impl From<CatalogWire> for AssetCatalogCheckpoint {
    fn from(c: CatalogWire) -> Self {
        Self {
            version: c.version,
            revision: c.revision,
            max_assets: c.max_assets,
            max_pending: c.max_pending,
            entries: c
                .entries
                .into_iter()
                .map(|e| CatalogEntryCheckpoint {
                    asset: AssetId(e.asset),
                    revision: e.revision,
                    published_revision: e.published_revision,
                    publication: e.publication,
                    status: match e.status {
                        StatusWire::Ready => AssetStatus::Ready,
                        StatusWire::Dirty => AssetStatus::Dirty,
                        StatusWire::Failed(error) => AssetStatus::Failed(error),
                    },
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize)]
    struct SourcesWrap {
        #[serde(with = "super::sources")]
        sources: SourceDependenciesCheckpoint,
    }

    fn id(name: &str) -> AssetId {
        AssetId(name.into())
    }

    #[test]
    fn source_wire_persists_optional_watches_and_reads_legacy_outputs() {
        let state = SourceDependenciesCheckpoint {
            version: 2,
            max_outputs: 2,
            max_edges: 8,
            outputs: vec![SourceReadsCheckpoint {
                output: id("mesh"),
                published: vec![id("mesh.gltf")],
                attempted: vec![id("failed.bin")],
                optional: vec![id("mesh.gltf.import.json")],
            }],
        };
        let json = serde_json::to_vec(&SourcesWrap {
            sources: state.clone(),
        })
        .unwrap();
        let parsed: SourcesWrap = serde_json::from_slice(&json).unwrap();
        assert_eq!(parsed.sources, state);
        let mut restored = parsed.sources.prepare(2, 8).unwrap();
        assert_eq!(
            restored.source_ids(),
            vec![
                id("failed.bin"),
                id("mesh.gltf"),
                id("mesh.gltf.import.json")
            ]
        );
        assert_eq!(
            restored.affected([id("mesh.gltf.import.json")]),
            vec![id("mesh")]
        );
        let mut failed = voxy_assets::ImportInputs::new(1, 4);
        let _ = failed.read(id("mesh.gltf"), |_, _| Err("missing".into()));
        restored
            .record(id("mesh"), &failed, voxy_assets::ImportOutcome::Failed)
            .unwrap();
        assert_eq!(
            restored.affected([id("mesh.gltf.import.json")]),
            vec![id("mesh")]
        );
        // Legacy version-1 payloads (three-tuples, no optional field) load unchanged.
        let legacy = br#"{"sources":{"version":1,"max_outputs":2,"max_edges":8,"outputs":[["mesh",["mesh.gltf"],["mesh.gltf.import.json"]]]}}"#;
        let parsed: SourcesWrap = serde_json::from_slice(legacy).unwrap();
        assert_eq!(parsed.sources.version, 1);
        assert_eq!(
            parsed.sources.outputs[0].attempted,
            vec![id("mesh.gltf.import.json")]
        );
        assert!(parsed.sources.outputs[0].optional.is_empty());
        let mut legacy_restored = parsed.sources.prepare(2, 8).unwrap();
        assert_eq!(
            legacy_restored.source_ids(),
            vec![id("mesh.gltf"), id("mesh.gltf.import.json")]
        );
        assert_eq!(
            legacy_restored.affected([id("mesh.gltf.import.json")]),
            vec![id("mesh")]
        );
        let mut legacy_failed = voxy_assets::ImportInputs::new(1, 4);
        let _ = legacy_failed.read(id("mesh.gltf"), |_, _| Err("missing".into()));
        legacy_restored
            .record(
                id("mesh"),
                &legacy_failed,
                voxy_assets::ImportOutcome::Failed,
            )
            .unwrap();
        assert!(
            legacy_restored
                .affected([id("mesh.gltf.import.json")])
                .is_empty()
        );
    }

    #[test]
    fn source_wire_omits_empty_optional_and_rejects_invalid_entries() {
        let state = SourceDependenciesCheckpoint {
            version: 2,
            max_outputs: 1,
            max_edges: 4,
            outputs: vec![SourceReadsCheckpoint {
                output: id("mesh"),
                published: vec![id("mesh.gltf")],
                attempted: vec![],
                optional: vec![],
            }],
        };
        let json = String::from_utf8(serde_json::to_vec(&SourcesWrap { sources: state }).unwrap())
            .unwrap();
        assert!(
            !json.contains("optional"),
            "empty optional list must preserve legacy bytes: {json}"
        );
        let malformed = [
            br#"{"sources":{"version":2,"max_outputs":2,"max_edges":8,"outputs":[["mesh",[],[]]],"optional":[["other",["x"]]]}}"#.as_slice(),
            br#"{"sources":{"version":2,"max_outputs":2,"max_edges":8,"outputs":[["mesh",[],[]]],"optional":[["mesh",["a"]],["mesh",["b"]]]}}"#.as_slice(),
        ];
        for bad in malformed {
            assert!(serde_json::from_slice::<SourcesWrap>(bad).is_err());
        }
    }
}
