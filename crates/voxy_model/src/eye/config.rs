use serde::{Deserialize, Serialize};

use super::EyeError;
use super::error::fail;

const MM_TO_M: f32 = 0.001;

/// Common human iris appearances. Colors are starting points for procedural variation,
/// not categorical descriptions of real human pigmentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IrisColor {
    Brown,
    Amber,
    Hazel,
    Green,
    Blue,
    Gray,
}

/// Anatomical dimensions in millimeters. Defaults describe an adult human study eye.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EyeAnatomy {
    pub globe_radius_mm: f32,
    pub iris_radius_mm: f32,
    pub pupil_radius_mm: f32,
    pub cornea_radius_mm: f32,
    /// Distance from the limbus plane to the recessed iris plane.
    pub iris_recess_mm: f32,
}

impl Default for EyeAnatomy {
    fn default() -> Self {
        Self {
            globe_radius_mm: 12.0,
            iris_radius_mm: 5.9,
            pupil_radius_mm: 1.75,
            cornea_radius_mm: 7.8,
            iris_recess_mm: 0.15,
        }
    }
}

impl EyeAnatomy {
    /// Z coordinate of the circular scleral opening in meters.
    #[must_use]
    pub fn limbus_z_m(self) -> f32 {
        (self.globe_radius_mm.powi(2) - self.iris_radius_mm.powi(2)).sqrt() * MM_TO_M
    }

    /// Z coordinate of the iris plane in meters.
    #[must_use]
    pub fn iris_z_m(self) -> f32 {
        self.limbus_z_m() - self.iris_recess_mm * MM_TO_M
    }

    /// Center of the corneal sphere on the gaze axis in meters.
    #[must_use]
    pub fn cornea_center_z_m(self) -> f32 {
        self.limbus_z_m()
            - (self.cornea_radius_mm.powi(2) - self.iris_radius_mm.powi(2)).sqrt() * MM_TO_M
    }

    /// Most anterior point of the cornea in meters.
    #[must_use]
    pub fn cornea_apex_z_m(self) -> f32 {
        self.cornea_center_z_m() + self.cornea_radius_mm * MM_TO_M
    }

    fn validate(self) -> Result<(), EyeError> {
        range("globe_radius_mm", self.globe_radius_mm, 6.0, 20.0)?;
        range("iris_radius_mm", self.iris_radius_mm, 2.0, 10.0)?;
        range("pupil_radius_mm", self.pupil_radius_mm, 0.25, 6.0)?;
        range("cornea_radius_mm", self.cornea_radius_mm, 3.0, 20.0)?;
        range("iris_recess_mm", self.iris_recess_mm, 0.0, 1.5)?;
        if self.iris_radius_mm >= self.globe_radius_mm * 0.75 {
            return Err(fail("iris_radius_mm must be below 75% of globe_radius_mm"));
        }
        if self.pupil_radius_mm >= self.iris_radius_mm * 0.8 {
            return Err(fail("pupil_radius_mm must be below 80% of iris_radius_mm"));
        }
        if self.cornea_radius_mm <= self.iris_radius_mm {
            return Err(fail("cornea_radius_mm must exceed iris_radius_mm"));
        }
        Ok(())
    }
}

/// CPU tessellation controls. The same angular resolution is shared by all four parts
/// so their limbus boundaries line up exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeshQuality {
    pub angular_segments: u32,
    pub sclera_rings: u32,
    pub iris_rings: u32,
    pub cornea_rings: u32,
}

impl Default for MeshQuality {
    fn default() -> Self {
        Self {
            angular_segments: 128,
            sclera_rings: 48,
            iris_rings: 20,
            cornea_rings: 24,
        }
    }
}

impl MeshQuality {
    fn validate(self) -> Result<(), EyeError> {
        if !(32..=512).contains(&self.angular_segments) {
            return Err(fail("angular_segments must be in 32..=512"));
        }
        for (name, value) in [
            ("sclera_rings", self.sclera_rings),
            ("iris_rings", self.iris_rings),
            ("cornea_rings", self.cornea_rings),
        ] {
            if !(4..=256).contains(&value) {
                return Err(fail(format!("{name} must be in 4..=256")));
            }
        }
        let vertices = u64::from(self.angular_segments + 1)
            * u64::from(self.sclera_rings + self.iris_rings + self.cornea_rings + 3);
        if vertices > 1_000_000 {
            return Err(fail("mesh quality exceeds the one-million-vertex budget"));
        }
        Ok(())
    }
}

/// Procedural iris pigment and relief. All colors are linear RGB in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IrisParams {
    pub base_color: [f32; 3],
    pub inner_color: [f32; 3],
    pub limbal_color: [f32; 3],
    pub fiber_contrast: f32,
    pub crypt_strength: f32,
    /// Collarette position as a fraction of the outer iris radius.
    pub collarette: f32,
    pub normal_strength: f32,
    pub roughness: f32,
    /// Blend of CC0 photographic iris detail with the procedural pigment field.
    /// `0.0` is fully procedural; `1.0` uses only the recolored photographic detail.
    pub photographic_detail: f32,
}

impl IrisParams {
    #[must_use]
    pub fn preset(color: IrisColor) -> Self {
        let (base_color, inner_color, limbal_color) = match color {
            IrisColor::Brown => (
                [0.115, 0.052, 0.020],
                [0.25, 0.105, 0.028],
                [0.025, 0.012, 0.007],
            ),
            IrisColor::Amber => (
                [0.32, 0.17, 0.040],
                [0.48, 0.27, 0.055],
                [0.065, 0.036, 0.012],
            ),
            IrisColor::Hazel => (
                [0.115, 0.16, 0.065],
                [0.30, 0.19, 0.055],
                [0.025, 0.040, 0.022],
            ),
            IrisColor::Green => (
                [0.058, 0.112, 0.078],
                [0.245, 0.165, 0.048],
                [0.018, 0.032, 0.023],
            ),
            IrisColor::Blue => (
                [0.085, 0.19, 0.29],
                [0.22, 0.28, 0.25],
                [0.018, 0.038, 0.065],
            ),
            IrisColor::Gray => ([0.18, 0.22, 0.23], [0.29, 0.28, 0.20], [0.035, 0.045, 0.05]),
        };
        Self {
            base_color,
            inner_color,
            limbal_color,
            ..Self::default()
        }
    }

    fn validate(self) -> Result<(), EyeError> {
        for (name, color) in [
            ("base_color", self.base_color),
            ("inner_color", self.inner_color),
            ("limbal_color", self.limbal_color),
        ] {
            for channel in color {
                range(name, channel, 0.0, 1.0)?;
            }
        }
        range("fiber_contrast", self.fiber_contrast, 0.0, 3.0)?;
        range("crypt_strength", self.crypt_strength, 0.0, 1.0)?;
        range("collarette", self.collarette, 0.25, 0.8)?;
        range("normal_strength", self.normal_strength, 0.0, 3.0)?;
        range("iris roughness", self.roughness, 0.05, 1.0)?;
        range("photographic_detail", self.photographic_detail, 0.0, 1.0)
    }
}

impl Default for IrisParams {
    fn default() -> Self {
        Self {
            base_color: [0.115, 0.16, 0.065],
            inner_color: [0.30, 0.19, 0.055],
            limbal_color: [0.025, 0.040, 0.022],
            fiber_contrast: 1.50,
            crypt_strength: 0.58,
            collarette: 0.50,
            normal_strength: 0.23,
            roughness: 0.46,
            photographic_detail: 0.94,
        }
    }
}

/// Scleral tissue, subsurface vessels and its hydrated dielectric surface.
/// All colors are linear RGB. `roughness` belongs to the thin tear film, not the
/// underlying tissue; keep it low to avoid a frosted or waxy appearance.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScleraParams {
    pub tint: [f32; 3],
    pub vessel_color: [f32; 3],
    pub vessel_density: f32,
    pub vessel_strength: f32,
    pub normal_strength: f32,
    pub roughness: f32,
}

impl Default for ScleraParams {
    fn default() -> Self {
        Self {
            tint: [0.65, 0.665, 0.625],
            vessel_color: [0.40, 0.075, 0.060],
            vessel_density: 0.88,
            vessel_strength: 0.62,
            normal_strength: 0.065,
            roughness: 0.085,
        }
    }
}

impl ScleraParams {
    fn validate(self) -> Result<(), EyeError> {
        for channel in self.tint.into_iter().chain(self.vessel_color) {
            range("sclera color", channel, 0.0, 1.0)?;
        }
        range("vessel_density", self.vessel_density, 0.0, 1.0)?;
        range("vessel_strength", self.vessel_strength, 0.0, 1.0)?;
        range("sclera normal_strength", self.normal_strength, 0.0, 2.0)?;
        range("sclera roughness", self.roughness, 0.05, 1.0)
    }
}

/// Complete deterministic eye-generation request.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EyeConfig {
    pub seed: u64,
    pub anatomy: EyeAnatomy,
    pub iris: IrisParams,
    pub sclera: ScleraParams,
    pub quality: MeshQuality,
    /// Width of square iris maps and of the equirectangular sclera maps.
    /// Must be a power of two in `16..=4096`.
    pub texture_size: u32,
}

impl Default for EyeConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            anatomy: EyeAnatomy::default(),
            iris: IrisParams::default(),
            sclera: ScleraParams::default(),
            quality: MeshQuality::default(),
            texture_size: 512,
        }
    }
}

impl EyeConfig {
    /// Checks physical relationships, finite PBR parameters and generation budgets.
    pub fn validate(&self) -> Result<(), EyeError> {
        self.anatomy.validate()?;
        self.iris.validate()?;
        self.sclera.validate()?;
        self.quality.validate()?;
        if !(16..=4096).contains(&self.texture_size) || !self.texture_size.is_power_of_two() {
            return Err(fail("texture_size must be a power of two in 16..=4096"));
        }
        Ok(())
    }
}

fn range(name: &str, value: f32, minimum: f32, maximum: f32) -> Result<(), EyeError> {
    if value.is_finite() && (minimum..=maximum).contains(&value) {
        Ok(())
    } else {
        Err(fail(format!(
            "{name} must be finite and in {minimum}..={maximum}, got {value}"
        )))
    }
}
