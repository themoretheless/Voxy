//! Embeddable game sessions use the same app owner and input adapters as native Play.
use crate::{App, AudioOutputMode, GameHost};
use std::io::Read;
use std::path::Path;
use voxy_scene::{
    AUTHENTICATED_CHARACTER_HEADER, AuthenticatedRecordKind, DocumentError, NonceWatermark,
    ReplicationKey, SCOPED_CHARACTER_REPLY_HEADER, SCOPED_CHARACTER_REQUEST_HEADER,
    ScopedCommandRequest, ScopedRecord, authenticated_prefix_u64, authenticated_record_overhead,
    read_authenticated_record, read_scoped_record, scoped_record_scope, write_authenticated_record,
    write_scoped_record,
};
use winit::{
    event::ElementState,
    keyboard::{KeyCode, ModifiersState},
};
#[path = "portable_play/mod.rs"]
pub(crate) mod portable_play;
#[path = "window_replay.rs"]
mod window_replay;

/// Accepted animation state from the same immutable frame used by rendering.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct AnimationSnapshot {
    pub clip_name: String,
    pub phase: f64,
    pub transition_weight: f32,
    pub skin_matrices: Vec<[f32; 16]>,
    pub morph_weights: Vec<Vec<f32>>,
}
/// Scene and character controller state captured at the same fixed tick.
#[derive(Clone, Debug)]
pub struct CharacterReplicationSnapshot {
    pub scene: voxy_scene::TickSnapshot,
    pub physics: Option<voxy_gameplay::CharacterPhysicsCheckpoint>,
    pub input: voxy_input::InputCheckpoint,
}

impl CharacterReplicationSnapshot {
    pub const HEADER: [u8; 5] = *b"VXSC\x01";
    pub const AUTHENTICATED_HEADER: [u8; 5] = AUTHENTICATED_CHARACTER_HEADER;
    const AUTHENTICATED_PREFIX_BYTES: usize = 16;

    /// Writes the scene frame followed by a bounded controller/input payload.
    ///
    /// # Errors
    /// Reports invalid state, payload budget or stream failures.
    pub fn write_frame(
        &self,
        writer: &mut impl std::io::Write,
        max_bytes: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let payload = self.encode_aux(max_bytes)?;
        let length = u32::try_from(payload.len())?;
        self.scene.write_frame(writer, max_bytes)?;
        writer.write_all(&length.to_be_bytes())?;
        writer.write_all(&payload)?;
        Ok(())
    }

    fn encode_aux(&self, max_bytes: usize) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let physics = self
            .physics
            .as_ref()
            .map(|value| value.to_json(max_bytes))
            .transpose()?;
        let input = voxy_gameplay::encode_input_checkpoint(&self.input, max_bytes, 32, 64)?;
        let payload = serde_json::to_vec(&(physics, input))?;
        if payload.len() > max_bytes {
            return Err("character replication payload exceeds byte budget".into());
        }
        Ok(payload)
    }

    fn decode_aux(
        payload: &[u8],
        max_bytes: usize,
    ) -> Result<
        (
            Option<voxy_gameplay::CharacterPhysicsCheckpoint>,
            voxy_input::InputCheckpoint,
        ),
        Box<dyn std::error::Error>,
    > {
        let (physics, input): (Option<String>, String) = serde_json::from_slice(payload)?;
        let physics = physics
            .as_deref()
            .map(|text| voxy_gameplay::CharacterPhysicsCheckpoint::from_json(text, max_bytes, 128))
            .transpose()?;
        let input = voxy_gameplay::decode_input_checkpoint(&input, max_bytes, 32, 64)?;
        Ok((physics, input))
    }

    fn encode_body(&self, max_body: usize) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let payload = self.encode_aux(max_body)?;
        let mut body = Vec::new();
        self.scene.write_frame(&mut body, max_body)?;
        body.extend_from_slice(&u32::try_from(payload.len())?.to_be_bytes());
        body.extend_from_slice(&payload);
        if body.len() > max_body {
            return Err("character replication payload exceeds byte budget".into());
        }
        Ok(body)
    }

    fn decode_body(body: &[u8], max_body: usize) -> Result<Self, Box<dyn std::error::Error>> {
        let mut cursor = body;
        let scene = voxy_scene::TickSnapshot::read_frame(&mut cursor, max_body)?;
        let mut length = [0; 4];
        cursor.read_exact(&mut length)?;
        let length = u32::from_be_bytes(length) as usize;
        if length == 0 || length > max_body || cursor.len() != length {
            return Err("invalid character replication payload length".into());
        }
        let (physics, input) = Self::decode_aux(cursor, max_body)?;
        Ok(Self {
            scene,
            physics,
            input,
        })
    }

    fn validate_ack(
        applied_sequence: u64,
        applied_tick: u64,
        scene_tick: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if applied_tick > scene_tick || (applied_sequence == 0) != (applied_tick == 0) {
            return Err("invalid character input acknowledgement".into());
        }
        Ok(())
    }

    /// Reads and validates both frames into a detached snapshot.
    ///
    /// # Errors
    /// Rejects incomplete or invalid state and oversized payloads.
    pub fn read_frame(
        reader: &mut impl std::io::Read,
        max_bytes: usize,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let scene = voxy_scene::TickSnapshot::read_frame(reader, max_bytes)?;
        let mut length = [0; 4];
        reader.read_exact(&mut length)?;
        let length = u32::from_be_bytes(length) as usize;
        if length == 0 || length > max_bytes {
            return Err("invalid character replication payload length".into());
        }
        let mut payload = Vec::new();
        payload.try_reserve_exact(length)?;
        payload.resize(length, 0);
        reader.read_exact(&mut payload)?;
        let (physics, input) = Self::decode_aux(&payload, max_bytes)?;
        Ok(Self {
            scene,
            physics,
            input,
        })
    }

    /// Requests the local server's controller snapshot and its applied input acknowledgement.
    ///
    /// # Errors
    /// Rejects malformed acknowledgements and snapshot or stream failures.
    pub fn request(
        stream: &mut (impl std::io::Read + std::io::Write),
        max_bytes: usize,
    ) -> Result<(u64, u64, Self), Box<dyn std::error::Error>> {
        stream.write_all(&Self::HEADER)?;
        stream.flush()?;
        let mut header = [0; 5];
        stream.read_exact(&mut header)?;
        if header != Self::HEADER {
            return Err("unknown character replication reply".into());
        }
        let mut sequence = [0; 8];
        let mut tick = [0; 8];
        stream.read_exact(&mut sequence)?;
        stream.read_exact(&mut tick)?;
        let sequence = u64::from_be_bytes(sequence);
        let tick = u64::from_be_bytes(tick);
        let snapshot = Self::read_frame(stream, max_bytes)?;
        Self::validate_ack(sequence, tick, snapshot.scene.tick)?;
        Ok((sequence, tick, snapshot))
    }

    /// Writes a keyed character snapshot record (`VXSR\x03`) with the applied
    /// input acknowledgement prefix, server nonce and canonical character body.
    /// `max_bytes` bounds the complete record.
    ///
    /// # Errors
    /// Rejects inconsistent acknowledgements, invalid state, oversized records
    /// and I/O failures.
    pub fn write_authenticated_frame(
        &self,
        writer: &mut impl std::io::Write,
        applied_sequence: u64,
        applied_tick: u64,
        nonce: u64,
        key: &ReplicationKey,
        max_bytes: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Self::validate_ack(applied_sequence, applied_tick, self.scene.tick)?;
        let overhead = authenticated_record_overhead(Self::AUTHENTICATED_PREFIX_BYTES);
        let max_body = max_bytes
            .checked_sub(overhead)
            .ok_or("character replication payload exceeds byte budget")?;
        let body = self.encode_body(max_body)?;
        let mut prefix = [0; Self::AUTHENTICATED_PREFIX_BYTES];
        prefix[..8].copy_from_slice(&applied_sequence.to_be_bytes());
        prefix[8..].copy_from_slice(&applied_tick.to_be_bytes());
        write_authenticated_record(
            writer,
            AuthenticatedRecordKind::Character,
            &prefix,
            nonce,
            &body,
            key,
            max_bytes,
        )?;
        Ok(())
    }

    /// Reads and verifies a keyed character snapshot reply, including its
    /// applied input acknowledgement, tag, canonical payload and monotonic
    /// server nonce. `max_bytes` bounds the complete record.
    ///
    /// # Errors
    /// Rejects malformed or oversized records, wrong keys/domains, tampered
    /// prefixes or payloads, non-canonical payloads, replayed nonces and
    /// inconsistent acknowledgements.
    pub fn accept_authenticated_reply(
        reader: &mut impl std::io::Read,
        key: &ReplicationKey,
        watermark: &mut NonceWatermark,
        max_bytes: usize,
    ) -> Result<(u64, u64, Self), Box<dyn std::error::Error>> {
        let record =
            read_authenticated_record(reader, AuthenticatedRecordKind::Character, max_bytes)?;
        if !key.verify_record(AuthenticatedRecordKind::Character, &record) {
            return Err(DocumentError::Invalid("replication authentication failed".into()).into());
        }
        let overhead = authenticated_record_overhead(Self::AUTHENTICATED_PREFIX_BYTES);
        let max_body = max_bytes
            .checked_sub(overhead)
            .ok_or("character replication payload exceeds byte budget")?;
        let applied_sequence = authenticated_prefix_u64(&record.prefix, 0)?;
        let applied_tick = authenticated_prefix_u64(&record.prefix, 8)?;
        let snapshot = Self::decode_body(&record.payload, max_body)?;
        Self::validate_ack(applied_sequence, applied_tick, snapshot.scene.tick)?;
        let canonical = snapshot.encode_body(max_body)?;
        if canonical != record.payload {
            return Err("non-canonical character replication payload".into());
        }
        watermark.accept(record.nonce)?;
        Ok((applied_sequence, applied_tick, snapshot))
    }

    /// Requests the controller snapshot over a keyed session and verifies the
    /// authenticated reply before returning state.
    ///
    /// # Errors
    /// Rejects malformed, unauthenticated, replayed or inconsistent replies.
    pub fn request_authenticated(
        stream: &mut (impl std::io::Read + std::io::Write),
        key: &ReplicationKey,
        watermark: &mut NonceWatermark,
        max_bytes: usize,
    ) -> Result<(u64, u64, Self), Box<dyn std::error::Error>> {
        stream.write_all(&Self::HEADER)?;
        stream.flush()?;
        Self::accept_authenticated_reply(stream, key, watermark, max_bytes)
    }

    /// Writes a scoped character request (`VXSC\x02`) carrying the client
    /// session id and requested server epoch.
    fn write_scoped_request(
        stream: &mut impl std::io::Write,
        session_id: u64,
        epoch: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        stream.write_all(&SCOPED_CHARACTER_REQUEST_HEADER)?;
        ScopedCommandRequest { session_id, epoch }.write(stream)?;
        Ok(())
    }

    /// Writes an unkeyed scoped character reply (`VXSC\x03`) with session,
    /// epoch, applied acknowledgement and character body.
    /// # Errors
    /// Rejects inconsistent acknowledgements, oversized replies and I/O failures.
    pub fn write_scoped_frame(
        &self,
        writer: &mut impl std::io::Write,
        session_id: u64,
        epoch: u64,
        applied_sequence: u64,
        applied_tick: u64,
        max_bytes: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Self::validate_ack(applied_sequence, applied_tick, self.scene.tick)?;
        let overhead = SCOPED_CHARACTER_REPLY_HEADER.len() + 16 + 16;
        let max_body = max_bytes
            .checked_sub(overhead)
            .ok_or("character replication payload exceeds byte budget")?;
        let body = self.encode_body(max_body)?;
        writer.write_all(&SCOPED_CHARACTER_REPLY_HEADER)?;
        writer.write_all(&session_id.to_be_bytes())?;
        writer.write_all(&epoch.to_be_bytes())?;
        writer.write_all(&applied_sequence.to_be_bytes())?;
        writer.write_all(&applied_tick.to_be_bytes())?;
        writer.write_all(&body)?;
        Ok(())
    }

    /// Writes a keyed scoped character record (`VXSR\x0a`) whose tag covers
    /// session, epoch, applied acknowledgement and canonical character body.
    /// # Errors
    /// Rejects inconsistent acknowledgements, invalid state, oversized records
    /// and I/O failures.
    #[expect(
        clippy::too_many_arguments,
        reason = "wire framing fields mirror the scoped record prefix and legacy writer"
    )]
    pub fn write_scoped_authenticated_frame(
        &self,
        writer: &mut impl std::io::Write,
        session_id: u64,
        epoch: u64,
        applied_sequence: u64,
        applied_tick: u64,
        nonce: u64,
        key: &ReplicationKey,
        max_bytes: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Self::validate_ack(applied_sequence, applied_tick, self.scene.tick)?;
        let overhead =
            authenticated_record_overhead(AuthenticatedRecordKind::ScopedCharacter.prefix_len());
        let max_body = max_bytes
            .checked_sub(overhead)
            .ok_or("character replication payload exceeds byte budget")?;
        let body = self.encode_body(max_body)?;
        let mut prefix = [0u8; 16];
        prefix[..8].copy_from_slice(&applied_sequence.to_be_bytes());
        prefix[8..].copy_from_slice(&applied_tick.to_be_bytes());
        write_scoped_record(
            writer,
            ScopedRecord {
                kind: AuthenticatedRecordKind::ScopedCharacter,
                session_id,
                epoch,
                family_prefix: &prefix,
                payload: &body,
            },
            nonce,
            key,
            max_bytes,
        )?;
        Ok(())
    }

    /// Accepts an unkeyed scoped character reply, enforcing session match and
    /// `minimum_epoch` (rejects stale lower epochs and zero epochs).
    /// # Errors
    /// Rejects framing, session, epoch, acknowledgement, body and budget errors.
    pub fn accept_scoped_reply(
        reader: &mut impl std::io::Read,
        expected_session: u64,
        minimum_epoch: u64,
        max_bytes: usize,
    ) -> Result<(u64, u64, u64, Self), Box<dyn std::error::Error>> {
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        if header != SCOPED_CHARACTER_REPLY_HEADER {
            return Err("unexpected scoped character reply header".into());
        }
        let scope = ScopedCommandRequest::read(reader)?;
        if scope.session_id != expected_session || expected_session == 0 {
            return Err("replication session mismatch".into());
        }
        if scope.epoch == 0 || scope.epoch < minimum_epoch {
            return Err("stale server epoch".into());
        }
        let mut sequence = [0u8; 8];
        let mut tick = [0u8; 8];
        reader.read_exact(&mut sequence)?;
        reader.read_exact(&mut tick)?;
        let applied_sequence = u64::from_be_bytes(sequence);
        let applied_tick = u64::from_be_bytes(tick);
        let max_body = max_bytes
            .checked_sub(SCOPED_CHARACTER_REPLY_HEADER.len() + 16 + 16)
            .ok_or("character replication payload exceeds byte budget")?;
        let snapshot = Self::read_frame(reader, max_body)?;
        Self::validate_ack(applied_sequence, applied_tick, snapshot.scene.tick)?;
        Ok((scope.epoch, applied_sequence, applied_tick, snapshot))
    }

    /// Accepts a keyed scoped character record, returning `(server_epoch,
    /// applied_sequence, applied_tick, snapshot)`; watermark advances only
    /// after scope, tag, epoch, acknowledgement, body and canonical checks.
    /// # Errors
    /// Rejects framing, session, epoch, tag, canonical body, replay and budget errors.
    pub fn accept_scoped_authenticated_reply(
        reader: &mut impl std::io::Read,
        expected_session: u64,
        minimum_epoch: u64,
        key: &ReplicationKey,
        watermark: &mut NonceWatermark,
        max_bytes: usize,
    ) -> Result<(u64, u64, u64, Self), Box<dyn std::error::Error>> {
        let (server_epoch, record) = read_scoped_record(
            reader,
            AuthenticatedRecordKind::ScopedCharacter,
            expected_session,
            key,
            max_bytes,
        )?;
        if server_epoch < minimum_epoch {
            return Err("stale server epoch".into());
        }
        let (_, _, family) = scoped_record_scope(&record.prefix)?;
        let applied_sequence = authenticated_prefix_u64(family, 0)?;
        let applied_tick = authenticated_prefix_u64(family, 8)?;
        let overhead =
            authenticated_record_overhead(AuthenticatedRecordKind::ScopedCharacter.prefix_len());
        let max_body = max_bytes
            .checked_sub(overhead)
            .ok_or("character replication payload exceeds byte budget")?;
        let snapshot = Self::decode_body(&record.payload, max_body)?;
        Self::validate_ack(applied_sequence, applied_tick, snapshot.scene.tick)?;
        if snapshot.encode_body(max_body)? != record.payload {
            return Err("non-canonical character replication payload".into());
        }
        watermark.accept(record.nonce)?;
        Ok((server_epoch, applied_sequence, applied_tick, snapshot))
    }

    /// Requests a scoped unkeyed character snapshot (`VXSC\x02` -> `VXSC\x03`).
    /// # Errors
    /// Rejects session/epoch/ack/body/budget and I/O errors.
    pub fn request_scoped(
        stream: &mut (impl std::io::Read + std::io::Write),
        session_id: u64,
        epoch: u64,
        max_bytes: usize,
    ) -> Result<(u64, u64, u64, Self), Box<dyn std::error::Error>> {
        Self::write_scoped_request(stream, session_id, epoch)?;
        stream.flush()?;
        Self::accept_scoped_reply(stream, session_id, epoch, max_bytes)
    }

    /// Requests a keyed scoped character snapshot (`VXSC\x02` -> `VXSR\x0a`).
    /// # Errors
    /// Rejects session/epoch/authentication/replay/ack/body/budget and I/O errors.
    pub fn request_scoped_authenticated(
        stream: &mut (impl std::io::Read + std::io::Write),
        session_id: u64,
        epoch: u64,
        key: &ReplicationKey,
        watermark: &mut NonceWatermark,
        max_bytes: usize,
    ) -> Result<(u64, u64, u64, Self), Box<dyn std::error::Error>> {
        Self::write_scoped_request(stream, session_id, epoch)?;
        stream.flush()?;
        Self::accept_scoped_authenticated_reply(
            stream, session_id, epoch, key, watermark, max_bytes,
        )
    }

    /// Replays one local-server input pulse or idle step per entry on a detached
    /// scene, using the saved character controller and the static collision world.
    ///
    /// # Errors
    /// Reports invalid scene/controller/input state, unsupported keys and budget failures.
    pub fn replay_character_inputs(
        &self,
        registry: &voxy_scene::ComponentRegistry,
        capacity: usize,
        steps: &[Option<KeyCode>],
        max_steps: usize,
    ) -> Result<voxy_scene::LoadedScene, Box<dyn std::error::Error>> {
        if steps.len() > max_steps {
            return Err("character replay exceeds step budget".into());
        }
        let mut scene = self.scene.document.load(registry, capacity)?;
        let checkpoint = self.physics.as_ref().ok_or("missing character state")?;
        let mut physics = voxy_gameplay::CharacterPhysics::new(&scene.graph, 128, 128);
        physics.restore_checkpoint(&scene.graph, checkpoint, |id| scene.resolve(id))?;
        let mut input = voxy_gameplay::player_input_with_gamepad()?;
        input.restore_checkpoint(&self.input)?;
        for &step in steps {
            let control = match step {
                None => None,
                Some(key) => {
                    Some(crate::game_control(key).ok_or("unsupported character replay input")?)
                }
            };
            if let Some(control) = control {
                input.event(control, 1.0)?;
            }
            physics.fixed_step(&mut scene.graph, &mut input, 1.0 / 60.0)?;
            if let Some(control) = control {
                input.event(control, 0.0)?;
            }
        }
        Ok(scene)
    }
}

/// Window-free simulation with offline PCM mixing. This does not measure render FPS.
pub struct HeadlessGame {
    pub(crate) app: App,
}

impl voxy_player::replay::ReplayHost for HeadlessGame {
    fn input(
        &mut self,
        action: voxy_player::replay::Action,
        viewport: [u32; 2],
    ) -> Result<(), String> {
        use voxy_player::replay::Action;
        let viewport = viewport.map(|n| n as f32);
        match action {
            Action::Click(pos) => {
                let point = pos.map(|n| n as f32);
                self.pointer(point, viewport, true)
                    .map_err(|e| e.to_string())?;
                self.pointer(point, viewport, false)
                    .map_err(|e| e.to_string())?;
            }
            Action::Press(key) | Action::Release(key) => {
                let pressed = matches!(action, Action::Press(_));
                let state = if pressed {
                    ElementState::Pressed
                } else {
                    ElementState::Released
                };
                let code = key.into();
                let consumed = self
                    .app
                    .game_ui_key_at(code, state, false, viewport)
                    .map_err(|e| e.to_string())?;
                if !consumed || !pressed {
                    self.app.game_key(code, state).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    }

    fn step(&mut self, viewport: [u32; 2]) -> Result<(), String> {
        self.app.replay_viewport = Some(viewport);
        let before = self.fixed_ticks();
        self.advance(1.0 / 60.0).map_err(|e| e.to_string())?;
        if self.fixed_ticks().checked_sub(before) != Some(1) {
            return Err("expected exactly one fixed tick".into());
        }
        Ok(())
    }

    fn observe(&self) -> Result<(u64, String, voxy_scene::SceneDocument), String> {
        let scene = self
            .active_scene_path()
            .ok_or("no active scene")?
            .to_owned();
        Ok((
            self.fixed_ticks(),
            scene,
            self.snapshot().map_err(|e| e.to_string())?,
        ))
    }
}
impl std::fmt::Debug for HeadlessGame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeadlessGame")
            .field("fixed_ticks", &self.fixed_ticks())
            .finish_non_exhaustive()
    }
}
impl HeadlessGame {
    /// Start a saved project using its normal imports and fixed-step game lifecycle.
    /// # Errors
    /// Reports invalid projects, missing components/assets and host setup failures.
    pub fn open_project(path: &Path, host: GameHost) -> Result<Self, Box<dyn std::error::Error>> {
        Self::open(path, host, None, true)
    }

    /// Begin editor Play. Scene changes keep the original editable document
    /// until Stop, including when the last active scene differs from startup.
    /// # Errors
    /// Reports the same project and Play admission errors as the editor.
    pub fn play_project(path: &Path, host: GameHost) -> Result<Self, Box<dyn std::error::Error>> {
        Self::open(path, host, None, false)
    }

    fn open(
        path: &Path,
        host: GameHost,
        model_package: Option<std::sync::Arc<voxy_assets::ResourcePackage>>,
        standalone: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut app = match model_package {
            Some(archive) => App::from_packaged_project(path, host.components, archive)?,
            None => App::from_project_with_model_package(path, host.components, None)?,
        };
        app.behavior_setup = host.behaviors;
        app.behavior_checkpoints = host.behavior_checkpoints;
        app.ui_action_checkpoints = host.ui_action_checkpoints;
        app.ui_action_setup = host.ui_actions;
        app.audio.set_output_mode(AudioOutputMode::Offline);
        app.start_with_assets(standalone)?;
        Ok(Self { app })
    }
    /// Start a verified project package without access to its original source tree.
    /// # Errors
    /// Reports package corruption, incompatible launch data and game setup errors.
    pub fn open_package(path: &Path, host: GameHost) -> Result<Self, Box<dyn std::error::Error>> {
        let archive = crate::packaged_game::read_project_archive(path)?;
        Self::open(path, host, Some(archive), true)
    }
    /// Capture opted-in Rust behaviors using this session's durable object IDs.
    /// This does not capture scene/clock/physics or other participants.
    /// # Errors
    /// Rejects unsupported behavior types, missing identities and byte limits.
    pub fn behavior_checkpoint(
        &self,
        max_bytes: usize,
    ) -> Result<voxy_scene::BehaviorCheckpoint, Box<dyn std::error::Error>> {
        let simulation = self
            .app
            .play
            .simulation
            .as_ref()
            .ok_or("game simulation is not running")?;
        let identities: std::collections::HashMap<_, _> = self
            .app
            .instances
            .iter()
            .copied()
            .zip(self.app.object_ids.iter().cloned())
            .collect();
        Ok(simulation.behavior_checkpoint(
            &self.app.scene,
            |node| identities.get(&node).cloned(),
            max_bytes,
        )?)
    }
    /// Restore the behavior participant with the host's executable codecs into
    /// an empty runner. Stage a new session for whole-game load; live behaviors
    /// are deliberately not replaced by this low-level operation.
    /// # Errors
    /// Rejects nonempty runners, unknown codecs, invalid data/owners and budgets.
    pub fn restore_behavior_checkpoint(
        &mut self,
        saved: &voxy_scene::BehaviorCheckpoint,
        max_bytes: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let identities: std::collections::HashMap<_, _> = self
            .app
            .object_ids
            .iter()
            .cloned()
            .zip(self.app.instances.iter().copied())
            .collect();
        let simulation = self
            .app
            .play
            .simulation
            .as_mut()
            .ok_or("game simulation is not running")?;
        simulation.restore_behavior_checkpoint(
            &self.app.scene,
            saved,
            &self.app.behavior_checkpoints,
            |id| identities.get(id).copied(),
            max_bytes,
        )?;
        Ok(())
    }

    /// Capture opted-in callback state and queued UI events. Scene, pointer/focus,
    /// commands and other owners belong to the enclosing whole-game transaction.
    pub fn ui_action_checkpoint(
        &self,
        limits: voxy_gameplay::UiActionCheckpointLimits,
    ) -> Result<Option<voxy_gameplay::UiActionCheckpoint>, Box<dyn std::error::Error>> {
        let identities: std::collections::HashMap<_, _> = self
            .app
            .instances
            .iter()
            .copied()
            .zip(self.app.object_ids.iter().cloned())
            .collect();
        self.app
            .play
            .ui_actions
            .as_ref()
            .map(|actions| {
                actions
                    .checkpoint(
                        &self.app.scene,
                        |node| identities.get(&node).cloned(),
                        limits,
                    )
                    .map_err(|error| Box::new(error) as Box<dyn std::error::Error>)
            })
            .transpose()
    }
    /// Stage new callbacks using the host codecs, then replace only this participant.
    /// Errors preserve current callbacks and queued events. This does not load a game.
    pub fn restore_ui_action_checkpoint(
        &mut self,
        saved: &voxy_gameplay::UiActionCheckpoint,
        limits: voxy_gameplay::UiActionCheckpointLimits,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.app.play.simulation.is_none() {
            return Err("game simulation is not running".into());
        }
        let identities: std::collections::HashMap<_, _> = self
            .app
            .object_ids
            .iter()
            .cloned()
            .zip(self.app.instances.iter().copied())
            .collect();
        let candidate = self.app.ui_action_checkpoints.prepare(
            &self.app.scene,
            saved,
            |id| identities.get(id).copied(),
            limits,
        )?;
        self.app.play.ui_actions = Some(candidate);
        Ok(())
    }

    /// Capture the gameplay input participant, including pending presses/releases.
    /// UI pointer capture/focus and other game state are separate participants.
    #[must_use]
    pub fn input_checkpoint(&self) -> voxy_input::InputCheckpoint {
        self.app.play.player_input.checkpoint()
    }
    /// Restore only gameplay input; this is not a whole-session load operation.
    /// Physical control identifiers require a compatible platform adapter.
    /// # Errors
    /// Rejects corrupt data or capacity failures without changing current input.
    pub fn restore_input_checkpoint(
        &mut self,
        saved: &voxy_input::InputCheckpoint,
    ) -> Result<(), voxy_input::InputError> {
        self.app.play.player_input.restore_checkpoint(saved)
    }

    /// Deliver a key through focused game UI text editing first, then UI page
    /// scrolling, then game UI focus, then the gameplay map. Every release is
    /// delivered to gameplay bindings before UI text routing, matching native
    /// Play; UI release edges are swallowed only for presses that text editing
    /// consumed.
    /// # Errors
    /// Reports invalid input bindings, failed text admission (for example an
    /// over-budget typed character), or failed UI action admission.
    pub fn text_key(
        &mut self,
        key: KeyCode,
        pressed: bool,
        text: Option<&str>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let state = if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        if !pressed {
            // Native Play delivers every key-up to gameplay through modal_key
            // before UI text routing, even when the press was consumed by text.
            self.app.game_key(key, state)?;
        }
        if self.app.game_ui_text_key(key, state, text)? {
            return Ok(());
        }
        if self.app.game_ui_page_scroll(key, state, false)? {
            return Ok(());
        }
        let consumed = self.app.game_ui_key(key, state, false)?;
        if pressed && !consumed {
            self.app.game_key(key, state)?;
        }
        Ok(())
    }
    /// Deliver a key through game UI focus first, then through the gameplay map.
    /// Releases always clear previous gameplay bindings, matching native input.
    /// # Errors
    /// Reports invalid input bindings or failed UI action admission.
    pub fn key(&mut self, key: KeyCode, pressed: bool) -> Result<(), Box<dyn std::error::Error>> {
        self.text_key(key, pressed, None)
    }
    /// Insert text into the focused game UI text field through the native IME
    /// text path. Returns `Ok(false)` when no editable field is focused,
    /// `Ok(true)` when the focused field accepted the text, and an error for
    /// invalid text or when the field's UTF-8 byte budget would be exceeded.
    /// # Errors
    /// Rejects control characters, an over-budget insertion, or a failed UI
    /// layout refresh.
    pub fn ime(&mut self, text: &str) -> Result<bool, Box<dyn std::error::Error>> {
        self.app.game_ui_ime(text)
    }
    /// Deliver a UI pointer edge in logical viewport coordinates.
    /// # Errors
    /// Rejects nonfinite coordinates, invalid viewport sizes and UI action errors.
    pub fn pointer(
        &mut self,
        point: [f32; 2],
        viewport: [f32; 2],
        pressed: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if point.iter().chain(viewport.iter()).any(|v| !v.is_finite())
            || viewport.iter().any(|v| *v <= 0.)
        {
            return Err("invalid headless pointer coordinates".into());
        }
        self.app
            .game_ui_pointer(point.into(), viewport.into(), pressed)
    }
    /// Replace the Play modifier state seen by UI text input and shortcuts.
    /// Shift extends caret selections; Ctrl enables select-all, copy/cut/paste
    /// and word movement. Native Play updates the same state from winit events.
    pub fn set_modifiers(&mut self, shift: bool, ctrl: bool) {
        let mut state = ModifiersState::empty();
        if shift {
            state |= ModifiersState::SHIFT;
        }
        if ctrl {
            state |= ModifiersState::CONTROL;
        }
        self.app.modifiers = state;
    }
    /// Losing focus releases gameplay input, cancels incomplete UI activation
    /// and clears Play modifiers, matching native window focus loss.
    pub fn set_focused(&mut self, focused: bool) {
        if !focused {
            self.app.modifiers = ModifiersState::empty();
        }
        self.app.set_game_focus(focused);
    }
    /// Advance through the existing bounded fixed-step and animation schedule.
    /// # Errors
    /// Rejects invalid elapsed time and reports simulation/import/runtime failures.
    pub fn advance(&mut self, elapsed: f64) -> Result<(), Box<dyn std::error::Error>> {
        self.app.advance_game(elapsed)?;
        let timing = std::mem::take(&mut self.app.pending_step_timing);
        self.app.frame_attribution.record(timing);
        Ok(())
    }
    /// Capture the current registered components and transforms using durable IDs.
    /// # Errors
    /// Reports component serialization or invalid scene references.
    pub fn snapshot(&self) -> Result<voxy_scene::SceneDocument, Box<dyn std::error::Error>> {
        Ok(self.app.authoring_document()?)
    }

    /// Captures the authoritative scene at the last completed fixed tick.
    ///
    /// # Errors
    /// Reports component serialization, invalid transforms or invalid scene references.
    pub fn replication_snapshot(
        &self,
    ) -> Result<voxy_scene::TickSnapshot, Box<dyn std::error::Error>> {
        Ok(voxy_scene::TickSnapshot::from_document(
            self.fixed_ticks(),
            self.snapshot()?,
        )?)
    }
    /// Captures the character controller and input alongside the accepted scene.
    ///
    /// # Errors
    /// Reports invalid scene data or a character without a durable object ID.
    pub fn character_replication_snapshot(
        &self,
    ) -> Result<CharacterReplicationSnapshot, Box<dyn std::error::Error>> {
        let physics = self
            .app
            .play
            .physics
            .as_ref()
            .map(|physics| {
                physics.checkpoint(&self.app.scene, |node| {
                    self.app
                        .instances
                        .iter()
                        .position(|candidate| *candidate == node)
                        .map(|index| self.app.object_ids[index].clone())
                })
            })
            .transpose()?;
        Ok(CharacterReplicationSnapshot {
            scene: self.replication_snapshot()?,
            physics,
            input: self.input_checkpoint(),
        })
    }

    /// Inspect an accepted skeletal frame by durable scene object ID.
    /// # Errors
    /// Reports unknown owners, invalid scene handles or unavailable model imports.
    pub fn animation_snapshot(
        &self,
        id: &voxy_scene::ObjectId,
    ) -> Result<Option<AnimationSnapshot>, Box<dyn std::error::Error>> {
        let owner = self
            .app
            .object_ids
            .iter()
            .zip(&self.app.instances)
            .find_map(|(candidate, node)| (candidate == id).then_some(*node))
            .ok_or("unknown animation owner")?;
        let instance = self
            .app
            .scene
            .component::<crate::ModelInstance>(owner)?
            .ok_or("animation owner has no model")?;
        let asset = self
            .app
            .catalog
            .snapshot(&instance.asset)
            .ok_or("animation model is unavailable")?;
        let Some(model) = asset.value().animated.as_ref() else {
            return Ok(None);
        };
        let Some(frame) = self.app.playing_frame(owner, model) else {
            return Ok(None);
        };
        let (name, phase) = if let Some(graph) = self
            .app
            .scene
            .component::<crate::ModelAnimationGraph>(owner)?
        {
            let (index, phase) = graph.target().ok_or("Missing graph target.")?;
            (
                model
                    .animations
                    .get(index)
                    .ok_or("Missing graph clip.")?
                    .name(),
                phase,
            )
        } else {
            let Some(name) = self.app.play.animations.clip_name(owner) else {
                return Ok(None);
            };
            let Some(phase) = self.app.play.animations.clip_phase(owner) else {
                return Ok(None);
            };
            (name, phase)
        };
        Ok(Some(AnimationSnapshot {
            clip_name: name.into(),
            phase,
            transition_weight: frame.transition_weight,
            morph_weights: model.frame_weights(&frame)?,
            skin_matrices: frame
                .skin_matrices
                .iter()
                .map(glam::Mat4::to_cols_array)
                .collect(),
        }))
    }
    /// Current presentation view, including follow smoothing of interpolated poses.
    #[must_use]
    pub fn presentation_camera(&self) -> crate::EditorCamera {
        self.app.camera.clone()
    }
    #[must_use]
    pub fn fixed_ticks(&self) -> u64 {
        self.app.play.simulation_ticks
    }
    /// Returns the project-relative scene path currently active in this runtime session.
    #[must_use]
    pub fn active_scene_path(&self) -> Option<&str> {
        self.app
            .active_play_scene
            .as_ref()
            .map(voxy_assets::SourcePath::as_str)
    }

    /// Transitions the active runtime session to another `.scene.json` in the project or package,
    /// coordinating safely with any in-flight background asset/UI/audio workers.
    ///
    /// # Errors
    /// Rejects invalid scene paths, missing assets, or invalid target scenes without corrupting
    /// the currently running scene if validation fails.
    pub fn transition_scene(
        &mut self,
        scene_path: impl AsRef<Path>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let raw = scene_path
            .as_ref()
            .to_str()
            .ok_or("scene path must be UTF-8")?;
        let target = voxy_assets::SourcePath::new(raw)?;
        self.app.transition_play_scene(&target)
    }

    /// Rolling per-domain CPU timing summary recorded across completed `advance` steps.
    #[must_use]
    pub fn frame_attribution(&self) -> crate::FrameDomainAttribution {
        self.app.frame_attribution.snapshot()
    }
    /// Offline mixed frame count and peak, when the scene has an audio session.
    #[must_use]
    pub fn audio_stats(&self) -> Option<(u64, f32)> {
        self.app
            .audio
            .play()
            .map(|audio| (audio.frames, audio.peak))
    }
    /// Stop behaviors and all resource workers before releasing package storage.
    /// # Errors
    /// Reports lifecycle, audio and worker shutdown failures.
    pub fn stop(mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.app.standalone && self.app.play.playing.is_some() {
            self.app.toggle_play()?;
            if self.app.play.playing.is_some() {
                return Err("Play did not stop".into());
            }
        }
        self.app.stop_workers()
    }
}

#[cfg(test)]
#[path = "headless_game_tests.rs"]
mod tests;

#[cfg(test)]
mod authenticated_reply_tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::{Cursor, Read, Write};
    use voxy_scene::{
        AuthenticatedRecordKind, ObjectId, SceneDocument, SceneObject, ScopedRecord, TickSnapshot,
        authenticated_record_overhead, write_authenticated_record, write_scoped_record,
    };

    const MAX: usize = 64 * 1024;

    fn key() -> ReplicationKey {
        ReplicationKey::from_bytes([0x3c; 32])
    }

    fn snapshot(tick: u64, player: bool) -> CharacterReplicationSnapshot {
        let objects = if player {
            vec![SceneObject {
                id: ObjectId("player".into()),
                parent: None,
                name: String::new(),
                active: true,
                translation: [1.0, 2.0, 3.0],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::new(),
            }]
        } else {
            Vec::new()
        };
        CharacterReplicationSnapshot {
            scene: TickSnapshot::from_document(
                tick,
                SceneDocument {
                    version: 1,
                    objects,
                },
            )
            .unwrap(),
            physics: None,
            input: voxy_input::InputMap::new(32, 64).checkpoint(),
        }
    }

    fn frame(
        snapshot: &CharacterReplicationSnapshot,
        sequence: u64,
        applied: u64,
        nonce: u64,
        key: &ReplicationKey,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        snapshot
            .write_authenticated_frame(&mut bytes, sequence, applied, nonce, key, MAX)
            .unwrap();
        bytes
    }

    fn accept(
        bytes: &[u8],
        key: &ReplicationKey,
        watermark: &mut NonceWatermark,
    ) -> Result<(u64, u64, CharacterReplicationSnapshot), Box<dyn std::error::Error>> {
        let mut reader = bytes;
        CharacterReplicationSnapshot::accept_authenticated_reply(&mut reader, key, watermark, MAX)
    }

    fn prefix(sequence: u64, applied: u64) -> [u8; 16] {
        let mut prefix = [0; 16];
        prefix[..8].copy_from_slice(&sequence.to_be_bytes());
        prefix[8..].copy_from_slice(&applied.to_be_bytes());
        prefix
    }

    fn raw_record(
        header: [u8; 5],
        prefix: &[u8],
        nonce: u64,
        tag: &[u8; 32],
        payload: &[u8],
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(prefix);
        bytes.extend_from_slice(&nonce.to_be_bytes());
        bytes.extend_from_slice(tag);
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    #[test]
    fn authenticated_character_reply_roundtrips_and_tracks_nonce() {
        let key = key();
        let snapshot = snapshot(5, true);
        let bytes = frame(&snapshot, 2, 4, 100, &key);
        assert!(bytes.starts_with(&CharacterReplicationSnapshot::AUTHENTICATED_HEADER));
        let mut watermark = NonceWatermark::new();
        let (sequence, applied, decoded) = accept(&bytes, &key, &mut watermark).unwrap();
        assert_eq!((sequence, applied), (2, 4));
        assert_eq!(watermark.last(), Some(100));
        assert_eq!(decoded.scene.tick, 5);
        assert_eq!(decoded.scene.document.objects.len(), 1);
        let error = accept(&bytes, &key, &mut watermark).unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected replay error: {error}"
        );

        struct Duplex {
            written: Vec<u8>,
            reply: Cursor<Vec<u8>>,
        }
        impl Read for Duplex {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                self.reply.read(buffer)
            }
        }
        impl Write for Duplex {
            fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
                self.written.extend_from_slice(buffer);
                Ok(buffer.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut duplex = Duplex {
            written: Vec::new(),
            reply: Cursor::new(bytes),
        };
        let mut request_watermark = NonceWatermark::new();
        let (sequence, applied, decoded) = CharacterReplicationSnapshot::request_authenticated(
            &mut duplex,
            &key,
            &mut request_watermark,
            MAX,
        )
        .unwrap();
        assert_eq!(&duplex.written, &CharacterReplicationSnapshot::HEADER);
        assert_eq!((sequence, applied), (2, 4));
        assert_eq!(decoded.scene.tick, 5);
        assert_eq!(request_watermark.last(), Some(100));
    }

    #[test]
    fn authenticated_character_reply_rejects_tampered_prefix_payload_key_and_domain() {
        let key = key();
        let other = ReplicationKey::from_bytes([0x3d; 32]);
        let snapshot = snapshot(5, true);
        let bytes = frame(&snapshot, 2, 4, 77, &key);
        let body = &bytes[authenticated_record_overhead(16)..];
        let prefix = prefix(2, 4);
        let offset_prefix = CharacterReplicationSnapshot::AUTHENTICATED_HEADER.len();
        let offset_nonce = offset_prefix + prefix.len();
        let offset_tag = offset_nonce + 8;
        let offset_length = offset_tag + 32;
        assert_eq!(
            offset_length + 4,
            authenticated_record_overhead(prefix.len())
        );

        for (name, index) in [
            ("prefix", offset_prefix),
            ("nonce", offset_nonce),
            ("tag", offset_tag),
            ("payload", authenticated_record_overhead(prefix.len())),
        ] {
            let mut tampered = bytes.clone();
            tampered[index] ^= 0x01;
            let mut watermark = NonceWatermark::new();
            assert!(
                accept(&tampered, &key, &mut watermark).is_err(),
                "{name} tamper must be rejected"
            );
            assert_eq!(watermark.last(), None);
        }

        let mut watermark = NonceWatermark::new();
        assert!(accept(&bytes, &other, &mut watermark).is_err());
        assert_eq!(watermark.last(), None);

        // A Character header carrying a tag from another family domain is rejected.
        let wrong_domain = key
            .sign_record(AuthenticatedRecordKind::AppliedInput, 77, &prefix, body)
            .unwrap();
        let raw = raw_record(
            CharacterReplicationSnapshot::AUTHENTICATED_HEADER,
            &prefix,
            77,
            &wrong_domain.tag,
            body,
        );
        let error = accept(&raw, &key, &mut NonceWatermark::new()).unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "unexpected domain error: {error}"
        );

        let mut legacy = CharacterReplicationSnapshot::HEADER.to_vec();
        legacy.extend_from_slice(&[0; 24]);
        assert!(accept(&legacy, &key, &mut NonceWatermark::new()).is_err());
        let mut other_kind = bytes.clone();
        other_kind[4] = *voxy_scene::AUTHENTICATED_PREDICTION_HEADER.get(4).unwrap();
        assert!(accept(&other_kind, &key, &mut NonceWatermark::new()).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers canonicalization, truncation, oversize and ack/frame validation"
    )]
    fn authenticated_character_reply_rejects_non_canonical_truncated_and_oversized_frames() {
        let key = key();
        let snapshot = snapshot(5, true);
        let bytes = frame(&snapshot, 2, 4, 88, &key);
        let body = bytes[authenticated_record_overhead(16)..].to_vec();
        let prefix = prefix(2, 4);
        let sign_body = |nonce: u64, body: &[u8]| -> Vec<u8> {
            let mut out = Vec::new();
            write_authenticated_record(
                &mut out,
                AuthenticatedRecordKind::Character,
                &prefix,
                nonce,
                body,
                &key,
                MAX,
            )
            .unwrap();
            out
        };
        assert!(accept(&bytes, &key, &mut NonceWatermark::new()).is_ok());

        for cut in 0..bytes.len() {
            assert!(
                accept(&bytes[..cut], &key, &mut NonceWatermark::new()).is_err(),
                "truncated frame at {cut} must fail"
            );
        }
        let mut reader = bytes.as_slice();
        assert!(
            CharacterReplicationSnapshot::accept_authenticated_reply(
                &mut reader,
                &key,
                &mut NonceWatermark::new(),
                bytes.len() - 1
            )
            .is_err()
        );
        let mut too_small = Vec::new();
        assert!(
            snapshot
                .write_authenticated_frame(&mut too_small, 2, 4, 88, &key, bytes.len() - 1)
                .is_err()
        );
        assert!(too_small.is_empty());

        let mut inconsistent = Vec::new();
        assert!(
            snapshot
                .write_authenticated_frame(&mut inconsistent, 0, 4, 1, &key, MAX)
                .is_err()
        );
        assert!(inconsistent.is_empty());
        assert!(
            snapshot
                .write_authenticated_frame(&mut inconsistent, 2, 6, 1, &key, MAX)
                .is_err()
        );

        let scene_len = u32::from_be_bytes(body[..4].try_into().unwrap()) as usize;
        let aux_offset = 4 + scene_len;
        let aux_len =
            u32::from_be_bytes(body[aux_offset..aux_offset + 4].try_into().unwrap()) as usize;
        let aux_start = aux_offset + 4;
        assert_eq!(aux_start + aux_len, body.len());
        let scene_payload = &body[4..4 + scene_len];
        let aux_payload = &body[aux_start..aux_start + aux_len];
        let make_body = |scene_payload: &[u8], aux_payload: &[u8]| -> Vec<u8> {
            let mut out = Vec::new();
            out.extend_from_slice(&u32::try_from(scene_payload.len()).unwrap().to_be_bytes());
            out.extend_from_slice(scene_payload);
            out.extend_from_slice(&u32::try_from(aux_payload.len()).unwrap().to_be_bytes());
            out.extend_from_slice(aux_payload);
            out
        };

        let mut whitespace = aux_payload.to_vec();
        let brace = whitespace.iter().position(|&byte| byte == b'{').unwrap();
        whitespace.insert(brace + 1, b' ');
        let tampered = sign_body(1, &make_body(scene_payload, &whitespace));
        let error = accept(&tampered, &key, &mut NonceWatermark::new()).unwrap_err();
        assert!(
            error.to_string().contains("canonical"),
            "unexpected auxiliary whitespace error: {error}"
        );

        let duplicated = aux_payload.to_vec();
        let brace = duplicated.iter().position(|&byte| byte == b'{').unwrap();
        let mut aux_dup = duplicated[..=brace].to_vec();
        aux_dup.extend_from_slice(b"\"version\":1,");
        aux_dup.extend_from_slice(&duplicated[brace + 1..]);
        let tampered = sign_body(2, &make_body(scene_payload, &aux_dup));
        assert!(accept(&tampered, &key, &mut NonceWatermark::new()).is_err());

        let mut escaped = scene_payload.to_vec();
        let position = escaped
            .windows(b"player".len())
            .position(|window| window == b"player")
            .expect("scene contains player id");
        escaped.splice(
            position..position + b"player".len(),
            b"play\\u0065r".iter().copied(),
        );
        let tampered = sign_body(3, &make_body(&escaped, aux_payload));
        let error = accept(&tampered, &key, &mut NonceWatermark::new()).unwrap_err();
        assert!(
            error.to_string().contains("canonical"),
            "unexpected scene escape error: {error}"
        );

        let mut raw = raw_record(
            CharacterReplicationSnapshot::AUTHENTICATED_HEADER,
            &prefix,
            4,
            &[0; 32],
            &body,
        );
        raw.truncate(raw.len() - 1);
        assert!(accept(&raw, &key, &mut NonceWatermark::new()).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers scoped character keyed/unkeyed framing, scope/epoch/tamper/replay and canonical body rejection"
    )]
    fn scoped_character_reply_roundtrips_and_rejects_scope_epoch_tamper_replay_and_canonical() {
        let key = key();
        let other = ReplicationKey::from_bytes([0x3d; 32]);
        let snapshot = snapshot(5, true);
        let (sequence, applied_tick) = (2, 5);
        let mut watermark = NonceWatermark::new();
        let mut bytes = Vec::new();
        snapshot
            .write_scoped_authenticated_frame(
                &mut bytes,
                42,
                9,
                sequence,
                applied_tick,
                100,
                &key,
                MAX,
            )
            .unwrap();
        assert!(bytes.starts_with(&voxy_scene::SCOPED_AUTHENTICATED_CHARACTER_HEADER));
        let (epoch, sequence_read, applied_read, decoded) =
            CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
                &mut bytes.as_slice(),
                42,
                9,
                &key,
                &mut watermark,
                MAX,
            )
            .unwrap();
        assert_eq!(
            (epoch, sequence_read, applied_read, decoded.scene.tick),
            (9, 2, 5, 5)
        );
        assert_eq!(watermark.last(), Some(100));

        let error = CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
            &mut bytes.as_slice(),
            42,
            9,
            &key,
            &mut watermark,
            MAX,
        )
        .unwrap_err();
        assert!(error.to_string().contains("replay"), "{error}");
        assert_eq!(watermark.last(), Some(100));

        let mut fresh = NonceWatermark::new();
        let error = CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
            &mut bytes.as_slice(),
            43,
            9,
            &key,
            &mut fresh,
            MAX,
        )
        .unwrap_err();
        assert!(error.to_string().contains("session mismatch"), "{error}");
        let mut fresh = NonceWatermark::new();
        let error = CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
            &mut bytes.as_slice(),
            42,
            10,
            &key,
            &mut fresh,
            MAX,
        )
        .unwrap_err();
        assert!(error.to_string().contains("stale server epoch"), "{error}");
        assert_eq!(fresh.last(), None);
        let mut fresh = NonceWatermark::new();
        assert!(
            CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
                &mut bytes.as_slice(),
                42,
                9,
                &other,
                &mut fresh,
                MAX,
            )
            .is_err()
        );
        assert_eq!(fresh.last(), None);

        let overhead =
            authenticated_record_overhead(AuthenticatedRecordKind::ScopedCharacter.prefix_len());
        let tag_offset = 5 + 32 + 8;
        for (offset, label) in [
            (0, "header"),
            (5, "session"),
            (13, "epoch"),
            (21, "applied sequence"),
            (29, "applied tick"),
            (5 + 32, "nonce"),
            (tag_offset, "tag"),
            (overhead, "payload"),
        ] {
            let mut tampered = bytes.clone();
            tampered[offset] ^= 0x40;
            let mut fresh = NonceWatermark::new();
            assert!(
                CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
                    &mut tampered.as_slice(),
                    42,
                    9,
                    &key,
                    &mut fresh,
                    MAX,
                )
                .is_err(),
                "{label} tamper accepted"
            );
            assert_eq!(fresh.last(), None, "{label} tamper advanced watermark");
        }

        // A correctly signed but non-canonical character body is rejected.
        let mut noncanonical = bytes[overhead..].to_vec();
        // Body: scene length (4) + `VXSS\x01` (5) + scene JSON; skip binary
        // length bytes that may contain `{` values.
        let json_start = 4 + 5;
        let brace = noncanonical[json_start..]
            .iter()
            .position(|&byte| byte == b'{')
            .map(|index| index + json_start)
            .expect("character scene JSON");
        noncanonical.insert(brace + 1, b' ');
        let scene_len = u32::from_be_bytes(noncanonical[..4].try_into().unwrap());
        noncanonical[..4].copy_from_slice(&(scene_len + 1).to_be_bytes());
        let mut family = [0u8; 16];
        family[..8].copy_from_slice(&sequence.to_be_bytes());
        family[8..].copy_from_slice(&applied_tick.to_be_bytes());
        let mut signed = Vec::new();
        write_scoped_record(
            &mut signed,
            ScopedRecord {
                kind: AuthenticatedRecordKind::ScopedCharacter,
                session_id: 42,
                epoch: 9,
                family_prefix: &family,
                payload: &noncanonical,
            },
            101,
            &key,
            MAX,
        )
        .unwrap();
        let error = CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
            &mut signed.as_slice(),
            42,
            9,
            &key,
            &mut NonceWatermark::new(),
            MAX,
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("canonical"),
            "unexpected non-canonical error: {error}"
        );

        // Unkeyed scoped framing round-trips and enforces session/epoch.
        let mut unkeyed = Vec::new();
        snapshot
            .write_scoped_frame(&mut unkeyed, 42, 9, sequence, applied_tick, MAX)
            .unwrap();
        let (epoch, sequence_read, applied_read, decoded) =
            CharacterReplicationSnapshot::accept_scoped_reply(&mut unkeyed.as_slice(), 42, 9, MAX)
                .unwrap();
        assert_eq!(
            (epoch, sequence_read, applied_read, decoded.scene.tick),
            (9, 2, 5, 5)
        );
        let mut stale = Vec::new();
        snapshot
            .write_scoped_frame(&mut stale, 42, 8, sequence, applied_tick, MAX)
            .unwrap();
        assert!(
            CharacterReplicationSnapshot::accept_scoped_reply(&mut stale.as_slice(), 42, 9, MAX,)
                .unwrap_err()
                .to_string()
                .contains("stale server epoch")
        );
        let mut wrong_session = Vec::new();
        snapshot
            .write_scoped_frame(&mut wrong_session, 43, 9, sequence, applied_tick, MAX)
            .unwrap();
        assert!(
            CharacterReplicationSnapshot::accept_scoped_reply(
                &mut wrong_session.as_slice(),
                42,
                9,
                MAX,
            )
            .unwrap_err()
            .to_string()
            .contains("session mismatch")
        );

        // Legacy headers are not accepted by the scoped reader.
        let legacy = frame(&snapshot, sequence, applied_tick, 102, &key);
        assert!(
            CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
                &mut legacy.as_slice(),
                42,
                0,
                &key,
                &mut NonceWatermark::new(),
                MAX,
            )
            .is_err()
        );
    }
}
