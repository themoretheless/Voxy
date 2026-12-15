//! Deterministic native App qualification for multi-file model dependency graphs.
//!
//! Covered dependency edges: manifest, `.vmodel` recipe, base OBJ/glTF/GLB,
//! glTF external buffers/images (including images shared across models), `.lod`
//! certificate, top/base `<source>.import.json` sidecars (present, absent created,
//! changed, deleted) and prefab instances referencing the model. Failed candidates
//! retain last-good publications and current source watches; added/removed
//! dependencies update watches (each newly added source incurs the polling
//! watcher's one conservative unknown-source baseline import). Limits: native
//! editor only (immutable packages and browser playback do not watch); a polling
//! watcher cannot observe edits that revert between scans; `.vmodel` recipes are
//! intentionally non-recursive and accept OBJ/glTF/GLB bases only.
use super::*;
use std::path::{Path, PathBuf};
use voxy_assets::AssetStatus;

const BASE_OBJ: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
const UV_OBJ: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\n";
const SHIFTED_OBJ: &str = "v 0.25 0 0\nv 1.25 0 0\nv 0.25 1 0\nf 1 2 3\n";

struct GraphFixture(PathBuf);
impl GraphFixture {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "voxy-model-graph-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn root(&self) -> &Path {
        &self.0
    }
}
impl Drop for GraphFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_file(root: &Path, name: &str, bytes: impl AsRef<[u8]>) {
    std::fs::write(root.join(name), bytes.as_ref()).unwrap();
}

fn write_json(root: &Path, name: &str, value: &serde_json::Value) {
    write_file(root, name, serde_json::to_vec(value).unwrap());
}

fn ids(names: &[&str]) -> BTreeSet<AssetId> {
    names.iter().map(|name| AssetId((*name).into())).collect()
}

fn observed(app: &App, model: &AssetId) -> BTreeSet<AssetId> {
    app.catalog
        .snapshot(model)
        .unwrap()
        .inputs()
        .observations()
        .keys()
        .cloned()
        .collect()
}

fn watched(app: &App) -> BTreeSet<AssetId> {
    app.sources.source_ids().into_iter().collect()
}

fn snapshot(app: &App, model: &str) -> Arc<ImportedAsset<import::EditorAsset>> {
    app.catalog.snapshot(&AssetId(model.into())).unwrap()
}

fn tick_quiet(app: &mut App) {
    app.last_scan = Instant::now();
    app.tick().unwrap();
}

fn idle(app: &App) -> bool {
    app.pending_model.is_none()
        && app.reload.is_empty()
        && app
            .imports
            .as_ref()
            .is_none_or(|imports| !imports.is_busy())
}

fn wait_quiet(app: &mut App, ready: impl Fn(&App) -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        tick_quiet(app);
        if ready(app) {
            return;
        }
        assert!(
            Instant::now() < until,
            "editor did not reach the expected state"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn force_scan(app: &mut App) {
    wait_quiet(app, |app| !app.scan_active && idle(app));
    app.last_scan = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
    app.tick().unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while app.scan_active {
        app.tick().unwrap();
        assert!(Instant::now() < until, "source watcher scan did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
    wait_quiet(app, idle);
}

fn settle(app: &mut App, models: &[AssetId]) {
    let ready = |app: &App| {
        models
            .iter()
            .all(|model| matches!(app.catalog.status(model), Some(AssetStatus::Ready)))
    };
    wait_quiet(app, |app| ready(app) && idle(app));
    // Reconcile the first watcher inventory and absorb its conservative baseline reload.
    force_scan(app);
    wait_quiet(app, |app| !app.scan_active && ready(app) && idle(app));
}

fn lod_certificate(obj: &str) -> Vec<u8> {
    let base = voxy_render::ObjAsset::parse(obj, voxy_render::ObjLimits::default()).unwrap();
    let positions: Vec<_> = base.mesh.vertices().iter().map(|v| v.position).collect();
    let indices = base.mesh.indices();
    let surface = voxy_render::LodSurface {
        positions: &positions,
        indices,
    };
    let witnesses =
        voxy_render::generate_subdivided_lod_witnesses(surface, surface, 0, 100).unwrap();
    voxy_render::encode_lod_archive(
        &positions,
        indices,
        &[voxy_render::CertifiedLodSubdivisionVariant {
            indices: indices.to_vec(),
            source_to_variant: witnesses.source_to_approximation,
            variant_to_source: witnesses.approximation_to_source,
        }],
        voxy_render::LodArchiveLimits {
            bytes: 4096,
            positions: 3,
            levels: 2,
            indices: 6,
            cells: 2,
        },
    )
    .unwrap()
}

fn lod_fixture(root: &Path) -> Vec<u8> {
    write_file(root, "base.obj", BASE_OBJ);
    let certificate = lod_certificate(BASE_OBJ);
    write_file(root, "proof.lod", &certificate);
    write_file(
        root,
        "mesh.vmodel",
        br#"{"version":1,"base":"base.obj","certificate":"proof.lod"}"#,
    );
    certificate
}

fn vmodel_gltf_fixture(root: &Path) -> Vec<u8> {
    let (document, binary) = import::mixed_material_gltf(&["Bark".to_string()], |_| 0);
    write_json(root, "base.gltf", &document);
    write_file(root, "plant.bin", binary);
    write_paint(root, "tint.png", 10);
    let certificate = lod_certificate(BASE_OBJ);
    write_file(root, "proof.lod", &certificate);
    write_file(
        root,
        "mesh.vmodel",
        br#"{"version":1,"base":"base.gltf","certificate":"proof.lod"}"#,
    );
    certificate
}

fn assembly() -> (serde_json::Value, Vec<u8>) {
    let bytes =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scene3d/assembly.glb"))
            .unwrap();
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let spec = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
    (spec, bytes[28 + length..].to_vec())
}

fn write_paint(root: &Path, image: &str, red: u8) {
    image::RgbaImage::from_pixel(2, 2, image::Rgba([red, 10, 20, 255]))
        .save(root.join(image))
        .unwrap();
}

fn write_gltf(root: &Path, model: &str, buffer: &str, image: &str, red: u8) {
    let (mut spec, binary) = assembly();
    spec["buffers"][0]["uri"] = serde_json::Value::String(buffer.into());
    spec["images"][0] = serde_json::json!({"uri": image});
    write_json(root, model, &spec);
    write_file(root, buffer, binary);
    write_paint(root, image, red);
}

fn write_missing_buffer_gltf(root: &Path, model: &str, buffer: &str, image: &str) {
    let (mut spec, _) = assembly();
    spec["buffers"][0]["uri"] = serde_json::Value::String(buffer.into());
    spec["images"][0] = serde_json::json!({"uri": image});
    write_json(root, model, &spec);
    write_paint(root, image, 10);
}

fn write_gltf_buffer(root: &Path, model: &str, buffer: &str) {
    let mut spec: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join(model)).unwrap()).unwrap();
    spec["buffers"][0]["uri"] = serde_json::Value::String(buffer.into());
    write_json(root, model, &spec);
}

fn shift_gltf_node(root: &Path, model: &str, x: f32) {
    let mut spec: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join(model)).unwrap()).unwrap();
    spec["nodes"][2]["translation"][0] = serde_json::json!(x);
    write_json(root, model, &spec);
}

fn rename_gltf_node(root: &Path, model: &str, index: usize, name: &str) {
    let mut spec: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join(model)).unwrap()).unwrap();
    spec["nodes"][index]["name"] = serde_json::Value::String(name.into());
    write_json(root, model, &spec);
}

fn offset_positions(root: &Path, buffer: &str) {
    let mut bytes = std::fs::read(root.join(buffer)).unwrap();
    for index in 0..24 {
        let start = index * 12;
        let value = f32::from_le_bytes(bytes[start..start + 4].try_into().unwrap());
        bytes[start..start + 4].copy_from_slice(&(value + 0.25).to_le_bytes());
    }
    write_file(root, buffer, bytes);
}

fn offset_uvs(root: &Path, buffer: &str) {
    let mut bytes = std::fs::read(root.join(buffer)).unwrap();
    bytes[44..52].copy_from_slice(&[0.5_f32, 0.5_f32].map(f32::to_le_bytes).concat());
    write_file(root, buffer, bytes);
}

fn paint_red(app: &App, model: &str) -> u8 {
    snapshot(app, model).value().images[0].rgba()[0]
}

fn mesh_max_x(mesh: &voxy_render::SceneMesh) -> f32 {
    mesh.vertices()
        .iter()
        .map(|vertex| vertex.position[0])
        .fold(f32::NEG_INFINITY, f32::max)
}

fn has_uv(mesh: &voxy_render::SceneMesh, uv: [f32; 2]) -> bool {
    mesh.vertices().iter().any(|vertex| vertex.uv == uv)
}

fn node_translation_x(asset: &import::EditorAsset, name: &str) -> f32 {
    asset
        .nodes
        .iter()
        .find(|node| node.name == name)
        .unwrap()
        .local
        .translation[0]
}

fn model_scene(models: &[(&str, [f32; 3])]) -> serde_json::Value {
    serde_json::json!({
        "version": 1,
        "objects": models.iter().map(|(id, translation)| serde_json::json!({
            "id": id,
            "parent": null,
            "name": id,
            "active": true,
            "translation": translation,
            "rotation": [0, 0, 0, 1],
            "scale": [1, 1, 1],
            "components": {"editor.model.v1": id},
        })).collect::<Vec<_>>(),
        "instances": []
    })
}

fn model_instances(app: &App) -> Vec<(voxy_scene::NodeId, AssetId)> {
    app.scene
        .components::<ModelInstance>()
        .map(|(node, model)| (node, model.asset.clone()))
        .collect()
}

fn instance_mesh(app: &App, node: voxy_scene::NodeId) -> voxy_render::SceneMesh {
    let model = app.scene.component::<ModelInstance>(node).unwrap().unwrap();
    let part = app
        .scene
        .component::<ModelPart>(node)
        .unwrap()
        .map(|part| part.node);
    app.catalog
        .snapshot(&model.asset)
        .unwrap()
        .value()
        .mesh_for(part)
        .unwrap()
        .clone()
}

#[test]
fn vmodel_recipe_base_and_certificate_changes_reload_and_preserve_last_good() {
    let fixture = GraphFixture::new();
    let root = fixture.root();
    let certificate = lod_fixture(root);
    write_file(
        root,
        "assets.json",
        br#"{"version":1,"assets":[{"asset":"model","source":"mesh.vmodel"}]}"#,
    );
    let mut app =
        App::from_manifest(&root.join("assets.json"), AssetId("model".into()), false).unwrap();
    let model = AssetId("model".into());
    settle(&mut app, std::slice::from_ref(&model));
    let initial = snapshot(&app, "model");
    assert_eq!(
        initial
            .value()
            .lod
            .as_ref()
            .unwrap()
            .indices()
            .levels()
            .len(),
        2
    );
    assert_eq!(
        observed(&app, &model),
        ids(&["assets.json", "base.obj", "mesh.vmodel", "proof.lod"])
    );
    assert_eq!(
        watched(&app),
        ids(&[
            "assets.json",
            "base.obj",
            "base.obj.import.json",
            "mesh.vmodel",
            "mesh.vmodel.import.json",
            "proof.lod"
        ])
    );
    // A base edit that preserves positions remains certificate-compatible and propagates.
    write_file(root, "base.obj", UV_OBJ);
    force_scan(&mut app);
    let edited = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&initial, &edited));
    assert!(has_uv(&edited.value().mesh, [1., 0.]));
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Ready)
    ));
    // An invalid certificate preserves last-good data and the source watch set.
    write_file(root, "proof.lod", b"broken certificate");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    assert!(Arc::ptr_eq(&edited, &snapshot(&app, "model")));
    assert!(watched(&app).contains(&AssetId("proof.lod".into())));
    write_file(root, "proof.lod", &certificate);
    force_scan(&mut app);
    let recovered = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&edited, &recovered));
    assert!(has_uv(&recovered.value().mesh, [1., 0.]));
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Ready)
    ));
    app.stop_workers().unwrap();
}

#[test]
fn vmodel_gltf_base_watches_external_buffer_image_certificate_and_sidecar() {
    let fixture = GraphFixture::new();
    let root = fixture.root();
    let certificate = vmodel_gltf_fixture(root);
    let mut app = App::new(&root.join("mesh.vmodel"), false).unwrap();
    let model = app.id.clone().unwrap();
    settle(&mut app, std::slice::from_ref(&model));
    let initial = snapshot(&app, "mesh.vmodel");
    assert_eq!(
        initial
            .value()
            .lod
            .as_ref()
            .unwrap()
            .indices()
            .levels()
            .len(),
        2
    );
    assert_eq!(
        observed(&app, &model),
        ids(&[
            "base.gltf",
            "mesh.vmodel",
            "plant.bin",
            "proof.lod",
            "tint.png"
        ])
    );
    let top_sidecar = AssetId("mesh.vmodel.import.json".into());
    let base_sidecar = AssetId("base.gltf.import.json".into());
    assert!(watched(&app).contains(&top_sidecar));
    assert!(watched(&app).contains(&base_sidecar));
    // Editing the external glTF buffer UVs keeps positions certificate-compatible.
    offset_uvs(root, "plant.bin");
    force_scan(&mut app);
    let uv = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&initial, &uv));
    assert!(has_uv(&uv.value().mesh, [0.5, 0.5]));
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Ready)
    ));
    // Editing the shared external image also reloads the recipe model.
    write_paint(root, "tint.png", 77);
    force_scan(&mut app);
    let image = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&uv, &image));
    assert_eq!(paint_red(&app, "mesh.vmodel"), 77);
    assert!(has_uv(&image.value().mesh, [0.5, 0.5]));
    // A base-sidecar created after import applies and updates the watch set.
    let config = import::ModelImportConfig {
        texture_wrap: voxy_render::TextureWrap::Mirror,
        ..Default::default()
    };
    config.validate().unwrap();
    write_file(
        root,
        "base.gltf.import.json",
        serde_json::to_vec(&config).unwrap(),
    );
    force_scan(&mut app);
    let mirrored = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&image, &mirrored));
    assert!(observed(&app, &model).contains(&base_sidecar));
    assert!(
        mirrored
            .value()
            .nodes
            .iter()
            .any(|node| node.sampling.wrap_u == voxy_render::TextureWrap::Mirror)
    );
    assert!(!mirrored.inputs().optional_watches().contains(&base_sidecar));
    // Invalid certificate still preserves the last-good multi-file publication.
    write_file(root, "proof.lod", b"broken certificate");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    assert!(Arc::ptr_eq(&mirrored, &snapshot(&app, "mesh.vmodel")));
    assert!(watched(&app).contains(&AssetId("base.gltf.import.json".into())));
    assert!(watched(&app).contains(&AssetId("tint.png".into())));
    write_file(root, "proof.lod", &certificate);
    force_scan(&mut app);
    let recovered = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&mirrored, &recovered));
    assert_eq!(paint_red(&app, "mesh.vmodel"), 77);
    assert!(has_uv(&recovered.value().mesh, [0.5, 0.5]));
    app.stop_workers().unwrap();
}

#[test]
fn vmodel_recipe_dependency_switch_updates_watches_and_ignores_removed_source() {
    let fixture = GraphFixture::new();
    let root = fixture.root();
    lod_fixture(root);
    let mut app = App::new(&root.join("mesh.vmodel"), false).unwrap();
    let model = app.id.clone().unwrap();
    settle(&mut app, std::slice::from_ref(&model));
    let initial = snapshot(&app, "mesh.vmodel");
    write_file(root, "next.obj", BASE_OBJ);
    write_file(
        root,
        "mesh.vmodel",
        br#"{"version":1,"base":"next.obj","certificate":"proof.lod"}"#,
    );
    force_scan(&mut app);
    let switched = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&initial, &switched));
    assert_eq!(
        observed(&app, &model),
        ids(&["mesh.vmodel", "next.obj", "proof.lod"])
    );
    let after_switch = watched(&app);
    assert!(after_switch.contains(&AssetId("next.obj".into())));
    assert!(after_switch.contains(&AssetId("next.obj.import.json".into())));
    assert!(!after_switch.contains(&AssetId("base.obj".into())));
    assert!(!after_switch.contains(&AssetId("base.obj.import.json".into())));
    // Adding a dependency source produces one conservative baseline import.
    force_scan(&mut app);
    let settled = snapshot(&app, "mesh.vmodel");
    write_file(root, "base.obj", UV_OBJ);
    force_scan(&mut app);
    assert!(Arc::ptr_eq(&settled, &snapshot(&app, "mesh.vmodel")));
    // Editing the new base now propagates.
    write_file(root, "next.obj", UV_OBJ);
    force_scan(&mut app);
    let edited = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&settled, &edited));
    assert!(has_uv(&edited.value().mesh, [1., 0.]));
    // Invalid recipe preserves the last-good publication and current watches.
    write_file(root, "mesh.vmodel", b"not a recipe");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    assert!(Arc::ptr_eq(&edited, &snapshot(&app, "mesh.vmodel")));
    assert!(watched(&app).contains(&AssetId("next.obj".into())));
    write_file(
        root,
        "mesh.vmodel",
        br#"{"version":1,"base":"next.obj","certificate":"proof.lod"}"#,
    );
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Ready)
    ));
    assert!(!Arc::ptr_eq(&edited, &snapshot(&app, "mesh.vmodel")));
    assert!(has_uv(
        &snapshot(&app, "mesh.vmodel").value().mesh,
        [1., 0.]
    ));
    app.stop_workers().unwrap();
}

#[test]
fn optional_model_sidecars_are_watched_created_deleted_and_recovered() {
    let fixture = GraphFixture::new();
    let root = fixture.root();
    lod_fixture(root);
    let mut app = App::new(&root.join("mesh.vmodel"), false).unwrap();
    let model = app.id.clone().unwrap();
    settle(&mut app, std::slice::from_ref(&model));
    let initial = snapshot(&app, "mesh.vmodel");
    let top_sidecar = AssetId("mesh.vmodel.import.json".into());
    let base_sidecar = AssetId("base.obj.import.json".into());
    assert!(watched(&app).contains(&top_sidecar));
    assert!(watched(&app).contains(&base_sidecar));
    assert!(initial.inputs().optional_watches().contains(&top_sidecar));
    assert!(initial.inputs().optional_watches().contains(&base_sidecar));
    let valid = serde_json::to_vec(&import::ModelImportConfig::default()).unwrap();
    // External creation of a previously absent sidecar triggers reload.
    write_file(root, "mesh.vmodel.import.json", &valid);
    force_scan(&mut app);
    let with_top = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&initial, &with_top));
    assert!(observed(&app, &model).contains(&top_sidecar));
    assert!(!with_top.inputs().optional_watches().contains(&top_sidecar));
    // Invalid sidecar content preserves last-good publication and watches.
    write_file(root, "mesh.vmodel.import.json", b"not json");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    assert!(Arc::ptr_eq(&with_top, &snapshot(&app, "mesh.vmodel")));
    assert!(watched(&app).contains(&top_sidecar));
    write_file(root, "mesh.vmodel.import.json", &valid);
    force_scan(&mut app);
    let fixed = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&with_top, &fixed));
    // Deletion drops the observation but retains the creation watch.
    std::fs::remove_file(root.join("mesh.vmodel.import.json")).unwrap();
    force_scan(&mut app);
    let without_top = snapshot(&app, "mesh.vmodel");
    assert!(!Arc::ptr_eq(&fixed, &without_top));
    assert!(!observed(&app, &model).contains(&top_sidecar));
    assert!(watched(&app).contains(&top_sidecar));
    assert!(
        without_top
            .inputs()
            .optional_watches()
            .contains(&top_sidecar)
    );
    write_file(root, "mesh.vmodel.import.json", &valid);
    force_scan(&mut app);
    assert!(observed(&app, &model).contains(&top_sidecar));
    assert!(!Arc::ptr_eq(&without_top, &snapshot(&app, "mesh.vmodel")));
    // A base sidecar created outside the editor is watched and validated too.
    write_file(root, "base.obj.import.json", b"not json");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    let last_good = snapshot(&app, "mesh.vmodel");
    write_file(root, "base.obj.import.json", &valid);
    force_scan(&mut app);
    let with_base = snapshot(&app, "mesh.vmodel");
    assert!(observed(&app, &model).contains(&base_sidecar));
    assert!(!Arc::ptr_eq(&last_good, &with_base));
    app.stop_workers().unwrap();
}

#[test]
fn gltf_shared_external_image_buffer_and_model_edits_reload_dependents() {
    let fixture = GraphFixture::new();
    let root = fixture.root().join("game");
    let project = crate::project::create(&root, "Shared models").unwrap();
    write_gltf(&root, "a.gltf", "positions.bin", "paint.png", 10);
    write_gltf(&root, "b.gltf", "positions.bin", "paint.png", 10);
    write_json(
        &root,
        "assets.json",
        &serde_json::json!({"version":1,"assets":[
            {"asset":"a","source":"a.gltf"},{"asset":"b","source":"b.gltf"}
        ]}),
    );
    write_json(
        &root,
        "main.scene.json",
        &model_scene(&[("a", [0., 0., 0.]), ("b", [1., 0., 0.])]),
    );
    let mut app = App::from_project(&project).unwrap();
    let a = AssetId("a".into());
    let b = AssetId("b".into());
    settle(&mut app, &[a.clone(), b.clone()]);
    let a_before = snapshot(&app, "a");
    let b_before = snapshot(&app, "b");
    assert_eq!(paint_red(&app, "a"), 10);
    assert_eq!(paint_red(&app, "b"), 10);
    let image = AssetId("paint.png".into());
    assert_eq!(
        app.sources.affected([image.clone()]),
        vec![a.clone(), b.clone()]
    );
    write_paint(&root, "paint.png", 200);
    force_scan(&mut app);
    let a_image = snapshot(&app, "a");
    let b_image = snapshot(&app, "b");
    assert!(!Arc::ptr_eq(&a_before, &a_image));
    assert!(!Arc::ptr_eq(&b_before, &b_image));
    assert_eq!(paint_red(&app, "a"), 200);
    assert_eq!(paint_red(&app, "b"), 200);
    let old_positions = a_image.value().mesh.vertices().to_vec();
    offset_positions(&root, "positions.bin");
    force_scan(&mut app);
    let a_mesh = snapshot(&app, "a");
    let b_mesh = snapshot(&app, "b");
    assert!(!Arc::ptr_eq(&a_image, &a_mesh));
    assert!(!Arc::ptr_eq(&b_image, &b_mesh));
    assert_ne!(a_mesh.value().mesh.vertices(), old_positions.as_slice());
    assert_eq!(
        a_mesh.value().mesh.vertices(),
        b_mesh.value().mesh.vertices()
    );
    // A glTF-only edit reloads only the edited model.
    shift_gltf_node(&root, "a.gltf", 1.5);
    force_scan(&mut app);
    let a_node = snapshot(&app, "a");
    assert!(!Arc::ptr_eq(&a_mesh, &a_node));
    assert!(Arc::ptr_eq(&b_mesh, &snapshot(&app, "b")));
    assert_eq!(node_translation_x(a_node.value(), "Second cube"), 1.5);
    // Invalid shared image preserves both last-good models and watches.
    write_file(&root, "paint.png", b"not a png");
    force_scan(&mut app);
    for model in [&a, &b] {
        assert!(matches!(
            app.catalog.status(model),
            Some(AssetStatus::Failed(_))
        ));
    }
    assert!(Arc::ptr_eq(&a_node, &snapshot(&app, "a")));
    assert!(Arc::ptr_eq(&b_mesh, &snapshot(&app, "b")));
    assert!(watched(&app).contains(&image));
    write_paint(&root, "paint.png", 99);
    force_scan(&mut app);
    for model in [&a, &b] {
        assert!(matches!(
            app.catalog.status(model),
            Some(AssetStatus::Ready)
        ));
    }
    assert!(!Arc::ptr_eq(&a_node, &snapshot(&app, "a")));
    assert!(!Arc::ptr_eq(&b_mesh, &snapshot(&app, "b")));
    assert_eq!(paint_red(&app, "a"), 99);
    assert_eq!(paint_red(&app, "b"), 99);
    app.stop_workers().unwrap();
}

#[test]
fn gltf_sidecar_creation_change_deletion_and_failure_are_watched() {
    let fixture = GraphFixture::new();
    let root = fixture.root();
    write_gltf(root, "mesh.gltf", "positions.bin", "paint.png", 10);
    write_file(
        root,
        "assets.json",
        br#"{"version":1,"assets":[{"asset":"model","source":"mesh.gltf"}]}"#,
    );
    let mut app =
        App::from_manifest(&root.join("assets.json"), AssetId("model".into()), false).unwrap();
    let model = AssetId("model".into());
    settle(&mut app, std::slice::from_ref(&model));
    let initial = snapshot(&app, "model");
    let sidecar = AssetId("mesh.gltf.import.json".into());
    assert!(watched(&app).contains(&sidecar));
    assert!(initial.inputs().optional_watches().contains(&sidecar));
    assert_eq!(
        initial.value().nodes[1].sampling.wrap_u,
        voxy_render::TextureWrap::Repeat
    );
    let mut config = import::ModelImportConfig {
        texture_linear: false,
        texture_mips: false,
        texture_wrap: voxy_render::TextureWrap::Mirror,
        ..Default::default()
    };
    config.validate().unwrap();
    write_file(
        root,
        "mesh.gltf.import.json",
        serde_json::to_vec(&config).unwrap(),
    );
    force_scan(&mut app);
    let mirror = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&initial, &mirror));
    assert!(observed(&app, &model).contains(&sidecar));
    assert_eq!(
        mirror.value().nodes[1].sampling.wrap_u,
        voxy_render::TextureWrap::Mirror
    );
    assert!(!mirror.inputs().optional_watches().contains(&sidecar));
    config.texture_wrap = voxy_render::TextureWrap::Clamp;
    config.validate().unwrap();
    write_file(
        root,
        "mesh.gltf.import.json",
        serde_json::to_vec(&config).unwrap(),
    );
    force_scan(&mut app);
    let clamp = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&mirror, &clamp));
    assert_eq!(
        clamp.value().nodes[1].sampling.wrap_u,
        voxy_render::TextureWrap::Clamp
    );
    // Invalid sidecar preserves last-good publication/watches; repair recovers.
    write_file(root, "mesh.gltf.import.json", b"not json");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    assert!(Arc::ptr_eq(&clamp, &snapshot(&app, "model")));
    assert!(watched(&app).contains(&sidecar));
    write_file(
        root,
        "mesh.gltf.import.json",
        serde_json::to_vec(&config).unwrap(),
    );
    force_scan(&mut app);
    let repaired = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&clamp, &repaired));
    assert_eq!(
        repaired.value().nodes[1].sampling.wrap_u,
        voxy_render::TextureWrap::Clamp
    );
    // Deleting the sidecar returns to defaults while keeping the creation watch.
    std::fs::remove_file(root.join("mesh.gltf.import.json")).unwrap();
    force_scan(&mut app);
    let deleted = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&repaired, &deleted));
    assert!(!observed(&app, &model).contains(&sidecar));
    assert!(watched(&app).contains(&sidecar));
    assert_eq!(
        deleted.value().nodes[1].sampling.wrap_u,
        voxy_render::TextureWrap::Repeat,
        "glTF default sampler wrap returns after sidecar deletion"
    );
    app.stop_workers().unwrap();
}

#[test]
fn missing_gltf_dependency_is_watched_recovers_and_switch_updates_watches() {
    let fixture = GraphFixture::new();
    let root = fixture.root();
    write_missing_buffer_gltf(root, "mesh.gltf", "missing.bin", "paint.png");
    write_file(
        root,
        "assets.json",
        br#"{"version":1,"assets":[{"asset":"model","source":"mesh.gltf"}]}"#,
    );
    let mut app =
        App::from_manifest(&root.join("assets.json"), AssetId("model".into()), false).unwrap();
    let model = AssetId("model".into());
    wait_quiet(&mut app, |app| {
        matches!(app.catalog.status(&model), Some(AssetStatus::Failed(_))) && idle(app)
    });
    assert!(app.catalog.snapshot(&model).is_none());
    let missing = AssetId("missing.bin".into());
    assert!(watched(&app).contains(&missing));
    let (_, binary) = assembly();
    write_file(root, "missing.bin", &binary);
    force_scan(&mut app);
    let recovered = snapshot(&app, "model");
    assert_eq!(recovered.value().images.len(), 1);
    assert!(observed(&app, &model).contains(&missing));
    assert!(observed(&app, &model).contains(&AssetId("paint.png".into())));
    // Deletion keeps the last-good publication and source watch.
    std::fs::remove_file(root.join("missing.bin")).unwrap();
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    assert!(Arc::ptr_eq(&recovered, &snapshot(&app, "model")));
    assert!(watched(&app).contains(&missing));
    write_file(root, "missing.bin", &binary);
    force_scan(&mut app);
    let recreated = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&recovered, &recreated));
    // Switching the external buffer replaces the watched dependency set.
    write_file(root, "next.bin", &binary);
    write_gltf_buffer(root, "mesh.gltf", "next.bin");
    force_scan(&mut app);
    let switched = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&recreated, &switched));
    assert!(observed(&app, &model).contains(&AssetId("next.bin".into())));
    assert!(!observed(&app, &model).contains(&missing));
    assert!(!watched(&app).contains(&missing));
    assert!(watched(&app).contains(&AssetId("next.bin".into())));
    // Absorb the added dependency's conservative baseline import.
    force_scan(&mut app);
    let stable = snapshot(&app, "model");
    // The removed dependency no longer triggers reloads.
    write_file(root, "missing.bin", b"stale old dependency");
    force_scan(&mut app);
    assert!(Arc::ptr_eq(&stable, &snapshot(&app, "model")));
    // The new dependency still does.
    offset_positions(root, "next.bin");
    force_scan(&mut app);
    let updated = snapshot(&app, "model");
    assert!(!Arc::ptr_eq(&stable, &updated));
    assert_ne!(
        updated.value().mesh.vertices(),
        stable.value().mesh.vertices()
    );
    app.stop_workers().unwrap();
}

fn write_prefab_project(root: &Path, leaf_components: serde_json::Value) {
    write_file(root, "mesh.obj", BASE_OBJ);
    let leaf = serde_json::json!({
        "version": 1,
        "objects": [{
            "id": "root",
            "parent": null,
            "name": "Model",
            "active": true,
            "translation": [0, 0, 0],
            "rotation": [0, 0, 0, 1],
            "scale": [1, 1, 1],
            "components": leaf_components,
        }]
    });
    write_json(root, "leaf.prefab", &leaf);
    write_file(
        root,
        "nested.prefab",
        br#"{"version":1,"objects":[],"instances":[{"id":"child","asset":"leaf","parent":null,"overrides":{}}]}"#,
    );
    write_file(
        root,
        "assets.json",
        br#"{"version":1,"assets":[{"asset":"mesh","source":"mesh.obj"},{"asset":"leaf","source":"leaf.prefab"},{"asset":"nested","source":"nested.prefab"}]}"#,
    );
    write_file(
        root,
        "main.scene.json",
        br#"{"version":1,"objects":[],"instances":[{"id":"first","asset":"nested","parent":null,"overrides":{}},{"id":"second","asset":"nested","parent":null,"overrides":{}}]}"#,
    );
}

#[test]
fn prefab_instances_see_model_reload_sidecar_and_preserve_last_good() {
    let fixture = GraphFixture::new();
    let root = fixture.root().join("game");
    let project = crate::project::create(&root, "Prefab reload").unwrap();
    write_prefab_project(&root, serde_json::json!({"editor.model.v1": "mesh"}));
    let mut app = App::from_project(&project).unwrap();
    let model = AssetId("mesh".into());
    settle(&mut app, std::slice::from_ref(&model));
    let initial = snapshot(&app, "mesh");
    assert_eq!(mesh_max_x(&initial.value().mesh), 1.0);
    let document = app.authoring_document().unwrap();
    let instances = model_instances(&app);
    assert_eq!(instances.len(), 2);
    assert!(instances.iter().all(|(_, asset)| asset == &model));
    write_file(&root, "mesh.obj", SHIFTED_OBJ);
    force_scan(&mut app);
    let updated = snapshot(&app, "mesh");
    assert!(!Arc::ptr_eq(&initial, &updated));
    assert_eq!(mesh_max_x(&updated.value().mesh), 1.25);
    let after = model_instances(&app);
    assert_eq!(
        after.iter().map(|(node, _)| *node).collect::<Vec<_>>(),
        instances.iter().map(|(node, _)| *node).collect::<Vec<_>>()
    );
    for (node, asset) in &after {
        assert_eq!(asset, &model);
        assert!(Arc::ptr_eq(&snapshot(&app, "mesh"), &updated));
        assert_eq!(mesh_max_x(&instance_mesh(&app, *node)), 1.25);
    }
    assert_eq!(app.authoring_document().unwrap(), document);
    // An invalid candidate preserves the last-good publication for both instances.
    write_file(&root, "mesh.obj", b"not obj");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(_))
    ));
    assert!(Arc::ptr_eq(&updated, &snapshot(&app, "mesh")));
    for (node, _) in model_instances(&app) {
        assert_eq!(mesh_max_x(&instance_mesh(&app, node)), 1.25);
    }
    write_file(&root, "mesh.obj", SHIFTED_OBJ);
    force_scan(&mut app);
    let recovered = snapshot(&app, "mesh");
    assert!(!Arc::ptr_eq(&updated, &recovered));
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Ready)
    ));
    // A model sidecar update propagates to every prefab instance.
    let config = import::ModelImportConfig {
        uniform_scale: 2.0,
        ..Default::default()
    };
    config.validate().unwrap();
    write_file(
        &root,
        "mesh.obj.import.json",
        serde_json::to_vec(&config).unwrap(),
    );
    force_scan(&mut app);
    let scaled = snapshot(&app, "mesh");
    assert!(!Arc::ptr_eq(&recovered, &scaled));
    for (node, _) in model_instances(&app) {
        assert_eq!(mesh_max_x(&instance_mesh(&app, node)), 2.5);
    }
    assert_eq!(app.authoring_document().unwrap(), document);
    app.stop_workers().unwrap();
}

#[test]
fn prefab_model_part_rejects_hierarchy_change_and_recovers_after_fix() {
    let fixture = GraphFixture::new();
    let root = fixture.root().join("game");
    let project = crate::project::create(&root, "Prefab hierarchy").unwrap();
    write_gltf(&root, "mesh.gltf", "positions.bin", "paint.png", 10);
    write_file(
        &root,
        "leaf.prefab",
        br#"{"version":1,"objects":[{"id":"root","parent":null,"name":"Model","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"editor.model.v1":"mesh","editor.model-part.v1":{"node":1}}}]}"#,
    );
    write_json(
        &root,
        "assets.json",
        &serde_json::json!({"version":1,"assets":[
            {"asset":"mesh","source":"mesh.gltf"},
            {"asset":"leaf","source":"leaf.prefab"}
        ]}),
    );
    write_file(
        &root,
        "main.scene.json",
        br#"{"version":1,"objects":[],"instances":[{"id":"one","asset":"leaf","parent":null,"overrides":{}}]}"#,
    );
    let mut app = App::from_project(&project).unwrap();
    let model = AssetId("mesh".into());
    settle(&mut app, std::slice::from_ref(&model));
    let initial = snapshot(&app, "mesh");
    let instances = model_instances(&app);
    assert_eq!(instances.len(), 1);
    assert_eq!(
        app.scene
            .component::<ModelPart>(instances[0].0)
            .unwrap()
            .unwrap()
            .node,
        1
    );
    rename_gltf_node(&root, "mesh.gltf", 1, "Renamed cube");
    force_scan(&mut app);
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Failed(error)) if error.contains("imported hierarchy changed")
    ));
    assert!(Arc::ptr_eq(&initial, &snapshot(&app, "mesh")));
    assert!(watched(&app).contains(&AssetId("positions.bin".into())));
    rename_gltf_node(&root, "mesh.gltf", 1, "Textured cube");
    force_scan(&mut app);
    let recovered = snapshot(&app, "mesh");
    assert!(!Arc::ptr_eq(&initial, &recovered));
    assert!(matches!(
        app.catalog.status(&model),
        Some(AssetStatus::Ready)
    ));
    assert_eq!(
        app.scene
            .component::<ModelPart>(model_instances(&app)[0].0)
            .unwrap()
            .unwrap()
            .node,
        1
    );
    assert!(recovered.value().mesh_for(Some(1)).is_some());
    app.stop_workers().unwrap();
}

#[test]
fn shared_source_budget_failure_is_deterministic_and_recovers_with_wider_watcher() {
    let fixture = GraphFixture::new();
    let root = fixture.root().join("game");
    let project = crate::project::create(&root, "Budget graph").unwrap();
    write_gltf(&root, "a.gltf", "positions.bin", "paint.png", 10);
    write_gltf(&root, "b.gltf", "positions.bin", "paint.png", 10);
    write_json(
        &root,
        "assets.json",
        &serde_json::json!({"version":1,"assets":[
            {"asset":"a","source":"a.gltf"},{"asset":"b","source":"b.gltf"}
        ]}),
    );
    write_json(
        &root,
        "main.scene.json",
        &model_scene(&[("a", [0., 0., 0.]), ("b", [1., 0., 0.])]),
    );
    let mut app = App::from_project(&project).unwrap();
    app.watcher.take().unwrap().close().join().unwrap();
    app.watcher = Some(
        SourcePollWorker::new(FileInputs::new(&root).unwrap(), 5, import::SOURCE_BYTES).unwrap(),
    );
    let a = AssetId("a".into());
    let b = AssetId("b".into());
    wait_quiet(&mut app, |app| {
        matches!(app.catalog.status(&a), Some(AssetStatus::Ready))
            && matches!(app.catalog.status(&b), Some(AssetStatus::Failed(_)))
            && idle(app)
    });
    assert!(app.catalog.snapshot(&a).is_some());
    assert!(app.catalog.snapshot(&b).is_none());
    assert!(matches!(
        app.catalog.status(&b),
        Some(AssetStatus::Failed(error)) if error.contains("dependency budget")
    ));
    let watched_a = watched(&app);
    assert_eq!(watched_a.len(), 5);
    assert!(watched_a.contains(&AssetId("a.gltf.import.json".into())));
    assert!(!watched_a.contains(&AssetId("b.gltf".into())));
    let image = AssetId("paint.png".into());
    assert_eq!(app.sources.affected([image.clone()]), vec![a.clone()]);
    // A wider watcher admits the shared graph and the failed model recovers.
    app.watcher.take().unwrap().close().join().unwrap();
    app.watcher = Some(
        SourcePollWorker::new(FileInputs::new(&root).unwrap(), 7, import::SOURCE_BYTES).unwrap(),
    );
    app.catalog.invalidate(std::slice::from_ref(&b)).unwrap();
    app.reload.insert(b.clone());
    wait_quiet(&mut app, |app| {
        matches!(app.catalog.status(&b), Some(AssetStatus::Ready)) && idle(app)
    });
    force_scan(&mut app);
    let snapshot_a = snapshot(&app, "a");
    let snapshot_b = snapshot(&app, "b");
    write_paint(&root, "paint.png", 123);
    force_scan(&mut app);
    assert_eq!(paint_red(&app, "a"), 123);
    assert_eq!(paint_red(&app, "b"), 123);
    assert!(!Arc::ptr_eq(&snapshot_a, &snapshot(&app, "a")));
    assert!(!Arc::ptr_eq(&snapshot_b, &snapshot(&app, "b")));
    assert_eq!(watched(&app).len(), 7);
    assert_eq!(app.sources.affected([image]), vec![a, b.clone()]);
    let retained = snapshot(&app, "b");
    let inputs = retained.inputs();
    assert_eq!(
        app.sources.check_record_sources(
            &b,
            inputs,
            voxy_assets::ImportOutcome::Published,
            6,
            None
        ),
        Err(voxy_assets::DependencyError::Capacity)
    );
    assert_eq!(
        app.sources.check_record_sources(
            &b,
            inputs,
            voxy_assets::ImportOutcome::Published,
            7,
            None
        ),
        Ok(())
    );
    app.stop_workers().unwrap();
}
