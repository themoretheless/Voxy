//! Per-style authoring recipes and length bounds for the procedural hair generator.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Recipe {
    pub(super) release_polar: f32,
    pub(super) sweep: f32,
    pub(super) wave_amp: f32,
    pub(super) wave_freq: f32,
    pub(super) curl: f32,
    pub(super) lift: f32,
    pub(super) layer_bonus: f32,
    pub(super) tip_curve: f32,
    pub(super) tie_height_bias: f32,
    pub(super) hold_bonus: f32,
}

pub(super) const BASE_RECIPE: Recipe = Recipe {
    release_polar: 1.90,
    sweep: 1.0,
    wave_amp: 0.0,
    wave_freq: 0.0,
    curl: 0.0,
    lift: 0.0,
    layer_bonus: 0.0,
    tip_curve: 0.0,
    tie_height_bias: 0.0,
    hold_bonus: 0.0,
};

#[allow(clippy::too_many_lines)]
pub(super) fn recipe(style: Hairstyle) -> Recipe {
    match style {
        Hairstyle::ShortLayered => BASE_RECIPE,
        Hairstyle::Straight => Recipe {
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::SleekLong => Recipe {
            lift: 0.05,
            ..BASE_RECIPE
        },
        Hairstyle::SoftWaves => Recipe {
            release_polar: 1.85,
            wave_amp: 0.008,
            wave_freq: 5.0,
            lift: 0.10,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::BeachWaves => Recipe {
            release_polar: 1.85,
            wave_amp: 0.013,
            wave_freq: 11.0,
            lift: 0.15,
            layer_bonus: 0.25,
            ..BASE_RECIPE
        },
        Hairstyle::Bob => Recipe {
            release_polar: 1.55,
            lift: 0.12,
            layer_bonus: -0.15,
            tip_curve: 0.0,
            ..BASE_RECIPE
        },
        Hairstyle::Lob => Recipe {
            release_polar: 1.72,
            wave_amp: 0.003,
            wave_freq: 10.0,
            lift: 0.08,
            tip_curve: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::Pixie => Recipe {
            release_polar: 1.35,
            lift: 0.45,
            layer_bonus: 0.30,
            tip_curve: 0.20,
            ..BASE_RECIPE
        },
        Hairstyle::Curly => Recipe {
            release_polar: 1.80,
            curl: 0.62,
            lift: 0.25,
            layer_bonus: 0.15,
            ..BASE_RECIPE
        },
        Hairstyle::Coily => Recipe {
            release_polar: 1.50,
            curl: 0.90,
            lift: 0.35,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::Afro => Recipe {
            release_polar: 1.15,
            curl: 0.95,
            lift: 0.90,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::SideSweptBangs => Recipe {
            lift: 0.08,
            layer_bonus: 0.10,
            ..BASE_RECIPE
        },
        Hairstyle::LongLayered => Recipe {
            wave_amp: 0.002,
            wave_freq: 9.0,
            lift: 0.05,
            layer_bonus: 0.45,
            ..BASE_RECIPE
        },
        Hairstyle::HighPonytail => Recipe {
            lift: 0.18,
            tie_height_bias: 0.20,
            hold_bonus: 0.20,
            ..BASE_RECIPE
        },
        Hairstyle::LowPonytail | Hairstyle::LowBun => Recipe {
            lift: 0.05,
            tie_height_bias: -0.63,
            hold_bonus: 0.40,
            ..BASE_RECIPE
        },
        Hairstyle::Bun => Recipe {
            lift: 0.05,
            tie_height_bias: -0.10,
            hold_bonus: 0.40,
            ..BASE_RECIPE
        },
        Hairstyle::HalfUp => Recipe {
            lift: 0.08,
            tie_height_bias: 0.15,
            hold_bonus: 0.30,
            ..BASE_RECIPE
        },
        Hairstyle::TwinTails => Recipe {
            lift: 0.08,
            tie_height_bias: 0.0,
            hold_bonus: 0.20,
            ..BASE_RECIPE
        },
        Hairstyle::Braid => Recipe {
            lift: 0.05,
            tie_height_bias: -0.50,
            hold_bonus: 0.30,
            ..BASE_RECIPE
        },
        Hairstyle::BraidedCrown => Recipe {
            lift: 0.05,
            hold_bonus: 0.50,
            ..BASE_RECIPE
        },
        Hairstyle::FishtailBraid => Recipe {
            lift: 0.05,
            tie_height_bias: -0.50,
            hold_bonus: 0.35,
            ..BASE_RECIPE
        },
        Hairstyle::SpaceBuns => Recipe {
            lift: 0.10,
            tie_height_bias: 0.0,
            hold_bonus: 0.50,
            ..BASE_RECIPE
        },
        Hairstyle::FrenchBraid => Recipe {
            lift: 0.05,
            tie_height_bias: 0.10,
            hold_bonus: 0.35,
            ..BASE_RECIPE
        },
        Hairstyle::DutchBraid => Recipe {
            lift: 0.07,
            tie_height_bias: 0.03,
            hold_bonus: 0.35,
            ..BASE_RECIPE
        },
        Hairstyle::BraidedBun => Recipe {
            lift: 0.10,
            tie_height_bias: -0.05,
            hold_bonus: 0.50,
            ..BASE_RECIPE
        },
        Hairstyle::HalfUpBun => Recipe {
            lift: 0.10,
            tie_height_bias: 0.15,
            hold_bonus: 0.45,
            ..BASE_RECIPE
        },
        Hairstyle::Chignon => Recipe {
            lift: 0.08,
            tie_height_bias: -0.58,
            hold_bonus: 0.45,
            ..BASE_RECIPE
        },
        Hairstyle::BubblePonytail => Recipe {
            lift: 0.14,
            tie_height_bias: 0.20,
            hold_bonus: 0.35,
            ..BASE_RECIPE
        },
        Hairstyle::BraidedHalfUp => Recipe {
            lift: 0.10,
            tie_height_bias: 0.15,
            hold_bonus: 0.35,
            ..BASE_RECIPE
        },
        Hairstyle::LooseTendrils => Recipe {
            lift: 0.08,
            tie_height_bias: -0.50,
            hold_bonus: 0.40,
            ..BASE_RECIPE
        },
        Hairstyle::WolfCut => Recipe {
            release_polar: 1.85,
            wave_amp: 0.005,
            wave_freq: 11.0,
            lift: 0.16,
            layer_bonus: 0.80,
            tip_curve: 0.12,
            sweep: 0.85,
            ..BASE_RECIPE
        },
        Hairstyle::FishtailCrown => Recipe {
            lift: 0.05,
            hold_bonus: 0.50,
            ..BASE_RECIPE
        },
    }
}

/// Style maximum guide length in metres for `length_m`.
pub(crate) fn style_max_length(style: Hairstyle) -> f32 {
    match style {
        Hairstyle::Pixie => 0.15,
        Hairstyle::Bob => 0.24,
        Hairstyle::Afro => 0.26,
        Hairstyle::Coily => 0.32,
        Hairstyle::Lob => 0.38,
        Hairstyle::Curly => 0.48,
        Hairstyle::BraidedCrown => 0.46,
        Hairstyle::SpaceBuns => 0.46,
        Hairstyle::FrenchBraid | Hairstyle::DutchBraid => 0.46,
        Hairstyle::BraidedBun => 0.48,
        Hairstyle::HalfUpBun => 0.52,
        Hairstyle::Chignon => 0.50,
        Hairstyle::BubblePonytail => 0.60,
        Hairstyle::BraidedHalfUp => 0.62,
        Hairstyle::LooseTendrils => 0.50,
        Hairstyle::WolfCut => 0.44,
        Hairstyle::FishtailCrown => 0.46,
        _ => 0.85,
    }
}

/// Style minimum guide length in metres for `length_m`.
pub(crate) fn style_min_length(style: Hairstyle) -> f32 {
    match style {
        Hairstyle::Pixie => 0.06,
        Hairstyle::Afro | Hairstyle::Coily => 0.10,
        Hairstyle::Bob => 0.12,
        Hairstyle::Curly => 0.14,
        Hairstyle::Lob => 0.20,
        Hairstyle::SpaceBuns => 0.10,
        Hairstyle::FrenchBraid | Hairstyle::DutchBraid => 0.12,
        Hairstyle::BraidedBun => 0.12,
        Hairstyle::HalfUpBun => 0.12,
        Hairstyle::Chignon => 0.10,
        Hairstyle::BubblePonytail => 0.14,
        Hairstyle::BraidedHalfUp => 0.18,
        Hairstyle::LooseTendrils => 0.12,
        Hairstyle::WolfCut => 0.14,
        Hairstyle::FishtailCrown => 0.12,
        _ => 0.06,
    }
}
