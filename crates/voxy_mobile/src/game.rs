//! Open the signed APK assets in place. No user-selected paths or extraction.
use voxy_native_player::mobile::{MobileGame, PACKAGE_LIMIT};
use winit::{event_loop::EventLoop, platform::android::activity::AndroidApp};

pub(super) fn launch(app: &AndroidApp, event_loop: EventLoop<()>) -> Result<(), String> {
    use winit::platform::android::activity::WindowManagerFlags;
    app.set_window_flags(
        WindowManagerFlags::FULLSCREEN,
        WindowManagerFlags::FORCE_NOT_FULLSCREEN,
    );
    let data = app
        .internal_data_path()
        .ok_or("missing internal files directory")?;
    std::fs::create_dir_all(&data).map_err(|error| error.to_string())?;
    let assets = app.asset_manager();
    let mut package = assets
        .open(c"voxy/game.vpak")
        .ok_or("missing game.vpak in APK")?;
    if !(1..=PACKAGE_LIMIT).contains(&package.length()) {
        return Err("invalid packaged game size".into());
    }
    #[cfg(feature = "game-qa")]
    let load_diagnostic = |path: &std::ffi::CStr| {
        assets
            .open(path)
            .map(|mut input| {
                if input.length() as u64 > voxy_native_player::mobile::REPLAY_LIMIT {
                    return Err("diagnostic data outside byte limit".to_owned());
                }
                voxy_native_player::mobile::Replay::parse(
                    input.buffer().map_err(|e| e.to_string())?,
                )
            })
            .transpose()
    };
    let bytes = package.buffer().map_err(|e| e.to_string())?;
    #[cfg(feature = "game-qa")]
    let game = MobileGame::open_qa(
        bytes,
        &data,
        load_diagnostic(c"voxy/replay.json")?,
        load_diagnostic(c"voxy/watch.json")?,
    )?;
    #[cfg(not(feature = "game-qa"))]
    let game = MobileGame::open(bytes, &data)?;
    drop(package);
    game.run(event_loop)
}
