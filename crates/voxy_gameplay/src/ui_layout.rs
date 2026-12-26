//! Authored normalized UI layout descriptors.
use serde::{Deserialize, Serialize};

/// Direction for normalized child layout.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiLayoutDirection {
    #[default]
    Horizontal,
    Vertical,
}

/// Main-axis distribution for layout children.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiLayoutJustify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
}

/// Cross-axis alignment for layout children.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiLayoutAlign {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

/// Simple normalized horizontal/vertical group: direct UI children get stacked.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLayoutGroup {
    #[serde(default)]
    pub direction: UiLayoutDirection,
    #[serde(default)]
    pub align: UiLayoutAlign,
    #[serde(default)]
    pub justify: UiLayoutJustify,
    #[serde(default)]
    pub spacing: f32,
    #[serde(default)]
    pub padding: f32,
    #[serde(default)]
    pub wrap: bool,
    #[serde(default)]
    pub columns: u32,
    #[serde(default)]
    pub auto_size: bool,
}

impl UiLayoutGroup {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.spacing.is_finite()
            && (0.0..=1.0).contains(&self.spacing)
            && self.padding.is_finite()
            && (0.0..=1.0).contains(&self.padding)
            && self.columns <= 64
    }
}

/// Optional flex weight for one layout child.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLayoutChild {
    #[serde(default)]
    pub grow: f32,
    #[serde(default = "default_layout_shrink")]
    pub shrink: f32,
}

fn default_layout_shrink() -> f32 {
    1.0
}

impl UiLayoutChild {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.grow.is_finite()
            && (0.0..=16.0).contains(&self.grow)
            && self.shrink.is_finite()
            && (0.0..=16.0).contains(&self.shrink)
    }
}
