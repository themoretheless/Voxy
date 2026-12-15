use std::fmt;
use std::hint::select_unpredictable;

use voxy_core::{CHUNK_EDGE, ChunkPos, VoxelPos};

use voxy_world::{BlockStateId, PalettedBlocks, Sample, UnavailableReason, VoxelView};

const _: () = assert!(CHUNK_EDGE > 0 && CHUNK_EDGE & (CHUNK_EDGE - 1) == 0);
const CHUNK_SHIFT: u32 = CHUNK_EDGE.trailing_zeros();
const CHUNK_MASK: i64 = CHUNK_EDGE - 1;
/// Axis sentinel for "the ray has not stepped yet", which yields a zero normal.
const NO_AXIS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayOrigin {
    /// Integer voxel containing the origin.
    pub voxel: VoxelPos,
    /// Position inside that voxel. Every component must be in `[0, 1)`.
    pub offset: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaycastConfig {
    pub max_distance: f64,
    pub max_steps: u32,
}

impl Default for RaycastConfig {
    fn default() -> Self {
        Self {
            max_distance: 8.0,
            max_steps: 256,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxelHit {
    pub pos: VoxelPos,
    pub block: BlockStateId,
    /// Outward normal of the face through which the ray entered.
    pub normal: [i8; 3],
    pub distance: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RaycastResult {
    Hit(VoxelHit),
    Miss,
    StepBudgetExhausted,
    Unloaded {
        at: VoxelPos,
        chunk: voxy_core::ChunkPos,
    },
    Unavailable {
        at: VoxelPos,
        chunk: voxy_core::ChunkPos,
        cause: UnavailableReason,
    },
}

/// Traverses the integer voxel grid without converting global coordinates to floating point.
///
/// Equal boundary times use the canonical axis order X, then Y, then Z. Starting inside a
/// non-air voxel returns a zero-distance hit with a zero normal.
///
/// # Errors
///
/// Rejects non-finite/zero directions, invalid local offsets or limits, and coordinate overflow.
pub fn raycast(
    view: &impl VoxelView,
    origin: RayOrigin,
    direction: [f64; 3],
    config: RaycastConfig,
) -> Result<RaycastResult, RaycastError> {
    let Start {
        step,
        delta_x,
        delta_y,
        delta_z,
        mut next_x,
        mut next_y,
        mut next_z,
        mut voxel,
        mut local,
        mut chunk,
    } = start(origin, direction, config)?;
    let mut distance = 0.0;
    let mut normal_axis = NO_AXIS;
    let mut steps = config.max_steps;

    loop {
        let snapshot = view.chunk(chunk);
        let reader = snapshot
            .as_ref()
            .map(|snapshot| ChunkReader::new(&snapshot.data.blocks));
        loop {
            let block = match &reader {
                Some(reader) => reader.read(local),
                None => match view.sample(position(voxel)) {
                    Sample::Loaded(block) => block,
                    Sample::Unloaded { chunk } => {
                        return Ok(RaycastResult::Unloaded {
                            at: position(voxel),
                            chunk,
                        });
                    }
                    Sample::Unavailable { chunk, cause } => {
                        return Ok(RaycastResult::Unavailable {
                            at: position(voxel),
                            chunk,
                            cause,
                        });
                    }
                },
            };
            if block != BlockStateId::AIR {
                return Ok(RaycastResult::Hit(VoxelHit {
                    pos: position(voxel),
                    block,
                    normal: entry_normal(normal_axis, &step),
                    distance,
                }));
            }

            // Bitwise combination keeps the axis choice branchless; `&&` would reintroduce
            // a data-dependent branch on every step.
            let x_first = u8::from(next_x <= next_y) & u8::from(next_x <= next_z);
            let y_first = u8::from(next_y <= next_z) & (1 - x_first);
            let z_first = 1 - x_first - y_first;
            let axis = usize::from(y_first) + 2 * usize::from(z_first);
            distance = select_unpredictable(
                x_first != 0,
                next_x,
                select_unpredictable(y_first != 0, next_y, next_z),
            );
            if distance > config.max_distance {
                return Ok(RaycastResult::Miss);
            }
            next_x += select_unpredictable(x_first != 0, delta_x, 0.0);
            next_y += select_unpredictable(y_first != 0, delta_y, 0.0);
            next_z += select_unpredictable(z_first != 0, delta_z, 0.0);

            let slot = axis & 3;
            let coordinate = &mut voxel[slot];
            *coordinate = coordinate
                .checked_add(step[slot])
                .ok_or(RaycastError::CoordinateOverflow)?;
            normal_axis = axis;
            steps -= 1;
            if steps == 0 {
                return Ok(RaycastResult::StepBudgetExhausted);
            }

            let moved = local[slot] + step[slot];
            if moved < 0 || moved > CHUNK_MASK {
                local[slot] = moved & CHUNK_MASK;
                chunk = ChunkPos {
                    x: voxel[0] >> CHUNK_SHIFT,
                    y: voxel[1] >> CHUNK_SHIFT,
                    z: voxel[2] >> CHUNK_SHIFT,
                };
                break;
            }
            local[slot] = moved;
        }
    }
}

/// Resolves one chunk's block storage once so a step reads a cell without
/// re-dispatching on the [`PalettedBlocks`] representation.
enum ChunkReader<'a> {
    Uniform(BlockStateId),
    Direct(&'a [BlockStateId]),
    Packed {
        bits: usize,
        mask: u64,
        palette: &'a [BlockStateId],
        words: &'a [u64],
    },
}

impl<'a> ChunkReader<'a> {
    fn new(blocks: &'a PalettedBlocks) -> Self {
        match blocks {
            PalettedBlocks::Uniform(block) => Self::Uniform(*block),
            PalettedBlocks::Direct(blocks) => Self::Direct(blocks),
            PalettedBlocks::Packed {
                bits_per_index,
                palette,
                words,
            } => Self::Packed {
                bits: usize::from(*bits_per_index),
                mask: (1_u64 << bits_per_index) - 1,
                palette,
                words,
            },
        }
    }

    #[inline]
    fn read(&self, local: [i64; 4]) -> BlockStateId {
        let index =
            (local[0] | (local[2] << CHUNK_SHIFT) | (local[1] << (2 * CHUNK_SHIFT))) as usize;
        match self {
            Self::Uniform(block) => *block,
            Self::Direct(blocks) => blocks[index],
            Self::Packed {
                bits,
                mask,
                palette,
                words,
            } => {
                let bit = index * bits;
                let word = bit >> 6;
                let shift = bit & 63;
                let mut value = words[word] >> shift;
                if shift + bits > 64 {
                    value |= words[word + 1] << (64 - shift);
                }
                palette[(value & mask) as usize]
            }
        }
    }
}

/// Initial traversal state for one ray.
struct Start {
    /// Axis step, padded so the hot loop indexes without bounds checks.
    step: [i64; 4],
    delta_x: f64,
    delta_y: f64,
    delta_z: f64,
    next_x: f64,
    next_y: f64,
    next_z: f64,
    /// Global voxel, padded for the same reason as `step`.
    voxel: [i64; 4],
    /// Chunk-local voxel, padded for the same reason as `step`.
    local: [i64; 4],
    chunk: ChunkPos,
}

fn start(
    origin: RayOrigin,
    direction: [f64; 3],
    config: RaycastConfig,
) -> Result<Start, RaycastError> {
    validate(origin, direction, config)?;
    let length = direction
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    let direction = direction.map(|value| value / length);
    let delta_x = reciprocal(direction[0]);
    let delta_y = reciprocal(direction[1]);
    let delta_z = reciprocal(direction[2]);
    let voxel = [origin.voxel.x, origin.voxel.y, origin.voxel.z, 0];
    Ok(Start {
        step: [
            if direction[0] < 0.0 { -1_i64 } else { 1 },
            if direction[1] < 0.0 { -1_i64 } else { 1 },
            if direction[2] < 0.0 { -1_i64 } else { 1 },
            0,
        ],
        delta_x,
        delta_y,
        delta_z,
        next_x: boundary_time(direction[0], origin.offset[0], delta_x),
        next_y: boundary_time(direction[1], origin.offset[1], delta_y),
        next_z: boundary_time(direction[2], origin.offset[2], delta_z),
        local: [
            voxel[0] & CHUNK_MASK,
            voxel[1] & CHUNK_MASK,
            voxel[2] & CHUNK_MASK,
            0,
        ],
        voxel,
        chunk: ChunkPos {
            x: voxel[0] >> CHUNK_SHIFT,
            y: voxel[1] >> CHUNK_SHIFT,
            z: voxel[2] >> CHUNK_SHIFT,
        },
    })
}

#[inline]
fn position(voxel: [i64; 4]) -> VoxelPos {
    VoxelPos {
        x: voxel[0],
        y: voxel[1],
        z: voxel[2],
    }
}

fn reciprocal(direction: f64) -> f64 {
    if direction == 0.0 {
        f64::INFINITY
    } else {
        1.0 / direction.abs()
    }
}

fn boundary_time(direction: f64, offset: f64, delta: f64) -> f64 {
    if direction > 0.0 {
        (1.0 - offset) * delta
    } else if direction < 0.0 {
        offset * delta
    } else {
        f64::INFINITY
    }
}

fn entry_normal(axis: usize, step: &[i64; 4]) -> [i8; 3] {
    let mut normal = [0_i8; 3];
    if axis < NO_AXIS {
        normal[axis] = if step[axis] > 0 { -1 } else { 1 };
    }
    normal
}

fn validate(
    origin: RayOrigin,
    direction: [f64; 3],
    config: RaycastConfig,
) -> Result<(), RaycastError> {
    if origin
        .offset
        .iter()
        .any(|value| !value.is_finite() || !(0.0..1.0).contains(value))
    {
        return Err(RaycastError::InvalidOriginOffset);
    }
    if direction.iter().any(|value| !value.is_finite())
        || direction.iter().all(|&value| value == 0.0)
    {
        return Err(RaycastError::InvalidDirection);
    }
    if !config.max_distance.is_finite() || config.max_distance < 0.0 || config.max_steps == 0 {
        return Err(RaycastError::InvalidLimits);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaycastError {
    InvalidOriginOffset,
    InvalidDirection,
    InvalidLimits,
    CoordinateOverflow,
}

impl fmt::Display for RaycastError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "raycast error: {self:?}")
    }
}

impl std::error::Error for RaycastError {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use voxy_core::{ChunkPos, split_voxel};

    use super::*;
    use voxy_world::ChunkSnapshot;

    #[derive(Default)]
    struct TestView {
        voxels: BTreeMap<VoxelPos, BlockStateId>,
        missing: Option<UnavailableReason>,
    }

    impl VoxelView for TestView {
        fn sample(&self, pos: VoxelPos) -> Sample<BlockStateId> {
            if let Some(&block) = self.voxels.get(&pos) {
                Sample::Loaded(block)
            } else if let Some(cause) = self.missing {
                Sample::Unavailable {
                    chunk: split_voxel(pos).0,
                    cause,
                }
            } else {
                Sample::Loaded(BlockStateId::AIR)
            }
        }

        fn chunk(&self, _pos: ChunkPos) -> Option<ChunkSnapshot> {
            None
        }
    }

    fn origin() -> RayOrigin {
        RayOrigin {
            voxel: VoxelPos { x: 0, y: 0, z: 0 },
            offset: [0.5; 3],
        }
    }

    #[test]
    fn hits_block_with_distance_and_entry_normal() {
        let mut view = TestView::default();
        view.voxels.insert(
            VoxelPos { x: 3, y: 0, z: 0 },
            crate::test_support::test_registry()
                .find(&voxy_world::ResourceKey::parse("voxy:stone").unwrap())
                .unwrap(),
        );
        let result = raycast(&view, origin(), [2.0, 0.0, 0.0], RaycastConfig::default()).unwrap();
        let RaycastResult::Hit(hit) = result else {
            panic!("expected hit");
        };
        assert_eq!(hit.pos, VoxelPos { x: 3, y: 0, z: 0 });
        assert_eq!(hit.normal, [-1, 0, 0]);
        assert!((hit.distance - 2.5).abs() < f64::EPSILON);
    }

    #[test]
    fn ties_step_x_before_y() {
        let mut view = TestView::default();
        view.voxels.insert(
            VoxelPos { x: 1, y: 0, z: 0 },
            crate::test_support::test_registry()
                .find(&voxy_world::ResourceKey::parse("voxy:stone").unwrap())
                .unwrap(),
        );
        assert!(matches!(
            raycast(&view, origin(), [1.0, 1.0, 0.0], RaycastConfig::default()).unwrap(),
            RaycastResult::Hit(VoxelHit {
                normal: [-1, 0, 0],
                ..
            })
        ));
    }

    #[test]
    fn distinguishes_unavailable_and_exhausted_budget() {
        let unavailable = TestView {
            missing: Some(UnavailableReason::Corrupt),
            ..TestView::default()
        };
        assert!(matches!(
            raycast(
                &unavailable,
                origin(),
                [1.0, 0.0, 0.0],
                RaycastConfig::default()
            )
            .unwrap(),
            RaycastResult::Unavailable {
                cause: UnavailableReason::Corrupt,
                ..
            }
        ));
        assert_eq!(
            raycast(
                &TestView::default(),
                origin(),
                [1.0, 0.0, 0.0],
                RaycastConfig {
                    max_distance: 8.0,
                    max_steps: 1
                }
            )
            .unwrap(),
            RaycastResult::StepBudgetExhausted
        );
    }

    #[test]
    fn rejects_invalid_inputs_and_detects_far_world_overflow() {
        assert_eq!(
            raycast(
                &TestView::default(),
                RayOrigin {
                    offset: [1.0, 0.0, 0.0],
                    ..origin()
                },
                [1.0, 0.0, 0.0],
                RaycastConfig::default()
            ),
            Err(RaycastError::InvalidOriginOffset)
        );
        let far = RayOrigin {
            voxel: VoxelPos {
                x: i64::MAX,
                y: 0,
                z: 0,
            },
            offset: [0.5; 3],
        };
        assert_eq!(
            raycast(
                &TestView::default(),
                far,
                [1.0, 0.0, 0.0],
                RaycastConfig::default()
            ),
            Err(RaycastError::CoordinateOverflow)
        );
    }
}
