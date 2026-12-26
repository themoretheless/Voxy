//! Terrain selection is validated before window/driver initialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainBackend {
    Cpu,
    Gpu,
    Cuda { ordinal: usize },
}

impl TerrainBackend {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut args = args.into_iter();
        let mut gpu = false;
        let mut cuda = false;
        let mut cuda_projectiles = false;
        let mut ordinal = None;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--gpu-terrain" => gpu = true,
                "--cuda-terrain" => cuda = true,
                "--cuda-projectiles"
                | "--cuda-character-motion"
                | "--cuda-vehicle-motion"
                | "--cuda-collisions"
                | "--cuda-water" => cuda_projectiles = true,
                "--cuda-device" => {
                    if ordinal.is_some() {
                        return Err("--cuda-device must be specified once".into());
                    }
                    let value = args.next().ok_or("--cuda-device requires an ordinal")?;
                    let parsed = value
                        .parse::<usize>()
                        .map_err(|_| "invalid CUDA device ordinal")?;
                    if i32::try_from(parsed).is_err() {
                        return Err("CUDA device ordinal exceeds the driver range".into());
                    }
                    ordinal = Some(parsed);
                }
                _ => {}
            }
        }
        if gpu && cuda {
            return Err("choose one terrain backend: --gpu-terrain or --cuda-terrain".into());
        }
        if ordinal.is_some() && !cuda && !cuda_projectiles {
            return Err("--cuda-device requires a CUDA terrain/motion/collision flag".into());
        }
        Ok(if cuda {
            Self::Cuda {
                ordinal: ordinal.unwrap_or(0),
            }
        } else if gpu {
            Self::Gpu
        } else {
            Self::Cpu
        })
    }
}

pub fn startup_radius(args: impl IntoIterator<Item = String>) -> Result<i32, String> {
    let mut args = args.into_iter();
    let mut radius = None;
    while let Some(arg) = args.next() {
        if arg != "--terrain-radius" {
            continue;
        }
        if radius.is_some() {
            return Err("--terrain-radius must be specified once".into());
        }
        let max = voxy_runtime::MAX_BOOTSTRAP_RADIUS;
        let value = args
            .next()
            .and_then(|value| value.parse::<i32>().ok())
            .filter(|value| (0..=max).contains(value))
            .ok_or_else(|| format!("--terrain-radius expects an integer from 0 to {max}"))?;
        radius = Some(value);
    }
    Ok(radius.unwrap_or(1))
}

/// Parses `--terrain-layers N` (near vertical chunk-layer span).
///
/// Defaults to `1` (the historical single visible chunk layer). Accepted values are
/// `1..=voxy_runtime::MAX_TERRAIN_LAYERS` (4); combined with the horizontal radius the
/// near window must also fit `voxy_runtime::MAX_TERRAIN_WINDOW_CHUNKS` /
/// `MAX_TERRAIN_HALO_CHUNKS`, validated by [`validate_options`].
///
/// Terrain in the near columns should fit within `32 * layers` blocks (2 layers = 64,
/// 4 layers = 128). The far cutout masks the full near columns over the selected macro Y
/// range, so terrain rising above the near window in those columns is a near/far gap;
/// pick enough layers for the tallest terrain in the near window.
pub fn terrain_layers(args: impl IntoIterator<Item = String>) -> Result<i32, String> {
    let mut args = args.into_iter();
    let mut layers = None;
    while let Some(arg) = args.next() {
        if arg != "--terrain-layers" {
            continue;
        }
        if layers.is_some() {
            return Err("--terrain-layers must be specified once".into());
        }
        let value = args.next().ok_or("--terrain-layers requires 1..=4")?;
        let parsed = value
            .parse::<i32>()
            .ok()
            .filter(|value| (1..=voxy_runtime::MAX_TERRAIN_LAYERS).contains(value))
            .ok_or("--terrain-layers expects an integer from 1 to 4")?;
        layers = Some(parsed);
    }
    Ok(layers.unwrap_or(1))
}

/// Validates the combined near-window and far-LOD options after parsing.
///
/// Rejects near windows beyond the visible/halo chunk caps and layered far windows whose
/// worst-case candidate/source budgets exceed the far limits (parser and startup agree).
///
/// # Errors
/// Returns the validation diagnostic for the first unsupported combination.
pub fn validate_options(
    terrain_radius: i32,
    terrain_layers: i32,
    far_lod: Option<&voxy_runtime::FarLodConfig>,
) -> Result<(), String> {
    voxy_runtime::validate_terrain_window(terrain_radius, terrain_layers)
        .map_err(|error| error.to_string())?;
    if let Some(config) = far_lod {
        config
            .validate_for_near_layers(terrain_layers)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Parses opt-in far-LOD flags.
///
/// Semantics:
/// * `--far-lod` alone enables the default hierarchical layer: a `lod = 1` ring and a
///   coarser `lod = 2` horizon, both at radius 2 macro chunks.
/// * `--far-lod --far-lod-radius R` keeps the hierarchy and overrides both layers to
///   radius `R` macro chunks (`lod = 2` still reaches twice as far in blocks).
/// * `--far-lod-radius R` alone (without `--far-lod`) selects a single `lod = 1` layer of
///   radius `R`.
/// * `--far-lod-lod <1|2>` selects a single-layer configuration at that LOD with default
///   radius 2; combined with `--far-lod-radius R` it selects a single layer `(lod, R)`.
///
/// Every accepted configuration is checked against the worst-case source-chunk and
/// macro-candidate budgets for the default single-layer near window (`near_layers = 1`,
/// `near_radius = 0`, see `voxy_runtime::far_lod_budget_usage`), so the parser and startup
/// agree: configurations that would fail with
/// `FarLodError::SourceBudget`/`MacroBudget` are rejected here with a diagnostic (for
/// example `--far-lod-lod 2 --far-lod-radius 4`, which needs 5184 source chunks against a
/// 4096 budget, or `--far-lod --far-lod-radius 4`). `--terrain-layers 1..=4` spans multiple
/// near chunk layers; [`validate_options`] checks the combined window caps and re-runs the
/// worst-case far budget for that layer count via `FarLodConfig::validate_for_near_layers`
/// (layered candidate/source sets grow with the near layer span). Without any flag the far
/// layer stays disabled and existing near-only rendering is unchanged.
pub fn far_lod(
    args: impl IntoIterator<Item = String>,
) -> Result<Option<voxy_runtime::FarLodConfig>, String> {
    let mut args = args.into_iter();
    let mut hierarchical = false;
    let mut lod = None;
    let mut radius = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--far-lod" => hierarchical = true,
            "--far-lod-lod" => {
                if lod.is_some() {
                    return Err("--far-lod-lod must be specified once".into());
                }
                let value = args.next().ok_or("--far-lod-lod requires 1 or 2")?;
                let parsed = value
                    .parse::<u8>()
                    .ok()
                    .filter(|value| (1..=2).contains(value))
                    .ok_or("--far-lod-lod expects 1 or 2")?;
                lod = Some(parsed);
            }
            "--far-lod-radius" => {
                if radius.is_some() {
                    return Err("--far-lod-radius must be specified once".into());
                }
                let value = args.next().ok_or("--far-lod-radius requires 1..=4")?;
                let parsed = value
                    .parse::<i32>()
                    .ok()
                    .filter(|value| (1..=voxy_runtime::MAX_FAR_LOD_RADIUS).contains(value))
                    .ok_or("--far-lod-radius expects an integer from 1 to 4")?;
                radius = Some(parsed);
            }
            _ => {}
        }
    }
    if !hierarchical && lod.is_none() && radius.is_none() {
        return Ok(None);
    }
    let config = match (hierarchical, lod, radius) {
        (true, None, None) => voxy_runtime::FarLodConfig::default_hierarchical(),
        (true, None, Some(radius)) => {
            voxy_runtime::FarLodConfig::hierarchical(radius).map_err(|error| error.to_string())?
        }
        (_, Some(lod), radius) => voxy_runtime::FarLodConfig::single(lod, radius.unwrap_or(2))
            .map_err(|error| error.to_string())?,
        (false, None, Some(radius)) => {
            voxy_runtime::FarLodConfig::single(1, radius).map_err(|error| error.to_string())?
        }
        (false, None, None) => return Ok(None),
    };
    let usage = voxy_runtime::far_lod_budget_usage(&config).map_err(|error| error.to_string())?;
    if usage.macro_candidates > voxy_runtime::MAX_FAR_LOD_MACRO_CHUNKS
        || usage.source_chunks > voxy_runtime::MAX_FAR_LOD_SOURCE_CHUNKS
    {
        return Err(format!(
            "far LOD configuration needs {} source chunks and {} macro candidates, exceeding budgets {} / {}; reduce --far-lod-radius (LOD 2 accepts 1..=3, hierarchical accepts 1..=3) or use --far-lod-lod 1",
            usage.source_chunks,
            usage.macro_candidates,
            voxy_runtime::MAX_FAR_LOD_SOURCE_CHUNKS,
            voxy_runtime::MAX_FAR_LOD_MACRO_CHUNKS,
        ));
    }
    Ok(Some(config))
}

/// Shares the selected ordinal with terrain without requiring CUDA terrain.
pub fn motion_device(args: impl IntoIterator<Item = String>) -> Result<Option<usize>, String> {
    let args: Vec<_> = args.into_iter().collect();
    TerrainBackend::parse(args.clone())?;
    if !args.iter().any(|arg| {
        arg == "--cuda-projectiles"
            || arg == "--cuda-character-motion"
            || arg == "--cuda-vehicle-motion"
            || arg == "--cuda-collisions"
            || arg == "--cuda-water"
    }) {
        return Ok(None);
    }
    let ordinal = args
        .windows(2)
        .find(|pair| pair[0] == "--cuda-device")
        .map_or(Ok(0), |pair| {
            pair[1]
                .parse::<usize>()
                .map_err(|_| "invalid CUDA device ordinal".to_owned())
        })?;
    Ok(Some(ordinal))
}

/// Estimates `(total_active_chunks, total_bytes)` for a cylindrical/square horizontal view distance
/// `(2 * R + 1)^2 * vertical_chunks` using saturating arithmetic.
#[allow(dead_code)]
pub fn estimate_active_chunk_column_budget(
    view_distance_chunks: u32,
    vertical_chunks: u32,
    bytes_per_chunk: u64,
) -> (u64, u64) {
    if vertical_chunks == 0 {
        return (0, 0);
    }
    let diameter = u64::from(view_distance_chunks)
        .saturating_mul(2)
        .saturating_add(1);
    let columns = diameter.saturating_mul(diameter);
    let total_chunks = columns.saturating_mul(u64::from(vertical_chunks));
    let total_bytes = total_chunks.saturating_mul(bytes_per_chunk);
    (total_chunks, total_bytes)
}

#[cfg(test)]
mod tests {
    use super::TerrainBackend;
    use voxy_runtime::FarLodConfig;
    fn parse(args: &[&str]) -> Result<TerrainBackend, String> {
        TerrainBackend::parse(args.iter().map(ToString::to_string))
    }
    #[test]
    fn startup_radius_keeps_default_and_checks_generator_limit() {
        let radius = |args: &[&str]| super::startup_radius(args.iter().map(ToString::to_string));
        assert_eq!(radius(&[]), Ok(1));
        assert_eq!(radius(&["--gpu-terrain", "--terrain-radius", "8"]), Ok(8));
        assert_eq!(radius(&["--terrain-radius", "0"]), Ok(0));
        for args in [
            vec!["--terrain-radius"],
            vec!["--terrain-radius", "9"],
            vec!["--terrain-radius", "-1"],
            vec!["--terrain-radius", "2", "--terrain-radius", "3"],
        ] {
            assert!(radius(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn explicit_device_and_existing_flags() {
        assert_eq!(parse(&[]), Ok(TerrainBackend::Cpu));
        assert_eq!(parse(&["--gpu-terrain"]), Ok(TerrainBackend::Gpu));
        assert_eq!(
            parse(&["--cuda-terrain"]),
            Ok(TerrainBackend::Cuda { ordinal: 0 })
        );
        assert_eq!(
            parse(&["--autopilot", "--cuda-device", "2", "--cuda-terrain"]),
            Ok(TerrainBackend::Cuda { ordinal: 2 })
        );
    }
    #[test]
    fn cuda_projectiles_can_share_device_without_selecting_cuda_terrain() {
        let args = ["--gpu-terrain", "--cuda-projectiles", "--cuda-device", "2"];
        assert_eq!(parse(&args), Ok(TerrainBackend::Gpu));
        assert_eq!(
            super::motion_device(args.iter().map(ToString::to_string)),
            Ok(Some(2))
        );
        assert_eq!(
            super::motion_device(["--cuda-projectiles".to_owned()]),
            Ok(Some(0))
        );
    }
    #[test]
    fn character_motion_can_select_device_with_cpu_terrain() {
        let args = ["--cuda-character-motion", "--cuda-device", "3"];
        assert_eq!(parse(&args), Ok(TerrainBackend::Cpu));
        assert_eq!(
            super::motion_device(args.iter().map(ToString::to_string)),
            Ok(Some(3))
        );
    }
    #[test]
    fn vehicle_motion_uses_the_shared_device_independently_of_terrain() {
        let args = ["--cuda-vehicle-motion", "--cuda-device", "2"];
        assert_eq!(parse(&args), Ok(TerrainBackend::Cpu));
        assert_eq!(
            super::motion_device(args.iter().map(ToString::to_string)),
            Ok(Some(2))
        );
    }
    #[test]
    fn cuda_collision_selects_device_without_changing_terrain() {
        let args = ["--cuda-collisions", "--cuda-device", "2"];
        assert_eq!(parse(&args), Ok(TerrainBackend::Cpu));
        assert_eq!(
            super::motion_device(args.iter().map(ToString::to_string)),
            Ok(Some(2))
        );
    }
    #[test]
    fn cuda_water_uses_selected_device_with_cpu_terrain() {
        let args = ["--cuda-water", "--cuda-device", "3"];
        assert_eq!(parse(&args), Ok(TerrainBackend::Cpu));
        assert_eq!(
            super::motion_device(args.iter().map(ToString::to_string)),
            Ok(Some(3))
        );
        assert_eq!(
            super::motion_device(["--cuda-water".to_owned()]),
            Ok(Some(0))
        );
    }
    #[test]
    fn invalid_selection_is_rejected_before_driver_work() {
        for args in [
            vec!["--cuda-device"],
            vec!["--cuda-device", "-1", "--cuda-terrain"],
            vec!["--cuda-device", "2147483648", "--cuda-terrain"],
            vec!["--cuda-device", "0"],
            vec!["--gpu-terrain", "--cuda-terrain"],
            vec!["--cuda-terrain", "--cuda-device", "0", "--cuda-device", "1"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }
    #[test]
    fn active_chunk_column_budget_scales_with_diameter_squared() {
        let (chunks, bytes) = super::estimate_active_chunk_column_budget(4, 8, 4096);
        assert_eq!(chunks, 9 * 9 * 8);
        assert_eq!(bytes, 9 * 9 * 8 * 4096);
        assert_eq!(
            super::estimate_active_chunk_column_budget(10, 0, 4096),
            (0, 0)
        );
    }

    #[test]
    fn far_lod_defaults_off_and_parses_documented_semantics() {
        let parse = |args: &[&str]| super::far_lod(args.iter().map(ToString::to_string));
        assert_eq!(parse(&[]), Ok(None));
        assert_eq!(parse(&["--gpu-terrain", "--terrain-radius", "2"]), Ok(None));
        assert_eq!(
            parse(&["--far-lod"]),
            Ok(Some(FarLodConfig::default_hierarchical()))
        );
        // `--far-lod --far-lod-radius R` keeps the LOD2 horizon and overrides both layers.
        for radius in 1..=3 {
            let value = radius.to_string();
            let config = parse(&["--far-lod", "--far-lod-radius", &value])
                .unwrap()
                .unwrap();
            assert_eq!(config, FarLodConfig::hierarchical(radius).unwrap());
            assert_eq!(config.layers.len(), 2);
            assert!(config.layers.iter().any(|layer| layer.lod == 2));
        }
        // `--far-lod-radius R` alone selects a single LOD1 layer.
        for radius in 1..=4 {
            let value = radius.to_string();
            assert_eq!(
                parse(&["--far-lod-radius", &value]),
                Ok(Some(FarLodConfig::single(1, radius).unwrap()))
            );
        }
        // `--far-lod-lod` selects a single-layer configuration.
        assert_eq!(
            parse(&["--far-lod-lod", "2"]),
            Ok(Some(FarLodConfig::single(2, 2).unwrap()))
        );
        assert_eq!(
            parse(&["--far-lod", "--far-lod-lod", "2"]),
            Ok(Some(FarLodConfig::single(2, 2).unwrap()))
        );
        assert_eq!(
            parse(&["--far-lod", "--far-lod-lod", "1", "--far-lod-radius", "4"]),
            Ok(Some(FarLodConfig::single(1, 4).unwrap()))
        );
        for bad in [
            vec!["--far-lod-lod"],
            vec!["--far-lod-lod", "0"],
            vec!["--far-lod-lod", "3"],
            vec!["--far-lod-radius"],
            vec!["--far-lod-radius", "0"],
            vec!["--far-lod-radius", "5"],
            vec!["--far-lod-radius", "abc"],
            vec!["--far-lod-lod", "1", "--far-lod-lod", "2"],
            vec!["--far-lod-radius", "1", "--far-lod-radius", "2"],
        ] {
            assert!(parse(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn far_lod_parser_and_startup_agree_on_budgets_for_all_combinations() {
        let parse = |args: &[String]| super::far_lod(args.iter().cloned());
        // Exhaustive single-layer (lod, radius) combinations through both flag spellings.
        for lod in 1..=2_u8 {
            for radius in 1..=voxy_runtime::MAX_FAR_LOD_RADIUS {
                let expected_ok = lod == 1 || radius <= 3;
                for args in [
                    vec![
                        "--far-lod-lod".to_owned(),
                        lod.to_string(),
                        "--far-lod-radius".to_owned(),
                        radius.to_string(),
                    ],
                    vec![
                        "--far-lod".to_owned(),
                        "--far-lod-lod".to_owned(),
                        lod.to_string(),
                        "--far-lod-radius".to_owned(),
                        radius.to_string(),
                    ],
                ] {
                    let parsed = parse(&args);
                    if expected_ok {
                        let config = parsed
                            .unwrap_or_else(|error| panic!("{args:?}: {error}"))
                            .unwrap();
                        assert_eq!(config, FarLodConfig::single(lod, radius).unwrap());
                        assert_budget_fits(&config);
                    } else {
                        let error = parsed.expect_err("oversized LOD2 config must be rejected");
                        assert!(
                            error.contains("exceeding budgets") && error.contains("source chunks"),
                            "{args:?}: {error}"
                        );
                    }
                }
            }
        }
        // Hierarchical radius override: 1..=3 fit, radius 4 exceeds the source budget.
        for radius in 1..=voxy_runtime::MAX_FAR_LOD_RADIUS {
            let args = vec![
                "--far-lod".to_owned(),
                "--far-lod-radius".to_owned(),
                radius.to_string(),
            ];
            let parsed = parse(&args);
            if radius <= 3 {
                let config = parsed
                    .unwrap_or_else(|error| panic!("{args:?}: {error}"))
                    .unwrap();
                assert_eq!(config, FarLodConfig::hierarchical(radius).unwrap());
                assert_eq!(config.layers.len(), 2);
                assert_budget_fits(&config);
                assert_eq!(
                    parsed_config(&args),
                    FarLodConfig::hierarchical(radius).unwrap()
                );
            } else {
                let error = parsed.expect_err("hierarchical radius 4 must be rejected");
                assert!(
                    error.contains("exceeding budgets") && error.contains("source chunks"),
                    "{args:?}: {error}"
                );
            }
        }
        assert_budget_fits(&FarLodConfig::default_hierarchical());

        fn parsed_config(args: &[String]) -> FarLodConfig {
            super::far_lod(args.iter().cloned()).unwrap().unwrap()
        }
        fn assert_budget_fits(config: &FarLodConfig) {
            let usage = voxy_runtime::far_lod_budget_usage(config).unwrap();
            assert!(
                usage.macro_candidates <= voxy_runtime::MAX_FAR_LOD_MACRO_CHUNKS,
                "{config:?}: {usage:?}"
            );
            assert!(
                usage.source_chunks <= voxy_runtime::MAX_FAR_LOD_SOURCE_CHUNKS,
                "{config:?}: {usage:?}"
            );
        }
    }

    #[test]
    fn terrain_layers_defaults_validates_parse_and_combined_window_budget() {
        let parse = |args: &[&str]| super::terrain_layers(args.iter().map(ToString::to_string));
        assert_eq!(parse(&[]), Ok(1));
        assert_eq!(parse(&["--terrain-radius", "2"]), Ok(1));
        for layers in 1..=voxy_runtime::MAX_TERRAIN_LAYERS {
            assert_eq!(
                parse(&["--terrain-layers", &layers.to_string()]),
                Ok(layers)
            );
        }
        for bad in [
            vec!["--terrain-layers"],
            vec!["--terrain-layers", "0"],
            vec!["--terrain-layers", "5"],
            vec!["--terrain-layers", "abc"],
            vec!["--terrain-layers", "1", "--terrain-layers", "2"],
        ] {
            assert!(parse(&bad).is_err(), "{bad:?}");
        }
        let far = FarLodConfig::default_hierarchical();
        // Default one-layer window at maximum radius still fits; four layers at radius 8
        // exceed the visible-chunk cap (17^2 * 4 = 1156 > 1024).
        assert!(super::validate_options(8, 1, None).is_ok());
        assert!(super::validate_options(8, 3, None).is_ok());
        assert!(super::validate_options(8, 4, None).is_err());
        assert!(super::validate_options(1, 4, None).is_ok());
        assert!(super::validate_options(1, 5, None).is_err());
        // Default hierarchy fits the CLI layer range; the layered budget API agrees.
        for layers in 1..=voxy_runtime::MAX_TERRAIN_LAYERS {
            assert!(super::validate_options(1, layers, Some(&far)).is_ok());
            assert!(far.validate_for_near_layers(layers).is_ok());
        }
    }
}
