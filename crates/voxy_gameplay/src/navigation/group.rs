//! Stride-style named navigation agent groups.
//!
//! A [`NavGroupElement`] is a scene-authored agent profile. An
//! [`NpcDestination`](super::NpcDestination) that names an active group has its
//! movement parameters overridden by that group when planning, sampling and
//! fingerprinting routes. Legacy destinations without a group keep their inline
//! fields unchanged.
use super::SceneNavigationError;
use crate::PhysicsError;
use std::collections::BTreeSet;
use voxy_scene::SceneGraph;

/// Maximum number of [`NavGroupElement`] components accepted in one scene.
pub const MAX_NAV_GROUPS: usize = 16;
/// Maximum byte length of a navigation group name.
pub const MAX_NAV_GROUP_NAME_LEN: usize = 64;
/// Inclusive minimum agent height / headroom (`min_clearance`) in metres.
pub const MIN_NAV_GROUP_HEIGHT: f32 = 0.05;
/// Inclusive maximum agent height / headroom (`min_clearance`) in metres.
pub const MAX_NAV_GROUP_HEIGHT: f32 = 100.0;
/// Inclusive maximum climb height (`max_step_height`) in metres.
pub const MAX_NAV_GROUP_CLIMB_HEIGHT: f32 = 100.0;
/// Exclusive lower bound for the maximum walkable slope in degrees.
pub const MIN_NAV_GROUP_SLOPE_DEGREES: f32 = 0.0;
/// Inclusive upper bound for the maximum walkable slope in degrees.
pub const MAX_NAV_GROUP_SLOPE_DEGREES: f32 = 89.0;
/// Inclusive maximum agent radius in metres.
pub const MAX_NAV_GROUP_RADIUS: f32 = 100.0;
/// Inclusive minimum adjacent ledge-drop height in metres (legacy default 0).
pub const MIN_NAV_GROUP_LEDGE_DROP_HEIGHT: f32 = 0.0;
/// Inclusive maximum adjacent ledge-drop height in metres.
pub const MAX_NAV_GROUP_LEDGE_DROP_HEIGHT: f32 = 100.0;
/// Inclusive minimum jump-across distance in metres (legacy default 0 = off).
pub const MIN_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE: f32 = 0.0;
/// Inclusive maximum jump-across distance in metres.
pub const MAX_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE: f32 = 100.0;
/// Inclusive minimum grid-region pruning area in square metres (legacy default 0 = off).
pub const MIN_NAV_GROUP_REGION_AREA: f32 = 0.0;
/// Inclusive maximum grid-region pruning area in square metres.
pub const MAX_NAV_GROUP_REGION_AREA: f32 = 1_000_000.0;
/// Inclusive minimum override voxel size in metres.
pub const MIN_NAV_GROUP_VOXEL_SIZE: f32 = 0.01;
/// Inclusive maximum override voxel size in metres.
pub const MAX_NAV_GROUP_VOXEL_SIZE: f32 = 10.0;
/// Unity-like default voxel size in metres (validated metadata; not used by the
/// sampled heightfield, which samples `NpcDestination::cell_size` cells).
pub const DEFAULT_NAV_GROUP_VOXEL_SIZE: f32 = 1.0 / 6.0;
/// Inclusive minimum override tile size in voxels.
pub const MIN_NAV_GROUP_TILE_SIZE: u16 = 1;
/// Inclusive maximum override tile size in voxels.
pub const MAX_NAV_GROUP_TILE_SIZE: u16 = 1024;
/// Unity-like default tile size in voxels (validated metadata).
pub const DEFAULT_NAV_GROUP_TILE_SIZE: u16 = 256;
/// Inclusive maximum build job worker count.
pub const MAX_NAV_GROUP_JOB_WORKERS: u16 = 64;

fn default_voxel_size() -> f32 {
    DEFAULT_NAV_GROUP_VOXEL_SIZE
}

fn default_tile_size() -> u16 {
    DEFAULT_NAV_GROUP_TILE_SIZE
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_zero_f32(value: &f32) -> bool {
    *value == 0.0
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_default_voxel_size(value: &f32) -> bool {
    *value == DEFAULT_NAV_GROUP_VOXEL_SIZE
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_default_tile_size(value: &u16) -> bool {
    *value == DEFAULT_NAV_GROUP_TILE_SIZE
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_zero_u16(value: &u16) -> bool {
    *value == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip predicate borrows its field
fn is_false(value: &bool) -> bool {
    !*value
}

/// Scene-authored navigation agent profile.
///
/// Maps to Voxy's sampled heightfield settings:
///
/// - `height` -> `min_clearance` (overhead headroom)
/// - `max_climb_height` -> `max_step_height`
/// - `max_slope_degrees` -> `max_slope_tan = tan(degrees)`
/// - `radius` -> sampled-grid obstacle inflation radius (`ceil(radius / cell_size)`
///   cells, conservative on the cell lattice)
/// - `ledge_drop_height` -> adjacent downward drops up to this height (metres)
/// - `max_jump_across_distance` -> A* jump edges across blocked cells up to this
///   horizontal centre distance (metres)
/// - `min_region_area` -> prune 4-neighbour walkable grid components whose
///   `cells * cell_size²` is strictly below this area (square metres)
///
/// The remaining fields mirror Unity `NavMeshBuildSettings` as validated build
/// metadata: `override_voxel_size` + `voxel_size`, `override_tile_size` +
/// `tile_size`, `max_job_workers` and `build_height_mesh`. The sampled
/// heightfield always uses `NpcDestination::cell_size` and has no tiling or
/// worker pool, so those four settings are preserved, validated, hashed and
/// serialized but do not change sampling or routing. Every new field has a
/// legacy-preserving serde default and is omitted from serialization when it
/// equals that default, so existing group JSON is byte-for-byte unchanged.
///
/// Names are unique across all groups in the scene (active or inactive), limited
/// to 1..=64 ASCII characters from letters, digits, `_`, `-` and `.`, and a scene
/// may contain at most [`MAX_NAV_GROUPS`] group components.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavGroupElement {
    /// Unique validated group name referenced by [`NpcDestination::group`](super::NpcDestination::group).
    pub name: String,
    /// Agent height/headroom in metres, mapped to `min_clearance`.
    pub height: f32,
    /// Maximum step/climb height in metres, mapped to `max_step_height`.
    pub max_climb_height: f32,
    /// Maximum walkable slope in degrees, mapped to `max_slope_tan = tan(degrees)`.
    pub max_slope_degrees: f32,
    /// Agent radius in metres, conservatively applied by inflating blocked grid cells.
    pub radius: f32,
    /// Adjacent downward ledge drop in metres, `0..=100` (default 0 = legacy
    /// step/slope-only movement). Descending to an adjacent standable cell is
    /// allowed when `from.y - to.y <= ledge_drop_height`, even beyond
    /// `max_climb_height`/`max_slope_degrees`; ascending moves are unchanged.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub ledge_drop_height: f32,
    /// Maximum horizontal centre distance in metres, `0..=100` (default 0 =
    /// legacy no jumps). A* may jump between standable cells up to this
    /// distance apart even when intervening cells are blocked. The target must
    /// still pass the ordinary step/slope test or the ledge-drop test, and the
    /// jump costs its horizontal centre distance in cells.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub max_jump_across_distance: f32,
    /// Minimum walkable connected-region area in square metres, `0..=1e6`
    /// (default 0 = legacy: no pruning). Regions use 4-neighbour (edge)
    /// adjacency over standable cells after radius, clearance, bounds and area
    /// blocking; area is `cell_count * cell_size²`. Whole components strictly
    /// below this area are blocked, including components containing the start
    /// or goal.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub min_region_area: f32,
    /// Unity `NavMeshBuildSettings.overrideVoxelSize` parity metadata
    /// (default false). Validated and serialized but not applied to the sampled
    /// heightfield, which uses `NpcDestination::cell_size`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub override_voxel_size: bool,
    /// Requested bake voxel size in metres, `0.01..=10` (default `1/6`,
    /// Unity-like). Validated metadata only; see [`Self::override_voxel_size`].
    #[serde(
        default = "default_voxel_size",
        skip_serializing_if = "is_default_voxel_size"
    )]
    pub voxel_size: f32,
    /// Unity `NavMeshBuildSettings.overrideTileSize` parity metadata
    /// (default false). Validated metadata only; the sampled heightfield has no
    /// tile subdivision.
    #[serde(default, skip_serializing_if = "is_false")]
    pub override_tile_size: bool,
    /// Requested bake tile size in voxels, `1..=1024` (default 256,
    /// Unity-like). Validated metadata only; see [`Self::override_tile_size`].
    #[serde(
        default = "default_tile_size",
        skip_serializing_if = "is_default_tile_size"
    )]
    pub tile_size: u16,
    /// Unity `NavMeshBuildSettings.maxJobWorkers` parity metadata, `0..=64`
    /// (default 0 = unspecified). Validated metadata only; bake is synchronous.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub max_job_workers: u16,
    /// Unity `NavMeshBuildSettings.buildHeightMesh` parity metadata
    /// (default false). Validated metadata only; no height mesh is generated.
    #[serde(default, skip_serializing_if = "is_false")]
    pub build_height_mesh: bool,
}

impl Default for NavGroupElement {
    /// Valid Unity-like default profile: 2 m height, 0.4 m climb, 45° slope,
    /// 0.5 m radius, legacy-neutral build settings and default metadata.
    fn default() -> Self {
        Self {
            name: "default".into(),
            height: 2.0,
            max_climb_height: 0.4,
            max_slope_degrees: 45.0,
            radius: 0.5,
            ledge_drop_height: 0.0,
            max_jump_across_distance: 0.0,
            min_region_area: 0.0,
            override_voxel_size: false,
            voxel_size: DEFAULT_NAV_GROUP_VOXEL_SIZE,
            override_tile_size: false,
            tile_size: DEFAULT_NAV_GROUP_TILE_SIZE,
            max_job_workers: 0,
            build_height_mesh: false,
        }
    }
}

impl NavGroupElement {
    /// Returns whether `name` is a non-empty, bounded, canonical group name.
    ///
    /// Accepted names contain only ASCII letters, digits, `_`, `-` and `.`, have
    /// no leading/trailing whitespace and are at most [`MAX_NAV_GROUP_NAME_LEN`] bytes.
    #[must_use]
    pub fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= MAX_NAV_GROUP_NAME_LEN
            && name.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
            })
    }

    /// Returns `tan(max_slope_degrees)` in radians for the sampled grid.
    #[must_use]
    pub fn max_slope_tan(&self) -> f32 {
        self.max_slope_degrees.to_radians().tan()
    }

    /// Validates the name, finite bounded ranges and the derived slope tangent.
    #[must_use]
    pub fn valid(&self) -> bool {
        let slope_tan = self.max_slope_tan();
        Self::valid_name(&self.name)
            && self.height.is_finite()
            && (MIN_NAV_GROUP_HEIGHT..=MAX_NAV_GROUP_HEIGHT).contains(&self.height)
            && self.max_climb_height.is_finite()
            && (0.0..=self.height.min(MAX_NAV_GROUP_CLIMB_HEIGHT)).contains(&self.max_climb_height)
            && self.max_slope_degrees.is_finite()
            && self.max_slope_degrees > MIN_NAV_GROUP_SLOPE_DEGREES
            && self.max_slope_degrees <= MAX_NAV_GROUP_SLOPE_DEGREES
            && slope_tan.is_finite()
            && slope_tan > 0.0
            && self.radius.is_finite()
            && (0.0..=MAX_NAV_GROUP_RADIUS).contains(&self.radius)
            && self.ledge_drop_height.is_finite()
            && (MIN_NAV_GROUP_LEDGE_DROP_HEIGHT..=MAX_NAV_GROUP_LEDGE_DROP_HEIGHT)
                .contains(&self.ledge_drop_height)
            && self.max_jump_across_distance.is_finite()
            && (MIN_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE..=MAX_NAV_GROUP_MAX_JUMP_ACROSS_DISTANCE)
                .contains(&self.max_jump_across_distance)
            && self.min_region_area.is_finite()
            && (MIN_NAV_GROUP_REGION_AREA..=MAX_NAV_GROUP_REGION_AREA)
                .contains(&self.min_region_area)
            && self.voxel_size.is_finite()
            && (MIN_NAV_GROUP_VOXEL_SIZE..=MAX_NAV_GROUP_VOXEL_SIZE).contains(&self.voxel_size)
            && (MIN_NAV_GROUP_TILE_SIZE..=MAX_NAV_GROUP_TILE_SIZE).contains(&self.tile_size)
            && (0..=MAX_NAV_GROUP_JOB_WORKERS).contains(&self.max_job_workers)
    }
}

/// Validates every authored group descriptor, including inactive nodes.
///
/// Rejects malformed descriptors, nonfinite/out-of-range fields, invalid or
/// duplicate names and scenes with more than [`MAX_NAV_GROUPS`] components.
pub(crate) fn validate_descriptors(scene: &SceneGraph) -> Result<(), SceneNavigationError> {
    let mut names = BTreeSet::new();
    let mut count = 0_usize;
    for (_, group) in scene.components::<NavGroupElement>() {
        count = count.saturating_add(1);
        if count > MAX_NAV_GROUPS || !group.valid() || !names.insert(group.name.as_str()) {
            return Err(SceneNavigationError::AuthoredNavGroup);
        }
    }
    Ok(())
}

/// Resolves an active group by name after validating every group descriptor.
///
/// Missing, malformed, duplicated or inactive group targets are rejected as
/// [`SceneNavigationError::UnknownNavGroup`]; invalid scene descriptors fail
/// first with [`SceneNavigationError::AuthoredNavGroup`].
pub(crate) fn resolve(
    scene: &SceneGraph,
    name: &str,
) -> Result<NavGroupElement, SceneNavigationError> {
    validate_descriptors(scene)?;
    if !NavGroupElement::valid_name(name) {
        return Err(SceneNavigationError::UnknownNavGroup);
    }
    for (node, group) in scene.components::<NavGroupElement>() {
        if group.name == name {
            let active = scene
                .active_in_hierarchy(node)
                .map_err(PhysicsError::from)?;
            return if active {
                Ok(group.clone())
            } else {
                Err(SceneNavigationError::UnknownNavGroup)
            };
        }
    }
    Err(SceneNavigationError::UnknownNavGroup)
}
