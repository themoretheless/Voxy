//! Optional checkpoint wire for runtime mixer overrides.
//!
//! Checkpoints only need the last-sync mixer group/snapshot model when a
//! runtime snapshot override or a group gain trim is active: authored mixer
//! state is already re-derived from the scene on every sync, so an
//! override-free checkpoint stays byte-identical to the legacy wire. The
//! optional `mixer_runtime` field therefore carries the authored model
//! (groups with their hierarchy, gain and root bus; snapshots with their
//! absolute group overrides and default transition duration) plus the runtime
//! snapshot override, the authored selector baseline and the group trims.
//!
//! Restore rebuilds the runtime model from the wire, validates every name,
//! hierarchy link, gain and snapshot reference, recomputes the effective and
//! chain gains from the snapshot selection and trims, and checks each grouped
//! source's saved `mixer_gain` against its group's recomputed chain product.
//! The active `mixer_snapshot` field must equal the runtime override when one
//! is set, otherwise the authored selector.
use super::*;
use crate::audio_scene::{
    AUDIO_MIXER_MAX_GROUP_DEPTH, AUDIO_MIXER_MAX_GROUPS, AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS,
    AUDIO_MIXER_MAX_SNAPSHOTS, AUDIO_MIXER_MAX_TRANSITION_SECONDS, AudioMixerGroupSnapshot,
    AudioMixerSnapshotDefinition, valid_mixer_name,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Optional runtime mixer wire: last-sync model plus runtime overrides.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MixerRuntimeWire {
    groups: Vec<MixerGroupWire>,
    snapshots: Vec<MixerSnapshotWire>,
    /// Authored snapshot selector at the last successful sync.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    authored_snapshot: Option<String>,
    /// Canonical runtime snapshot override (never equal to `authored_snapshot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    snapshot_override: Option<String>,
    /// Runtime multiplicative group gain trims (f32 bits), never `1.0`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    group_overrides: BTreeMap<String, u32>,
}

/// One active mixer group from the last-sync model (f32 gain bits).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MixerGroupWire {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<String>,
    gain: u32,
    bus: u16,
    depth: u8,
}

/// One active mixer snapshot definition from the last-sync model.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MixerSnapshotWire {
    name: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    group_gains: BTreeMap<String, u32>,
    transition_seconds: u32,
}

/// Builds the optional checkpoint wire. `None` whenever no runtime override is
/// active, so override-free and legacy checkpoint JSON stays byte-identical.
pub(super) fn mixer_runtime_wire(runtime: &SceneAudioRuntime) -> Option<MixerRuntimeWire> {
    let model = &runtime.mixer_runtime;
    if model.snapshot_override.is_none() && model.group_overrides.is_empty() {
        return None;
    }
    Some(MixerRuntimeWire {
        groups: model
            .groups
            .iter()
            .map(|group| MixerGroupWire {
                name: group.name.clone(),
                parent: group.parent.clone(),
                gain: group.gain.to_bits(),
                bus: group.bus,
                depth: group.depth,
            })
            .collect(),
        snapshots: model
            .snapshots
            .iter()
            .map(|snapshot| MixerSnapshotWire {
                name: snapshot.name.clone(),
                group_gains: snapshot
                    .group_gains
                    .iter()
                    .map(|(name, gain)| (name.clone(), gain.to_bits()))
                    .collect(),
                transition_seconds: snapshot.transition_seconds.to_bits(),
            })
            .collect(),
        authored_snapshot: model.authored_snapshot.clone(),
        snapshot_override: model.snapshot_override.clone(),
        group_overrides: model
            .group_overrides
            .iter()
            .map(|(name, gain)| (name.clone(), gain.to_bits()))
            .collect(),
    })
}

/// Validates and reconstructs the runtime mixer model from its optional wire.
/// Returns `None` for a legacy wire without runtime overrides.
pub(super) fn restore_mixer_runtime(
    wire: Option<&MixerRuntimeWire>,
    checkpoint_snapshot: Option<&str>,
    max_buses: usize,
) -> Result<Option<MixerRuntimeModel>, GameplayError> {
    let Some(wire) = wire else {
        return Ok(None);
    };
    if wire.groups.is_empty() && wire.snapshots.is_empty() {
        return Err("invalid audio mixer runtime state".into());
    }
    let groups = restore_mixer_groups(wire, max_buses)?;
    let snapshots = restore_mixer_snapshots(wire, &groups)?;
    let authored = wire.authored_snapshot.as_deref();
    if authored.is_some_and(|name| !valid_mixer_name(name) || !snapshot_exists(&snapshots, name)) {
        return Err("invalid audio mixer runtime state".into());
    }
    let override_snapshot = wire.snapshot_override.as_deref();
    if override_snapshot
        .is_some_and(|name| !valid_mixer_name(name) || !snapshot_exists(&snapshots, name))
    {
        return Err("invalid audio mixer runtime state".into());
    }
    // The legacy active-snapshot field must agree with the runtime selection:
    // the override when one is set, otherwise the authored selector.
    let expected_active = override_snapshot.or(authored);
    if checkpoint_snapshot != expected_active {
        return Err("invalid audio mixer runtime state".into());
    }
    let mut group_overrides = BTreeMap::new();
    for (name, bits) in &wire.group_overrides {
        let gain = f32::from_bits(*bits);
        if !valid_mixer_name(name)
            || !groups.iter().any(|group| group.name == *name)
            || !gain.is_finite()
            || !(0.0..=1.0).contains(&gain)
        {
            return Err("invalid audio mixer runtime state".into());
        }
        group_overrides.insert(name.clone(), gain);
    }
    let mut model = MixerRuntimeModel {
        groups,
        snapshots,
        authored_snapshot: wire.authored_snapshot.clone(),
        snapshot_override: wire.snapshot_override.clone(),
        group_overrides,
    };
    model.recompute_gains();
    Ok(Some(model))
}

/// Checks restored grouped sources against the rebuilt runtime model.
pub(super) fn validate_restored_mixer_sources(
    model: &MixerRuntimeModel,
    sources: &[Source],
) -> Result<(), GameplayError> {
    for saved in sources {
        let Some(group_name) = saved.descriptor.mixer_group.as_deref() else {
            continue;
        };
        let Some(group) = model.groups.iter().find(|group| group.name == group_name) else {
            return Err("invalid audio mixer runtime state".into());
        };
        if saved
            .mixer_gain
            .is_none_or(|bits| f32::from_bits(bits).to_bits() != group.chain_gain.to_bits())
        {
            return Err("invalid audio mixer runtime state".into());
        }
    }
    Ok(())
}

fn snapshot_exists(snapshots: &[AudioMixerSnapshotDefinition], name: &str) -> bool {
    snapshots.iter().any(|snapshot| snapshot.name == name)
}

fn restore_mixer_groups(
    wire: &MixerRuntimeWire,
    max_buses: usize,
) -> Result<Vec<AudioMixerGroupSnapshot>, GameplayError> {
    if wire.groups.len() > AUDIO_MIXER_MAX_GROUPS {
        return Err("invalid audio mixer runtime state".into());
    }
    let mut groups: Vec<AudioMixerGroupSnapshot> = Vec::with_capacity(wire.groups.len());
    for saved in &wire.groups {
        let gain = f32::from_bits(saved.gain);
        let valid = valid_mixer_name(&saved.name)
            && gain.is_finite()
            && (0.0..=1.0).contains(&gain)
            && saved.depth >= 1
            && usize::from(saved.depth) <= AUDIO_MIXER_MAX_GROUP_DEPTH
            && usize::from(saved.bus) < max_buses.min(16)
            && saved
                .parent
                .as_deref()
                .is_none_or(|parent| valid_mixer_name(parent) && parent != saved.name)
            && groups.iter().all(|group| group.name != saved.name);
        if !valid {
            return Err("invalid audio mixer runtime state".into());
        }
        groups.push(AudioMixerGroupSnapshot {
            name: saved.name.clone(),
            parent: saved.parent.clone(),
            gain,
            effective_gain: gain,
            chain_gain: gain,
            bus: saved.bus,
            depth: saved.depth,
        });
    }
    for index in 0..groups.len() {
        let Some(parent_name) = groups[index].parent.as_deref() else {
            if groups[index].depth != 1 {
                return Err("invalid audio mixer runtime state".into());
            }
            continue;
        };
        let Some(parent) = groups.iter().find(|group| group.name == parent_name) else {
            return Err("invalid audio mixer runtime state".into());
        };
        if groups[index].depth != parent.depth.saturating_add(1) || groups[index].bus != parent.bus
        {
            return Err("invalid audio mixer runtime state".into());
        }
    }
    groups.sort_by(|left, right| {
        left.depth
            .cmp(&right.depth)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(groups)
}

fn restore_mixer_snapshots(
    wire: &MixerRuntimeWire,
    groups: &[AudioMixerGroupSnapshot],
) -> Result<Vec<AudioMixerSnapshotDefinition>, GameplayError> {
    if wire.snapshots.len() > AUDIO_MIXER_MAX_SNAPSHOTS {
        return Err("invalid audio mixer runtime state".into());
    }
    let mut snapshots: Vec<AudioMixerSnapshotDefinition> = Vec::with_capacity(wire.snapshots.len());
    for saved in &wire.snapshots {
        let transition = f32::from_bits(saved.transition_seconds);
        let valid = valid_mixer_name(&saved.name)
            && transition.is_finite()
            && (0.0..=AUDIO_MIXER_MAX_TRANSITION_SECONDS).contains(&transition)
            && saved.group_gains.len() <= AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS
            && snapshots.iter().all(|existing| existing.name != saved.name);
        if !valid {
            return Err("invalid audio mixer runtime state".into());
        }
        let mut group_gains = BTreeMap::new();
        for (name, bits) in &saved.group_gains {
            let gain = f32::from_bits(*bits);
            if !valid_mixer_name(name)
                || !groups.iter().any(|group| group.name == *name)
                || !gain.is_finite()
                || !(0.0..=1.0).contains(&gain)
            {
                return Err("invalid audio mixer runtime state".into());
            }
            group_gains.insert(name.clone(), gain);
        }
        snapshots.push(AudioMixerSnapshotDefinition {
            name: saved.name.clone(),
            group_gains,
            transition_seconds: transition,
        });
    }
    snapshots.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(snapshots)
}
