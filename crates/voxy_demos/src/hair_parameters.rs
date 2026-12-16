//! Validated hairstyle-generation controls for the Cosserat hair groom.
//!
//! The canonical anatomical groom is the all-default parameter set: an empty JSON
//! patch `{}` reproduces the historical 469-guide short layered groom bit-for-bit.
//! Non-default controls are split into three independent groups:
//!
//! * **geometry** (`style`, `length_m`, `density`, parting/hairline, fringe, volume,
//!   layering, wave/curl, tie/updo): any change regenerates the guide curves through
//!   [`crate::hair_generator`].
//! * **followers** (`frizz`, `flyaways`, `clump_strength`, `clump_size`): changes only
//!   the 60 render-follower offsets per guide, keeping the physical guide curves.
//! * **fibre material** (`strand_thickness_mm`, `eumelanin`, `pheomelanin`, `gray`,
//!   `roughness`, `cuticle`): changes render colour/radius and the material profile;
//!   guide curves and solver state are untouched.
//! * **light and colour** (`ao_strength`, `tip_*_delta`, `highlight_strength`,
//!   `highlight_frequency`, `lowlight_strength`, `color_variation`): bakes
//!   root→tip pigment gradients, highlight/lowlight ribbons, per-clump/fibre
//!   variation into `color.rgb` and exposure/AO into `color.a`; guide curves and
//!   solver state are untouched. All-zero new controls keep the historical RGB
//!   stream exactly; `ao_strength` defaults to `1.0`, so the default groom gains
//!   varied `color.a` while its geometry/solver/RGB stay bit-identical.
//!
//! # Render vertex encoding contract
//!
//! The hair generator/append path publishes the following `SceneVertex` stream for
//! every rendered hair fibre (see `docs/hair.md`):
//!
//! * `position`: fibre centre/section position in model space (metres).
//! * `uv.x = -7.0`: hair-material marker used by the renderer and `partition_hair`.
//! * `uv.y = t`: normalised arc position along the guide, `0` at the follicle to `1`
//!   at the tip (constant across the four sides of one section ring).
//! * `color.rgb`: linear-light fibre colour from [`hair_fibre_color`]: root→tip
//!   pigment gradient (`smoothstep(t)` toward `eumelanin + tip_eumelanin_delta`,
//!   etc.), per-clump/fibre variation, highlight/lowlight ribbons, then
//!   [`pigment_rgb`] × guide shade × per-fibre variation. At default controls it is
//!   exactly the canonical `(0.055, 0.022, 0.009) * shade` with
//!   `shade = 0.8 + ((guide + fibre) % 7) * 0.04`.
//! * `color.a`: fibre exposure/AO from [`hair_fibre_exposure`] in `[0.15, 1.0]`.
//!   Deterministic: root darkening near the scalp, lower exposure on back and
//!   low/under layers and on inner follower fibres, ~`1.0` on outer/flyaway fibres;
//!   `ao_strength` scales the effect (`0` ⇒ all `1.0`). The hair BSDF multiplies
//!   the shaded response by this channel (`HAIR_AO_STRENGTH = 1.0` composer
//!   default applies the vertex alpha directly). The resident GPU-scatter path
//!   (`FiberSurfaceInput`/`fiber_surface.wgsl`) still writes `1.0`; AO and the new
//!   colour effects apply to the CPU `append`/`append_with_normals`/LOD stream.
//! * tangent stream (`append_with_normals` / `FiberSurfaceFrame`): the guide
//!   material frame supplies the fibre direction (`w_blue`/`z` axis); the radial
//!   section normals are `±u`, `±v`. The shader receives the director through the
//!   renderer's tangent stream where applicable.
//!
//! `roughness`, `cuticle`, `strand_thickness_mm` are material controls and are not
//! packed into `SceneVertex`; `strand_thickness_mm` scales physical rod radius,
//! mass and contact radius as well as the render fibre radius (also when only
//! material controls change on the canonical geometry), while `roughness` and
//! `cuticle` are exposed through [`HairSurfaceMaterial`] and consumed by the
//! composed hair BSDF material (`hair_bsdf::hair_material_shader`).
use crate::DemoError;

/// Linear-light colour of the canonical brown groom at the default pigment.
pub const CANONICAL_BROWN_LINEAR: [f32; 3] = [0.055, 0.022, 0.009];
/// Default eumelanin concentration.
pub const DEFAULT_EUMELANIN: f32 = 0.80;
/// Default pheomelanin concentration.
pub const DEFAULT_PHEOMELANIN: f32 = 0.20;
/// Default grey-hair fraction.
pub const DEFAULT_GRAY: f32 = 0.0;
/// Default strand diameter in millimetres (80 micrometres, matching `HairMaterial`).
pub const DEFAULT_STRAND_THICKNESS_MM: f32 = 0.08;
/// Canonical physical strand radius in metres (`HairMaterial::default().radius`).
pub(crate) const CANONICAL_STRAND_RADIUS_M: f64 = 40e-6;
/// Default render-follower count per guide; fixed by the render topology.
pub const FOLLOWERS_PER_GUIDE: usize = 60;
/// Canonical guide count (469) used as the density reference.
pub const CANONICAL_GUIDE_COUNT: usize = 469;
/// Bounds for generated guide counts; the data-oriented renderer keeps 60
/// followers per guide, so the guide count is the only variable count.
pub const MIN_GUIDE_COUNT: usize = 120;
/// Upper bound for generated guide counts.
pub const MAX_GUIDE_COUNT: usize = 640;

const EUMELANIN_SIGMA: [f32; 3] = [2.6, 3.4, 3.9];
const PHEOMELANIN_SIGMA: [f32; 3] = [0.2, 2.0, 3.2];
const GRAY_TARGET_LINEAR: [f32; 3] = [0.20, 0.20, 0.21];

/// Hairstyle archetype. The default [`Hairstyle::ShortLayered`] is the canonical groom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hairstyle {
    /// Canonical short layered groom with a short front fringe.
    ShortLayered,
    /// Long straight hair without a fringe, swept around the face.
    Straight,
    /// Sleek, high-shine long hair with a centre part and strong clumping.
    SleekLong,
    /// Shoulder-length hair with soft, low-amplitude waves.
    SoftWaves,
    /// Longer hair with loose beach waves and flyaways.
    BeachWaves,
    /// Chin-length rounded bob.
    Bob,
    /// Collarbone-length lob.
    Lob,
    /// Cropped pixie cut with root lift.
    Pixie,
    /// Defined curls with medium coil radius.
    Curly,
    /// Tight coily texture with a compact halo.
    Coily,
    /// Full afro volume with frizz and flyaways.
    Afro,
    /// Side-swept bangs framing the face.
    SideSweptBangs,
    /// Long graduated layers.
    LongLayered,
    /// High ponytail gathered at the back crown.
    HighPonytail,
    /// Low ponytail gathered at the nape.
    LowPonytail,
    /// Bun gathered on the back of the head.
    Bun,
    /// Low bun at the nape.
    LowBun,
    /// Half-up style: top gathered into a tail, lower hair loose.
    HalfUp,
    /// Two tails gathered at the sides.
    TwinTails,
    /// Single back braid.
    Braid,
    /// Braid wrapped around the head like a crown.
    BraidedCrown,
    /// Two-strand fishtail/herringbone braid.
    FishtailBraid,
    /// Two buns high on the sides of the head.
    SpaceBuns,
}
impl Hairstyle {
    /// Every style in schema order.
    pub const ALL: [Self; 23] = [
        Self::ShortLayered,
        Self::Straight,
        Self::SleekLong,
        Self::SoftWaves,
        Self::BeachWaves,
        Self::Bob,
        Self::Lob,
        Self::Pixie,
        Self::Curly,
        Self::Coily,
        Self::Afro,
        Self::SideSweptBangs,
        Self::LongLayered,
        Self::HighPonytail,
        Self::LowPonytail,
        Self::Bun,
        Self::LowBun,
        Self::HalfUp,
        Self::TwinTails,
        Self::Braid,
        Self::BraidedCrown,
        Self::FishtailBraid,
        Self::SpaceBuns,
    ];
    /// Stable JSON/schema name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShortLayered => "short-layered",
            Self::Straight => "straight",
            Self::SleekLong => "sleek-long",
            Self::SoftWaves => "soft-waves",
            Self::BeachWaves => "beach-waves",
            Self::Bob => "bob",
            Self::Lob => "lob",
            Self::Pixie => "pixie",
            Self::Curly => "curly",
            Self::Coily => "coily",
            Self::Afro => "afro",
            Self::SideSweptBangs => "side-swept-bangs",
            Self::LongLayered => "long-layered",
            Self::HighPonytail => "high-ponytail",
            Self::LowPonytail => "low-ponytail",
            Self::Bun => "bun",
            Self::LowBun => "low-bun",
            Self::HalfUp => "half-up",
            Self::TwinTails => "twin-tails",
            Self::Braid => "braid",
            Self::BraidedCrown => "braided-crown",
            Self::FishtailBraid => "fishtail-braid",
            Self::SpaceBuns => "space-buns",
        }
    }
    /// Parses a stable name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.as_str() == name)
    }
    /// Whether this archetype is tied/updo-shaped by default.
    pub fn is_tied(self) -> bool {
        !matches!(self.auto_tie(), TieStyle::None)
    }
    /// Default tie form when `tie_style = "auto"`.
    pub fn auto_tie(self) -> TieStyle {
        match self {
            Self::HighPonytail => TieStyle::Ponytail,
            Self::LowPonytail => TieStyle::LowPonytail,
            Self::Bun => TieStyle::Bun,
            Self::LowBun => TieStyle::LowBun,
            Self::HalfUp => TieStyle::HalfUp,
            Self::TwinTails => TieStyle::TwinTails,
            Self::Braid => TieStyle::Braid,
            Self::BraidedCrown => TieStyle::BraidedCrown,
            Self::FishtailBraid => TieStyle::FishtailBraid,
            Self::SpaceBuns => TieStyle::SpaceBuns,
            _ => TieStyle::None,
        }
    }
    /// Whether the style is gathered/groomed with authored hold.
    pub fn uses_hold(self) -> bool {
        self.is_tied()
    }
}

/// Tie/updo family. `Auto` resolves from [`Hairstyle::auto_tie`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TieStyle {
    /// Follow the hairstyle archetype.
    Auto,
    /// Loose, untied hair.
    None,
    /// High or low ponytail selected by `tie_height`.
    Ponytail,
    /// High ponytail (same topology as `Ponytail`, near-crown tie).
    HighPonytail,
    /// Low ponytail (same topology as `Ponytail`, nape tie).
    LowPonytail,
    /// Bun on the back of the head.
    Bun,
    /// Low bun at the nape.
    LowBun,
    /// Half-up: top gathered, lower hair loose.
    HalfUp,
    /// Two tails, one per side.
    TwinTails,
    /// Single back braid.
    Braid,
    /// Braid wrapped around the head.
    BraidedCrown,
    /// Two-strand fishtail/herringbone braid.
    FishtailBraid,
    /// Two buns on the upper sides of the head.
    SpaceBuns,
}
impl TieStyle {
    /// Every tie style in schema order.
    pub const ALL: [Self; 13] = [
        Self::Auto,
        Self::None,
        Self::Ponytail,
        Self::HighPonytail,
        Self::LowPonytail,
        Self::Bun,
        Self::LowBun,
        Self::HalfUp,
        Self::TwinTails,
        Self::Braid,
        Self::BraidedCrown,
        Self::FishtailBraid,
        Self::SpaceBuns,
    ];
    /// Stable JSON/schema name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::None => "none",
            Self::Ponytail => "ponytail",
            Self::HighPonytail => "high-ponytail",
            Self::LowPonytail => "low-ponytail",
            Self::Bun => "bun",
            Self::LowBun => "low-bun",
            Self::HalfUp => "half-up",
            Self::TwinTails => "twin-tails",
            Self::Braid => "braid",
            Self::BraidedCrown => "braided-crown",
            Self::FishtailBraid => "fishtail-braid",
            Self::SpaceBuns => "space-buns",
        }
    }
    /// Parses a stable name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tie| tie.as_str() == name)
    }
}
/// Hair parting family. `Left`/`Right` are the wearer's anatomical sides
/// (`+X` is anatomical left in this model, matching `FaceParameters`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parting {
    /// No part line.
    None,
    /// Centre part.
    Center,
    /// Part on the anatomical left (`+X`).
    Left,
    /// Part on the anatomical right (`-X`).
    Right,
}
impl Parting {
    /// Every parting in schema order.
    pub const ALL: [Self; 4] = [Self::None, Self::Center, Self::Left, Self::Right];
    /// Stable JSON/schema name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Center => "center",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
    /// Parses a stable name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == name)
    }
    /// Lateral part-line position in model metres (`None` -> `None`).
    pub fn line_x(self) -> Option<f32> {
        match self {
            Self::None => None,
            Self::Center => Some(0.0),
            Self::Left => Some(0.022),
            Self::Right => Some(-0.022),
        }
    }
}

/// Material profile exposed to hair shaders/material previews. None of these are
/// packed into `SceneVertex`; the vertex contract is documented at module level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairSurfaceMaterial {
    /// Fibre roughness in `0..=1` (root mean square slope scale).
    pub roughness: f32,
    /// Cuticle tilt/scale strength in `0..=1`.
    pub cuticle: f32,
    /// Render strand radius in metres, derived from `strand_thickness_mm`.
    pub strand_radius_m: f32,
    /// Linear-light base fibre colour before guide/fibre shading.
    pub fibre_color_linear: [f32; 3],
}

#[derive(Clone, Copy)]
struct Control {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    default: f64,
    min: f64,
    max: f64,
    step: f64,
    unit: &'static str,
    options: &'static [&'static str],
}
#[allow(clippy::too_many_arguments)]
const fn number(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    default: f64,
    min: f64,
    max: f64,
    step: f64,
    unit: &'static str,
) -> Control {
    Control {
        key,
        group,
        label,
        default,
        min,
        max,
        step,
        unit,
        options: &[],
    }
}
const fn choice(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    options: &'static [&'static str],
) -> Control {
    Control {
        key,
        group,
        label,
        default: 0.0,
        min: 0.0,
        max: 0.0,
        step: 0.0,
        unit: "",
        options,
    }
}

const STYLE_OPTIONS: &[&str] = &[
    "short-layered",
    "straight",
    "sleek-long",
    "soft-waves",
    "beach-waves",
    "bob",
    "lob",
    "pixie",
    "curly",
    "coily",
    "afro",
    "side-swept-bangs",
    "long-layered",
    "high-ponytail",
    "low-ponytail",
    "bun",
    "low-bun",
    "half-up",
    "twin-tails",
    "braid",
    "braided-crown",
    "fishtail-braid",
    "space-buns",
];
const PARTING_OPTIONS: &[&str] = &["none", "center", "left", "right"];
const TIE_OPTIONS: &[&str] = &[
    "auto",
    "none",
    "ponytail",
    "high-ponytail",
    "low-ponytail",
    "bun",
    "low-bun",
    "half-up",
    "twin-tails",
    "braid",
    "braided-crown",
    "fishtail-braid",
    "space-buns",
];

const CONTROLS: &[Control] = &[
    choice("style", "Причёска", "Тип причёски", STYLE_OPTIONS),
    number(
        "length_m",
        "Причёска",
        "Длина",
        0.30,
        0.06,
        0.85,
        0.005,
        "m",
    ),
    number(
        "density",
        "Причёска",
        "Плотность (число направляющих)",
        1.0,
        0.35,
        1.7,
        0.05,
        "×",
    ),
    number(
        "volume_lift",
        "Причёска",
        "Объём у корней",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "layering",
        "Причёска",
        "Каскадность",
        0.30,
        0.0,
        1.0,
        0.05,
        "",
    ),
    choice("parting", "Линия роста и пробор", "Пробор", PARTING_OPTIONS),
    number(
        "parting_depth",
        "Линия роста и пробор",
        "Глубина пробора",
        0.5,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "hairline_height",
        "Линия роста и пробор",
        "Высота линии роста",
        0.5,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "temple_recession",
        "Линия роста и пробор",
        "Залысины у висков",
        0.5,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "fringe_length_m",
        "Чёлка",
        "Длина чёлки (0 — без чёлки)",
        0.05,
        0.0,
        0.30,
        0.005,
        "m",
    ),
    number(
        "fringe_width_m",
        "Чёлка",
        "Полуширина чёлки",
        0.08,
        0.01,
        0.20,
        0.005,
        "m",
    ),
    number(
        "fringe_side_sweep",
        "Чёлка",
        "Зачёс чёлки в сторону",
        0.0,
        -1.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "wave_amplitude_m",
        "Текстура",
        "Амплитуда волны (доп.)",
        0.0,
        0.0,
        0.03,
        0.001,
        "m",
    ),
    number(
        "wave_frequency",
        "Текстура",
        "Частота волны (доп.)",
        0.0,
        0.0,
        40.0,
        1.0,
        "cycles/m",
    ),
    number(
        "curl_radius_m",
        "Текстура",
        "Радиус завитка",
        0.010,
        0.003,
        0.04,
        0.001,
        "m",
    ),
    number(
        "curl_tightness",
        "Текстура",
        "Тугость завитка (доп.)",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "frizz",
        "Текстура",
        "Пушение (frizz)",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "flyaways",
        "Текстура",
        "Выбившиеся волоски",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "clump_strength",
        "Текстура",
        "Сила склейки прядей",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "clump_size",
        "Текстура",
        "Размер пряди",
        0.5,
        0.0,
        1.0,
        0.05,
        "",
    ),
    choice(
        "tie_style",
        "Причёски с завязкой",
        "Тип завязки",
        TIE_OPTIONS,
    ),
    number(
        "tie_height",
        "Причёски с завязкой",
        "Высота завязки",
        0.75,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "tie_tightness",
        "Причёски с завязкой",
        "Тугость завязки",
        0.70,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "tie_hold",
        "Причёски с завязкой",
        "Фиксация укладки",
        0.90,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "strand_thickness_mm",
        "Волос",
        "Толщина волоса",
        0.08,
        0.03,
        0.20,
        0.005,
        "mm",
    ),
    number(
        "eumelanin",
        "Волос",
        "Эумеланин (темнота)",
        0.80,
        0.0,
        1.0,
        0.02,
        "",
    ),
    number(
        "pheomelanin",
        "Волос",
        "Феомеланин (рыжина)",
        0.20,
        0.0,
        1.0,
        0.02,
        "",
    ),
    number("gray", "Волос", "Седина", 0.0, 0.0, 1.0, 0.02, ""),
    number(
        "roughness",
        "Волос",
        "Шероховатость",
        0.35,
        0.0,
        1.0,
        0.02,
        "",
    ),
    number("cuticle", "Волос", "Кутикула", 0.50, 0.0, 1.0, 0.05, ""),
    number(
        "ao_strength",
        "Свет и цвет",
        "Затенение корней и нижних слоёв (AO)",
        1.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "tip_eumelanin_delta",
        "Свет и цвет",
        "Сдвиг эумеланина к кончикам",
        0.0,
        -0.80,
        0.80,
        0.02,
        "",
    ),
    number(
        "tip_pheomelanin_delta",
        "Свет и цвет",
        "Сдвиг феомеланина к кончикам",
        0.0,
        -0.80,
        0.80,
        0.02,
        "",
    ),
    number(
        "tip_gray_delta",
        "Свет и цвет",
        "Сдвиг седины к кончикам",
        0.0,
        -1.0,
        1.0,
        0.02,
        "",
    ),
    number(
        "highlight_strength",
        "Свет и цвет",
        "Блики (highlight)",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "highlight_frequency",
        "Свет и цвет",
        "Частота бликов",
        2.0,
        0.0,
        12.0,
        0.5,
        "cycles",
    ),
    number(
        "lowlight_strength",
        "Свет и цвет",
        "Тёмные пряди (lowlight)",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
    number(
        "color_variation",
        "Свет и цвет",
        "Разброс цвета прядей",
        0.0,
        0.0,
        1.0,
        0.05,
        "",
    ),
];

fn all_controls() -> impl Iterator<Item = &'static Control> {
    CONTROLS.iter()
}

fn control(key: &str) -> Option<&'static Control> {
    all_controls().find(|c| c.key == key)
}

fn default_option(c: &Control) -> &'static str {
    if c.key == "style" {
        "short-layered"
    } else if c.key == "tie_style" {
        "auto"
    } else {
        c.options.first().copied().unwrap_or("")
    }
}

/// Complete validated hairstyle parameter set. Fields are public for ergonomic
/// construction; call [`HairParameters::validate`] before using hand-built values.
#[derive(Clone, Debug, PartialEq)]
pub struct HairParameters {
    /// Hairstyle archetype.
    pub style: Hairstyle,
    /// Requested guide length in metres, clamped by the style maximum.
    pub length_m: f32,
    /// Guide density relative to the canonical 469 guides.
    pub density: f32,
    /// Additional root volume/lift, added to the style base.
    pub volume_lift: f32,
    /// Additional layering/length variation, added to the style base.
    pub layering: f32,
    /// Parting family.
    pub parting: Parting,
    /// Part-line depth (`0` short part near the front hairline, `1` full part
    /// back to the crown). The exclusion band is evaluated for `z > 0.10 -
    /// 0.09 * parting_depth`.
    pub parting_depth: f32,
    /// Front hairline height (`0` low, `0.5` canonical, `1` high/receded).
    pub hairline_height: f32,
    /// Temple recession (`0` low temples, `0.5` canonical, `1` receded).
    pub temple_recession: f32,
    /// Front fringe length in metres; `0` disables the fringe zone.
    pub fringe_length_m: f32,
    /// Front fringe half-width in metres.
    pub fringe_width_m: f32,
    /// Lateral fringe sweep in `-1..=1` (`+1` toward `+X`).
    pub fringe_side_sweep: f32,
    /// Additional wave amplitude in metres, added to the style base.
    pub wave_amplitude_m: f32,
    /// Additional wave frequency in cycles per metre, added to the style base.
    pub wave_frequency: f32,
    /// Coil radius used when the effective curl tightness is positive.
    pub curl_radius_m: f32,
    /// Additional curl/coil tightness in `0..=1`, added to the style base.
    pub curl_tightness: f32,
    /// Follower frizz in `0..=1`.
    pub frizz: f32,
    /// Follower flyaway outliers in `0..=1`.
    pub flyaways: f32,
    /// Follower clumping strength in `0..=1`.
    pub clump_strength: f32,
    /// Follower clump size in `0..=1`.
    pub clump_size: f32,
    /// Tie/updo family (`Auto` follows the style archetype).
    pub tie_style: TieStyle,
    /// Tie height (`0` nape/low, `1` crown/high).
    pub tie_height: f32,
    /// Tie tightness (`0` loose, `1` tight); pulls gathered curves toward the tie.
    pub tie_tightness: f32,
    /// Authored styling hold (`0` natural, `1` maximum product stiffness).
    pub tie_hold: f32,
    /// Strand diameter in millimetres.
    pub strand_thickness_mm: f32,
    /// Eumelanin concentration in `0..=1`.
    pub eumelanin: f32,
    /// Pheomelanin concentration in `0..=1`.
    pub pheomelanin: f32,
    /// Grey fraction in `0..=1`.
    pub gray: f32,
    /// Fibre roughness in `0..=1`.
    pub roughness: f32,
    /// Cuticle tilt/scale strength in `0..=1`.
    pub cuticle: f32,
    /// Strength of the baked per-fibre exposure/AO channel (`0` disables, all
    /// `color.a = 1.0`).
    pub ao_strength: f32,
    /// Eumelanin shift from root to tip (negative lightens the tips).
    pub tip_eumelanin_delta: f32,
    /// Pheomelanin shift from root to tip.
    pub tip_pheomelanin_delta: f32,
    /// Grey-fraction shift from root to tip.
    pub tip_gray_delta: f32,
    /// Sun-kissed highlight ribbon strength in `0..=1`.
    pub highlight_strength: f32,
    /// Highlight ribbon cycles per guide length.
    pub highlight_frequency: f32,
    /// Dark lowlight ribbon strength in `0..=1`.
    pub lowlight_strength: f32,
    /// Per-clump/per-fibre pigment and shade variation in `0..=1`.
    pub color_variation: f32,
}

impl Default for HairParameters {
    fn default() -> Self {
        Self {
            style: Hairstyle::ShortLayered,
            length_m: 0.30,
            density: 1.0,
            volume_lift: 0.0,
            layering: 0.30,
            parting: Parting::None,
            parting_depth: 0.5,
            hairline_height: 0.5,
            temple_recession: 0.5,
            fringe_length_m: 0.05,
            fringe_width_m: 0.08,
            fringe_side_sweep: 0.0,
            wave_amplitude_m: 0.0,
            wave_frequency: 0.0,
            curl_radius_m: 0.010,
            curl_tightness: 0.0,
            frizz: 0.0,
            flyaways: 0.0,
            clump_strength: 0.0,
            clump_size: 0.5,
            tie_style: TieStyle::Auto,
            tie_height: 0.75,
            tie_tightness: 0.70,
            tie_hold: 0.90,
            strand_thickness_mm: DEFAULT_STRAND_THICKNESS_MM,
            eumelanin: DEFAULT_EUMELANIN,
            pheomelanin: DEFAULT_PHEOMELANIN,
            gray: DEFAULT_GRAY,
            roughness: 0.35,
            cuticle: 0.50,
            ao_strength: 1.0,
            tip_eumelanin_delta: 0.0,
            tip_pheomelanin_delta: 0.0,
            tip_gray_delta: 0.0,
            highlight_strength: 0.0,
            highlight_frequency: 2.0,
            lowlight_strength: 0.0,
            color_variation: 0.0,
        }
    }
}

impl HairParameters {
    /// Numeric control value by schema key.
    pub fn value(&self, key: &str) -> Option<f32> {
        Some(match key {
            "length_m" => self.length_m,
            "density" => self.density,
            "volume_lift" => self.volume_lift,
            "layering" => self.layering,
            "parting_depth" => self.parting_depth,
            "hairline_height" => self.hairline_height,
            "temple_recession" => self.temple_recession,
            "fringe_length_m" => self.fringe_length_m,
            "fringe_width_m" => self.fringe_width_m,
            "fringe_side_sweep" => self.fringe_side_sweep,
            "wave_amplitude_m" => self.wave_amplitude_m,
            "wave_frequency" => self.wave_frequency,
            "curl_radius_m" => self.curl_radius_m,
            "curl_tightness" => self.curl_tightness,
            "frizz" => self.frizz,
            "flyaways" => self.flyaways,
            "clump_strength" => self.clump_strength,
            "clump_size" => self.clump_size,
            "tie_height" => self.tie_height,
            "tie_tightness" => self.tie_tightness,
            "tie_hold" => self.tie_hold,
            "strand_thickness_mm" => self.strand_thickness_mm,
            "eumelanin" => self.eumelanin,
            "pheomelanin" => self.pheomelanin,
            "gray" => self.gray,
            "roughness" => self.roughness,
            "cuticle" => self.cuticle,
            "ao_strength" => self.ao_strength,
            "tip_eumelanin_delta" => self.tip_eumelanin_delta,
            "tip_pheomelanin_delta" => self.tip_pheomelanin_delta,
            "tip_gray_delta" => self.tip_gray_delta,
            "highlight_strength" => self.highlight_strength,
            "highlight_frequency" => self.highlight_frequency,
            "lowlight_strength" => self.lowlight_strength,
            "color_variation" => self.color_variation,
            _ => return None,
        })
    }
    /// Enum control value by schema key.
    pub fn option(&self, key: &str) -> Option<&'static str> {
        Some(match key {
            "style" => self.style.as_str(),
            "parting" => self.parting.as_str(),
            "tie_style" => self.tie_style.as_str(),
            _ => return None,
        })
    }
    fn set_numeric(&mut self, key: &str, value: f32) -> bool {
        match key {
            "length_m" => self.length_m = value,
            "density" => self.density = value,
            "volume_lift" => self.volume_lift = value,
            "layering" => self.layering = value,
            "parting_depth" => self.parting_depth = value,
            "hairline_height" => self.hairline_height = value,
            "temple_recession" => self.temple_recession = value,
            "fringe_length_m" => self.fringe_length_m = value,
            "fringe_width_m" => self.fringe_width_m = value,
            "fringe_side_sweep" => self.fringe_side_sweep = value,
            "wave_amplitude_m" => self.wave_amplitude_m = value,
            "wave_frequency" => self.wave_frequency = value,
            "curl_radius_m" => self.curl_radius_m = value,
            "curl_tightness" => self.curl_tightness = value,
            "frizz" => self.frizz = value,
            "flyaways" => self.flyaways = value,
            "clump_strength" => self.clump_strength = value,
            "clump_size" => self.clump_size = value,
            "tie_height" => self.tie_height = value,
            "tie_tightness" => self.tie_tightness = value,
            "tie_hold" => self.tie_hold = value,
            "strand_thickness_mm" => self.strand_thickness_mm = value,
            "eumelanin" => self.eumelanin = value,
            "pheomelanin" => self.pheomelanin = value,
            "gray" => self.gray = value,
            "roughness" => self.roughness = value,
            "cuticle" => self.cuticle = value,
            "ao_strength" => self.ao_strength = value,
            "tip_eumelanin_delta" => self.tip_eumelanin_delta = value,
            "tip_pheomelanin_delta" => self.tip_pheomelanin_delta = value,
            "tip_gray_delta" => self.tip_gray_delta = value,
            "highlight_strength" => self.highlight_strength = value,
            "highlight_frequency" => self.highlight_frequency = value,
            "lowlight_strength" => self.lowlight_strength = value,
            "color_variation" => self.color_variation = value,
            _ => return false,
        }
        true
    }
    fn set_option(&mut self, key: &str, value: &str) -> bool {
        match key {
            "style" => match Hairstyle::parse(value) {
                Some(v) => self.style = v,
                None => return false,
            },
            "parting" => match Parting::parse(value) {
                Some(v) => self.parting = v,
                None => return false,
            },
            "tie_style" => match TieStyle::parse(value) {
                Some(v) => self.tie_style = v,
                None => return false,
            },
            _ => return false,
        }
        true
    }
    /// Atomically validates a partial object; omitted values preserve the current preset.
    ///
    /// # Errors
    /// Rejects unknown keys, non-numeric values for numeric controls, values outside
    /// the schemas range, non-finite numbers and unknown enum options.
    pub fn patched(&self, patch: &serde_json::Value) -> Result<Self, DemoError> {
        let object = patch.as_object().ok_or("expected hair parameter object")?;
        let mut result = self.clone();
        for (key, value) in object {
            let control = control(key).ok_or_else(|| format!("unknown hair control: {key}"))?;
            if !control.options.is_empty() {
                let name = value
                    .as_str()
                    .ok_or_else(|| format!("{key}: expected string option"))?;
                if !control.options.contains(&name) || !result.set_option(key, name) {
                    return Err(format!("{key}: allowed {}", control.options.join("|")).into());
                }
            } else {
                let number = value
                    .as_f64()
                    .ok_or_else(|| format!("{key}: expected number"))?;
                if !number.is_finite() || !(control.min..=control.max).contains(&number) {
                    return Err(format!("{key}: allowed {}..{}", control.min, control.max).into());
                }
                let number = number as f32;
                if !number.is_finite()
                    || !((control.min as f32)..=(control.max as f32)).contains(&number)
                {
                    return Err(format!("{key}: allowed {}..{}", control.min, control.max).into());
                }
                if !result.set_numeric(key, number) {
                    return Err(format!("{key}: unknown numeric control").into());
                }
            }
        }
        Ok(result)
    }
    /// Creates parameters from a JSON object; omitted keys keep defaults.
    ///
    /// # Errors
    /// Rejects malformed JSON and invalid controls.
    pub fn from_json(text: &str) -> Result<Self, DemoError> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        Self::default().patched(&value)
    }
    /// Reads parameters from a preset JSON file.
    ///
    /// # Errors
    /// Rejects unreadable files, malformed JSON and invalid controls.
    pub fn from_file(path: impl AsRef<std::path::Path>) -> Result<Self, DemoError> {
        Self::from_json(&std::fs::read_to_string(path)?)
    }
    /// Serialises all controls as a JSON object in stable key order.
    pub fn to_json(&self) -> serde_json::Value {
        let mut object = serde_json::Map::new();
        for c in all_controls() {
            let value = if c.options.is_empty() {
                // Control values are decimal UI quantities; round the f32 to six
                // decimals so JSON presets stay clean (`0.3`, not `0.3000000119`).
                let value = self.value(c.key).expect("numeric control is mapped");
                let clean = (f64::from(value) * 1e6).round() / 1e6;
                serde_json::Value::from(clean.clamp(c.min, c.max))
            } else {
                serde_json::Value::from(self.option(c.key).expect("enum control is mapped"))
            };
            object.insert(c.key.to_owned(), value);
        }
        serde_json::Value::Object(object)
    }
    /// Full control schema for constructors: numeric entries carry
    /// `key/group/label/default/min/max/step/unit`; enum entries carry
    /// `key/group/label/default/options/kind`.
    pub fn schema() -> serde_json::Value {
        let mut entries = Vec::with_capacity(CONTROLS.len());
        for c in all_controls() {
            let mut object = serde_json::Map::new();
            object.insert("key".into(), c.key.into());
            object.insert("group".into(), c.group.into());
            object.insert("label".into(), c.label.into());
            if c.options.is_empty() {
                object.insert("default".into(), c.default.into());
                object.insert("min".into(), c.min.into());
                object.insert("max".into(), c.max.into());
                object.insert("step".into(), c.step.into());
                object.insert("unit".into(), c.unit.into());
            } else {
                object.insert("default".into(), default_option(c).into());
                object.insert("options".into(), serde_json::json!(c.options));
                object.insert("kind".into(), "enum".into());
            }
            entries.push(serde_json::Value::Object(object));
        }
        serde_json::Value::Array(entries)
    }
    /// Validates every control is finite and within schema bounds.
    ///
    /// # Errors
    /// Returns a stable message for the first invalid control.
    pub fn validate(&self) -> Result<(), &'static str> {
        for c in all_controls() {
            if c.options.is_empty() {
                let value = self.value(c.key).ok_or("missing hair control")?;
                if !value.is_finite() || !((c.min as f32)..=(c.max as f32)).contains(&value) {
                    return Err("hair control out of range");
                }
            } else {
                let value = self.option(c.key).ok_or("missing hair enum control")?;
                if !c.options.contains(&value) {
                    return Err("hair control option out of range");
                }
            }
        }
        Ok(())
    }
    /// Number of guides requested by the density control, clamped to render bounds.
    pub fn guide_count(&self) -> usize {
        ((CANONICAL_GUIDE_COUNT as f32) * self.density).round() as usize
    }
    /// Clamped guide count used by the generator.
    pub fn bounded_guide_count(&self) -> usize {
        self.guide_count().clamp(MIN_GUIDE_COUNT, MAX_GUIDE_COUNT)
    }
    /// `true` when no style/geometry control differs from the canonical default,
    /// so the historical canonical groom can be reproduced bit-for-bit. Tie
    /// controls are semantically inert when the resolved tie is `None` (default
    /// style with `tie_style = "auto"` or `"none"`), so `tie_style`,
    /// `tie_height`, `tie_tightness` and `tie_hold` do not leave the canonical
    /// path in that case.
    pub fn geometry_is_default(&self) -> bool {
        let defaults = Self::default();
        let tie_is_default = self.resolved_tie() == defaults.resolved_tie()
            && (self.resolved_tie() == TieStyle::None
                || (self.tie_style == defaults.tie_style
                    && self.tie_height == defaults.tie_height
                    && self.tie_tightness == defaults.tie_tightness
                    && self.tie_hold == defaults.tie_hold));
        self.style == defaults.style
            && self.length_m == defaults.length_m
            && self.density == defaults.density
            && self.volume_lift == defaults.volume_lift
            && self.layering == defaults.layering
            && self.parting == defaults.parting
            && self.parting_depth == defaults.parting_depth
            && self.hairline_height == defaults.hairline_height
            && self.temple_recession == defaults.temple_recession
            && self.fringe_length_m == defaults.fringe_length_m
            && self.fringe_width_m == defaults.fringe_width_m
            && self.fringe_side_sweep == defaults.fringe_side_sweep
            && self.wave_amplitude_m == defaults.wave_amplitude_m
            && self.wave_frequency == defaults.wave_frequency
            && self.curl_radius_m == defaults.curl_radius_m
            && self.curl_tightness == defaults.curl_tightness
            && tie_is_default
    }
    /// `true` when follower offsets use the canonical golden-angle structure.
    pub fn followers_are_default(&self) -> bool {
        self.frizz == 0.0 && self.flyaways == 0.0 && self.clump_strength == 0.0
    }
    /// `true` when pigment emits the canonical brown without per-fibre variation.
    pub fn pigment_is_default(&self) -> bool {
        self.eumelanin == DEFAULT_EUMELANIN
            && self.pheomelanin == DEFAULT_PHEOMELANIN
            && self.gray == DEFAULT_GRAY
    }
    /// Resolved tie form: `tie_style = auto` follows the style archetype.
    pub fn resolved_tie(&self) -> TieStyle {
        match self.tie_style {
            TieStyle::Auto => self.style.auto_tie(),
            other => other,
        }
    }
    /// Whether generated guides use the authored held-groom material mode.
    pub fn uses_hold(&self) -> bool {
        self.resolved_tie() != TieStyle::None
    }
    /// Linear-light base fibre colour from pigment controls. The default pigment
    /// falls out of the formula as exactly [`CANONICAL_BROWN_LINEAR`].
    pub fn linear_fibre_color(&self) -> [f32; 3] {
        pigment_rgb(self.eumelanin, self.pheomelanin, self.gray)
    }
    /// Material profile forwarded to the composed hair material
    /// (`hair_bsdf::hair_material_shader` / `hair_material_tangent_shader`,
    /// which inject `roughness` and `cuticle` into the WGSL material constants).
    /// Per-fibre exposure/AO is baked into vertex `color.a`, not carried here;
    /// `strand_radius_m` is the render fibre radius derived from
    /// `strand_thickness_mm`.
    pub fn surface_material(&self) -> HairSurfaceMaterial {
        HairSurfaceMaterial {
            roughness: self.roughness,
            cuticle: self.cuticle,
            strand_radius_m: self.strand_thickness_mm * 0.5e-3,
            fibre_color_linear: self.linear_fibre_color(),
        }
    }
    /// Requested `length_m` clamped to the style minimum and maximum in metres.
    pub fn effective_length(&self) -> f32 {
        self.length_m.clamp(
            crate::hair_generator::style_min_length(self.style),
            crate::hair_generator::style_max_length(self.style),
        )
    }
}

/// Linear-light pigment colour for the given melanin concentrations and grey
/// fraction. The formula is a Beer–Lambert-style absorption model normalised so
/// the default `(0.80, 0.20, 0.0)` produces [`CANONICAL_BROWN_LINEAR`] exactly.
#[must_use]
pub fn pigment_rgb(eumelanin: f32, pheomelanin: f32, gray: f32) -> [f32; 3] {
    let e = eumelanin.clamp(0.0, 1.0);
    let p = pheomelanin.clamp(0.0, 1.0);
    let g = gray.clamp(0.0, 1.0);
    let raw = |e: f32, p: f32| -> [f32; 3] {
        std::array::from_fn(|i| (-(e * EUMELANIN_SIGMA[i] + p * PHEOMELANIN_SIGMA[i])).exp())
    };
    let reference = raw(DEFAULT_EUMELANIN, DEFAULT_PHEOMELANIN);
    let current = raw(e, p);
    std::array::from_fn(|i| {
        let mut c = CANONICAL_BROWN_LINEAR[i] * current[i] / reference[i];
        if g > 0.0 {
            c = c * (1.0 - 0.85 * g) + GRAY_TARGET_LINEAR[i] * 0.85 * g;
        }
        c
    })
}

/// Deterministic per-fibre brightness variation for non-default pigment or active
/// colour effects. Returns `1.0` at the default pigment with no colour effects so
/// the canonical constant is preserved exactly.
#[must_use]
pub fn hair_fibre_shade(parameters: &HairParameters, guide: usize, fibre: usize) -> f32 {
    let shade = 0.8 + ((guide + fibre) % 7) as f32 * 0.04;
    if parameters.pigment_is_default() && !has_colour_effects(parameters) {
        shade
    } else {
        let hash = fibre_hash(guide, fibre);
        shade * (0.90 + 0.20 * hash)
    }
}

fn fibre_hash(guide: usize, fibre: usize) -> f32 {
    let mut x = (guide as u32)
        .wrapping_mul(747_796_405)
        .wrapping_add((fibre as u32).wrapping_mul(2_891_336_453));
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Hash over `(guide, slot, stream)` used for clump/fibre colour effects.
fn colour_hash(guide: usize, slot: usize, stream: u32) -> f32 {
    let mut x = (guide as u32)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add((slot as u32).wrapping_mul(0x85eb_ca6b))
        .wrapping_add(stream.wrapping_mul(0xc2b2_ae35));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn clump_count(parameters: &HairParameters) -> usize {
    (2.0 + ((1.0 - parameters.clump_size.clamp(0.0, 1.0)) * 10.0).round()) as usize
}

/// True when any gradient/highlight/lowlight/variation control is non-default.
fn has_colour_effects(parameters: &HairParameters) -> bool {
    parameters.tip_eumelanin_delta != 0.0
        || parameters.tip_pheomelanin_delta != 0.0
        || parameters.tip_gray_delta != 0.0
        || parameters.highlight_strength != 0.0
        || parameters.lowlight_strength != 0.0
        || parameters.color_variation != 0.0
}

/// Deterministic pigment `(eumelanin, pheomelanin, gray)` for one fibre at arc
/// position `t` (`0` root, `1` tip), including root→tip gradient, per-clump and
/// per-fibre variation, highlight ribboning and lowlights. All components are
/// clamped to `0..=1` so the BSDF inversion always receives valid pigment.
#[must_use]
pub fn hair_fibre_pigment(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
) -> [f32; 3] {
    let ease = smooth01(t);
    let mut e = parameters.eumelanin + parameters.tip_eumelanin_delta * ease;
    let mut p = parameters.pheomelanin + parameters.tip_pheomelanin_delta * ease;
    let mut g = parameters.gray + parameters.tip_gray_delta * ease;
    let clump = fibre % clump_count(parameters);
    let variation = parameters.color_variation.clamp(0.0, 1.0);
    if variation > 0.0 {
        let clump_tone = colour_hash(guide, clump, 11) * 2.0 - 1.0;
        let fibre_tone = colour_hash(guide, fibre, 12) * 2.0 - 1.0;
        e += (0.16 * clump_tone + 0.08 * fibre_tone) * variation;
        p += (0.12 * clump_tone + 0.06 * fibre_tone) * variation;
        g += 0.10 * clump_tone * variation;
    }
    let freq = parameters.highlight_frequency.max(0.0);
    let highlight = parameters.highlight_strength.clamp(0.0, 1.0);
    if highlight > 0.0 {
        let phase = colour_hash(guide, clump, 13) * std::f32::consts::TAU;
        let ribbon = 0.5 + 0.5 * (std::f32::consts::TAU * freq * t + phase).sin();
        let clump_weight = 0.30 + 0.70 * colour_hash(guide, clump, 14);
        let fibre_weight = 0.65 + 0.35 * colour_hash(guide, fibre, 15);
        let weight = highlight * clump_weight * fibre_weight * (0.35 + 0.65 * ribbon);
        e *= 1.0 - 0.60 * weight;
        p *= 1.0 - 0.25 * weight;
    }
    let lowlight = parameters.lowlight_strength.clamp(0.0, 1.0);
    if lowlight > 0.0 {
        let phase = colour_hash(guide, clump, 16) * std::f32::consts::TAU;
        let ribbon = 0.5 + 0.5 * (std::f32::consts::TAU * freq * t + phase).sin();
        let clump_weight = 0.30 + 0.70 * colour_hash(guide, clump, 17);
        let fibre_weight = 0.65 + 0.35 * colour_hash(guide, fibre, 18);
        let weight = lowlight * clump_weight * fibre_weight * (0.35 + 0.65 * ribbon);
        e += (1.0 - e) * 0.90 * weight;
        p *= 1.0 - 0.50 * weight;
    }
    [e.clamp(0.0, 1.0), p.clamp(0.0, 1.0), g.clamp(0.0, 1.0)]
}

/// Linear-light RGB colour for one rendered fibre at arc position `t`, including
/// root→tip gradient/highlights/lowlights/variation and the guide/fibre shade.
/// At default controls the result is exactly the historical
/// `(0.055, 0.022, 0.009) * shade` stream.
#[must_use]
pub fn hair_fibre_color(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
) -> [f32; 3] {
    let pigment = hair_fibre_pigment(parameters, guide, fibre, t);
    let base = pigment_rgb(pigment[0], pigment[1], pigment[2]);
    let shade = hair_fibre_shade(parameters, guide, fibre);
    let extra = 1.0
        + 0.20
            * parameters.color_variation.clamp(0.0, 1.0)
            * (colour_hash(guide, fibre, 19) * 2.0 - 1.0);
    let scale = shade * extra;
    [base[0] * scale, base[1] * scale, base[2] * scale]
}

/// Per-fibre exposure/AO in `[0.15, 1.0]`: root darkening near the scalp, lower
/// exposure on back and low/under layers and on inner follower fibres, full
/// exposure on outer/flyaway fibres. Deterministic; `ao_strength = 0` returns
/// exactly `1.0`.
#[must_use]
pub fn hair_fibre_exposure(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
    offset_length: f32,
    root: [f32; 3],
) -> f32 {
    let strength = parameters.ao_strength.clamp(0.0, 1.0);
    if strength <= 0.0 {
        return 1.0;
    }
    let t = t.clamp(0.0, 1.0);
    let radius = (offset_length.max(0.0) / 0.005).clamp(0.0, 1.5);
    let outer = ((radius - 1.0) / 0.5).clamp(0.0, 1.0);
    let root_dark = 0.50 * (1.0 - smooth01(t / 0.20));
    let layer = (0.22 * smooth01(-root[2] / 0.10) + 0.18 * smooth01((0.80 - root[1]) / 0.12))
        * (1.0 - 0.75 * outer);
    let inner = 0.22 * (1.0 - radius.min(1.0)) * (1.0 - 0.75 * outer);
    let jitter = (colour_hash(guide, fibre, 21) - 0.5) * 0.06;
    let occlusion = (root_dark + layer + inner + jitter).clamp(0.0, 0.85);
    (1.0 - strength * occlusion).clamp(0.15, 1.0)
}

/// Complete per-fibre vertex colour: `[r, g, b, exposure/AO]`.
#[must_use]
pub fn hair_fibre_encoding(
    parameters: &HairParameters,
    guide: usize,
    fibre: usize,
    t: f32,
    offset_length: f32,
    root: [f32; 3],
) -> [f32; 4] {
    let rgb = hair_fibre_color(parameters, guide, fibre, t);
    let exposure = hair_fibre_exposure(parameters, guide, fibre, t, offset_length, root);
    [rgb[0], rgb[1], rgb[2], exposure]
}

/// Render strand radius in metres for a guide parameter set. The canonical
/// 0.08 mm strand maps to the historical 0.00030 m render-fibre radius.
#[must_use]
pub fn render_fibre_radius(parameters: &HairParameters) -> f32 {
    0.00030 * parameters.strand_thickness_mm / DEFAULT_STRAND_THICKNESS_MM
}

/// Physical rod/contact radius in metres. The default 0.08 mm strand maps exactly
/// to the canonical 40 micrometres so the all-default solver configuration is
/// unchanged bit-for-bit.
pub(crate) fn physical_strand_radius(parameters: &HairParameters) -> f64 {
    if parameters.strand_thickness_mm == DEFAULT_STRAND_THICKNESS_MM {
        CANONICAL_STRAND_RADIUS_M
    } else {
        f64::from(parameters.strand_thickness_mm) * 0.5e-3
    }
}

/// Schema keys in schema order (convenience for constructors and contract tests).
pub fn control_keys() -> Vec<&'static str> {
    all_controls().map(|c| c.key).collect()
}

#[cfg(test)]
#[path = "hair_parameters_tests.rs"]
mod tests;
