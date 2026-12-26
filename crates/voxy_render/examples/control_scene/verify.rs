use super::*;
use scene::Counts;
use serde_json::json;
const REFERENCE: &[u8] =
    include_bytes!("../../../../docs/engine-status-2026-12-12/eng05-control.png");
pub fn counts_ok(c: Counts) -> bool {
    c.visible > 1
        && c.culled > 0
        && c.levels == [0, 1]
        && c.indices == [12288, 3072]
        && c.glass == [5, 4]
}
fn capture(
    host: &mut SceneSurface,
    scene: &mut Scene,
    mode: Mode,
    phase: f32,
) -> Result<(Counts, Vec<u8>)> {
    host.request_frame_capture()?;
    let c = scene.present(host, phase, mode, true, None)?;
    let (_, result) = host.take_frame_capture().ok_or("capture incomplete")?;
    let (png, size) = result?;
    if size != [W, H] {
        return Err("bad capture dimensions".into());
    }
    Ok((c, png))
}
fn rgb(bytes: &[u8]) -> Result<Vec<u8>> {
    let image = image::load_from_memory(bytes)?.into_rgb8();
    if image.dimensions() != (W, H) {
        return Err("bad PNG size".into());
    }
    Ok(image.into_raw())
}
fn difference(a: &[u8], b: &[u8]) -> [usize; 3] {
    let mut count = 0;
    let mut large = 0;
    let mut peak = 0;
    for (a, b) in a.chunks_exact(3).zip(b.chunks_exact(3)) {
        let d = (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap_or(0);
        count += usize::from(d != 0);
        large += usize::from(d > 3);
        peak = peak.max(d as usize);
    }
    [count, large, peak]
}
pub fn run(host: &mut SceneSurface, scene: &mut Scene, out: &Path) -> Result<serde_json::Value> {
    run_with(out, |mode, phase| capture(host, scene, mode, phase))
}
pub(super) fn run_with(
    out: &Path,
    mut capture: impl FnMut(Mode, f32) -> Result<(Counts, Vec<u8>)>,
) -> Result<serde_json::Value> {
    let (c, frame) = capture(Mode::Full, 0.)?;
    std::fs::write(out.join("frame.png"), &frame)?;
    let base = rgb(&frame)?;
    let mut report = json!({"counts":c,"rgb_blake3":blake3::hash(&base).to_hex().to_string(),"difference_fields":["changed_pixels","max_channel_delta_gt_3_pixels","peak_channel_delta"]});
    let mut passed = counts_ok(c);
    {
        let expected = rgb(REFERENCE)?;
        let diff = difference(&base, &expected);
        passed &= diff[0] == 0;
        report["reference_difference"] = json!(diff);
    }
    for mode in [
        Mode::NoCull,
        Mode::CpuSkin,
        Mode::Rest,
        Mode::Matte,
        Mode::NoLight,
        Mode::NoShadow,
        Mode::NoMarkers,
        Mode::Reverse,
        Mode::Fine,
    ] {
        let (counts, bytes) = capture(mode, 0.)?;
        let diff = difference(&base, &rgb(&bytes)?);
        let ok = match mode {
            Mode::NoCull => {
                counts.culled == 0 && counts.visible == c.visible + c.culled && diff[0] == 0
            }
            Mode::CpuSkin => diff[1] <= 16,
            Mode::Fine => counts.levels == [0, 0] && diff[0] >= 10,
            Mode::Reverse => counts.glass == [4, 5] && diff[1] >= 1000,
            _ => diff[1] >= 1000,
        };
        passed &= ok;
        report[format!("{mode:?}")] = json!({"diff":diff,"passed":ok,"counts":counts});
    }
    for (i, phase) in [1., 2., 3.]
        .map(|v| v * std::f32::consts::FRAC_PI_2)
        .into_iter()
        .enumerate()
    {
        let (counts, a) = capture(Mode::Full, phase)?;
        let (_, b) = capture(Mode::NoCull, phase)?;
        let diff = difference(&rgb(&a)?, &rgb(&b)?);
        passed &= counts_ok(counts) && diff[0] == 0;
        report[format!("camera_{}", i + 1)] = json!({"counts":counts,"diff":diff});
    }
    report["passed"] = passed.into();
    println!("3D control {report}");
    std::fs::write(out.join("pixels.json"), serde_json::to_vec_pretty(&report)?)?;
    Ok(report)
}

#[test]
fn oracle_rejects_a_missing_central_marker() -> Result<()> {
    let sphere = [(Vec3::Y, 0.14)];
    assert!(geometry::check_oracle(geometry::camera(0.), &sphere, &[]).is_err());
    geometry::check_oracle(geometry::camera(0.), &sphere, &[0])?;
    assert_eq!(
        difference(&[0, 0, 1, 5, 7, 8], &[0, 0, 0, 0, 7, 8]),
        [2, 1, 5]
    );
    Ok(())
}

#[test]
fn reviewed_reference_has_expected_rgb() -> Result<()> {
    let pixels = rgb(REFERENCE)?;
    assert_eq!(
        blake3::hash(&pixels).to_hex().as_str(),
        "b1186b18ea4705a98a265a0aac447bc0a6e87fb8b8b4627d92835327b1135c13"
    );
    Ok(())
}
