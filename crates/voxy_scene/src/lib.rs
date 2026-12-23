//! Renderer-independent scene hierarchy with generational object handles.
mod material;
pub use material::{DirectionalLight, SceneMaterial};

mod fog;
pub use fog::{FogBounds, FogError, FogVolume};

mod simulation;
pub use simulation::{
    RenderWorldCache, SceneCheckpointError, SceneSimulation, SceneSimulationCheckpoint,
    SimulationAdvance, SimulationError, SimulationFrame, SimulationLimits,
    SimulationPresentationCheckpoint, SimulationStepError,
};
mod extraction;
pub use extraction::{
    ExtractedInstance, SceneExtraction, ScopedExtractionError, extraction_schedule,
    projected_screen_height_fraction,
};
mod picking;
pub use picking::{
    PickBounds, PickError, PickHit, PickRay, PickResult, PickViewport, sah_split_cost,
};

mod file;
pub use file::{SceneFileError, read_scene_file, read_scene_file_migrated, save_scene_file};

mod history;
pub use history::{
    HistoryChangeToken, HistoryCheckpointLimits, PreparedSceneHistory, SceneEdit, SceneHistory,
    SceneHistoryCheckpoint,
};

mod events;
pub use events::{DoubleBufferedEvents, EventChannel, EventCursor, EventError, EventRead};

mod schedule;
pub use schedule::{
    ParallelSceneSystemAccess, ResourceAccessDenied, SceneAccessDenied, SceneSystemAccess,
    ScheduleError, SchedulePlan, ScopedSystemAccess, SystemAccess, SystemFailure, SystemSpec,
};

mod transaction;
pub use transaction::{MutationError, SceneMutation};

mod collection_override;
mod commands;
pub use collection_override::{CollectionEdit, CollectionOverride};
pub use commands::{CommandCheckpointError, SceneCommand, SceneCommands, SceneCommandsCheckpoint};

mod table;
pub use table::{ComponentTable, TableBuildError};

mod associated;
pub use associated::AssociatedData;

mod clipboard;
pub use clipboard::{ClipboardPaste, SceneClipboard};

mod migration;
pub use migration::{DocumentMigrationChain, DocumentMigrationStep, SceneMigrationReport};

mod document;
pub use document::{
    ComponentRegistry, DocumentError, LoadedScene, ObjectId, SceneAllocationCheckpoint,
    SceneCheckpointView, SceneDocument, SceneObject,
};

mod behavior_checkpoint;
pub use behavior_checkpoint::{
    BehaviorCheckpoint, BehaviorCheckpointError, BehaviorCheckpointRegistry,
    BehaviorRestoreContext, BehaviorState,
};
mod behavior;
pub use behavior::{Behavior, BehaviorRunner, TriggerEvent, TriggerPhase};

mod prefab_document;
pub use prefab_document::{
    ExpandedScene, ObjectOverride, ParentOverride, PrefabInstance, PrefabLimits,
    PrefabSceneDocument, has_parent_override_cycle, instance_object_id, read_prefab_scene_file,
    read_prefab_scene_file_migrated, save_prefab_scene_file,
};

mod prefab;
pub use prefab::{Prefab, PrefabError, PrefabNode};

mod replication;
mod replication_hardening;
mod replication_identity;
mod replication_identity_authority;
mod replication_session;
mod replication_session_auth;
mod sibling_lock_open;
pub use replication::{
    AuthenticatedPredictionClient, PredictionClient, PredictionUpdate, SceneDeltaStreamError,
    SceneSnapshotDelta, SnapshotBaseline, SnapshotRollbackBuffer, SnapshotUpdate, TickSnapshot,
};
pub use replication_hardening::{
    CLIENT_EPOCH_MAGIC, CLIENT_EPOCH_TAG_DOMAIN, ClientEpochFileError, PersistentClientEpoch,
    STATE_ANCHOR_BYTES, STATE_ANCHOR_MAGIC, STATE_ANCHOR_SUFFIX, STATE_ANCHOR_TAG_DOMAIN,
    derive_session_id, persist_client_epoch, state_anchor_path,
};
pub use replication_identity::{
    Capability, IDENTITY_ERROR_HEADER, IDENTITY_REPLY_HEADER, IDENTITY_REPLY_TAG_DOMAIN,
    IDENTITY_REQUEST_HEADER, IDENTITY_REQUEST_TAG_DOMAIN, IdentityAudit, IdentityAuthError,
    IdentityCommand, IdentityConfigError, IdentityReply, IdentityRequest, IdentityWireError,
    certificate_fingerprint, certificate_fingerprint_hex, decode_baseline_body,
    encode_baseline_body, encode_identity_error, encode_identity_request,
    random_identity_session_id, validate_identity_name,
};
pub use replication_identity_authority::{AuthorizedIdentity, IdentityAuthority};
pub use replication_session::{
    LEGACY_EPOCH, ReplicationClient, ReplicationServer, SCOPED_AUTHENTICATED_PREDICTION_HEADER,
    SCOPED_AUTHENTICATED_SNAPSHOT_HEADER, SCOPED_PREDICTION_REPLY_HEADER,
    SCOPED_PREDICTION_REQUEST_HEADER, SCOPED_SNAPSHOT_REPLY_HEADER, SCOPED_SNAPSHOT_REQUEST_HEADER,
    ScopedAuthenticatedPredictionReply, ScopedAuthenticatedSnapshotReply, ScopedPredictionReply,
    ScopedRequest, ScopedRequestKind, ScopedSnapshotReply,
};
pub use replication_session_auth::{
    APPLIED_INPUT_TAG_DOMAIN, AUTHENTICATED_APPLIED_INPUT_HEADER, AUTHENTICATED_CHARACTER_HEADER,
    AUTHENTICATED_CHECKPOINT_HEADER, AUTHENTICATED_HEADER, AUTHENTICATED_INPUT_ACK_HEADER,
    AUTHENTICATED_MAGIC, AUTHENTICATED_NONCE_BYTES, AUTHENTICATED_OVERHEAD,
    AUTHENTICATED_PREDICTION_HEADER, AUTHENTICATED_TAG_BYTES,
    AUTHENTICATED_UNSEQUENCED_INPUT_ACK_HEADER, AuthenticatedPredictionReply, AuthenticatedRecord,
    AuthenticatedReply, CHARACTER_TAG_DOMAIN, CHECKPOINT_TAG_DOMAIN, INPUT_ACK_TAG_DOMAIN,
    NonceWatermark, PREDICTION_TAG_DOMAIN, PersistentWatermark, ReplicationKey,
    ReplicationKeyFileError, SCOPED_PREDICTION_TAG_DOMAIN, SCOPED_SNAPSHOT_TAG_DOMAIN,
    SERVER_NONCE_BLOCK, SERVER_NONCE_BYTES, SERVER_NONCE_MAGIC, SERVER_NONCE_TAG_DOMAIN,
    SNAPSHOT_TAG_DOMAIN, ServerNonceBlock, ServerNonceCounter, ServerNonceFileError,
    UNSEQUENCED_INPUT_ACK_TAG_DOMAIN, WATERMARK_BYTES, WATERMARK_MAGIC, WATERMARK_TAG_DOMAIN,
    WatermarkFileError, authenticated_prefix_u64, authenticated_record_overhead, owned_full,
    read_authenticated_record, scoped_record_prefix, scoped_record_scope, scoped_record_tag,
    verify_scoped_record_tag, write_authenticated_record,
};

/// Keyed-BLAKE3 tag domain for epoch/session scoped character records.
pub const SCOPED_CHARACTER_TAG_DOMAIN: &[u8] = b"voxy.replication.character-epoch.v3";
/// Keyed-BLAKE3 tag domain for epoch/session scoped checkpoint records.
pub const SCOPED_CHECKPOINT_TAG_DOMAIN: &[u8] = b"voxy.replication.checkpoint-epoch.v3";
/// Keyed-BLAKE3 tag domain for epoch/session scoped input acknowledgement records.
pub const SCOPED_INPUT_ACK_TAG_DOMAIN: &[u8] = b"voxy.replication.input-ack-epoch.v3";
/// Keyed-BLAKE3 tag domain for epoch/session scoped applied-input records.
pub const SCOPED_APPLIED_INPUT_TAG_DOMAIN: &[u8] = b"voxy.replication.applied-input-epoch.v3";
/// Keyed-BLAKE3 tag domain for epoch/session scoped unsequenced input
/// acknowledgement records.
pub const SCOPED_UNSEQUENCED_INPUT_ACK_TAG_DOMAIN: &[u8] =
    b"voxy.replication.unsequenced-input-ack-epoch.v3";
/// Scoped character record header (`VXSR\x0a`).
pub const SCOPED_AUTHENTICATED_CHARACTER_HEADER: [u8; 5] = *b"VXSR\x0a";
/// Scoped checkpoint record header (`VXSR\x0b`).
pub const SCOPED_AUTHENTICATED_CHECKPOINT_HEADER: [u8; 5] = *b"VXSR\x0b";
/// Scoped sequenced input acknowledgement record header (`VXSR\x0c`).
pub const SCOPED_AUTHENTICATED_INPUT_ACK_HEADER: [u8; 5] = *b"VXSR\x0c";
/// Scoped applied-input record header (`VXSR\x0d`).
pub const SCOPED_AUTHENTICATED_APPLIED_INPUT_HEADER: [u8; 5] = *b"VXSR\x0d";
/// Scoped unsequenced input acknowledgement record header (`VXSR\x0e`).
pub const SCOPED_AUTHENTICATED_UNSEQUENCED_INPUT_ACK_HEADER: [u8; 5] = *b"VXSR\x0e";
/// Number of leading prefix bytes shared by every scoped family: client
/// session id (8 BE) followed by the server epoch (8 BE).
pub const SCOPED_RECORD_SCOPE_BYTES: usize = 16;
/// Scoped character request/reply headers (`VXSC\x02` request, `VXSC\x03` unkeyed reply).
pub const SCOPED_CHARACTER_REQUEST_HEADER: [u8; 5] = *b"VXSC\x02";
pub const SCOPED_CHARACTER_REPLY_HEADER: [u8; 5] = *b"VXSC\x03";
/// Scoped checkpoint request/reply headers (`VXSG\x02` request, `VXSG\x03` unkeyed reply).
pub const SCOPED_CHECKPOINT_REQUEST_HEADER: [u8; 5] = *b"VXSG\x02";
pub const SCOPED_CHECKPOINT_REPLY_HEADER: [u8; 5] = *b"VXSG\x03";
/// Scoped unsequenced input request/ack headers (`VXSI\x03` request, `VXSI\x05` unkeyed ack).
pub const SCOPED_UNSEQUENCED_INPUT_REQUEST_HEADER: [u8; 5] = *b"VXSI\x03";
pub const SCOPED_UNSEQUENCED_INPUT_ACK_HEADER: [u8; 5] = *b"VXSI\x05";
/// Scoped sequenced input request/ack headers (`VXSI\x04` request, `VXSI\x06` unkeyed ack).
pub const SCOPED_SEQUENCED_INPUT_REQUEST_HEADER: [u8; 5] = *b"VXSI\x04";
pub const SCOPED_SEQUENCED_INPUT_ACK_HEADER: [u8; 5] = *b"VXSI\x06";
/// Scoped applied-input request/reply headers (`VXSP\x05` request, `VXSP\x06` unkeyed reply).
pub const SCOPED_APPLIED_INPUT_REQUEST_HEADER: [u8; 5] = *b"VXSP\x05";
pub const SCOPED_APPLIED_INPUT_REPLY_HEADER: [u8; 5] = *b"VXSP\x06";

/// Authenticated reply family. Each kind has a unique header byte, a fixed
/// number of authenticated prefix bytes and its own keyed-BLAKE3 tag domain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthenticatedRecordKind {
    Snapshot,
    Prediction,
    Character,
    Checkpoint,
    InputAck,
    AppliedInput,
    UnsequencedInputAck,
    /// Character record with a client session id and server epoch prefix.
    ScopedCharacter,
    /// Checkpoint record with a client session id and server epoch prefix.
    ScopedCheckpoint,
    /// Sequenced input acknowledgement with a client session id and epoch.
    ScopedInputAck,
    /// Applied-input record with a client session id and epoch.
    ScopedAppliedInput,
    /// Unsequenced input acknowledgement with a client session id and epoch.
    ScopedUnsequencedInputAck,
}

impl AuthenticatedRecordKind {
    /// Exact wire header for this family.
    #[must_use]
    pub const fn header(self) -> [u8; 5] {
        match self {
            Self::Snapshot => AUTHENTICATED_HEADER,
            Self::Prediction => AUTHENTICATED_PREDICTION_HEADER,
            Self::Character => AUTHENTICATED_CHARACTER_HEADER,
            Self::Checkpoint => AUTHENTICATED_CHECKPOINT_HEADER,
            Self::InputAck => AUTHENTICATED_INPUT_ACK_HEADER,
            Self::AppliedInput => AUTHENTICATED_APPLIED_INPUT_HEADER,
            Self::UnsequencedInputAck => AUTHENTICATED_UNSEQUENCED_INPUT_ACK_HEADER,
            Self::ScopedCharacter => SCOPED_AUTHENTICATED_CHARACTER_HEADER,
            Self::ScopedCheckpoint => SCOPED_AUTHENTICATED_CHECKPOINT_HEADER,
            Self::ScopedInputAck => SCOPED_AUTHENTICATED_INPUT_ACK_HEADER,
            Self::ScopedAppliedInput => SCOPED_AUTHENTICATED_APPLIED_INPUT_HEADER,
            Self::ScopedUnsequencedInputAck => SCOPED_AUTHENTICATED_UNSEQUENCED_INPUT_ACK_HEADER,
        }
    }

    /// Fixed prefix size authenticated by the tag. Scoped families prepend the
    /// [`SCOPED_RECORD_SCOPE_BYTES`] session/epoch scope to their legacy prefix.
    #[must_use]
    pub const fn prefix_len(self) -> usize {
        match self {
            Self::Snapshot | Self::UnsequencedInputAck => 0,
            Self::Character | Self::AppliedInput => 16,
            Self::Prediction | Self::Checkpoint => 24,
            Self::InputAck => 8,
            Self::ScopedUnsequencedInputAck => SCOPED_RECORD_SCOPE_BYTES,
            Self::ScopedInputAck => SCOPED_RECORD_SCOPE_BYTES + 8,
            Self::ScopedCharacter | Self::ScopedAppliedInput => SCOPED_RECORD_SCOPE_BYTES + 16,
            Self::ScopedCheckpoint => SCOPED_RECORD_SCOPE_BYTES + 24,
        }
    }

    /// Keyed-BLAKE3 tag domain for this family.
    #[must_use]
    pub const fn domain(self) -> &'static [u8] {
        match self {
            Self::Snapshot => SNAPSHOT_TAG_DOMAIN,
            Self::Prediction => PREDICTION_TAG_DOMAIN,
            Self::Character => CHARACTER_TAG_DOMAIN,
            Self::Checkpoint => CHECKPOINT_TAG_DOMAIN,
            Self::InputAck => INPUT_ACK_TAG_DOMAIN,
            Self::AppliedInput => APPLIED_INPUT_TAG_DOMAIN,
            Self::UnsequencedInputAck => UNSEQUENCED_INPUT_ACK_TAG_DOMAIN,
            Self::ScopedCharacter => SCOPED_CHARACTER_TAG_DOMAIN,
            Self::ScopedCheckpoint => SCOPED_CHECKPOINT_TAG_DOMAIN,
            Self::ScopedInputAck => SCOPED_INPUT_ACK_TAG_DOMAIN,
            Self::ScopedAppliedInput => SCOPED_APPLIED_INPUT_TAG_DOMAIN,
            Self::ScopedUnsequencedInputAck => SCOPED_UNSEQUENCED_INPUT_ACK_TAG_DOMAIN,
        }
    }

    /// Whether the family defines an empty payload.
    #[must_use]
    pub const fn requires_empty_payload(self) -> bool {
        matches!(
            self,
            Self::InputAck
                | Self::AppliedInput
                | Self::UnsequencedInputAck
                | Self::ScopedInputAck
                | Self::ScopedAppliedInput
                | Self::ScopedUnsequencedInputAck
        )
    }

    /// Whether this family authenticates a client session id and server epoch
    /// prefix.
    #[must_use]
    pub const fn is_scoped(self) -> bool {
        matches!(
            self,
            Self::ScopedCharacter
                | Self::ScopedCheckpoint
                | Self::ScopedInputAck
                | Self::ScopedAppliedInput
                | Self::ScopedUnsequencedInputAck
        )
    }
}

/// Session/epoch scope carried by scoped command requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopedCommandRequest {
    pub session_id: u64,
    pub epoch: u64,
}

impl ScopedCommandRequest {
    /// Creates a scope with a non-zero client session id. Epoch `0` is allowed
    /// and means "unknown/first contact": servers accept it and reply with
    /// their current epoch (forcing a full snapshot on snapshot/prediction);
    /// non-zero epochs carry the client's last accepted server epoch.
    pub fn new(session_id: u64, epoch: u64) -> Result<Self, DocumentError> {
        if session_id == 0 {
            return Err(DocumentError::Invalid(
                "invalid replication session id".into(),
            ));
        }
        Ok(Self { session_id, epoch })
    }

    /// Reads a 16-byte scope without validating its values.
    pub fn read(reader: &mut impl std::io::Read) -> std::io::Result<Self> {
        let mut bytes = [0u8; SCOPED_RECORD_SCOPE_BYTES];
        reader.read_exact(&mut bytes)?;
        Ok(Self {
            session_id: u64::from_be_bytes(bytes[..8].try_into().expect("session bytes")),
            epoch: u64::from_be_bytes(bytes[8..].try_into().expect("epoch bytes")),
        })
    }

    /// Writes the 16-byte session/epoch scope.
    pub fn write(&self, writer: &mut impl std::io::Write) -> std::io::Result<()> {
        writer.write_all(&self.session_id.to_be_bytes())?;
        writer.write_all(&self.epoch.to_be_bytes())
    }
}

/// Borrowed scoped authenticated record to sign/write.
#[derive(Clone, Copy, Debug)]
pub struct ScopedRecord<'a> {
    pub kind: AuthenticatedRecordKind,
    pub session_id: u64,
    pub epoch: u64,
    pub family_prefix: &'a [u8],
    pub payload: &'a [u8],
}

/// Writes a keyed scoped record; tag covers domain, nonce, exact prefix and
/// payload, and empty-payload families reject non-empty payloads.
pub fn write_scoped_record(
    writer: &mut impl std::io::Write,
    record: ScopedRecord<'_>,
    nonce: u64,
    key: &ReplicationKey,
    max_bytes: usize,
) -> Result<(), SceneDeltaStreamError> {
    if !record.kind.is_scoped() {
        return Err(DocumentError::Invalid("record kind is not scoped".into()).into());
    }
    if record.session_id == 0 || record.epoch == LEGACY_EPOCH {
        return Err(DocumentError::Invalid("invalid scoped record session or epoch".into()).into());
    }
    let expected = record
        .kind
        .prefix_len()
        .checked_sub(SCOPED_RECORD_SCOPE_BYTES)
        .ok_or_else(|| DocumentError::Invalid("invalid scoped record prefix length".into()))?;
    if record.family_prefix.len() != expected {
        return Err(DocumentError::Invalid("scoped record prefix length mismatch".into()).into());
    }
    let prefix = scoped_record_prefix(record.session_id, record.epoch, record.family_prefix);
    write_authenticated_record(
        writer,
        record.kind,
        &prefix,
        nonce,
        record.payload,
        key,
        max_bytes,
    )
}

/// Verifies scoped kind, session, non-zero epoch, prefix length, tag and
/// empty-payload rule, returning the authenticated server epoch.
pub fn verify_scoped_record(
    key: &ReplicationKey,
    kind: AuthenticatedRecordKind,
    record: &AuthenticatedRecord,
    expected_session: u64,
) -> Result<u64, DocumentError> {
    if !kind.is_scoped() {
        return Err(DocumentError::Invalid("record kind is not scoped".into()));
    }
    if expected_session == 0 {
        return Err(DocumentError::Invalid(
            "invalid replication session id".into(),
        ));
    }
    if record.prefix.len() != kind.prefix_len() {
        return Err(DocumentError::Invalid(
            "scoped record prefix length mismatch".into(),
        ));
    }
    let (session_id, epoch, _) = scoped_record_scope(&record.prefix)?;
    if session_id != expected_session {
        return Err(DocumentError::Invalid(
            "replication session mismatch".into(),
        ));
    }
    if epoch == LEGACY_EPOCH {
        return Err(DocumentError::Invalid("invalid server epoch".into()));
    }
    if !key.verify_record(kind, record) {
        return Err(DocumentError::Invalid(
            "replication authentication failed".into(),
        ));
    }
    Ok(epoch)
}

/// Reads and authenticates a scoped record, returning `(epoch, record)`.
/// Replay/epoch ordering and family/canonical validation remain caller duties.
pub fn read_scoped_record(
    reader: &mut impl std::io::Read,
    kind: AuthenticatedRecordKind,
    expected_session: u64,
    key: &ReplicationKey,
    max_bytes: usize,
) -> Result<(u64, AuthenticatedRecord), SceneDeltaStreamError> {
    if !kind.is_scoped() {
        return Err(DocumentError::Invalid("record kind is not scoped".into()).into());
    }
    let record = read_authenticated_record(reader, kind, max_bytes)?;
    let epoch = verify_scoped_record(key, kind, &record, expected_session)?;
    Ok((epoch, record))
}

fn validate_scoped_sign_inputs(request: &ScopedRequest, epoch: u64) -> Result<(), DocumentError> {
    if request.session_id == 0 {
        return Err(DocumentError::Invalid(
            "invalid replication session id".into(),
        ));
    }
    if epoch == LEGACY_EPOCH {
        return Err(DocumentError::Invalid("invalid server epoch".into()));
    }
    Ok(())
}

/// Signs a scoped snapshot reply for a server that owns snapshot history
/// directly instead of using [`ReplicationServer`]. The tag authenticates the
/// session id, epoch and canonical update payload under
/// [`SCOPED_SNAPSHOT_TAG_DOMAIN`].
/// # Errors
/// Rejects zero sessions/epochs and invalid update payloads.
pub fn sign_scoped_snapshot_reply(
    key: &ReplicationKey,
    request: &ScopedRequest,
    epoch: u64,
    nonce: u64,
    update: SnapshotUpdate<'static>,
) -> Result<ScopedAuthenticatedSnapshotReply, DocumentError> {
    validate_scoped_sign_inputs(request, epoch)?;
    let payload = update.encode_wire()?;
    let mut prefix = [0u8; 16];
    prefix[..8].copy_from_slice(&request.session_id.to_be_bytes());
    prefix[8..].copy_from_slice(&epoch.to_be_bytes());
    let tag = key.scoped_record_tag(SCOPED_SNAPSHOT_TAG_DOMAIN, nonce, &prefix, &payload);
    Ok(ScopedAuthenticatedSnapshotReply {
        session_id: request.session_id,
        epoch,
        nonce,
        tag,
        update,
    })
}

/// Signs a scoped prediction reply for a server that owns snapshot history
/// directly. The tag authenticates session id, epoch, acknowledgement/state
/// ticks and the canonical update payload under
/// [`SCOPED_PREDICTION_TAG_DOMAIN`].
/// # Errors
/// Rejects mismatched request/session ids, zero sessions/epochs, inconsistent
/// ticks and invalid update payloads.
pub fn sign_scoped_prediction_reply(
    key: &ReplicationKey,
    request: &ScopedRequest,
    nonce: u64,
    reply: ScopedPredictionReply,
) -> Result<ScopedAuthenticatedPredictionReply, DocumentError> {
    if request.session_id != reply.session_id {
        return Err(DocumentError::Invalid(
            "replication session mismatch".into(),
        ));
    }
    validate_scoped_sign_inputs(request, reply.epoch)?;
    crate::replication::validate_prediction_ticks(
        reply.applied_sequence,
        reply.applied_tick,
        reply.state_tick,
        &reply.update,
    )?;
    let payload = reply.update.encode_wire()?;
    let mut prefix = [0u8; 40];
    prefix[..8].copy_from_slice(&request.session_id.to_be_bytes());
    prefix[8..16].copy_from_slice(&reply.epoch.to_be_bytes());
    prefix[16..24].copy_from_slice(&reply.applied_sequence.to_be_bytes());
    prefix[24..32].copy_from_slice(&reply.applied_tick.to_be_bytes());
    prefix[32..].copy_from_slice(&reply.state_tick.to_be_bytes());
    let tag = key.scoped_record_tag(SCOPED_PREDICTION_TAG_DOMAIN, nonce, &prefix, &payload);
    Ok(ScopedAuthenticatedPredictionReply {
        session_id: request.session_id,
        epoch: reply.epoch,
        applied_sequence: reply.applied_sequence,
        applied_tick: reply.applied_tick,
        state_tick: reply.state_tick,
        nonce,
        tag,
        update: reply.update,
    })
}

use glam::{DMat4, DVec3, Mat4, Quat, Vec3};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Opaque runtime identity, deliberately distinct from durable document IDs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SceneId(u64);

/// Process-local observation token for scene writes, including transforms and names.
/// Compare for equality; it is not a persistent revision or content digest.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SceneChangeToken {
    scene: SceneId,
    revision: u64,
}

static NEXT_SCENE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NodeId {
    scene: u64,
    slot: usize,
    generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}
impl Transform {
    /// # Errors
    /// Rejects non-finite values and non-unit rotations.
    pub fn matrix(self) -> Result<Mat4, SceneGraphError> {
        if !self.translation.is_finite()
            || !self.scale.is_finite()
            || !self.rotation.is_finite()
            || (self.rotation.length_squared() - 1.0).abs() > 1e-4
        {
            return Err(SceneGraphError::InvalidTransform);
        }
        let matrix =
            Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation);
        if matrix.is_finite() {
            Ok(matrix)
        } else {
            Err(SceneGraphError::InvalidTransform)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("scene graph error: {self:?}")]
pub enum SceneGraphError {
    InvalidNode,
    InvalidTransform,
    Cycle,
    Capacity,
    WorldOverflow,
}

/// Opaque change token. Compare for equality; it is not a durable document identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentRevision(u64);
static NEXT_COMPONENT_REVISION: AtomicU64 = AtomicU64::new(1);
fn next_component_revision() -> ComponentRevision {
    ComponentRevision(
        NEXT_COMPONENT_REVISION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .expect("component revision space exhausted"),
    )
}
struct Component(Box<dyn Any + Send + Sync>, ComponentRevision);
impl std::fmt::Debug for Component {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Component").finish_non_exhaustive()
    }
}

#[derive(Debug)]
struct Node {
    local: Transform,
    precise_translation: Option<DVec3>,
    name: String,
    active: bool,
    world: Result<Mat4, SceneGraphError>,
    effective_active: bool,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    components: ComponentMap,
}

/// Per-node component storage keyed by `TypeId`.
///
/// `TypeId` values are already well-distributed hashes, so the deterministic
/// multiply/xor fold in [`FastHasher`] replaces the randomized `SipHash` default
/// that dominated every component lookup on the fixed-tick paths.
pub(crate) type ComponentMap = HashMap<TypeId, Component, FastHashBuilder>;
pub(crate) use voxy_core::FastHashBuilder;

#[derive(Debug)]
struct Slot {
    generation: u64,
    node: Option<Node>,
}

#[derive(Debug)]
pub struct SceneGraph {
    id: u64,
    slots: Vec<Slot>,
    component_slots: HashMap<TypeId, Vec<usize>, FastHashBuilder>,
    free: Vec<usize>,
    capacity: usize,
    count: usize,
    /// Bumped by every mutation that can change descriptors or hierarchy (spawn,
    /// reparent, removal, activity, component insert/mutate/remove); transform
    /// and name edits do not bump it.
    structure_revision: u64,
    change_revision: u64,
}
impl SceneGraph {
    /// Checks only the opaque scene domain, including invalid retired/history handles.
    /// This is not a liveness or access check: use local/component lookups for gameplay.
    #[must_use]
    pub fn owns_handle(&self, handle: NodeId) -> bool {
        handle.scene == self.id || self.is_history_handle(handle)
    }
    pub(crate) fn is_history_handle(&self, handle: NodeId) -> bool {
        handle.scene == 0 && handle.generation == self.id
    }
    pub(crate) fn history_handle(&self, index: usize) -> NodeId {
        // Scene zero is never issued by the live allocator. Generation carries
        // the owning scene domain; slot is only a unique history ordinal.
        NodeId {
            scene: 0,
            slot: index,
            generation: self.id,
        }
    }

    /// Counter that changes whenever hierarchy, activity or components change, so
    /// per-tick validators can skip structural re-scans while it is unchanged.
    #[must_use]
    pub const fn structure_revision(&self) -> u64 {
        self.structure_revision
    }

    /// Conservatively tracks scene mutation APIs and mutable component access.
    /// Interior mutation through shared component references is not tracked;
    /// publish such changes through `component_mut`.
    #[must_use]
    pub const fn change_token(&self) -> SceneChangeToken {
        SceneChangeToken {
            scene: SceneId(self.id),
            revision: self.change_revision,
        }
    }

    fn bump_change(&mut self) {
        self.change_revision = self
            .change_revision
            .checked_add(1)
            .expect("scene change revision space exhausted");
    }

    fn bump_structure(&mut self) {
        self.bump_change();
        self.structure_revision = self.structure_revision.wrapping_add(1);
    }

    /// Explicit bound prevents unrestricted object growth.
    ///
    /// # Panics
    /// Panics if the process exhausts the u64 scene identifier space.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let id = NEXT_SCENE
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("scene identifier space exhausted");
        Self {
            id,
            slots: Vec::new(),
            component_slots: HashMap::default(),
            free: Vec::new(),
            capacity,
            count: 0,
            structure_revision: 0,
            change_revision: 0,
        }
    }

    #[inline]
    pub(crate) fn index_component_slot(&mut self, type_id: TypeId, slot: usize) {
        let slots = self.component_slots.entry(type_id).or_default();
        if let Err(pos) = slots.binary_search(&slot) {
            slots.insert(pos, slot);
        }
    }

    #[inline]
    pub(crate) fn unindex_component_slot(&mut self, type_id: TypeId, slot: usize) {
        if let Some(slots) = self.component_slots.get_mut(&type_id)
            && let Ok(pos) = slots.binary_search(&slot)
        {
            slots.remove(pos);
        }
    }

    pub(crate) fn rebuild_component_slots(&mut self) {
        for vec in self.component_slots.values_mut() {
            vec.clear();
        }
        for (slot_idx, entry) in self.slots.iter().enumerate() {
            if let Some(node) = &entry.node {
                for &type_id in node.components.keys() {
                    self.component_slots
                        .entry(type_id)
                        .or_default()
                        .push(slot_idx);
                }
            }
        }
    }

    fn node(&self, id: NodeId) -> Result<&Node, SceneGraphError> {
        if id.scene != self.id {
            return Err(SceneGraphError::InvalidNode);
        }
        self.slots
            .get(id.slot)
            .filter(|slot| slot.generation == id.generation)
            .and_then(|slot| slot.node.as_ref())
            .ok_or(SceneGraphError::InvalidNode)
    }
    fn node_mut(&mut self, id: NodeId) -> Result<&mut Node, SceneGraphError> {
        if id.scene != self.id {
            return Err(SceneGraphError::InvalidNode);
        }
        self.slots
            .get_mut(id.slot)
            .filter(|slot| slot.generation == id.generation)
            .and_then(|slot| slot.node.as_mut())
            .ok_or(SceneGraphError::InvalidNode)
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[must_use]
    pub const fn identity(&self) -> SceneId {
        SceneId(self.id)
    }

    /// # Errors
    /// Rejects invalid parents/transforms and exceeding the configured capacity.
    pub fn spawn(
        &mut self,
        parent: Option<NodeId>,
        local: Transform,
    ) -> Result<NodeId, SceneGraphError> {
        let local_matrix = local.matrix()?;
        if let Some(parent) = parent {
            self.node(parent)?;
        }
        if self.count >= self.capacity {
            return Err(SceneGraphError::Capacity);
        }
        let slot = if let Some(slot) = self.free.pop() {
            slot
        } else {
            self.slots.push(Slot {
                generation: 0,
                node: None,
            });
            self.slots.len() - 1
        };
        let id = NodeId {
            scene: self.id,
            slot,
            generation: self.slots[slot].generation,
        };
        let (world, effective_active) = if let Some(parent) = parent {
            let parent = self.node(parent)?;
            (
                parent
                    .world
                    .and_then(|matrix| checked_world(matrix * local_matrix)),
                parent.effective_active,
            )
        } else {
            (Ok(local_matrix), true)
        };
        self.slots[slot].node = Some(Node {
            local,
            precise_translation: None,
            name: String::new(),
            active: true,
            world,
            effective_active,
            parent,
            children: Vec::new(),
            components: ComponentMap::default(),
        });
        if let Some(parent) = parent {
            self.node_mut(parent)?.children.push(id);
        }
        self.count += 1;
        self.bump_structure();
        Ok(id)
    }

    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn name(&self, id: NodeId) -> Result<&str, SceneGraphError> {
        Ok(&self.node(id)?.name)
    }

    /// Names are labels and need not be unique.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn set_name(&mut self, id: NodeId, name: impl Into<String>) -> Result<(), SceneGraphError> {
        self.node_mut(id)?.name = name.into();
        self.bump_change();
        Ok(())
    }

    /// Returns matching live nodes in slot order, including inactive nodes.
    pub fn find_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = NodeId> + 'a {
        self.nodes()
            .filter_map(move |(id, _, _)| (self.name(id).ok() == Some(name)).then_some(id))
    }

    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn active_self(&self, id: NodeId) -> Result<bool, SceneGraphError> {
        Ok(self.node(id)?.active)
    }

    /// Changes local activity without overwriting descendants' local flags.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn set_active(&mut self, id: NodeId, active: bool) -> Result<(), SceneGraphError> {
        if self.node(id)?.active != active {
            self.node_mut(id)?.active = active;
            self.refresh_subtree(id)?;
            self.bump_structure();
        }
        Ok(())
    }

    /// Effective activity requires the node and every ancestor to be active.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn active_in_hierarchy(&self, id: NodeId) -> Result<bool, SceneGraphError> {
        Ok(self.node(id)?.effective_active)
    }

    /// Visits effectively active component owners in slot order.
    /// Inactive nodes retain their components and transforms.
    pub fn active_components<T: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &T)> + '_ {
        self.slot_components::<T>()
            .filter(|(_, node, _)| node.effective_active)
            .map(|(id, _, value)| (id, value))
    }

    /// Live nodes holding `T`, in slot order, without re-validating each handle.
    fn slot_components<T: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &Node, &T)> + '_ {
        let key = TypeId::of::<T>();
        let indexed = self
            .component_slots
            .get(&key)
            .map_or(&[][..], Vec::as_slice);
        indexed.iter().filter_map(move |&slot| {
            let entry = self.slots.get(slot)?;
            let node = entry.node.as_ref()?;
            let value = node.components.get(&key)?.0.downcast_ref::<T>()?;
            Some((
                NodeId {
                    scene: self.id,
                    slot,
                    generation: entry.generation,
                },
                node,
                value,
            ))
        })
    }

    /// Visits effectively active owners containing both required component types.
    /// References are borrowed from the current graph, so replacement/removal cannot
    /// invalidate an outstanding iterator. Slot order is stable; no membership cache
    /// or associated-data allocation is introduced.
    pub fn active_components_with<A: Any + Send + Sync, B: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &A, &B)> + '_ {
        self.active_components_with_revisions::<A, B>()
            .map(|(owner, first, _, second, _)| (owner, first, second))
    }

    /// Active nodes holding both `A` and `B`, with each component's revision, in slot
    /// order. Iterates the smaller per-`TypeId` dense slot index in ascending slot order,
    /// resolving both components from the same node in $O(\min(|A|, |B|))$.
    pub fn active_components_with_revisions<A: Any + Send + Sync, B: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &A, ComponentRevision, &B, ComponentRevision)> + '_ {
        let first_key = TypeId::of::<A>();
        let second_key = TypeId::of::<B>();
        let first_slots = self
            .component_slots
            .get(&first_key)
            .map_or(&[][..], Vec::as_slice);
        let second_slots = self
            .component_slots
            .get(&second_key)
            .map_or(&[][..], Vec::as_slice);
        let candidate_slots = if first_slots.len() <= second_slots.len() {
            first_slots
        } else {
            second_slots
        };
        candidate_slots.iter().filter_map(move |&slot| {
            let entry = self.slots.get(slot)?;
            let node = entry.node.as_ref()?;
            if !node.effective_active {
                return None;
            }
            let first = node.components.get(&first_key)?;
            let first_value = first.0.downcast_ref::<A>()?;
            let second = node.components.get(&second_key)?;
            let second_value = second.0.downcast_ref::<B>()?;
            Some((
                NodeId {
                    scene: self.id,
                    slot,
                    generation: entry.generation,
                },
                first_value,
                first.1,
                second_value,
                second.1,
            ))
        })
    }

    /// Revisions of `A` and `B` on one node, validating the handle once.
    /// # Errors
    /// Rejects stale or foreign handles; a missing component yields `None`.
    pub fn component_revisions<A: Any + Send + Sync, B: Any + Send + Sync>(
        &self,
        id: NodeId,
    ) -> Result<(Option<ComponentRevision>, Option<ComponentRevision>), SceneGraphError> {
        let components = &self.node(id)?.components;
        Ok((
            components.get(&TypeId::of::<A>()).map(|value| value.1),
            components.get(&TypeId::of::<B>()).map(|value| value.1),
        ))
    }

    /// Attaches one value per Rust type; replacing a component returns its old value.
    /// Components are owned by the node and dropped when its subtree is removed.
    /// # Panics
    /// Panics if the process exhausts the u64 component revision space.
    /// # Errors
    /// Rejects stale or foreign handles before attaching the value.
    pub fn insert_component<T: Any + Send + Sync>(
        &mut self,
        id: NodeId,
        value: T,
    ) -> Result<Option<T>, SceneGraphError> {
        let type_id = TypeId::of::<T>();
        let old = self.node_mut(id)?.components.insert(
            type_id,
            Component(Box::new(value), next_component_revision()),
        );
        if old.is_none() {
            self.index_component_slot(type_id, id.slot);
        }
        self.bump_structure();
        Ok(old
            .and_then(|value| value.0.downcast::<T>().ok())
            .map(|value| *value))
    }

    /// # Errors
    /// Rejects stale or foreign handles; a missing component returns `None`.
    pub fn component<T: Any + Send + Sync>(
        &self,
        id: NodeId,
    ) -> Result<Option<&T>, SceneGraphError> {
        Ok(self
            .node(id)?
            .components
            .get(&TypeId::of::<T>())
            .and_then(|value| value.0.downcast_ref()))
    }

    /// Reads a component's current change token without changing it.
    /// Interior mutation through shared references is not tracked; callers must
    /// request mutable access when publishing changes to such components.
    /// # Errors
    /// Rejects stale or foreign owners; absent components return None.
    pub fn component_revision<T: Any + Send + Sync>(
        &self,
        id: NodeId,
    ) -> Result<Option<ComponentRevision>, SceneGraphError> {
        Ok(self
            .node(id)?
            .components
            .get(&TypeId::of::<T>())
            .map(|value| value.1))
    }

    /// Obtaining mutable access conservatively changes the component and change
    /// revisions without invalidating hierarchy/archetype `structure_revision`.
    /// Missing components do not consume a revision.
    /// # Panics
    /// Panics if the process exhausts the u64 component revision space.
    /// # Errors
    /// Rejects stale or foreign handles; a missing component returns `None`.
    pub fn component_mut<T: Any + Send + Sync>(
        &mut self,
        id: NodeId,
    ) -> Result<Option<&mut T>, SceneGraphError> {
        if !self.node(id)?.components.contains_key(&TypeId::of::<T>()) {
            return Ok(None);
        }
        self.bump_change();
        let value = self
            .node_mut(id)?
            .components
            .get_mut(&TypeId::of::<T>())
            .expect("component verified present");
        value.1 = next_component_revision();
        Ok(value.0.downcast_mut())
    }

    /// Detaches and returns a component without deleting the node.
    /// # Errors
    /// Rejects stale or foreign handles; a missing component returns `None`.
    pub fn remove_component<T: Any + Send + Sync>(
        &mut self,
        id: NodeId,
    ) -> Result<Option<T>, SceneGraphError> {
        let type_id = TypeId::of::<T>();
        let removed = self.node_mut(id)?.components.remove(&type_id);
        if removed.is_some() {
            self.unindex_component_slot(type_id, id.slot);
            self.bump_structure();
        }
        Ok(removed
            .and_then(|value| value.0.downcast::<T>().ok())
            .map(|value| *value))
    }

    /// Visits nodes with a component in stable slot order.
    pub fn components<T: Any + Send + Sync>(&self) -> impl Iterator<Item = (NodeId, &T)> + '_ {
        self.slot_components::<T>()
            .map(|(id, _, value)| (id, value))
    }

    /// Enumerates live nodes in slot order, with local transforms and parents.
    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, Transform, Option<NodeId>)> + '_ {
        self.slots.iter().enumerate().filter_map(|(slot, entry)| {
            entry.node.as_ref().map(|node| {
                (
                    NodeId {
                        scene: self.id,
                        slot,
                        generation: entry.generation,
                    },
                    node.local,
                    node.parent,
                )
            })
        })
    }

    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn local(&self, id: NodeId) -> Result<Transform, SceneGraphError> {
        Ok(self.node(id)?.local)
    }

    /// # Errors
    /// Rejects invalid handles and invalid transforms before mutation.
    pub fn set_local(&mut self, id: NodeId, local: Transform) -> Result<(), SceneGraphError> {
        let matrix = local.matrix()?;
        if self.node(id)?.local != local || self.node(id)?.precise_translation.is_some() {
            self.bump_change();
            let node = self.node_mut(id)?;
            node.local = local;
            node.precise_translation = None;
            self.refresh_subtree_with(id, Some(matrix))?;
        }
        Ok(())
    }

    /// Applies a transform batch with last-write-wins duplicates. Refreshes each
    /// affected subtree once, collapsing overlapping ancestor/descendant edits.
    /// # Errors
    /// Validates every handle/value before mutation; invalid input leaves the graph unchanged.
    pub fn set_locals(&mut self, edits: &[(NodeId, Transform)]) -> Result<(), SceneGraphError> {
        if edits.is_empty() {
            return Ok(());
        }
        // A single edit cannot overlap another dirty subtree. Avoid scene-sized
        // scratch allocation and ancestor scanning for this common editor path.
        if let [(id, local)] = edits {
            return self.set_local(*id, *local);
        }
        for &(id, local) in edits {
            self.node(id)?;
            local.matrix()?;
        }
        // Sparse batches (the editor's per-tick case) avoid scene-sized scratch
        // vectors: edits are ordered by slot (stable, so the last write to a slot still
        // wins) and dirty ancestry is tested by binary search. Dense batches keep the
        // linear scratch path, which is cheaper once most slots are edited anyway.
        self.bump_change();
        let roots = if edits.len().saturating_mul(8) < self.slots.len() {
            self.dirty_roots_sparse(edits)?
        } else {
            self.dirty_roots_dense(edits)?
        };
        for root in roots {
            self.refresh_subtree(root)?;
        }
        Ok(())
    }

    /// Applies a sparse batch and returns the dirty subtree roots in edit order.
    fn dirty_roots_sparse(
        &mut self,
        edits: &[(NodeId, Transform)],
    ) -> Result<Vec<NodeId>, SceneGraphError> {
        let mut ordered: Vec<(usize, usize)> = edits
            .iter()
            .enumerate()
            .map(|(index, (id, _))| (id.slot, index))
            .collect();
        ordered.sort_by_key(|&(slot, _)| slot);
        let mut dirty_slots = Vec::with_capacity(ordered.len());
        let mut unique = Vec::with_capacity(ordered.len());
        let mut position = 0;
        while position < ordered.len() {
            let slot = ordered[position].0;
            let mut last = position;
            while last + 1 < ordered.len() && ordered[last + 1].0 == slot {
                last += 1;
            }
            let (id, local) = edits[ordered[last].1];
            position = last + 1;
            if self.node(id)?.local != local || self.node(id)?.precise_translation.is_some() {
                let node = self.node_mut(id)?;
                node.local = local;
                node.precise_translation = None;
                dirty_slots.push(slot);
                unique.push(id);
            }
        }
        let mut roots = Vec::new();
        for id in unique {
            let mut ancestor = self.node(id)?.parent;
            let mut covered = false;
            while let Some(parent) = ancestor {
                if dirty_slots.binary_search(&parent.slot).is_ok() {
                    covered = true;
                    break;
                }
                ancestor = self.node(parent)?.parent;
            }
            if !covered {
                roots.push(id);
            }
        }
        Ok(roots)
    }

    /// Applies a dense batch with slot-indexed scratch and returns the dirty roots.
    fn dirty_roots_dense(
        &mut self,
        edits: &[(NodeId, Transform)],
    ) -> Result<Vec<NodeId>, SceneGraphError> {
        let mut values = vec![None; self.slots.len()];
        let mut unique = Vec::with_capacity(edits.len());
        for &(id, local) in edits {
            if values[id.slot].is_none() {
                unique.push(id);
            }
            values[id.slot] = Some(local);
        }
        let mut dirty = vec![false; self.slots.len()];
        for &id in &unique {
            if let Some(local) = values[id.slot]
                && (self.node(id)?.local != local || self.node(id)?.precise_translation.is_some())
            {
                let node = self.node_mut(id)?;
                node.local = local;
                node.precise_translation = None;
                dirty[id.slot] = true;
            }
        }
        let mut roots = Vec::new();
        for id in unique {
            if !dirty[id.slot] {
                continue;
            }
            let mut ancestor = self.node(id)?.parent;
            let mut covered = false;
            while let Some(parent) = ancestor {
                if dirty[parent.slot] {
                    covered = true;
                    break;
                }
                ancestor = self.node(parent)?.parent;
            }
            if !covered {
                roots.push(id);
            }
        }
        Ok(roots)
    }

    /// Returns the immediate parent of a live scene node.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn parent(&self, id: NodeId) -> Result<Option<NodeId>, SceneGraphError> {
        Ok(self.node(id)?.parent)
    }

    /// Changes parent while preserving the local transform.
    /// # Errors
    /// Rejects stale/foreign handles and cycles without changing the hierarchy.
    pub fn reparent(&mut self, id: NodeId, parent: Option<NodeId>) -> Result<(), SceneGraphError> {
        let old_parent = self.node(id)?.parent;
        let mut ancestor = parent;
        while let Some(current) = ancestor {
            if current == id {
                return Err(SceneGraphError::Cycle);
            }
            ancestor = self.node(current)?.parent;
        }
        if old_parent == parent {
            return Ok(());
        }
        if let Some(old) = old_parent {
            self.node_mut(old)?.children.retain(|&child| child != id);
        }
        if let Some(new) = parent {
            self.node_mut(new)?.children.push(id);
        }
        self.node_mut(id)?.parent = parent;
        self.refresh_subtree(id)?;
        self.bump_structure();
        Ok(())
    }

    /// # Errors
    /// Rejects stale/foreign handles and floating-point overflow in composed transforms.
    pub fn world_matrix(&self, id: NodeId) -> Result<Mat4, SceneGraphError> {
        self.node(id)?.world
    }

    /// Stores a double-precision local translation alongside the existing scene transform.
    /// Subsequent ordinary local transform edits replace that translation.
    pub fn set_precise_translation(
        &mut self,
        id: NodeId,
        translation: DVec3,
    ) -> Result<(), SceneGraphError> {
        self.set_locals_with_precise_translations(&[(id, self.local(id)?, Some(translation))])
    }

    /// Publishes transforms and their optional precise local translations as a batch.
    /// Repeated handles use the final edit.
    pub fn set_locals_with_precise_translations(
        &mut self,
        edits: &[(NodeId, Transform, Option<DVec3>)],
    ) -> Result<(), SceneGraphError> {
        let locals = edits
            .iter()
            .map(|&(id, mut local, translation)| {
                if let Some(translation) = translation {
                    local.translation = translation.as_vec3();
                }
                (id, local)
            })
            .collect::<Vec<_>>();
        self.set_locals(&locals)?;
        for &(id, _, translation) in edits {
            self.node_mut(id)?.precise_translation = translation;
        }
        Ok(())
    }

    pub fn precise_translation_bits(
        &self,
        id: NodeId,
    ) -> Result<Option<[u64; 3]>, SceneGraphError> {
        Ok(self
            .node(id)?
            .precise_translation
            .map(|value| value.to_array().map(f64::to_bits)))
    }

    /// Returns the stored local translation, retaining any double-precision position.
    pub fn local_translation_f64(&self, id: NodeId) -> Result<DVec3, SceneGraphError> {
        let node = self.node(id)?;
        Ok(node
            .precise_translation
            .unwrap_or_else(|| node.local.translation.as_dvec3()))
    }

    /// Composes the hierarchy using the precise translations where present.
    pub fn precise_world_matrix(&self, id: NodeId) -> Result<DMat4, SceneGraphError> {
        let mut world = DMat4::IDENTITY;
        let mut current = Some(id);
        while let Some(id) = current {
            let node = self.node(id)?;
            let mut local = node.local.matrix()?.as_dmat4();
            local.w_axis = node
                .precise_translation
                .unwrap_or_else(|| node.local.translation.as_dvec3())
                .extend(1.);
            world = local * world;
            current = node.parent;
        }
        if world.is_finite() {
            Ok(world)
        } else {
            Err(SceneGraphError::WorldOverflow)
        }
    }

    // Eager propagation preserves constant-time queries for every consumer.
    // Iterative traversal supports deep hierarchies without stack recursion.
    fn refresh_subtree(&mut self, root: NodeId) -> Result<(), SceneGraphError> {
        self.refresh_subtree_with(root, None)
    }

    /// Recomputes world matrices and effective activity below `root`; `root_matrix`
    /// is the root's already validated local matrix when the caller has it.
    fn refresh_subtree_with(
        &mut self,
        root: NodeId,
        root_matrix: Option<Mat4>,
    ) -> Result<(), SceneGraphError> {
        // Leaves, the common case for per-behavior edits, need no traversal stack.
        if self.node(root)?.children.is_empty() {
            return self.refresh_node(root, root_matrix);
        }
        let mut pending = vec![root];
        let mut root_matrix = root_matrix;
        while let Some(id) = pending.pop() {
            let node = self.node(id)?;
            let local = match root_matrix.take() {
                Some(matrix) if id == root => matrix,
                _ => node.local.matrix()?,
            };
            let active = node.active;
            let (world, effective_active) = if let Some(parent) = node.parent {
                let parent = self.node(parent)?;
                (
                    parent
                        .world
                        .and_then(|matrix| checked_world(matrix * local)),
                    active && parent.effective_active,
                )
            } else {
                (Ok(local), active)
            };
            let node = self.node_mut(id)?;
            node.world = world;
            node.effective_active = effective_active;
            pending.extend(node.children.iter().copied());
        }
        Ok(())
    }

    /// Recomputes one childless node's world matrix and effective activity.
    fn refresh_node(&mut self, id: NodeId, matrix: Option<Mat4>) -> Result<(), SceneGraphError> {
        let node = self.node(id)?;
        let local = match matrix {
            Some(matrix) => matrix,
            None => node.local.matrix()?,
        };
        let active = node.active;
        let (world, effective_active) = if let Some(parent) = node.parent {
            let parent = self.node(parent)?;
            (
                parent
                    .world
                    .and_then(|matrix| checked_world(matrix * local)),
                active && parent.effective_active,
            )
        } else {
            (Ok(local), active)
        };
        let node = self.node_mut(id)?;
        node.world = world;
        node.effective_active = effective_active;
        Ok(())
    }

    /// Deletes the complete subtree and invalidates all its handles.
    ///
    /// # Panics
    /// Panics if internal hierarchy invariants are broken; the public mutation
    /// methods preserve these invariants.
    /// # Errors
    /// Rejects invalid handles before mutation.
    pub fn remove_subtree(&mut self, root: NodeId) -> Result<usize, SceneGraphError> {
        let parent = self.node(root)?.parent;
        if let Some(parent) = parent {
            self.node_mut(parent)?.children.retain(|&id| id != root);
        }
        let mut pending = vec![root];
        let mut removed = 0;
        let mut removed_by_type: HashMap<TypeId, Vec<usize>, FastHashBuilder> = HashMap::default();
        while let Some(id) = pending.pop() {
            let slot = &mut self.slots[id.slot];
            let node = slot
                .node
                .take()
                .expect("validated hierarchy contains live children");
            // Exhausted generations retire the slot permanently.
            if let Some(generation) = slot.generation.checked_add(1) {
                slot.generation = generation;
                self.free.push(id.slot);
            }
            for &type_id in node.components.keys() {
                removed_by_type.entry(type_id).or_default().push(id.slot);
            }
            pending.extend(node.children);
            removed += 1;
        }
        for (type_id, mut dead_slots) in removed_by_type {
            if dead_slots.len() == 1 {
                self.unindex_component_slot(type_id, dead_slots[0]);
            } else if let Some(indexed) = self.component_slots.get_mut(&type_id) {
                dead_slots.sort_unstable();
                indexed.retain(|slot| dead_slots.binary_search(slot).is_err());
            }
        }
        self.count -= removed;
        self.bump_structure();
        Ok(removed)
    }
}

fn checked_world(matrix: Mat4) -> Result<Mat4, SceneGraphError> {
    if matrix.is_finite() {
        Ok(matrix)
    } else {
        Err(SceneGraphError::WorldOverflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn position(x: f32) -> Transform {
        Transform {
            translation: Vec3::new(x, 0.0, 0.0),
            ..Default::default()
        }
    }

    #[test]
    fn precise_translation_batch_preserves_subtree_and_rejects_invalid_edits() {
        let mut graph = SceneGraph::new(2);
        let root = graph.spawn(None, Transform::default()).unwrap();
        let child = graph.spawn(Some(root), Transform::default()).unwrap();
        let translation = DVec3::new(0., -260.1952625000003, 0.);
        graph.set_precise_translation(root, translation).unwrap();
        assert_eq!(
            graph.precise_world_matrix(child).unwrap().w_axis.truncate(),
            translation
        );

        let edits = [
            (root, Transform::default(), Some(DVec3::ZERO)),
            (child, Transform::default(), Some(DVec3::splat(f64::NAN))),
        ];
        assert!(graph.set_locals_with_precise_translations(&edits).is_err());
        assert_eq!(
            graph.precise_world_matrix(root).unwrap().w_axis.truncate(),
            translation
        );

        let rounded = graph.local(root).unwrap();
        graph
            .set_locals(&[(root, rounded), (child, Transform::default())])
            .unwrap();
        assert_eq!(
            graph.precise_world_matrix(child).unwrap().w_axis.truncate(),
            rounded.translation.as_dvec3()
        );
    }

    #[test]
    fn parent_motion_propagates_and_reparent_is_local() {
        let mut graph = SceneGraph::new(4);
        let a = graph
            .spawn(
                None,
                Transform {
                    scale: Vec3::splat(2.0),
                    ..position(3.0)
                },
            )
            .unwrap();
        let b = graph.spawn(Some(a), position(4.0)).unwrap();
        assert!(
            (graph
                .world_matrix(b)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .x
                - 11.0)
                .abs()
                < 1e-5
        );
        graph.set_local(a, position(9.0)).unwrap();
        assert!(
            (graph
                .world_matrix(b)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .x
                - 13.0)
                .abs()
                < 1e-5
        );
        graph.reparent(b, None).unwrap();
        assert!(
            (graph
                .world_matrix(b)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .x
                - 4.0)
                .abs()
                < 1e-5
        );
    }

    #[test]
    fn cycles_foreign_and_stale_handles_cannot_mutate() {
        let mut graph = SceneGraph::new(3);
        let root = graph.spawn(None, position(1.0)).unwrap();
        let child = graph.spawn(Some(root), position(2.0)).unwrap();
        let before = graph.world_matrix(child).unwrap();
        assert_eq!(
            graph.reparent(root, Some(child)),
            Err(SceneGraphError::Cycle)
        );
        assert_eq!(graph.world_matrix(child).unwrap(), before);
        let foreign = SceneGraph::new(1).spawn(None, position(0.0)).unwrap();
        assert_eq!(
            graph.reparent(child, Some(foreign)),
            Err(SceneGraphError::InvalidNode)
        );
        assert_eq!(graph.remove_subtree(root).unwrap(), 2);
        let replacement = graph.spawn(None, position(0.0)).unwrap();
        assert_ne!(replacement, child);
        assert_eq!(
            graph.set_local(child, position(99.0)),
            Err(SceneGraphError::InvalidNode)
        );
        assert_eq!(graph.world_matrix(root), Err(SceneGraphError::InvalidNode));
    }

    #[test]
    fn invalid_transform_and_capacity_leave_scene_intact() {
        let mut graph = SceneGraph::new(1);
        let id = graph.spawn(None, position(1.0)).unwrap();
        assert_eq!(
            graph.spawn(None, position(2.0)),
            Err(SceneGraphError::Capacity)
        );
        assert_eq!(
            graph.set_local(id, position(f32::NAN)),
            Err(SceneGraphError::InvalidTransform)
        );
        assert_eq!(graph.len(), 1);
        assert!(graph.world_matrix(id).unwrap().is_finite());
    }
    #[test]
    fn deep_subtree_removal_is_iterative_and_reusable() {
        let mut graph = SceneGraph::new(8192);
        let root = graph.spawn(None, Transform::default()).unwrap();
        let mut tip = root;
        for _ in 1..8192 {
            tip = graph.spawn(Some(tip), Transform::default()).unwrap();
        }
        assert_eq!(graph.world_matrix(tip).unwrap(), Mat4::IDENTITY);
        assert_eq!(graph.nodes().count(), 8192);
        assert_eq!(graph.remove_subtree(root).unwrap(), 8192);
        assert!(graph.is_empty());
        assert_eq!(graph.nodes().count(), 0);
        let reused = graph.spawn(None, Transform::default()).unwrap();
        assert_ne!(tip, reused);
        assert_eq!(graph.world_matrix(tip), Err(SceneGraphError::InvalidNode));
    }

    #[test]
    fn composed_overflow_is_reported_without_changing_nodes() {
        let mut graph = SceneGraph::new(2);
        let root = graph
            .spawn(
                None,
                Transform {
                    scale: Vec3::splat(f32::MAX),
                    ..Default::default()
                },
            )
            .unwrap();
        let child = graph
            .spawn(
                Some(root),
                Transform {
                    scale: Vec3::splat(2.0),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            graph.world_matrix(child),
            Err(SceneGraphError::WorldOverflow)
        );
        assert_eq!(graph.len(), 2);
        graph.set_local(root, Transform::default()).unwrap();
        assert!(graph.world_matrix(child).unwrap().is_finite());
    }
}

#[cfg(test)]
mod component_tests {
    use super::*;
    #[test]
    fn gameplay_components_replace_query_mutate_and_detach() {
        let mut scene = SceneGraph::new(3);
        let player = scene.spawn(None, Transform::default()).unwrap();
        let other = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(scene.insert_component(player, 100_u32), Ok(None));
        assert_eq!(scene.insert_component(player, 80_u32), Ok(Some(100)));
        scene
            .insert_component(player, String::from("player"))
            .unwrap();
        scene.insert_component(other, 20_u32).unwrap();
        *scene.component_mut::<u32>(player).unwrap().unwrap() -= 10;
        assert_eq!(
            scene
                .components::<u32>()
                .map(|(_, hp)| *hp)
                .collect::<Vec<_>>(),
            vec![70, 20]
        );
        assert_eq!(scene.remove_component::<u32>(player), Ok(Some(70)));
        assert_eq!(scene.component::<u32>(player), Ok(None));
        assert_eq!(
            scene.component::<String>(player).unwrap().unwrap(),
            "player"
        );
    }
    #[test]
    fn subtree_drops_components_and_reused_handles_cannot_access_them() {
        struct Lifetime(std::sync::Arc<std::sync::atomic::AtomicUsize>);
        impl Drop for Lifetime {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
        let dropped = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut scene = SceneGraph::new(2);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        for id in [root, child] {
            scene
                .insert_component(id, Lifetime(dropped.clone()))
                .unwrap();
        }
        let foreign = SceneGraph::new(1)
            .spawn(None, Transform::default())
            .unwrap();
        assert_eq!(
            scene.insert_component(foreign, 5_u32),
            Err(SceneGraphError::InvalidNode)
        );
        scene.remove_subtree(root).unwrap();
        assert_eq!(dropped.load(Ordering::Relaxed), 2);
        let replacement = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(
            scene.component::<u32>(child),
            Err(SceneGraphError::InvalidNode)
        );
        assert_eq!(scene.component::<u32>(replacement), Ok(None));
    }
}

#[cfg(test)]
mod activity_tests {
    use super::*;
    #[test]
    fn hierarchy_activity_preserves_child_state_and_changes_with_parenting() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        let leaf = scene.spawn(Some(child), Transform::default()).unwrap();
        for id in [root, child, leaf] {
            scene.insert_component(id, 1_u32).unwrap();
        }
        scene.set_active(root, false).unwrap();
        assert_eq!(scene.active_components::<u32>().count(), 0);
        assert_eq!(scene.active_self(child), Ok(true));
        scene.set_active(child, false).unwrap();
        scene.set_active(root, true).unwrap();
        assert_eq!(scene.active_components::<u32>().count(), 1);
        scene.reparent(leaf, None).unwrap();
        assert_eq!(scene.active_in_hierarchy(leaf), Ok(true));
        assert_eq!(scene.components::<u32>().count(), 3);
        scene.remove_subtree(child).unwrap();
        assert_eq!(
            scene.set_active(child, true),
            Err(SceneGraphError::InvalidNode)
        );
    }
    #[test]
    fn names_are_nonunique_labels_and_reused_slots_have_clean_metadata() {
        let mut scene = SceneGraph::new(2);
        let a = scene.spawn(None, Transform::default()).unwrap();
        let b = scene.spawn(None, Transform::default()).unwrap();
        scene.set_name(a, "enemy").unwrap();
        scene.set_name(b, "enemy").unwrap();
        assert_eq!(scene.find_named("enemy").collect::<Vec<_>>(), vec![a, b]);
        scene.set_active(a, false).unwrap();
        scene.remove_subtree(a).unwrap();
        let replacement = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(scene.name(replacement), Ok(""));
        assert_eq!(scene.active_self(replacement), Ok(true));
        assert_eq!(scene.name(a), Err(SceneGraphError::InvalidNode));
        assert_eq!(scene.find_named("enemy").collect::<Vec<_>>(), vec![b]);
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    fn oracle(scene: &SceneGraph, id: NodeId) -> Mat4 {
        let mut ancestors = Vec::new();
        let mut current = Some(id);
        while let Some(id) = current {
            let node = scene.node(id).unwrap();
            ancestors.push(node.local.matrix().unwrap());
            current = node.parent;
        }
        ancestors
            .into_iter()
            .rev()
            .fold(Mat4::IDENTITY, |world, local| world * local)
    }
    #[test]
    fn cache_matches_full_recompute_after_edits_reparenting_and_reuse() {
        let mut scene = SceneGraph::new(128);
        let mut ids = Vec::new();
        for i in 0..128 {
            let parent = if i == 0 { None } else { Some(ids[(i - 1) / 2]) };
            ids.push(scene.spawn(parent, Transform::default()).unwrap());
        }
        for round in 0..80 {
            let id = ids[(round * 17) % ids.len()];
            scene
                .set_local(
                    id,
                    Transform {
                        translation: Vec3::new(0.125, 1.0, -0.5),
                        rotation: Quat::from_rotation_y(0.3),
                        scale: Vec3::splat(1.01),
                    },
                )
                .unwrap();
            scene.set_active(id, round % 3 != 0).unwrap();
            for (id, _, _) in scene.nodes() {
                assert!(
                    scene
                        .world_matrix(id)
                        .unwrap()
                        .abs_diff_eq(oracle(&scene, id), 1e-4)
                );
                let mut expected = true;
                let mut current = Some(id);
                while let Some(id) = current {
                    let node = scene.node(id).unwrap();
                    expected &= node.active;
                    current = node.parent;
                }
                assert_eq!(scene.active_in_hierarchy(id), Ok(expected));
            }
        }
        scene.reparent(ids[1], None).unwrap();
        assert!(
            scene
                .world_matrix(ids[127])
                .unwrap()
                .abs_diff_eq(oracle(&scene, ids[127]), 1e-4)
        );
        let leaf = ids[127];
        scene.remove_subtree(leaf).unwrap();
        let new = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(scene.world_matrix(leaf), Err(SceneGraphError::InvalidNode));
        assert_eq!(scene.world_matrix(new), Ok(Mat4::IDENTITY));
        assert_eq!(scene.active_in_hierarchy(new), Ok(true));
    }
    #[test]
    fn single_batch_edit_preserves_descendants_and_rejects_stale_handles() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        let leaf = scene.spawn(Some(child), Transform::default()).unwrap();
        let moved = Transform {
            translation: Vec3::Y,
            ..Transform::default()
        };
        scene.set_locals(&[(child, moved)]).unwrap();
        assert_eq!(
            scene
                .world_matrix(leaf)
                .unwrap()
                .transform_point3(Vec3::ZERO),
            Vec3::Y
        );
        let before = scene.world_matrix(leaf).unwrap();
        let invalid = Transform {
            translation: Vec3::splat(f32::NAN),
            ..moved
        };
        assert!(scene.set_locals(&[(child, invalid)]).is_err());
        assert_eq!(scene.world_matrix(leaf).unwrap(), before);
        scene.remove_subtree(child).unwrap();
        assert_eq!(
            scene.set_locals(&[(child, moved)]),
            Err(SceneGraphError::InvalidNode)
        );
    }

    #[test]
    fn batch_edits_match_oracle_and_invalid_batch_is_atomic() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        let leaf = scene.spawn(Some(child), Transform::default()).unwrap();
        let x = Transform {
            translation: Vec3::X,
            ..Transform::default()
        };
        let y = Transform {
            translation: Vec3::Y,
            ..Transform::default()
        };
        scene
            .set_locals(&[(child, x), (root, x), (child, y), (leaf, x)])
            .unwrap();
        assert!(
            scene
                .world_matrix(leaf)
                .unwrap()
                .abs_diff_eq(oracle(&scene, leaf), 1e-6)
        );
        assert!(
            scene
                .world_matrix(leaf)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .abs_diff_eq(Vec3::new(2.0, 1.0, 0.0), 1e-6)
        );
        let before = scene.world_matrix(leaf).unwrap();
        let bad = Transform {
            translation: Vec3::splat(f32::NAN),
            ..Transform::default()
        };
        assert!(scene.set_locals(&[(root, y), (child, bad)]).is_err());
        assert_eq!(scene.world_matrix(leaf).unwrap(), before);
    }
}

#[cfg(test)]
mod change_token_tests;
