//! Material-control, lighting (task-192) and directional self-shadow (task-191)
//! A/B specifications for `hair_bsdf_evidence`.
use voxy_demos::HairMaterial;

/// Material-control A/B specification: same canonical groom geometry, only the
/// composed material constants change (roughness/cuticle/AO strength).
pub struct AbSpec {
    pub label: &'static str,
    pub pair: &'static str,
    pub state: &'static str,
    pub roughness: f32,
    pub cuticle: f32,
    pub ao_strength: Option<f32>,
    pub views: &'static [&'static str],
}

pub const AB_SPECS: &[AbSpec] = &[
    AbSpec {
        label: "material-roughness-low",
        pair: "roughness",
        state: "low",
        roughness: 0.12,
        cuticle: 0.50,
        ao_strength: None,
        views: &["front", "side"],
    },
    AbSpec {
        label: "material-roughness-high",
        pair: "roughness",
        state: "high",
        roughness: 0.80,
        cuticle: 0.50,
        ao_strength: None,
        views: &["front", "side"],
    },
    AbSpec {
        label: "material-cuticle-low",
        pair: "cuticle",
        state: "low",
        roughness: 0.35,
        cuticle: 0.10,
        ao_strength: None,
        views: &["front", "side"],
    },
    AbSpec {
        label: "material-cuticle-high",
        pair: "cuticle",
        state: "high",
        roughness: 0.35,
        cuticle: 0.90,
        ao_strength: None,
        views: &["front", "side"],
    },
    AbSpec {
        label: "material-ao-on",
        pair: "ao",
        state: "on",
        roughness: 0.35,
        cuticle: 0.50,
        ao_strength: None,
        views: &["front"],
    },
    AbSpec {
        label: "material-ao-off",
        pair: "ao",
        state: "off",
        roughness: 0.35,
        cuticle: 0.50,
        ao_strength: Some(0.0),
        views: &["front"],
    },
];

/// Task-192 lighting A/B: canonical default groom, same key light; only the
/// rim/back-light and sky-gradient material constants differ between states.
pub struct LightingSpec {
    pub label: &'static str,
    pub pair: &'static str,
    pub state: &'static str,
    pub views: &'static [&'static str],
}

pub const LIGHTING_SPECS: &[LightingSpec] = &[
    LightingSpec {
        label: "lighting-rim-off",
        pair: "rim",
        state: "off",
        views: &["front", "side", "back", "closeup"],
    },
    LightingSpec {
        label: "lighting-rim-on",
        pair: "rim",
        state: "on",
        views: &["front", "side", "back", "closeup"],
    },
    LightingSpec {
        label: "lighting-sky-legacy",
        pair: "sky",
        state: "legacy",
        views: &["front", "closeup"],
    },
    LightingSpec {
        label: "lighting-sky-gradient",
        pair: "sky",
        state: "gradient",
        views: &["front", "closeup"],
    },
];

/// Apply the lighting state override to the canonical default material.
/// `off` = round-30 key-only lighting without the rim light; `legacy` = the
/// round-30 horizon->zenith fill (linear, gain 1.0); `on`/`gradient` = the
/// calibrated task-192 defaults.
pub fn apply_lighting_override(state: &str, material: &mut HairMaterial) {
    match state {
        "off" => material.rim_gain = 0.0,
        "legacy" => {
            material.sky_horizon = [0.10, 0.11, 0.13];
            material.sky_zenith = [0.46, 0.52, 0.62];
            material.sky_gradient = 1.0;
            material.sky_gain = 1.0;
        }
        _ => {}
    }
}

/// True for the task-192 lighting pairs (`rim`, `sky`).
pub fn is_lighting_pair(pair: &str) -> bool {
    matches!(pair, "rim" | "sky")
}

/// True for the task-191 directional self-shadow pairs (`self-shadow-<groom>`).
pub fn is_self_shadow_pair(pair: &str) -> bool {
    pair.starts_with("self-shadow")
}

/// Grooms rendered for the directional self-shadow A/B (`self_shadow_strength`
/// 1 vs 0; new lighting on both). Canonical is always added by the evidence
/// binary; these preset stems are included when passed on the command line.
pub const SELF_SHADOW_PRESETS: &[&str] =
    &["soft-waves", "brown-to-blonde-ombre", "braid", "wolf-cut"];
