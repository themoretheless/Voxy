//! Per-client identity, roles/capabilities, revocation and command authorization.
//!
//! Identity mode is additive and opt-in (`--identities FILE`): when disabled,
//! legacy v1/scoped wire and exact-leaf TLS roles are unchanged. When enabled,
//! clients send versioned `VXID\x01` requests carrying an identity name and a
//! keyed request tag; replies are versioned `VXIR\x01` envelopes binding the
//! identity name, role, policy generation, nonce and exact inner scoped reply
//! payload under a per-identity BLAKE3 tag. Authorization failures may return a
//! clear `VXIE\x01` error frame before any state, input queue, checkpoint
//! capture or client-visible output changes.
//!
//! Config is strict JSON: named roles map to capability sets; identities carry
//! a role, a per-identity key file and optional certificate fingerprint
//! (BLAKE3-256 over leaf certificate DER); `enabled:false` or the top-level
//! `revoked` list revokes an identity. Reloads are detected by content on each
//! identity request; a malformed reload keeps the previous state internally but
//! fails closed (all identity requests rejected) until the file becomes valid.
//! Role/capability/key/certificate/enabled changes invalidate that identity's
//! existing sessions; reconnecting requires a fresh session id. Valid reloads
//! advance the identity-mode epoch, forcing clients to refresh epoch state.
//!
//! Audit counters are exposed by [`IdentityAuthority::audit`] and written to
//! `<config>.audit.json`.

use crate::SnapshotBaseline;
use crate::replication_session_auth::{ReplicationKey, verify_scoped_record_tag};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Versioned identity request envelope header.
pub const IDENTITY_REQUEST_HEADER: [u8; 5] = *b"VXID\x01";
/// Versioned identity reply envelope header.
pub const IDENTITY_REPLY_HEADER: [u8; 5] = *b"VXIR\x01";
/// Clear authorization/config error frame header.
pub const IDENTITY_ERROR_HEADER: [u8; 5] = *b"VXIE\x01";
/// Domain for identity request tags.
pub const IDENTITY_REQUEST_TAG_DOMAIN: &[u8] = b"voxy.replication.identity-request.v1";
/// Domain for identity reply envelope tags.
pub const IDENTITY_REPLY_TAG_DOMAIN: &[u8] = b"voxy.replication.identity-reply.v1";
/// Domain for per-identity key fingerprints / nonce-file separation.
pub(crate) const KEY_FINGERPRINT_DOMAIN: &[u8] = b"voxy.replication.identity-key.v1";
/// Domain for certificate fingerprints (`BLAKE3-256(leaf DER)`).
const CERT_FINGERPRINT_DOMAIN: &[u8] = b"voxy.replication.identity-cert.v1";
/// Domain for per-identity definition hashes.
pub(crate) const DEFINITION_HASH_DOMAIN: &[u8] = b"voxy.replication.identity-definition.v1";
pub(crate) const MAX_IDENTITY_NAME_BYTES: usize = 64;
pub(crate) const MAX_ROLE_NAME_BYTES: usize = 32;
const MAX_ERROR_BYTES: usize = 4096;
const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
const TAG_BYTES: usize = 32;

/// Fine-grained command capabilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Watch,
    Save,
    Send,
    Applied,
    Checkpoint,
    Character,
    Prediction,
    Input,
}

impl Capability {
    /// All supported capabilities in command-matrix order.
    pub const ALL: [Capability; 8] = [
        Self::Watch,
        Self::Save,
        Self::Send,
        Self::Applied,
        Self::Checkpoint,
        Self::Character,
        Self::Prediction,
        Self::Input,
    ];

    /// Stable wire/config name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Watch => "watch",
            Self::Save => "save",
            Self::Send => "send",
            Self::Applied => "applied",
            Self::Checkpoint => "checkpoint",
            Self::Character => "character",
            Self::Prediction => "prediction",
            Self::Input => "input",
        }
    }

    /// Parses a config/wire capability name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|cap| cap.name() == name)
    }
}

/// Identity-mode command families mapped to wire family bytes and capabilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IdentityCommand {
    /// Scoped snapshot (`watch`), family 0, capability `watch`.
    Snapshot,
    /// Scoped prediction, family 1, capability `prediction`.
    Prediction,
    /// Scoped character snapshot, family 2, capability `character`.
    Character,
    /// Scoped checkpoint export, family 3, capability `checkpoint`.
    Checkpoint,
    /// Unsequenced input, family 4, capability `input`.
    UnsequencedInput,
    /// Sequenced input (`send`), family 5, capability `send`.
    SequencedInput,
    /// Applied-input query, family 6, capability `applied`.
    Applied,
    /// Client save checkpoint (`save`), family 8, capability `save`.
    Save,
}

impl IdentityCommand {
    /// Wire family byte.
    #[must_use]
    pub const fn family(self) -> u8 {
        match self {
            Self::Snapshot => 0,
            Self::Prediction => 1,
            Self::Character => 2,
            Self::Checkpoint => 3,
            Self::UnsequencedInput => 4,
            Self::SequencedInput => 5,
            Self::Applied => 6,
            Self::Save => 8,
        }
    }

    /// Maps a wire family byte to a command.
    #[must_use]
    pub fn from_family(family: u8) -> Option<Self> {
        match family {
            0 => Some(Self::Snapshot),
            1 => Some(Self::Prediction),
            2 => Some(Self::Character),
            3 => Some(Self::Checkpoint),
            4 => Some(Self::UnsequencedInput),
            5 => Some(Self::SequencedInput),
            6 => Some(Self::Applied),
            8 => Some(Self::Save),
            _ => None,
        }
    }

    /// Required capability.
    #[must_use]
    pub const fn capability(self) -> Capability {
        match self {
            Self::Snapshot => Capability::Watch,
            Self::Prediction => Capability::Prediction,
            Self::Character => Capability::Character,
            Self::Checkpoint => Capability::Checkpoint,
            Self::UnsequencedInput => Capability::Input,
            Self::SequencedInput => Capability::Send,
            Self::Applied => Capability::Applied,
            Self::Save => Capability::Save,
        }
    }

    /// Human/wire command name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Snapshot => "watch",
            Self::Prediction => "prediction",
            Self::Character => "character",
            Self::Checkpoint => "checkpoint",
            Self::UnsequencedInput => "input",
            Self::SequencedInput => "send",
            Self::Applied => "applied",
            Self::Save => "save",
        }
    }
}

/// Wire / configuration errors for identity frames.
#[derive(Debug, thiserror::Error)]
pub enum IdentityWireError {
    #[error("identity wire I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid identity frame: {0}")]
    Invalid(String),
    #[error("identity request authentication failed")]
    Authentication,
    #[error("server rejected identity request: {0}")]
    Rejected(String),
}

/// Identity config validation/load errors.
#[derive(Debug, thiserror::Error)]
pub enum IdentityConfigError {
    #[error("identity config {path}: {message}")]
    Invalid { path: PathBuf, message: String },
}

/// Identity authorization failures (clear, auditable reasons).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdentityAuthError {
    #[error("identity config reload failed: {0}")]
    ConfigReload(String),
    #[error("unknown identity '{0}'")]
    UnknownIdentity(String),
    #[error("identity '{0}' is revoked")]
    RevokedIdentity(String),
    #[error("identity '{0}' certificate fingerprint mismatch")]
    CertificateMismatch(String),
    #[error("identity '{0}' request authentication failed")]
    SpoofedIdentity(String),
    #[error(
        "identity '{0}' session/epoch invalidated by policy change; reconnect with a new session"
    )]
    SessionInvalidated(String),
    #[error("identity '{identity}' role '{role}' lacks capability '{capability}'")]
    CapabilityDenied {
        identity: String,
        role: String,
        capability: &'static str,
    },
    #[error("identity '{0}' nonce reservation failed: {1}")]
    Nonce(String, String),
}

impl IdentityAuthError {
    /// Stable audit reason name.
    #[must_use]
    pub const fn reason(&self) -> &'static str {
        match self {
            Self::ConfigReload(_) => "config_reload_failed",
            Self::UnknownIdentity(_) => "unknown_identity",
            Self::RevokedIdentity(_) => "revoked_identity",
            Self::CertificateMismatch(_) => "certificate_mismatch",
            Self::SpoofedIdentity(_) => "spoofed_identity",
            Self::SessionInvalidated(_) => "session_invalidated",
            Self::CapabilityDenied { .. } => "capability_denied",
            Self::Nonce(..) => "nonce_failure",
        }
    }
}

/// Strictly validates an identity or role name (safe on wire and in file names).
/// # Errors
/// Returns a human-readable reason.
pub fn validate_identity_name(name: &str, max_bytes: usize) -> Result<(), String> {
    if name.is_empty() || name.len() > max_bytes {
        return Err(format!("name must be 1..={max_bytes} bytes"));
    }
    let mut bytes = name.bytes();
    let first = bytes.next().ok_or("empty name")?;
    if !first.is_ascii_alphanumeric() {
        return Err("name must start with an ASCII letter or digit".into());
    }
    if !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
        return Err("name may contain only ASCII letters, digits, '_' and '-'".into());
    }
    Ok(())
}

pub(crate) fn validate_role_name(name: &str) -> Result<(), String> {
    validate_identity_name(name, MAX_ROLE_NAME_BYTES).map_err(|reason| format!("role {reason}"))
}

/// Computes the BLAKE3-256 certificate fingerprint (lower-case hex).
#[must_use]
pub fn certificate_fingerprint_hex(certificate_der: &[u8]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(CERT_FINGERPRINT_DOMAIN);
    hasher.update(certificate_der);
    let bytes = hasher.finalize();
    let mut text = String::with_capacity(64);
    for byte in bytes.as_bytes() {
        use std::fmt::Write as _;
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// Computes the BLAKE3-256 certificate fingerprint bytes.
#[must_use]
pub fn certificate_fingerprint(certificate_der: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(CERT_FINGERPRINT_DOMAIN);
    hasher.update(certificate_der);
    *hasher.finalize().as_bytes()
}

pub(crate) fn parse_cert_fingerprint(hex: &str) -> Result<[u8; 32], String> {
    if hex.len() != 64 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("cert_fingerprint must be 64 hexadecimal digits".into());
    }
    let mut bytes = [0u8; 32];
    for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
        let high = (pair[0] as char)
            .to_digit(16)
            .ok_or("invalid cert_fingerprint hex")?;
        let low = (pair[1] as char)
            .to_digit(16)
            .ok_or("invalid cert_fingerprint hex")?;
        bytes[index] = u8::try_from((high << 4) | low).map_err(|_| "invalid cert_fingerprint")?;
    }
    Ok(bytes)
}

fn read_name(
    reader: &mut impl Read,
    limit: usize,
    label: &str,
) -> Result<String, IdentityWireError> {
    let mut len = [0u8; 1];
    reader.read_exact(&mut len)?;
    let len = usize::from(len[0]);
    if len == 0 || len > limit {
        return Err(IdentityWireError::Invalid(format!(
            "invalid {label} length {len}"
        )));
    }
    let mut bytes = vec![0u8; len];
    reader.read_exact(&mut bytes)?;
    let name = String::from_utf8(bytes)
        .map_err(|_| IdentityWireError::Invalid(format!("invalid {label} UTF-8")))?;
    validate_identity_name(&name, limit).map_err(|reason| {
        IdentityWireError::Invalid(format!("invalid {label} '{name}': {reason}"))
    })?;
    Ok(name)
}

fn request_tag_input(
    command: IdentityCommand,
    identity: &str,
    session_id: u64,
    epoch: u64,
    body: &[u8],
) -> Vec<u8> {
    let mut signed = Vec::with_capacity(5 + 1 + 1 + identity.len() + 8 + 8 + 4 + body.len());
    signed.extend_from_slice(&IDENTITY_REQUEST_HEADER);
    signed.push(command.family());
    signed.push(u8::try_from(identity.len()).unwrap_or(0));
    signed.extend_from_slice(identity.as_bytes());
    signed.extend_from_slice(&session_id.to_be_bytes());
    signed.extend_from_slice(&epoch.to_be_bytes());
    signed.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_be_bytes());
    signed.extend_from_slice(body);
    signed
}

fn reply_tag_input(
    command: IdentityCommand,
    identity: &str,
    role: &str,
    generation: u64,
    nonce: u64,
    inner: &[u8],
) -> Vec<u8> {
    let mut signed =
        Vec::with_capacity(5 + 1 + 1 + identity.len() + 1 + role.len() + 8 + 8 + 4 + inner.len());
    signed.extend_from_slice(&IDENTITY_REPLY_HEADER);
    signed.push(command.family());
    signed.push(u8::try_from(identity.len()).unwrap_or(0));
    signed.extend_from_slice(identity.as_bytes());
    signed.push(u8::try_from(role.len()).unwrap_or(0));
    signed.extend_from_slice(role.as_bytes());
    signed.extend_from_slice(&generation.to_be_bytes());
    signed.extend_from_slice(&nonce.to_be_bytes());
    signed.extend_from_slice(&u32::try_from(inner.len()).unwrap_or(u32::MAX).to_be_bytes());
    signed.extend_from_slice(inner);
    signed
}

/// Encodes a keyed identity request envelope (`VXID\x01`).
/// # Errors
/// Rejects invalid identity names or oversized bodies.
pub fn encode_identity_request(
    key: &ReplicationKey,
    command: IdentityCommand,
    identity: &str,
    session_id: u64,
    epoch: u64,
    body: &[u8],
) -> Result<Vec<u8>, IdentityWireError> {
    validate_identity_name(identity, MAX_IDENTITY_NAME_BYTES).map_err(|reason| {
        IdentityWireError::Invalid(format!("invalid identity '{identity}': {reason}"))
    })?;
    if session_id == 0 {
        return Err(IdentityWireError::Invalid(
            "identity session id must be non-zero".into(),
        ));
    }
    let signed = request_tag_input(command, identity, session_id, epoch, body);
    if signed.len().saturating_add(TAG_BYTES) > MAX_FRAME_BYTES {
        return Err(IdentityWireError::Invalid(
            "identity request exceeds frame budget".into(),
        ));
    }
    let tag = key.scoped_record_tag(IDENTITY_REQUEST_TAG_DOMAIN, 0, &signed, &[]);
    let mut bytes = signed;
    bytes.extend_from_slice(&tag);
    Ok(bytes)
}

/// Decoded identity request; verification is explicit with [`Self::verify`].
#[derive(Clone, Debug)]
pub struct IdentityRequest {
    pub command: IdentityCommand,
    pub identity: String,
    pub session_id: u64,
    pub epoch: u64,
    pub body: Vec<u8>,
    pub tag: [u8; TAG_BYTES],
}

impl IdentityRequest {
    /// Reads a bounded `VXID\x01` request from `reader`.
    /// # Errors
    /// Rejects wrong headers, malformed lengths/names and oversized frames.
    pub fn read_frame(reader: &mut impl Read, max_bytes: usize) -> Result<Self, IdentityWireError> {
        let budget = max_bytes.min(MAX_FRAME_BYTES);
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        if header != IDENTITY_REQUEST_HEADER {
            return Err(IdentityWireError::Invalid(format!(
                "unexpected identity request header {header:02x?}"
            )));
        }
        let mut family = [0u8; 1];
        reader.read_exact(&mut family)?;
        let command = IdentityCommand::from_family(family[0]).ok_or_else(|| {
            IdentityWireError::Invalid(format!("unknown identity family {}", family[0]))
        })?;
        let identity = read_name(reader, MAX_IDENTITY_NAME_BYTES, "identity")?;
        let mut numbers = [0u8; 16];
        reader.read_exact(&mut numbers)?;
        let session_id = u64::from_be_bytes(numbers[..8].try_into().expect("session bytes"));
        let epoch = u64::from_be_bytes(numbers[8..].try_into().expect("epoch bytes"));
        let mut length = [0u8; 4];
        reader.read_exact(&mut length)?;
        let body_len = usize::try_from(u32::from_be_bytes(length))
            .map_err(|_| IdentityWireError::Invalid("invalid body length".into()))?;
        let overhead = 5 + 1 + 1 + identity.len() + 16 + 4 + TAG_BYTES;
        if body_len > budget.saturating_sub(overhead) {
            return Err(IdentityWireError::Invalid(
                "identity request exceeds frame budget".into(),
            ));
        }
        let mut body = vec![0u8; body_len];
        reader.read_exact(&mut body)?;
        let mut tag = [0u8; TAG_BYTES];
        reader.read_exact(&mut tag)?;
        Ok(Self {
            command,
            identity,
            session_id,
            epoch,
            body,
            tag,
        })
    }

    /// Verifies the request tag with the identity's per-client key.
    #[must_use]
    pub fn verify(&self, key: &ReplicationKey) -> bool {
        let signed = request_tag_input(
            self.command,
            &self.identity,
            self.session_id,
            self.epoch,
            &self.body,
        );
        verify_scoped_record_tag(key, IDENTITY_REQUEST_TAG_DOMAIN, 0, &signed, &[], &self.tag)
    }
}

/// Encodes a clear server rejection frame (`VXIE\x01`).
#[must_use]
pub fn encode_identity_error(message: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(5 + 2 + message.len());
    bytes.extend_from_slice(&IDENTITY_ERROR_HEADER);
    let mut end = message.len().min(MAX_ERROR_BYTES);
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    bytes.extend_from_slice(&u16::try_from(end).unwrap_or(0).to_be_bytes());
    bytes.extend_from_slice(&message.as_bytes()[..end]);
    bytes
}

fn read_identity_error_body(
    reader: &mut impl Read,
    budget: usize,
) -> Result<String, IdentityWireError> {
    let mut length = [0u8; 2];
    reader.read_exact(&mut length)?;
    let len = usize::from(u16::from_be_bytes(length));
    if len > MAX_ERROR_BYTES || len > budget {
        return Err(IdentityWireError::Invalid(
            "invalid identity error length".into(),
        ));
    }
    let mut bytes = vec![0u8; len];
    reader.read_exact(&mut bytes)?;
    String::from_utf8(bytes)
        .map_err(|_| IdentityWireError::Invalid("invalid identity error UTF-8".into()))
}

/// Decoded identity reply envelope (`VXIR\x01`); call [`Self::verify`] first.
#[derive(Clone, Debug)]
pub struct IdentityReply {
    pub command: IdentityCommand,
    pub identity: String,
    pub role: String,
    pub generation: u64,
    pub nonce: u64,
    pub inner: Vec<u8>,
    pub tag: [u8; TAG_BYTES],
}

impl IdentityReply {
    /// Reads a reply envelope after its 5-byte header has been consumed.
    fn read_after_header(reader: &mut impl Read, budget: usize) -> Result<Self, IdentityWireError> {
        let mut family = [0u8; 1];
        reader.read_exact(&mut family)?;
        let command = IdentityCommand::from_family(family[0]).ok_or_else(|| {
            IdentityWireError::Invalid(format!("unknown identity family {}", family[0]))
        })?;
        let identity = read_name(reader, MAX_IDENTITY_NAME_BYTES, "identity")?;
        let role = read_name(reader, MAX_ROLE_NAME_BYTES, "role")?;
        let mut numbers = [0u8; 16];
        reader.read_exact(&mut numbers)?;
        let generation = u64::from_be_bytes(numbers[..8].try_into().expect("generation bytes"));
        let nonce = u64::from_be_bytes(numbers[8..].try_into().expect("nonce bytes"));
        let mut length = [0u8; 4];
        reader.read_exact(&mut length)?;
        let inner_len = usize::try_from(u32::from_be_bytes(length))
            .map_err(|_| IdentityWireError::Invalid("invalid inner length".into()))?;
        let overhead = 5 + 1 + 1 + identity.len() + 1 + role.len() + 16 + 4 + TAG_BYTES;
        if inner_len > budget.saturating_sub(overhead) {
            return Err(IdentityWireError::Invalid(
                "identity reply exceeds frame budget".into(),
            ));
        }
        let mut inner = vec![0u8; inner_len];
        reader.read_exact(&mut inner)?;
        let mut tag = [0u8; TAG_BYTES];
        reader.read_exact(&mut tag)?;
        Ok(Self {
            command,
            identity,
            role,
            generation,
            nonce,
            inner,
            tag,
        })
    }

    /// Reads a reply/error response frame (`VXIR\x01` or `VXIE\x01`).
    /// # Errors
    /// Rejects malformed frames and surfaces clear server rejection messages.
    pub fn read_frame(reader: &mut impl Read, max_bytes: usize) -> Result<Self, IdentityWireError> {
        let budget = max_bytes.min(MAX_FRAME_BYTES);
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        match header {
            IDENTITY_REPLY_HEADER => Self::read_after_header(reader, budget),
            IDENTITY_ERROR_HEADER => Err(IdentityWireError::Rejected(read_identity_error_body(
                reader, budget,
            )?)),
            _ => Err(IdentityWireError::Invalid(format!(
                "unexpected identity reply header {header:02x?}"
            ))),
        }
    }

    /// Verifies the envelope tag with the selected identity key.
    #[must_use]
    pub fn verify(&self, key: &ReplicationKey) -> bool {
        let signed = reply_tag_input(
            self.command,
            &self.identity,
            &self.role,
            self.generation,
            self.nonce,
            &self.inner,
        );
        verify_scoped_record_tag(key, IDENTITY_REPLY_TAG_DOMAIN, 0, &signed, &[], &self.tag)
    }
}

pub(crate) fn encode_reply(
    key: &ReplicationKey,
    command: IdentityCommand,
    identity: &str,
    role: &str,
    generation: u64,
    nonce: u64,
    inner: &[u8],
) -> Vec<u8> {
    let signed = reply_tag_input(command, identity, role, generation, nonce, inner);
    let tag = key.scoped_record_tag(IDENTITY_REPLY_TAG_DOMAIN, 0, &signed, &[]);
    let mut bytes = signed;
    bytes.extend_from_slice(&tag);
    bytes
}

fn random_session_fallback() -> u64 {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_ok() {
        let value = u64::from_be_bytes(bytes);
        if value != 0 {
            return value;
        }
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |duration| duration.as_nanos() as u64);
    now.max(1)
}

/// Audit/status snapshot for identity authorization.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct IdentityAudit {
    pub allowed_total: u64,
    pub denied_total: u64,
    pub allowed_by_command: BTreeMap<String, u64>,
    pub allowed_by_identity: BTreeMap<String, u64>,
    pub denied_by_reason: BTreeMap<String, u64>,
    pub denied_by_identity: BTreeMap<String, u64>,
    pub reloads_ok: u64,
    pub reloads_failed: u64,
    pub sessions_registered: u64,
    pub sessions_invalidated: u64,
    pub current_epoch: u64,
    pub policy_generation: u64,
}

pub(crate) fn increment(map: &mut BTreeMap<String, u64>, key: impl Into<String>) {
    let entry = map.entry(key.into()).or_insert(0);
    *entry = entry.saturating_add(1);
}

/// Deterministic fallback session id helper for identity clients.
#[must_use]
pub fn random_identity_session_id() -> u64 {
    random_session_fallback()
}

/// Encodes a snapshot/prediction baseline request body for an identity request.
/// # Errors
/// Propagates baseline I/O errors.
pub fn encode_baseline_body(baseline: SnapshotBaseline) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    baseline.write_request(&mut body)?;
    Ok(body)
}

/// Decodes a snapshot/prediction baseline request body, requiring exact length.
/// # Errors
/// Rejects malformed/trailing baseline bytes or I/O errors.
pub fn decode_baseline_body(body: &[u8]) -> std::io::Result<SnapshotBaseline> {
    let mut cursor = body;
    let baseline = SnapshotBaseline::read_request(&mut cursor)?;
    if !cursor.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "trailing baseline bytes",
        ));
    }
    Ok(baseline)
}
