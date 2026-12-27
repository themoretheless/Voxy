use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use v2_animation::{
    AnimationGraph, Graph, Retarget, RetargetMap, Rig, Skin, check_object, wants_skeleton,
};
use v2_assets::{AssetServer, PakWriter, split_node};
use v2_audio::{AudioSource, is_builtin_clip};
use v2_ecs::{
    Decal, Entity, MeshRenderer, Name, Sprite, Tilemap, TriggerDecal, TypeRegistry, World,
    restore_snapshot,
};
use v2_physics::{MeshCollider, TriMesh, check_switches};
use v2_render::MeshPool;
use v2_runtime::{
    ASSET_DIR, EngineContext, MAIN_SCENE, SCENE_FILE, SceneDocument, check_actions, collider_mesh,
    scene_key,
};
use v2_ui::game::{Locale, LocalizedText, UiText};
use v2_ui::locale::Table;
use v2_ui::text::{Font, Fonts, missing_letters};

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
        let checked = check_references(&world, &mut server);
        let checked = checked.and_then(|()| check_animations(&world, &mut server));
        let checked = checked.and_then(|()| check_actions(&world));
        checked.map_err(|e| match name == MAIN_SCENE {
            true => e,
            false => format!("scene `{name}`: {e}"),
        })?;
        entities += scene.entities.entities.len();
        chunks += scene.voxels.as_ref().map_or(0, |v| v.edited_chunks().len());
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
    let sprites = world.iter::<Sprite>().map(|(e, s)| (e, &s.texture));
    let maps = world.iter::<Tilemap>().map(|(e, m)| (e, &m.texture));
    let marks = world.iter::<Decal>().map(|(e, d)| (e, &d.texture));
    let templates = world.iter::<TriggerDecal>();
    let templates = templates.map(|(e, d)| (e, &d.texture));
    let all = sprites.chain(maps).chain(marks).chain(templates);
    for (entity, texture) in all.filter(|(_, t)| !t.is_empty()) {
        check(entity, texture, &|assets| {
            assets.load_image(texture).map(|_| ())
        })?;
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
    check_texts(world, assets)
}

/// Whether there is a font for every letter of the user interface, in all its languages.
fn check_texts(world: &World, assets: &mut AssetServer) -> Result<(), String> {
    let name = |entity| world.get::<Name>(entity).map_or("", |n| n.value.as_str());
    let mut fonts = Fonts::default();
    let locales = world.iter::<Locale>().filter(|(_, l)| !l.table.is_empty());
    let mut tables = Vec::new();
    for (entity, locale) in locales {
        let key = &locale.table;
        let text = assets.load_bytes(key).and_then(|bytes| {
            let text = String::from_utf8(bytes).map_err(|_| "is not UTF-8")?;
            Table::parse(&text)
        });
        let user = name(entity);
        tables.push((
            key,
            text.map_err(|e| format!("asset `{key}` used by `{user}`: {e}"))?,
        ));
    }
    for (entity, wanted) in world.iter::<LocalizedText>() {
        if let Some((table, _)) = tables.iter().find(|(_, t)| !t.has(&wanted.key)) {
            let (key, user) = (&wanted.key, name(entity));
            return Err(format!(
                "`{table}` has no text `{key}`, which `{user}` shows"
            ));
        }
    }
    for (entity, text) in world.iter::<UiText>() {
        let user = name(entity);
        for key in text.font.split(',').map(str::trim) {
            if !key.is_empty() && !fonts.has(key) {
                let font = assets.load_bytes(key).and_then(Font::parse);
                let font = font.map_err(|e| format!("asset `{key}` used by `{user}`: {e}"))?;
                fonts.set(key, font);
            }
        }
        let wanted = world.get::<LocalizedText>(entity).map(|w| w.key.as_str());
        let translated = tables.iter().flat_map(|(_, t)| t.texts());
        let translated = translated.filter(|(key, ..)| Some(*key) == wanted);
        for text_shown in translated.map(|t| t.2).chain([text.content.as_str()]) {
            let missing = missing_letters(&fonts, &text.font, text_shown);
            if let Some(ch) = missing.first() {
                return Err(format!("no font of `{user}` has the letter `{ch}`"));
            }
        }
    }
    Ok(())
}

/// Whether every clip and joint that a component names is in the files.
fn check_animations(world: &World, assets: &mut AssetServer) -> Result<(), String> {
    let mut rigs = BTreeMap::new();
    for (entity, renderer) in world.iter::<MeshRenderer>() {
        if wants_skeleton(world, entity) && !renderer.mesh.is_empty() {
            let skin = read_skin(world, entity, &renderer.mesh, assets, &mut rigs);
            skin.and_then(|skin| check_object(world, entity, &skin))
                .map_err(|e| {
                    let name = world.get::<Name>(entity).map_or("", |n| n.value.as_str());
                    format!("animation of `{name}`: {e}")
                })?;
        }
    }
    Ok(())
}

type Rigs = BTreeMap<String, Arc<Rig>>;

fn read_rig(key: &str, assets: &mut AssetServer, rigs: &mut Rigs) -> Result<Arc<Rig>, String> {
    if let Some(rig) = rigs.get(key) {
        return Ok(rig.clone());
    }
    if MeshPool::is_builtin(key) {
        return Err(format!("model `{key}` has no skeleton"));
    }
    let handle = assets.load_model(key)?;
    let model = assets.models.get(handle).ok_or("stale model handle")?;
    if !model.is_animated() {
        return Err(format!("model `{key}` has no skeleton"));
    }
    let rig = Arc::new(Rig::new(model)?);
    rigs.insert(key.into(), rig.clone());
    Ok(rig)
}

/// Everything that the animation of an object is made of.
fn read_skin(
    world: &World,
    entity: Entity,
    mesh: &str,
    assets: &mut AssetServer,
    rigs: &mut Rigs,
) -> Result<Skin, String> {
    let mut skin = Skin::new(read_rig(mesh, assets, rigs)?);
    let named = |key: &str, e: String| format!("`{key}`: {e}");
    if let Some(own) = world.get::<AnimationGraph>(entity)
        && !own.graph.is_empty()
    {
        let graph = assets.load_text(&own.graph).and_then(|t| Graph::parse(&t));
        skin.graph = Some(Arc::new(graph.map_err(|e| named(&own.graph, e))?));
    }
    if let Some(own) = world.get::<Retarget>(entity)
        && !(own.source.is_empty() && own.map.is_empty())
    {
        let source = read_rig(&own.source, assets, rigs)?;
        let map = assets.load_text(&own.map);
        let map = map.and_then(|t| RetargetMap::parse(&t));
        let map = map.and_then(|m| m.bind(&source.skeleton, &skin.rig.skeleton));
        let map = map.map_err(|e| named(&own.map, e))?;
        skin.source = Some((source, Arc::new(map)));
    }
    Ok(skin)
}
