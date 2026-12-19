//! Unity-style audio mixer groups and snapshots layered over the 16 scene buses.
//!
//! A [`AudioMixerGroupElement`] (`game.audio-mixer-group.v1`) names a logical
//! gain stage. Root groups own an output `bus` in `0..16`; child groups inherit
//! the root bus and multiply their gain down the chain. Group names are unique,
//! parents are looked up by name (a hierarchy up to [`AUDIO_MIXER_MAX_GROUP_DEPTH`]
//! levels, no cycles, at most [`AUDIO_MIXER_MAX_GROUPS`] descriptors), and only
//! active groups take part in the mix: an active group needs an active ancestor
//! chain, and references from sources/snapshots must name an active group.
//!
//! An [`super::AudioSource`] opts in with its optional `mixer_group` field. Its
//! effective voice gain is `authored gain × product(effective group gains along
//! the chain from its group to the root)` and its output bus is the root group's
//! bus; the legacy `AudioSource::bus` remains validated but no longer routes.
//! Sources without `mixer_group` keep the exact legacy `gain`/`bus` path
//! (`mixer_gain == 1.0`, `output_bus == descriptor.bus`).
//!
//! [`AudioMixerSnapshotElement`] (`game.audio-mixer-snapshot.v1`) overrides named
//! active groups' gains (absolute values in `0..=1`; unlisted groups keep their
//! authored gain). A single active [`AudioMixerSnapshotSelector`]
//! (`game.audio-mixer-snapshot-selector.v1`) selects which snapshot is baked
//! into extraction. Selection is scene-owned: switching the selector and
//! re-extracting changes the mix, and the runtime ramps affected voice gains
//! over the newly selected snapshot's `transition_seconds` (`0..=5 s`, default
//! `0` = immediate, linear `Mixer::ramp_voice_gain`). Bus routing follows the
//! group root and is re-applied without restarting voices.
//!
//! [`AudioMixerDuckElement`] (`game.audio-mixer-duck.v1`) is a sidechain
//! ducking rule between two distinct active groups. A source group counts as
//! active while at least one audible voice (live, unpaused, unmuted source
//! routed to the source group or one of its descendants) exists; the runtime
//! then multiplies the target group's effective gain by `1 - amount` through a
//! linear attack, and returns it to `1.0` through a linear release when the
//! source group falls silent. The factor is combined multiplicatively with
//! the authored gain, snapshot override and runtime trim, is inherited by the
//! target group's descendants through the chain product, and never changes
//! the source group. `amount` is `0..=1` (default `0.5`),
//! `attack_seconds`/`release_seconds` are `0..=5` (defaults `0.1`/`0.3`), and
//! `enabled` defaults to `true` (disabled descriptors are validated but not
//! applied). Names are unique across all `game.audio-mixer-duck.v1`
//! descriptors (at most [`AUDIO_MIXER_MAX_DUCKS`]), including inactive ones;
//! source and target must name existing active groups distinct from each other
//! even for inactive/disabled descriptors. Extraction carries only active,
//! enabled ducks in [`AudioMixerDuckSnapshot`] order sorted by name; the
//! envelope is runtime state advanced by elapsed synchronization time.
//!
//! Validation order: every group/snapshot/selector/duck descriptor is validated
//! structurally for all owners (active or not), names are unique across all
//! descriptors, group parents must exist, cycles and depth are rejected over
//! the full group graph, then active chains, snapshot override keys, selector
//! and duck group references are checked against the active set. Unknown or
//! inactive groups in a snapshot, duck or source, inactive ancestors of active
//! groups, unknown snapshots and duplicate active selectors all fail extraction.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use voxy_scene::{NodeId, SceneGraph};

use super::SceneAudioSnapshot;
use crate::GameplayError;

/// Maximum number of `game.audio-mixer-group.v1` descriptors in one scene
/// (active or inactive).
pub const AUDIO_MIXER_MAX_GROUPS: usize = 32;
/// Maximum number of `game.audio-mixer-snapshot.v1` descriptors in one scene.
pub const AUDIO_MIXER_MAX_SNAPSHOTS: usize = 32;
/// Maximum group-chain length including the group itself (a root has depth 1).
pub const AUDIO_MIXER_MAX_GROUP_DEPTH: usize = 16;
/// Maximum number of `group_gains` override entries in one snapshot.
pub const AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS: usize = 32;
/// Maximum authored snapshot transition duration in seconds.
pub const AUDIO_MIXER_MAX_TRANSITION_SECONDS: f32 = 5.0;
/// Maximum authored duck attack/release duration in seconds.
pub const AUDIO_MIXER_MAX_DUCK_SECONDS: f32 = 5.0;
/// Maximum number of `game.audio-mixer-duck.v1` descriptors in one scene
/// (active or inactive).
pub const AUDIO_MIXER_MAX_DUCKS: usize = 64;
/// Maximum byte length of a mixer group/snapshot name.
pub const AUDIO_MIXER_MAX_NAME_LEN: usize = 128;

fn default_mixer_group_gain() -> f32 {
    1.0
}

fn default_mixer_duck_amount() -> f32 {
    0.5
}

fn default_mixer_duck_attack_seconds() -> f32 {
    0.1
}

fn default_mixer_duck_release_seconds() -> f32 {
    0.3
}

fn default_mixer_duck_enabled() -> bool {
    true
}

/// Whether `name` is a legal mixer group/snapshot name.
pub(crate) fn valid_mixer_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= AUDIO_MIXER_MAX_NAME_LEN
        && !name.chars().any(char::is_control)
}

/// `game.audio-mixer-group.v1`: one node in the mixer group hierarchy.
///
/// `name` is unique across all group descriptors (active or inactive).
/// `parent` optionally names another group; roots must set `bus` in `0..16` and
/// children must not set `bus` (they inherit the root bus). `gain` is the
/// authored linear gain in `0..=1` (default `1.0`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioMixerGroupElement {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default = "default_mixer_group_gain")]
    pub gain: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus: Option<u16>,
}

impl Default for AudioMixerGroupElement {
    fn default() -> Self {
        Self {
            name: String::new(),
            parent: None,
            gain: default_mixer_group_gain(),
            bus: None,
        }
    }
}

impl AudioMixerGroupElement {
    /// Whether the descriptor is structurally valid in isolation (name syntax,
    /// gain bounds, root `bus` presence/range and child `bus` absence). Parent
    /// existence, cycles, depth and active-chain rules are scene-level checks.
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_mixer_name(&self.name)
            && self
                .parent
                .as_deref()
                .is_none_or(|parent| valid_mixer_name(parent) && parent != self.name)
            && self.gain.is_finite()
            && (0.0..=1.0).contains(&self.gain)
            && match (self.parent.is_some(), self.bus) {
                (true, None) => true,
                (false, Some(bus)) => bus < 16,
                _ => false,
            }
    }
}

/// `game.audio-mixer-snapshot.v1`: named overrides for active mixer groups.
///
/// `group_gains` maps an active group name to the absolute gain used while this
/// snapshot is selected (`0..=1`; at most [`AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS`]
/// entries, every key an active group). Groups not listed keep their authored
/// gain. `transition_seconds` is the default bounded ramp duration for switching
/// to this snapshot (`0..=5 s`; `None` means immediate `0`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioMixerSnapshotElement {
    pub name: String,
    #[serde(default)]
    pub group_gains: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_seconds: Option<f32>,
}

impl AudioMixerSnapshotElement {
    /// Whether the descriptor is structurally valid in isolation. Group
    /// existence/activity is a scene-level check.
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_mixer_name(&self.name)
            && self.group_gains.len() <= AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS
            && self.group_gains.iter().all(|(name, gain)| {
                valid_mixer_name(name) && gain.is_finite() && (0.0..=1.0).contains(gain)
            })
            && self.transition_seconds.is_none_or(|seconds| {
                seconds.is_finite() && (0.0..=AUDIO_MIXER_MAX_TRANSITION_SECONDS).contains(&seconds)
            })
    }

    /// Authored transition duration in seconds (`None` / absent deserializes to
    /// the immediate `0.0`).
    #[must_use]
    pub fn transition_duration(&self) -> f32 {
        self.transition_seconds.unwrap_or(0.0)
    }
}

/// `game.audio-mixer-snapshot-selector.v1`: selects one active snapshot.
///
/// At most one active selector is allowed per scene. The selector's `snapshot`
/// must name an active `game.audio-mixer-snapshot.v1` owner; without any active
/// selector the authored group gains apply unchanged.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioMixerSnapshotSelector {
    pub snapshot: String,
}

impl AudioMixerSnapshotSelector {
    /// Whether the selector's snapshot reference is a syntactically legal name.
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_mixer_name(&self.snapshot)
    }
}

/// `game.audio-mixer-duck.v1`: sidechain ducking from one active group to
/// another.
///
/// `name` is unique across all duck descriptors (active or inactive).
/// `source_group` activity (an audible voice routed to it or one of its
/// descendants) drives the target's envelope: the target group's effective
/// gain is multiplied by `1 - amount` through a linear `attack_seconds` ramp
/// and returns to `1.0` through a linear `release_seconds` ramp. `amount` is
/// in `0..=1` (default `0.5`), both durations are in `0..=5 s` (defaults
/// `0.1`/`0.3`; `0` applies immediately), and `enabled` defaults to `true`.
/// `source_group` and `target_group` must be distinct active group names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioMixerDuckElement {
    pub name: String,
    pub source_group: String,
    pub target_group: String,
    #[serde(default = "default_mixer_duck_amount")]
    pub amount: f32,
    #[serde(default = "default_mixer_duck_attack_seconds")]
    pub attack_seconds: f32,
    #[serde(default = "default_mixer_duck_release_seconds")]
    pub release_seconds: f32,
    #[serde(default = "default_mixer_duck_enabled")]
    pub enabled: bool,
}

impl Default for AudioMixerDuckElement {
    fn default() -> Self {
        Self {
            name: String::new(),
            source_group: String::new(),
            target_group: String::new(),
            amount: default_mixer_duck_amount(),
            attack_seconds: default_mixer_duck_attack_seconds(),
            release_seconds: default_mixer_duck_release_seconds(),
            enabled: default_mixer_duck_enabled(),
        }
    }
}

impl AudioMixerDuckElement {
    /// Whether the descriptor is structurally valid in isolation (names,
    /// distinct source/target groups and bounded amount/attack/release).
    /// Group existence/activity and name uniqueness are scene-level checks.
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_mixer_name(&self.name)
            && valid_mixer_name(&self.source_group)
            && valid_mixer_name(&self.target_group)
            && self.source_group != self.target_group
            && self.amount.is_finite()
            && (0.0..=1.0).contains(&self.amount)
            && self.attack_seconds.is_finite()
            && (0.0..=AUDIO_MIXER_MAX_DUCK_SECONDS).contains(&self.attack_seconds)
            && self.release_seconds.is_finite()
            && (0.0..=AUDIO_MIXER_MAX_DUCK_SECONDS).contains(&self.release_seconds)
    }
}

/// Active, enabled sidechain duck carried by extraction.
///
/// The runtime keeps a deterministic linear envelope `level` in `0..=1` per
/// duck (`0` = no duck, `1` = full `amount`). Its factor is
/// `1 - amount * level`; the target group's effective gain is multiplied by
/// the product of all duck factors targeting that group (multiple ducks
/// combine multiplicatively), and descendants inherit the target's factor
/// through the ordinary chain product. The source group and its ancestors
/// are unaffected. `attack_seconds` is the linear time for `level` to reach
/// `1` from `0` while the source group is active; `release_seconds` is the
/// linear time to return to `0`; both `0` apply immediately.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioMixerDuckSnapshot {
    pub name: String,
    pub source_group: String,
    pub target_group: String,
    pub amount: f32,
    pub attack_seconds: f32,
    pub release_seconds: f32,
}

/// Resolved state of one active mixer group carried by extraction.
///
/// `gain` is the authored gain; `effective_gain` is the gain after the selected
/// snapshot's override (if any); `chain_gain` is the product of effective gains
/// from this group up to and including the root; `bus` is the root output bus
/// inherited by every member of the chain; `depth` is the chain length (a root
/// is `1`).
#[derive(Clone, Debug, PartialEq)]
pub struct AudioMixerGroupSnapshot {
    pub name: String,
    pub parent: Option<String>,
    pub gain: f32,
    pub effective_gain: f32,
    pub chain_gain: f32,
    pub bus: u16,
    pub depth: u8,
}

/// Resolved state of one active mixer snapshot carried by extraction.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioMixerSnapshotDefinition {
    pub name: String,
    pub group_gains: BTreeMap<String, f32>,
    /// `transition_seconds` resolved to `0.0` when absent.
    pub transition_seconds: f32,
}

/// Currently selected active snapshot from extraction.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioMixerSnapshotSelection {
    pub snapshot: String,
    /// Bounded linear ramp duration in seconds (`0.0` = immediate).
    pub transition_seconds: f32,
}

/// Active-group view used while extracting sources.
pub(super) struct ResolvedMixer {
    pub(super) groups: Vec<AudioMixerGroupSnapshot>,
    pub(super) snapshots: Vec<AudioMixerSnapshotDefinition>,
    pub(super) selection: Option<AudioMixerSnapshotSelection>,
    pub(super) ducks: Vec<AudioMixerDuckSnapshot>,
    active_by_name: HashMap<String, (f32, u16)>,
    known_group_names: HashSet<String>,
}

impl ResolvedMixer {
    /// Resolves one source's `mixer_group` to `(chain_gain, root_bus)` or the
    /// legacy `(1.0, legacy_bus)` when ungrouped. Unknown and inactive group
    /// names are distinct authoring errors.
    pub(super) fn source_routing(
        &self,
        mixer_group: Option<&str>,
        legacy_bus: u16,
    ) -> Result<(f32, u16), GameplayError> {
        let Some(name) = mixer_group else {
            return Ok((1.0, legacy_bus));
        };
        if let Some((gain, bus)) = self.active_by_name.get(name) {
            return Ok((*gain, *bus));
        }
        if self.known_group_names.contains(name) {
            return Err(
                format!("audio source references inactive audio mixer group {name:?}").into(),
            );
        }
        Err(format!("audio source references unknown audio mixer group {name:?}").into())
    }
}

/// Validates every mixer group/snapshot/selector descriptor in `scene` and
/// resolves the active group hierarchy with the selected snapshot's overrides
/// applied. See the module docs for the exact validation order.
#[expect(
    clippy::too_many_lines,
    reason = "one ordered pass validates groups, snapshots, selectors and active chains"
)]
pub(super) fn resolve_mixer(scene: &SceneGraph) -> Result<ResolvedMixer, GameplayError> {
    let mut raw_groups: Vec<(NodeId, AudioMixerGroupElement)> = Vec::new();
    for (owner, descriptor) in scene.components::<AudioMixerGroupElement>() {
        if !descriptor.valid() {
            return Err(
                format!("invalid game.audio-mixer-group.v1 descriptor on {owner:?}").into(),
            );
        }
        raw_groups.push((owner, descriptor.clone()));
    }
    if raw_groups.len() > AUDIO_MIXER_MAX_GROUPS {
        return Err("audio mixer group capacity exceeded".into());
    }
    let mut group_index: HashMap<String, usize> = HashMap::new();
    for (index, (_, descriptor)) in raw_groups.iter().enumerate() {
        if group_index.insert(descriptor.name.clone(), index).is_some() {
            return Err(format!("duplicate audio mixer group name {:?}", descriptor.name).into());
        }
    }
    for (_, descriptor) in &raw_groups {
        if let Some(parent) = &descriptor.parent
            && !group_index.contains_key(parent)
        {
            return Err(format!("unknown audio mixer group parent {parent:?}").into());
        }
    }
    // Cycles and depth over the complete (active + inactive) group graph.
    let mut depths = vec![0_usize; raw_groups.len()];
    for index in 0..raw_groups.len() {
        let mut cursor = index;
        let mut seen = HashSet::new();
        let mut depth = 0_usize;
        loop {
            if !seen.insert(cursor) {
                return Err("audio mixer group cycle detected".into());
            }
            depth += 1;
            if depth > AUDIO_MIXER_MAX_GROUP_DEPTH {
                return Err("audio mixer group hierarchy exceeds maximum depth".into());
            }
            match raw_groups[cursor].1.parent.as_deref() {
                Some(parent) => cursor = group_index[parent],
                None => break,
            }
        }
        depths[index] = depth;
    }
    let mut group_active = vec![false; raw_groups.len()];
    for (index, (owner, _)) in raw_groups.iter().enumerate() {
        group_active[index] = scene.active_in_hierarchy(*owner)?;
    }
    for index in 0..raw_groups.len() {
        if !group_active[index] {
            continue;
        }
        let mut cursor = index;
        loop {
            if !group_active[cursor] {
                return Err(format!(
                    "audio mixer group {:?} has an inactive ancestor",
                    raw_groups[index].1.name
                )
                .into());
            }
            match raw_groups[cursor].1.parent.as_deref() {
                Some(parent) => cursor = group_index[parent],
                None => break,
            }
        }
    }

    let mut raw_snapshots: Vec<(NodeId, AudioMixerSnapshotElement)> = Vec::new();
    for (owner, descriptor) in scene.components::<AudioMixerSnapshotElement>() {
        if !descriptor.valid() {
            return Err(
                format!("invalid game.audio-mixer-snapshot.v1 descriptor on {owner:?}").into(),
            );
        }
        raw_snapshots.push((owner, descriptor.clone()));
    }
    if raw_snapshots.len() > AUDIO_MIXER_MAX_SNAPSHOTS {
        return Err("audio mixer snapshot capacity exceeded".into());
    }
    let mut snapshot_index: HashMap<String, usize> = HashMap::new();
    for (index, (_, descriptor)) in raw_snapshots.iter().enumerate() {
        if snapshot_index
            .insert(descriptor.name.clone(), index)
            .is_some()
        {
            return Err(
                format!("duplicate audio mixer snapshot name {:?}", descriptor.name).into(),
            );
        }
    }
    let mut snapshot_active = vec![false; raw_snapshots.len()];
    for (index, (owner, _)) in raw_snapshots.iter().enumerate() {
        snapshot_active[index] = scene.active_in_hierarchy(*owner)?;
    }
    for (_, descriptor) in &raw_snapshots {
        for group_name in descriptor.group_gains.keys() {
            match group_index.get(group_name) {
                None => {
                    return Err(format!(
                        "unknown audio mixer group {group_name:?} in audio mixer snapshot {:?}",
                        descriptor.name
                    )
                    .into());
                }
                Some(&group) if !group_active[group] => {
                    return Err(format!(
                        "inactive audio mixer group {group_name:?} in audio mixer snapshot {:?}",
                        descriptor.name
                    )
                    .into());
                }
                Some(_) => {}
            }
        }
    }

    let mut raw_selectors: Vec<(NodeId, AudioMixerSnapshotSelector)> = Vec::new();
    for (owner, descriptor) in scene.components::<AudioMixerSnapshotSelector>() {
        if !descriptor.valid() {
            return Err(format!(
                "invalid game.audio-mixer-snapshot-selector.v1 descriptor on {owner:?}"
            )
            .into());
        }
        raw_selectors.push((owner, descriptor.clone()));
    }
    for (_, selector) in &raw_selectors {
        if !snapshot_index.contains_key(&selector.snapshot) {
            return Err(format!("unknown audio mixer snapshot {:?}", selector.snapshot).into());
        }
    }
    let mut active_selector: Option<&AudioMixerSnapshotSelector> = None;
    for (owner, selector) in &raw_selectors {
        if scene.active_in_hierarchy(*owner)? {
            if active_selector.is_some() {
                return Err("multiple active audio mixer snapshot selectors".into());
            }
            active_selector = Some(selector);
        }
    }
    let selection = match active_selector {
        None => None,
        Some(selector) => {
            let index = snapshot_index[&selector.snapshot];
            if !snapshot_active[index] {
                return Err(format!(
                    "audio mixer selector references inactive snapshot {:?}",
                    selector.snapshot
                )
                .into());
            }
            let descriptor = &raw_snapshots[index].1;
            Some(AudioMixerSnapshotSelection {
                snapshot: selector.snapshot.clone(),
                transition_seconds: descriptor.transition_duration(),
            })
        }
    };
    let overrides: Option<&BTreeMap<String, f32>> = selection.as_ref().map(|selection| {
        &raw_snapshots[snapshot_index[&selection.snapshot]]
            .1
            .group_gains
    });

    let mut raw_ducks: Vec<(NodeId, AudioMixerDuckElement)> = Vec::new();
    for (owner, descriptor) in scene.components::<AudioMixerDuckElement>() {
        if !descriptor.valid() {
            return Err(format!("invalid game.audio-mixer-duck.v1 descriptor on {owner:?}").into());
        }
        raw_ducks.push((owner, descriptor.clone()));
    }
    if raw_ducks.len() > AUDIO_MIXER_MAX_DUCKS {
        return Err("audio mixer duck capacity exceeded".into());
    }
    let mut duck_names: HashSet<String> = HashSet::new();
    for (_, descriptor) in &raw_ducks {
        if !duck_names.insert(descriptor.name.clone()) {
            return Err(format!("duplicate audio mixer duck name {:?}", descriptor.name).into());
        }
    }
    let mut duck_active = vec![false; raw_ducks.len()];
    for (index, (owner, _)) in raw_ducks.iter().enumerate() {
        duck_active[index] = scene.active_in_hierarchy(*owner)?;
    }
    // Group references are validated for every descriptor (like snapshots and
    // sources), including inactive owners and `enabled: false` ducks.
    for (_, descriptor) in &raw_ducks {
        for group_name in [&descriptor.source_group, &descriptor.target_group] {
            match group_index.get(group_name) {
                None => {
                    return Err(format!(
                        "unknown audio mixer group {group_name:?} in audio mixer duck {:?}",
                        descriptor.name
                    )
                    .into());
                }
                Some(&group) if !group_active[group] => {
                    return Err(format!(
                        "inactive audio mixer group {group_name:?} in audio mixer duck {:?}",
                        descriptor.name
                    )
                    .into());
                }
                Some(_) => {}
            }
        }
    }
    let mut ducks: Vec<AudioMixerDuckSnapshot> = raw_ducks
        .iter()
        .enumerate()
        .filter(|(index, (_, descriptor))| duck_active[*index] && descriptor.enabled)
        .map(|(_, (_, descriptor))| AudioMixerDuckSnapshot {
            name: descriptor.name.clone(),
            source_group: descriptor.source_group.clone(),
            target_group: descriptor.target_group.clone(),
            amount: descriptor.amount,
            attack_seconds: descriptor.attack_seconds,
            release_seconds: descriptor.release_seconds,
        })
        .collect();
    ducks.sort_by(|left, right| left.name.cmp(&right.name));

    let mut effective_gains = vec![0.0_f32; raw_groups.len()];
    let mut chain_gains = vec![0.0_f32; raw_groups.len()];
    let mut root_buses = vec![0_u16; raw_groups.len()];
    for index in 0..raw_groups.len() {
        if !group_active[index] {
            continue;
        }
        let descriptor = &raw_groups[index].1;
        effective_gains[index] = overrides
            .and_then(|map| map.get(&descriptor.name).copied())
            .unwrap_or(descriptor.gain);
        let (chain, bus) = {
            let mut chain = 1.0_f32;
            let mut cursor = index;
            loop {
                let cursor_descriptor = &raw_groups[cursor].1;
                let effective = overrides
                    .and_then(|map| map.get(&cursor_descriptor.name).copied())
                    .unwrap_or(cursor_descriptor.gain);
                chain *= effective;
                match cursor_descriptor.parent.as_deref() {
                    Some(parent) => cursor = group_index[parent],
                    None => break (chain, cursor_descriptor.bus.unwrap_or(0)),
                }
            }
        };
        chain_gains[index] = chain;
        root_buses[index] = bus;
    }

    let mut groups: Vec<AudioMixerGroupSnapshot> = (0..raw_groups.len())
        .filter(|&index| group_active[index])
        .map(|index| AudioMixerGroupSnapshot {
            name: raw_groups[index].1.name.clone(),
            parent: raw_groups[index].1.parent.clone(),
            gain: raw_groups[index].1.gain,
            effective_gain: effective_gains[index],
            chain_gain: chain_gains[index],
            bus: root_buses[index],
            depth: u8::try_from(depths[index]).unwrap_or(u8::MAX),
        })
        .collect();
    groups.sort_by(|left, right| {
        left.depth
            .cmp(&right.depth)
            .then_with(|| left.name.cmp(&right.name))
    });
    let mut snapshots: Vec<AudioMixerSnapshotDefinition> = raw_snapshots
        .iter()
        .enumerate()
        .filter(|(index, _)| snapshot_active[*index])
        .map(|(_, (_, descriptor))| AudioMixerSnapshotDefinition {
            name: descriptor.name.clone(),
            group_gains: descriptor.group_gains.clone(),
            transition_seconds: descriptor.transition_duration(),
        })
        .collect();
    snapshots.sort_by(|left, right| left.name.cmp(&right.name));

    let active_by_name = (0..raw_groups.len())
        .filter(|&index| group_active[index])
        .map(|index| {
            (
                raw_groups[index].1.name.clone(),
                (chain_gains[index], root_buses[index]),
            )
        })
        .collect();
    let known_group_names = raw_groups
        .iter()
        .map(|(_, descriptor)| descriptor.name.clone())
        .collect();
    Ok(ResolvedMixer {
        groups,
        snapshots,
        selection,
        ducks,
        active_by_name,
        known_group_names,
    })
}

/// Validates the mixer metadata carried by a [`SceneAudioSnapshot`] and its
/// consistency with every source's precomputed `mixer_gain` / `output_bus`.
/// This is the runtime-side gate for host-built snapshots: extraction already
/// produced a consistent snapshot, so any failure here means the snapshot was
/// forged, edited or built by an older/incompatible caller.
#[expect(
    clippy::too_many_lines,
    reason = "re-derives group chains and per-source gain/bus consistency in one gate"
)]
pub(crate) fn validate_snapshot_mixer(snapshot: &SceneAudioSnapshot) -> Result<(), GameplayError> {
    if snapshot.mixer_groups.len() > AUDIO_MIXER_MAX_GROUPS
        || snapshot.mixer_snapshots.len() > AUDIO_MIXER_MAX_SNAPSHOTS
        || snapshot.mixer_ducks.len() > AUDIO_MIXER_MAX_DUCKS
    {
        return Err("invalid scene audio mixer state".into());
    }
    let mut groups: HashMap<&str, &AudioMixerGroupSnapshot> = HashMap::new();
    for group in &snapshot.mixer_groups {
        let structurally_valid = valid_mixer_name(&group.name)
            && group.gain.is_finite()
            && (0.0..=1.0).contains(&group.gain)
            && group.effective_gain.is_finite()
            && (0.0..=1.0).contains(&group.effective_gain)
            && group.chain_gain.is_finite()
            && (0.0..=1.0).contains(&group.chain_gain)
            && group.depth >= 1
            && usize::from(group.depth) <= AUDIO_MIXER_MAX_GROUP_DEPTH;
        if !structurally_valid || groups.insert(group.name.as_str(), group).is_some() {
            return Err("invalid scene audio mixer state".into());
        }
    }
    for group in &snapshot.mixer_groups {
        match &group.parent {
            Some(parent) => {
                let Some(parent_group) = groups.get(parent.as_str()) else {
                    return Err("invalid scene audio mixer state".into());
                };
                if group.parent.as_deref() == Some(group.name.as_str())
                    || group.depth != parent_group.depth.saturating_add(1)
                    || group.bus != parent_group.bus
                {
                    return Err("invalid scene audio mixer state".into());
                }
            }
            None => {
                if group.depth != 1 || group.bus >= 16 {
                    return Err("invalid scene audio mixer state".into());
                }
            }
        }
    }
    let mut duck_names: HashSet<&str> = HashSet::new();
    for duck in &snapshot.mixer_ducks {
        let structurally_valid = valid_mixer_name(&duck.name)
            && valid_mixer_name(&duck.source_group)
            && valid_mixer_name(&duck.target_group)
            && duck.source_group != duck.target_group
            && groups.contains_key(duck.source_group.as_str())
            && groups.contains_key(duck.target_group.as_str())
            && duck.amount.is_finite()
            && (0.0..=1.0).contains(&duck.amount)
            && duck.attack_seconds.is_finite()
            && (0.0..=AUDIO_MIXER_MAX_DUCK_SECONDS).contains(&duck.attack_seconds)
            && duck.release_seconds.is_finite()
            && (0.0..=AUDIO_MIXER_MAX_DUCK_SECONDS).contains(&duck.release_seconds);
        if !structurally_valid || !duck_names.insert(duck.name.as_str()) {
            return Err("invalid scene audio mixer state".into());
        }
    }
    let mut snapshots: HashMap<&str, &AudioMixerSnapshotDefinition> = HashMap::new();
    for definition in &snapshot.mixer_snapshots {
        let structurally_valid = valid_mixer_name(&definition.name)
            && definition.group_gains.len() <= AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS
            && definition.transition_seconds.is_finite()
            && (0.0..=AUDIO_MIXER_MAX_TRANSITION_SECONDS).contains(&definition.transition_seconds)
            && definition.group_gains.iter().all(|(name, gain)| {
                valid_mixer_name(name)
                    && groups.contains_key(name.as_str())
                    && gain.is_finite()
                    && (0.0..=1.0).contains(gain)
            });
        if !structurally_valid
            || snapshots
                .insert(definition.name.as_str(), definition)
                .is_some()
        {
            return Err("invalid scene audio mixer state".into());
        }
    }
    let overrides: Option<&BTreeMap<String, f32>> = match &snapshot.mixer_selection {
        None => None,
        Some(selection) => {
            if !valid_mixer_name(&selection.snapshot)
                || !selection.transition_seconds.is_finite()
                || !(0.0..=AUDIO_MIXER_MAX_TRANSITION_SECONDS)
                    .contains(&selection.transition_seconds)
            {
                return Err("invalid scene audio mixer state".into());
            }
            let Some(definition) = snapshots.get(selection.snapshot.as_str()) else {
                return Err("invalid scene audio mixer state".into());
            };
            if definition.transition_seconds.to_bits() != selection.transition_seconds.to_bits() {
                return Err("invalid scene audio mixer state".into());
            }
            Some(&definition.group_gains)
        }
    };
    let mut chain_by_name: HashMap<&str, f32> = HashMap::new();
    for group in &snapshot.mixer_groups {
        let expected_effective = overrides
            .and_then(|map| map.get(&group.name).copied())
            .unwrap_or(group.gain);
        if expected_effective.to_bits() != group.effective_gain.to_bits() {
            return Err("invalid scene audio mixer state".into());
        }
        let mut chain = 1.0_f32;
        let mut cursor = group;
        let mut steps = 0_usize;
        loop {
            let effective = overrides
                .and_then(|map| map.get(&cursor.name).copied())
                .unwrap_or(cursor.gain);
            chain *= effective;
            steps += 1;
            if steps > AUDIO_MIXER_MAX_GROUP_DEPTH {
                return Err("invalid scene audio mixer state".into());
            }
            match &cursor.parent {
                Some(parent) => {
                    let Some(next) = groups.get(parent.as_str()) else {
                        return Err("invalid scene audio mixer state".into());
                    };
                    cursor = next;
                }
                None => break,
            }
        }
        if chain.to_bits() != group.chain_gain.to_bits() {
            return Err("invalid scene audio mixer state".into());
        }
        chain_by_name.insert(group.name.as_str(), chain);
    }
    for source in &snapshot.sources {
        if !source.mixer_gain.is_finite() || !(0.0..=1.0).contains(&source.mixer_gain) {
            return Err("invalid scene audio mixer state".into());
        }
        match source.descriptor.mixer_group.as_deref() {
            None => {
                if source.mixer_gain != 1.0 || source.output_bus != source.descriptor.bus {
                    return Err("invalid scene audio mixer state".into());
                }
            }
            Some(name) => {
                let Some(group) = groups.get(name) else {
                    return Err("invalid scene audio mixer state".into());
                };
                let Some(chain) = chain_by_name.get(name) else {
                    return Err("invalid scene audio mixer state".into());
                };
                if source.mixer_gain.to_bits() != chain.to_bits() || source.output_bus != group.bus
                {
                    return Err("invalid scene audio mixer state".into());
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AudioSource;
    use voxy_scene::Transform;

    fn spawn(scene: &mut SceneGraph) -> NodeId {
        scene.spawn(None, Transform::default()).unwrap()
    }

    fn group(
        name: &str,
        parent: Option<&str>,
        gain: f32,
        bus: Option<u16>,
    ) -> AudioMixerGroupElement {
        AudioMixerGroupElement {
            name: name.into(),
            parent: parent.map(str::to_owned),
            gain,
            bus,
        }
    }

    fn snapshot(
        name: &str,
        gains: &[(&str, f32)],
        transition: Option<f32>,
    ) -> AudioMixerSnapshotElement {
        AudioMixerSnapshotElement {
            name: name.into(),
            group_gains: gains
                .iter()
                .map(|(name, gain)| ((*name).into(), *gain))
                .collect(),
            transition_seconds: transition,
        }
    }

    fn duck(
        name: &str,
        source_group: &str,
        target_group: &str,
        amount: f32,
        attack_seconds: f32,
        release_seconds: f32,
    ) -> AudioMixerDuckElement {
        AudioMixerDuckElement {
            name: name.into(),
            source_group: source_group.into(),
            target_group: target_group.into(),
            amount,
            attack_seconds,
            release_seconds,
            enabled: true,
        }
    }

    fn duck_scene() -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(4);
        let voice = spawn(&mut scene);
        let music = spawn(&mut scene);
        let duck_node = spawn(&mut scene);
        scene
            .insert_component(voice, group("voice", None, 1.0, Some(0)))
            .unwrap();
        scene
            .insert_component(music, group("music", None, 0.75, Some(1)))
            .unwrap();
        (scene, duck_node)
    }

    fn source(gain: f32, bus: u16, mixer_group: Option<&str>) -> AudioSource {
        AudioSource {
            asset: "tone".into(),
            import_settings: None,
            bus,
            gain,
            looping: true,
            spatial: false,
            near: 1.0,
            far: 5.0,
            reverb_send: 1.0,
            mixer_group: mixer_group.map(str::to_owned),
            ..Default::default()
        }
    }

    fn extract_err(scene: &SceneGraph, max_sources: usize) -> String {
        crate::extract_scene_audio(scene, max_sources)
            .expect_err("extraction should fail")
            .to_string()
    }

    #[test]
    fn mixer_group_and_snapshot_descriptors_default_and_bound_their_fields() {
        let defaults: AudioMixerGroupElement = serde_json::from_str(r#"{"name":"master","bus":0}"#)
            .expect("root group serde defaults");
        assert_eq!(defaults.gain, 1.0);
        assert_eq!(defaults.parent, None);
        assert_eq!(defaults.bus, Some(0));
        assert!(defaults.valid());
        assert!(
            serde_json::from_str::<AudioMixerGroupElement>(r#"{"name":"child","parent":"master"}"#)
                .unwrap()
                .valid()
        );
        assert!(
            !serde_json::from_str::<AudioMixerGroupElement>(
                r#"{"name":"child","parent":"master","bus":0}"#
            )
            .unwrap()
            .valid()
        );
        assert!(
            !serde_json::from_str::<AudioMixerGroupElement>(r#"{"name":"root"}"#)
                .unwrap()
                .valid()
        );
        assert!(
            !serde_json::from_str::<AudioMixerGroupElement>(r#"{"name":"root","bus":16}"#)
                .unwrap()
                .valid()
        );
        assert!(
            !serde_json::from_str::<AudioMixerGroupElement>(
                r#"{"name":"root","bus":0,"gain":1.5}"#
            )
            .unwrap()
            .valid()
        );
        assert!(
            !serde_json::from_str::<AudioMixerGroupElement>(r#"{"name":"","bus":0}"#)
                .unwrap()
                .valid()
        );
        assert!(!group("self", Some("self"), 1.0, None).valid());
        assert!(!group("bad\nname", None, 1.0, Some(0)).valid());

        let snap: AudioMixerSnapshotElement =
            serde_json::from_str(r#"{"name":"duck"}"#).expect("snapshot serde defaults");
        assert!(snap.group_gains.is_empty());
        assert_eq!(snap.transition_seconds, None);
        assert_eq!(snap.transition_duration(), 0.0);
        assert!(snap.valid());
        assert!(snapshot("late", &[], Some(5.0)).valid());
        assert!(!snapshot("late", &[], Some(5.01)).valid());
        assert!(!snapshot("late", &[], Some(-0.01)).valid());
        assert!(!snapshot("late", &[("music", 1.5)], None).valid());
        assert!(!snapshot("", &[], None).valid());
        let too_many: Vec<(String, f32)> = (0..=AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS)
            .map(|i| (format!("g{i}"), 1.0))
            .collect();
        let mut over = snapshot("over", &[], None);
        over.group_gains = too_many.into_iter().collect();
        assert!(!over.valid());
        assert!(!AudioMixerSnapshotSelector::default().valid());
        assert!(
            AudioMixerSnapshotSelector {
                snapshot: "duck".into()
            }
            .valid()
        );
        assert!(serde_json::from_str::<AudioMixerSnapshotSelector>(r"{}").is_err());
        // Exact schema-sample JSON used by the editor catalog.
        assert_eq!(
            serde_json::to_value(group("master", None, 1.0, Some(0))).unwrap(),
            serde_json::json!({"name": "master", "gain": 1.0, "bus": 0})
        );
        assert_eq!(
            serde_json::to_value(snapshot("combat", &[("music", 0.375)], Some(1.0))).unwrap(),
            serde_json::json!({
                "name": "combat",
                "group_gains": {"music": 0.375},
                "transition_seconds": 1.0
            })
        );
        assert_eq!(
            serde_json::to_value(AudioMixerSnapshotSelector {
                snapshot: "combat".into()
            })
            .unwrap(),
            serde_json::json!({"snapshot": "combat"})
        );
        assert!(
            serde_json::from_str::<AudioMixerSnapshotSelector>(r#"{"snapshot":"duck","extra":1}"#)
                .is_err()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers every mixer group hierarchy validation rule in one fixture sequence"
    )]
    fn mixer_group_hierarchy_validation_rejects_unknown_duplicate_cycle_depth_capacity_and_inactive()
     {
        // Duplicate names across owners (active or not).
        let mut scene = SceneGraph::new(4);
        let a = spawn(&mut scene);
        let b = spawn(&mut scene);
        scene
            .insert_component(a, group("dup", None, 1.0, Some(0)))
            .unwrap();
        scene
            .insert_component(b, group("dup", None, 1.0, Some(1)))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("duplicate audio mixer group name"));

        // Unknown parent.
        let mut scene = SceneGraph::new(3);
        let a = spawn(&mut scene);
        scene
            .insert_component(a, group("child", Some("ghost"), 1.0, None))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("unknown audio mixer group parent"));

        // Two-node cycle and a self-parent (structural validation).
        let mut scene = SceneGraph::new(4);
        let a = spawn(&mut scene);
        let b = spawn(&mut scene);
        scene
            .insert_component(a, group("a", Some("b"), 1.0, None))
            .unwrap();
        scene
            .insert_component(b, group("b", Some("a"), 1.0, None))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("cycle"));
        let mut scene = SceneGraph::new(2);
        let a = spawn(&mut scene);
        scene
            .insert_component(a, group("a", Some("a"), 1.0, None))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("game.audio-mixer-group.v1"));

        // Depth 16 is accepted, depth 17 is rejected.
        let mut scene = SceneGraph::new(20);
        let source_node = spawn(&mut scene);
        scene
            .insert_component(source_node, source(1.0, 0, Some("g15")))
            .unwrap();
        for depth in 0..16 {
            let node = spawn(&mut scene);
            let name = format!("g{depth}");
            let parent = (depth > 0).then(|| format!("g{}", depth - 1));
            scene
                .insert_component(
                    node,
                    group(&name, parent.as_deref(), 1.0, (depth == 0).then_some(0)),
                )
                .unwrap();
        }
        let deep = crate::extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(deep.mixer_groups.len(), 16);
        assert_eq!(deep.mixer_groups.last().unwrap().depth, 16);
        let extra = spawn(&mut scene);
        scene
            .insert_component(extra, group("g16", Some("g15"), 1.0, None))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("maximum depth"));

        // Capacity: 32 groups accepted, 33 rejected.
        let mut scene = SceneGraph::new(36);
        for index in 0..32 {
            let node = spawn(&mut scene);
            scene
                .insert_component(node, group(&format!("r{index}"), None, 1.0, Some(0)))
                .unwrap();
        }
        assert_eq!(
            crate::extract_scene_audio(&scene, 1)
                .unwrap()
                .mixer_groups
                .len(),
            32
        );
        let overflow = spawn(&mut scene);
        scene
            .insert_component(overflow, group("r32", None, 1.0, Some(0)))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("capacity"));

        // Active child under an inactive parent.
        let mut scene = SceneGraph::new(4);
        let source_node = spawn(&mut scene);
        let root = spawn(&mut scene);
        let child = spawn(&mut scene);
        scene
            .insert_component(source_node, source(1.0, 0, Some("child")))
            .unwrap();
        scene
            .insert_component(root, group("root", None, 1.0, Some(0)))
            .unwrap();
        scene
            .insert_component(child, group("child", Some("root"), 1.0, None))
            .unwrap();
        scene.set_active(root, false).unwrap();
        assert!(extract_err(&scene, 1).contains("inactive ancestor"));
        // Inactive groups are not part of the extracted mixer.
        let mut scene = SceneGraph::new(2);
        let root = spawn(&mut scene);
        scene
            .insert_component(root, group("root", None, 1.0, Some(0)))
            .unwrap();
        scene.set_active(root, false).unwrap();
        let empty = crate::extract_scene_audio(&scene, 1).unwrap();
        assert!(empty.mixer_groups.is_empty());

        // Unknown and inactive group references from a source are distinct errors.
        let mut scene = SceneGraph::new(3);
        let source_node = spawn(&mut scene);
        scene
            .insert_component(source_node, source(1.0, 0, Some("ghost")))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("unknown audio mixer group"));
        let mut scene = SceneGraph::new(3);
        let source_node = spawn(&mut scene);
        let root = spawn(&mut scene);
        scene
            .insert_component(source_node, source(1.0, 0, Some("root")))
            .unwrap();
        scene
            .insert_component(root, group("root", None, 1.0, Some(0)))
            .unwrap();
        scene.set_active(root, false).unwrap();
        assert!(extract_err(&scene, 1).contains("inactive audio mixer group"));

        // An inactive source must still reference an existing active group.
        let mut scene = SceneGraph::new(3);
        let source_node = spawn(&mut scene);
        let root = spawn(&mut scene);
        scene
            .insert_component(source_node, source(1.0, 0, Some("root")))
            .unwrap();
        scene
            .insert_component(root, group("root", None, 1.0, Some(0)))
            .unwrap();
        scene.set_active(source_node, false).unwrap();
        assert_eq!(
            crate::extract_scene_audio(&scene, 1).unwrap().sources.len(),
            1
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers snapshot and selector validation rules in one fixture sequence"
    )]
    fn snapshot_and_selector_validation_rejects_unknown_inactive_duplicates_and_conflicts() {
        // Duplicate snapshot names.
        let mut scene = SceneGraph::new(4);
        let a = spawn(&mut scene);
        let b = spawn(&mut scene);
        scene
            .insert_component(a, snapshot("dup", &[], None))
            .unwrap();
        scene
            .insert_component(b, snapshot("dup", &[], None))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("duplicate audio mixer snapshot name"));

        // Unknown group in a snapshot override.
        let mut scene = SceneGraph::new(4);
        let snap = spawn(&mut scene);
        scene
            .insert_component(snap, snapshot("s", &[("ghost", 0.5)], None))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("unknown audio mixer group"));

        // Inactive group in a snapshot override.
        let mut scene = SceneGraph::new(4);
        let root = spawn(&mut scene);
        let snap = spawn(&mut scene);
        scene
            .insert_component(root, group("root", None, 1.0, Some(0)))
            .unwrap();
        scene
            .insert_component(snap, snapshot("s", &[("root", 0.5)], None))
            .unwrap();
        scene.set_active(root, false).unwrap();
        assert!(extract_err(&scene, 1).contains("inactive audio mixer group"));

        // Unknown snapshot from a selector, and two active selectors.
        let mut scene = SceneGraph::new(3);
        let sel = spawn(&mut scene);
        scene
            .insert_component(
                sel,
                AudioMixerSnapshotSelector {
                    snapshot: "ghost".into(),
                },
            )
            .unwrap();
        assert!(extract_err(&scene, 1).contains("unknown audio mixer snapshot"));

        let mut scene = SceneGraph::new(5);
        let s1 = spawn(&mut scene);
        let s2 = spawn(&mut scene);
        let sel1 = spawn(&mut scene);
        let sel2 = spawn(&mut scene);
        scene
            .insert_component(s1, snapshot("one", &[], None))
            .unwrap();
        scene
            .insert_component(s2, snapshot("two", &[], None))
            .unwrap();
        scene
            .insert_component(
                sel1,
                AudioMixerSnapshotSelector {
                    snapshot: "one".into(),
                },
            )
            .unwrap();
        scene
            .insert_component(
                sel2,
                AudioMixerSnapshotSelector {
                    snapshot: "two".into(),
                },
            )
            .unwrap();
        assert!(extract_err(&scene, 1).contains("multiple active audio mixer snapshot selectors"));
        // One active + one inactive selector is accepted.
        scene.set_active(sel2, false).unwrap();
        let selected = crate::extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(
            selected
                .mixer_selection
                .as_ref()
                .map(|s| s.snapshot.as_str()),
            Some("one")
        );
        assert_eq!(selected.mixer_snapshots.len(), 2);

        // A selector must reference an active snapshot while active.
        let mut scene = SceneGraph::new(4);
        let snap = spawn(&mut scene);
        let sel = spawn(&mut scene);
        scene
            .insert_component(snap, snapshot("idle", &[], None))
            .unwrap();
        scene
            .insert_component(
                sel,
                AudioMixerSnapshotSelector {
                    snapshot: "idle".into(),
                },
            )
            .unwrap();
        scene.set_active(snap, false).unwrap();
        assert!(extract_err(&scene, 1).contains("inactive snapshot"));
        scene.set_active(sel, false).unwrap();
        assert!(crate::extract_scene_audio(&scene, 1).is_ok());

        // Out-of-range transitions and override counts are rejected structurally.
        let mut scene = SceneGraph::new(3);
        let snap = spawn(&mut scene);
        scene
            .insert_component(snap, snapshot("s", &[], Some(5.5)))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("game.audio-mixer-snapshot.v1"));
        let mut scene = SceneGraph::new(3);
        let snap = spawn(&mut scene);
        let mut too_many = snapshot("s", &[], None);
        too_many.group_gains = (0..=AUDIO_MIXER_MAX_SNAPSHOT_GROUP_GAINS)
            .map(|i| (format!("g{i}"), 0.5))
            .collect();
        scene.insert_component(snap, too_many).unwrap();
        assert!(extract_err(&scene, 1).contains("game.audio-mixer-snapshot.v1"));
    }

    #[test]
    fn nested_group_gains_snapshot_overrides_and_root_bus_resolve_effective_gain_and_bus() {
        let mut scene = SceneGraph::new(10);
        let source_a = spawn(&mut scene);
        let source_b = spawn(&mut scene);
        let source_c = spawn(&mut scene);
        let master = spawn(&mut scene);
        let music = spawn(&mut scene);
        let sfx = spawn(&mut scene);
        scene
            .insert_component(source_a, source(0.8, 0, Some("sfx")))
            .unwrap();
        scene
            .insert_component(source_b, source(0.9, 3, None))
            .unwrap();
        scene
            .insert_component(source_c, source(1.0, 1, Some("music")))
            .unwrap();
        scene
            .insert_component(master, group("master", None, 0.8, Some(2)))
            .unwrap();
        scene
            .insert_component(music, group("music", Some("master"), 0.5, None))
            .unwrap();
        scene
            .insert_component(sfx, group("sfx", Some("music"), 0.5, None))
            .unwrap();

        let authored = crate::extract_scene_audio(&scene, 3).unwrap();
        assert!(authored.mixer_selection.is_none());
        assert_eq!(authored.mixer_groups.len(), 3);
        let by_name: HashMap<_, _> = authored
            .mixer_groups
            .iter()
            .map(|group| (group.name.as_str(), group))
            .collect();
        assert_eq!(by_name["master"].depth, 1);
        assert_eq!(by_name["music"].depth, 2);
        assert_eq!(by_name["sfx"].depth, 3);
        assert_eq!(by_name["master"].chain_gain, 0.8);
        assert_eq!(by_name["music"].chain_gain, 0.4);
        assert_eq!(by_name["sfx"].chain_gain, 0.2);
        assert_eq!(by_name["sfx"].bus, 2);
        assert_eq!(by_name["master"].effective_gain, 0.8);
        assert_eq!(authored.mixer_groups[0].name, "master");
        let source_a_snapshot = &authored.sources[0];
        assert_eq!(
            source_a_snapshot.descriptor.mixer_group.as_deref(),
            Some("sfx")
        );
        assert_eq!(source_a_snapshot.mixer_gain, 0.2);
        assert_eq!(source_a_snapshot.output_bus, 2);
        assert_eq!(
            source_a_snapshot.descriptor.gain * source_a_snapshot.mixer_gain,
            0.8 * 0.2
        );
        let source_b_snapshot = &authored.sources[1];
        assert_eq!(source_b_snapshot.mixer_gain, 1.0);
        assert_eq!(source_b_snapshot.output_bus, 3);
        let source_c_snapshot = &authored.sources[2];
        assert_eq!(source_c_snapshot.mixer_gain, 0.4);
        assert_eq!(source_c_snapshot.output_bus, 2);

        // A snapshot overrides absolute group gains: master 0.25, sfx 1.0,
        // while unlisted music keeps its authored 0.5.
        let snapshot_node = spawn(&mut scene);
        let selector_node = spawn(&mut scene);
        scene
            .insert_component(
                snapshot_node,
                snapshot("duck", &[("master", 0.25), ("sfx", 1.0)], Some(1.5)),
            )
            .unwrap();
        scene
            .insert_component(
                selector_node,
                AudioMixerSnapshotSelector {
                    snapshot: "duck".into(),
                },
            )
            .unwrap();
        let ducked = crate::extract_scene_audio(&scene, 3).unwrap();
        let selection = ducked.mixer_selection.as_ref().expect("selection");
        assert_eq!(selection.snapshot, "duck");
        assert_eq!(selection.transition_seconds, 1.5);
        assert_eq!(ducked.mixer_snapshots.len(), 1);
        assert_eq!(ducked.mixer_snapshots[0].name, "duck");
        assert_eq!(ducked.mixer_snapshots[0].group_gains["master"], 0.25);
        assert_eq!(ducked.mixer_snapshots[0].transition_seconds, 1.5);
        let by_name: HashMap<_, _> = ducked
            .mixer_groups
            .iter()
            .map(|group| (group.name.as_str(), group))
            .collect();
        assert_eq!(by_name["master"].effective_gain, 0.25);
        assert_eq!(by_name["music"].effective_gain, 0.5);
        assert_eq!(by_name["sfx"].effective_gain, 1.0);
        assert_eq!(by_name["master"].chain_gain, 0.25);
        assert_eq!(by_name["music"].chain_gain, 0.125);
        assert_eq!(by_name["sfx"].chain_gain, 0.125);
        assert_eq!(ducked.sources[0].mixer_gain, 0.125);
        assert_eq!(ducked.sources[0].output_bus, 2);
        assert_eq!(ducked.sources[2].mixer_gain, 0.125);
        // The legacy source is untouched by the snapshot.
        assert_eq!(ducked.sources[1].mixer_gain, 1.0);
        assert_eq!(ducked.sources[1].output_bus, 3);
    }

    #[test]
    fn legacy_ungrouped_sources_keep_exact_gain_bus_and_ignore_mixer_metadata() {
        let mut scene = SceneGraph::new(4);
        let legacy = spawn(&mut scene);
        let master = spawn(&mut scene);
        let snapshot_node = spawn(&mut scene);
        let selector_node = spawn(&mut scene);
        scene
            .insert_component(legacy, source(0.7, 2, None))
            .unwrap();
        let plain = crate::extract_scene_audio(&scene, 1).unwrap();
        assert!(plain.mixer_groups.is_empty());
        assert!(plain.mixer_snapshots.is_empty());
        assert!(plain.mixer_selection.is_none());
        assert_eq!(plain.sources[0].mixer_gain, 1.0);
        assert_eq!(plain.sources[0].output_bus, 2);

        // Adding an unrelated group, snapshot and selector must not alter the
        // legacy source's snapshot fields at all.
        scene
            .insert_component(master, group("master", None, 0.25, Some(0)))
            .unwrap();
        scene
            .insert_component(
                snapshot_node,
                snapshot("duck", &[("master", 0.5)], Some(2.0)),
            )
            .unwrap();
        scene
            .insert_component(
                selector_node,
                AudioMixerSnapshotSelector {
                    snapshot: "duck".into(),
                },
            )
            .unwrap();
        let decorated = crate::extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(decorated.sources, plain.sources);
        assert_eq!(decorated.sources[0].mixer_gain, 1.0);
        assert_eq!(decorated.sources[0].output_bus, 2);
        assert!(decorated.mixer_selection.is_some());

        // A grouped source ignores its legacy `bus` for routing but the field
        // remains validated (must stay in 0..16).
        let mut scene = SceneGraph::new(4);
        let grouped = spawn(&mut scene);
        let master = spawn(&mut scene);
        scene
            .insert_component(grouped, source(1.0, 1, Some("master")))
            .unwrap();
        scene
            .insert_component(master, group("master", None, 0.5, Some(3)))
            .unwrap();
        let routed = crate::extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(routed.sources[0].output_bus, 3);
        assert_eq!(routed.sources[0].mixer_gain, 0.5);
        scene
            .component_mut::<AudioSource>(grouped)
            .unwrap()
            .unwrap()
            .bus = 16;
        assert!(extract_err(&scene, 1).contains("invalid audio source bus"));
    }

    #[test]
    fn mixer_duck_descriptor_defaults_bounds_serde_and_sample() {
        let defaults: AudioMixerDuckElement = serde_json::from_str(
            r#"{"name":"duck","source_group":"voice","target_group":"music"}"#,
        )
        .expect("duck serde defaults");
        assert_eq!(
            defaults,
            AudioMixerDuckElement {
                name: "duck".into(),
                source_group: "voice".into(),
                target_group: "music".into(),
                amount: 0.5,
                attack_seconds: 0.1,
                release_seconds: 0.3,
                enabled: true,
            }
        );
        assert!(defaults.valid());
        assert_eq!(AudioMixerDuckElement::default().amount, 0.5);
        assert_eq!(AudioMixerDuckElement::default().attack_seconds, 0.1);
        assert_eq!(AudioMixerDuckElement::default().release_seconds, 0.3);
        assert!(AudioMixerDuckElement::default().enabled);
        assert!(!AudioMixerDuckElement::default().valid());
        assert!(
            !serde_json::from_str::<AudioMixerDuckElement>(
                r#"{"name":"duck","source_group":"voice","target_group":"music","enabled":false}"#
            )
            .unwrap()
            .enabled
        );
        assert!(
            serde_json::from_str::<AudioMixerDuckElement>(
                r#"{"name":"duck","source_group":"voice","target_group":"music","extra":1}"#
            )
            .is_err()
        );
        // Exact schema-sample JSON used by the editor catalog.
        let decoded: AudioMixerDuckElement = serde_json::from_value(serde_json::json!({
            "name": "voice-duck-music",
            "source_group": "voice",
            "target_group": "music",
            "amount": 0.5,
            "attack_seconds": 0.1,
            "release_seconds": 0.3,
            "enabled": true
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(duck("voice-duck-music", "voice", "music", 0.5, 0.1, 0.3))
                .unwrap(),
            serde_json::to_value(&decoded).unwrap()
        );

        // Bounds are inclusive.
        assert!(duck("d", "voice", "music", 0.0, 0.0, 0.0).valid());
        assert!(duck("d", "voice", "music", 1.0, 5.0, 5.0).valid());
        assert!(duck("d", "voice", "music", 0.5, 0.1, 0.3).valid());
        let max_name = "x".repeat(AUDIO_MIXER_MAX_NAME_LEN);
        assert!(duck(&max_name, "voice", "music", 0.5, 0.1, 0.3).valid());

        for invalid in [
            duck("d", "voice", "music", -0.01, 0.1, 0.3),
            duck("d", "voice", "music", 1.01, 0.1, 0.3),
            duck("d", "voice", "music", f32::NAN, 0.1, 0.3),
            duck("d", "voice", "music", f32::INFINITY, 0.1, 0.3),
            duck("d", "voice", "music", 0.5, -0.01, 0.3),
            duck("d", "voice", "music", 0.5, 5.01, 0.3),
            duck("d", "voice", "music", 0.5, f32::NAN, 0.3),
            duck("d", "voice", "music", 0.5, 0.1, -0.01),
            duck("d", "voice", "music", 0.5, 0.1, 5.01),
            duck("d", "voice", "music", 0.5, 0.1, f32::INFINITY),
            duck("d", "voice", "voice", 0.5, 0.1, 0.3),
            duck("", "voice", "music", 0.5, 0.1, 0.3),
            duck("bad\nname", "voice", "music", 0.5, 0.1, 0.3),
            duck(
                &"x".repeat(AUDIO_MIXER_MAX_NAME_LEN + 1),
                "voice",
                "music",
                0.5,
                0.1,
                0.3,
            ),
            duck("d", "", "music", 0.5, 0.1, 0.3),
            duck("d", "voice", "bad\tgroup", 0.5, 0.1, 0.3),
        ] {
            assert!(!invalid.valid(), "{invalid:?}");
        }
        let mut disabled = duck("d", "voice", "music", 0.5, 0.1, 0.3);
        disabled.enabled = false;
        assert!(disabled.valid());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one fixture sequence covers duplicate, unknown, inactive, self, capacity and disabled duck rules"
    )]
    fn mixer_duck_validation_rejects_duplicates_unknown_inactive_self_capacity_and_disabled() {
        // Duplicate names across owners (active or not).
        let (mut scene, duck_node) = duck_scene();
        let second = spawn(&mut scene);
        scene
            .insert_component(duck_node, duck("dup", "voice", "music", 0.5, 0.1, 0.3))
            .unwrap();
        scene
            .insert_component(second, duck("dup", "voice", "music", 0.25, 0.1, 0.3))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("duplicate audio mixer duck name"));

        // Unknown source group, unknown target group and inactive group.
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("d", "ghost", "music", 0.5, 0.1, 0.3))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("unknown audio mixer group"));
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("d", "voice", "ghost", 0.5, 0.1, 0.3))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("unknown audio mixer group"));
        let (mut scene, duck_node) = duck_scene();
        let voice = scene
            .components::<AudioMixerGroupElement>()
            .find_map(|(owner, descriptor)| (descriptor.name == "voice").then_some(owner))
            .unwrap();
        scene
            .insert_component(duck_node, duck("d", "voice", "music", 0.5, 0.1, 0.3))
            .unwrap();
        scene.set_active(voice, false).unwrap();
        assert!(extract_err(&scene, 1).contains("inactive audio mixer group"));

        // Self-ducking is structurally invalid, as are out-of-range fields.
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("d", "voice", "voice", 0.5, 0.1, 0.3))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("game.audio-mixer-duck.v1"));
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("d", "voice", "music", 1.5, 0.1, 0.3))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("game.audio-mixer-duck.v1"));
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("d", "voice", "music", 0.5, 5.5, 0.3))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("game.audio-mixer-duck.v1"));

        // Inactive and disabled ducks are validated but not extracted.
        let (mut scene, duck_node) = duck_scene();
        let mut disabled = duck("d", "voice", "music", 0.5, 0.1, 0.3);
        disabled.enabled = false;
        scene.insert_component(duck_node, disabled).unwrap();
        assert!(
            crate::extract_scene_audio(&scene, 1)
                .unwrap()
                .mixer_ducks
                .is_empty()
        );
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("d", "voice", "music", 0.5, 0.1, 0.3))
            .unwrap();
        scene.set_active(duck_node, false).unwrap();
        assert!(
            crate::extract_scene_audio(&scene, 1)
                .unwrap()
                .mixer_ducks
                .is_empty()
        );
        // Disabled descriptors must still name active groups.
        let (mut scene, duck_node) = duck_scene();
        let mut disabled = duck("d", "ghost", "music", 0.5, 0.1, 0.3);
        disabled.enabled = false;
        scene.insert_component(duck_node, disabled).unwrap();
        assert!(extract_err(&scene, 1).contains("unknown audio mixer group"));

        // Active ducks are sorted by name and keep their authored fields.
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("z-duck", "voice", "music", 0.75, 0.2, 0.4))
            .unwrap();
        let second = spawn(&mut scene);
        scene
            .insert_component(second, duck("a-duck", "voice", "music", 0.25, 0.05, 0.2))
            .unwrap();
        let snapshot = crate::extract_scene_audio(&scene, 1).unwrap();
        assert_eq!(
            snapshot
                .mixer_ducks
                .iter()
                .map(|duck| duck.name.as_str())
                .collect::<Vec<_>>(),
            ["a-duck", "z-duck"]
        );
        assert_eq!(
            snapshot.mixer_ducks[0],
            AudioMixerDuckSnapshot {
                name: "a-duck".into(),
                source_group: "voice".into(),
                target_group: "music".into(),
                amount: 0.25,
                attack_seconds: 0.05,
                release_seconds: 0.2,
            }
        );
        assert_eq!(snapshot.mixer_ducks[1].name, "z-duck");
        // Legacy scenes carry no ducks.
        let mut scene = SceneGraph::new(2);
        let only = spawn(&mut scene);
        scene
            .insert_component(only, group("voice", None, 1.0, Some(0)))
            .unwrap();
        assert!(
            crate::extract_scene_audio(&scene, 1)
                .unwrap()
                .mixer_ducks
                .is_empty()
        );

        // Capacity: 64 ducks accepted, 65 rejected.
        let mut scene = SceneGraph::new(70);
        let voice = spawn(&mut scene);
        let music = spawn(&mut scene);
        scene
            .insert_component(voice, group("voice", None, 1.0, Some(0)))
            .unwrap();
        scene
            .insert_component(music, group("music", None, 1.0, Some(1)))
            .unwrap();
        for index in 0..AUDIO_MIXER_MAX_DUCKS {
            let node = spawn(&mut scene);
            scene
                .insert_component(
                    node,
                    duck(&format!("d{index}"), "voice", "music", 0.5, 0.1, 0.3),
                )
                .unwrap();
        }
        assert_eq!(
            crate::extract_scene_audio(&scene, 1)
                .unwrap()
                .mixer_ducks
                .len(),
            AUDIO_MIXER_MAX_DUCKS
        );
        let overflow = spawn(&mut scene);
        scene
            .insert_component(overflow, duck("overflow", "voice", "music", 0.5, 0.1, 0.3))
            .unwrap();
        assert!(extract_err(&scene, 1).contains("audio mixer duck capacity exceeded"));
    }

    #[test]
    fn mixer_duck_snapshot_validation_rejects_tampered_definitions() {
        let (mut scene, duck_node) = duck_scene();
        scene
            .insert_component(duck_node, duck("duck", "voice", "music", 0.5, 0.1, 0.3))
            .unwrap();
        let base = crate::extract_scene_audio(&scene, 1).unwrap();
        assert!(validate_snapshot_mixer(&base).is_ok());
        let rejected = |snapshot: SceneAudioSnapshot| {
            assert!(validate_snapshot_mixer(&snapshot).is_err());
        };
        let mut tampered = base.clone();
        tampered.mixer_ducks[0].amount = 1.5;
        rejected(tampered);
        let mut tampered = base.clone();
        tampered.mixer_ducks[0].attack_seconds = 5.5;
        rejected(tampered);
        let mut tampered = base.clone();
        tampered.mixer_ducks[0].release_seconds = -0.1;
        rejected(tampered);
        let mut tampered = base.clone();
        tampered.mixer_ducks[0].name = String::new();
        rejected(tampered);
        let mut tampered = base.clone();
        tampered.mixer_ducks[0].source_group = "ghost".into();
        rejected(tampered);
        let mut tampered = base.clone();
        tampered.mixer_ducks[0].target_group = "voice".into();
        rejected(tampered);
        let mut tampered = base.clone();
        tampered.mixer_ducks.push(tampered.mixer_ducks[0].clone());
        rejected(tampered);
        let mut tampered = base.clone();
        tampered.mixer_ducks = (0..=AUDIO_MIXER_MAX_DUCKS)
            .map(|index| AudioMixerDuckSnapshot {
                name: format!("d{index}"),
                source_group: "voice".into(),
                target_group: "music".into(),
                amount: 0.5,
                attack_seconds: 0.1,
                release_seconds: 0.3,
            })
            .collect();
        rejected(tampered);
    }
}
