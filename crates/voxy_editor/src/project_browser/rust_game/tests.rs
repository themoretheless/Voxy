use super::debug::{
    BackendEvent, DebugCommand, DebugState, DebugStop, DebugValue, LaunchSpec, StackFrame,
    StopReason, ThreadInfo, fake::FakeBackend,
};
use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "voxy-rust-project-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn engine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn write_source(root: &Path, rel: &str, content: &str) -> std::io::Result<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)
}

fn template(temp: &Temp, name: &str) -> Result<PathBuf> {
    let root = temp.0.join(name);
    source::create(&engine(), &root)?;
    Ok(root)
}

fn rels(source: &Source) -> Vec<&str> {
    source.files.iter().map(|file| file.rel.as_str()).collect()
}

fn frame(ctx: &egui::Context, game: &mut RustGame, events: Vec<Event>) {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_max(Pos2::ZERO, pos2(976., 650.))),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(raw, |ui| game.draw(ui));
    output.textures_delta.clear();
}

fn click(ctx: &egui::Context, game: &mut RustGame, pos: Pos2) {
    frame(ctx, game, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            ctx,
            game,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

fn key_event(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn create_save_reopen_and_confirm_cargo_are_separate_steps() -> Result<()> {
    let temp = Temp::new();
    let mut studio = RustGame::new(None)?;
    studio.parent = temp.0.clone();
    studio.name = "Игра 1".into();
    studio.engine = Some(engine());
    studio.create()?;
    let root = temp.0.join("Игра 1");
    assert!(studio.build.is_none() && studio.child.is_none());
    let mut second = Source::open(&root.join("Cargo.toml"))?;
    let first = studio.source.as_mut().unwrap();
    assert_eq!(rels(first), ["src/main.rs"]);
    assert_eq!(first.active().rel, "src/main.rs");
    let original = first.revision()?;
    original.check()?;
    first.active_mut().code.push_str("\n// checked\n");
    assert!(studio.request(Action::Build).is_err());
    studio.request_close();
    assert!(matches!(studio.prompt, Some(Action::Close)));
    assert!(!studio.done);
    studio.prompt = None;
    studio.save()?;
    assert_eq!(studio.message, "Saved src/main.rs");
    assert!(original.check().is_err());
    let path = root.join("src/main.rs");
    let saved = fs::read_to_string(&path)?;
    assert!(saved.ends_with("// checked\n"));
    second.active_mut().code.push_str("\n// stale");
    let error = second.save().unwrap_err().to_string();
    assert_eq!(
        error,
        "src/main.rs changed on disk. Copy your changes before reloading."
    );
    assert!(source::create(&engine(), &root).is_err());
    assert_eq!(saved, fs::read_to_string(path)?);
    let reopened = Source::open(&root.join("project.voxy"))?;
    assert_eq!(reopened.active().code, saved);
    studio.request(Action::Build)?;
    assert!(matches!(studio.prompt, Some(Action::Build)));
    assert!(studio.build.is_none() && studio.child.is_none());
    assert!(!root.join("target").exists());
    studio.prompt = None;
    fs::write(root.join("Cargo.lock"), "changed")?;
    let error = studio.request(Action::Build).unwrap_err().to_string();
    assert!(error.contains("Game files changed"), "{error}");
    assert!(studio.build.is_none());
    studio.request_close();
    assert!(studio.finished());
    Ok(())
}

#[test]
fn source_and_project_inputs_are_bounded_before_writing() -> Result<()> {
    let temp = Temp::new();
    let root = temp.0.join("Rust");
    assert!(source::create(&temp.0, &root).is_err());
    assert!(!root.exists());
    let mut source = source::create(&engine(), &root)?;
    let original = source.active().code.clone();
    source.active_mut().code = "x".repeat(source::MAX_SOURCE + 1);
    let error = source.save().unwrap_err().to_string();
    assert!(
        error.contains("src/main.rs") && error.contains("256 KiB"),
        "{error}"
    );
    assert_eq!(Source::open(&root)?.active().code, original);
    fs::write(root.join("src/main.rs"), [0xff, 0])?;
    let error = Source::open(&root).unwrap_err().to_string();
    assert!(
        error.contains("src/main.rs") && error.contains("UTF-8"),
        "{error}"
    );
    fs::write(root.join("src/main.rs"), &source.active().code)?;
    let error = Source::open(&root).unwrap_err().to_string();
    assert!(
        error.contains("src/main.rs") && error.contains("256 KiB"),
        "{error}"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn source_rejects_links_and_escapes_cargo_dependency_paths() -> Result<()> {
    use std::os::unix::fs::symlink;
    let temp = Temp::new();
    let sdk = temp.0.join("SDK \"a b\"");
    fs::create_dir(&sdk)?;
    for name in ["crates", "vendor"] {
        symlink(engine().join(name), sdk.join(name))?;
    }
    let manifest = source::cargo_manifest(&sdk)?;
    assert_eq!(manifest.matches("SDK \\\"a b\\\"").count(), 4);
    let root = temp.0.join("Rust");
    let mut source = source::create(&engine(), &root)?;
    let outside = temp.0.join("outside.rs");
    fs::rename(root.join("src/main.rs"), &outside)?;
    let bytes = fs::read(&outside)?;
    symlink(&outside, root.join("src/main.rs"))?;
    source.active_mut().code.push_str("// must not pass");
    assert!(source.save().is_err());
    assert!(Source::open(&root).is_err());
    assert_eq!(fs::read(&outside)?, bytes);
    fs::rename(root.join("src"), root.join("elsewhere"))?;
    symlink(root.join("elsewhere"), root.join("src"))?;
    assert!(Source::open(&root).is_err());

    let other = temp.0.join("Extra link");
    source::create(&engine(), &other)?;
    write_source(&other, "src/helper.rs", "pub fn helper() {}\n")?;
    let outside_helper = temp.0.join("helper-outside.rs");
    fs::write(&outside_helper, "pub fn escaped() {}\n")?;
    fs::remove_file(other.join("src/helper.rs"))?;
    symlink(&outside_helper, other.join("src/helper.rs"))?;
    let error = Source::open(&other).unwrap_err().to_string();
    assert!(
        error.contains("Symlinks") && error.contains("src/helper.rs"),
        "{error}"
    );

    let linked_dir = temp.0.join("Linked dir");
    source::create(&engine(), &linked_dir)?;
    let outside_dir = temp.0.join("outside-dir");
    fs::create_dir(&outside_dir)?;
    fs::write(outside_dir.join("mod.rs"), "pub fn nope() {}\n")?;
    symlink(&outside_dir, linked_dir.join("src/extra"))?;
    let error = Source::open(&linked_dir).unwrap_err().to_string();
    assert!(
        error.contains("Symlinks") && error.contains("src/extra"),
        "{error}"
    );

    let temp_link = temp.0.join("Temp link");
    source::create(&engine(), &temp_link)?;
    symlink(
        &outside_helper,
        temp_link.join("src/.voxy-authoring-9-9.tmp"),
    )?;
    let error = Source::open(&temp_link).unwrap_err().to_string();
    assert!(
        error.contains("Symlinks") && error.contains(".voxy-authoring-9-9.tmp"),
        "{error}"
    );
    Ok(())
}

#[test]
fn source_rejects_oversized_files_and_total_volume() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Oversize")?;
    let original_main = fs::read(root.join("src/main.rs"))?;
    fs::write(root.join("src/main.rs"), "x".repeat(source::MAX_SOURCE + 1))?;
    let error = Source::open(&root).unwrap_err().to_string();
    assert!(
        error.contains("src/main.rs") && error.contains("256 KiB"),
        "{error}"
    );
    fs::write(root.join("src/main.rs"), &original_main)?;
    write_source(&root, "src/big.rs", &"y".repeat(source::MAX_SOURCE + 1))?;
    let error = Source::open(&root).unwrap_err().to_string();
    assert!(
        error.contains("src/big.rs") && error.contains("256 KiB"),
        "{error}"
    );
    fs::remove_file(root.join("src/big.rs"))?;
    assert!(Source::open(&root).is_ok());

    // Exactly 1 MiB across four maximum-sized files is accepted; one byte more is not.
    let limit = template(&temp, "Total")?;
    fs::write(limit.join("src/main.rs"), "a".repeat(source::MAX_SOURCE))?;
    for name in ["a", "b", "c"] {
        write_source(
            &limit,
            &format!("src/{name}.rs"),
            &"b".repeat(source::MAX_SOURCE),
        )?;
    }
    assert_eq!(Source::open(&limit)?.files.len(), 4);
    write_source(&limit, "src/extra.rs", "x")?;
    let error = Source::open(&limit).unwrap_err().to_string();
    assert!(error.contains("1 MiB total"), "{error}");
    Ok(())
}

#[test]
fn source_rejects_more_than_the_file_count_limit() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Count")?;
    for index in 0..(source::MAX_FILES - 1) {
        write_source(&root, &format!("src/m{index:02}.rs"), "pub fn m() {}\n")?;
    }
    let source = Source::open(&root)?;
    assert_eq!(source.files.len(), source::MAX_FILES);
    assert_eq!(source.files[0].rel, "src/main.rs");
    write_source(&root, "src/overflow.rs", "pub fn overflow() {}\n")?;
    let error = Source::open(&root).unwrap_err().to_string();
    let limit = format!("{} file", source::MAX_FILES);
    assert!(error.contains(limit.as_str()), "{error}");
    Ok(())
}

#[test]
fn source_rejects_nesting_beyond_the_depth_limit() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Depth")?;
    let deepest = "a/b/c/d/e/f/g/h";
    write_source(&root, &format!("src/{deepest}/ok.rs"), "pub fn ok() {}\n")?;
    assert_eq!(Source::open(&root)?.files.len(), 2);
    write_source(
        &root,
        &format!("src/{deepest}/i/deep.rs"),
        "pub fn deep() {}\n",
    )?;
    let error = Source::open(&root).unwrap_err().to_string();
    let depth = source::MAX_DEPTH.to_string();
    assert!(
        error.contains("depth limit") && error.contains(depth.as_str()),
        "{error}"
    );
    Ok(())
}

#[test]
fn source_rejects_non_utf8_non_rs_and_non_regular_entries() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Kinds")?;
    fs::write(root.join("src/bad.rs"), [0xff, 0xfe])?;
    let error = Source::open(&root).unwrap_err().to_string();
    assert!(
        error.contains("src/bad.rs") && error.contains("UTF-8"),
        "{error}"
    );
    fs::remove_file(root.join("src/bad.rs"))?;
    write_source(&root, "src/notes.txt", "notes\n")?;
    let error = Source::open(&root).unwrap_err().to_string();
    assert!(
        error.contains("src/notes.txt") && error.contains("Only .rs"),
        "{error}"
    );
    fs::remove_file(root.join("src/notes.txt"))?;
    #[cfg(unix)]
    {
        let path = root.join("src/pipe");
        let status = std::process::Command::new("mkfifo").arg(&path).status()?;
        assert!(status.success());
        let error = Source::open(&root).unwrap_err().to_string();
        assert!(
            error.contains("src/pipe") && error.contains("regular"),
            "{error}"
        );
        fs::remove_file(&path)?;
    }
    #[cfg(unix)]
    {
        let path = root.join("src/.voxy-authoring-1-2.tmp");
        let status = std::process::Command::new("mkfifo").arg(&path).status()?;
        assert!(status.success());
        let error = Source::open(&root).unwrap_err().to_string();
        assert!(
            error.contains(".voxy-authoring-1-2.tmp") && error.contains("regular"),
            "{error}"
        );
        fs::remove_file(&path)?;
    }
    let cache_root = template(&temp, "Cache")?;
    write_source(&cache_root, "src/.voxy-cache/authoring-abc.lock", "")?;
    assert_eq!(Source::open(&cache_root)?.files.len(), 1);
    write_source(
        &cache_root,
        "src/.voxy-cache/hidden.rs",
        "pub fn hidden() {}\n",
    )?;
    let error = Source::open(&cache_root).unwrap_err().to_string();
    assert!(error.contains("editor cache"), "{error}");
    Ok(())
}

#[test]
fn source_ignores_strict_atomic_temp_leftovers() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    write_source(&root, "src/.voxy-authoring-123-0.tmp", "crash leftover")?;
    write_source(
        &root,
        "src/sub/.voxy-authoring-456-12.tmp",
        "crash leftover",
    )?;
    let source = Source::open(&root)?;
    assert_eq!(rels(&source), ["src/main.rs", "src/a.rs"]);
    let revision = source.revision()?;
    revision.check()?;
    // Leftover temp content is not part of the source revision.
    write_source(&root, "src/.voxy-authoring-123-0.tmp", "still a leftover")?;
    revision.check()?;
    // Only the exact numeric atomic-save temp pattern is ignored.
    for name in [
        "src/.voxy-authoring-abc-0.tmp",
        "src/.voxy-authoring-1-2.txt",
        "src/.voxy-authoring--.tmp",
        "src/.voxy-authoring-1-2.tmp.bak",
    ] {
        write_source(&root, name, "not a temp")?;
        let error = Source::open(&root).unwrap_err().to_string();
        assert!(error.contains("Only .rs"), "{name}: {error}");
        fs::remove_file(root.join(name))?;
    }
    assert!(Source::open(&root).is_ok());
    Ok(())
}

#[test]
fn relative_source_paths_reject_traversal_and_absolute_targets() {
    assert_eq!(
        source::relative_path("src/main.rs").unwrap(),
        PathBuf::from("src/main.rs")
    );
    assert_eq!(
        source::relative_path("src/player/mod.rs").unwrap(),
        PathBuf::from("src/player/mod.rs")
    );
    for rel in [
        "",
        "main.rs",
        "/src/main.rs",
        "src/../main.rs",
        "src/./main.rs",
        "src\\main.rs",
        "C:/src/main.rs",
        "other/main.rs",
        "src/main.txt",
        "src/main.RS",
        "src/",
        "src/.voxy-cache/main.rs",
        "src//main.rs",
    ] {
        assert!(source::relative_path(rel).is_err(), "{rel:?} accepted");
    }
}

#[test]
fn template_create_stays_compatible_with_the_multifile_editor() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let source = Source::open(&root)?;
    assert_eq!(rels(&source), ["src/main.rs"]);
    assert_eq!(source.active().rel, "src/main.rs");
    assert_eq!(
        source.active().code,
        fs::read_to_string(root.join("src/main.rs"))?
    );
    assert!(!source.dirty());
    source.revision()?.check()?;
    Ok(())
}

#[test]
fn source_requires_main_rs() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    fs::remove_file(root.join("src/main.rs"))?;
    let error = Source::open(&root).unwrap_err().to_string();
    assert!(error.contains("src/main.rs"), "{error}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn source_names_must_be_valid_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::OsStr::from_bytes(b"bad\xff.rs");
    let error = source::name_text(name, Path::new("/tmp"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("UTF-8"), "{error}");
}

#[test]
fn multifile_open_lists_files_switches_and_preserves_unsaved_buffers() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/enemy.rs", "pub struct Enemy;\n")?;
    write_source(&root, "src/lib.rs", "pub fn helper() -> u32 { 1 }\n")?;
    write_source(&root, "src/player/mod.rs", "pub mod state;\n")?;
    write_source(&root, "src/player/state.rs", "pub struct State;\n")?;
    let mut source = Source::open(&root)?;
    assert_eq!(
        rels(&source),
        [
            "src/main.rs",
            "src/enemy.rs",
            "src/lib.rs",
            "src/player/mod.rs",
            "src/player/state.rs"
        ]
    );
    assert_eq!(source.active_index(), 0);
    assert_eq!(source.active().rel, "src/main.rs");
    assert!(!source.dirty());
    assert_eq!(source.dirty_count(), 0);
    assert!(source.dirty_rels().is_empty());

    source.active_mut().code.push_str("\n// main draft\n");
    assert_eq!(source.dirty_rels(), ["src/main.rs"]);
    assert!(source.revision().is_err());

    assert!(source.select(2));
    assert_eq!(source.active().rel, "src/lib.rs");
    source.active_mut().code.push_str("\n// lib draft\n");
    assert_eq!(source.dirty_count(), 2);
    assert_eq!(source.dirty_rels(), ["src/main.rs", "src/lib.rs"]);

    assert!(source.select(0));
    assert!(source.active().code.ends_with("// main draft\n"));
    assert!(source.select(2));
    assert!(source.active().code.ends_with("// lib draft\n"));
    assert!(!source.select(99));
    assert_eq!(source.active().rel, "src/lib.rs");

    assert!(source.step(true));
    assert_eq!(source.active().rel, "src/player/mod.rs");
    assert!(source.step(false));
    assert_eq!(source.active().rel, "src/lib.rs");
    assert!(source.select(4));
    assert!(source.step(true));
    assert_eq!(source.active().rel, "src/main.rs");
    assert!(source.step(false));
    assert_eq!(source.active().rel, "src/player/state.rs");

    // Saving is per-file: only the active buffer is written.
    assert!(source.select(2));
    assert_eq!(source.save()?, "src/lib.rs");
    assert_eq!(source.dirty_rels(), ["src/main.rs"]);
    assert!(fs::read_to_string(root.join("src/lib.rs"))?.ends_with("// lib draft\n"));
    assert!(!fs::read_to_string(root.join("src/main.rs"))?.contains("// main draft"));

    // Nested source files are saved below their own directory and its lock
    // cache is ignored when the project is reopened.
    assert!(source.select(3));
    assert_eq!(source.active().rel, "src/player/mod.rs");
    source.active_mut().code.push_str("// mod draft\n");
    assert_eq!(source.save()?, "src/player/mod.rs");
    assert_eq!(source.dirty_rels(), ["src/main.rs"]);

    assert!(source.select(0));
    assert_eq!(source.save()?, "src/main.rs");
    assert!(!source.dirty());
    assert!(fs::read_to_string(root.join("src/main.rs"))?.ends_with("// main draft\n"));
    source.revision()?.check()?;

    let reopened = Source::open(&root)?;
    assert_eq!(rels(&reopened), rels(&source));
    assert_eq!(reopened.active().rel, "src/main.rs");
    assert!(reopened.active().code.ends_with("// main draft\n"));
    assert!(reopened.files[2].code.ends_with("// lib draft\n"));
    assert!(reopened.files[3].code.ends_with("// mod draft\n"));
    assert!(!reopened.dirty());
    Ok(())
}

#[test]
fn multifile_revision_detects_modified_added_and_removed_sources() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() -> u32 { 7 }\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let revision = game.source.as_ref().unwrap().revision()?;
    revision.check()?;

    // Modified non-main source.
    write_source(&root, "src/helper.rs", "pub fn helper() -> u32 { 8 }\n")?;
    let error = revision.check().unwrap_err().to_string();
    assert!(error.contains("Game files changed"), "{error}");
    let error = game.request(Action::Build).unwrap_err().to_string();
    assert!(error.contains("Game files changed"), "{error}");
    assert!(game.build.is_none() && game.prompt.is_none());
    write_source(&root, "src/helper.rs", "pub fn helper() -> u32 { 7 }\n")?;
    revision.check()?;

    // Added source file.
    write_source(&root, "src/added.rs", "pub fn added() {}\n")?;
    assert!(revision.check().is_err());
    assert!(game.request(Action::Build).is_err());
    fs::remove_file(root.join("src/added.rs"))?;
    revision.check()?;

    // Modified main source.
    let main = fs::read_to_string(root.join("src/main.rs"))?;
    write_source(&root, "src/main.rs", &format!("{main}\n// changed\n"))?;
    assert!(revision.check().is_err());
    assert!(game.request(Action::Build).is_err());
    write_source(&root, "src/main.rs", &main)?;
    revision.check()?;

    // Removed existing source and removed required main.
    fs::remove_file(root.join("src/helper.rs"))?;
    assert!(revision.check().is_err());
    assert!(game.request(Action::Build).is_err());
    write_source(&root, "src/helper.rs", "pub fn helper() -> u32 { 7 }\n")?;
    revision.check()?;
    fs::remove_file(root.join("src/main.rs"))?;
    assert!(revision.check().is_err());
    assert!(game.request(Action::Build).is_err());
    write_source(&root, "src/main.rs", &main)?;
    revision.check()?;

    // A dirty non-active buffer blocks building too.
    game.source.as_mut().unwrap().select(1);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// draft\n");
    let error = game.request(Action::Build).unwrap_err().to_string();
    assert!(
        error.contains("Save your changes before building."),
        "{error}"
    );
    assert!(game.build.is_none());
    game.source.as_mut().unwrap().active_mut().code =
        fs::read_to_string(root.join("src/helper.rs"))?;
    assert!(!game.dirty());
    game.request(Action::Build)?;
    assert!(matches!(game.prompt, Some(Action::Build)));
    Ok(())
}

#[test]
fn multifile_save_names_the_active_path_and_detects_disk_conflicts() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    game.source.as_mut().unwrap().select(1);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// helper saving\n");
    game.save()?;
    assert_eq!(game.message, "Saved src/helper.rs");
    assert_eq!(
        fs::read_to_string(root.join("src/helper.rs"))?,
        "pub fn helper() {}\n// helper saving\n"
    );
    assert!(!game.dirty());

    let mut fresh = RustGame::new(Some(&root))?;
    fresh.source.as_mut().unwrap().select(1);
    fresh
        .source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// local draft\n");
    write_source(&root, "src/helper.rs", "// external edit\n")?;
    let error = fresh.save().unwrap_err().to_string();
    assert_eq!(
        error,
        "src/helper.rs changed on disk. Copy your changes before reloading."
    );
    assert_eq!(
        fs::read_to_string(root.join("src/helper.rs"))?,
        "// external edit\n"
    );
    assert_eq!(
        fresh.source.as_ref().unwrap().active().code,
        "pub fn helper() {}\n// helper saving\n// local draft\n"
    );
    assert!(fresh.dirty());
    fresh.apply(Action::Reload)?;
    assert_eq!(fresh.message, "Reloaded 2 source files");
    assert!(!fresh.dirty());
    assert_eq!(fresh.source.as_ref().unwrap().active().rel, "src/main.rs");
    assert_eq!(
        fresh.source.as_ref().unwrap().files[1].code,
        "// external edit\n"
    );
    Ok(())
}

#[test]
fn multifile_save_enforces_per_file_and_total_limits() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    let mut source = Source::open(&root)?;
    source.select(1);
    source.active_mut().code = "x".repeat(source::MAX_SOURCE + 1);
    let error = source.save().unwrap_err().to_string();
    assert!(
        error.contains("src/helper.rs") && error.contains("256 KiB"),
        "{error}"
    );
    assert_eq!(
        fs::read_to_string(root.join("src/helper.rs"))?,
        "pub fn helper() {}\n"
    );
    assert_eq!(source.dirty_rels(), ["src/helper.rs"]);

    let total_root = template(&temp, "TotalSave")?;
    let chunk = "z".repeat(160 * 1024);
    for index in 0..6 {
        write_source(&total_root, &format!("src/part{index}.rs"), &chunk)?;
    }
    let mut total = Source::open(&total_root)?;
    assert_eq!(total.files.len(), 7);
    total.select(1);
    assert_eq!(total.active().rel, "src/part0.rs");
    total.active_mut().code.push_str(&"y".repeat(70 * 1024));
    assert!(total.active().code.len() <= source::MAX_SOURCE);
    let error = total.save().unwrap_err().to_string();
    assert!(error.contains("1 MiB total"), "{error}");
    assert!(total.dirty());
    assert!(!fs::read_to_string(total_root.join("src/part0.rs"))?.contains('y'));
    let error = total.save_all().unwrap_err().to_string();
    assert!(error.contains("1 MiB total"), "{error}");
    Ok(())
}

#[test]
fn save_all_preflights_every_conflict_before_writing() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    write_source(&root, "src/b.rs", "pub fn b() {}\n")?;
    let mut source = Source::open(&root)?;
    assert!(source.select(1));
    source.active_mut().code.push_str("// a draft\n");
    assert!(source.select(2));
    source.active_mut().code.push_str("// b draft\n");
    assert_eq!(source.dirty_rels(), ["src/a.rs", "src/b.rs"]);

    // The later dirty file changes on disk after it was opened.
    write_source(&root, "src/b.rs", "// external b\n")?;
    let error = source.save_all().unwrap_err().to_string();
    assert_eq!(
        error,
        "src/b.rs changed on disk. Copy your changes before reloading."
    );
    // Nothing was written: the earlier dirty file is untouched on disk.
    assert_eq!(
        fs::read_to_string(root.join("src/a.rs"))?,
        "pub fn a() {}\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("src/b.rs"))?,
        "// external b\n"
    );
    // The conflict preflight did not even create an editor cache directory.
    assert!(!root.join("src/.voxy-cache").exists());
    // Both unsaved buffers are retained and remain dirty.
    assert_eq!(source.files[1].code, "pub fn a() {}\n// a draft\n");
    assert_eq!(source.files[2].code, "pub fn b() {}\n// b draft\n");
    assert_eq!(source.dirty_rels(), ["src/a.rs", "src/b.rs"]);

    // Resolve the conflict by restoring the saved baseline, then save all.
    write_source(&root, "src/b.rs", "pub fn b() {}\n")?;
    assert_eq!(source.save_all()?, ["src/a.rs", "src/b.rs"]);
    assert!(!source.dirty());
    assert_eq!(
        fs::read_to_string(root.join("src/a.rs"))?,
        "pub fn a() {}\n// a draft\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("src/b.rs"))?,
        "pub fn b() {}\n// b draft\n"
    );
    source.revision()?.check()?;
    Ok(())
}

#[test]
fn unsaved_prompts_consider_every_dirty_buffer() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    assert_eq!(game.unsaved_heading(), "Save changes?");
    game.source.as_mut().unwrap().select(1);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// helper only\n");
    assert_eq!(game.unsaved_heading(), "Save changes to src/helper.rs?");
    game.request(Action::Projects)?;
    assert!(matches!(game.prompt, Some(Action::Projects)));
    assert!(!game.back);
    game.prompt = None;

    game.source.as_mut().unwrap().select(0);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// main draft\n");
    assert_eq!(game.unsaved_heading(), "Save changes to 2 source files?");
    game.request(Action::New)?;
    assert!(matches!(game.prompt, Some(Action::New)));
    assert!(game.source.is_some());
    game.prompt = None;
    game.request(Action::Close)?;
    assert!(matches!(game.prompt, Some(Action::Close)));
    assert!(!game.done);
    assert!(!game.finished());
    game.prompt = None;
    let error = game.request(Action::Build).unwrap_err().to_string();
    assert!(
        error.contains("Save your changes before building."),
        "{error}"
    );
    assert!(game.build.is_none());

    game.save_all()?;
    assert_eq!(game.message, "Saved 2 source files");
    assert!(!game.dirty());
    assert!(fs::read_to_string(root.join("src/main.rs"))?.ends_with("// main draft\n"));
    assert!(fs::read_to_string(root.join("src/helper.rs"))?.ends_with("// helper only\n"));

    // "Save and continue" for a page switch saves every dirty buffer.
    game.source.as_mut().unwrap().select(1);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// again\n");
    game.request(Action::Projects)?;
    assert!(matches!(game.prompt, Some(Action::Projects)));
    game.prompt = None;
    game.save_all()?;
    game.apply(Action::Projects)?;
    assert!(game.back);
    assert!(!game.dirty());
    assert!(fs::read_to_string(root.join("src/helper.rs"))?.ends_with("// again\n"));

    // "Save and continue" for close saves the remaining dirty buffer and closes.
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// closing\n");
    game.request_close();
    assert!(matches!(game.prompt, Some(Action::Close)));
    game.prompt = None;
    game.save_all()?;
    assert_eq!(game.message, "Saved src/helper.rs");
    game.apply(Action::Close)?;
    assert!(game.done);
    assert!(game.finished());
    assert!(!game.dirty());
    assert!(fs::read_to_string(root.join("src/helper.rs"))?.ends_with("// closing\n"));
    Ok(())
}

#[test]
fn multifile_reload_prompt_and_discard_restores_all_buffers() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let original_main = game.source.as_ref().unwrap().files[0].code.clone();
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// main draft\n");
    game.source.as_mut().unwrap().select(1);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// helper draft\n");
    game.request(Action::Reload)?;
    assert!(matches!(game.prompt, Some(Action::Reload)));
    assert!(game.dirty());
    game.prompt = None;
    game.apply(Action::Reload)?;
    assert_eq!(game.message, "Reloaded 2 source files");
    assert!(!game.dirty());
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    assert_eq!(game.source.as_ref().unwrap().files[0].code, original_main);
    assert_eq!(
        game.source.as_ref().unwrap().files[1].code,
        "pub fn helper() {}\n"
    );

    let single_root = template(&temp, "Single")?;
    let mut single = RustGame::new(Some(&single_root))?;
    single
        .source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// draft\n");
    single.request(Action::Reload)?;
    assert!(matches!(single.prompt, Some(Action::Reload)));
    single.prompt = None;
    single.apply(Action::Reload)?;
    assert_eq!(single.message, "Reloaded src/main.rs");
    assert!(!single.dirty());
    Ok(())
}

#[test]
fn replacing_the_project_with_invalid_input_preserves_the_draft() -> Result<()> {
    let temp = Temp::new();
    let root = temp.0.join("Rust");
    source::create(&engine(), &root)?;
    let mut studio = RustGame::new(Some(&root))?;
    studio
        .source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// draft");
    studio.request(Action::Reload)?;
    assert!(matches!(studio.prompt, Some(Action::Reload)));
    fs::remove_file(root.join("project.voxy"))?;
    assert!(studio.apply(Action::Reload).is_err());
    assert!(
        studio
            .source
            .as_ref()
            .unwrap()
            .active()
            .code
            .ends_with("// draft")
    );
    Ok(())
}

#[test]
fn save_includes_text_from_the_same_input_frame() -> Result<()> {
    let temp = Temp::new();
    let root = temp.0.join("Rust");
    let original = source::create(&engine(), &root)?.active().code.clone();
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    click(&ctx, &mut game, pos2(105., 130.));
    frame(
        &ctx,
        &mut game,
        vec![
            Event::Text("same-input-frame".into()),
            key_event(Key::S, Modifiers::COMMAND),
        ],
    );
    let edited = &game.source.as_ref().unwrap().active().code;
    assert_eq!(edited.len(), original.len() + "same-input-frame".len());
    assert!(edited.contains("same-input-frame"));
    assert_eq!(
        fs::read_to_string(root.join("src/main.rs"))?.len(),
        edited.len()
    );
    assert_eq!(game.message, "Saved src/main.rs");
    assert!(!game.dirty());
    Ok(())
}

#[test]
fn multifile_view_clicks_switch_edits_and_saves() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);

    // Row 1 in the file list is `src/helper.rs`.
    click(&ctx, &mut game, pos2(120., 108.));
    let active = &game.source.as_ref().unwrap().active();
    assert_eq!(active.rel, "src/helper.rs");
    frame(
        &ctx,
        &mut game,
        vec![Event::Text("// helper edit\n".into())],
    );
    assert!(
        game.source
            .as_ref()
            .unwrap()
            .active()
            .code
            .ends_with("// helper edit\n")
    );
    assert_eq!(
        game.source.as_ref().unwrap().dirty_rels(),
        ["src/helper.rs"]
    );
    assert_eq!(
        fs::read_to_string(root.join("src/helper.rs"))?,
        "pub fn helper() {}\n"
    );

    frame(&ctx, &mut game, vec![key_event(Key::S, Modifiers::COMMAND)]);
    assert_eq!(game.message, "Saved src/helper.rs");
    assert!(!game.dirty());
    assert_eq!(
        fs::read_to_string(root.join("src/helper.rs"))?,
        "pub fn helper() {}\n// helper edit\n"
    );

    // Row 0 returns to `src/main.rs`; text and save in one frame belong to it.
    click(&ctx, &mut game, pos2(120., 82.));
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    frame(
        &ctx,
        &mut game,
        vec![
            Event::Text("// main edit\n".into()),
            key_event(Key::S, Modifiers::COMMAND),
        ],
    );
    assert!(fs::read_to_string(root.join("src/main.rs"))?.ends_with("// main edit\n"));
    assert_eq!(game.message, "Saved src/main.rs");
    assert!(!game.dirty());
    Ok(())
}

#[test]
fn multifile_keyboard_switch_preserves_and_saves_buffers() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    click(&ctx, &mut game, pos2(120., 150.));
    frame(&ctx, &mut game, vec![Event::Text("// main".into())]);
    assert!(
        game.source
            .as_ref()
            .unwrap()
            .active()
            .code
            .contains("// main")
    );

    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::ArrowDown, Modifiers::ALT)],
    );
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/helper.rs");
    assert!(
        game.source.as_ref().unwrap().files[0]
            .code
            .contains("// main")
    );
    frame(&ctx, &mut game, vec![Event::Text("// helper".into())]);
    assert!(
        game.source
            .as_ref()
            .unwrap()
            .active()
            .code
            .contains("// helper")
    );
    assert_eq!(
        game.source.as_ref().unwrap().dirty_rels(),
        ["src/main.rs", "src/helper.rs"]
    );

    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::ArrowUp, Modifiers::ALT)],
    );
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    assert!(
        game.source
            .as_ref()
            .unwrap()
            .active()
            .code
            .contains("// main")
    );
    frame(&ctx, &mut game, vec![key_event(Key::S, Modifiers::COMMAND)]);
    assert_eq!(game.message, "Saved src/main.rs");
    assert!(fs::read_to_string(root.join("src/main.rs"))?.contains("// main"));
    assert_eq!(
        fs::read_to_string(root.join("src/helper.rs"))?,
        "pub fn helper() {}\n"
    );
    assert_eq!(
        game.source.as_ref().unwrap().dirty_rels(),
        ["src/helper.rs"]
    );
    Ok(())
}

#[test]
fn multifile_keyboard_switch_scrolls_active_row_into_view() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    for index in 0..5 {
        write_source(
            &root,
            &format!("src/mod{index}.rs"),
            &format!("pub fn m{index}() {{}}\n"),
        )?;
    }
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    let list = view::file_list_area(976., 6);
    let row = |ctx: &egui::Context, game: &RustGame, index: usize| {
        ctx.read_response(view::file_row_id(game.editor_id, index))
            .map(|response| response.rect)
    };
    let visible = |rect: Rect| rect.min.y >= list.top() - 0.5 && rect.max.y <= list.bottom() + 0.5;
    let hidden = row(&ctx, &game, 4).ok_or("missing off-screen row response")?;
    assert!(
        !visible(hidden),
        "row 4 should start below the bounded list: {hidden:?}"
    );

    // Four Alt+Down presses move from src/main.rs (row 0) to src/mod3.rs (row 4).
    for _ in 0..4 {
        frame(
            &ctx,
            &mut game,
            vec![key_event(Key::ArrowDown, Modifiers::ALT)],
        );
    }
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/mod3.rs");
    for _ in 0..40 {
        frame(&ctx, &mut game, vec![]);
    }
    let scrolled = row(&ctx, &game, 4).ok_or("missing scrolled row response")?;
    assert!(
        visible(scrolled),
        "row 4 was not scrolled into view: {scrolled:?} in {list:?}"
    );

    // The next keyboard switch moves to row 5 and keeps it visible.
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::ArrowDown, Modifiers::ALT)],
    );
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/mod4.rs");
    for _ in 0..40 {
        frame(&ctx, &mut game, vec![]);
    }
    let scrolled = row(&ctx, &game, 5).ok_or("missing next row response")?;
    assert!(
        visible(scrolled),
        "row 5 was not scrolled into view: {scrolled:?} in {list:?}"
    );

    // Wrapping around to the first row scrolls the list back to the top.
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::ArrowDown, Modifiers::ALT)],
    );
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    for _ in 0..40 {
        frame(&ctx, &mut game, vec![]);
    }
    let scrolled = row(&ctx, &game, 0).ok_or("missing wrapped row response")?;
    assert!(
        visible(scrolled),
        "row 0 was not scrolled into view: {scrolled:?} in {list:?}"
    );
    Ok(())
}

#[test]
fn multifile_view_manual_scroll_is_not_snapped_back_to_the_active_row() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    for index in 0..5 {
        write_source(
            &root,
            &format!("src/mod{index}.rs"),
            &format!("pub fn m{index}() {{}}\n"),
        )?;
    }
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    let list = view::file_list_area(976., 6);
    let row = |ctx: &egui::Context, game: &RustGame, index: usize| {
        ctx.read_response(view::file_row_id(game.editor_id, index))
            .map(|response| response.rect)
    };
    let visible = |rect: Rect| rect.min.y >= list.top() - 0.5 && rect.max.y <= list.bottom() + 0.5;
    // Scroll the file list with the wheel while `src/main.rs` stays active.
    frame(&ctx, &mut game, vec![Event::PointerMoved(pos2(120., 120.))]);
    frame(
        &ctx,
        &mut game,
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -200.),
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        }],
    );
    for _ in 0..30 {
        frame(&ctx, &mut game, vec![]);
    }
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    let last = row(&ctx, &game, 5).ok_or("missing last row response")?;
    assert!(
        visible(last),
        "manual wheel scroll should reveal lower rows: {last:?} in {list:?}"
    );
    let first = row(&ctx, &game, 0).ok_or("missing first row response")?;
    assert!(
        !visible(first),
        "active first row must not snap the manual scroll back: {first:?} in {list:?}"
    );
    Ok(())
}

#[test]
fn source_create_file_validates_paths_and_template() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut source = Source::open(&root)?;
    for input in [
        "",
        "   ",
        "/abs.rs",
        "../escape.rs",
        "player/../../escape.rs",
        "notes.txt",
        "player\\mod.rs",
        "C:/evil.rs",
        "player//mod.rs",
        "player/.voxy-cache/x.rs",
        "player/./mod.rs",
        "src/",
        "src/../escape.rs",
        "src/notes.txt",
        "game.rs\u{7}",
    ] {
        assert!(source.create_file(input).is_err(), "{input:?} accepted");
    }
    assert_eq!(source.files.len(), 1);
    assert!(!root.join("src/escape.rs").exists());

    let index = source.create_file("game.rs")?;
    assert_eq!(index, 1);
    assert_eq!(source.active_index(), 1);
    assert_eq!(source.active().rel, "src/game.rs");
    assert!(!source.dirty());
    assert_eq!(
        fs::read_to_string(root.join("src/game.rs"))?,
        "// game module for the Rust game.\n"
    );

    assert_eq!(source.create_file("player/mod.rs")?, 2);
    assert_eq!(source.active().rel, "src/player/mod.rs");
    assert_eq!(
        fs::read_to_string(root.join("src/player/mod.rs"))?,
        "// player module for the Rust game.\n"
    );
    assert_eq!(source.create_file("src/helpers/math.rs")?, 2);
    assert_eq!(source.active().rel, "src/helpers/math.rs");
    assert_eq!(
        fs::read_to_string(root.join("src/helpers/math.rs"))?,
        "// math module for the Rust game.\n"
    );
    assert_eq!(
        rels(&source),
        [
            "src/main.rs",
            "src/game.rs",
            "src/helpers/math.rs",
            "src/player/mod.rs"
        ]
    );

    let error = source.create_file("game.rs").unwrap_err().to_string();
    assert!(
        error.contains("src/game.rs") && error.contains("already exists"),
        "{error}"
    );
    assert!(source.create_file("main.rs").is_err());
    write_source(&root, "src/external.rs", "pub fn external() {}\n")?;
    let error = source.create_file("external.rs").unwrap_err().to_string();
    assert!(error.contains("already exists"), "{error}");
    fs::remove_file(root.join("src/external.rs"))?;
    fs::create_dir(root.join("src/dir.rs"))?;
    assert!(source.create_file("dir.rs").is_err());
    source.revision()?.check()?;
    Ok(())
}

#[test]
fn source_create_file_enforces_depth_count_and_total_limits() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Depth")?;
    let mut depth = Source::open(&root)?;
    let error = depth
        .create_file("a/b/c/d/e/f/g/h/i/deep.rs")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("depth limit") && error.contains(&source::MAX_DEPTH.to_string()),
        "{error}"
    );
    assert!(!root.join("src/a").exists());
    let nested = depth.create_file("a/b/c/d/e/f/g/h/ok.rs")?;
    assert!(nested > 0);
    assert_eq!(depth.active().rel, "src/a/b/c/d/e/f/g/h/ok.rs");
    assert!(root.join("src/a/b/c/d/e/f/g/h/ok.rs").is_file());

    let count_root = template(&temp, "Count")?;
    for index in 0..(source::MAX_FILES - 1) {
        write_source(
            &count_root,
            &format!("src/m{index:02}.rs"),
            "pub fn m() {}\n",
        )?;
    }
    let mut full = Source::open(&count_root)?;
    assert_eq!(full.files.len(), source::MAX_FILES);
    let error = full.create_file("overflow.rs").unwrap_err().to_string();
    let limit = format!("{} file", source::MAX_FILES);
    assert!(error.contains(limit.as_str()), "{error}");
    assert!(!count_root.join("src/overflow.rs").exists());

    let total_root = template(&temp, "Total")?;
    fs::write(
        total_root.join("src/main.rs"),
        "a".repeat(source::MAX_SOURCE),
    )?;
    for name in ["a", "b", "c"] {
        write_source(
            &total_root,
            &format!("src/{name}.rs"),
            &"b".repeat(source::MAX_SOURCE),
        )?;
    }
    let mut total = Source::open(&total_root)?;
    assert_eq!(total.files.len(), 4);
    let error = total.create_file("extra.rs").unwrap_err().to_string();
    assert!(error.contains("1 MiB total"), "{error}");
    assert!(!total_root.join("src/extra.rs").exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn source_create_file_rejects_symlinks() -> Result<()> {
    use std::os::unix::fs::symlink;
    let temp = Temp::new();
    let root = template(&temp, "Create link")?;
    let outside = temp.0.join("outside create");
    fs::create_dir(&outside)?;
    let mut source = Source::open(&root)?;
    symlink(&outside, root.join("src/link"))?;
    let error = source.create_file("link/new.rs").unwrap_err().to_string();
    assert!(error.contains("Symlinks"), "{error}");
    assert!(!outside.join("new.rs").exists());
    symlink(outside.join("target.rs"), root.join("src/link.rs"))?;
    let error = source.create_file("link.rs").unwrap_err().to_string();
    assert!(error.contains("Symlinks"), "{error}");
    assert!(!outside.join("target.rs").exists());
    Ok(())
}

#[test]
fn source_delete_file_validates_and_cleans_directories() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    write_source(&root, "src/b.rs", "pub fn b() {}\n")?;
    let mut source = Source::open(&root)?;
    let error = source.delete_file(0).unwrap_err().to_string();
    assert!(
        error.contains("src/main.rs") && error.contains("cannot be deleted"),
        "{error}"
    );
    assert!(root.join("src/main.rs").is_file());
    assert!(source.delete_file(99).is_err());
    assert_eq!(source.files.len(), 3);

    let nested = source.create_file("player/mod.rs")?;
    assert_eq!(source.delete_file(nested)?, "src/player/mod.rs");
    assert!(!root.join("src/player/mod.rs").exists());
    assert!(!root.join("src/player").exists());
    assert_eq!(source.active().rel, "src/b.rs");
    assert_eq!(rels(&source), ["src/main.rs", "src/a.rs", "src/b.rs"]);

    assert!(source.select(2));
    assert_eq!(source.delete_file(1)?, "src/a.rs");
    assert_eq!(source.active().rel, "src/b.rs");
    assert_eq!(source.active_index(), 1);
    assert_eq!(rels(&source), ["src/main.rs", "src/b.rs"]);
    assert_eq!(source.delete_file(1)?, "src/b.rs");
    assert_eq!(source.active().rel, "src/main.rs");
    assert_eq!(source.active_index(), 0);
    assert!(!root.join("src/a.rs").exists());
    assert!(!root.join("src/b.rs").exists());
    source.revision()?.check()?;
    Ok(())
}

#[test]
fn source_delete_file_removes_lock_cache_with_emptied_parents() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/player/state.rs", "pub fn state() {}\n")?;
    write_source(&root, "src/player/mod.rs", "pub fn module() {}\n")?;
    let mut source = Source::open(&root)?;
    assert_eq!(
        rels(&source),
        ["src/main.rs", "src/player/mod.rs", "src/player/state.rs"]
    );
    assert_eq!(source.save()?, "src/main.rs");
    source.select(1);
    source.active_mut().code.push_str("// saved\n");
    assert_eq!(source.save()?, "src/player/mod.rs");
    assert!(root.join("src/player/.voxy-cache").is_dir());

    assert_eq!(source.delete_file(2)?, "src/player/state.rs");
    assert!(root.join("src/player").is_dir());
    assert_eq!(source.delete_file(1)?, "src/player/mod.rs");
    assert!(!root.join("src/player").exists());
    assert_eq!(rels(&source), ["src/main.rs"]);
    source.revision()?.check()?;
    Ok(())
}

#[test]
fn source_delete_file_keeps_state_on_conflicts() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    let mut source = Source::open(&root)?;
    source.select(1);
    source.active_mut().code.push_str("// draft\n");
    write_source(&root, "src/a.rs", "// external\n")?;
    let error = source.delete_file(1).unwrap_err().to_string();
    assert_eq!(
        error,
        "src/a.rs changed on disk. Copy your changes before reloading."
    );
    assert!(root.join("src/a.rs").is_file());
    assert_eq!(source.files.len(), 2);
    assert_eq!(source.active().code, "pub fn a() {}\n// draft\n");

    fs::remove_file(root.join("src/a.rs"))?;
    assert!(source.delete_file(1).is_err());
    assert_eq!(source.files.len(), 2);
    assert_eq!(source.active().code, "pub fn a() {}\n// draft\n");

    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    assert_eq!(source.delete_file(1)?, "src/a.rs");
    assert!(!root.join("src/a.rs").exists());
    assert_eq!(rels(&source), ["src/main.rs"]);
    assert!(!source.dirty());
    Ok(())
}

#[cfg(unix)]
#[test]
fn source_delete_file_refuses_symlink_replacements() -> Result<()> {
    use std::os::unix::fs::symlink;
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    let mut source = Source::open(&root)?;
    let outside = temp.0.join("outside delete.rs");
    fs::write(&outside, "pub fn outside() {}\n")?;
    fs::remove_file(root.join("src/a.rs"))?;
    symlink(&outside, root.join("src/a.rs"))?;
    let error = source.delete_file(1).unwrap_err().to_string();
    assert!(
        error.contains("Symlinks") && error.contains("src/a.rs"),
        "{error}"
    );
    assert_eq!(fs::read_to_string(&outside)?, "pub fn outside() {}\n");
    assert_eq!(source.files.len(), 2);
    Ok(())
}

#[test]
fn multifile_create_delete_update_revision_and_reload() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let original = game.source.as_ref().unwrap().revision()?;
    original.check()?;

    let index = game.source.as_mut().unwrap().create_file("player/mod.rs")?;
    assert_eq!(index, 2);
    assert_eq!(
        game.source.as_ref().unwrap().active().rel,
        "src/player/mod.rs"
    );
    let error = original.check().unwrap_err().to_string();
    assert!(error.contains("Game files changed"), "{error}");
    let after_create = game.source.as_ref().unwrap().revision()?;
    after_create.check()?;
    game.request(Action::Build)?;
    assert!(matches!(game.prompt, Some(Action::Build)));
    game.prompt = None;

    assert_eq!(game.source.as_mut().unwrap().delete_file(1)?, "src/a.rs");
    let error = after_create.check().unwrap_err().to_string();
    assert!(error.contains("Game files changed"), "{error}");
    let after_delete = game.source.as_ref().unwrap().revision()?;
    after_delete.check()?;
    game.request(Action::Build)?;
    assert!(matches!(game.prompt, Some(Action::Build)));
    game.prompt = None;
    assert_eq!(
        rels(game.source.as_ref().unwrap()),
        ["src/main.rs", "src/player/mod.rs"]
    );

    // Saving after a deletion still covers the remaining files.
    game.source.as_mut().unwrap().select(0);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// after delete\n");
    game.save_all()?;
    assert_eq!(game.message, "Saved src/main.rs");
    assert!(!game.dirty());
    game.source.as_ref().unwrap().revision()?.check()?;

    // Reload re-walks the tree and discards dirty buffers.
    game.source.as_mut().unwrap().select(1);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// unsaved\n");
    game.request(Action::Reload)?;
    assert!(matches!(game.prompt, Some(Action::Reload)));
    game.prompt = None;
    game.apply(Action::Reload)?;
    assert_eq!(game.message, "Reloaded 2 source files");
    assert!(!game.dirty());
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    assert_eq!(
        rels(game.source.as_ref().unwrap()),
        ["src/main.rs", "src/player/mod.rs"]
    );
    assert!(
        game.source.as_ref().unwrap().files[0]
            .code
            .ends_with("// after delete\n")
    );
    assert_eq!(
        game.source.as_ref().unwrap().files[1].code,
        "// player module for the Rust game.\n"
    );
    Ok(())
}

#[test]
fn create_then_save_all_preflights_created_files() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut game = RustGame::new(Some(&root))?;
    assert_eq!(
        game.source.as_mut().unwrap().create_file("player/mod.rs")?,
        1
    );
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// nested draft\n");
    game.source.as_mut().unwrap().select(0);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// main draft\n");
    game.save_all()?;
    assert_eq!(game.message, "Saved 2 source files");
    assert!(!game.dirty());
    assert!(fs::read_to_string(root.join("src/main.rs"))?.ends_with("// main draft\n"));
    assert_eq!(
        fs::read_to_string(root.join("src/player/mod.rs"))?,
        "// player module for the Rust game.\n// nested draft\n"
    );
    assert!(root.join("src/player/.voxy-cache").is_dir());
    game.source.as_ref().unwrap().revision()?.check()?;

    assert_eq!(game.source.as_mut().unwrap().create_file("extra.rs")?, 1);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// extra draft\n");
    game.source.as_mut().unwrap().select(0);
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// main again\n");
    write_source(&root, "src/extra.rs", "// external extra\n")?;
    let error = game.save_all().unwrap_err().to_string();
    assert_eq!(
        error,
        "src/extra.rs changed on disk. Copy your changes before reloading."
    );
    assert!(!fs::read_to_string(root.join("src/main.rs"))?.contains("// main again"));
    assert_eq!(
        fs::read_to_string(root.join("src/extra.rs"))?,
        "// external extra\n"
    );
    assert_eq!(
        game.source.as_ref().unwrap().dirty_rels(),
        ["src/main.rs", "src/extra.rs"]
    );
    write_source(
        &root,
        "src/extra.rs",
        "// extra module for the Rust game.\n",
    )?;
    game.save_all()?;
    assert!(!game.dirty());
    assert!(fs::read_to_string(root.join("src/main.rs"))?.ends_with("// main again\n"));
    assert!(fs::read_to_string(root.join("src/extra.rs"))?.ends_with("// extra draft\n"));
    game.source.as_ref().unwrap().revision()?.check()?;
    Ok(())
}

#[test]
fn rust_game_delete_and_create_prompts_are_consistent() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    write_source(&root, "src/b.rs", "pub fn b() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;

    let error = game.request(Action::Delete(0)).unwrap_err().to_string();
    assert!(
        error.contains("src/main.rs") && error.contains("cannot be deleted"),
        "{error}"
    );
    assert!(game.prompt.is_none());
    assert!(root.join("src/main.rs").is_file());

    game.request(Action::Delete(1))?;
    assert!(matches!(game.prompt, Some(Action::Delete(1))));
    assert!(root.join("src/a.rs").is_file());
    game.prompt = None;
    assert!(root.join("src/a.rs").is_file());
    game.request(Action::Delete(1))?;
    game.apply(Action::Delete(1))?;
    assert_eq!(game.message, "Deleted src/a.rs");
    assert!(!root.join("src/a.rs").exists());
    assert_eq!(
        rels(game.source.as_ref().unwrap()),
        ["src/main.rs", "src/b.rs"]
    );

    assert!(game.source.as_mut().unwrap().select(1));
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// b draft\n");
    assert_eq!(game.unsaved_heading(), "Save changes to src/b.rs?");
    game.request(Action::Delete(1))?;
    assert!(matches!(game.prompt, Some(Action::Delete(1))));
    assert!(root.join("src/b.rs").is_file());
    game.prompt = None;
    assert!(game.source.as_ref().unwrap().dirty());
    assert_eq!(
        game.source.as_ref().unwrap().active().code,
        "pub fn b() {}\n// b draft\n"
    );
    game.request(Action::Delete(1))?;
    game.apply(Action::Delete(1))?;
    assert_eq!(game.message, "Deleted src/b.rs");
    assert!(!root.join("src/b.rs").exists());
    assert!(!game.dirty());
    assert_eq!(rels(game.source.as_ref().unwrap()), ["src/main.rs"]);
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");

    game.request(Action::NewFile)?;
    assert!(matches!(game.prompt, Some(Action::NewFile)));
    game.prompt = None;
    Ok(())
}

#[test]
fn multifile_view_bounds_and_scrolls_the_file_list() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    for index in 0..5 {
        write_source(
            &root,
            &format!("src/mod{index}.rs"),
            &format!("pub fn m{index}() {{}}\n"),
        )?;
    }
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    // The list is bounded to four rows: main, mod0, mod1, mod2 are visible.
    click(&ctx, &mut game, pos2(120., 160.));
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/mod2.rs");
    // The editor begins below the bounded list and remains usable.
    click(&ctx, &mut game, pos2(120., 260.));
    frame(&ctx, &mut game, vec![Event::Text("// scrolled".into())]);
    assert!(
        game.source
            .as_ref()
            .unwrap()
            .active()
            .code
            .contains("// scrolled")
    );
    Ok(())
}

#[test]
fn multifile_view_creates_and_deletes_files() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);

    let list = view::file_list_area(976., 1);
    // main.rs has a disabled delete affordance and is never prompted for deletion.
    click(&ctx, &mut game, view::file_delete_rect(list, 0).center());
    assert!(game.prompt.is_none());
    assert!(root.join("src/main.rs").is_file());
    // Opening and cancelling the new-file modal leaves the tree untouched.
    click(&ctx, &mut game, view::new_file_rect(list).center());
    assert!(matches!(game.prompt, Some(Action::NewFile)));
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Escape, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert_eq!(rels(game.source.as_ref().unwrap()), ["src/main.rs"]);

    click(&ctx, &mut game, view::new_file_rect(list).center());
    assert!(matches!(game.prompt, Some(Action::NewFile)));
    frame(&ctx, &mut game, vec![Event::Text("game.rs".into())]);
    assert_eq!(game.new_file_name, "game.rs");
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert_eq!(game.message, "Created src/game.rs");
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/game.rs");
    assert_eq!(
        fs::read_to_string(root.join("src/game.rs"))?,
        "// game module for the Rust game.\n"
    );
    assert_eq!(
        rels(game.source.as_ref().unwrap()),
        ["src/main.rs", "src/game.rs"]
    );

    // Invalid names keep the modal open with an inline error.
    let list = view::file_list_area(976., 2);
    click(&ctx, &mut game, view::new_file_rect(list).center());
    assert!(matches!(game.prompt, Some(Action::NewFile)));
    frame(&ctx, &mut game, vec![Event::Text("notes.txt".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(matches!(game.prompt, Some(Action::NewFile)));
    assert!(
        game.new_file_error
            .as_deref()
            .is_some_and(|error| error.contains(".rs")),
        "{:?}",
        game.new_file_error
    );
    assert!(!root.join("src/notes.txt").exists());
    frame(&ctx, &mut game, vec![key_event(Key::A, Modifiers::COMMAND)]);
    frame(&ctx, &mut game, vec![Event::Text("src/extra.rs".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert_eq!(game.message, "Created src/extra.rs");
    assert_eq!(
        rels(game.source.as_ref().unwrap()),
        ["src/main.rs", "src/extra.rs", "src/game.rs"]
    );
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/extra.rs");

    // Deleting a clean file via its row affordance asks for confirmation.
    let list = view::file_list_area(976., 3);
    click(&ctx, &mut game, view::file_delete_rect(list, 2).center());
    assert!(matches!(game.prompt, Some(Action::Delete(2))));
    assert!(root.join("src/game.rs").is_file());
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert_eq!(game.message, "Deleted src/game.rs");
    assert!(!root.join("src/game.rs").exists());
    assert_eq!(
        rels(game.source.as_ref().unwrap()),
        ["src/main.rs", "src/extra.rs"]
    );

    let list = view::file_list_area(976., 2);
    click(&ctx, &mut game, view::file_delete_rect(list, 1).center());
    assert!(matches!(game.prompt, Some(Action::Delete(1))));
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(game.message, "Deleted src/extra.rs");
    assert_eq!(rels(game.source.as_ref().unwrap()), ["src/main.rs"]);
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    Ok(())
}

#[test]
fn multifile_view_dirty_delete_prompt_cancels_and_confirms() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    let list = view::file_list_area(976., 2);
    click(&ctx, &mut game, view::file_select_rect(list, 1).center());
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/a.rs");
    let code_top = view::code_top(2);
    click(&ctx, &mut game, pos2(120., code_top + 24.));
    frame(&ctx, &mut game, vec![Event::Text("// draft".into())]);
    assert!(game.source.as_ref().unwrap().dirty());
    assert!(
        game.source
            .as_ref()
            .unwrap()
            .active()
            .code
            .contains("// draft")
    );

    click(&ctx, &mut game, view::file_delete_rect(list, 1).center());
    assert!(matches!(game.prompt, Some(Action::Delete(1))));
    assert!(root.join("src/a.rs").is_file());
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Escape, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert!(root.join("src/a.rs").is_file());
    assert!(game.source.as_ref().unwrap().dirty());
    assert!(
        game.source
            .as_ref()
            .unwrap()
            .active()
            .code
            .contains("// draft")
    );

    click(&ctx, &mut game, view::file_delete_rect(list, 1).center());
    assert!(matches!(game.prompt, Some(Action::Delete(1))));
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert_eq!(game.message, "Deleted src/a.rs");
    assert!(!root.join("src/a.rs").exists());
    assert!(!game.dirty());
    assert_eq!(rels(game.source.as_ref().unwrap()), ["src/main.rs"]);
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    Ok(())
}

#[test]
fn multifile_view_keyboard_new_and_delete_shortcuts() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/a.rs", "pub fn a() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);

    frame(&ctx, &mut game, vec![key_event(Key::N, Modifiers::COMMAND)]);
    assert!(matches!(game.prompt, Some(Action::NewFile)));
    frame(&ctx, &mut game, vec![Event::Text("kbd.rs".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert_eq!(game.message, "Created src/kbd.rs");
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/kbd.rs");

    let list = view::file_list_area(976., 3);
    click(&ctx, &mut game, view::file_select_rect(list, 1).center());
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/a.rs");
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Delete, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert!(root.join("src/a.rs").is_file());
    let focus = code::text_id(game.editor_id, "src/a.rs");
    ctx.memory_mut(|memory| memory.surrender_focus(focus));
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Delete, Modifiers::NONE)],
    );
    assert!(matches!(game.prompt, Some(Action::Delete(1))));
    assert!(root.join("src/a.rs").is_file());
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert_eq!(game.message, "Deleted src/a.rs");
    assert!(!root.join("src/a.rs").exists());
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/kbd.rs");

    let list = view::file_list_area(976., 2);
    click(&ctx, &mut game, view::file_select_rect(list, 0).center());
    assert_eq!(game.source.as_ref().unwrap().active().rel, "src/main.rs");
    let focus = code::text_id(game.editor_id, "src/main.rs");
    ctx.memory_mut(|memory| memory.surrender_focus(focus));
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Delete, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());
    assert!(
        game.error
            .as_deref()
            .is_some_and(|error| error.contains("src/main.rs")),
        "{:?}",
        game.error
    );
    assert!(root.join("src/main.rs").is_file());
    Ok(())
}

#[test]
fn x11_rust_workspace_click_stays_inside_the_code_editor() {
    // tools/test_editor_x11.py creates the single-file starter and clicks
    // (164, 132) to focus its code editor before typing and saving.
    let click_y = 132.;
    let window_height = 720.;
    let editor_bottom = window_height - 35. - 68. - 7.;
    let click_x = 164.;
    assert_eq!(view::file_list_height(1), 24.);
    assert_eq!(view::code_top(1), 100.);
    assert!(view::code_top(1) <= click_y);
    assert!(click_y <= editor_bottom);
    assert!(click_x > 61.);

    // New file and delete controls stay inside the list strip above the code
    // editor, so the X11 click still lands on the first source row / editor.
    let list = view::file_list_area(1120., 1);
    let new_file = view::new_file_rect(list);
    let row = view::file_select_rect(list, 0);
    let delete = view::file_delete_rect(list, 0);
    assert_eq!(new_file.bottom(), view::code_top(1) - 6.);
    assert!(delete.bottom() < view::code_top(1));
    assert!(new_file.left() > click_x);
    assert!(row.left() <= click_x && click_x <= row.right());
    assert!(row.bottom() <= view::code_top(1));
}

fn fake_stop(reason: StopReason, rel: &str, line: u32) -> DebugStop {
    DebugStop {
        reason,
        thread: ThreadInfo {
            id: 1,
            name: "main".into(),
        },
        frames: vec![
            StackFrame {
                index: 0,
                function: "main::add".into(),
                file: Some(rel.into()),
                line: Some(line),
            },
            StackFrame {
                index: 1,
                function: "main::compute".into(),
                file: Some("src/main.rs".into()),
                line: Some(8),
            },
        ],
        locals: vec![
            DebugValue {
                name: "a".into(),
                type_name: "i32".into(),
                value: "5".into(),
                argument: true,
            },
            DebugValue {
                name: "sum".into(),
                type_name: "i32".into(),
                value: "5".into(),
                argument: false,
            },
        ],
        ..Default::default()
    }
}

fn debug_spec(root: &Path) -> LaunchSpec {
    LaunchSpec {
        program: root.join("target/debug/host-game"),
        args: vec![
            "--editor".into(),
            root.join("project.voxy").display().to_string(),
        ],
        cwd: root.to_path_buf(),
        stop_at_entry: false,
    }
}

#[test]
fn debug_panel_adds_breakpoints_from_input_and_cursor() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    assert!(!game.debug.open);

    click(&ctx, &mut game, view::debug_button_rect(976.).center());
    assert!(game.debug.open);
    frame(&ctx, &mut game, vec![]);

    // The breakpoint input accepts `file:line`, adds a breakpoint and clears.
    let input = ctx
        .read_response(debug_view::input_id(game.editor_id))
        .ok_or("missing debug breakpoint input")?;
    click(&ctx, &mut game, input.rect.center());
    frame(&ctx, &mut game, vec![Event::Text("src/main.rs:12".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(game.debug.breakpoints.len(), 1);
    assert_eq!(game.debug.breakpoints[0].label(), "src/main.rs:12");
    assert!(game.debug.input.is_empty());

    // Invalid input keeps the inline error and adds nothing.
    let input = ctx
        .read_response(debug_view::input_id(game.editor_id))
        .ok_or("missing debug breakpoint input")?;
    click(&ctx, &mut game, input.rect.center());
    frame(&ctx, &mut game, vec![Event::Text("missing.rs:1".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(game.debug.breakpoints.len(), 1);
    assert!(
        game.debug
            .input_error
            .as_deref()
            .is_some_and(|error| error.contains("Unknown source file")),
        "{:?}",
        game.debug.input_error
    );

    // Clicking a code line tracks the cursor line; "add at cursor" uses it.
    let code_top = view::code_top(1);
    click(&ctx, &mut game, pos2(140., code_top + 24.));
    assert_eq!(game.debug.cursor_line, 2);
    let id = game.debug_add_breakpoint_at_cursor()?;
    assert!(
        game.debug
            .breakpoints
            .iter()
            .any(|breakpoint| breakpoint.id == id && breakpoint.label() == "src/main.rs:2")
    );
    assert!(game.debug.input_error.is_none());
    Ok(())
}

#[test]
fn debug_fake_session_renders_stale_and_drives_commands() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    click(&ctx, &mut game, view::debug_button_rect(976.).center());
    assert!(game.debug.open);
    let first = game.debug_add_breakpoint("src/main.rs", 2)?;
    game.debug_add_breakpoint("src/main.rs", 12)?;

    let stop = fake_stop(StopReason::Breakpoint, "src/main.rs", 12);
    let fake = FakeBackend::new()
        .events([BackendEvent::Running, BackendEvent::Stopped(stop)])
        .on_command([
            BackendEvent::Running,
            BackendEvent::Exited {
                code: Some(0),
                success: true,
            },
        ]);
    let log = fake.log();
    game.debug_start_session(debug_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        matches!(game.debug.state, DebugState::Stopped(_))
    }));
    assert!(game.debug_session_active());
    assert!(!game.finished());
    frame(&ctx, &mut game, vec![]);
    assert!(game.message.contains("Paused"), "{}", game.message);
    let DebugState::Stopped(state) = &game.debug.state else {
        panic!("expected stopped state, got {:?}", game.debug.state);
    };
    assert_eq!(state.location().as_deref(), Some("src/main.rs:12"));
    assert_eq!(state.frames.len(), 2);
    assert_eq!(state.locals.len(), 2);

    // Command gating and build/session conflicts.
    assert!(!game.debug_command(DebugCommand::Pause));
    let error = game.request(Action::Build).unwrap_err().to_string();
    assert!(error.contains("Stop debugging before building"), "{error}");
    let error = game.request(Action::Debug).unwrap_err().to_string();
    assert!(error.contains("Stop the current debug session"), "{error}");
    assert!(game.prompt.is_none());

    // Editing source while stopped marks the debug build stale.
    let code_top = view::code_top(1);
    click(&ctx, &mut game, pos2(140., code_top + 24.));
    frame(&ctx, &mut game, vec![Event::Text("// stale".into())]);
    assert!(game.debug.stale);
    frame(&ctx, &mut game, vec![]);

    {
        let log = log.lock().unwrap();
        let sent = &log.breakpoints[0];
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0].label(), "src/main.rs:2");
        assert_eq!(sent[1].label(), "src/main.rs:12");
        assert_eq!(sent[0].id, first);
    }

    assert!(game.debug_command(DebugCommand::Continue));
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        matches!(
            game.debug.state,
            DebugState::Exited {
                code: Some(0),
                success: true
            }
        )
    }));
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        !game.debug_session_active()
    }));
    frame(&ctx, &mut game, vec![]);
    assert_eq!(game.message, "Debugged game exited.");
    assert!(!game.debug_session_active());
    {
        let log = log.lock().unwrap();
        assert_eq!(log.commands, vec![DebugCommand::Continue]);
        assert!(log.shutdown);
    }
    Ok(())
}

#[test]
fn debug_prompt_close_back_and_toggle_stop_sessions_cleanly() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);

    // Unsaved edits must be saved or discarded before debugging.
    game.source
        .as_mut()
        .unwrap()
        .active_mut()
        .code
        .push_str("// dirty\n");
    let error = game.request(Action::Debug).unwrap_err().to_string();
    assert!(error.contains("Save or discard unsaved edits"), "{error}");
    assert!(game.prompt.is_none());
    game.request(Action::Reload)?;
    assert!(matches!(game.prompt, Some(Action::Reload)));
    game.prompt = None;
    game.apply(Action::Reload)?;
    assert!(game.prompt.is_none());
    assert!(!game.dirty());

    // Debugging opens the same trust confirmation as building.
    game.request(Action::Debug)?;
    assert!(matches!(game.prompt, Some(Action::Debug)));
    frame(&ctx, &mut game, vec![]);
    assert!(matches!(game.prompt, Some(Action::Debug)));
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Escape, Modifiers::NONE)],
    );
    assert!(game.prompt.is_none());

    // Close terminates a live session before closing the window.
    let fake = FakeBackend::new().events([BackendEvent::Stopped(fake_stop(
        StopReason::Entry,
        "src/main.rs",
        1,
    ))]);
    let log = fake.log();
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(debug_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        matches!(game.debug.state, DebugState::Stopped(_))
    }));
    assert!(game.debug_session_active());
    game.request_close();
    assert!(game.done && game.finished());
    assert!(!game.debug_session_active());
    assert_eq!(game.debug.state, DebugState::Terminated);
    assert!(shutdown.load(Ordering::Acquire));
    assert!(log.lock().unwrap().shutdown);

    // Back (Projects) also terminates a live session cleanly.
    let mut game = RustGame::new(Some(&root))?;
    frame(&ctx, &mut game, vec![]);
    let fake = FakeBackend::new().events([BackendEvent::Stopped(fake_stop(
        StopReason::Entry,
        "src/main.rs",
        1,
    ))]);
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(debug_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        matches!(game.debug.state, DebugState::Stopped(_))
    }));
    game.request(Action::Projects)?;
    assert!(game.back);
    assert!(!game.debug_session_active());
    assert_eq!(game.debug.state, DebugState::Terminated);
    assert!(shutdown.load(Ordering::Acquire));

    // Toggling the panel off while debugging stops the process too.
    let mut game = RustGame::new(Some(&root))?;
    frame(&ctx, &mut game, vec![]);
    let fake = FakeBackend::new().events([BackendEvent::Stopped(fake_stop(
        StopReason::Entry,
        "src/main.rs",
        1,
    ))]);
    let shutdown = fake.shutdown_seen();
    game.debug_start_session(debug_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        matches!(game.debug.state, DebugState::Stopped(_))
    }));
    game.debug_toggle();
    assert!(!game.debug.open);
    assert!(!game.debug_session_active());
    assert!(shutdown.load(Ordering::Acquire));
    Ok(())
}

#[test]
fn debug_finish_build_checks_revision_and_reload_prunes_breakpoints() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    write_source(&root, "src/helper.rs", "pub fn helper() {}\n")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    game.debug.open = true;
    game.debug_add_breakpoint("main.rs", 2)?;
    game.debug_add_breakpoint("helper.rs", 1)?;
    assert_eq!(game.debug.breakpoints.len(), 2);

    // A clean reload keeps valid breakpoints.
    game.request(Action::Reload)?;
    assert!(game.prompt.is_none());
    assert_eq!(game.debug.breakpoints.len(), 2);

    // Deleting a file prunes breakpoints that pointed into it.
    let list = view::file_list_area(976., 2);
    click(&ctx, &mut game, view::file_delete_rect(list, 1).center());
    assert!(matches!(game.prompt, Some(Action::Delete(1))));
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(game.debug.breakpoints.len(), 1);
    assert_eq!(game.debug.breakpoints[0].label(), "src/main.rs:2");
    assert!(
        game.debug
            .input_error
            .as_deref()
            .is_some_and(|error| error.contains("Removed 1 breakpoint")),
        "{:?}",
        game.debug.input_error
    );

    // A debug build whose project changed on disk is rejected before launch.
    fs::write(
        root.join("src/main.rs"),
        "fn main() { println!(\"changed\"); }\n",
    )?;
    let error = game
        .finish_debug_build(root.join("target/debug/host-game"))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("changed") || error.contains("Reload"),
        "{error}"
    );
    assert!(matches!(game.debug.state, DebugState::Error(_)));

    // Reloading picks up the disk change and keeps valid breakpoints.
    game.request(Action::Reload)?;
    assert_eq!(game.debug.breakpoints.len(), 1);
    // Starting a new project resets debugger UI and breakpoints.
    game.request(Action::New)?;
    assert!(game.source.is_none());
    assert!(!game.debug.open);
    assert_eq!(game.debug.state, DebugState::Idle);
    assert!(game.debug.breakpoints.is_empty());
    Ok(())
}

#[test]
fn debug_header_and_panel_keep_x11_click_and_controls_separate() {
    let w = 1120.;
    let debug = view::debug_button_rect(w);
    let build = Rect::from_min_size(pos2(w - 194., 13.), vec2(177., 34.));
    let save = Rect::from_min_size(pos2(w - 364., 13.), vec2(72., 34.));
    let reload = Rect::from_min_size(pos2(w - 454., 13.), vec2(82., 34.));
    let games = Rect::from_min_size(pos2(w - 548., 13.), vec2(86., 34.));
    assert!(games.right() < reload.left());
    assert!(reload.right() < save.left());
    assert!(save.right() < debug.left());
    assert!(debug.right() < build.left());
    assert!(debug.left() > 164.);

    // The panel sits on the right of the source area and never covers the X11
    // click at (164, 132); with the debugger closed the editor keeps full width.
    let click = pos2(164., 132.);
    let panel = debug_view::panel_rect(w, 1, 547.);
    assert!(panel.left() > click.x);
    assert!(panel.top() >= view::code_top(1));
    assert!(panel.bottom() <= 720. - 35. - 7.);
    assert!(panel.right() <= w - 8.);
    let editor_bottom = 720. - 35. - 68. - 7.;
    assert!(view::code_top(1) <= click.y && click.y <= editor_bottom);
    let closed_right = w - 8.;
    assert!(closed_right > panel.left());
}

#[cfg(target_os = "macos")]
const DEBUG_REAL_FIXTURE: &str = r#"#[inline(never)]
fn add(a: i32, b: i32) -> i32 {
    let sum = a + b;
    sum
}
#[inline(never)]
fn compute(seed: i32) -> i32 {
    let mut total = seed;
    for i in 0..3 {
        total = add(total, i);
    }
    total
}
fn main() {
    println!("smoke-start");
    let result = compute(5);
    println!("smoke-result={result}");
}
"#;

#[cfg(target_os = "macos")]
#[test]
fn debug_real_lldb_session_runs_through_rust_game_and_panel() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    fs::write(root.join("src/main.rs"), DEBUG_REAL_FIXTURE)?;
    let rustc = std::process::Command::new("rustc")
        .args(["-g", "-C", "opt-level=0", "src/main.rs", "-o", "host-game"])
        .current_dir(&root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if !rustc.is_ok_and(|status| status.success()) {
        return Ok(());
    }
    let lldb = std::process::Command::new("lldb")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if !lldb.is_ok_and(|status| status.success()) {
        return Ok(());
    }
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    game.debug.open = true;
    game.debug_add_breakpoint("src/main.rs", 3)?;
    game.debug_start_session(
        LaunchSpec {
            program: root.join("host-game"),
            args: Vec::new(),
            cwd: root.clone(),
            stop_at_entry: false,
        },
        None,
    )
    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    let stopped = debug_view::wait_until(|| {
        game.poll_debug();
        matches!(game.debug.state, DebugState::Stopped(_))
    });
    assert!(stopped, "state: {:?}", game.debug.state);
    frame(&ctx, &mut game, vec![]);
    let DebugState::Stopped(stop) = &game.debug.state else {
        panic!("expected stopped state, got {:?}", game.debug.state);
    };
    assert_eq!(stop.reason, StopReason::Breakpoint);
    assert!(
        stop.frames
            .iter()
            .any(|frame| frame.function.contains("add"))
    );
    assert!(
        stop.frames
            .iter()
            .any(|frame| frame.function.contains("compute"))
    );
    assert!(stop.frames.iter().any(|frame| frame.function == "main"));
    assert!(
        stop.locals
            .iter()
            .any(|local| local.name == "a" && local.argument)
    );
    assert!(
        stop.locals
            .iter()
            .any(|local| local.name == "b" && local.argument)
    );
    let breakpoint_id = stop
        .breakpoint
        .unwrap_or_else(|| game.debug.breakpoints[0].id);
    assert!(game.debug_remove_breakpoint(breakpoint_id));
    assert!(game.debug_command(DebugCommand::Continue));
    let exited = debug_view::wait_until(|| {
        game.poll_debug();
        matches!(
            game.debug.state,
            DebugState::Exited {
                code: Some(0),
                success: true
            }
        )
    });
    assert!(exited, "state: {:?}", game.debug.state);
    let _ = debug_view::wait_until(|| {
        game.poll_debug();
        !game.debug_session_active()
    });
    frame(&ctx, &mut game, vec![]);
    assert!(game.debug.output.stdout.contains("smoke-start"));
    assert!(game.debug.output.stdout.contains("smoke-result=8"));
    Ok(())
}

fn phase2_stop(condition_error: Option<&str>) -> DebugStop {
    DebugStop {
        reason: StopReason::Breakpoint,
        thread: ThreadInfo {
            id: 1,
            name: "main".into(),
        },
        threads: vec![
            ThreadInfo {
                id: 1,
                name: "main".into(),
            },
            ThreadInfo {
                id: 2,
                name: "worker".into(),
            },
        ],
        frames: vec![
            StackFrame {
                index: 0,
                function: "main::add".into(),
                file: Some("src/main.rs".into()),
                line: Some(12),
            },
            StackFrame {
                index: 1,
                function: "main::compute".into(),
                file: Some("src/main.rs".into()),
                line: Some(8),
            },
        ],
        locals: vec![
            DebugValue {
                name: "a".into(),
                type_name: "i32".into(),
                value: "5".into(),
                argument: true,
            },
            DebugValue {
                name: "total".into(),
                type_name: "i32".into(),
                value: "18".into(),
                argument: false,
            },
        ],
        breakpoint: Some(1),
        condition_error: condition_error.map(str::to_owned),
        ..Default::default()
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "single UI scenario covering condition, watchpoint, inspection and selection panel inputs"
)]
fn phase2_panel_handles_conditions_watchpoints_inspection_frames_and_threads() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    click(&ctx, &mut game, view::debug_button_rect(976.).center());
    assert!(game.debug.open);
    frame(&ctx, &mut game, vec![]);

    // Breakpoint + condition through the panel inputs.
    let spec = ctx
        .read_response(debug_panel::input_id(game.editor_id))
        .ok_or("missing breakpoint input")?;
    click(&ctx, &mut game, spec.rect.center());
    frame(&ctx, &mut game, vec![Event::Text("src/main.rs:12".into())]);
    let condition = ctx
        .read_response(debug_panel::condition_input_id(game.editor_id))
        .ok_or("missing condition input")?;
    click(&ctx, &mut game, condition.rect.center());
    frame(&ctx, &mut game, vec![Event::Text("a > 2".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(game.debug.breakpoints.len(), 1);
    assert_eq!(
        game.debug.breakpoints[0].condition.as_deref(),
        Some("a > 2")
    );
    assert!(game.debug.input.is_empty());
    assert!(game.debug.condition_input.is_empty());

    // Keyboard shortcuts do not steal Delete/Ctrl+N from panel text fields.
    let condition = ctx
        .read_response(debug_panel::condition_input_id(game.editor_id))
        .ok_or("missing condition input")?;
    click(&ctx, &mut game, condition.rect.center());
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Delete, Modifiers::NONE)],
    );
    frame(&ctx, &mut game, vec![key_event(Key::N, Modifiers::COMMAND)]);
    assert!(game.prompt.is_none());
    assert_eq!(game.source.as_ref().unwrap().files.len(), 1);

    // A stopped fake session exposes threads, frames, watchpoints and
    // expression/memory inspection in the panel.
    let stop = phase2_stop(None);
    let worker_top = DebugStop {
        reason: StopReason::Other,
        thread: ThreadInfo {
            id: 2,
            name: "worker".into(),
        },
        selected_frame: 0,
        locals: Vec::new(),
        ..phase2_stop(None)
    };
    let worker_frame = DebugStop {
        reason: StopReason::Other,
        thread: ThreadInfo {
            id: 2,
            name: "worker".into(),
        },
        selected_frame: 1,
        locals: vec![DebugValue {
            name: "spin".into(),
            type_name: "u64".into(),
            value: "42".into(),
            argument: false,
        }],
        ..phase2_stop(None)
    };
    let fake = FakeBackend::new()
        .events([BackendEvent::Running, BackendEvent::Stopped(stop)])
        .eval_value(super::debug::InspectValue {
            type_name: "int".into(),
            value: "6".into(),
        })
        .memory_dump(super::debug::MemoryDump {
            address: 0x1000,
            bytes: vec![5, 0, 0, 0, 1, 2, 3, 4],
        })
        .select_stops([worker_top, worker_frame]);
    let log = fake.log();
    game.debug_start_session(debug_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        game.debug.state.is_stopped()
    }));
    frame(&ctx, &mut game, vec![]);
    assert!(game.message.contains("Paused"), "{}", game.message);

    // Thread/frame selection through the panel API: first the fake selects the
    // worker thread at frame 0, then frame 1 on that thread.
    assert!(game.debug_select_thread(2));
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        log.lock().unwrap().selections == vec![(2, 0)]
            && matches!(
                &game.debug.state,
                DebugState::Stopped(stop) if stop.thread.id == 2 && stop.selected_frame == 0
            )
    }));
    frame(&ctx, &mut game, vec![]);
    assert!(game.debug_select_frame(1));
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        log.lock().unwrap().selections == vec![(2, 0), (2, 1)]
            && matches!(
                &game.debug.state,
                DebugState::Stopped(stop) if stop.thread.id == 2 && stop.selected_frame == 1
            )
    }));
    frame(&ctx, &mut game, vec![]);

    // Watchpoint through the panel watch input (Enter submits). The section
    // is below the fold of the bounded panel, so focus it programmatically.
    ctx.memory_mut(|memory| memory.request_focus(debug_panel::watch_input_id(game.editor_id)));
    frame(&ctx, &mut game, vec![]);
    frame(&ctx, &mut game, vec![Event::Text("&total".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(game.debug.watchpoints.len(), 1);
    assert_eq!(game.debug.watchpoints[0].target, "&total");
    assert_eq!(game.debug.watchpoints[0].size, 4);
    assert!(game.debug.watch_input.is_empty());
    assert!(debug_view::wait_until(|| {
        log.lock().unwrap().watchpoints_added.len() == 1
    }));
    frame(&ctx, &mut game, vec![]);

    // Expression evaluation through the panel.
    ctx.memory_mut(|memory| memory.request_focus(debug_panel::expr_input_id(game.editor_id)));
    frame(&ctx, &mut game, vec![]);
    frame(&ctx, &mut game, vec![Event::Text("a + 1".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        matches!(&game.debug.inspect, Some(super::debug::InspectResult::Value { value, .. }) if value.value == "6")
    }));
    frame(&ctx, &mut game, vec![]);

    // Memory read through the panel.
    ctx.memory_mut(|memory| memory.request_focus(debug_panel::memory_input_id(game.editor_id)));
    frame(&ctx, &mut game, vec![]);
    frame(&ctx, &mut game, vec![Event::Text("&a".into())]);
    frame(
        &ctx,
        &mut game,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        matches!(&game.debug.inspect, Some(super::debug::InspectResult::Memory { dump, .. }) if dump.bytes == vec![5, 0, 0, 0, 1, 2, 3, 4])
    }));
    frame(&ctx, &mut game, vec![]);
    {
        let log_guard = log.lock().unwrap();
        assert_eq!(log_guard.evaluations, vec!["a + 1"]);
        assert_eq!(log_guard.memory_reads, vec![("&a".into(), 32)]);
    }

    // Watchpoint removal and a backend notice render without panicking.
    let watch_id = game.debug.watchpoints[0].id;
    assert!(game.debug_remove_watchpoint(watch_id));
    assert!(debug_view::wait_until(|| {
        log.lock().unwrap().watchpoints_removed == vec![watch_id]
    }));
    game.debug.notice = Some("backend notice while stopped".into());
    frame(&ctx, &mut game, vec![]);
    game.stop_debug();
    Ok(())
}

#[test]
fn phase2_panel_renders_condition_errors_and_watchpoint_rollback() -> Result<()> {
    let temp = Temp::new();
    let root = template(&temp, "Rust")?;
    let mut game = RustGame::new(Some(&root))?;
    let ctx = egui::Context::default();
    frame(&ctx, &mut game, vec![]);
    click(&ctx, &mut game, view::debug_button_rect(976.).center());
    frame(&ctx, &mut game, vec![]);
    let fake = FakeBackend::new().events([BackendEvent::Stopped(phase2_stop(Some(
        "error evaluating breakpoint condition: expected expression",
    )))]);
    game.debug_start_session(debug_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        game.debug.state.is_stopped()
    }));
    frame(&ctx, &mut game, vec![]);
    assert!(
        game.error
            .as_deref()
            .is_some_and(|error| error.contains("Breakpoint condition error")),
        "{:?}",
        game.error
    );
    game.stop_debug();
    frame(&ctx, &mut game, vec![]);

    // Failed watchpoint: optimistic registration is rolled back and the
    // backend notice is rendered in the panel.
    let mut game = RustGame::new(Some(&root))?;
    frame(&ctx, &mut game, vec![]);
    click(&ctx, &mut game, view::debug_button_rect(976.).center());
    let fake = FakeBackend::new()
        .events([BackendEvent::Stopped(phase2_stop(None))])
        .watchpoint_error("watchpoint failed: cannot resolve address");
    game.debug_start_session(debug_spec(&root), Some(Box::new(fake)))
        .unwrap();
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        game.debug.state.is_stopped()
    }));
    assert!(game.debug_add_watchpoint("&total", 4).is_ok());
    assert!(debug_view::wait_until(|| {
        game.poll_debug();
        game.debug.notice.is_some() && game.debug.watchpoints.is_empty()
    }));
    assert!(
        game.debug
            .notice
            .as_deref()
            .is_some_and(|notice| notice.contains("watchpoint failed"))
    );
    assert!(game.debug.state.is_stopped());
    frame(&ctx, &mut game, vec![]);
    game.stop_debug();
    Ok(())
}
