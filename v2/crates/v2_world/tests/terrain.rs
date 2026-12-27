//! Generated terrain: its shape, the window that is loaded of it, its light and its coarse rings.

use std::collections::{BTreeMap, BTreeSet};
use v2_math::{DVec3, IVec3, Vec3};
use v2_world::{
    Biome, BlockId, ChunkMesh, ChunkPos, FAR_DROP, Generator, SEA_LEVEL, VoxelWorld, Window,
    loaded_way, mesh_chunk, raycast_blocks, raycast_voxels,
};

const SEED: u64 = 0x564f_5859;
const LAND: Generator = Generator {
    seed: SEED,
    vegetation: true,
};

fn window(center: [i32; 2], radius: i32, height: i32) -> Window {
    Window {
        generator: LAND,
        center,
        radius,
        height,
        far_radius: 0,
    }
}

fn land(center: [i32; 2], radius: i32, height: i32) -> VoxelWorld {
    let mut voxels = VoxelWorld::new();
    voxels.enter(Some(window(center, radius, height)));
    voxels
}

/// Air around the origin in which only what a test puts there is found.
fn empty(radius: i32, height: i32) -> VoxelWorld {
    let mut voxels = land([0, 0], radius, height);
    let (lo, hi) = (-(radius + 1) * 16, (radius + 2) * 16);
    for (x, z) in (lo..hi).flat_map(|x| (lo..hi).map(move |z| (x, z))) {
        for y in 0..height * 16 {
            voxels.set_block(IVec3::new(x, y, z), BlockId::AIR);
        }
    }
    voxels.relight();
    voxels
}

struct Random(u64);

impl Random {
    fn next(&mut self, below: i32) -> i32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % below as u64) as i32
    }
}

fn block(voxels: &VoxelWorld, x: i32, y: i32, z: i32) -> BlockId {
    voxels.get_block(IVec3::new(x, y, z))
}

/// Written down once from the first engine.
#[test]
fn heights_match_v1() {
    for (x, z, seed, height, biome) in [
        (-22, -69, 0x564f5859, 7, Biome::Plains),
        (-747, 1173, 0x0, 15, Biome::Mountains),
        (-927954455, -1202742781, 0x2a, 3, Biome::Ocean),
        (-36, 64, 0xffffffffffffffff, 6, Biome::Plains),
        (-596887805, -299246925, 0x0, 11, Biome::Mountains),
        (-68, -20, 0x2a, 9, Biome::Plains),
        (-1551, 1462, 0xffffffffffffffff, 5, Biome::Ocean),
        (96, 51, 0x0, 8, Biome::Plains),
        (-460, 445, 0x0, 9, Biome::Mountains),
        (-91, 7, 0x2a, 4, Biome::Ocean),
        (-12, -90, 0x0, 11, Biome::Plains),
        (-76902643, -1018895332, 0x2a, 2, Biome::Ocean),
        (-161673294, 131770603, 0x0, 10, Biome::Plains),
        (-579268645, -703844215, 0x564f5859, 16, Biome::Mountains),
        (0, -17, 0x0, 13, Biome::Mountains),
        (-245643424, 478308432, 0x0, 8, Biome::Mountains),
        (-1369, -1649, 0x564f5859, 13, Biome::Plains),
        (-1332530445, -774121896, 0x0, 12, Biome::Mountains),
        (93, 1543, 0x564f5859, 0, Biome::Ocean),
        (-959125195, 404639515, 0x2a, 1, Biome::Ocean),
    ] {
        let land = Generator {
            seed,
            vegetation: false,
        };
        let column = land.column(x, z);
        assert_eq!(
            (column.height, column.biome),
            (height, biome),
            "{x} {z} {seed:#x}"
        );
    }
}

#[test]
fn every_biome_and_small_steps() {
    let mut biomes = BTreeSet::new();
    let height = |x, z| LAND.column(x, z).height;
    for x in (-1024..1024).step_by(3) {
        for z in (-1024..1024).step_by(17) {
            let column = LAND.column(x, z);
            biomes.insert(format!("{:?}", column.biome));
            assert!((0..=31).contains(&column.height));
            for beside in [height(x + 1, z), height(x, z + 1)] {
                assert!((column.height - beside).abs() <= 2, "{x} {z}");
            }
        }
    }
    assert_eq!(biomes.len(), 3, "{biomes:?}");
}

#[test]
fn layers_of_the_ground() {
    let places = (-64..64).flat_map(|x| (-64..64).map(move |z| (x * 16, z * 16)));
    let mut peaks = places.filter(|&(x, z)| LAND.column(x as i64, z as i64).height > 19);
    let (cx, cz) = peaks.next().unwrap();
    let near = land([0, 0], 5, 3);
    let high = land([cx / 16, cz / 16], 1, 3);
    let mut seen = BTreeSet::new();
    let square = |x: i32, z: i32, r: i32| {
        (x - r..x + r).flat_map(move |x| (z - r..z + r).map(move |z| (x, z)))
    };
    for (voxels, columns) in [(near, square(0, 0, 90)), (high, square(cx, cz, 20))] {
        for (x, z) in columns {
            let column = LAND.column(x as i64, z as i64);
            let (top, y) = (column.height as i32, |y| block(&voxels, x, y, z));
            seen.insert(y(top));
            if column.biome == Biome::Ocean {
                assert_eq!(
                    (y(6), y(top + 1), y(top)),
                    (BlockId::WATER, BlockId::WATER, BlockId::DIRT)
                );
            } else if column.biome == Biome::Mountains && top > 18 {
                assert_eq!((y(top), y(top - 3)), (BlockId::STONE, BlockId::STONE));
            } else {
                assert_eq!(
                    (y(top), y(top - 1), y(top - 3)),
                    (BlockId::GRASS, BlockId::DIRT, BlockId::DIRT)
                );
            }
            if top > 3 {
                assert_eq!(y(top - 4), BlockId::STONE);
            }
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

#[test]
fn chunks_do_not_depend_on_order() {
    let forward: Vec<_> = (-3..3).flat_map(|x| (-3..3).map(move |z| (x, z))).collect();
    let runs = |(x, z): (i32, i32)| {
        let chunks = LAND.chunks(x, z, 3);
        chunks.iter().map(|c| c.runs()).collect::<Vec<_>>()
    };
    let there: Vec<_> = forward.iter().map(|&at| runs(at)).collect();
    let mut back: Vec<_> = forward.iter().rev().map(|&at| runs(at)).collect();
    back.reverse();
    assert_eq!(there, back);

    // Every trunk carries a whole crown, no matter in which chunks it lies.
    let voxels = land([0, 0], 9, 3);
    let (mut trees, mut across) = (0, 0);
    for x in -140..140 {
        for z in -140..140 {
            let ground = LAND.column(x as i64, z as i64).height as i32;
            let wood = |y: i32| block(&voxels, x, ground + y, z) == BlockId::WOOD;
            let trunk = (1..8).take_while(|&y| wood(y)).count() as i32;
            if trunk == 0 {
                continue;
            }
            trees += 1;
            across += (x.rem_euclid(16) < 3) as i32;
            let r = if trunk == 1 { 2 } else { 3 };
            for dy in -1i32..=2 {
                for (dx, dz) in (-r..=r).flat_map(|dx| (-r..=r).map(move |dz| (dx, dz))) {
                    let is_crown = dx * dx + dz * dz + 2 * dy * dy <= r * r;
                    let at = block(&voxels, x + dx, ground + trunk + dy + 1, z + dz);
                    assert!(!is_crown || at != BlockId::AIR, "{x} {z}: {dx} {dy} {dz}");
                }
            }
        }
    }
    assert!(trees > 100 && across > 10, "{trees} {across}");
    // Nothing grows on ground as low as the sea.
    let shore = |x: i32, z: i32| LAND.column(x as i64, z as i64).height == SEA_LEVEL;
    let (mut low, far) = (0, land([26, -14], 9, 1));
    for (x, z) in (270..570).flat_map(|x| (-370..-80).map(move |z| (x, z))) {
        if shore(x, z) {
            low += 1;
            assert_ne!(block(&far, x, SEA_LEVEL as i32 + 1, z), BlockId::WOOD);
        }
    }
    assert!(low > 300, "{low}");
    let bare = Generator {
        vegetation: false,
        ..LAND
    };
    let mut chunks = bare.chunks(0, 0, 3).into_iter().flat_map(|c| c.runs());
    assert!(chunks.all(|(id, _)| id != BlockId::LEAVES && id != BlockId::WOOD));
}

#[test]
fn window_holds_one_chunk_more_than_it_shows() {
    let voxels = land([5, -7], 2, 3);
    assert_eq!(voxels.chunk_count(), 7 * 7 * 3);
    assert_eq!(voxels.seen_chunks().count(), 5 * 5 * 3);
    for (pos, there) in [
        ([2, 0, -7], true),
        ([1, 0, -7], false),
        ([8, 9, -4], true),
        ([8, 0, -3], false),
    ] {
        let [x, y, z] = pos;
        assert_eq!(voxels.is_loaded(ChunkPos::new(x, y, z)), there, "{pos:?}");
    }
    // Nothing is known of a scene that has not been made yet, and everything without a window.
    assert!(!VoxelWorld::unmade(BTreeMap::new()).is_loaded(ChunkPos::default()));
    assert!(VoxelWorld::new().is_loaded(ChunkPos::new(99, 0, 0)));
}

#[test]
fn edits_survive_leaving() {
    let mut voxels = land([0, 0], 1, 2);
    let (dug, built) = (IVec3::new(3, 2, 3), IVec3::new(-20, 30, 5));
    voxels.set_block(dug, BlockId::AIR);
    voxels.set_block(built, BlockId::BRICK);
    voxels.enter(Some(window([50, 0], 1, 2)));
    assert_eq!(voxels.chunk_count(), 25 * 2);
    assert_eq!(voxels.get_block(built), BlockId::AIR);
    assert_eq!(voxels.edited_chunks().len(), 2);
    // An undo reaches the chunk also while it is away, but nothing else does.
    assert_eq!(voxels.set_block(built, BlockId::SLATE), BlockId::BRICK);
    assert_eq!(
        voxels.set_block(IVec3::new(200, 2, 200), BlockId::SLATE),
        BlockId::AIR
    );
    assert_eq!(voxels.edited_chunks().len(), 2);
    voxels.enter(Some(window([0, 0], 1, 2)));
    assert_eq!(voxels.get_block(dug), BlockId::AIR);
    assert_eq!(voxels.get_block(built), BlockId::SLATE);
    let untouched = land([0, 0], 1, 2);
    assert_eq!(block(&voxels, 4, 2, 3), block(&untouched, 4, 2, 3));

    // Another seed changes everything but them, and without a window nothing else is left.
    let mut other = window([0, 0], 1, 2);
    other.generator.seed = 1;
    voxels.enter(Some(other));
    assert_eq!(voxels.get_block(built), BlockId::SLATE);
    let runs = |v: &VoxelWorld| v.chunk(ChunkPos::new(1, 0, 1)).unwrap().runs();
    assert_ne!(runs(&voxels), runs(&untouched));
    voxels.enter(Some(window([50, 0], 1, 2)));
    voxels.enter(None);
    assert_eq!(voxels.chunk_count(), 2);
    assert_eq!(voxels.get_block(built), BlockId::SLATE);
    assert_eq!(voxels.light_at(built), [15, 0]);
}

/// Everything that can be told apart about two worlds.
/// Blocks and light of a chunk.
type Cells = (Vec<(BlockId, u32)>, Vec<[u8; 2]>);

fn state(voxels: &VoxelWorld) -> BTreeMap<ChunkPos, Cells> {
    let light = |pos: ChunkPos| {
        let (from, cells) = (pos.origin_world(), 0..4096);
        let at = |i: i32| from + IVec3::new(i % 16, i / 256, i / 16 % 16);
        cells.map(|i| voxels.light_at(at(i))).collect()
    };
    let chunks = voxels.chunk_positions().collect::<Vec<_>>().into_iter();
    chunks
        .map(|pos| (pos, (voxels.chunk(pos).unwrap().runs(), light(pos))))
        .collect()
}

#[test]
fn edits_during_preparation_are_kept() {
    let mut voxels = land([0, 0], 1, 3);
    let early = IVec3::new(0, 33, 0);
    voxels.set_block(early, BlockId::BRICK);
    let (mut made, since) = voxels.fork();
    made.enter(Some(window([2, 0], 1, 3)));
    // One that stays, one at the edge of a chunk, one that is left behind and one twice.
    let edits = [
        (IVec3::new(20, 34, 0), BlockId::GLOW_AMBER),
        (IVec3::new(32, 34, 16), BlockId::STONE),
        (IVec3::new(-30, 34, 0), BlockId::STONE),
        (IVec3::new(20, 34, 0), BlockId::WOOD),
    ];
    for (p, id) in edits {
        voxels.set_block(p, id);
    }
    voxels.relight();
    let drawn = pictures(&voxels);
    voxels.adopt(made, since);
    assert_eq!(voxels.window().unwrap().center, [2, 0]);

    let mut plain = land([0, 0], 1, 3);
    plain.set_block(early, BlockId::BRICK);
    for (p, id) in edits {
        plain.set_block(p, id);
    }
    plain.enter(Some(window([2, 0], 1, 3)));
    assert!(state(&voxels) == state(&plain));
    assert_eq!(voxels.edited_chunks(), plain.edited_chunks());
    assert_eq!(voxels.edited_chunks().len(), 4);
    same_epoch_means_same_picture(&drawn, &voxels);
}

#[test]
fn rays_end_where_terrain_is_not_loaded() {
    let mut voxels = empty(1, 1);
    let (from, reach) = (DVec3::new(0.5, 8.5, 0.5), 100.0);
    assert_eq!(raycast_voxels(&voxels, from, Vec3::X, reach), None);
    assert_eq!(loaded_way(&voxels, from, Vec3::X, reach), 47.5);
    assert_eq!(loaded_way(&voxels, from, Vec3::Y, reach), reach);
    assert_eq!(loaded_way(&voxels, from, Vec3::X, 40.0), 40.0);
    voxels.set_block(IVec3::new(47, 8, 0), BlockId::BRICK);
    let hit = raycast_voxels(&voxels, from, Vec3::X, reach).unwrap();
    assert_eq!(hit.block, IVec3::new(47, 8, 0));
    // From outside only a tool sees it.
    let (outside, back) = (DVec3::new(60.5, 8.5, 0.5), -Vec3::X);
    assert_eq!(raycast_voxels(&voxels, outside, back, reach), None);
    let hit = raycast_blocks(&voxels, outside, back, reach, |id| id == BlockId::BRICK);
    assert_eq!(hit.unwrap().distance, 12.5);
    assert_eq!(loaded_way(&VoxelWorld::new(), from, Vec3::X, reach), reach);
}

#[test]
fn boxes_are_filled_whole_or_not_at_all() {
    let voxels = empty(1, 1);
    let fill = |a: [i32; 3], b: [i32; 3], id| {
        let [a, b] = [a, b].map(|[x, y, z]| IVec3::new(x, y, z));
        voxels.fill_cells(a, b, id, 4096)
    };
    let cells = fill([3, 4, 5], [2, 4, 7], BlockId::STONE).unwrap();
    assert_eq!(cells.len(), 6);
    assert!(cells.contains(&IVec3::new(2, 4, 6)));
    assert_eq!(
        fill([0, 0, 0], [15, 15, 15], BlockId::STONE).unwrap().len(),
        4096
    );
    assert_eq!(fill([0, 0, 0], [15, 15, 15], BlockId::AIR), Ok(Vec::new()));
    for (a, b, id) in [
        ([0, 0, 0], [16, 15, 15], BlockId::STONE),
        ([i32::MIN, 0, 0], [i32::MAX, 0, 0], BlockId::STONE),
        ([46, 0, 0], [48, 0, 0], BlockId::STONE),
        ([0, 15, 0], [0, 16, 0], BlockId::STONE),
        ([0, 0, 0], [0, 0, 0], BlockId(99)),
    ] {
        assert!(fill(a, b, id).is_err(), "{a:?} {b:?} {id:?}");
    }
}

#[test]
fn sky_falls_and_spreads() {
    let mut voxels = empty(1, 2);
    // A roof over a floor with a shaft through the middle.
    for (x, z) in (-10..=10).flat_map(|x| (-10..=10).map(move |z| (x, z))) {
        voxels.set_block(IVec3::new(x, 20, z), BlockId::STONE);
        for y in 0..20 {
            if (x, z) != (0, 0) && !(y == 3 && z == 0 && (1..=5).contains(&x)) {
                voxels.set_block(IVec3::new(x, y, z), BlockId::STONE);
            }
        }
    }
    voxels.set_block(IVec3::new(0, 20, 0), BlockId::AIR);
    voxels.relight();
    let sky = |x, y, z| voxels.light_at(IVec3::new(x, y, z))[0];
    for y in 0..32 {
        assert_eq!(sky(0, y, 0), 15);
    }
    assert_eq!([1, 2, 5].map(|x| sky(x, 3, 0)), [14, 13, 10]);
    assert_eq!((sky(6, 3, 0), sky(5, 20, 5)), (0, 0));

    // A lid takes all of it away, also above the seam between the layers.
    voxels.set_block(IVec3::new(0, 20, 0), BlockId::STONE);
    voxels.relight();
    assert!((0..20).all(|y| voxels.light_at(IVec3::new(0, y, 0)) == [0, 0]));
    assert_eq!(voxels.light_at(IVec3::new(0, 21, 0)), [15, 0]);
    // Water lets it through, leaves do not.
    for (block, light) in [(BlockId::WATER, 15), (BlockId::LEAVES, 0)] {
        voxels.set_block(IVec3::new(0, 20, 0), block);
        voxels.relight();
        assert_eq!(voxels.light_at(IVec3::new(0, 3, 0))[0], light);
    }
}

#[test]
fn a_lamp_crosses_seams_and_leaves_darkness() {
    let mut voxels = empty(1, 2);
    let lamp = IVec3::new(15, 15, 15);
    let before = state(&voxels);
    voxels.set_block(lamp, BlockId::GLOW_AMBER);
    voxels.relight();
    let glow = |v: &VoxelWorld, x, y, z| v.light_at(lamp + IVec3::new(x, y, z))[1];
    assert_eq!(glow(&voxels, 0, 0, 0), 14);
    for (x, y, z) in [
        (1, 0, 0),
        (0, 1, 0),
        (0, 0, 1),
        (4, 5, -3),
        (-13, 0, 0),
        (0, -9, 4),
    ] {
        let way: i32 = [x, y, z].map(i32::abs).iter().sum();
        assert_eq!(glow(&voxels, x, y, z) as i32, 14 - way, "{x} {y} {z}");
    }
    assert_eq!(glow(&voxels, 14, 0, 0), 0);
    // A wall next to it throws a shadow that light goes around.
    voxels.set_block(lamp + IVec3::new(1, 0, 0), BlockId::STONE);
    voxels.relight();
    assert_eq!((glow(&voxels, 1, 0, 0), glow(&voxels, 2, 0, 0)), (0, 10));
    voxels.set_block(lamp + IVec3::new(1, 0, 0), BlockId::AIR);
    voxels.set_block(lamp, BlockId::AIR);
    voxels.relight();
    assert!(state(&voxels) == before);
}

/// The light of a world found cell by cell in the plainest way.
fn plain_light(voxels: &VoxelWorld, lo: IVec3, hi: IVec3) -> BTreeMap<[i32; 3], [u8; 2]> {
    let blocks = &voxels.blocks;
    let is_open = |p: [i32; 3]| {
        let id = block(voxels, p[0], p[1], p[2]);
        !blocks.is_opaque(id) || id == BlockId::WATER
    };
    let mut cells = BTreeMap::new();
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                let light = blocks.get(block(voxels, x, y, z)).light;
                cells.insert([x, y, z], [0, light]);
            }
        }
    }
    let near = |[x, y, z]: [i32; 3]| {
        [
            [x, y + 1, z],
            [x, y - 1, z],
            [x + 1, y, z],
            [x - 1, y, z],
            [x, y, z + 1],
            [x, y, z - 1],
        ]
    };
    loop {
        let mut is_done = true;
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                for y in (lo.y..=hi.y).rev() {
                    let p = [x, y, z];
                    if !is_open(p) {
                        continue;
                    }
                    let mut light = cells[&p];
                    for (i, n) in near(p).into_iter().enumerate() {
                        let above = if n[1] > hi.y { [15, 0] } else { [0, 0] };
                        let [sky, glow] = cells.get(&n).copied().unwrap_or(above);
                        let falls = i == 0 && sky == 15;
                        light[0] = light[0].max(if falls { 15 } else { sky.saturating_sub(1) });
                        light[1] = light[1].max(glow.saturating_sub(1));
                    }
                    is_done &= light == cells[&p];
                    cells.insert(p, light);
                }
            }
        }
        if is_done {
            return cells;
        }
    }
}

type Pictures = BTreeMap<(u8, ChunkPos), (u64, String)>;

/// What is drawn of a world, with the epochs.
fn pictures(voxels: &VoxelWorld) -> Pictures {
    let text = |mesh: &ChunkMesh| format!("{:?}{:?}", mesh.vertices, mesh.indices);
    let near = voxels.seen_chunks().map(|(pos, chunk)| {
        let mesh = mesh_chunk(voxels, pos).unwrap();
        ((0, pos), (chunk.epoch, text(&mesh)))
    });
    let far = voxels.far_chunks();
    let far = far.map(|(pos, far)| ((far.level, pos), (far.mesh.epoch, text(&far.mesh))));
    near.chain(far).collect()
}

/// A renderer that draws again only what has another epoch must not show anything old.
fn same_epoch_means_same_picture(before: &Pictures, voxels: &VoxelWorld) -> Pictures {
    let now = pictures(voxels);
    for (at, (epoch, picture)) in &now {
        if let Some((old, before)) = before.get(at).filter(|(old, _)| old == epoch) {
            assert!(picture == before, "{at:?} looks different with epoch {old}");
        }
    }
    now
}

#[test]
fn incremental_light_equals_full() {
    for seed in 0..3 {
        let mut random = Random(seed);
        let mut voxels = land([0, 0], 1, 3);
        let mut shown = pictures(&voxels);
        for _ in 0..12 {
            for _ in 0..=random.next(5) {
                let p = [96, 48, 96].map(|n| random.next(n));
                let ids = [0, 0, 3, 6, 7, 10];
                let id = BlockId(ids[random.next(6) as usize]);
                voxels.set_block(
                    IVec3::new(p[0] - 40, p[1].min(random.next(48)), p[2] - 40),
                    id,
                );
            }
            voxels.relight();
            shown = same_epoch_means_same_picture(&shown, &voxels);
        }
        let found = state(&voxels);
        voxels.enter(voxels.window().copied());
        assert!(state(&voxels) == found, "seed {seed}");
        let (lo, hi) = (IVec3::new(-32, 0, -32), IVec3::new(47, 47, 47));
        if seed == 0 {
            for ([x, y, z], light) in plain_light(&voxels, lo, hi) {
                assert_eq!(voxels.light_at(IVec3::new(x, y, z)), light, "{x} {y} {z}");
            }
        }
    }
}

/// Random walks with edits before, during and after the window moves.
#[test]
fn nothing_old_is_shown() {
    for seed in 0..4 {
        let mut random = Random(seed + 100);
        let place = |random: &mut Random, far: i32| Window {
            far_radius: far,
            ..window([random.next(9) - 4, random.next(9) - 4], 1, 2)
        };
        let far = (seed % 2) as i32;
        let mut voxels = VoxelWorld::new();
        voxels.enter(Some(place(&mut random, far)));
        let mut shown = pictures(&voxels);
        for _ in 0..8 {
            let edit = |random: &mut Random, voxels: &mut VoxelWorld| {
                let [x, z] = voxels.window().unwrap().center;
                let p = [80, 32, 80].map(|n| random.next(n));
                let p = IVec3::new(x * 16 - 32 + p[0], p[1], z * 16 - 32 + p[2]);
                voxels.set_block(p, BlockId([0, 3, 6][random.next(3) as usize]));
            };
            edit(&mut random, &mut voxels);
            voxels.relight();
            shown = same_epoch_means_same_picture(&shown, &voxels);
            let (mut made, since) = voxels.fork();
            made.enter(Some(place(&mut random, far)));
            for _ in 0..random.next(3) {
                edit(&mut random, &mut voxels);
                voxels.relight();
                shown = same_epoch_means_same_picture(&shown, &voxels);
            }
            voxels.adopt(made, since);
            shown = same_epoch_means_same_picture(&shown, &voxels);
        }
        // The same window reached in one go, with the same edits, is the same world.
        let mut plain = voxels.clone();
        plain.enter(None);
        plain.enter(voxels.window().copied());
        assert!(state(&plain) == state(&voxels), "seed {seed}");
        if voxels.is_far_stale() {
            voxels.enter(voxels.window().copied());
        }
        let far = |v: &VoxelWorld| {
            let all = pictures(v).into_iter();
            all.map(|(at, (_, picture))| (at, picture))
                .collect::<Vec<_>>()
        };
        assert!(far(&plain) == far(&voxels), "seed {seed}");
    }
}

#[test]
fn diagonal_chunks_are_remeshed() {
    let mut voxels = VoxelWorld::new();
    for (x, z) in (-20..20).flat_map(|x| (-20..20).map(move |z| (x, z))) {
        voxels.set_block(IVec3::new(x, 0, z), BlockId::STONE);
    }
    let shown = pictures(&voxels);
    voxels.set_block(IVec3::new(0, 1, 0), BlockId::STONE);
    let now = same_epoch_means_same_picture(&shown, &voxels);
    let new = now.iter().filter(|(at, (epoch, _))| shown[at].0 != *epoch);
    assert_eq!(new.count(), 4);
    // Inside of a chunk only that one is drawn again.
    voxels.set_block(IVec3::new(5, 1, 5), BlockId::STONE);
    let last = pictures(&voxels);
    assert_eq!(
        last.iter()
            .filter(|(at, (epoch, _))| now[at].0 != *epoch)
            .count(),
        1
    );
}

#[test]
fn rings_lie_around_each_other() {
    let ring = |level: u8, voxels: &VoxelWorld| {
        let far = voxels.far_chunks().filter(|(_, far)| far.level == level);
        let ground = far.filter(|(pos, far)| pos.y == 0 && !far.mesh.is_empty());
        ground
            .map(|(pos, _)| [pos.x, pos.z])
            .collect::<BTreeSet<_>>()
    };
    let mut voxels = land([0, 0], 1, 2);
    assert_eq!(voxels.far_chunks().count(), 0);
    let far = Window {
        far_radius: 1,
        ..window([0, 0], 2, 2)
    };
    voxels.enter(Some(far));
    // 6x6 chunks of 32 blocks. The window covers four of them and parts of others.
    let near = ring(1, &voxels);
    assert_eq!(near.len(), 36 - 4);
    assert!(near.contains(&[-2, -2]) && near.contains(&[1, 0]) && !near.contains(&[0, 0]));
    // 6x6 chunks of 64 blocks with a hole of 3x3.
    let outer = ring(2, &voxels);
    assert!(
        outer.contains(&[-2, -2]) && !outer.contains(&[-1, 0]),
        "{outer:?}"
    );
    assert_eq!(outer.len(), 36 - 9);

    // The sea is as high as in the window.
    let mut faces_of_sea = 0;
    for (pos, far) in voxels.far_chunks() {
        let sea = voxels.blocks.get(BlockId::WATER).top_albedo.unwrap();
        // The walls below it at a seam look like it, but they are not level.
        let quads = far.mesh.vertices.chunks(4);
        let level = quads.filter(|q| q.iter().all(|v| v.pos[1] == q[0].pos[1]));
        let faces = level.flatten();
        let faces = faces.filter(|v| v.normal[1] == 1.0 && v.color == [sea.r, sea.g, sea.b]);
        for y in faces.map(|v| v.pos[1] + pos.y as f32 * 16.0) {
            assert_eq!(y * (1 << far.level) as f32 - FAR_DROP as f32, 7.0);
            faces_of_sea += 1;
        }
    }
    assert!(faces_of_sea > 0);

    // An edit that is seen only from afar is drawn there.
    let edit = IVec3::new(20, 28, 20);
    voxels.set_block(edit, BlockId::GLOW_AMBER);
    assert!(!voxels.is_far_stale());
    let away = Window {
        center: [5, 0],
        ..far
    };
    voxels.enter(Some(away));
    let glows = |v: &VoxelWorld| {
        let far = v.far_chunks().flat_map(|(_, far)| far.mesh.vertices.iter());
        far.filter(|v| v.emissive[0] > 1.0).count()
    };
    assert_eq!(glows(&voxels), 24);
    voxels.set_block(edit, BlockId::AIR);
    assert!(voxels.is_far_stale());
    voxels.enter(Some(away));
    assert_eq!(glows(&voxels), 0);
    assert!(!voxels.is_far_stale());

    // Neither is what stands in the topmost layer cut off.
    voxels.enter(Some(far));
    voxels.set_block(IVec3::new(20, 31, 20), BlockId::GLOW_AMBER);
    voxels.enter(Some(away));
    assert_eq!(glows(&voxels), 24);
}
