//! Persisted upscaling / frame-generation settings and the pluggable backend seam.
//!
//! The renderer never talks to a vendor SDK directly. A backend (e.g. NVIDIA
//! Streamline in `voxy_streamline`) implements [`UpscalerPlugin`], reports what the
//! selected adapter really supports, and the user's [`UpscalingSettings`] are
//! resolved against that report. Unsupported options degrade to `Off` with a
//! reason instead of failing startup.
use crate::{FrameGenerationCapabilities, FrameGenerationMode};
use serde_json::{Map, Value, json};

/// Spatial-temporal upscaling selection (DLSS Super Resolution family).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SuperResolutionMode {
    #[default]
    Off,
    UltraPerformance,
    Performance,
    Balanced,
    Quality,
    UltraQuality,
    /// Native-resolution anti-aliasing (DLAA).
    Native,
}

impl SuperResolutionMode {
    const NAMES: [(&'static str, Self); 7] = [
        ("off", Self::Off),
        ("ultra_performance", Self::UltraPerformance),
        ("performance", Self::Performance),
        ("balanced", Self::Balanced),
        ("quality", Self::Quality),
        ("ultra_quality", Self::UltraQuality),
        ("dlaa", Self::Native),
    ];
    #[must_use]
    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, m)| *m == self)
            .map_or("off", |(n, _)| n)
    }
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, m)| *m)
    }
}

/// Low-latency mode. Frame generation requires it to be active.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LatencyMode {
    #[default]
    Off,
    LowLatency,
    Boost,
}

/// DLSS 5 neural rendering: per-pixel appearance enhancement on top of SR.
/// Controls are in `[0, 1]`; zero keeps authored structure/tone untouched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NeuralRenderingSettings {
    pub enabled: bool,
    pub structure: f32,
    pub tone: f32,
}

/// User-facing upscaling settings, persisted as JSON (see [`UpscalingSettings::read`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UpscalingSettings {
    pub super_resolution: SuperResolutionMode,
    pub ray_reconstruction: bool,
    pub neural_rendering: NeuralRenderingSettings,
    pub frame_generation: FrameGenerationMode,
    pub latency: LatencyMode,
}

impl UpscalingSettings {
    #[must_use]
    pub fn to_json(&self) -> Value {
        let fg = match self.frame_generation {
            FrameGenerationMode::Off => json!("off"),
            FrameGenerationMode::Fixed { generated_frames } => json!(generated_frames + 1),
            FrameGenerationMode::Dynamic { target_fps } => match target_fps {
                Some(fps) => json!({ "dynamic": fps }),
                None => json!("dynamic"),
            },
        };
        json!({
            "super_resolution": self.super_resolution.name(),
            "ray_reconstruction": self.ray_reconstruction,
            "neural_rendering": {
                "enabled": self.neural_rendering.enabled,
                "structure": self.neural_rendering.structure,
                "tone": self.neural_rendering.tone,
            },
            "frame_generation": fg,
            "latency": match self.latency {
                LatencyMode::Off => "off",
                LatencyMode::LowLatency => "low_latency",
                LatencyMode::Boost => "boost",
            },
        })
    }

    /// Apply a partial JSON object; unknown keys and out-of-range values are rejected.
    ///
    /// `frame_generation` accepts `"off"`, a total multiplier `2..=4` (2x = one
    /// generated frame), `"dynamic"`, or `{ "dynamic": target_fps }`.
    /// # Errors
    /// Returns a description of the first invalid field.
    pub fn patched(&self, patch: &Value) -> Result<Self, String> {
        let object = patch
            .as_object()
            .ok_or("upscaling settings must be an object")?;
        let mut next = *self;
        for (key, value) in object {
            match key.as_str() {
                "super_resolution" => {
                    next.super_resolution = value
                        .as_str()
                        .and_then(SuperResolutionMode::from_name)
                        .ok_or("super_resolution: off|ultra_performance|performance|balanced|quality|ultra_quality|dlaa")?;
                }
                "ray_reconstruction" => {
                    next.ray_reconstruction =
                        value.as_bool().ok_or("ray_reconstruction must be a bool")?;
                }
                "neural_rendering" => next.neural_rendering = neural(next.neural_rendering, value)?,
                "frame_generation" => next.frame_generation = frame_generation(value)?,
                "latency" => {
                    next.latency = match value.as_str() {
                        Some("off") => LatencyMode::Off,
                        Some("low_latency") => LatencyMode::LowLatency,
                        Some("boost") => LatencyMode::Boost,
                        _ => return Err("latency: off|low_latency|boost".into()),
                    };
                }
                other => return Err(format!("unknown upscaling setting `{other}`")),
            }
        }
        Ok(next)
    }

    /// Read settings from disk; a missing file yields defaults (everything off).
    /// # Errors
    /// Returns I/O, JSON and validation errors.
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                Self::default().patched(&value)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// # Errors
    /// Returns I/O errors.
    pub fn write(&self, path: &std::path::Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.to_json()).map_err(std::io::Error::other)?;
        std::fs::write(path, text + "\n")
    }
}

fn neural(
    current: NeuralRenderingSettings,
    value: &Value,
) -> Result<NeuralRenderingSettings, String> {
    if let Some(enabled) = value.as_bool() {
        return Ok(NeuralRenderingSettings { enabled, ..current });
    }
    let object: &Map<String, Value> = value
        .as_object()
        .ok_or("neural_rendering must be a bool or object")?;
    let mut next = current;
    for (key, value) in object {
        match key.as_str() {
            "enabled" => {
                next.enabled = value
                    .as_bool()
                    .ok_or("neural_rendering.enabled must be a bool")?;
            }
            "structure" | "tone" => {
                #[allow(clippy::cast_possible_truncation)]
                let v = value
                    .as_f64()
                    .filter(|v| (0.0..=1.0).contains(v))
                    .ok_or_else(|| format!("neural_rendering.{key} must be in [0, 1]"))?
                    as f32;
                if key == "structure" {
                    next.structure = v;
                } else {
                    next.tone = v;
                }
            }
            other => return Err(format!("unknown neural_rendering setting `{other}`")),
        }
    }
    Ok(next)
}

fn frame_generation(value: &Value) -> Result<FrameGenerationMode, String> {
    const HELP: &str = "frame_generation: \"off\" | 2..=4 | \"dynamic\" | {\"dynamic\": fps}";
    if let Some(multiplier) = value.as_u64() {
        return match multiplier {
            1 => Ok(FrameGenerationMode::Off),
            2..=4 => Ok(FrameGenerationMode::Fixed {
                generated_frames: u32::try_from(multiplier - 1).map_err(|e| e.to_string())?,
            }),
            _ => Err(HELP.into()),
        };
    }
    match value {
        Value::String(s) if s == "off" => Ok(FrameGenerationMode::Off),
        Value::String(s) if s == "dynamic" => Ok(FrameGenerationMode::Dynamic { target_fps: None }),
        Value::Object(o) if o.len() == 1 => {
            #[allow(clippy::cast_possible_truncation)]
            let fps = o
                .get("dynamic")
                .and_then(Value::as_f64)
                .filter(|f| f.is_finite() && *f > 0.0)
                .ok_or(HELP)? as f32;
            Ok(FrameGenerationMode::Dynamic {
                target_fps: Some(fps),
            })
        }
        _ => Err(HELP.into()),
    }
}

/// What a backend can do on the selected adapter, from the SDK, never a name heuristic.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct UpscalerCapabilities {
    pub super_resolution: bool,
    pub ray_reconstruction: bool,
    pub neural_rendering: bool,
    pub latency: bool,
    pub frame_generation: FrameGenerationCapabilities,
}

/// Settings after degrading everything the backend cannot do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedUpscaling {
    pub settings: UpscalingSettings,
    /// Human-readable reasons for every option that was turned off.
    pub downgrades: Vec<String>,
}

/// Degrade `requested` to what `caps` allows. Frame generation forces low
/// latency on (it is required) when the backend supports it.
#[must_use]
pub fn resolve(requested: UpscalingSettings, caps: &UpscalerCapabilities) -> ResolvedUpscaling {
    let mut s = requested;
    let mut downgrades = Vec::new();
    if s.super_resolution != SuperResolutionMode::Off && !caps.super_resolution {
        downgrades.push(format!(
            "super resolution `{}` unavailable",
            s.super_resolution.name()
        ));
        s.super_resolution = SuperResolutionMode::Off;
    }
    if s.ray_reconstruction && !caps.ray_reconstruction {
        downgrades.push("ray reconstruction unavailable".into());
        s.ray_reconstruction = false;
    }
    if s.neural_rendering.enabled && !caps.neural_rendering {
        downgrades.push("neural rendering (DLSS 5) unavailable".into());
        s.neural_rendering.enabled = false;
    }
    if s.neural_rendering.enabled && s.super_resolution == SuperResolutionMode::Off {
        downgrades.push("neural rendering needs super resolution or DLAA; using DLAA".into());
        s.super_resolution = SuperResolutionMode::Native;
    }
    if s.latency != LatencyMode::Off && !caps.latency {
        downgrades.push("low-latency mode unavailable".into());
        s.latency = LatencyMode::Off;
    }
    if s.frame_generation != FrameGenerationMode::Off {
        if s.latency == LatencyMode::Off && caps.latency {
            s.latency = LatencyMode::LowLatency;
        }
        let reflex = s.latency != LatencyMode::Off;
        if let Err(e) = s.frame_generation.validate(caps.frame_generation, reflex) {
            downgrades.push(format!("frame generation disabled: {e:?}"));
            s.frame_generation = FrameGenerationMode::Off;
        }
    }
    ResolvedUpscaling {
        settings: s,
        downgrades,
    }
}

/// A pluggable upscaling / frame-generation backend.
pub trait UpscalerPlugin {
    /// Short identifier shown in logs and settings UI, e.g. `"streamline"`.
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> UpscalerCapabilities;
    /// Apply already-resolved settings for `output` size. Returns the render
    /// resolution the scene must be drawn at (equal to `output` when SR is off).
    /// # Errors
    /// Backend-specific failure; the caller should fall back to [`NoUpscaler`].
    fn configure(
        &mut self,
        settings: &UpscalingSettings,
        output: [u32; 2],
    ) -> Result<[u32; 2], String>;
}

/// Default backend: native rendering, nothing supported.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoUpscaler;

impl UpscalerPlugin for NoUpscaler {
    fn name(&self) -> &'static str {
        "none"
    }
    fn capabilities(&self) -> UpscalerCapabilities {
        UpscalerCapabilities::default()
    }
    fn configure(&mut self, _: &UpscalingSettings, output: [u32; 2]) -> Result<[u32; 2], String> {
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_caps() -> UpscalerCapabilities {
        UpscalerCapabilities {
            super_resolution: true,
            ray_reconstruction: true,
            neural_rendering: true,
            latency: true,
            frame_generation: FrameGenerationCapabilities {
                available: true,
                max_generated_frames: 3,
                dynamic_available: true,
            },
        }
    }

    #[test]
    fn json_roundtrip_and_validation() {
        let s = UpscalingSettings::default()
            .patched(&json!({
                "super_resolution": "quality",
                "neural_rendering": {"enabled": true, "structure": 0.5},
                "frame_generation": 4,
                "latency": "boost",
            }))
            .unwrap();
        assert_eq!(s.super_resolution, SuperResolutionMode::Quality);
        assert_eq!(
            s.frame_generation,
            FrameGenerationMode::Fixed {
                generated_frames: 3
            }
        );
        assert_eq!(
            UpscalingSettings::default().patched(&s.to_json()).unwrap(),
            s
        );
        let d = UpscalingSettings::default()
            .patched(&json!({"frame_generation": {"dynamic": 240.0}}))
            .unwrap();
        assert_eq!(
            d.frame_generation,
            FrameGenerationMode::Dynamic {
                target_fps: Some(240.0)
            }
        );
        assert!(
            UpscalingSettings::default()
                .patched(&json!({"frame_generation": 5}))
                .is_err()
        );
        assert!(
            UpscalingSettings::default()
                .patched(&json!({"neural_rendering": {"tone": 2}}))
                .is_err()
        );
        assert!(
            UpscalingSettings::default()
                .patched(&json!({"bogus": 1}))
                .is_err()
        );
    }

    #[test]
    fn resolve_degrades_and_forces_reflex() {
        let req = UpscalingSettings::default()
            .patched(&json!({"neural_rendering": true, "frame_generation": 3}))
            .unwrap();
        let r = resolve(req, &full_caps());
        assert_eq!(r.settings.super_resolution, SuperResolutionMode::Native);
        assert_eq!(r.settings.latency, LatencyMode::LowLatency);
        assert_eq!(
            r.settings.frame_generation,
            FrameGenerationMode::Fixed {
                generated_frames: 2
            }
        );

        let none = resolve(req, &NoUpscaler.capabilities());
        assert_eq!(none.settings, UpscalingSettings::default());
        assert!(!none.downgrades.is_empty());
    }
}
