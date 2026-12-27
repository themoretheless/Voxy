use std::collections::BTreeMap;
use std::rc::Rc;
use v2_assets::{AssetServer, PakWriter, split_node};
use v2_audio::{AudioSource, is_builtin_clip};
use v2_ecs::{MeshRenderer, Name, TypeRegistry, World, restore_snapshot};
use v2_physics::{MeshCollider, TriMesh, check_switches};
use v2_render::MeshPool;
use v2_runtime::{
    ASSET_DIR, EngineContext, MAIN_SCENE, SCENE_FILE, SceneDocument, check_actions, collider_mesh,
    scene_key,
};

/// Packs all scenes, the first of which starts the game, and the whole asset folder. Every file is
/// included because game code may load assets the scenes do not mention; those they do mention must
/// exist and parse. The scenes have no links to prefabs any more.
pub(crate) fn build_pak(
    ctx: &EngineContext,
    scenes: Vec<(String, SceneDocument)>,
) -> Result<PakWriter, String> {
    let read = |key: String| ctx.read_asset(&key).map(|bytes| (key, bytes));
    let assets: Result<BTreeMap<_, _>, _> = ctx.list_assets()?.into_iter().map(read).collect();
    // What is checked is what will be in the archive, even if the files change meanwhile.
    let assets = Rc::new(assets?);
    let mut server = AssetServer::new(Box::new(assets.clone()));
    let (mut writer, mut others) = (PakWriter::new(), Vec::new());
    let (mut entities, mut chunks, count) = (0, 0, scenes.len());
    for (name, scene) in scenes {
        let mut world = World::new();
        restore_snapshot(&scene.entities, &mut world, &ctx.types).map_err(|e| e.to_string())?;
        let checked = check_references(&world, &mut server).and_then(|()| check_actions(&world));
        checked.map_err(|e| match name == MAIN_SCENE {
            true => e,
            false => format!("scene `{name}`: {e}"),
        })?;
        entities += scene.entities.entities.len();
        chunks += scene.voxels.as_ref().map_or(0, |v| v.chunk_count());
        let text = scene.to_json()?.into_bytes();
        if name == MAIN_SCENE {
            writer.add_bytes(SCENE_FILE, text);
        } else {
            others.push((scene_key(&name)?, text));
        }
    }
    drop(server);
    let mut assets = Rc::unwrap_or_clone(assets);
    assets.extend(others);
    let manifest = format!(
        "{{\"format\":\"V2PK\",\"version\":2,\"scenes\":{count},\"entities\":{entities},\"chunks\":{chunks},\"assets\":{}}}",
        assets.len()
    );
    writer.add_bytes("manifest.json", manifest.into_bytes());
    for (key, bytes) in assets {
        writer.add_bytes(format!("{ASSET_DIR}/{key}"), bytes);
    }
    Ok(writer)
}

/// Whether a player can open a scene, and whether its switches will work.
pub(crate) fn check_scene(scene: &SceneDocument, types: &TypeRegistry) -> Result<(), String> {
    let scene = SceneDocument::from_json(&scene.to_json()?)?;
    let mut world = World::new();
    restore_snapshot(&scene.entities, &mut world, types)
        .map_err(|e| format!("the scene could not be opened again: {e}"))?;
    check_switches(&world)
}

fn check_references(world: &World, assets: &mut AssetServer) -> Result<(), String> {
    let mut check = |entity, key: &str, what: &dyn Fn(&mut AssetServer) -> Result<(), String>| {
        what(assets).map_err(|e| {
            let name = world.get::<Name>(entity).map_or("", |n| n.value.as_str());
            format!("asset `{key}` used by `{name}`: {e}")
        })
    };
    let triangles = |assets: &mut AssetServer, key: &str| {
        let (file, node) = split_node(key);
        let handle = assets.load_model(file)?;
        let model = assets.models.get(handle).ok_or("stale model handle")?;
        model.triangles(node)
    };
    for (entity, renderer) in world.iter::<MeshRenderer>() {
        let (mesh, texture) = (&renderer.mesh, &renderer.texture);
        if !MeshPool::is_builtin(mesh) {
            check(entity, mesh, &|assets| triangles(assets, mesh).map(|_| ()))?;
        }
        if !texture.is_empty() {
            check(entity, texture, &|assets| {
                assets.load_image(texture).map(|_| ())
            })?;
        }
    }
    for (entity, collider) in world.iter::<MeshCollider>() {
        let key = collider_mesh(world, entity, collider);
        if !key.is_empty() && !MeshPool::is_builtin(key) {
            check(entity, key, &|assets| {
                let (points, indices) = triangles(assets, key)?;
                TriMesh::new(&points, &indices).map(|_| ())
            })?;
        }
    }
    for (entity, source) in world.iter::<AudioSource>() {
        let clip = &source.clip;
        if !clip.is_empty() && !is_builtin_clip(clip) {
            check(entity, clip, &|assets| {
                let sound = assets.open_wav(clip)?;
                // Nobody can wait for hours of music, of which the header tells enough.
                match sound.header.seconds() > 10.0 {
                    true => Ok(()),
                    false => sound.load().map(|_| ()),
                }
            })?;
        }
    }
    Ok(())
}
