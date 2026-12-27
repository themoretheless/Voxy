use std::collections::BTreeMap;
use std::path::Path;
use v2_assets::{PakWriter, parse_obj, parse_wav};
use v2_audio::{AudioSource, is_builtin_clip};
use v2_ecs::{MeshRenderer, Name, World, restore_snapshot};
use v2_physics::{MeshCollider, TriMesh};
use v2_render::MeshPool;
use v2_runtime::{
    ASSET_DIR, EngineContext, EngineRuntime, SCENE_FILE, SceneDocument, collider_mesh,
};

/// Packs the edited scene and the whole asset folder. Every file is included because game code
/// may load assets the scene does not mention; those it does mention must exist and parse.
pub(crate) fn build_pak(
    ctx: &EngineContext,
    runtime: &EngineRuntime,
    asset_dir: &Path,
) -> Result<PakWriter, String> {
    let mut assets = BTreeMap::new();
    if asset_dir.is_dir() {
        collect_files(asset_dir, "", &mut assets)?;
    }
    check_references(&runtime.world, &assets)?;

    let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &ctx.types);
    let manifest = format!(
        "{{\"format\":\"V2PK\",\"version\":2,\"entities\":{},\"chunks\":{},\"assets\":{}}}",
        scene.entities.entities.len(),
        runtime.voxels.chunk_count(),
        assets.len()
    );
    let mut writer = PakWriter::new();
    writer.add_bytes(SCENE_FILE, scene_text(ctx, runtime)?.into_bytes());
    writer.add_bytes("manifest.json", manifest.into_bytes());
    for (key, bytes) in assets {
        writer.add_bytes(format!("{ASSET_DIR}/{key}"), bytes);
    }
    Ok(writer)
}

/// The scene as text that is known to open again: game code can put anything into a world.
pub(crate) fn scene_text(ctx: &EngineContext, runtime: &EngineRuntime) -> Result<String, String> {
    let text = SceneDocument::capture(&runtime.world, &runtime.voxels, &ctx.types).to_json()?;
    let scene = SceneDocument::from_json(&text)?;
    restore_snapshot(&scene.entities, &mut World::new(), &ctx.types)
        .map_err(|e| format!("the scene could not be opened again: {e}"))?;
    Ok(text)
}

/// Reads `dir` recursively into `/`-separated keys, skipping hidden files and symlinks.
fn collect_files(
    dir: &Path,
    prefix: &str,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("cannot read `{}`: {e}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let path = entry.path();
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| format!("asset name is not UTF-8: `{}`", path.display()))?;
        if name.starts_with('.') {
            continue;
        }
        let key = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(fail)?;
        if kind.is_dir() {
            collect_files(&path, &format!("{key}/"), out)?;
        } else if kind.is_file() {
            let bytes = std::fs::read(&path)
                .map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
            out.insert(key, bytes);
        }
    }
    Ok(())
}

fn check_references(world: &World, assets: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let read = |bytes: &[u8]| {
        let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        parse_obj(text)
    };
    let mesh = |bytes: &[u8]| read(bytes).map(|_| ());
    let solid = |bytes: &[u8]| {
        let mesh = read(bytes)?;
        TriMesh::new(&mesh.positions, &mesh.indices).map(|_| ())
    };
    let clip = |bytes: &[u8]| parse_wav(bytes).map(|_| ());
    let check = |entity, key: &str, parse: &dyn Fn(&[u8]) -> Result<(), String>| {
        assets
            .get(key)
            .ok_or_else(|| "no such file in the asset folder".to_string())
            .and_then(|bytes| parse(bytes))
            .map_err(|e| {
                let name = world.get::<Name>(entity).map_or("", |n| n.value.as_str());
                format!("asset `{key}` used by `{name}`: {e}")
            })
    };
    for (entity, renderer) in world.iter::<MeshRenderer>() {
        if !MeshPool::is_builtin(&renderer.mesh) {
            check(entity, &renderer.mesh, &mesh)?;
        }
    }
    for (entity, collider) in world.iter::<MeshCollider>() {
        let key = collider_mesh(world, entity, collider);
        if !key.is_empty() && !MeshPool::is_builtin(key) {
            check(entity, key, &solid)?;
        }
    }
    for (entity, source) in world.iter::<AudioSource>() {
        if !source.clip.is_empty() && !is_builtin_clip(&source.clip) {
            check(entity, &source.clip, &clip)?;
        }
    }
    Ok(())
}
