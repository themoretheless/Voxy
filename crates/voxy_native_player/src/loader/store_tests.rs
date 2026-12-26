use super::*;
use voxy_assets::FileInputs;

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("voxy-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Self(root)
    }
    fn write(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.0.join(name), bytes).unwrap();
    }
    fn provider(&self) -> AssetSourceProvider {
        AssetSourceProvider::from_files(FileInputs::new(&self.0).unwrap())
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn id(name: &str) -> AssetId {
    AssetId(name.into())
}

#[test]
fn an_entry_survives_until_any_of_its_sources_changes() {
    let dir = Dir::new("sources");
    dir.write("a", b"one");
    let provider = dir.provider();
    let mut cache = Cache::default();
    let mut load = || {
        let reader = Recorder::new(&provider);
        reader.read(&id("a"), 16).unwrap();
        assert!(
            reader
                .read_optional(&id("a.import.json"), 16)
                .unwrap()
                .is_none()
        );
        cache.insert("a", 7, reader.finish(), 1);
        cache.begin_scene();
        assert_eq!(cache.get(&"a", &provider), Some(&7));
    };
    load();
    dir.write("a", b"three");
    assert_eq!(cache.get(&"a", &provider), None);
    assert_eq!(cache.len(), 0);

    let reader = Recorder::new(&provider);
    reader.read(&id("a"), 16).unwrap();
    reader.read_optional(&id("a.import.json"), 16).unwrap();
    cache.insert("a", 8, reader.finish(), 1);
    // A recipe that appears later is a change too.
    dir.write("a.import.json", b"{}");
    assert!(cache.take(&"a", &provider).is_none());

    let reader = Recorder::new(&provider);
    reader.read(&id("a"), 16).unwrap();
    cache.insert("a", 9, reader.finish(), 1);
    std::fs::remove_file(dir.0.join("a")).unwrap();
    assert_eq!(cache.get(&"a", &provider), None);
}

#[test]
fn trimming_drops_the_longest_idle_entries_and_never_the_scene_in_use() {
    let dir = Dir::new("trim");
    let provider = dir.provider();
    let mut cache = Cache::default();
    for key in ["old", "mid", "new"] {
        cache.insert(key, (), Inputs::default(), 10);
        cache.begin_scene();
    }
    cache.insert("live", (), Inputs::default(), 1000);
    cache.trim(20);
    assert!(cache.get(&"old", &provider).is_none());
    cache.trim(0);
    assert!(cache.get(&"mid", &provider).is_none());
    assert!(cache.get(&"new", &provider).is_none());
    assert!(cache.get(&"live", &provider).is_some());
}

#[test]
fn a_directory_project_key_is_never_remembered() {
    let dir = Dir::new("key");
    let provider = dir.provider();
    let mut store = ResourceStore::default();
    for value in [1, 2] {
        let key = store.project_key(&provider, "main", || Ok([value; 32]));
        assert_eq!(key.unwrap(), [value; 32]);
    }
}

#[test]
fn scenes_of_one_project_share_decoded_clips() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
    let registry = crate::loader::build_player_registry().unwrap();
    let project = crate::loader::LoadedPlayerProject::open(&root, &registry).unwrap();
    let scene = project.active_scene_path.clone();
    let mut runtime = crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap();
    let clips = runtime.audio_clips.clone();
    assert!(!clips.is_empty());
    // A failed change keeps both the running scene and what was decoded for it.
    assert!(runtime.transition_to_scene("absent.scene.json").is_err());
    for _ in 0..2 {
        runtime.transition_to_scene(&scene).unwrap();
        assert_eq!(runtime.audio_clips.len(), clips.len());
        for (id, clip) in &runtime.audio_clips {
            assert!(clip.shares_pcm(&clips[id]), "decoded {id} twice");
        }
    }
}

#[test]
fn prepared_entries_outlive_older_idle_ones_and_refresh_stale_ones() {
    let dir = Dir::new("absorb");
    dir.write("a", b"one");
    let provider = dir.provider();
    let read = || {
        let reader = Recorder::new(&provider);
        reader.read(&id("a"), 16).unwrap();
        reader.finish()
    };
    // The very first scene counts too: a loaded save never begins one.
    let mut own = Cache::default();
    own.insert("a", 1, read(), 10);
    own.insert("z", 1, Inputs::default(), 10);
    own.begin_scene();
    let mut worker = own.clone();
    dir.write("a", b"three");
    assert_eq!(worker.get(&"a", &provider), None);
    worker.begin_scene();
    worker.insert("a", 2, read(), 10);
    worker.insert("b", 2, Inputs::default(), 10);
    own.absorb(worker.used());
    assert_eq!(own.peek(&"a"), Some(&2), "a refreshed entry wins");
    assert_eq!(own.peek(&"z"), Some(&1), "an equal one keeps its identity");
    own.trim(20);
    assert_eq!(own.keys().copied().collect::<Vec<_>>(), ["a", "b"]);
    // A second scene brings only its own entries, not what was evicted here.
    worker.begin_scene();
    worker.insert("c", 3, Inputs::default(), 10);
    own.absorb(worker.used());
    own.trim(30);
    assert_eq!(own.keys().copied().collect::<Vec<_>>(), ["a", "b", "c"]);
    // What ready scenes keep alive is counted once, and not for the current one.
    let ready = worker.used();
    assert_eq!(own.pinned([&ready, &ready].into_iter()), 10);
    // Entering it restores even a trimmed entry.
    own.trim(0);
    own.enter(ready);
    assert_eq!(own.peek(&"c"), Some(&3));
    // The rest of the worker's copy: a, b and the old z.
    assert_eq!(own.pinned([&worker].into_iter()), 30);
    own.trim(0);
    assert_eq!(own.len(), 1);

    let mut first = Cache::default();
    first.insert_idle("c", 3, Inputs::default(), 10);
    first.trim(0);
    assert_eq!(first.len(), 0);
}
