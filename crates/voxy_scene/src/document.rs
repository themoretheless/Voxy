//! Versioned authoring documents. Runtime handles never form durable IDs.
use crate::{Component, NodeId, SceneGraph, SceneGraphError, Transform};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    any::TypeId,
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, OnceLock},
};

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[serde(transparent)]
pub struct ObjectId(pub String);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SceneObject {
    pub id: ObjectId,
    pub parent: Option<ObjectId>,
    pub name: String,
    pub active: bool,
    pub translation: [f32; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precise_translation_bits: Option<[u64; 3]>,
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    /// Keys are durable registered schema names, never Rust `TypeId` values.
    pub components: BTreeMap<String, Value>,
}
impl SceneObject {
    pub(crate) fn transform(&self) -> Transform {
        Transform {
            translation: Vec3::from_array(self.translation),
            rotation: Quat::from_array(self.rotation),
            scale: Vec3::from_array(self.scale),
        }
    }

    pub(crate) fn checked_precise_translation(&self) -> Result<Option<glam::DVec3>, DocumentError> {
        let Some(bits) = self.precise_translation_bits else {
            return Ok(None);
        };
        let precise = glam::DVec3::from_array(bits.map(f64::from_bits));
        if !precise.is_finite() || precise.as_vec3().to_array() != self.translation {
            return Err(DocumentError::Invalid(
                "inconsistent precise translation".into(),
            ));
        }
        Ok(Some(precise))
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SceneDocument {
    pub version: u32,
    pub objects: Vec<SceneObject>,
}
#[derive(Debug, thiserror::Error)]
#[error("scene document error: {self:?}")]
pub enum DocumentError {
    Json(serde_json::Error),
    Scene(SceneGraphError),
    Invalid(String),
}
impl From<serde_json::Error> for DocumentError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
impl From<SceneGraphError> for DocumentError {
    fn from(e: SceneGraphError) -> Self {
        Self::Scene(e)
    }
}

#[path = "allocation_checkpoint.rs"]
mod allocation;
pub use allocation::SceneAllocationCheckpoint;
#[path = "document/canonical_crc.rs"]
mod canonical_crc;

type ReferenceVisitor = Arc<dyn Fn(&Component) -> Vec<ObjectId> + Send + Sync>;
type ReferenceRemapper = Arc<
    dyn Fn(&mut Component, &BTreeMap<ObjectId, ObjectId>) -> Result<(), DocumentError>
        + Send
        + Sync,
>;
type Decoder = fn(Value) -> Result<Component, serde_json::Error>;
type Encoder = fn(&Component) -> Result<Value, DocumentError>;
#[derive(Clone)]
struct Codec {
    type_id: TypeId,
    decode: Decoder,
    encode: Encoder,
    encode_any: fn(&(dyn std::any::Any + Send + Sync)) -> Result<Value, DocumentError>,
    queue_insert: fn(
        crate::NodeId,
        Value,
    ) -> Result<Box<dyn crate::commands::ComponentChange>, serde_json::Error>,
    queue_remove: fn(crate::NodeId) -> Box<dyn crate::commands::ComponentChange>,
    references: ReferenceVisitor,
    remap: Option<ReferenceRemapper>,
    collections: BTreeMap<String, String>,
    collection_defaults: BTreeMap<String, Value>,
    default_value: Option<Value>,
}
impl std::fmt::Debug for Codec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Codec")
            .field("type_id", &self.type_id)
            .finish_non_exhaustive()
    }
}
#[derive(Clone)]
struct ComponentMigration {
    target_schema: String,
    transform: Arc<dyn Fn(Value) -> Result<Value, DocumentError> + Send + Sync>,
}

impl std::fmt::Debug for ComponentMigration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComponentMigration")
            .field("target_schema", &self.target_schema)
            .finish_non_exhaustive()
    }
}

/// Cloning retains the registered codec callbacks while copying schema metadata.
/// Registrations and collection declarations on a clone do not alter its source.
#[derive(Clone, Debug, Default)]
pub struct ComponentRegistry {
    codecs: BTreeMap<String, Codec>,
    migrations: BTreeMap<String, ComponentMigration>,
}
impl ComponentRegistry {
    pub(crate) fn queued_schema(&self, type_id: TypeId) -> Result<&str, DocumentError> {
        self.codecs
            .iter()
            .find(|(_, codec)| codec.type_id == type_id)
            .map(|(name, _)| name.as_str())
            .ok_or_else(|| DocumentError::Invalid("unregistered queued component".into()))
    }
    pub(crate) fn encode_queued(
        &self,
        type_id: TypeId,
        value: &(dyn std::any::Any + Send + Sync),
    ) -> Result<Value, DocumentError> {
        let name = self.queued_schema(type_id)?;
        (self.codecs[name].encode_any)(value)
    }
    pub(crate) fn restore_queued(
        &self,
        owner: crate::NodeId,
        name: &str,
        value: Option<&Value>,
    ) -> Result<Box<dyn crate::commands::ComponentChange>, DocumentError> {
        let codec = self
            .codecs
            .get(name)
            .ok_or_else(|| DocumentError::Invalid("unknown queued component schema".into()))?;
        if let Some(value) = value {
            self.validate_collections(name, value)?;
            Ok((codec.queue_insert)(owner, value.clone())?)
        } else {
            Ok((codec.queue_remove)(owner))
        }
    }

    /// Captures registered data components; unregistered runtime-only components
    /// remain owned by the live graph. The final document validates references.
    /// # Errors
    /// Rejects invalid node handles and component encoding failures.
    pub fn capture_registered_components(
        &self,
        scene: &SceneGraph,
        node: crate::NodeId,
    ) -> Result<BTreeMap<String, Value>, DocumentError> {
        let node = scene.node(node)?;
        self.codecs
            .iter()
            .filter_map(|(name, codec)| {
                node.components
                    .get(&codec.type_id)
                    .map(|component| (codec.encode)(component).map(|value| (name.clone(), value)))
            })
            .collect()
    }
    /// Copies registered durable components to another node using their codecs.
    /// Object references retain their original targets. Runtime-only components
    /// are not copied. Encoding/decoding completes before the destination changes.
    /// # Errors
    /// Rejects invalid node handles or component codec failures.
    pub fn copy_registered_components(
        &self,
        scene: &mut SceneGraph,
        source: crate::NodeId,
        destination: crate::NodeId,
    ) -> Result<(), DocumentError> {
        scene.node(destination)?;
        let values = self.capture_registered_components(scene, source)?;
        let decoded = values
            .into_iter()
            .map(|(name, value)| {
                let codec = &self.codecs[&name];
                (codec.decode)(value).map(|component| (codec.type_id, component))
            })
            .collect::<Result<Vec<_>, _>>()?;
        scene.bump_structure();
        let dest_node = scene.node_mut(destination)?;
        let mut added_types = Vec::with_capacity(decoded.len());
        for (type_id, component) in decoded {
            if dest_node.components.insert(type_id, component).is_none() {
                added_types.push(type_id);
            }
        }
        for type_id in added_types {
            scene.index_component_slot(type_id, destination.slot);
        }
        Ok(())
    }

    /// Register durable schema names such as `game.health.v1`. Register migrations
    /// explicitly when changing schemas. Components must store durable `ObjectId`
    /// references instead of runtime `NodeId` values.
    /// # Errors
    /// Rejects empty names, duplicate names and duplicate Rust types.
    pub fn register<T: Serialize + DeserializeOwned + Send + Sync + 'static>(
        &mut self,
        name: &str,
    ) -> Result<(), DocumentError> {
        if name.is_empty()
            || self.codecs.contains_key(name)
            || self.codecs.values().any(|c| c.type_id == TypeId::of::<T>())
        {
            return Err(DocumentError::Invalid(format!(
                "duplicate or empty component schema: {name}"
            )));
        }
        self.codecs.insert(
            name.to_owned(),
            Codec {
                type_id: TypeId::of::<T>(),
                decode: |value| {
                    Ok(Component(
                        Box::new(serde_json::from_value::<T>(value)?),
                        crate::next_component_revision(),
                    ))
                },
                encode_any: |value| {
                    let value = value
                        .downcast_ref::<T>()
                        .ok_or_else(|| DocumentError::Invalid("component type mismatch".into()))?;
                    Ok(serde_json::to_value(value)?)
                },
                queue_insert: |owner, value| {
                    serde_json::from_value::<T>(value)
                        .map(|value| crate::commands::decoded_insert(owner, value))
                },
                queue_remove: crate::commands::decoded_remove::<T>,
                references: Arc::new(|_| Vec::new()),
                remap: None,
                collections: BTreeMap::new(),
                collection_defaults: BTreeMap::new(),
                default_value: None,
                encode: |component| {
                    let value = component
                        .0
                        .downcast_ref::<T>()
                        .ok_or_else(|| DocumentError::Invalid("component type mismatch".into()))?;
                    Ok(serde_json::to_value(value)?)
                },
            },
        );
        Ok(())
    }

    /// Returns all registered durable component schema names in deterministic sorted order.
    pub fn schemas(&self) -> impl ExactSizeIterator<Item = &str> {
        self.codecs.keys().map(String::as_str)
    }

    /// Registers a component type along with `T::default()` as its authoring template.
    /// # Errors
    /// Rejects duplicate names/types or default serialization errors.
    pub fn register_with_default<
        T: Serialize + DeserializeOwned + Default + Send + Sync + 'static,
    >(
        &mut self,
        name: &str,
    ) -> Result<(), DocumentError> {
        self.register::<T>(name)?;
        let default_json = serde_json::to_value(T::default())?;
        self.set_schema_default(name, default_json)
    }

    /// Sets a validated authoring template JSON payload for an already-registered schema.
    /// # Errors
    /// Rejects unknown schemas or payloads rejected by the schema's codec/collection rules.
    pub fn set_schema_default(&mut self, schema: &str, value: Value) -> Result<(), DocumentError> {
        self.validate_collections(schema, &value)?;
        let codec = self
            .codecs
            .get_mut(schema)
            .ok_or_else(|| DocumentError::Invalid(format!("unknown component schema: {schema}")))?;
        (codec.decode)(value.clone())?;
        codec.default_value = Some(value);
        Ok(())
    }

    /// Produces a codec-validated JSON payload for `schema`, using an explicit default when
    /// configured or deterministic serde shape synthesis for arbitrary registered structs/scalars.
    #[must_use]
    pub fn default_component_json(&self, schema: &str) -> Option<Value> {
        let codec = self.codecs.get(schema)?;
        if let Some(val) = &codec.default_value {
            return Some(val.clone());
        }
        for scalar in [
            Value::Object(serde_json::Map::new()),
            Value::Null,
            Value::from(0),
            Value::from(1),
            Value::Bool(false),
            Value::String(String::new()),
            Value::String("default".into()),
            Value::Array(Vec::new()),
        ] {
            if (codec.decode)(scalar.clone()).is_ok()
                && self.validate_collections(schema, &scalar).is_ok()
            {
                return Some(scalar);
            }
        }
        synthesize_object_for_codec(self, schema, codec)
    }
    /// Declares an array of objects whose string member is a durable item ID.
    /// Declaration is explicit: ordinary vectors and arrays remain atomic.
    /// # Errors
    /// Rejects unknown codecs, overlapping paths, invalid paths and quotas.
    pub fn declare_identified_collection(
        &mut self,
        schema: &str,
        path: &str,
        identity_member: &str,
    ) -> Result<(), DocumentError> {
        let codec = self
            .codecs
            .get_mut(schema)
            .ok_or_else(|| DocumentError::Invalid("unknown collection schema".into()))?;
        if identity_member.is_empty()
            || identity_member.len() > 256
            || path.len() > 1024
            || (!path.is_empty() && !path.starts_with('/'))
            || path.split('/').count() > 33
            || codec.collections.len() >= 16
            || codec.collections.keys().any(|other| {
                other == path
                    || path.starts_with(&format!("{other}/"))
                    || other.starts_with(&format!("{path}/"))
            })
        {
            return Err(DocumentError::Invalid(
                "invalid or overlapping collection declaration".into(),
            ));
        }
        // Validate escape sequences through the existing member pointer decoder.
        if !path.is_empty() {
            for part in path[1..].split('/') {
                let mut chars = part.chars();
                while let Some(character) = chars.next() {
                    if character == '~' && !matches!(chars.next(), Some('0' | '1')) {
                        return Err(DocumentError::Invalid(
                            "invalid collection pointer escape".into(),
                        ));
                    }
                }
            }
        }
        codec
            .collections
            .insert(path.into(), identity_member.into());
        Ok(())
    }
    /// Supplies new-item data for an already declared collection. Identity is
    /// supplied separately when creating each item. Final scene validation still
    /// checks the concrete component and any object references.
    /// # Errors
    /// Rejects undeclared collections, non-object or oversized templates.
    pub fn set_collection_default(
        &mut self,
        schema: &str,
        path: &str,
        mut value: Value,
    ) -> Result<(), DocumentError> {
        let codec = self
            .codecs
            .get_mut(schema)
            .ok_or_else(|| DocumentError::Invalid("unknown collection schema".into()))?;
        let key = codec
            .collections
            .get(path)
            .ok_or_else(|| DocumentError::Invalid("undeclared collection default".into()))?;
        let members = value
            .as_object_mut()
            .ok_or_else(|| DocumentError::Invalid("collection default must be an object".into()))?;
        members.remove(key);
        if serde_json::to_vec(&value)?.len() > 65_536 {
            return Err(DocumentError::Invalid(
                "collection default byte limit exceeded".into(),
            ));
        }
        codec.collection_defaults.insert(path.into(), value);
        Ok(())
    }
    /// Creates item data from codec defaults and a caller-owned durable identity.
    /// # Errors
    /// Rejects missing defaults or empty/oversized identities. Component validity
    /// is checked when the item is inserted into its complete scene context.
    pub fn new_collection_item(
        &self,
        schema: &str,
        path: &str,
        id: &str,
    ) -> Result<Value, DocumentError> {
        if id.is_empty() || id.len() > 256 {
            return Err(DocumentError::Invalid(
                "invalid new collection identity".into(),
            ));
        }
        let codec = self
            .codecs
            .get(schema)
            .ok_or_else(|| DocumentError::Invalid("unknown collection schema".into()))?;
        let key = codec
            .collections
            .get(path)
            .ok_or_else(|| DocumentError::Invalid("undeclared collection".into()))?;
        let mut value = codec
            .collection_defaults
            .get(path)
            .ok_or_else(|| DocumentError::Invalid("collection has no new-item defaults".into()))?
            .clone();
        value
            .as_object_mut()
            .ok_or_else(|| DocumentError::Invalid("invalid collection default".into()))?
            .insert(key.clone(), Value::String(id.into()));
        Ok(value)
    }
    /// Declared collection paths and their string identity members for a codec.
    /// # Errors
    /// Rejects an unknown component schema.
    pub fn identified_collections(
        &self,
        schema: &str,
    ) -> Result<&BTreeMap<String, String>, DocumentError> {
        Ok(&self
            .codecs
            .get(schema)
            .ok_or_else(|| DocumentError::Invalid("unknown collection schema".into()))?
            .collections)
    }
    fn validate_collections(&self, schema: &str, value: &Value) -> Result<(), DocumentError> {
        for (path, key) in self.identified_collections(schema)? {
            let mut candidate = value.clone();
            let collection = if path.is_empty() {
                &mut candidate
            } else {
                crate::prefab_document::member_mut(&mut candidate, path)?
            };
            crate::collection_override::indexed(collection, key)?;
        }
        Ok(())
    }
    /// Registers a schema with an explicit visitor for internal object references.
    /// All returned IDs must exist in the loaded document.
    /// # Errors
    /// Uses the same registration checks as register.
    pub fn register_with_references<T: Serialize + DeserializeOwned + Send + Sync + 'static>(
        &mut self,
        name: &str,
        references: fn(&T) -> Vec<ObjectId>,
    ) -> Result<(), DocumentError> {
        self.register::<T>(name)?;
        self.codecs
            .get_mut(name)
            .ok_or_else(|| DocumentError::Invalid("registered codec missing".into()))?
            .references = Arc::new(move |component| {
            component
                .0
                .downcast_ref::<T>()
                .map_or_else(Vec::new, references)
        });
        Ok(())
    }
    /// Registers typed reference discovery and rewriting for prefab instances.
    /// Only `ObjectId` fields declared by this codec are rewritten; ordinary strings
    /// and external asset identifiers are untouched.
    /// # Errors
    /// Rejects duplicate/empty schemas using the ordinary registry checks.
    pub fn register_with_reference_remap<
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
    >(
        &mut self,
        name: &str,
        references: fn(&T) -> Vec<ObjectId>,
        remap: fn(&mut T, &BTreeMap<ObjectId, ObjectId>),
    ) -> Result<(), DocumentError> {
        self.register_with_references::<T>(name, references)?;
        self.codecs
            .get_mut(name)
            .ok_or_else(|| DocumentError::Invalid("registered codec missing".into()))?
            .remap = Some(Arc::new(move |component, ids| {
            let value = component
                .0
                .downcast_mut::<T>()
                .ok_or_else(|| DocumentError::Invalid("decoded component type mismatch".into()))?;
            remap(value, ids);
            Ok(())
        }));
        Ok(())
    }

    pub(crate) fn contains_schema(&self, name: &str) -> bool {
        self.codecs.contains_key(name)
    }

    pub(crate) fn remap_value(
        &self,
        name: &str,
        value: &Value,
        ids: &BTreeMap<ObjectId, ObjectId>,
    ) -> Result<Value, DocumentError> {
        self.validate_collections(name, value)?;
        let codec = self
            .codecs
            .get(name)
            .ok_or_else(|| DocumentError::Invalid(format!("unknown schema {name}")))?;
        let mut component = (codec.decode)(value.clone())?;
        let before = (codec.references)(&component);
        let expected: Vec<_> = before
            .iter()
            .map(|id| ids.get(id).unwrap_or(id).clone())
            .collect();
        if before != expected {
            let remap = codec.remap.as_ref().ok_or_else(|| {
                DocumentError::Invalid(format!(
                    "schema {name} has instance references but no reference remapper"
                ))
            })?;
            remap(&mut component, ids)?;
            if (codec.references)(&component) != expected {
                return Err(DocumentError::Invalid(format!(
                    "schema {name} did not remap its declared references"
                )));
            }
        }
        let encoded = (codec.encode)(&component)?;
        self.validate_collections(name, &encoded)?;
        Ok(encoded)
    }

    /// Registers a migration hook upgrading `legacy_schema` payloads into `target_schema`.
    /// Chained migrations (`v1 -> v2 -> v3`) are supported up to 16 hops; cycles and active schema collisions are rejected.
    /// # Errors
    /// Rejects empty/identical names, registered active codecs, duplicates, or cycles.
    pub fn register_migration(
        &mut self,
        legacy_schema: &str,
        target_schema: &str,
        transform: impl Fn(Value) -> Result<Value, DocumentError> + Send + Sync + 'static,
    ) -> Result<(), DocumentError> {
        if legacy_schema.is_empty()
            || target_schema.is_empty()
            || legacy_schema == target_schema
            || self.codecs.contains_key(legacy_schema)
            || self.migrations.contains_key(legacy_schema)
        {
            return Err(DocumentError::Invalid(format!(
                "invalid or conflicting component migration {legacy_schema} -> {target_schema}"
            )));
        }
        let mut cursor = target_schema;
        for _ in 0..16 {
            if cursor == legacy_schema {
                return Err(DocumentError::Invalid(format!(
                    "cyclic component migration involving {legacy_schema}"
                )));
            }
            if let Some(next) = self.migrations.get(cursor) {
                cursor = next.target_schema.as_str();
            } else {
                self.migrations.insert(
                    legacy_schema.to_owned(),
                    ComponentMigration {
                        target_schema: target_schema.to_owned(),
                        transform: Arc::new(transform),
                    },
                );
                return Ok(());
            }
        }
        Err(DocumentError::Invalid(format!(
            "component migration chain exceeds 16 hops for {legacy_schema}"
        )))
    }

    fn resolve_target_schema(&self, legacy_schema: &str) -> Result<Option<String>, DocumentError> {
        let Some(mut entry) = self.migrations.get(legacy_schema) else {
            return Ok(None);
        };
        let mut target = entry.target_schema.clone();
        for _ in 0..16 {
            if let Some(next) = self.migrations.get(&target) {
                entry = next;
                target.clone_from(&entry.target_schema);
            } else {
                if !self.codecs.contains_key(&target) {
                    return Err(DocumentError::Invalid(format!(
                        "migrated target schema {target} is not registered"
                    )));
                }
                return Ok(Some(target));
            }
        }
        Err(DocumentError::Invalid(format!(
            "component migration chain exceeds 16 hops for {legacy_schema}"
        )))
    }

    fn resolve_migration(
        &self,
        legacy_schema: &str,
        mut payload: Value,
    ) -> Result<Option<(String, Value)>, DocumentError> {
        let Some(mut entry) = self.migrations.get(legacy_schema) else {
            return Ok(None);
        };
        for _ in 0..16 {
            payload = (entry.transform)(payload)?;
            let target = entry.target_schema.clone();
            if let Some(next) = self.migrations.get(&target) {
                entry = next;
            } else {
                if !self.codecs.contains_key(&target) {
                    return Err(DocumentError::Invalid(format!(
                        "migrated target schema {target} is not registered"
                    )));
                }
                return Ok(Some((target, payload)));
            }
        }
        Err(DocumentError::Invalid(format!(
            "component migration chain exceeds 16 hops for {legacy_schema}"
        )))
    }

    /// Migrates any legacy component entries in `components`, returning how many entries were upgraded.
    /// # Errors
    /// Rejects conflicting migrated targets, cyclic/incomplete chains, or failing payload transformers.
    pub fn migrate_component_map(
        &self,
        components: &mut BTreeMap<String, Value>,
    ) -> Result<usize, DocumentError> {
        if self.migrations.is_empty() || components.is_empty() {
            return Ok(0);
        }
        let mut upgraded = 0usize;
        let mut out = BTreeMap::new();
        for (schema, value) in std::mem::take(components) {
            if let Some((target, next)) = self.resolve_migration(&schema, value.clone())? {
                if out.insert(target.clone(), next).is_some() {
                    return Err(DocumentError::Invalid(format!(
                        "conflicting migrated component {target}"
                    )));
                }
                upgraded += 1;
            } else if out.insert(schema.clone(), value).is_some() {
                return Err(DocumentError::Invalid(format!(
                    "conflicting migrated component {schema}"
                )));
            }
        }
        *components = out;
        Ok(upgraded)
    }

    /// Migrates whole-component overrides in an `ObjectOverride`, returning how many overrides were upgraded.
    /// # Errors
    /// Rejects legacy schemas inside partial member/collection overrides or conflicting migrated targets.
    pub fn migrate_override_components(
        &self,
        overrides: &mut crate::ObjectOverride,
    ) -> Result<usize, DocumentError> {
        if self.migrations.is_empty() {
            return Ok(0);
        }
        for schema in overrides
            .component_members
            .keys()
            .chain(overrides.component_collections.keys())
        {
            if self.migrations.contains_key(schema) {
                return Err(DocumentError::Invalid(format!(
                    "legacy component {schema} cannot use partial member or collection overrides"
                )));
            }
        }
        let mut upgraded = 0usize;
        let mut out = BTreeMap::new();
        for (schema, maybe_value) in std::mem::take(&mut overrides.components) {
            match maybe_value {
                Some(value) => {
                    if let Some((target, next)) = self.resolve_migration(&schema, value.clone())? {
                        if out.insert(target.clone(), Some(next)).is_some() {
                            return Err(DocumentError::Invalid(format!(
                                "conflicting migrated override component {target}"
                            )));
                        }
                        upgraded += 1;
                    } else if out.insert(schema.clone(), Some(value)).is_some() {
                        return Err(DocumentError::Invalid(format!(
                            "conflicting migrated override component {schema}"
                        )));
                    }
                }
                None => {
                    let key = if let Some(target) = self.resolve_target_schema(&schema)? {
                        upgraded += 1;
                        target
                    } else {
                        schema
                    };
                    if out.insert(key.clone(), None).is_some() {
                        return Err(DocumentError::Invalid(format!(
                            "conflicting migrated override removal {key}"
                        )));
                    }
                }
            }
        }
        overrides.components = out;
        Ok(upgraded)
    }
}

/// A fully loaded world owns the mapping between durable IDs and runtime handles.
#[derive(Debug)]
pub struct LoadedScene {
    pub graph: SceneGraph,
    ids: BTreeMap<ObjectId, NodeId>,
}
impl LoadedScene {
    #[must_use]
    pub fn resolve(&self, id: &ObjectId) -> Option<NodeId> {
        self.ids
            .get(id)
            .copied()
            .filter(|id| self.graph.node(*id).is_ok())
    }
    /// Maps a live runtime handle back to its durable authoring identity.
    #[must_use]
    pub fn identity(&self, node: NodeId) -> Option<&ObjectId> {
        self.graph.node(node).ok()?;
        self.ids
            .iter()
            .find_map(|(id, candidate)| (*candidate == node).then_some(id))
    }

    /// Resolve an identity reserved by this scene, including retired objects.
    /// A retired result is a non-live history token; it never authorizes scene access.
    #[must_use]
    pub fn reserved_node(&self, id: &ObjectId) -> Option<NodeId> {
        self.ids.get(id).copied()
    }
    #[must_use]
    pub fn reserved_identity(&self, node: NodeId) -> Option<&ObjectId> {
        self.ids
            .iter()
            .find_map(|(id, candidate)| (*candidate == node).then_some(id))
    }

    /// Assigns a durable identity to a newly created live object.
    /// # Errors
    /// Rejects stale handles, empty/duplicate IDs and already identified objects.
    pub fn identify(&mut self, node: NodeId, id: ObjectId) -> Result<(), DocumentError> {
        self.graph.node(node)?;
        if id.0.is_empty()
            || self.ids.contains_key(&id)
            || self.ids.values().any(|existing| *existing == node)
        {
            return Err(DocumentError::Invalid(
                "duplicate or empty object identity".into(),
            ));
        }
        self.ids.insert(id, node);
        Ok(())
    }

    /// Captures all live objects. Newly spawned objects need an explicit durable ID.
    /// # Errors
    /// Rejects unmapped objects and unregistered components rather than losing data.
    pub fn capture(&self, registry: &ComponentRegistry) -> Result<SceneDocument, DocumentError> {
        self.checkpoint_view().capture(registry)
    }
    pub fn checkpoint_view(&self) -> SceneCheckpointView<'_> {
        SceneCheckpointView {
            graph: &self.graph,
            ids: std::borrow::Cow::Borrowed(&self.ids),
            reverse: OnceLock::new(),
            mirror: None,
        }
    }
}
/// Read-only capture adapter for hosts that own their graph and identity index separately.
/// It never moves/clones the graph or changes handles while capturing state.
#[derive(Debug)]
pub struct SceneCheckpointView<'a> {
    pub graph: &'a SceneGraph,
    pub(crate) ids: std::borrow::Cow<'a, BTreeMap<ObjectId, NodeId>>,
    // Durable IDs include retired objects. Never key on a bare slot, which
    // can be reused by a later generation of the same scene.
    reverse: OnceLock<HashMap<NodeId, Cow<'a, ObjectId>>>,
    mirror: Option<ComponentMirror<'a>>,
}
#[derive(Debug)]
struct ComponentMirror<'a> {
    graph: &'a SceneGraph,
    ty: TypeId,
    insertions: u64,
}
impl<'a> SceneCheckpointView<'a> {
    pub fn new(
        graph: &'a SceneGraph,
        bindings: impl IntoIterator<Item = (ObjectId, NodeId)>,
    ) -> Result<Self, DocumentError> {
        let mut ids = BTreeMap::new();
        let mut nodes = HashMap::with_capacity(graph.len());
        for (id, node) in bindings {
            if id.0.is_empty()
                || !graph.owns_handle(node)
                || (!graph.is_history_handle(node) && node.slot >= graph.slots.len())
                || nodes.insert(node, Cow::Owned(id.clone())).is_some()
                || ids.insert(id, node).is_some()
            {
                return Err(DocumentError::Invalid(
                    "invalid checkpoint identity index".into(),
                ));
            }
        }
        let view = Self {
            graph,
            ids: std::borrow::Cow::Owned(ids),
            reverse: OnceLock::from(nodes),
            mirror: None,
        };
        for (node, _, _) in graph.nodes() {
            if !view.reverse_index().contains_key(&node) {
                return Err(DocumentError::Invalid(
                    "unmapped live checkpoint object".into(),
                ));
            }
        }
        Ok(view)
    }
    /// Omit a host cache that can be rebuilt exactly from a durable component.
    /// Each owner must receive one cache insertion at load. Omit this local
    /// increment from the saved structure revision so restore is idempotent.
    /// The graph is borrowed immutably from validation through capture. Other
    /// components and pending commands still require their usual codecs.
    /// # Errors
    /// Rejects incomplete or inconsistent pairs and repeated projections.
    pub fn with_component_mirror<Cache: Send + Sync + 'static, Data: Send + Sync + 'static>(
        mut self,
        matches: impl Fn(&Cache, &Data) -> bool,
    ) -> Result<Self, DocumentError> {
        if self.mirror.is_some() || TypeId::of::<Cache>() == TypeId::of::<Data>() {
            return Err(DocumentError::Invalid("ambiguous checkpoint mirror".into()));
        }
        let mut insertions = 0;
        for (node, _, _) in self.graph.nodes() {
            match (
                self.graph.component::<Cache>(node)?,
                self.graph.component::<Data>(node)?,
            ) {
                (None, None) => {}
                (Some(cache), Some(value)) if matches(cache, value) => insertions += 1,
                _ => return Err(DocumentError::Invalid("checkpoint mirror mismatch".into())),
            }
        }
        self.mirror = Some(ComponentMirror {
            ty: TypeId::of::<Cache>(),
            graph: self.graph,
            insertions,
        });
        Ok(self)
    }
    fn reverse_index(&self) -> &HashMap<NodeId, Cow<'a, ObjectId>> {
        self.reverse.get_or_init(|| match &self.ids {
            Cow::Borrowed(ids) => ids
                .iter()
                .map(|(id, node)| (*node, Cow::Borrowed(id)))
                .collect(),
            Cow::Owned(ids) => ids
                .iter()
                .map(|(id, node)| (*node, Cow::Owned(id.clone())))
                .collect(),
        })
    }

    pub fn resolve(&self, id: &ObjectId) -> Option<NodeId> {
        self.ids
            .get(id)
            .copied()
            .filter(|node| self.graph.node(*node).is_ok())
    }
    pub fn identity(&self, node: NodeId) -> Option<&ObjectId> {
        self.graph.node(node).ok()?;
        self.reverse_index().get(&node).map(AsRef::as_ref)
    }
    /// Reserved identities include non-live history tokens. Gameplay must use resolve.
    pub fn reserved_node(&self, id: &ObjectId) -> Option<NodeId> {
        self.ids.get(id).copied()
    }
    pub fn reserved_identity(&self, node: NodeId) -> Option<&ObjectId> {
        self.reverse_index().get(&node).map(AsRef::as_ref)
    }
    /// Durable identity bindings in this view, including retired history tokens.
    pub fn bindings(&self) -> impl Iterator<Item = (&ObjectId, &NodeId)> + '_ {
        self.ids.iter()
    }
    fn verified_mirror(&self) -> Result<Option<&ComponentMirror<'a>>, DocumentError> {
        // The public graph field may have been rebound since validation.
        if let Some(mirror) = &self.mirror
            && !std::ptr::eq(mirror.graph, self.graph)
        {
            return Err(DocumentError::Invalid(
                "checkpoint mirror graph changed".into(),
            ));
        }
        Ok(self.mirror.as_ref())
    }
    pub fn capture(&self, registry: &ComponentRegistry) -> Result<SceneDocument, DocumentError> {
        let mirror = self.verified_mirror()?.map(|m| m.ty);
        // The identity map already traverses objects in canonical order.
        // History can reserve non-live IDs. Only emit live nodes and require
        // exact coverage so an unmapped spawn cannot silently disappear.
        let mut objects = Vec::with_capacity(self.graph.len());
        for (id, &node_id) in self.ids.iter() {
            let Ok(node) = self.graph.node(node_id) else {
                continue;
            };
            let local = node.local;
            let mut components = BTreeMap::new();
            for (type_id, component) in &node.components {
                if Some(*type_id) == mirror {
                    continue;
                }
                let (name, codec) = registry
                    .codecs
                    .iter()
                    .find(|(_, codec)| codec.type_id == *type_id)
                    .ok_or_else(|| {
                        DocumentError::Invalid(format!("unregistered component on {}", id.0))
                    })?;
                for target in (codec.references)(component) {
                    if self.resolve(&target).is_none() {
                        return Err(DocumentError::Invalid(format!(
                            "missing component reference {}",
                            target.0
                        )));
                    }
                }
                components.insert(name.clone(), (codec.encode)(component)?);
            }
            objects.push(SceneObject {
                id: id.clone(),
                parent: node
                    .parent
                    .map(|p| {
                        self.identity(p)
                            .cloned()
                            .ok_or_else(|| DocumentError::Invalid("unmapped parent".into()))
                    })
                    .transpose()?,
                name: node.name.clone(),
                active: node.active,
                translation: local.translation.to_array(),
                precise_translation_bits: node
                    .precise_translation
                    .map(|value| value.to_array().map(f64::to_bits)),
                rotation: local.rotation.to_array(),
                scale: local.scale.to_array(),
                components,
            });
        }
        if objects.len() != self.graph.len() {
            return Err(DocumentError::Invalid("unmapped live object".into()));
        }
        Ok(SceneDocument {
            version: SceneDocument::CURRENT_VERSION,
            objects,
        })
    }
}

impl SceneDocument {
    pub const MIN_SUPPORTED_VERSION: u32 = 1;
    pub const CURRENT_VERSION: u32 = 1;

    /// # Errors
    /// Rejects malformed JSON and unknown top-level/object fields.
    pub fn from_json(text: &str) -> Result<Self, DocumentError> {
        Ok(serde_json::from_str(text)?)
    }

    /// Parses, upgrades document envelope version, and migrates registered component payloads.
    /// # Errors
    /// Rejects unsupported versions, missing migration steps, invalid schemas, or conflicts.
    pub fn from_json_migrated(
        text: &str,
        registry: &ComponentRegistry,
    ) -> Result<(Self, crate::SceneMigrationReport), DocumentError> {
        Self::from_json_migrated_with_chain(
            text,
            registry,
            &crate::DocumentMigrationChain::scene_builtin(),
        )
    }

    /// Parses, upgrades with a caller-supplied document migration chain, and migrates component payloads.
    /// # Errors
    /// Rejects unsupported versions, missing migration steps, invalid schemas, or conflicts.
    pub fn from_json_migrated_with_chain(
        text: &str,
        registry: &ComponentRegistry,
        chain: &crate::DocumentMigrationChain,
    ) -> Result<(Self, crate::SceneMigrationReport), DocumentError> {
        let (raw, original_version, target_version) = chain.upgrade_json(text)?;
        let mut doc: Self = serde_json::from_value(raw)?;
        let mut migrated_components = 0usize;
        for object in &mut doc.objects {
            migrated_components += registry.migrate_component_map(&mut object.components)?;
        }
        Ok((
            doc,
            crate::SceneMigrationReport {
                original_version,
                target_version,
                migrated_components,
            },
        ))
    }

    /// # Errors
    /// Returns JSON serialization errors.
    pub fn to_json(&self) -> Result<String, DocumentError> {
        for object in &self.objects {
            object.transform().matrix()?;
            object.checked_precise_translation()?;
        }
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Computes `crc32c(self.to_json()?.as_bytes())` via zero-allocation streaming and
    /// multi-threaded chunk combining without materializing a JSON `String`.
    /// # Errors
    /// Propagates transform validation or serialization failures.
    pub fn canonical_json_crc32c(&self) -> Result<u32, DocumentError> {
        canonical_crc::compute(self)
    }

    /// Loads into a privately staged graph. Failure never changes an existing world.
    /// Order of objects in the file does not constrain parenting.
    /// # Errors
    /// Rejects unsupported versions, duplicate/empty IDs, missing parents, cycles,
    /// invalid transforms, capacity overflow and unknown/malformed components.
    pub fn load(
        &self,
        registry: &ComponentRegistry,
        capacity: usize,
    ) -> Result<LoadedScene, DocumentError> {
        if self.version != Self::CURRENT_VERSION {
            return Err(DocumentError::Invalid(format!(
                "unsupported scene version {}",
                self.version
            )));
        }
        if self.objects.len() > capacity {
            return Err(SceneGraphError::Capacity.into());
        }
        let mut unique = HashSet::new();
        for object in &self.objects {
            if object.id.0.is_empty() || !unique.insert(&object.id) {
                return Err(DocumentError::Invalid(
                    "empty or duplicate object ID".into(),
                ));
            }
        }
        let mut graph = SceneGraph::new(capacity);
        let mut ids = BTreeMap::new();
        for object in &self.objects {
            let id = graph.spawn(None, object.transform())?;
            if let Some(precise) = object.checked_precise_translation()? {
                graph.set_precise_translation(id, precise)?;
            }
            graph.set_name(id, object.name.clone())?;
            graph.set_active(id, object.active)?;
            for (name, value) in &object.components {
                registry.validate_collections(name, value)?;
                let codec = registry
                    .codecs
                    .get(name)
                    .ok_or_else(|| DocumentError::Invalid(format!("unknown schema {name}")))?;
                let component = (codec.decode)(value.clone())?;
                if !codec.collections.is_empty() {
                    registry.validate_collections(name, &(codec.encode)(&component)?)?;
                }
                if graph
                    .node_mut(id)?
                    .components
                    .insert(codec.type_id, component)
                    .is_none()
                {
                    graph.index_component_slot(codec.type_id, id.slot);
                }
            }
            ids.insert(object.id.clone(), id);
        }
        for node in graph.slots.iter().filter_map(|slot| slot.node.as_ref()) {
            for codec in registry.codecs.values() {
                if let Some(component) = node.components.get(&codec.type_id) {
                    for target in (codec.references)(component) {
                        if !ids.contains_key(&target) {
                            return Err(DocumentError::Invalid(format!(
                                "missing component reference {}",
                                target.0
                            )));
                        }
                    }
                }
            }
        }
        for object in &self.objects {
            if let Some(parent) = &object.parent {
                let parent = ids.get(parent).copied().ok_or_else(|| {
                    DocumentError::Invalid(format!("missing parent {}", parent.0))
                })?;
                graph.reparent(ids[&object.id], Some(parent))?;
            }
        }
        Ok(LoadedScene { graph, ids })
    }
}

fn synthesize_object_for_codec(
    registry: &ComponentRegistry,
    schema: &str,
    codec: &Codec,
) -> Option<Value> {
    let mut map = serde_json::Map::new();
    for _ in 0..32 {
        let candidate = Value::Object(map.clone());
        match (codec.decode)(candidate.clone()) {
            Ok(_) if registry.validate_collections(schema, &candidate).is_ok() => {
                return Some(candidate);
            }
            Ok(_) => return None,
            Err(err) => {
                let msg = err.to_string();
                if let Some(rest) = msg.split("missing field `").nth(1)
                    && let Some((field, _)) = rest.split_once('`')
                {
                    map.insert(field.to_owned(), Value::Null);
                    continue;
                }
                if msg.contains("invalid type: null")
                    && let Some(null_key) = map
                        .iter()
                        .find(|(_, v)| v.is_null())
                        .map(|(k, _)| k.clone())
                {
                    let replacement = guess_value_from_serde_error(&msg);
                    map.insert(null_key, replacement);
                    continue;
                }
                return None;
            }
        }
    }
    None
}

fn guess_value_from_serde_error(msg: &str) -> Value {
    if msg.contains("expected a boolean") {
        Value::Bool(false)
    } else if msg.contains("expected a string") || msg.contains("expected &str") {
        Value::String("default".into())
    } else if msg.contains("expected a sequence") {
        Value::Array(Vec::new())
    } else if msg.contains("expected struct") || msg.contains("expected a map") {
        Value::Object(serde_json::Map::new())
    } else {
        Value::from(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct Target {
        health: u32,
        target: ObjectId,
    }
    fn object(id: &str, parent: Option<&str>) -> SceneObject {
        SceneObject {
            id: ObjectId(id.into()),
            parent: parent.map(|p| ObjectId(p.into())),
            name: id.into(),
            active: true,
            translation: [1.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: BTreeMap::new(),
        }
    }
    #[test]
    fn checkpoint_mirror_only_omits_validated_pairs_on_the_borrowed_graph() {
        #[derive(Debug)]
        struct Cache(String);
        let mut registry = ComponentRegistry::default();
        registry.register::<String>("model.v1").unwrap();
        let doc = SceneDocument {
            version: 1,
            objects: vec![object("root", None)],
        };
        let mut scene = doc.load(&registry, 1).unwrap();
        let node = scene.resolve(&ObjectId("root".into())).unwrap();
        let project = |cache: &Cache, data: &String| cache.0 == *data;
        let mut source = doc.load(&registry, 1).unwrap();
        let source_node = source.resolve(&ObjectId("root".into())).unwrap();
        for id in ["planet", "ship"] {
            source
                .graph
                .insert_component(source_node, id.to_owned())
                .unwrap();
        }
        scene
            .graph
            .insert_component(node, Cache("ship".into()))
            .unwrap();
        assert!(
            scene
                .checkpoint_view()
                .with_component_mirror(project)
                .is_err()
        );
        scene
            .graph
            .insert_component(node, "planet".to_owned())
            .unwrap();
        assert!(
            scene
                .checkpoint_view()
                .with_component_mirror(project)
                .is_err()
        );
        scene
            .graph
            .insert_component(node, "ship".to_owned())
            .unwrap();
        assert!(scene.capture(&registry).is_err());
        let mut view = scene
            .checkpoint_view()
            .with_component_mirror(project)
            .unwrap();
        let projected = view.capture(&registry).unwrap();
        assert_eq!(
            view.allocation_checkpoint(4096).unwrap(),
            source.allocation_checkpoint(4096).unwrap()
        );
        assert_eq!(
            scene.graph.structure_revision(),
            source.graph.structure_revision() + 1
        );
        assert_eq!(projected.objects[0].components["model.v1"], "ship");
        assert_eq!(projected.objects[0].components.len(), 1);
        assert!(view.capture(&ComponentRegistry::default()).is_err());
        let other = doc.load(&registry, 1).unwrap();
        view.graph = &other.graph;
        assert!(view.capture(&registry).is_err());
        assert!(view.allocation_checkpoint(4096).is_err());
        scene.graph.insert_component(node, 7_u32).unwrap();
        let view = scene
            .checkpoint_view()
            .with_component_mirror(project)
            .unwrap();
        assert!(view.capture(&registry).is_err());
        assert_eq!(
            scene.graph.component::<Cache>(node).unwrap().unwrap().0,
            "ship"
        );
    }
    #[test]
    fn precise_translation_survives_document_capture_and_reload() {
        let registry = ComponentRegistry::default();
        let id = ObjectId("root".into());
        let original = SceneDocument {
            version: 1,
            objects: vec![object("root", None)],
        };
        let mut loaded = original.load(&registry, 1).unwrap();
        let node = loaded.resolve(&id).unwrap();
        let position = glam::DVec3::new(1., -260.1952625000003, 0.);
        loaded
            .graph
            .set_precise_translation(node, position)
            .unwrap();
        let saved = loaded.capture(&registry).unwrap().to_json().unwrap();
        let decoded = SceneDocument::from_json(&saved).unwrap();
        let restored = decoded.load(&registry, 1).unwrap();
        let node = restored.resolve(&id).unwrap();
        assert_eq!(
            restored
                .graph
                .local_translation_f64(node)
                .unwrap()
                .to_array()
                .map(f64::to_bits),
            position.to_array().map(f64::to_bits)
        );

        let mut inconsistent = decoded;
        inconsistent.objects[0].translation[1] = 0.;
        assert!(inconsistent.load(&registry, 1).is_err());
    }

    #[test]
    fn cloned_registry_preserves_custom_reference_codecs_and_isolates_schema_edits() {
        let mut original = ComponentRegistry::default();
        original
            .register_with_reference_remap::<Target>(
                "game.target",
                |value| vec![value.target.clone()],
                |value, ids| {
                    if let Some(target) = ids.get(&value.target) {
                        value.target = target.clone();
                    }
                },
            )
            .unwrap();
        original.register::<Value>("game.collection").unwrap();
        original
            .declare_identified_collection("game.collection", "/items", "id")
            .unwrap();
        original
            .set_collection_default("game.collection", "/items", serde_json::json!({"health":1}))
            .unwrap();
        let mut checkpoint = original.clone();
        checkpoint.register::<u64>("runtime.only").unwrap();
        let value = serde_json::json!({"health":75,"target":"root"});
        let mapping = [(ObjectId("root".into()), ObjectId("instance/root".into()))].into();
        for registry in [&original, &checkpoint] {
            assert_eq!(
                registry
                    .remap_value("game.target", &value, &mapping)
                    .unwrap(),
                serde_json::json!({"health":75,"target":"instance/root"})
            );
        }
        assert!(!original.codecs.contains_key("runtime.only"));
        checkpoint
            .set_collection_default("game.collection", "/items", serde_json::json!({"health":2}))
            .unwrap();
        assert_eq!(
            original
                .new_collection_item("game.collection", "/items", "first")
                .unwrap(),
            serde_json::json!({"id":"first","health":1})
        );
        assert_eq!(
            checkpoint
                .new_collection_item("game.collection", "/items", "first")
                .unwrap(),
            serde_json::json!({"id":"first","health":2})
        );
        original.register::<String>("authoring.only").unwrap();
        assert!(!checkpoint.codecs.contains_key("authoring.only"));
    }
    #[test]
    fn component_copy_retains_durable_reference_and_excludes_runtime_state() {
        let mut registry = ComponentRegistry::default();
        registry
            .register_with_references::<Target>("game.target.v1", |value| {
                vec![value.target.clone()]
            })
            .unwrap();
        let mut scene = SceneGraph::new(3);
        let source = scene.spawn(None, Transform::default()).unwrap();
        let destination = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                source,
                Target {
                    health: 75,
                    target: ObjectId("root".into()),
                },
            )
            .unwrap();
        scene.insert_component(source, 123_u64).unwrap();
        let previous = scene.change_token();
        let structure = scene.structure_revision();
        registry
            .copy_registered_components(&mut scene, source, destination)
            .unwrap();
        assert_ne!(previous, scene.change_token());
        assert_ne!(structure, scene.structure_revision());
        let copied = scene.component::<Target>(destination).unwrap().unwrap();
        assert_eq!(copied.health, 75);
        assert_eq!(copied.target, ObjectId("root".into()));
        assert!(scene.component::<u64>(destination).unwrap().is_none());
        scene.remove_subtree(source).unwrap();
        let before = registry
            .capture_registered_components(&scene, destination)
            .unwrap();
        assert!(
            registry
                .copy_registered_components(&mut scene, source, destination)
                .is_err()
        );
        assert_eq!(
            registry
                .capture_registered_components(&scene, destination)
                .unwrap(),
            before
        );
    }

    #[test]
    fn roundtrip_remaps_durable_ids_and_preserves_components_activity_and_parenting() {
        let mut registry = ComponentRegistry::default();
        registry
            .register_with_references::<Target>("game.target.v1", |value| {
                vec![value.target.clone()]
            })
            .unwrap();
        let mut child = object("child", Some("root"));
        child.active = false;
        child.components.insert(
            "game.target.v1".into(),
            serde_json::json!({"health":75,"target":"root"}),
        );
        let document = SceneDocument {
            version: 1,
            objects: vec![child, object("root", None)],
        };
        let first = SceneDocument::from_json(&document.to_json().unwrap())
            .unwrap()
            .load(&registry, 2)
            .unwrap();
        let child = first.resolve(&ObjectId("child".into())).unwrap();
        assert_eq!(first.graph.active_self(child), Ok(false));
        assert_eq!(
            first
                .graph
                .world_matrix(child)
                .unwrap()
                .transform_point3(Vec3::ZERO),
            Vec3::new(2.0, 0.0, 0.0)
        );
        let target = first.graph.component::<Target>(child).unwrap().unwrap();
        assert_eq!(target.health, 75);
        let root = first.resolve(&target.target).unwrap();
        let captured = first.capture(&registry).unwrap();
        let second = captured.load(&registry, 2).unwrap();
        assert_ne!(second.resolve(&target.target).unwrap(), root);
        assert_eq!(second.capture(&registry).unwrap(), captured);
    }
    #[test]
    fn invalid_documents_fail_without_affecting_existing_world() {
        let registry = ComponentRegistry::default();
        let original = SceneDocument {
            version: 1,
            objects: vec![object("a", None)],
        };
        let existing = original.load(&registry, 1).unwrap();
        let before = existing.capture(&registry).unwrap();
        let cases = [
            SceneDocument {
                version: 2,
                objects: vec![],
            },
            SceneDocument {
                version: 1,
                objects: vec![object("a", None), object("a", None)],
            },
            SceneDocument {
                version: 1,
                objects: vec![object("a", Some("missing"))],
            },
            SceneDocument {
                version: 1,
                objects: vec![object("a", Some("b")), object("b", Some("a"))],
            },
        ];
        for document in cases {
            assert!(document.load(&registry, 2).is_err());
        }
        assert!(original.load(&registry, 0).is_err());
        assert_eq!(existing.capture(&registry).unwrap(), before);
    }
    #[test]
    fn unknown_or_malformed_components_are_never_silently_discarded() {
        let mut registry = ComponentRegistry::default();
        registry.register::<u32>("health.v1").unwrap();
        assert!(registry.register::<u32>("other.v1").is_err());
        assert!(registry.register::<String>("health.v1").is_err());
        let mut node = object("a", None);
        node.components.insert("unknown.v1".into(), Value::Null);
        let mut document = SceneDocument {
            version: 1,
            objects: vec![node],
        };
        assert!(document.load(&registry, 1).is_err());
        document.objects[0].components.clear();
        document.objects[0]
            .components
            .insert("health.v1".into(), Value::String("bad".into()));
        assert!(document.load(&registry, 1).is_err());
        document.objects[0].components.clear();
        let mut loaded = document.load(&registry, 1).unwrap();
        let owner = loaded.resolve(&ObjectId("a".into())).unwrap();
        loaded
            .graph
            .insert_component(owner, String::from("unregistered"))
            .unwrap();
        assert!(loaded.capture(&registry).is_err());
        loaded.graph.remove_subtree(owner).unwrap();
        assert!(loaded.resolve(&ObjectId("a".into())).is_none());
    }
    #[test]
    fn registered_references_must_resolve_and_new_objects_need_unique_identity() {
        let mut registry = ComponentRegistry::default();
        registry
            .register_with_references::<ObjectId>("target.v1", |value| vec![value.clone()])
            .unwrap();
        let mut node = object("a", None);
        node.components
            .insert("target.v1".into(), Value::String("missing".into()));
        let mut document = SceneDocument {
            version: 1,
            objects: vec![node],
        };
        assert!(document.load(&registry, 2).is_err());
        document.objects[0].components.clear();
        let mut loaded = document.load(&registry, 2).unwrap();
        let new = loaded.graph.spawn(None, Transform::default()).unwrap();
        assert!(loaded.capture(&registry).is_err());
        assert!(loaded.identify(new, ObjectId("a".into())).is_err());
        loaded.identify(new, ObjectId("b".into())).unwrap();
        assert_eq!(loaded.capture(&registry).unwrap().objects.len(), 2);
    }

    #[test]
    fn canonical_json_crc32c_matches_pretty_json_bytes_across_sizes() {
        for count in [0_usize, 1, 2, 17, 600] {
            let mut objects = Vec::with_capacity(count);
            for i in 0..count {
                let mut obj = object(&format!("obj-{i:04}"), (i > 0).then_some("obj-0000"));
                obj.name = format!("Name \"line1\"\nline2\\end-{i}");
                obj.translation = [i as f32 * 0.25, -1.5, 0.0];
                if i % 5 == 0 {
                    let precise = glam::DVec3::new(f64::from(obj.translation[0]), -1.5, 0.0);
                    obj.precise_translation_bits = Some(precise.to_array().map(f64::to_bits));
                }
                obj.components.insert(
                    "game.stats.v1".into(),
                    serde_json::json!({"hp": i, "tags": ["a\nb", "c"], "nested": {"ok": true}}),
                );
                objects.push(obj);
            }
            let doc = SceneDocument {
                version: 1,
                objects,
            };
            let expected = voxy_core::crc32c(doc.to_json().unwrap().as_bytes());
            assert_eq!(
                doc.canonical_json_crc32c().unwrap(),
                expected,
                "count={count}"
            );
        }
    }
}

#[cfg(test)]
mod checkpoint_view_tests {
    use super::*;
    #[test]
    fn borrowed_capture_matches_owned_scene_and_keeps_retired_id_reservations() {
        let registry = ComponentRegistry::default();
        let mut scene = SceneDocument {
            version: 1,
            objects: Vec::new(),
        }
        .load(&registry, 4)
        .unwrap();
        let alive = scene.graph.spawn(None, Transform::default()).unwrap();
        scene.identify(alive, ObjectId("alive".into())).unwrap();
        let retired = scene.graph.spawn(None, Transform::default()).unwrap();
        scene.identify(retired, ObjectId("retired".into())).unwrap();
        scene.graph.remove_subtree(retired).unwrap();
        let bindings = vec![
            (ObjectId("alive".into()), alive),
            (ObjectId("retired".into()), retired),
        ];
        let view = SceneCheckpointView::new(&scene.graph, bindings.clone()).unwrap();
        assert_eq!(
            view.capture(&registry).unwrap(),
            scene.capture(&registry).unwrap()
        );
        assert_eq!(
            view.allocation_checkpoint(65536).unwrap(),
            scene.allocation_checkpoint(65536).unwrap()
        );
        assert!(view.resolve(&ObjectId("retired".into())).is_none());
        let simulation = crate::SceneSimulation::new(
            &scene.graph,
            crate::SimulationLimits {
                fixed_step: 0.01,
                max_steps: 4,
                max_behaviors: 4,
                max_commands: 4,
            },
        )
        .unwrap();
        assert_eq!(
            simulation
                .checkpoint(&scene, &registry, 65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            simulation
                .checkpoint_view(&view, &registry, 65536)
                .unwrap()
                .to_json(65536)
                .unwrap()
        );
        assert!(SceneCheckpointView::new(&scene.graph, Vec::new()).is_err());
        assert!(
            SceneCheckpointView::new(
                &scene.graph,
                [
                    (ObjectId("one".into()), alive),
                    (ObjectId("two".into()), alive)
                ]
            )
            .is_err()
        );
        assert!(
            SceneCheckpointView::new(
                &scene.graph,
                [
                    (ObjectId("same".into()), alive),
                    (ObjectId("same".into()), retired)
                ]
            )
            .is_err()
        );
        let mut foreign = SceneGraph::new(4);
        let other = foreign.spawn(None, Transform::default()).unwrap();
        assert!(
            SceneCheckpointView::new(&scene.graph, [(ObjectId("other".into()), other)]).is_err()
        );
        assert!(
            SceneCheckpointView::new(&scene.graph, [(ObjectId(String::new()), alive)]).is_err()
        );
        assert_eq!(scene.graph.local(alive).unwrap(), Transform::default());
    }
}

#[cfg(test)]
mod historical_identity_tests {
    use super::*;
    #[test]
    fn restored_retired_identities_are_unique_nonlive_and_never_reallocated() {
        for capacity in [4, usize::MAX] {
            let registry = ComponentRegistry::default();
            let mut source = SceneDocument {
                version: 1,
                objects: Vec::new(),
            }
            .load(&registry, capacity)
            .unwrap();
            let a = source.graph.spawn(None, Transform::default()).unwrap();
            source.identify(a, ObjectId("a".into())).unwrap();
            let b = source.graph.spawn(None, Transform::default()).unwrap();
            source.identify(b, ObjectId("b".into())).unwrap();
            source.graph.remove_subtree(a).unwrap();
            source.graph.remove_subtree(b).unwrap();
            let c = source.graph.spawn(None, Transform::default()).unwrap();
            source.identify(c, ObjectId("c".into())).unwrap();
            assert_eq!(source.reserved_identity(a), Some(&ObjectId("a".into())));
            assert!(source.identity(a).is_none());
            let limits = crate::SimulationLimits {
                fixed_step: 0.01,
                max_steps: 4,
                max_behaviors: 4,
                max_commands: 4,
            };
            let simulation = crate::SceneSimulation::new(&source.graph, limits).unwrap();
            let saved = simulation.checkpoint(&source, &registry, 100000).unwrap();
            let (mut restored, simulation) = saved
                .prepare(
                    &registry,
                    &crate::BehaviorCheckpointRegistry::default(),
                    limits,
                    capacity,
                    100000,
                )
                .unwrap();
            assert_eq!(
                saved.to_json(100000).unwrap(),
                simulation
                    .checkpoint(&restored, &registry, 100000)
                    .unwrap()
                    .to_json(100000)
                    .unwrap()
            );
            let first = restored.reserved_node(&ObjectId("a".into())).unwrap();
            let second = restored.reserved_node(&ObjectId("b".into())).unwrap();
            assert_ne!(first, second);
            assert!(restored.resolve(&ObjectId("a".into())).is_none());
            assert!(restored.resolve(&ObjectId("b".into())).is_none());
            assert!(restored.graph.owns_handle(first));
            assert!(!restored.graph.owns_handle(a));
            assert_eq!(
                restored.reserved_identity(first),
                Some(&ObjectId("a".into()))
            );
            assert!(restored.graph.local(first).is_err());
            assert!(restored.graph.insert_component(first, 7_u32).is_err());
            assert!(restored.graph.remove_subtree(first).is_err());
            let view = SceneCheckpointView::new(
                &restored.graph,
                [
                    (ObjectId("a".into()), first),
                    (ObjectId("b".into()), second),
                    (
                        ObjectId("c".into()),
                        restored.resolve(&ObjectId("c".into())).unwrap(),
                    ),
                ],
            )
            .unwrap();
            assert_eq!(view.reserved_node(&ObjectId("a".into())), Some(first));
            assert!(view.resolve(&ObjectId("a".into())).is_none());
            for _ in 0..3 {
                let node = restored.graph.spawn(None, Transform::default()).unwrap();
                assert_ne!(node, first);
                assert_ne!(node, second);
                assert!(restored.identify(node, ObjectId("a".into())).is_err());
            }
            assert_eq!(restored.graph.len(), 4);
            assert!(restored.graph.local(first).is_err());
        }
    }

    #[test]
    fn document_and_component_migration_chain_handles_upgrades_and_conflicts() {
        #[derive(Serialize, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct StatsV2 {
            max_hp: u32,
        }
        let mut registry = ComponentRegistry::default();
        registry.register::<StatsV2>("game.stats.v2").unwrap();
        registry
            .register_migration("game.stats.v1", "game.stats.v1_5", |v| {
                let hp = v
                    .get("hp")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| DocumentError::Invalid("missing hp".into()))?;
                Ok(serde_json::json!({ "health": hp * 2 }))
            })
            .unwrap();
        registry
            .register_migration("game.stats.v1_5", "game.stats.v2", |v| {
                let h = v
                    .get("health")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| DocumentError::Invalid("missing health".into()))?;
                Ok(serde_json::json!({ "max_hp": h }))
            })
            .unwrap();
        assert!(
            registry
                .register_migration("game.stats.v2", "game.stats.v1", Ok)
                .is_err()
        );

        let mut chain = crate::DocumentMigrationChain::with_range(1, 2).unwrap();
        chain
            .register_step(1, |obj| {
                let entities = obj
                    .remove("entities")
                    .ok_or_else(|| DocumentError::Invalid("missing entities".into()))?;
                obj.insert("objects".into(), entities);
                Ok(())
            })
            .unwrap();

        let legacy_json = serde_json::json!({
            "version": 1,
            "entities": [{
                "id": "hero",
                "parent": null,
                "name": "Hero",
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": { "game.stats.v1": { "hp": 25 } }
            }]
        })
        .to_string();
        let (mut doc, report) =
            SceneDocument::from_json_migrated_with_chain(&legacy_json, &registry, &chain).unwrap();
        assert!(report.was_migrated());
        assert_eq!(report.original_version, 1);
        assert_eq!(report.target_version, 2);
        assert_eq!(report.migrated_components, 1);
        doc.version = SceneDocument::CURRENT_VERSION;
        let loaded = doc.load(&registry, 8).unwrap();
        assert!(loaded.resolve(&ObjectId("hero".into())).is_some());

        let conflict_json = serde_json::json!({
            "version": 1,
            "objects": [{
                "id": "hero",
                "parent": null,
                "name": "Hero",
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {
                    "game.stats.v1": { "hp": 10 },
                    "game.stats.v2": { "max_hp": 100 }
                }
            }]
        })
        .to_string();
        assert!(SceneDocument::from_json_migrated(&conflict_json, &registry).is_err());
    }
}
