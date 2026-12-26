//! Strict selection for the isolated experimental hardware probe.
use voxy_render::GraphicsBackend;

/// The value following an argument, which must be present and not another flag.
fn value(
    args: &mut impl Iterator<Item = String>,
    error: &'static str,
) -> Result<String, &'static str> {
    args.next()
        .filter(|value| !value.is_empty() && !value.starts_with("--"))
        .ok_or(error)
}

fn backend(name: Option<&str>) -> Result<GraphicsBackend, &'static str> {
    match name {
        Some("auto") => Ok(GraphicsBackend::Auto),
        Some("metal") => Ok(GraphicsBackend::Metal),
        Some("vulkan") => Ok(GraphicsBackend::Vulkan),
        Some("dx12") => Ok(GraphicsBackend::DirectX12),
        Some("gl") => Ok(GraphicsBackend::OpenGl),
        _ => Err("--backend requires auto|metal|vulkan|dx12|gl"),
    }
}

#[derive(Debug)]
pub(super) struct Options {
    pub backend: GraphicsBackend,
    pub require_nvidia: bool,
    pub rough_image: bool,
    pub face: bool,
    pub capture: Option<std::path::PathBuf>,
    pub narrow: bool,
    pub narrow_control: bool,
}
impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, &'static str> {
        let mut result = Self {
            backend: GraphicsBackend::Auto,
            require_nvidia: false,
            rough_image: false,
            face: false,
            capture: None,
            narrow: false,
            narrow_control: false,
        };
        let mut face_arguments = std::collections::BTreeSet::new();
        let mut experimental = false;
        let mut backend_set = false;
        let mut args = args.into_iter();
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--experimental" if !experimental => experimental = true,
                "--ray-narrow" if !result.narrow => result.narrow = true,
                "--ray-narrow-control" if !result.narrow_control => result.narrow_control = true,
                "--ray-capture"
                    if result.capture.is_none() && !result.face && !result.rough_image =>
                {
                    let path = value(&mut args, "--ray-capture requires a directory")?;
                    result.capture = Some(path.into());
                }
                "--require-nvidia" if !result.require_nvidia => result.require_nvidia = true,
                "--rough-image"
                    if !result.rough_image && !result.face && result.capture.is_none() =>
                {
                    result.rough_image = true;
                }
                "--face" if !result.face && !result.rough_image && result.capture.is_none() => {
                    result.face = true;
                }
                "--eye-closeup"
                | "--lid-close-transition"
                | "--age-transition"
                | "--age-strong-transition"
                    if result.face => {}
                "--backend" if !backend_set => {
                    result.backend = backend(args.next().as_deref())?;
                    backend_set = true;
                }
                "--face-preset" if face_arguments.insert(argument.clone()) => {
                    value(&mut args, "--face-preset requires a JSON path")?;
                }
                "--scale" if face_arguments.insert(argument.clone()) => {
                    let scale = value(&mut args, "--scale requires an integer from 1 to 4")?;
                    if !matches!(scale.as_str(), "1" | "2" | "3" | "4") {
                        return Err("--scale requires an integer from 1 to 4");
                    }
                }
                "--output" if face_arguments.insert(argument.clone()) => {
                    value(&mut args, "--output requires a PNG path")?;
                }
                "--blink-transition"
                | "--brow-transition"
                | "--pupil-transition"
                | "--eye-closeup"
                | "--eye-side"
                | "--eye-directional"
                | "--estimated-eye-light"
                | "--generated-eye-context"
                | "--legacy-eyes"
                | "--lid-clay"
                | "--lid-close-transition"
                | "--lid-flat-color"
                | "--lid-globes"
                | "--lid-head"
                | "--lid-surface"
                | "--mouth"
                | "--oral-above"
                | "--oral-closeup"
                | "--oral-transition"
                | "--skin-closeup"
                | "--skin-depth-transition"
                | "--skin-finish-transition"
                | "--skin-macro-light"
                | "--skin-side"
                | "--tongue"
                | "--tongue-transition"
                    if face_arguments.insert(argument.clone()) => {}
                _ => return Err("unknown, duplicate or conflicting ray-probe argument"),
            }
        }
        if !face_arguments.is_empty() && !result.face {
            return Err("face rendering arguments require --face");
        }
        if result.narrow_control && !result.narrow {
            return Err("--ray-narrow-control requires --ray-narrow");
        }
        if result.narrow && result.capture.is_none() {
            return Err("--ray-narrow requires --ray-capture");
        }
        if !experimental {
            return Err("use --experimental to run the isolated wgpu ray-query probe");
        }
        Ok(result)
    }

    #[cfg(test)]
    pub(super) const fn active_mode_label(&self) -> &'static str {
        if self.face {
            "face"
        } else if self.rough_image {
            "rough-image"
        } else if self.narrow_control {
            "ray-narrow-control"
        } else if self.narrow {
            "ray-narrow"
        } else if self.capture.is_some() {
            "ray-capture"
        } else {
            "default-probe"
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Options, &'static str> {
        Options::parse(args.iter().map(|arg| (*arg).to_owned()))
    }
    #[test]
    fn matched_control_cannot_be_silently_selected_without_narrow_mode() {
        assert!(parse(&["--experimental", "--ray-narrow-control"]).is_err());
        assert!(
            parse(&[
                "--experimental",
                "--ray-capture",
                "/tmp/capture",
                "--ray-narrow-control"
            ])
            .is_err()
        );
        assert!(
            parse(&[
                "--experimental",
                "--ray-capture",
                "/tmp/capture",
                "--ray-narrow",
                "--ray-narrow-control",
                "--ray-narrow-control"
            ])
            .is_err()
        );
        assert!(
            parse(&[
                "--experimental",
                "--ray-capture",
                "/tmp/capture",
                "--ray-narrow",
                "--ray-narrow-control"
            ])
            .unwrap()
            .narrow_control
        );
    }
    #[test]
    fn narrow_requires_capture_and_explicit_experimental_selection() {
        assert!(parse(&["--experimental", "--ray-narrow"]).is_err());
        assert!(parse(&["--ray-capture", "/tmp/capture", "--ray-narrow"]).is_err());
        assert!(
            parse(&[
                "--experimental",
                "--ray-capture",
                "/tmp/capture",
                "--ray-narrow",
                "--ray-narrow"
            ])
            .is_err()
        );
        assert!(
            parse(&[
                "--experimental",
                "--ray-capture",
                "/tmp/capture",
                "--ray-narrow"
            ])
            .unwrap()
            .narrow
        );
    }
    #[test]
    fn capture_mode_requires_path_and_rejects_mixed_render_modes() {
        assert!(parse(&["--experimental", "--ray-capture"]).is_err());
        assert!(parse(&["--experimental", "--ray-capture", "--face"]).is_err());
        assert!(parse(&["--experimental", "--ray-capture", "/tmp/capture", "--face"]).is_err());
        assert!(
            parse(&[
                "--experimental",
                "--rough-image",
                "--ray-capture",
                "/tmp/capture"
            ])
            .is_err()
        );
        assert_eq!(
            parse(&["--experimental", "--ray-capture", "/tmp/capture"])
                .unwrap()
                .capture
                .unwrap(),
            std::path::PathBuf::from("/tmp/capture")
        );
    }
    #[test]
    fn selection_rejects_ignored_or_conflicting_arguments() {
        for args in [
            vec![],
            vec!["--experimental", "--backend"],
            vec!["--experimental", "--backend", "cuda"],
            vec!["--experimental", "--unknown"],
            vec![
                "--experimental",
                "--backend",
                "metal",
                "--backend",
                "vulkan",
            ],
            vec!["--experimental", "--face", "--rough-image"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
        let options =
            parse(&["--experimental", "--backend", "vulkan", "--require-nvidia"]).unwrap();
        assert_eq!(options.backend, GraphicsBackend::Vulkan);
        assert!(options.require_nvidia);
        assert_eq!(
            parse(&["--experimental"]).unwrap().backend,
            GraphicsBackend::Auto
        );
        assert_eq!(
            parse(&["--experimental"]).unwrap().active_mode_label(),
            "default-probe"
        );
        assert_eq!(
            parse(&["--experimental", "--face"])
                .unwrap()
                .active_mode_label(),
            "face"
        );
    }
    #[test]
    fn face_modes_preserve_existing_render_arguments() {
        assert!(
            parse(&[
                "--experimental",
                "--face",
                "--backend",
                "metal",
                "--face-preset",
                "preset.json",
                "--skin-closeup",
                "--skin-macro-light"
            ])
            .is_ok()
        );
        assert!(parse(&["--experimental", "--lid-surface", "--eye-side", "--face"]).is_ok());
        for args in [
            vec!["--experimental", "--face", "--face-preset"],
            vec![
                "--experimental",
                "--face",
                "--face-preset",
                "--backend",
                "metal",
            ],
            vec!["--experimental", "--skin-closeup"],
            vec![
                "--experimental",
                "--face",
                "--skin-closeup",
                "--skin-closeup",
            ],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }
}
