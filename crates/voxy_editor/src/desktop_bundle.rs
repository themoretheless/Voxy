//! Build a portable desktop game from the exact bytes verified by the editor.
//! No executable path or signing command is accepted from a project.
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use voxy_assets::PROJECT_PACKAGE_LIMITS;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) fn player_path() -> std::io::Result<PathBuf> {
    Ok(std::env::current_exe()?
        .with_file_name(format!("voxy_player{}", std::env::consts::EXE_SUFFIX)))
}

pub(super) fn destination(archive: &Path) -> PathBuf {
    archive.with_extension(if cfg!(target_os = "macos") {
        "app"
    } else {
        "portable"
    })
}

fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

// Only the installed editor can contribute files outside the verified VPAK.
// Source builds can run without the extra resources in the distribution.
fn copy_resource(source: &Path, assets: &Path, name: &str) -> Result<bool> {
    const MAXIMUM: u64 = 16 * 1024 * 1024;
    let path = source.join(name);
    let metadata = match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        result => result?,
    };
    if !metadata.is_file() || !(1..=MAXIMUM).contains(&metadata.len()) {
        return Err(format!("invalid editor resource {name}").into());
    }
    let mut contents = Vec::new();
    File::open(path)?
        .take(MAXIMUM + 1)
        .read_to_end(&mut contents)?;
    if u64::try_from(contents.len())? != metadata.len() {
        return Err(format!("editor resource changed during export: {name}").into());
    }
    write_new(&assets.join(name), &contents)?;
    Ok(true)
}

fn copy_licenses(source: &Path, assets: &Path) -> Result<()> {
    for name in [
        "Third party notices.txt",
        "reference-3d-action-LICENSE.md",
        "reference-voxel-destruction-LICENSE.md",
        "reference-interactive-scene-LICENSE.md",
    ] {
        copy_resource(source, assets, name)?;
    }
    Ok(())
}

pub(super) fn fingerprint(path: &Path) -> Result<blake3::Hash> {
    if !path.symlink_metadata()?.is_file() {
        return Err("Expected the current host executable".into());
    }
    let mut hash = blake3::Hasher::new();
    if std::io::copy(&mut File::open(path)?, &mut hash)? == 0 {
        return Err("Empty game host".into());
    }
    Ok(hash.finalize())
}

fn copy_player(source: &Path, folder: &Path, revision: Option<blake3::Hash>) -> Result<PathBuf> {
    let target = folder.join(format!("voxy_player{}", std::env::consts::EXE_SUFFIX));
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)?;
    let expected = input.metadata()?.len();
    if expected == 0 || std::io::copy(&mut input, &mut output)? != expected {
        return Err("incomplete desktop player".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        output.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    output.sync_all()?;
    drop(output);
    if let Some(expected) = revision
        && fingerprint(&target)? != expected
    {
        return Err("Game executable changed. Reopen the current build before exporting.".into());
    }
    Ok(target)
}

#[cfg(target_os = "macos")]
fn finish_app(root: &Path, resources: &Path, name: &str, digest: blake3::Hash) -> Result<()> {
    use std::process::Command;

    let contents = root.join("Contents");
    let icon_entry = if copy_resource(resources, &contents.join("Resources"), "voxy.icns")? {
        "<key>CFBundleIconFile</key><string>voxy.icns</string>"
    } else {
        ""
    };
    let name = name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let version = env!("CARGO_PKG_VERSION");
    let id = &digest.to_hex()[..24];
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.voxy.game.g{id}</string>
<key>CFBundleName</key><string>{name}</string>
<key>CFBundleDisplayName</key><string>{name}</string>
<key>CFBundleExecutable</key><string>voxy_player</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSHighResolutionCapable</key><true/>
{icon_entry}
</dict></plist>
"#
    );
    write_new(&contents.join("Info.plist"), plist.as_bytes())?;
    // Local ad-hoc identity only. Release distribution requires the owner's identity.
    let absolute = root.canonicalize()?;
    for args in [
        &["--force", "--timestamp=none", "--sign", "-"][..],
        &["--verify", "--strict"],
    ] {
        let result = Command::new("/usr/bin/codesign")
            .args(args)
            .arg(&absolute)
            .output()?;
        if !result.status.success() {
            return Err(format!("codesign: {}", String::from_utf8_lossy(&result.stderr)).into());
        }
    }
    Ok(())
}

/// Build a local .app on macOS or a portable folder on other desktop platforms.
/// The player and game are copied together so the project can be moved offline.
/// # Errors
/// Rejects existing destinations, missing players, invalid project archives,
/// failed writes and signatures. Returns the path of the packaged executable.
pub fn bundle_package(archive: &Path, output: &Path) -> Result<PathBuf> {
    bundle_for_editor(archive, output).map(|(binary, _)| binary)
}

/// Derive the picker location from the same verified in-memory package. The
/// build worker does the fingerprinting so opening the dialog needs no reload.
pub(super) fn bundle_for_editor(
    archive: &Path,
    output: &Path,
) -> Result<(PathBuf, Option<PathBuf>)> {
    bundle_with_runtime(
        archive,
        output,
        &player_path()?,
        &crate::editor_component_registry()?,
        None,
    )
}

/// Package the current application with its own component codecs. Its entry
/// point must resolve a neighboring package via [crate::bundled_game_package].
/// # Errors
/// Rejects a different schema, a missing or changed executable and all failures
/// reported by [bundle_package].
pub fn bundle_host_package(
    archive: &Path,
    output: &Path,
    registry: &voxy_scene::ComponentRegistry,
) -> Result<PathBuf> {
    let player = std::env::current_exe()?;
    bundle_with_runtime(
        archive,
        output,
        &player,
        registry,
        Some(fingerprint(&player)?),
    )
    .map(|(path, _)| path)
}

pub(super) fn bundle_with_runtime(
    archive: &Path,
    output: &Path,
    player: &Path,
    registry: &voxy_scene::ComponentRegistry,
    revision: Option<blake3::Hash>,
) -> Result<(PathBuf, Option<PathBuf>)> {
    if !player.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Err(format!(
            "install voxy_player next to the editor at {}",
            player.display()
        )
        .into());
    }
    #[cfg(target_os = "macos")]
    if output.extension().is_none_or(|ext| ext != "app") {
        return Err("macOS game destination must end in .app".into());
    }

    if !archive.metadata()?.is_file() {
        return Err("expected a regular project archive".into());
    }
    let file = File::open(archive)?;
    if !file.metadata()?.is_file() {
        return Err("expected a project archive".into());
    }
    let mut bytes = Vec::new();
    file.take(u64::try_from(PROJECT_PACKAGE_LIMITS.max_document_bytes)? + 1)
        .read_to_end(&mut bytes)?;
    let project = voxy_player::InMemoryPackagedProject::from_vpak_bytes(&bytes, registry)?;
    let name = project.descriptor.name.clone();
    let saves = if revision.is_none() {
        voxy_player::desktop::slots::bundled_slot_root(&project.package).ok()
    } else {
        None
    };
    drop(project);
    if name.chars().any(char::is_control) {
        return Err("invalid game name".into());
    }
    // Claim the destination once. Do not replace a previous build, even if a
    // competing exporter has just claimed the same name.
    fs::create_dir(output)?;
    let result = (|| -> Result<PathBuf> {
        #[cfg(target_os = "macos")]
        let (bin, assets) = {
            let contents = output.join("Contents");
            let bin = contents.join("MacOS");
            let assets = contents.join("Resources");
            fs::create_dir(&contents)?;
            fs::create_dir(&bin)?;
            fs::create_dir(&assets)?;
            (bin, assets)
        };
        #[cfg(not(target_os = "macos"))]
        let (bin, assets) = (output.to_owned(), output.to_owned());
        #[cfg(target_os = "macos")]
        let resources = player.with_file_name("../Resources");
        #[cfg(not(target_os = "macos"))]
        let resources = player
            .parent()
            .ok_or("missing editor directory")?
            .to_owned();
        copy_licenses(&resources, &assets)?;
        let installed = assets.join("game.vpak");
        write_new(&installed, &bytes)?;
        let digest = blake3::hash(&bytes);
        let mut check = blake3::Hasher::new();
        std::io::copy(&mut File::open(installed)?, &mut check)?;
        if digest != check.finalize() {
            return Err("game package changed during copy".into());
        }
        let binary = copy_player(player, &bin, revision)?;
        #[cfg(target_os = "macos")]
        finish_app(output, &resources, &name, digest)?;
        Ok(binary)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(output);
    }
    result.map(|binary| (binary, saves))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_export_rejects_an_empty_or_replaced_rust_executable() -> Result<()> {
        let root = std::env::temp_dir().join(format!("voxy-rust-host-{}", std::process::id()));
        fs::create_dir(&root)?;
        let host = root.join("my-game");
        fs::write(&host, [])?;
        assert!(fingerprint(&host).is_err());
        fs::write(&host, b"game-v1")?;
        let revision = fingerprint(&host)?;
        let bundle = root.join("first");
        fs::create_dir(&bundle)?;
        let copied = copy_player(&host, &bundle, Some(revision))?;
        assert_eq!(fingerprint(&copied)?, revision);
        fs::write(&host, b"game-v2")?;
        assert!(copy_player(&host, &bundle, Some(fingerprint(&host)?)).is_err());
        assert_eq!(fs::read(copied)?, b"game-v1");
        let other = root.join("second");
        fs::create_dir(&other)?;
        let error = copy_player(&host, &other, Some(revision)).unwrap_err();
        assert!(error.to_string().contains("executable changed"));
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn installed_notices_are_optional_bounded_and_never_overwritten() -> Result<()> {
        let root = std::env::temp_dir().join(format!("voxy-notices-{}", std::process::id()));
        fs::create_dir(&root)?;
        let assets = root.join("game");
        fs::create_dir(&assets)?;
        copy_licenses(&root, &assets)?;
        let name = "Third party notices.txt";
        let notice = root.join(name);
        fs::write(root.join("project.voxy"), "private")?;
        fs::write(&notice, "license")?;
        copy_licenses(&root, &assets)?;
        assert!(!assets.join("project.voxy").exists());
        fs::write(&notice, "changed")?;
        assert!(copy_licenses(&root, &assets).is_err());
        assert_eq!(fs::read(assets.join(name))?, b"license");
        fs::remove_file(assets.join(name))?;
        File::create(&notice)?.set_len(16 * 1024 * 1024 + 1)?;
        assert!(copy_licenses(&root, &assets).is_err());
        fs::remove_file(&notice)?;
        fs::create_dir(&notice)?;
        assert!(copy_licenses(&root, &assets).is_err());
        #[cfg(unix)]
        {
            fs::remove_dir(&notice)?;
            std::os::unix::fs::symlink(root.join("project.voxy"), &notice)?;
            assert!(copy_licenses(&root, &assets).is_err());
        }
        assert!(!assets.join(name).exists());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
