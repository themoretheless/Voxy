use super::*;
use voxy_assets::FileInputs;

const BURN: &[u8] = include_bytes!(
    "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
);
const SOOT: &[u8] = include_bytes!(
    "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
);
// One pixel wider than MAX_DECAL_TEXTURE_DIMENSION.
const OVERSIZED: &[u8] = include_bytes!(
    "../../../../docs/engine-status-2026-12-12/vmodel/decals/browser-decals-exit-project/textures/oversized.png"
);

fn keys(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
#[ignore = "requires a physical GPU adapter"]
#[expect(
    clippy::too_many_lines,
    reason = "covers load, reload, fallback, eviction and both limits"
)]
fn cache_loads_reloads_falls_back_evicts_and_bounds() {
    let root = std::env::temp_dir().join(format!(
        "voxy-texture-cache-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("burn.png"), BURN).unwrap();
    std::fs::write(root.join("soot.png"), SOOT).unwrap();
    std::fs::write(root.join("broken.png"), b"not a png").unwrap();
    std::fs::write(root.join("oversized.png"), OVERSIZED).unwrap();
    let provider = AssetSourceProvider::from_files(FileInputs::new(&root).unwrap());
    let instance = voxy_render::GraphicsOptions::default().create_instance();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let white = renderer
        .upload_texture(&device, &queue, 1, 1, &[255; 4])
        .unwrap();
    let refresh = |cache: &mut TextureCache, names: &BTreeSet<String>| {
        cache.refresh(&renderer, &device, &queue, &provider, names, |key| {
            SourcePath::new(key).ok()
        })
    };
    let handle = |cache: &TextureCache, key: &str| {
        Arc::clone(cache.entries()[key].texture.as_ref().unwrap())
    };

    let mut cache = TextureCache::new("sample");
    assert!(!refresh(&mut cache, &keys(&[])).unwrap());
    let burn = keys(&["burn.png"]);
    assert!(refresh(&mut cache, &burn).unwrap());
    assert_eq!((cache.entries()["burn.png"].bytes, cache.reads()), (340, 1));
    let first = handle(&cache, "burn.png");
    assert!(std::ptr::eq(
        cache.texture(Some("burn.png"), &white),
        first.as_ref()
    ));

    // An unchanged file keeps its texture and is not read again.
    assert!(!refresh(&mut cache, &burn).unwrap());
    assert_eq!(cache.reads(), 1);
    assert!(Arc::ptr_eq(&first, &handle(&cache, "burn.png")));

    // Broken, oversized and missing images draw white and are not tried on every frame.
    // A key without a file is not even remembered.
    let all = keys(&["", "broken.png", "burn.png", "missing.png", "oversized.png"]);
    assert!(refresh(&mut cache, &all).unwrap());
    assert_eq!((cache.entries().len(), cache.reads()), (4, 3));
    assert_eq!(cache.entries()["oversized.png"].bytes, 0);
    for key in [
        None,
        Some(""),
        Some("broken.png"),
        Some("missing.png"),
        Some("oversized.png"),
    ] {
        assert!(std::ptr::eq(cache.texture(key, &white), &raw const white));
    }
    assert!(!refresh(&mut cache, &all).unwrap());
    assert_eq!(cache.reads(), 3);

    // Only a replaced file is loaded again, and one that appears is picked up.
    std::fs::write(root.join("burn.png"), SOOT).unwrap();
    assert!(refresh(&mut cache, &all).unwrap());
    assert_eq!(cache.reads(), 4);
    assert!(!Arc::ptr_eq(&first, &handle(&cache, "burn.png")));
    std::fs::write(root.join("missing.png"), BURN).unwrap();
    assert!(refresh(&mut cache, &all).unwrap());
    assert_eq!(cache.reads(), 5);
    assert!(cache.entries()["missing.png"].texture.is_some());

    // A deleted file loses its texture.
    std::fs::remove_file(root.join("missing.png")).unwrap();
    assert!(refresh(&mut cache, &all).unwrap());
    assert_eq!(cache.entries()["missing.png"].state, SourceState::Missing);
    assert!(cache.entries()["missing.png"].texture.is_none());

    // The same key may start to point to another file.
    let moved = |_: &str| SourcePath::new("soot.png").ok();
    let before = handle(&cache, "burn.png");
    assert!(
        cache
            .refresh(&renderer, &device, &queue, &provider, &burn, moved)
            .unwrap()
    );
    assert!(!Arc::ptr_eq(&before, &handle(&cache, "burn.png")));

    // Images nobody refers to are dropped.
    let soot = keys(&["soot.png"]);
    assert!(refresh(&mut cache, &soot).unwrap());
    assert_eq!(cache.entries().keys().collect::<Vec<_>>(), ["soot.png"]);

    // Both limits fail without touching the images the cache already has.
    let kept = handle(&cache, "soot.png");
    let reads = cache.reads();
    let too_many = (0..=MAX_DECAL_TEXTURES)
        .map(|index| format!("texture-{index}"))
        .collect();
    assert_eq!(
        refresh(&mut cache, &too_many).unwrap_err().to_string(),
        "sample texture count budget exceeded"
    );
    assert_eq!(cache.reads(), reads);
    cache.set_byte_budget(600);
    assert_eq!(
        refresh(&mut cache, &keys(&["burn.png", "soot.png"]))
            .unwrap_err()
            .to_string(),
        "sample texture byte budget exceeded"
    );
    assert_eq!(cache.entries().len(), 1);
    assert!(Arc::ptr_eq(&kept, &handle(&cache, "soot.png")));

    assert!(refresh(&mut cache, &keys(&[])).unwrap());
    assert!(cache.entries().is_empty());
    std::fs::remove_dir_all(root).ok();
}
