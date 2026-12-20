//! Authored Quaternius gait on the Voxy character; in-place animation preview.
use voxy_demos::humanoid_locomotion::LocomotionClip;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let clip = match std::env::args().nth(1).as_deref().unwrap_or("walk") {
        "idle" => LocomotionClip::Idle,
        "walk" => LocomotionClip::Walk,
        "jog" => LocomotionClip::Jog,
        "sprint" => LocomotionClip::Sprint,
        _ => return Err("choose idle, walk, jog or sprint".into()),
    };
    use voxy_demos::female_scene::FemaleScene;
    let mut args = std::env::args().skip(2);
    let scene = if args.next().as_deref() == Some("--physical-hair") {
        if !matches!(clip, LocomotionClip::Walk) {
            return Err("--physical-hair is supported with walk".into());
        }
        let path = args
            .next()
            .ok_or("--physical-hair requires a preset path")?;
        let params = voxy_demos::hair_parameters::HairParameters::from_json(
            &std::fs::read_to_string(path)?,
        )?;
        FemaleScene::walk_with_hair(params)?
    } else {
        FemaleScene::locomotion(clip)?
    };
    voxy_shell::SceneApp::new(false)?
        .with_demo(Box::new(scene))
        .run(winit::event_loop::EventLoop::new()?)
}
