use crate::{BlockId, BlockRegistry, CHUNK_SIZE, Chunk, ChunkMesh, ChunkPos, Generator};
use std::collections::BTreeMap;
use std::sync::Arc;
use v2_math::IVec3;

/// Chunks around a viewer that a generator fills. Beyond them the world is not empty but unknown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Window {
    pub generator: Generator,
    /// Column of chunks in the middle.
    pub center: [i32; 2],
    /// Chunks that are seen in every direction. One more is there but not drawn.
    pub radius: i32,
    /// Layers of chunks from y = 0.
    pub height: i32,
    /// Areas of 64 and 128 blocks that are drawn coarsely in every direction, 0 for none.
    pub far_radius: i32,
}

impl Window {
    pub const MAX_RADIUS: i32 = 16;
    pub const MAX_HEIGHT: i32 = 8;
    pub const MAX_FAR: i32 = 4;

    /// Nothing is there yet.
    pub const NOWHERE: Self = Self {
        generator: Generator {
            seed: 0,
            vegetation: false,
        },
        center: [0; 2],
        radius: -2,
        height: 0,
        far_radius: 0,
    };

    /// Whether it can be made at all, and in a reasonable time.
    fn is_sound(&self) -> bool {
        let far = (i32::MAX / CHUNK_SIZE as i32 - 1024) as u32;
        *self == Self::NOWHERE
            || (1..=Self::MAX_RADIUS).contains(&self.radius)
                && (1..=Self::MAX_HEIGHT).contains(&self.height)
                && (0..=Self::MAX_FAR).contains(&self.far_radius)
                && self.center.iter().all(|c| c.unsigned_abs() <= far)
    }

    fn reaches(&self, [x, z]: [i32; 2], radius: i32) -> bool {
        let far = |a: i32, b: i32| a.abs_diff(b) as i64;
        let [cx, cz] = self.center;
        far(x, cx).max(far(z, cz)) <= radius as i64
    }

    fn is_layer(&self, y: i32) -> bool {
        (0..self.height).contains(&y)
    }

    /// Whether the chunk is drawn.
    pub fn sees(&self, pos: ChunkPos) -> bool {
        self.is_layer(pos.y) && self.reaches([pos.x, pos.z], self.radius)
    }

    /// Whether the blocks of the chunk are there.
    pub fn holds(&self, pos: ChunkPos) -> bool {
        self.is_layer(pos.y) && self.has_column(pos)
    }

    /// Above and below the layers there is just air.
    fn has_column(&self, pos: ChunkPos) -> bool {
        self.reaches([pos.x, pos.z], self.radius + 1)
    }

    /// The first and the last chunk.
    pub(crate) fn ends(&self) -> (ChunkPos, ChunkPos) {
        let ([x, z], reach) = (self.center, self.radius + 1);
        let lo = ChunkPos::new(x - reach, 0, z - reach);
        (lo, ChunkPos::new(x + reach, self.height - 1, z + reach))
    }
}

/// An edited chunk outside of the window.
#[derive(Clone, Debug)]
pub(crate) struct Parked {
    runs: Vec<(BlockId, u32)>,
    changed: u64,
}

impl Parked {
    fn new(chunk: &Chunk) -> Self {
        Self {
            runs: chunk.runs(),
            changed: chunk.changed,
        }
    }

    pub(crate) fn chunk(&self) -> Chunk {
        let mut chunk = Chunk::from_runs(&self.runs).unwrap_or_default();
        chunk.changed = self.changed;
        chunk.edited = true;
        chunk
    }
}

/// Bits of columns in rows along x, with one more at every side of a chunk.
pub(crate) type Columns = [u32; CHUNK_SIZE + 2];

/// Coarse picture of a cube of chunks, `1 << level` times as long, that lies `FAR_DROP` lower.
#[derive(Clone, Debug)]
pub struct FarChunk {
    pub level: u8,
    pub mesh: Arc<ChunkMesh>,
    /// Columns that something else shows.
    pub(crate) cut: Columns,
}

/// What has to be kept of a world to go on with it. A generator makes the rest again.
#[derive(Clone, Debug, PartialEq)]
pub struct VoxelState {
    pub window: Option<Window>,
    /// The last epoch.
    pub clock: u64,
    pub chunks: Vec<SavedChunk>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedChunk {
    pub pos: ChunkPos,
    /// See `Chunk::changed`.
    pub changed: u64,
    pub runs: Vec<(BlockId, u32)>,
}

/// Sparse collection of 16x16x16 voxel chunks with neighbor dirty tracking. A copy shares the
/// chunks until one of the two changes them.
#[derive(Clone, Debug)]
pub struct VoxelWorld {
    pub(crate) chunks: BTreeMap<ChunkPos, Arc<Chunk>>,
    pub blocks: BlockRegistry,
    window: Option<Window>,
    pub(crate) parked: BTreeMap<ChunkPos, Parked>,
    /// Drawn around the window, by level and position in chunks of that level.
    pub(crate) far: BTreeMap<(u8, ChunkPos), FarChunk>,
    pub(crate) halved: BTreeMap<(u8, ChunkPos), Arc<Chunk>>,
    /// The last epoch. No two states of a chunk have the same.
    clock: u64,
    /// Chunks with new blocks since the window was entered, and when they got them.
    pub(crate) touched: BTreeMap<ChunkPos, u64>,
    /// First and last block of regions whose light is out of date.
    pub(crate) unlit: Vec<(IVec3, IVec3)>,
}

impl Default for VoxelWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl VoxelWorld {
    pub fn new() -> Self {
        Self {
            chunks: BTreeMap::new(),
            blocks: BlockRegistry::with_defaults(),
            window: None,
            parked: BTreeMap::new(),
            far: BTreeMap::new(),
            halved: BTreeMap::new(),
            clock: 1,
            touched: BTreeMap::new(),
            unlit: Vec::new(),
        }
    }

    pub fn from_chunks(chunks: BTreeMap<ChunkPos, Chunk>) -> Self {
        let made = chunks.into_iter().map(|(pos, mut chunk)| {
            chunk.edited = true;
            (pos, Arc::new(chunk))
        });
        Self {
            chunks: made.collect(),
            ..Self::new()
        }
    }

    /// A world of which only these chunks are known, until a window is entered.
    pub fn unmade(edited: BTreeMap<ChunkPos, Chunk>) -> Self {
        Self {
            window: Some(Window::NOWHERE),
            ..Self::from_chunks(edited)
        }
    }

    pub fn state(&self) -> VoxelState {
        let here = self.chunks.iter().filter(|(_, c)| c.edited);
        let here = here.map(|(&pos, c)| (pos, (c.changed, c.runs())));
        let parked = self.parked.iter();
        let parked = parked.map(|(&pos, p)| (pos, (p.changed, p.runs.clone())));
        let all: BTreeMap<_, _> = here.chain(parked).collect();
        let saved = |(pos, (changed, runs))| SavedChunk { pos, changed, runs };
        VoxelState {
            window: self.window,
            clock: self.clock,
            chunks: all.into_iter().map(saved).collect(),
        }
    }

    /// The world that `state` was taken of. Its terrain is all there.
    pub fn from_state(state: VoxelState) -> Result<Self, String> {
        let window = state.window;
        if window.is_some_and(|w| !w.is_sound()) {
            return Err("such terrain cannot be made".into());
        }
        let mut chunks = BTreeMap::new();
        for SavedChunk { pos, changed, runs } in state.chunks {
            let mut chunk = Chunk::from_runs(&runs)?;
            chunk.changed = changed;
            if chunks.insert(pos, chunk).is_some() {
                return Err(format!("chunk {pos:?} is there twice"));
            }
        }
        let mut world = Self::from_chunks(chunks);
        if window.is_some() {
            world.enter(window);
        }
        // The clock goes on from where it was, and whatever is seen now is older than that.
        world.clock = state.clock;
        for chunk in world.chunks.values_mut() {
            Arc::make_mut(chunk).epoch = state.clock;
        }
        for far in world.far.values_mut() {
            Arc::make_mut(&mut far.mesh).epoch = state.clock;
        }
        Ok(world)
    }

    pub fn window(&self) -> Option<&Window> {
        self.window.as_ref()
    }

    /// Whether the chunk is known. Without a window all of them are.
    pub fn is_loaded(&self, pos: ChunkPos) -> bool {
        self.window.is_none_or(|w| w.has_column(pos))
    }

    /// Whether every chunk between two blocks is known.
    pub fn is_loaded_between(&self, lo: IVec3, hi: IVec3) -> bool {
        // The window is a square, so its corners speak for everything between them.
        [lo, hi].map(|p| self.is_loaded(ChunkPos::from_block(p).0)) == [true; 2]
    }

    /// Whether a block can be put here: in a window everywhere, otherwise only inside of it.
    pub fn can_edit(&self, p: IVec3) -> bool {
        self.window
            .is_none_or(|w| w.holds(ChunkPos::from_block(p).0))
    }

    #[inline]
    pub fn get_block(&self, p: IVec3) -> BlockId {
        let (cpos, lx, ly, lz) = ChunkPos::from_block(p);
        self.chunks
            .get(&cpos)
            .map(|c| c.get(lx, ly, lz))
            .unwrap_or(BlockId::AIR)
    }

    #[inline]
    pub fn is_solid(&self, p: IVec3) -> bool {
        self.blocks.is_solid(self.get_block(p))
    }

    #[inline]
    pub fn is_opaque(&self, p: IVec3) -> bool {
        self.blocks.is_opaque(self.get_block(p))
    }

    pub(crate) fn next_epoch(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// Lets a chunk be drawn again.
    pub(crate) fn renew(&mut self, pos: ChunkPos) {
        let epoch = self.next_epoch();
        if let Some(chunk) = self.chunks.get_mut(&pos) {
            let chunk = Arc::make_mut(chunk);
            chunk.dirty = true;
            chunk.epoch = epoch;
        }
    }

    /// Returns the block that was there. Outside of the window only chunks that were edited before
    /// can be changed.
    pub fn set_block(&mut self, p: IVec3, id: BlockId) -> BlockId {
        let (cpos, lx, ly, lz) = ChunkPos::from_block(p);
        if self.window.is_some_and(|w| !w.holds(cpos)) {
            return self.set_parked(p, id);
        }
        if id == BlockId::AIR && !self.chunks.contains_key(&cpos) {
            return BlockId::AIR;
        }
        let epoch = self.next_epoch();
        let old = self.get_block(p);
        let chunk = self.chunks.entry(cpos).or_default();
        if old == id {
            return old;
        }
        let chunk = Arc::make_mut(chunk);
        chunk.set(lx, ly, lz, id);
        (chunk.epoch, chunk.changed, chunk.edited) = (epoch, epoch, true);
        // Mark adjacent chunks dirty when editing on a chunk boundary so culling & AO update. A
        // corner darkens blocks in chunks that touch only at an edge or corner, too.
        let side = |at: usize| match at {
            0 => -1..=0,
            _ if at == CHUNK_SIZE - 1 => 0..=1,
            _ => 0..=0,
        };
        for x in side(lx) {
            for y in side(ly) {
                for z in side(lz) {
                    if (x, y, z) != (0, 0, 0) {
                        self.renew(ChunkPos::new(cpos.x + x, cpos.y + y, cpos.z + z));
                    }
                }
            }
        }
        if self.window.is_some() {
            self.touched.insert(cpos, epoch);
            self.unlight(p, p);
        }
        old
    }

    fn set_parked(&mut self, p: IVec3, id: BlockId) -> BlockId {
        let (cpos, lx, ly, lz) = ChunkPos::from_block(p);
        let epoch = self.next_epoch();
        let Some(parked) = self.parked.get_mut(&cpos) else {
            return BlockId::AIR;
        };
        let mut chunk = parked.chunk();
        let old = chunk.set(lx, ly, lz, id);
        if old != id {
            chunk.changed = epoch;
            *parked = Parked::new(&chunk);
            self.touched.insert(cpos, epoch);
        }
        old
    }

    /// The blocks between two corners that would change if all of them became `block`. An edit
    /// that cannot be done as a whole is refused.
    pub fn fill_cells(
        &self,
        a: IVec3,
        b: IVec3,
        block: BlockId,
        limit: usize,
    ) -> Result<Vec<IVec3>, String> {
        if !self.blocks.contains(block) {
            return Err(format!("unknown block {}", block.0));
        }
        let lo = IVec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        let hi = IVec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
        let sides = [(lo.x, hi.x), (lo.y, hi.y), (lo.z, hi.z)];
        let sides = sides.map(|(lo, hi)| hi as i128 - lo as i128 + 1);
        if sides.iter().product::<i128>() > limit as i128 {
            return Err(format!("the box has more than {limit} blocks"));
        }
        if !self.can_edit(lo) || !self.can_edit(hi) {
            return Err("the box is not inside of the loaded terrain".into());
        }
        let mut cells = Vec::new();
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                let row = (lo.x..=hi.x).map(|x| IVec3::new(x, y, z));
                cells.extend(row.filter(|&p| self.get_block(p) != block));
            }
        }
        Ok(cells)
    }

    /// Moves the window, or takes it away. Chunks of the generator that are outside vanish and
    /// edited ones are put aside until they are needed again; without a window there are only
    /// edited ones. This takes long, so it is done with a copy, see `adopt`.
    pub fn enter(&mut self, window: Option<Window>) {
        let old = std::mem::replace(&mut self.window, window);
        let Some(new) = window else {
            self.chunks.retain(|_, chunk| chunk.edited);
            let parked = std::mem::take(&mut self.parked);
            for (pos, parked) in parked {
                self.chunks.entry(pos).or_insert(Arc::new(parked.chunk()));
            }
            self.far.clear();
            self.halved.clear();
            self.touched.clear();
            self.unlit.clear();
            let all: Vec<_> = self.chunks.keys().copied().collect();
            for pos in all {
                self.renew(pos);
                if let Some(chunk) = self.chunks.get_mut(&pos) {
                    Arc::make_mut(chunk).light = None;
                }
            }
            return;
        };
        let is_same = old.is_some_and(|old| {
            let ground = |w: Window| (w.generator, w.height);
            ground(old) == ground(new)
        });
        if !is_same {
            self.far.clear();
            self.halved.clear();
        }
        let parked = &mut self.parked;
        self.chunks.retain(|&pos, chunk| {
            let stays = new.holds(pos) && (is_same || chunk.edited);
            if chunk.edited && !stays {
                parked.insert(pos, Parked::new(chunk));
            }
            stays
        });
        let (lo, hi) = new.ends();
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                self.make_column(x, z, new);
            }
        }
        if !is_same {
            let all: Vec<_> = self.chunks.keys().copied().collect();
            all.into_iter().for_each(|pos| self.renew(pos));
        }
        self.unlit.clear();
        self.light_all();
        self.build_far();
        self.touched.clear();
    }

    fn make_column(&mut self, x: i32, z: i32, window: Window) {
        let column = (0..window.height).map(|y| ChunkPos::new(x, y, z));
        let missing: Vec<_> = column.filter(|p| !self.chunks.contains_key(p)).collect();
        let is_parked = |p| self.parked.contains_key(p);
        let mut made = match missing.iter().all(is_parked) {
            true => Vec::new(),
            false => window.generator.chunks(x, z, window.height as usize),
        };
        for pos in missing {
            let mut chunk = match self.parked.remove(&pos) {
                Some(parked) => parked.chunk(),
                None => std::mem::take(&mut made[pos.y as usize]),
            };
            chunk.epoch = self.next_epoch();
            self.chunks.insert(pos, Arc::new(chunk));
        }
    }

    /// A chunk as it is or would be, whether it is loaded or not.
    pub(crate) fn chunks_anywhere(&self, x: i32, z: i32, window: &Window) -> Vec<Arc<Chunk>> {
        let find = |y| {
            let pos = ChunkPos::new(x, y, z);
            let parked = || self.parked.get(&pos).map(|p| Arc::new(p.chunk()));
            self.chunks.get(&pos).cloned().or_else(parked)
        };
        let found: Vec<_> = (0..window.height).map(find).collect();
        if found.iter().all(Option::is_some) {
            return found.into_iter().flatten().collect();
        }
        let made = window.generator.chunks(x, z, window.height as usize);
        let both = found.into_iter().zip(made);
        both.map(|(found, made)| found.unwrap_or_else(|| Arc::new(made)))
            .collect()
    }

    /// A copy to `enter` another window with while this one goes on, and the time of it.
    pub fn fork(&self) -> (Self, u64) {
        let mut copy = self.clone();
        // Both give out epochs from now on, and no two of them may be the same.
        copy.clock += 1 << 32;
        (copy, self.clock)
    }

    /// Goes on as a copy of `since` that has entered another window, with everything that was
    /// edited here in the meantime.
    pub fn adopt(&mut self, mut made: Self, since: u64) {
        let window = made.window;
        for (&pos, _) in self.touched.iter().filter(|(_, at)| **at > since) {
            let mut chunk = match self.chunks.get(&pos) {
                Some(chunk) => Chunk::clone(chunk),
                None => match self.parked.get(&pos) {
                    Some(parked) => parked.chunk(),
                    None => continue,
                },
            };
            let epoch = made.next_epoch();
            made.touched.insert(pos, epoch);
            if window.is_some_and(|w| !w.holds(pos)) {
                made.parked.insert(pos, Parked::new(&chunk));
                continue;
            }
            chunk.light = made.chunks.get(&pos).and_then(|c| c.light.clone());
            made.chunks.insert(pos, Arc::new(chunk));
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        made.renew(ChunkPos::new(pos.x + x, pos.y + y, pos.z + z));
                    }
                }
            }
            if window.is_some() {
                let lo = pos.origin_world();
                made.unlight(lo, lo + IVec3::splat(CHUNK_SIZE as i32 - 1));
            }
        }
        *self = made;
        self.relight();
    }

    /// Whether something was edited that only a coarse picture shows.
    pub fn is_far_stale(&self) -> bool {
        let Some(window) = self.window.filter(|w| w.far_radius > 0) else {
            return false;
        };
        self.touched.keys().any(|&pos| !window.sees(pos))
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos).map(|chunk| &**chunk)
    }

    /// Chunks that exist between two blocks, in order.
    pub fn chunks_between(&self, lo: IVec3, hi: IVec3) -> impl Iterator<Item = (ChunkPos, &Chunk)> {
        let (lo, hi) = (ChunkPos::from_block(lo).0, ChunkPos::from_block(hi).0);
        let side = |lo: i32, hi: i32| (i64::from(hi) - i64::from(lo) + 1).max(0) as usize;
        // Something enormous spans more columns than there are chunks.
        let is_huge = side(lo.x, hi.x).saturating_mul(side(lo.y, hi.y)) > self.chunks.len();
        let columns = (lo.x..=hi.x).flat_map(move |x| (lo.y..=hi.y).map(move |y| (x, y)));
        let few = (!is_huge).then_some(columns).into_iter().flatten();
        let few = few.flat_map(move |(x, y)| {
            let ends = ChunkPos::new(x, y, lo.z)..=ChunkPos::new(x, y, hi.z);
            self.chunks.range(ends)
        });
        let is_in =
            move |p: &ChunkPos| (lo.y..=hi.y).contains(&p.y) && (lo.z..=hi.z).contains(&p.z);
        let all = is_huge.then(|| {
            let first = ChunkPos::new(lo.x, i32::MIN, i32::MIN);
            let last = ChunkPos::new(hi.x, i32::MAX, i32::MAX);
            self.chunks
                .range(first..=last)
                .filter(move |(at, _)| is_in(at))
        });
        let all = few.chain(all.into_iter().flatten());
        all.map(|(&at, chunk)| (at, &**chunk))
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn chunk_positions(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.chunks.keys().copied()
    }

    /// Whether the chunk is there to be drawn.
    pub fn is_seen(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos) && self.window.is_none_or(|w| w.sees(pos))
    }

    /// Chunks to be drawn.
    pub fn seen_chunks(&self) -> impl Iterator<Item = (ChunkPos, &Chunk)> {
        let seen = |pos: &ChunkPos| self.window.is_none_or(|w| w.sees(*pos));
        let chunks = self.chunks.iter().filter(move |(pos, _)| seen(pos));
        chunks.map(|(&pos, chunk)| (pos, &**chunk))
    }

    /// Coarse chunks to be drawn around them.
    pub fn far_chunks(&self) -> impl Iterator<Item = (ChunkPos, &FarChunk)> {
        self.far.iter().map(|((_, pos), chunk)| (*pos, chunk))
    }

    pub fn far_chunk(&self, level: u8, pos: ChunkPos) -> Option<&FarChunk> {
        self.far.get(&(level, pos))
    }

    /// Everything that no generator can make: the chunks that a scene has to store.
    pub fn edited_chunks(&self) -> BTreeMap<ChunkPos, Vec<(BlockId, u32)>> {
        let here = self.chunks.iter().filter(|(_, c)| c.edited);
        let parked = self.parked.iter().map(|(&pos, p)| (pos, p.runs.clone()));
        here.map(|(&pos, c)| (pos, c.runs()))
            .chain(parked)
            .collect()
    }

    pub fn take_dirty_chunks(&mut self) -> Vec<ChunkPos> {
        let mut out = Vec::new();
        for (&pos, chunk) in &mut self.chunks {
            if chunk.dirty {
                Arc::make_mut(chunk).dirty = false;
                out.push(pos);
            }
        }
        out
    }

    /// Generates a scenic multi-chunk island with hills, a river channel, stone plaza,
    /// brick archway, wood bridge, and amber lanterns for unified PBR + voxel testing.
    pub fn generate_sandbox_island() -> Self {
        let mut w = Self::new();

        for x in -24i32..=23 {
            for z in -24i32..=23 {
                let fx = x as f32;
                let fz = z as f32;
                let dist = (fx * fx + fz * fz).sqrt();
                if dist > 23.5 {
                    continue;
                }

                // Gentle rolling terrain with a recessed pond/river channel along x ~ -7..=-3.
                let ridge = ((fx * 0.14).sin() * (fz * 0.13).cos() * 2.2)
                    + ((fx * 0.08 + fz * 0.09).cos() * 1.4);
                let mut h = (5.0 + ridge) as i32;

                // Carve central plaza flat around origin for clean shadows and PBR props.
                if x.abs() <= 8 && z.abs() <= 8 {
                    h = 5;
                }
                // Carve a scenic water canal along z = -8..-4.
                let in_canal = (-9..=-5).contains(&z) && x.abs() <= 21;
                // Raise a stone cliff terrace on the north side (z < -12).
                if z < -12 && x.abs() <= 14 {
                    h = h.max(8);
                }

                let edge_drop = if dist > 19.5 {
                    ((dist - 19.5) * 1.1) as i32
                } else {
                    0
                };
                h = (h - edge_drop).max(1);

                for y in 0..=h {
                    let block = if in_canal && y >= 3 {
                        if y == 3 {
                            BlockId::WATER
                        } else {
                            continue;
                        }
                    } else if in_canal && y == 2 {
                        BlockId::SAND
                    } else if y == h {
                        if x.abs() <= 7 && z.abs() <= 7 {
                            if (x + z) % 2 == 0 {
                                BlockId::SLATE
                            } else {
                                BlockId::STONE
                            }
                        } else if z < -12 && x.abs() <= 12 {
                            BlockId::STONE
                        } else if h <= 3 {
                            BlockId::SAND
                        } else {
                            BlockId::GRASS
                        }
                    } else if y >= h - 2 {
                        BlockId::DIRT
                    } else {
                        BlockId::STONE
                    };
                    w.set_block(IVec3::new(x, y, z), block);
                }
            }
        }

        // Wood bridge spanning the canal at x = -2..=2, z = -10..=-4.
        for z in -10..=-4 {
            for x in -2..=2 {
                w.set_block(IVec3::new(x, 5, z), BlockId::WOOD);
            }
            if z % 2 == 0 {
                w.set_block(IVec3::new(-2, 6, z), BlockId::WOOD);
                w.set_block(IVec3::new(2, 6, z), BlockId::WOOD);
            }
        }

        // Brick archway framing the bridge entrance on the north terrace.
        for y in 6..=11 {
            w.set_block(IVec3::new(-4, y, -12), BlockId::BRICK);
            w.set_block(IVec3::new(4, y, -12), BlockId::BRICK);
            w.set_block(IVec3::new(-3, y, -12), BlockId::BRICK);
            w.set_block(IVec3::new(3, y, -12), BlockId::BRICK);
        }
        for x in -4..=4 {
            w.set_block(IVec3::new(x, 12, -12), BlockId::BRICK);
            w.set_block(IVec3::new(x, 13, -12), BlockId::SLATE);
        }
        // glowing lantern blocks inside the arch & corners of the plaza.
        w.set_block(IVec3::new(-3, 10, -11), BlockId::GLOW_AMBER);
        w.set_block(IVec3::new(3, 10, -11), BlockId::GLOW_AMBER);
        for (lx, lz) in [(-6, -6), (6, -6), (-6, 6), (6, 6)] {
            w.set_block(IVec3::new(lx, 6, lz), BlockId::SLATE);
            w.set_block(IVec3::new(lx, 7, lz), BlockId::SLATE);
            w.set_block(IVec3::new(lx, 8, lz), BlockId::GLOW_AMBER);
        }

        // Central stepped pedestal for the rotating crystal beacon.
        for x in -1..=1 {
            for z in -1..=1 {
                w.set_block(IVec3::new(x, 6, z), BlockId::SLATE);
            }
        }
        w.set_block(IVec3::new(0, 7, 0), BlockId::STONE);

        // Two stylized voxel trees for rich silhouette shadows.
        for (tx, tz) in [(-12, 8), (11, 5), (-14, -14)] {
            let mut ground_y = 1;
            for y in (0..20).rev() {
                if w.is_solid(IVec3::new(tx, y, tz)) {
                    ground_y = y;
                    break;
                }
            }
            for y in 1..=5 {
                w.set_block(IVec3::new(tx, ground_y + y, tz), BlockId::WOOD);
            }
            for dy in 4..=7 {
                let rad: i32 = if dy >= 7 { 1 } else { 2 };
                for dx in -rad..=rad {
                    for dz in -rad..=rad {
                        if dx.abs() + dz.abs() <= rad + 1 && !(dy < 6 && dx == 0 && dz == 0) {
                            w.set_block(
                                IVec3::new(tx + dx, ground_y + dy, tz + dz),
                                BlockId::GRASS,
                            );
                        }
                    }
                }
            }
        }

        w
    }
}
