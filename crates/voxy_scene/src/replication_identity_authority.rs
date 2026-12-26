//! Persistent identity config, roles/capabilities, hot reload, revocation,
//! session invalidation and audit counters for identity-mode authorization.

use crate::replication_identity::{
    Capability, DEFINITION_HASH_DOMAIN, IdentityAudit, IdentityAuthError, IdentityCommand,
    IdentityConfigError, IdentityRequest, KEY_FINGERPRINT_DOMAIN, MAX_IDENTITY_NAME_BYTES,
    encode_reply, increment, parse_cert_fingerprint, validate_identity_name, validate_role_name,
};
use crate::replication_session_auth::{ReplicationKey, SERVER_NONCE_BLOCK, ServerNonceCounter};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    version: u32,
    roles: BTreeMap<String, Vec<Capability>>,
    identities: Vec<RawIdentity>,
    #[serde(default)]
    revoked: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIdentity {
    name: String,
    role: String,
    key_file: String,
    #[serde(default)]
    cert_fingerprint: Option<String>,
    #[serde(default = "default_enabled")]
    enabled: bool,
}

fn default_enabled() -> bool {
    true
}

#[derive(Clone)]
struct IdentityDraft {
    name: String,
    role: String,
    capabilities: BTreeSet<Capability>,
    key: ReplicationKey,
    certificate_fingerprint: Option<[u8; 32]>,
    enabled: bool,
    key_fp: [u8; 32],
    nonce_token: String,
    definition_hash: [u8; 32],
}

#[derive(Clone)]
struct IdentityEntry {
    name: String,
    role: String,
    capabilities: BTreeSet<Capability>,
    key: ReplicationKey,
    certificate_fingerprint: Option<[u8; 32]>,
    enabled: bool,
    generation: u64,
    key_fp: [u8; 32],
    nonce_token: String,
    definition_hash: [u8; 32],
}

fn config_error(path: &Path, message: impl Into<String>) -> IdentityConfigError {
    IdentityConfigError::Invalid {
        path: path.to_path_buf(),
        message: message.into(),
    }
}

fn key_fingerprint(key: &ReplicationKey) -> [u8; 32] {
    key.scoped_record_tag(KEY_FINGERPRINT_DOMAIN, 0, &[], &[])
}

fn key_token(key_fp: &[u8; 32]) -> String {
    let mut token = String::with_capacity(16);
    for byte in &key_fp[..8] {
        use std::fmt::Write as _;
        let _ = write!(token, "{byte:02x}");
    }
    token
}

fn definition_hash(
    name: &str,
    role: &str,
    capabilities: &BTreeSet<Capability>,
    certificate_fingerprint: Option<[u8; 32]>,
    enabled: bool,
    key_fp: &[u8; 32],
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(DEFINITION_HASH_DOMAIN);
    hasher.update(name.as_bytes());
    hasher.update(&[0]);
    hasher.update(role.as_bytes());
    hasher.update(&[0]);
    for capability in capabilities {
        hasher.update(capability.name().as_bytes());
        hasher.update(&[0]);
    }
    hasher.update(certificate_fingerprint.as_ref().unwrap_or(&[0u8; 32]));
    hasher.update(&[u8::from(enabled)]);
    hasher.update(key_fp);
    *hasher.finalize().as_bytes()
}

fn validate_relative_key_path(value: &str) -> Result<PathBuf, String> {
    let path = Path::new(value);
    if value.is_empty() || path.is_absolute() {
        return Err("key_file must be a non-empty relative path".into());
    }
    let mut relative = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => relative.push(part),
            _ => return Err("key_file may contain only normal relative path components".into()),
        }
    }
    if relative.as_os_str().is_empty() {
        return Err("key_file must name a file".into());
    }
    Ok(relative)
}

#[expect(
    clippy::too_many_lines,
    reason = "strict config validation covers JSON, roles, capabilities, keys, certificates and revocation in one fail-closed pass"
)]
fn parse_identity_config(
    config_path: &Path,
    bytes: &[u8],
) -> Result<Vec<IdentityDraft>, IdentityConfigError> {
    let raw: RawConfig = serde_json::from_slice(bytes)
        .map_err(|error| config_error(config_path, format!("invalid JSON: {error}")))?;
    if raw.version != 1 {
        return Err(config_error(
            config_path,
            format!("unsupported identity config version {}", raw.version),
        ));
    }
    if raw.roles.is_empty() {
        return Err(config_error(config_path, "roles must not be empty"));
    }
    let mut roles = BTreeMap::new();
    for (role_name, capabilities) in raw.roles {
        validate_role_name(&role_name)
            .map_err(|reason| config_error(config_path, format!("role '{role_name}': {reason}")))?;
        if capabilities.is_empty() {
            return Err(config_error(
                config_path,
                format!("role '{role_name}' must grant at least one capability"),
            ));
        }
        let mut set = BTreeSet::new();
        for capability in capabilities {
            if !set.insert(capability) {
                return Err(config_error(
                    config_path,
                    format!(
                        "role '{role_name}' repeats capability '{}'",
                        capability.name()
                    ),
                ));
            }
        }
        roles.insert(role_name, set);
    }
    let mut revoked = HashSet::new();
    for name in &raw.revoked {
        validate_identity_name(name, MAX_IDENTITY_NAME_BYTES).map_err(|reason| {
            config_error(config_path, format!("revoked identity '{name}': {reason}"))
        })?;
        if !revoked.insert(name.clone()) {
            return Err(config_error(
                config_path,
                format!("revoked list repeats identity '{name}'"),
            ));
        }
    }
    if raw.identities.is_empty() {
        return Err(config_error(config_path, "identities must not be empty"));
    }
    let config_dir = config_path.parent().unwrap_or_else(|| Path::new("."));
    let mut names = BTreeSet::new();
    let mut keys: BTreeMap<[u8; 32], String> = BTreeMap::new();
    let mut certificates: BTreeMap<[u8; 32], String> = BTreeMap::new();
    let mut drafts = Vec::with_capacity(raw.identities.len());
    for identity in raw.identities {
        validate_identity_name(&identity.name, MAX_IDENTITY_NAME_BYTES).map_err(|reason| {
            config_error(
                config_path,
                format!("identity '{}': {reason}", identity.name),
            )
        })?;
        if !names.insert(identity.name.clone()) {
            return Err(config_error(
                config_path,
                format!("duplicate identity '{}'", identity.name),
            ));
        }
        let Some(capabilities) = roles.get(&identity.role) else {
            return Err(config_error(
                config_path,
                format!(
                    "identity '{}' references unknown role '{}'",
                    identity.name, identity.role
                ),
            ));
        };
        let certificate_fingerprint = match identity.cert_fingerprint.as_deref() {
            Some(hex) => Some(parse_cert_fingerprint(hex).map_err(|reason| {
                config_error(
                    config_path,
                    format!("identity '{}': {reason}", identity.name),
                )
            })?),
            None => None,
        };
        if let Some(fingerprint) = certificate_fingerprint
            && let Some(previous) = certificates.insert(fingerprint, identity.name.clone())
        {
            return Err(config_error(
                config_path,
                format!(
                    "identities '{previous}' and '{}' bind the same certificate fingerprint",
                    identity.name
                ),
            ));
        }
        let relative = validate_relative_key_path(&identity.key_file).map_err(|reason| {
            config_error(
                config_path,
                format!("identity '{}': {reason}", identity.name),
            )
        })?;
        let key_path = config_dir.join(relative);
        let key = ReplicationKey::read_file(&key_path).map_err(|error| {
            config_error(
                config_path,
                format!(
                    "identity '{}' key '{}': {error}",
                    identity.name,
                    key_path.display()
                ),
            )
        })?;
        let key_fp = key_fingerprint(&key);
        if let Some(previous) = keys.insert(key_fp, identity.name.clone()) {
            return Err(config_error(
                config_path,
                format!(
                    "identities '{previous}' and '{}' use the same auth key",
                    identity.name
                ),
            ));
        }
        let enabled = identity.enabled && !revoked.contains(&identity.name);
        let nonce_token = key_token(&key_fp);
        let definition_hash = definition_hash(
            &identity.name,
            &identity.role,
            capabilities,
            certificate_fingerprint,
            enabled,
            &key_fp,
        );
        drafts.push(IdentityDraft {
            name: identity.name,
            role: identity.role,
            capabilities: capabilities.clone(),
            key,
            certificate_fingerprint,
            enabled,
            key_fp,
            nonce_token,
            definition_hash,
        });
    }
    for name in &revoked {
        if !names.contains(name) {
            return Err(config_error(
                config_path,
                format!("revoked list references unknown identity '{name}'"),
            ));
        }
    }
    Ok(drafts)
}

fn wall_clock_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |duration| duration.as_nanos() as u64);
    nanos.max(1)
}

fn nonce_path(config_path: &Path, identity: &str, token: &str) -> PathBuf {
    let mut name = config_path.file_name().map_or_else(
        || std::ffi::OsString::from("identities"),
        std::ffi::OsStr::to_os_string,
    );
    name.push(format!(".{identity}.{token}.nonce"));
    config_path.with_file_name(name)
}

fn audit_path_for(config_path: &Path) -> PathBuf {
    let mut name = config_path.file_name().map_or_else(
        || std::ffi::OsString::from("identities"),
        std::ffi::OsStr::to_os_string,
    );
    name.push(".audit.json");
    config_path.with_file_name(name)
}

fn write_audit(path: &Path, audit: &IdentityAudit) {
    if let Ok(bytes) = serde_json::to_vec_pretty(audit) {
        let _ = crate::replication_hardening::write_atomic_sibling(path, &bytes);
    }
}

struct AuthorityState {
    entries: BTreeMap<String, IdentityEntry>,
    history: HashMap<String, ([u8; 32], u64)>,
    sessions: HashMap<(String, u64), u64>,
    invalidated_sessions: HashSet<(String, u64)>,
    nonces: HashMap<String, ServerNonceCounter>,
    base_epoch: u64,
    current_epoch: u64,
    config_generation: u64,
    last_bytes: Option<Vec<u8>>,
    load_error: Option<String>,
    audit: IdentityAudit,
}

/// Runtime identity/role/revocation authority with hot reload and auditing.
pub struct IdentityAuthority {
    config_path: PathBuf,
    audit_path: PathBuf,
    state: Mutex<AuthorityState>,
}

/// Successfully authorized identity request; holds the private key for signing
/// the matching reply envelope and the allocated reply nonce.
#[derive(Clone)]
pub struct AuthorizedIdentity {
    name: String,
    role: String,
    capabilities: BTreeSet<Capability>,
    generation: u64,
    epoch: u64,
    nonce: u64,
    session_id: u64,
    key: ReplicationKey,
}

impl std::fmt::Debug for AuthorizedIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorizedIdentity")
            .field("name", &self.name)
            .field("role", &self.role)
            .field("generation", &self.generation)
            .field("epoch", &self.epoch)
            .field("nonce", &self.nonce)
            .field("session_id", &self.session_id)
            .field("capabilities", &self.capabilities)
            .finish_non_exhaustive()
    }
}

impl AuthorizedIdentity {
    /// Authorized identity name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Role name bound into replies.
    #[must_use]
    pub fn role(&self) -> &str {
        &self.role
    }

    /// Effective capabilities of the role.
    #[must_use]
    pub fn capabilities(&self) -> &BTreeSet<Capability> {
        &self.capabilities
    }

    /// Identity policy generation bound into replies.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Identity-mode server epoch for this request.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Allocated per-identity reply nonce.
    #[must_use]
    pub const fn nonce(&self) -> u64 {
        self.nonce
    }

    /// Request session id echoed in the inner scoped reply.
    #[must_use]
    pub const fn session_id(&self) -> u64 {
        self.session_id
    }

    /// Signs and encodes the `VXIR\x01` reply envelope around `inner` (the exact
    /// unkeyed scoped reply frame bytes).
    #[must_use]
    pub fn encode_reply(&self, command: IdentityCommand, inner: &[u8]) -> Vec<u8> {
        encode_reply(
            &self.key,
            command,
            &self.name,
            &self.role,
            self.generation,
            self.nonce,
            inner,
        )
    }
}

impl std::fmt::Debug for IdentityAuthority {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IdentityAuthority")
            .field("config_path", &self.config_path)
            .field("audit_path", &self.audit_path)
            .finish_non_exhaustive()
    }
}

impl IdentityAuthority {
    /// Loads and strictly validates an identity config, reserves per-identity
    /// nonce blocks and fails closed before READY on any problem.
    /// # Errors
    /// Rejects malformed config/roles/identities/keys/certificates, duplicate
    /// names/keys/certificates, bad key paths and nonce reservation failures.
    pub fn new(
        config_path: impl Into<PathBuf>,
        base_epoch: u64,
    ) -> Result<Self, IdentityConfigError> {
        let config_path = config_path.into();
        if base_epoch == 0 {
            return Err(config_error(
                &config_path,
                "identity-mode server epoch must be non-zero",
            ));
        }
        let bytes = std::fs::read(&config_path).map_err(|error| {
            config_error(&config_path, format!("could not read config: {error}"))
        })?;
        let drafts = parse_identity_config(&config_path, &bytes)?;
        let mut entries = BTreeMap::new();
        let mut history = HashMap::new();
        let mut nonces = HashMap::new();
        for draft in drafts {
            let identity = draft.name.clone();
            let generation = 1;
            let entry = IdentityEntry {
                name: draft.name,
                role: draft.role,
                capabilities: draft.capabilities,
                key: draft.key,
                certificate_fingerprint: draft.certificate_fingerprint,
                enabled: draft.enabled,
                generation,
                key_fp: draft.key_fp,
                nonce_token: draft.nonce_token,
                definition_hash: draft.definition_hash,
            };
            if entry.enabled {
                let path = nonce_path(&config_path, &entry.name, &entry.nonce_token);
                let counter = ServerNonceCounter::load_or_reserve(
                    &path,
                    &entry.key,
                    wall_clock_seed(),
                    SERVER_NONCE_BLOCK,
                )
                .map_err(|error| {
                    config_error(
                        &config_path,
                        format!(
                            "identity '{identity}' nonce high-water '{}': {error}",
                            path.display()
                        ),
                    )
                })?;
                nonces.insert(entry.name.clone(), counter);
            }
            history.insert(entry.name.clone(), (entry.definition_hash, generation));
            entries.insert(entry.name.clone(), entry);
        }
        let audit_path = audit_path_for(&config_path);
        let audit = IdentityAudit {
            current_epoch: base_epoch,
            policy_generation: 1,
            ..IdentityAudit::default()
        };
        write_audit(&audit_path, &audit);
        Ok(Self {
            config_path,
            audit_path,
            state: Mutex::new(AuthorityState {
                entries,
                history,
                sessions: HashMap::new(),
                invalidated_sessions: HashSet::new(),
                nonces,
                base_epoch,
                current_epoch: base_epoch,
                config_generation: 1,
                last_bytes: Some(bytes),
                load_error: None,
                audit,
            }),
        })
    }

    /// Config file path.
    #[must_use]
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    /// Audit file path (`<config>.audit.json`).
    #[must_use]
    pub fn audit_path(&self) -> &Path {
        &self.audit_path
    }

    /// Current identity-mode epoch (advances on every valid config reload).
    #[must_use]
    pub fn current_epoch(&self) -> u64 {
        self.state.lock().map_or(0, |state| state.current_epoch)
    }

    /// Current audit/status snapshot.
    #[must_use]
    pub fn audit(&self) -> IdentityAudit {
        self.state
            .lock()
            .map_or_else(|_| IdentityAudit::default(), |state| state.audit.clone())
    }

    /// Explicitly reloads the config if its bytes changed.
    /// # Errors
    /// Returns the malformed-config error; the authority fails closed until a
    /// subsequent valid reload.
    pub fn reload(&self) -> Result<bool, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "identity authority lock poisoned".to_string())?;
        self.reload_locked(&mut state)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "atomic reload computes identity generations, nonces, session invalidation and audit in one critical section"
    )]
    fn reload_locked(&self, state: &mut AuthorityState) -> Result<bool, String> {
        let bytes = match std::fs::read(&self.config_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                let message = format!(
                    "identity config {} could not be read: {error}",
                    self.config_path.display()
                );
                state.last_bytes = None;
                state.load_error = Some(message.clone());
                state.audit.reloads_failed = state.audit.reloads_failed.saturating_add(1);
                state.audit.current_epoch = state.current_epoch;
                state.audit.policy_generation = state.config_generation;
                write_audit(&self.audit_path, &state.audit);
                return Err(message);
            }
        };
        if state.last_bytes.as_deref() == Some(bytes.as_slice()) {
            return Ok(false);
        }
        let drafts = match parse_identity_config(&self.config_path, &bytes) {
            Ok(drafts) => drafts,
            Err(error) => {
                let message = error.to_string();
                state.last_bytes = Some(bytes);
                state.load_error = Some(message.clone());
                state.audit.reloads_failed = state.audit.reloads_failed.saturating_add(1);
                state.audit.current_epoch = state.current_epoch;
                state.audit.policy_generation = state.config_generation;
                write_audit(&self.audit_path, &state.audit);
                return Err(message);
            }
        };
        let mut new_entries = BTreeMap::new();
        let mut new_history = HashMap::new();
        for draft in drafts {
            let old_entry = state.entries.get(&draft.name);
            let previous = state
                .history
                .get(&draft.name)
                .copied()
                .or_else(|| old_entry.map(|entry| (entry.definition_hash, entry.generation)));
            let generation = match old_entry {
                Some(old) if old.definition_hash == draft.definition_hash => old.generation,
                _ => previous.map_or(1, |(_, generation)| generation.saturating_add(1)),
            };
            let entry = IdentityEntry {
                name: draft.name,
                role: draft.role,
                capabilities: draft.capabilities,
                key: draft.key,
                certificate_fingerprint: draft.certificate_fingerprint,
                enabled: draft.enabled,
                generation,
                key_fp: draft.key_fp,
                nonce_token: draft.nonce_token,
                definition_hash: draft.definition_hash,
            };
            new_history.insert(entry.name.clone(), (entry.definition_hash, generation));
            new_entries.insert(entry.name.clone(), entry);
        }
        for (name, old) in &state.entries {
            if !new_entries.contains_key(name) {
                let retired = state
                    .history
                    .get(name)
                    .map_or(old.generation, |(_, generation)| *generation)
                    .saturating_add(1);
                new_history.insert(name.clone(), (old.definition_hash, retired));
            }
        }
        // Reserve/load nonce counters for new or key-rotated enabled identities
        // before committing the reload; failures keep the old policy untouched
        // and fail closed.
        let mut loaded_nonces = Vec::new();
        for entry in new_entries.values() {
            if !entry.enabled {
                continue;
            }
            let reuse = state
                .entries
                .get(&entry.name)
                .is_some_and(|old| old.key_fp == entry.key_fp)
                && state.nonces.contains_key(&entry.name);
            if !reuse {
                let path = nonce_path(&self.config_path, &entry.name, &entry.nonce_token);
                let counter = ServerNonceCounter::load_or_reserve(
                    &path,
                    &entry.key,
                    wall_clock_seed(),
                    SERVER_NONCE_BLOCK,
                )
                .map_err(|error| {
                    format!(
                        "identity '{}' nonce reservation '{}': {error}",
                        entry.name,
                        path.display()
                    )
                })?;
                loaded_nonces.push((entry.name.clone(), counter));
            }
        }
        let mut new_sessions = HashMap::new();
        let mut invalidated = 0_u64;
        for ((name, session), generation) in &state.sessions {
            let keep = new_entries
                .get(name)
                .is_some_and(|entry| entry.enabled && entry.generation == *generation);
            if keep {
                new_sessions.insert((name.clone(), *session), *generation);
            } else {
                state.invalidated_sessions.insert((name.clone(), *session));
                invalidated = invalidated.saturating_add(1);
            }
        }
        let retain_nonces: HashSet<String> = new_entries
            .values()
            .filter(|entry| entry.enabled)
            .filter(|entry| {
                state
                    .entries
                    .get(&entry.name)
                    .is_some_and(|old| old.key_fp == entry.key_fp)
            })
            .map(|entry| entry.name.clone())
            .collect();
        state.nonces.retain(|name, _| retain_nonces.contains(name));
        for (name, counter) in loaded_nonces {
            state.nonces.insert(name, counter);
        }
        state.entries = new_entries;
        state.history = new_history;
        state.sessions = new_sessions;
        state.config_generation = state.config_generation.saturating_add(1);
        state.current_epoch = state.current_epoch.saturating_add(1);
        if state.current_epoch == 0 {
            state.current_epoch = state.base_epoch.max(1);
        }
        state.last_bytes = Some(bytes);
        state.load_error = None;
        state.audit.reloads_ok = state.audit.reloads_ok.saturating_add(1);
        state.audit.sessions_invalidated =
            state.audit.sessions_invalidated.saturating_add(invalidated);
        state.audit.current_epoch = state.current_epoch;
        state.audit.policy_generation = state.config_generation;
        write_audit(&self.audit_path, &state.audit);
        Ok(true)
    }

    fn deny(
        &self,
        state: &mut AuthorityState,
        identity: &str,
        command: IdentityCommand,
        error: IdentityAuthError,
    ) -> IdentityAuthError {
        state.audit.denied_total = state.audit.denied_total.saturating_add(1);
        increment(&mut state.audit.denied_by_reason, error.reason());
        increment(&mut state.audit.denied_by_identity, identity);
        let _ = command;
        state.audit.current_epoch = state.current_epoch;
        state.audit.policy_generation = state.config_generation;
        write_audit(&self.audit_path, &state.audit);
        error
    }

    /// Authorizes a decoded identity request (reloads config if changed,
    /// verifies identity/revocation/certificate/tag/session/capability) and
    /// allocates a per-identity reply nonce. Rejections happen before any
    /// server state or client-visible side effects.
    /// # Errors
    /// Returns a clear, auditable [`IdentityAuthError`].
    #[expect(
        clippy::too_many_lines,
        reason = "single authorization passes config reload, identity/revocation/cert/tag/session/capability checks and audit"
    )]
    pub fn authorize(
        &self,
        command: IdentityCommand,
        request: &IdentityRequest,
        peer_certificate_fingerprint: Option<&[u8; 32]>,
    ) -> Result<AuthorizedIdentity, IdentityAuthError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| IdentityAuthError::ConfigReload("authority lock poisoned".into()))?;
        if let Err(message) = self.reload_locked(&mut state) {
            return Err(self.deny(
                &mut state,
                &request.identity,
                command,
                IdentityAuthError::ConfigReload(message),
            ));
        }
        if let Some(message) = state.load_error.clone() {
            return Err(self.deny(
                &mut state,
                &request.identity,
                command,
                IdentityAuthError::ConfigReload(message),
            ));
        }
        let identity = request.identity.clone();
        let Some(entry) = state.entries.get(&identity).cloned() else {
            return Err(self.deny(
                &mut state,
                &identity,
                command,
                IdentityAuthError::UnknownIdentity(identity.clone()),
            ));
        };
        if !entry.enabled {
            return Err(self.deny(
                &mut state,
                &identity,
                command,
                IdentityAuthError::RevokedIdentity(identity.clone()),
            ));
        }
        if let Some(expected) = entry.certificate_fingerprint {
            let matched = peer_certificate_fingerprint
                .is_some_and(|actual| constant_time_eq(actual, &expected));
            if !matched {
                return Err(self.deny(
                    &mut state,
                    &identity,
                    command,
                    IdentityAuthError::CertificateMismatch(identity.clone()),
                ));
            }
        }
        if !request.verify(&entry.key) {
            return Err(self.deny(
                &mut state,
                &identity,
                command,
                IdentityAuthError::SpoofedIdentity(identity.clone()),
            ));
        }
        let session_key = (identity.clone(), request.session_id);
        if state.invalidated_sessions.contains(&session_key) {
            return Err(self.deny(
                &mut state,
                &identity,
                command,
                IdentityAuthError::SessionInvalidated(identity.clone()),
            ));
        }
        if let Some(active_generation) = state.sessions.get(&session_key).copied()
            && active_generation != entry.generation
        {
            state.invalidated_sessions.insert(session_key);
            state.audit.sessions_invalidated = state.audit.sessions_invalidated.saturating_add(1);
            return Err(self.deny(
                &mut state,
                &identity,
                command,
                IdentityAuthError::SessionInvalidated(identity.clone()),
            ));
        }
        if !entry.capabilities.contains(&command.capability()) {
            return Err(self.deny(
                &mut state,
                &identity,
                command,
                IdentityAuthError::CapabilityDenied {
                    identity: identity.clone(),
                    role: entry.role.clone(),
                    capability: command.capability().name(),
                },
            ));
        }
        let nonce = match state.nonces.get_mut(&identity) {
            Some(counter) => match counter.next_nonce() {
                Ok(nonce) => nonce,
                Err(error) => {
                    return Err(self.deny(
                        &mut state,
                        &identity,
                        command,
                        IdentityAuthError::Nonce(identity.clone(), error.to_string()),
                    ));
                }
            },
            None => {
                return Err(self.deny(
                    &mut state,
                    &identity,
                    command,
                    IdentityAuthError::Nonce(
                        identity.clone(),
                        "nonce high-water is missing".into(),
                    ),
                ));
            }
        };
        let newly_registered = !state.sessions.contains_key(&session_key);
        if newly_registered {
            state.sessions.insert(session_key, entry.generation);
            state.audit.sessions_registered = state.audit.sessions_registered.saturating_add(1);
        }
        let epoch = state.current_epoch;
        state.audit.allowed_total = state.audit.allowed_total.saturating_add(1);
        increment(&mut state.audit.allowed_by_command, command.name());
        increment(&mut state.audit.allowed_by_identity, &identity);
        state.audit.current_epoch = epoch;
        state.audit.policy_generation = state.config_generation;
        write_audit(&self.audit_path, &state.audit);
        Ok(AuthorizedIdentity {
            name: entry.name,
            role: entry.role,
            capabilities: entry.capabilities,
            generation: entry.generation,
            epoch,
            nonce,
            session_id: request.session_id,
            key: entry.key,
        })
    }

    /// Records a post-authorization dispatch rejection (for example input queue
    /// full or character snapshot unavailable) in audit counters.
    pub fn record_dispatch_failure(&self, identity: &str, command: IdentityCommand, reason: &str) {
        if let Ok(mut state) = self.state.lock() {
            state.audit.denied_total = state.audit.denied_total.saturating_add(1);
            increment(&mut state.audit.denied_by_reason, reason);
            increment(&mut state.audit.denied_by_identity, identity);
            let _ = command;
            write_audit(&self.audit_path, &state.audit);
        }
    }
}

fn constant_time_eq(left: &[u8; 32], right: &[u8; 32]) -> bool {
    let mut difference = 0_u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SnapshotBaseline;
    use crate::replication_identity::{
        IDENTITY_ERROR_HEADER, IdentityReply, decode_baseline_body, encode_baseline_body,
        encode_identity_error, encode_identity_request,
    };
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "voxy-identity-{label}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_key(dir: &Path, name: &str, seed: u8) {
        std::fs::write(dir.join(name), format!("{seed:02x}").repeat(32)).unwrap();
    }

    fn key(seed: u8) -> ReplicationKey {
        ReplicationKey::from_bytes([seed; 32])
    }

    fn base_roles() -> serde_json::Value {
        json!({
            "controller": ["watch", "save", "send", "applied", "checkpoint", "character", "prediction", "input"],
            "spectator": ["watch", "applied", "character", "prediction"],
            "observer": ["watch"],
            "operator": ["watch", "checkpoint"],
            "sender": ["send", "input"],
        })
    }

    fn valid_config() -> serde_json::Value {
        json!({
            "version": 1,
            "roles": base_roles(),
            "identities": [
                {"name": "alice", "role": "controller", "key_file": "alice.key"},
                {"name": "bob", "role": "spectator", "key_file": "bob.key"},
                {"name": "carol", "role": "observer", "key_file": "carol.key"},
                {"name": "dave", "role": "operator", "key_file": "dave.key"},
                {"name": "erin", "role": "sender", "key_file": "erin.key"}
            ]
        })
    }

    fn write_config(dir: &Path, config: &serde_json::Value) -> PathBuf {
        let path = dir.join("identities.json");
        std::fs::write(&path, serde_json::to_vec_pretty(config).unwrap()).unwrap();
        path
    }

    fn setup(label: &str) -> (TempDir, PathBuf, IdentityAuthority) {
        let dir = TempDir::new(label);
        for (name, seed) in [
            ("alice.key", 0xa1),
            ("bob.key", 0xb2),
            ("carol.key", 0xc3),
            ("dave.key", 0xd4),
            ("erin.key", 0xe5),
        ] {
            write_key(dir.path(), name, seed);
        }
        let path = write_config(dir.path(), &valid_config());
        let authority = IdentityAuthority::new(&path, 100).unwrap();
        (dir, path, authority)
    }

    fn keys() -> [(&'static str, ReplicationKey); 5] {
        [
            ("alice", key(0xa1)),
            ("bob", key(0xb2)),
            ("carol", key(0xc3)),
            ("dave", key(0xd4)),
            ("erin", key(0xe5)),
        ]
    }

    fn request_for(
        command: IdentityCommand,
        identity: &str,
        key: &ReplicationKey,
        session_id: u64,
        epoch: u64,
    ) -> IdentityRequest {
        let body = match command {
            IdentityCommand::Snapshot | IdentityCommand::Prediction => {
                encode_baseline_body(SnapshotBaseline::Full).unwrap()
            }
            IdentityCommand::UnsequencedInput => vec![0],
            IdentityCommand::SequencedInput => {
                let mut body = vec![0u8; 9];
                body[..8].copy_from_slice(&7u64.to_be_bytes());
                body
            }
            _ => Vec::new(),
        };
        let bytes =
            encode_identity_request(key, command, identity, session_id, epoch, &body).unwrap();
        IdentityRequest::read_frame(&mut bytes.as_slice(), 1024 * 1024).unwrap()
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one fail-closed validation matrix covers malformed config, roles, keys, certificates and revocation"
    )]
    fn config_validation_is_strict_and_fail_closed() {
        let dir = TempDir::new("config-validation");
        for (name, seed) in [
            ("alice.key", 0xa1),
            ("bob.key", 0xb2),
            ("carol.key", 0xc3),
            ("dave.key", 0xd4),
            ("erin.key", 0xe5),
        ] {
            write_key(dir.path(), name, seed);
        }
        let valid = || valid_config();

        let bad_json = dir.path().join("bad-json.json");
        std::fs::write(&bad_json, b"{not json").unwrap();
        assert!(IdentityAuthority::new(&bad_json, 10).is_err());

        let missing = dir.path().join("missing.json");
        assert!(IdentityAuthority::new(&missing, 10).is_err());

        let check = |name: &str, config: serde_json::Value, base: u64| {
            let path = dir.path().join(name);
            std::fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
            let error = IdentityAuthority::new(&path, base).unwrap_err().to_string();
            (path, error)
        };

        let mut config = valid();
        config["version"] = json!(2);
        assert!(check("version.json", config, 10).1.contains("version"));

        let mut config = valid();
        config["extra"] = json!(true);
        assert!(
            check("unknown.json", config, 10)
                .1
                .contains("unknown field")
        );

        let mut config = valid();
        config["roles"]["empty"] = json!([]);
        assert!(
            check("empty-role.json", config, 10)
                .1
                .contains("at least one capability")
        );

        let mut config = valid();
        config["roles"]["spectator"] = json!(["watch", "watch"]);
        assert!(
            check("dup-cap.json", config, 10)
                .1
                .contains("repeats capability")
        );

        let mut config = valid();
        config["identities"][0]["role"] = json!("missing-role");
        assert!(
            check("unknown-role.json", config, 10)
                .1
                .contains("unknown role")
        );

        let mut config = valid();
        config["identities"][1]["name"] = json!("alice");
        assert!(
            check("dup-name.json", config, 10)
                .1
                .contains("duplicate identity")
        );

        let mut config = valid();
        config["identities"][1]["key_file"] = json!("alice.key");
        assert!(
            check("dup-key.json", config, 10)
                .1
                .contains("same auth key")
        );

        let mut config = valid();
        config["identities"][0]["key_file"] = json!("../alice.key");
        assert!(
            check("bad-path.json", config, 10)
                .1
                .contains("relative path")
        );

        let mut config = valid();
        config["identities"][0]["key_file"] = json!("missing.key");
        assert!(check("missing-key.json", config, 10).1.contains("key"));

        let mut config = valid();
        config["identities"][0]["cert_fingerprint"] = json!("zz");
        assert!(
            check("bad-cert.json", config, 10)
                .1
                .contains("cert_fingerprint")
        );

        let mut config = valid();
        config["revoked"] = json!(["nobody"]);
        assert!(
            check("revoked-unknown.json", config, 10)
                .1
                .contains("revoked")
        );

        let config = valid();
        let path = write_config(dir.path(), &config);
        assert!(
            IdentityAuthority::new(&path, 0)
                .unwrap_err()
                .to_string()
                .contains("non-zero")
        );
        let authority = IdentityAuthority::new(&path, 10).unwrap();
        assert_eq!(authority.current_epoch(), 10);
        assert!(authority.audit_path().exists());
    }

    #[test]
    fn policy_matrix_authorizes_exact_capabilities_and_rejects_before_side_effects() {
        let (_dir, _path, authority) = setup("matrix");
        let expected: &[(&str, &[IdentityCommand])] = &[
            (
                "alice",
                &[
                    IdentityCommand::Snapshot,
                    IdentityCommand::Save,
                    IdentityCommand::SequencedInput,
                    IdentityCommand::Applied,
                    IdentityCommand::Checkpoint,
                    IdentityCommand::Character,
                    IdentityCommand::Prediction,
                    IdentityCommand::UnsequencedInput,
                ],
            ),
            (
                "bob",
                &[
                    IdentityCommand::Snapshot,
                    IdentityCommand::Applied,
                    IdentityCommand::Character,
                    IdentityCommand::Prediction,
                ],
            ),
            ("carol", &[IdentityCommand::Snapshot]),
            (
                "dave",
                &[IdentityCommand::Snapshot, IdentityCommand::Checkpoint],
            ),
            (
                "erin",
                &[
                    IdentityCommand::SequencedInput,
                    IdentityCommand::UnsequencedInput,
                ],
            ),
        ];
        let all = [
            IdentityCommand::Snapshot,
            IdentityCommand::Save,
            IdentityCommand::SequencedInput,
            IdentityCommand::Applied,
            IdentityCommand::Checkpoint,
            IdentityCommand::Character,
            IdentityCommand::Prediction,
            IdentityCommand::UnsequencedInput,
        ];
        let keys = keys();
        let mut session = 1000_u64;
        for (identity, allowed) in expected {
            let key = keys
                .iter()
                .find(|(name, _)| name == identity)
                .unwrap()
                .1
                .clone();
            for command in all {
                session += 1;
                let request = request_for(command, identity, &key, session, 100);
                let result = authority.authorize(command, &request, None);
                if allowed.contains(&command) {
                    let authorized = result.unwrap_or_else(|error| {
                        panic!("{identity} should be allowed {}: {error}", command.name())
                    });
                    assert_eq!(authorized.name(), *identity);
                    assert_eq!(authorized.epoch(), 100);
                    assert_eq!(authorized.session_id(), session);
                    assert!(
                        authorized
                            .encode_reply(command, b"inner")
                            .starts_with(b"VXIR\x01")
                    );
                } else {
                    let error = result.unwrap_err();
                    assert!(
                        matches!(error, IdentityAuthError::CapabilityDenied { .. }),
                        "expected capability denial for {identity}/{}: {error}",
                        command.name()
                    );
                    assert!(error.to_string().contains("lacks capability"));
                }
            }
        }
        let audit = authority.audit();
        assert!(audit.allowed_total >= 17);
        assert!(audit.denied_total >= 20);
        assert!(
            audit
                .denied_by_reason
                .get("capability_denied")
                .copied()
                .unwrap_or(0)
                > 0
        );
        assert!(audit.allowed_by_command.get("watch").copied().unwrap_or(0) >= 4);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one identity security test covers certificate binding, spoofing, unknown identity and envelope tamper"
    )]
    fn certificate_binding_spoofing_unknown_identity_and_wire_tamper_are_rejected() {
        let dir = TempDir::new("cert-spoof");
        write_key(dir.path(), "alice.key", 0xa1);
        let fingerprint = [
            0x11u8, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
            0xff, 0x00, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0x0f, 0x1e, 0x2d, 0x3c,
            0x4b, 0x5a, 0x69, 0x78,
        ];
        let mut fingerprint_hex = String::new();
        for byte in fingerprint {
            use std::fmt::Write as _;
            let _ = write!(fingerprint_hex, "{byte:02x}");
        }
        let mut config = json!({
            "version": 1,
            "roles": {"controller": ["watch"]},
            "identities": [{
                "name": "alice",
                "role": "controller",
                "key_file": "alice.key",
                "cert_fingerprint": fingerprint_hex
            }]
        });
        let path = write_config(dir.path(), &config);
        let authority = IdentityAuthority::new(&path, 10).unwrap();
        let alice_key = key(0xa1);
        let request = request_for(IdentityCommand::Snapshot, "alice", &alice_key, 50, 10);
        assert!(matches!(
            authority.authorize(IdentityCommand::Snapshot, &request, None),
            Err(IdentityAuthError::CertificateMismatch(_))
        ));
        let wrong = [0u8; 32];
        assert!(matches!(
            authority.authorize(IdentityCommand::Snapshot, &request, Some(&wrong)),
            Err(IdentityAuthError::CertificateMismatch(_))
        ));
        assert!(
            authority
                .authorize(IdentityCommand::Snapshot, &request, Some(&fingerprint))
                .is_ok()
        );

        // Spoofed identity name signed with a different key.
        let spoofed = request_for(IdentityCommand::Snapshot, "alice", &key(0xb2), 51, 10);
        assert!(matches!(
            authority.authorize(IdentityCommand::Snapshot, &spoofed, Some(&fingerprint)),
            Err(IdentityAuthError::SpoofedIdentity(_))
        ));
        let unknown = request_for(IdentityCommand::Snapshot, "bob", &alice_key, 52, 10);
        assert!(matches!(
            authority.authorize(IdentityCommand::Snapshot, &unknown, Some(&fingerprint)),
            Err(IdentityAuthError::UnknownIdentity(_))
        ));
        let audit = authority.audit();
        assert!(
            audit
                .denied_by_reason
                .get("certificate_mismatch")
                .copied()
                .unwrap_or(0)
                >= 2
        );
        assert!(
            audit
                .denied_by_reason
                .get("spoofed_identity")
                .copied()
                .unwrap_or(0)
                >= 1
        );
        assert!(
            audit
                .denied_by_reason
                .get("unknown_identity")
                .copied()
                .unwrap_or(0)
                >= 1
        );

        // Request/reply envelope round-trips, tamper rejection and error frames.
        let mut encoded = encode_identity_request(
            &alice_key,
            IdentityCommand::Snapshot,
            "alice",
            77,
            10,
            b"body",
        )
        .unwrap();
        let decoded = IdentityRequest::read_frame(&mut encoded.as_slice(), 1024).unwrap();
        assert!(decoded.verify(&alice_key));
        assert!(!decoded.verify(&key(0xb2)));
        *encoded.last_mut().unwrap() ^= 0x40;
        let tampered = IdentityRequest::read_frame(&mut encoded.as_slice(), 1024).unwrap();
        assert!(!tampered.verify(&alice_key));

        let authorized = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(IdentityCommand::Snapshot, "alice", &alice_key, 60, 10),
                Some(&fingerprint),
            )
            .unwrap();
        let reply_bytes = authorized.encode_reply(IdentityCommand::Snapshot, b"inner-bytes");
        let mut cursor = reply_bytes.as_slice();
        let reply = IdentityReply::read_frame(&mut cursor, 1024).unwrap();
        assert!(reply.verify(&alice_key));
        assert_eq!(reply.identity, "alice");
        assert_eq!(reply.role, "controller");
        assert_eq!(reply.inner, b"inner-bytes");
        let mut tampered_reply = reply_bytes.clone();
        *tampered_reply.last_mut().unwrap() ^= 0x01;
        let reply = IdentityReply::read_frame(&mut tampered_reply.as_slice(), 1024).unwrap();
        assert!(!reply.verify(&alice_key));

        let error_bytes = encode_identity_error("denied: missing capability");
        assert_eq!(&error_bytes[..5], &IDENTITY_ERROR_HEADER);
        let error = IdentityReply::read_frame(&mut error_bytes.as_slice(), 1024).unwrap_err();
        assert!(matches!(error, crate::IdentityWireError::Rejected(_)));
        assert!(error.to_string().contains("missing capability"));

        // Rewriting unchanged config content is a no-op reload.
        config["roles"]["controller"] = json!(["watch"]);
        write_config(dir.path(), &config);
        assert!(!authority.reload().unwrap());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one hot-reload scenario covers downgrade/upgrade/revoke/unrevoke generation and session tombstones"
    )]
    fn reload_downgrade_upgrade_revocation_invalidates_sessions_and_advances_epoch() {
        let (dir, _path, authority) = setup("reload-sessions");
        let alice_key = key(0xa1);
        let bob_key = key(0xb2);
        let base_epoch = authority.current_epoch();
        let alice_watch = request_for(
            IdentityCommand::Snapshot,
            "alice",
            &alice_key,
            11,
            base_epoch,
        );
        assert!(
            authority
                .authorize(IdentityCommand::Snapshot, &alice_watch, None)
                .is_ok()
        );
        let bob_watch = request_for(IdentityCommand::Snapshot, "bob", &bob_key, 22, base_epoch);
        assert!(
            authority
                .authorize(IdentityCommand::Snapshot, &bob_watch, None)
                .is_ok()
        );

        // Downgrade alice to observer; bob unchanged.
        let mut config = valid_config();
        config["identities"][0]["role"] = json!("observer");
        write_config(dir.path(), &config);
        let error = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(
                    IdentityCommand::Snapshot,
                    "alice",
                    &alice_key,
                    11,
                    base_epoch,
                ),
                None,
            )
            .unwrap_err();
        assert!(
            matches!(error, IdentityAuthError::SessionInvalidated(_)),
            "{error}"
        );
        assert_eq!(authority.current_epoch(), base_epoch + 1);
        // Unchanged bob keeps his existing session despite the global epoch bump.
        assert!(
            authority
                .authorize(
                    IdentityCommand::Snapshot,
                    &request_for(IdentityCommand::Snapshot, "bob", &bob_key, 22, base_epoch),
                    None,
                )
                .is_ok()
        );
        // Alice's new session is accepted for watch but denied save.
        let new_alice = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(
                    IdentityCommand::Snapshot,
                    "alice",
                    &alice_key,
                    12,
                    base_epoch,
                ),
                None,
            )
            .unwrap();
        assert_eq!(new_alice.role(), "observer");
        assert_eq!(new_alice.epoch(), base_epoch + 1);
        let denied = authority
            .authorize(
                IdentityCommand::Save,
                &request_for(IdentityCommand::Save, "alice", &alice_key, 12, base_epoch),
                None,
            )
            .unwrap_err();
        assert!(
            matches!(denied, IdentityAuthError::CapabilityDenied { .. }),
            "{denied}"
        );
        // Re-using the invalidated old session stays rejected, even with new epoch.
        assert!(matches!(
            authority.authorize(
                IdentityCommand::Snapshot,
                &request_for(
                    IdentityCommand::Snapshot,
                    "alice",
                    &alice_key,
                    11,
                    base_epoch + 1
                ),
                None,
            ),
            Err(IdentityAuthError::SessionInvalidated(_))
        ));

        // Upgrade bob to controller: existing session invalidated, new session
        // gains save capability and sees the next epoch.
        let mut config = valid_config();
        config["identities"][0]["role"] = json!("observer");
        config["identities"][1]["role"] = json!("controller");
        write_config(dir.path(), &config);
        let error = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(IdentityCommand::Snapshot, "bob", &bob_key, 22, base_epoch),
                None,
            )
            .unwrap_err();
        assert!(
            matches!(error, IdentityAuthError::SessionInvalidated(_)),
            "{error}"
        );
        let upgraded = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(IdentityCommand::Snapshot, "bob", &bob_key, 23, base_epoch),
                None,
            )
            .unwrap();
        assert_eq!(upgraded.role(), "controller");
        assert_eq!(upgraded.epoch(), base_epoch + 2);
        assert!(
            authority
                .authorize(
                    IdentityCommand::Save,
                    &request_for(IdentityCommand::Save, "bob", &bob_key, 23, base_epoch),
                    None,
                )
                .is_ok()
        );

        // Revoke alice via the revoked list; old and new sessions are denied.
        let mut config = valid_config();
        config["identities"][0]["role"] = json!("observer");
        config["revoked"] = json!(["alice"]);
        write_config(dir.path(), &config);
        assert!(matches!(
            authority.authorize(
                IdentityCommand::Snapshot,
                &request_for(
                    IdentityCommand::Snapshot,
                    "alice",
                    &alice_key,
                    12,
                    base_epoch
                ),
                None,
            ),
            Err(IdentityAuthError::RevokedIdentity(_))
        ));
        assert!(matches!(
            authority.authorize(
                IdentityCommand::Snapshot,
                &request_for(
                    IdentityCommand::Snapshot,
                    "alice",
                    &alice_key,
                    14,
                    base_epoch
                ),
                None,
            ),
            Err(IdentityAuthError::RevokedIdentity(_))
        ));
        // Un-revoking does not resurrect old sessions; a fresh session works.
        let mut config = valid_config();
        config["identities"][0]["role"] = json!("observer");
        write_config(dir.path(), &config);
        assert!(matches!(
            authority.authorize(
                IdentityCommand::Snapshot,
                &request_for(
                    IdentityCommand::Snapshot,
                    "alice",
                    &alice_key,
                    11,
                    base_epoch
                ),
                None,
            ),
            Err(IdentityAuthError::SessionInvalidated(_))
        ));
        let fresh = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(
                    IdentityCommand::Snapshot,
                    "alice",
                    &alice_key,
                    15,
                    base_epoch,
                ),
                None,
            )
            .unwrap();
        assert_eq!(fresh.role(), "observer");
        assert!(fresh.epoch() > base_epoch + 2);

        let audit = authority.audit();
        assert!(audit.reloads_ok >= 4);
        assert!(audit.sessions_invalidated >= 3);
        assert!(
            audit
                .denied_by_reason
                .get("revoked_identity")
                .copied()
                .unwrap_or(0)
                >= 2
        );
        assert!(
            audit
                .denied_by_reason
                .get("session_invalidated")
                .copied()
                .unwrap_or(0)
                >= 3
        );
        let on_disk: IdentityAudit =
            serde_json::from_slice(&std::fs::read(authority.audit_path()).unwrap()).unwrap();
        assert_eq!(on_disk.allowed_total, audit.allowed_total);
        assert_eq!(on_disk.denied_total, audit.denied_total);
    }

    #[test]
    fn malformed_reload_fails_closed_and_keeps_previous_policy_until_fixed() {
        let (_dir, path, authority) = setup("malformed-reload");
        let alice_key = key(0xa1);
        let session = 33_u64;
        assert!(
            authority
                .authorize(
                    IdentityCommand::Snapshot,
                    &request_for(IdentityCommand::Snapshot, "alice", &alice_key, session, 100),
                    None,
                )
                .is_ok()
        );
        let valid_bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, b"{broken identity config").unwrap();
        let error = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(IdentityCommand::Snapshot, "alice", &alice_key, session, 100),
                None,
            )
            .unwrap_err();
        assert!(
            matches!(error, IdentityAuthError::ConfigReload(_)),
            "{error}"
        );
        assert!(error.to_string().contains("reload failed"));
        assert!(authority.audit().reloads_failed >= 1);
        assert!(matches!(
            authority.authorize(
                IdentityCommand::Snapshot,
                &request_for(IdentityCommand::Snapshot, "bob", &key(0xb2), 34, 100),
                None,
            ),
            Err(IdentityAuthError::ConfigReload(_))
        ));
        // Fixing the file restores the previous policy; the malformed period
        // never advanced epoch or invalidated the pre-existing session.
        std::fs::write(&path, &valid_bytes).unwrap();
        let authorized = authority
            .authorize(
                IdentityCommand::Snapshot,
                &request_for(IdentityCommand::Snapshot, "alice", &alice_key, session, 100),
                None,
            )
            .unwrap();
        assert_eq!(authorized.role(), "controller");
        assert!(authorized.epoch() > 100);
        assert_eq!(authority.audit().sessions_invalidated, 0);
    }

    #[test]
    fn baseline_body_roundtrip_and_identity_command_mapping_are_complete() {
        let baseline = SnapshotBaseline::Confirmed {
            tick: 9,
            state_crc32c: 77,
        };
        let body = encode_baseline_body(baseline).unwrap();
        assert_eq!(decode_baseline_body(&body).unwrap(), baseline);
        assert!(decode_baseline_body(&[body.as_slice(), &[0]].concat()).is_err());
        for command in [
            IdentityCommand::Snapshot,
            IdentityCommand::Prediction,
            IdentityCommand::Character,
            IdentityCommand::Checkpoint,
            IdentityCommand::UnsequencedInput,
            IdentityCommand::SequencedInput,
            IdentityCommand::Applied,
            IdentityCommand::Save,
        ] {
            assert_eq!(
                IdentityCommand::from_family(command.family()),
                Some(command)
            );
            assert!(!command.name().is_empty());
            assert!(!command.capability().name().is_empty());
        }
        assert!(IdentityCommand::from_family(7).is_none());
        for capability in Capability::ALL {
            assert_eq!(Capability::parse(capability.name()), Some(capability));
        }
    }
}
