use v2_math::{Color, Vec3};

/// Compact voxel block identifier.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct BlockId(pub u16);

impl BlockId {
    pub const AIR: Self = Self(0);
    pub const GRASS: Self = Self(1);
    pub const DIRT: Self = Self(2);
    pub const STONE: Self = Self(3);
    pub const WOOD: Self = Self(4);
    pub const BRICK: Self = Self(5);
    pub const GLOW_AMBER: Self = Self(6);
    pub const WATER: Self = Self(7);
    pub const SLATE: Self = Self(8);
    pub const SAND: Self = Self(9);
    pub const LEAVES: Self = Self(10);
}

/// PBR appearance and solidity metadata for a block type.
#[derive(Clone, Debug)]
pub struct BlockDef {
    pub name: &'static str,
    pub solid: bool,
    pub opaque: bool,
    pub albedo: Color,
    pub top_albedo: Option<Color>,
    pub roughness: f32,
    pub metallic: f32,
    pub emissive: Vec3,
    /// Light that it gives off, 0 to 15.
    pub light: u8,
    /// Lets light through although nothing is seen behind it.
    pub clear: bool,
}

#[derive(Clone, Debug)]
pub struct BlockRegistry {
    defs: Vec<BlockDef>,
}

impl Default for BlockRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl BlockRegistry {
    pub fn with_defaults() -> Self {
        let defs = vec![
            BlockDef {
                name: "Air",
                solid: false,
                opaque: false,
                albedo: Color::TRANSPARENT,
                top_albedo: None,
                roughness: 1.0,
                metallic: 0.0,
                emissive: Vec3::ZERO,
                light: 0,
                clear: true,
            },
            BlockDef {
                name: "Grass",
                solid: true,
                opaque: true,
                albedo: Color::hex(0x6C5139),
                top_albedo: Some(Color::hex(0x4D8B46)),
                roughness: 0.88,
                metallic: 0.0,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
            BlockDef {
                name: "Dirt",
                solid: true,
                opaque: true,
                albedo: Color::hex(0x6E5037),
                top_albedo: None,
                roughness: 0.92,
                metallic: 0.0,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
            BlockDef {
                name: "Stone",
                solid: true,
                opaque: true,
                albedo: Color::hex(0x7F868F),
                top_albedo: Some(Color::hex(0x8C939C)),
                roughness: 0.78,
                metallic: 0.02,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
            BlockDef {
                name: "Wood",
                solid: true,
                opaque: true,
                albedo: Color::hex(0x8A5D36),
                top_albedo: Some(Color::hex(0x9C6B40)),
                roughness: 0.72,
                metallic: 0.0,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
            BlockDef {
                name: "Brick",
                solid: true,
                opaque: true,
                albedo: Color::hex(0xA44D3D),
                top_albedo: None,
                roughness: 0.80,
                metallic: 0.0,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
            BlockDef {
                name: "Glow Amber",
                solid: true,
                opaque: true,
                albedo: Color::hex(0xF6C453),
                top_albedo: None,
                roughness: 0.28,
                metallic: 0.05,
                emissive: Vec3::new(3.2, 2.0, 0.65),
                light: 14,
                clear: false,
            },
            BlockDef {
                name: "Water",
                solid: false,
                opaque: true,
                albedo: Color::hex(0x2F7EA3),
                top_albedo: Some(Color::hex(0x3B98BE)),
                roughness: 0.14,
                metallic: 0.05,
                emissive: Vec3::ZERO,
                light: 0,
                clear: true,
            },
            BlockDef {
                name: "Slate",
                solid: true,
                opaque: true,
                albedo: Color::hex(0x47505E),
                top_albedo: Some(Color::hex(0x525C6C)),
                roughness: 0.62,
                metallic: 0.08,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
            BlockDef {
                name: "Sand",
                solid: true,
                opaque: true,
                albedo: Color::hex(0xC9B483),
                top_albedo: None,
                roughness: 0.90,
                metallic: 0.0,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
            BlockDef {
                name: "Leaves",
                solid: false,
                opaque: true,
                albedo: Color::hex(0x3F7A38),
                top_albedo: Some(Color::hex(0x4C8C41)),
                roughness: 0.90,
                metallic: 0.0,
                emissive: Vec3::ZERO,
                light: 0,
                clear: false,
            },
        ];
        Self { defs }
    }

    #[inline]
    pub fn get(&self, id: BlockId) -> &BlockDef {
        self.defs.get(id.0 as usize).unwrap_or(&self.defs[0])
    }

    pub fn ids(&self) -> impl Iterator<Item = BlockId> + use<> {
        (0..self.defs.len() as u16).map(BlockId)
    }

    #[inline]
    pub fn contains(&self, id: BlockId) -> bool {
        (id.0 as usize) < self.defs.len()
    }

    /// Resolves a block by its stable name (scene files store names, not numeric ids).
    pub fn find(&self, name: &str) -> Option<BlockId> {
        self.defs
            .iter()
            .position(|d| d.name == name)
            .map(|i| BlockId(i as u16))
    }

    #[inline]
    pub fn is_solid(&self, id: BlockId) -> bool {
        self.get(id).solid
    }

    #[inline]
    pub fn is_opaque(&self, id: BlockId) -> bool {
        self.get(id).opaque
    }
}
