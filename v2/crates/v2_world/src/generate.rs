use crate::{BlockId, CHUNK_SIZE, Chunk};

const SCALE: i64 = 65_536;
/// Water stands up to here where the ground is lower.
pub const SEA_LEVEL: i64 = 6;
/// How far a crown reaches from its trunk.
const CROWN: i64 = 3;
/// Side of the squares that have at most one plant each.
const CELL: i64 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Biome {
    Ocean,
    Plains,
    Mountains,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Column {
    /// Block on top, 0 to 31.
    pub height: i64,
    pub biome: Biome,
}

/// Land made of nothing but a seed: every chunk comes out the same, whenever it is made.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Generator {
    pub seed: u64,
    pub vegetation: bool,
}

struct Plant {
    x: i64,
    z: i64,
    ground: i64,
    trunk: i64,
    radius: i64,
}

impl Generator {
    pub fn column(&self, x: i64, z: i64) -> Column {
        Land::new(self.seed).column(x, z)
    }

    /// The chunks of a column that begins at layer 0.
    pub fn chunks(&self, x: i32, z: i32, layers: usize) -> Vec<Chunk> {
        let size = CHUNK_SIZE as i64;
        let (left, back) = (x as i64 * size, z as i64 * size);
        let mut land = Land::new(self.seed);
        let mut chunks: Vec<_> = (0..layers).map(|_| Chunk::new()).collect();
        for z in 0..size {
            for x in 0..size {
                let column = land.column(left + x, back + z);
                for y in 0..=column.height.max(SEA_LEVEL) {
                    if let Some(chunk) = chunks.get_mut((y / size) as usize) {
                        chunk.put(x as usize, (y % size) as usize, z as usize, column.block(y));
                    }
                }
            }
        }
        if self.vegetation {
            let cells = |at: i64| (at - CROWN).div_euclid(CELL)..=(at + size + 2).div_euclid(CELL);
            for z in cells(back) {
                for plant in cells(left).filter_map(|x| land.plant(x, z)) {
                    plant.grow([left, back], &mut chunks);
                }
            }
        }
        for chunk in &mut chunks {
            chunk.count();
            chunk.changed = self.stamp();
        }
        chunks
    }

    /// Stands for the blocks of everything that it makes.
    fn stamp(&self) -> u64 {
        mix(self.seed ^ self.vegetation as u64) | 1 << 63
    }
}

impl Column {
    fn block(&self, y: i64) -> BlockId {
        let Self { height, biome } = *self;
        if y > height {
            match y <= SEA_LEVEL {
                true => BlockId::WATER,
                false => BlockId::AIR,
            }
        } else if biome == Biome::Mountains && height > 18 {
            BlockId::STONE
        } else if y == height && biome != Biome::Ocean {
            BlockId::GRASS
        } else if y >= height - 3 {
            BlockId::DIRT
        } else {
            BlockId::STONE
        }
    }
}

impl Plant {
    fn grow(&self, [left, back]: [i64; 2], chunks: &mut [Chunk]) {
        let size = CHUNK_SIZE as i64;
        let mut put = |dx: i64, y: i64, dz: i64, block| {
            let (x, z) = (self.x + dx - left, self.z + dz - back);
            if !(0..size).contains(&x) || !(0..size).contains(&z) {
                return;
            }
            let Some(chunk) = chunks.get_mut((y / size) as usize) else {
                return;
            };
            let (x, y, z) = (x as usize, (y % size) as usize, z as usize);
            // The wood of a plant comes last and takes the place of leaves, also of a neighbour.
            let there = chunk.get(x, y, z);
            if there == BlockId::AIR || there == BlockId::LEAVES {
                chunk.put(x, y, z, block);
            }
        };
        let r = self.radius;
        for dy in -1..=2 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dz * dz + 2 * dy * dy <= r * r {
                        put(dx, self.ground + self.trunk + dy + 1, dz, BlockId::LEAVES);
                    }
                }
            }
        }
        for dy in 1..=self.trunk {
            put(0, self.ground + dy, 0, BlockId::WOOD);
        }
    }
}

/// The noises of the ground.
struct Land {
    continent: Noise,
    mountains: Noise,
    detail: Noise,
    fine: Noise,
    seed: u64,
}

impl Land {
    fn new(seed: u64) -> Self {
        Self {
            continent: Noise::new(128, seed),
            mountains: Noise::new(192, seed ^ 0x92a7),
            detail: Noise::new(32, seed ^ 0x7fc3),
            fine: Noise::new(8, seed ^ 0xc421),
            seed,
        }
    }

    fn column(&mut self, x: i64, z: i64) -> Column {
        let mountains = (self.mountains.at(x, z) - SCALE / 2).max(0) * 2;
        let detail = self.detail.at(x, z);
        let ground = self.continent.at(x, z) * 10 + mountains * detail * 16 / SCALE;
        let height = (ground + detail * 4 + self.fine.at(x, z)) / SCALE;
        let biome = if height < SEA_LEVEL {
            Biome::Ocean
        } else if mountains > SCALE / 3 {
            Biome::Mountains
        } else {
            Biome::Plains
        };
        Column { height, biome }
    }

    fn plant(&mut self, cell_x: i64, cell_z: i64) -> Option<Plant> {
        let z = scramble(cell_z as u64 ^ 0x763e_91a5);
        let hash = scramble(self.seed ^ scramble(cell_x as u64) ^ z);
        if hash % 5 > 2 {
            return None;
        }
        let x = cell_x * CELL + (hash >> 8) as i64 % CELL;
        let z = cell_z * CELL + (hash >> 16) as i64 % CELL;
        let Column { height, biome } = self.column(x, z);
        if biome != Biome::Plains || height <= SEA_LEVEL {
            return None;
        }
        let (trunk, radius) = match hash % 5 {
            0 => (4 + ((hash >> 24) % 3) as i64, CROWN),
            _ => (1, 2),
        };
        Some(Plant {
            x,
            z,
            ground: height,
            trunk,
            radius,
        })
    }
}

/// Values between 0 and `SCALE`, random at the corners of squares and smooth between them. It
/// remembers the last square, because neighbours are asked for one after another.
struct Noise {
    period: i64,
    seed: u64,
    cell: Option<[i64; 2]>,
    corners: [i64; 4],
}

impl Noise {
    fn new(period: i64, seed: u64) -> Self {
        Self {
            period,
            seed,
            cell: None,
            corners: [0; 4],
        }
    }

    fn at(&mut self, x: i64, z: i64) -> i64 {
        let period = self.period;
        let cell = [x.div_euclid(period), z.div_euclid(period)];
        if self.cell != Some(cell) {
            self.cell = Some(cell);
            self.corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| {
                let (x, z) = (cell[0] + dx, cell[1] + dz);
                (mix(self.seed ^ mix(x as u64) ^ mix(z as u64 ^ 0x517c_c1b7)) & 0xffff) as i64
            });
        }
        let smooth = |inside: i64| {
            let t = inside * SCALE / period;
            t * t / SCALE * (3 * SCALE - 2 * t) / SCALE
        };
        let between = |a: i64, b: i64, t: i64| a + (b - a) * t / SCALE;
        let [a, b, c, d] = self.corners;
        let t = smooth(x.rem_euclid(period));
        let (near, far) = (between(a, b, t), between(c, d, t));
        between(near, far, smooth(z.rem_euclid(period)))
    }
}

fn mix(n: u64) -> u64 {
    scramble(n.wrapping_add(0x9e37_79b9_7f4a_7c15))
}

fn scramble(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}
