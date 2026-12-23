use super::*;
use crate::ui_image_batches;
use voxy_gameplay::{UiControl, UiElement, UiText, extract_scene_ui};
use voxy_scene::{SceneGraph, Transform};

const VIEWPORT: Vec2 = Vec2::new(200.0, 100.0);

/// A label, an image and a progress bar, in this order.
fn snapshot() -> SceneUiSnapshot {
    let mut scene = SceneGraph::new(3);
    for index in 0..3_u8 {
        let node = scene.spawn(None, Transform::default()).unwrap();
        let element = UiElement {
            origin: [0.0, 0.25 * f32::from(index)],
            size: [0.5, 0.2],
            color: [0.2, 0.3, 0.4, 1.0],
            layer: 0,
            enabled: true,
            action: None,
            text: (index == 0).then(|| UiText {
                font: "interface".into(),
                content: "Score".into(),
                size: 12.0,
                color: [1.0; 4],
            }),
        };
        scene.insert_component(node, element).unwrap();
        if index == 1 {
            let image = UiImage {
                texture: "icon".into(),
                ..UiImage::default()
            };
            scene.insert_component(node, image).unwrap();
        }
        if index == 2 {
            scene
                .insert_component(node, UiControl::progress(0.5).unwrap())
                .unwrap();
        }
    }
    extract_scene_ui(&scene, VIEWPORT.to_array(), 3).unwrap()
}

#[test]
fn a_value_is_built_once_per_key_and_a_failure_is_retried() {
    let mut cached = Cached::default();
    let mut builds = 0;
    for key in [1, 1, 2, 2, 1] {
        cached
            .update(key, |key| {
                builds += 1;
                Ok::<_, ()>(key * 10)
            })
            .unwrap();
        assert_eq!(cached.get(), Some(&(key * 10)));
    }
    assert_eq!(builds, 3);

    assert_eq!(cached.update(5, |_| Err("no memory")), Err("no memory"));
    assert_eq!(cached.get(), Some(&10), "the last good value stays");
    cached.update(5, |_| Ok::<_, ()>(50)).unwrap();
    assert_eq!(cached.get(), Some(&50), "the failed key is built again");
    cached.clear();
    assert_eq!(cached.get(), None);
}

#[test]
fn labels_depend_on_their_own_elements_the_cursor_and_the_viewport() {
    let base = snapshot();
    let owner = base.elements[0].owner;
    let key = |snapshot: &SceneUiSnapshot| HudText::new(snapshot.clone(), None, VIEWPORT);
    let original = key(&base);
    assert_eq!(original.snapshot.elements.len(), 1);
    assert_eq!(original.snapshot.elements[0].owner, owner);

    let mut other = base.clone();
    other.elements[1].image.as_mut().unwrap().texture = "next frame".into();
    other.elements[2].control_state = Some((0.75, false));
    assert_eq!(key(&other), original, "elements without text");
    let label = &mut other.elements[0];
    label.descriptor.color = [1.0; 4];
    label.image = Some(UiImage::default());
    label.control_state = Some((1.0, true));
    assert_eq!(key(&other), original, "under the label");
    let mut changed = base.clone();
    changed.elements[0].control = Some(UiControl::checkbox(true));
    assert_ne!(key(&changed), original, "a checkbox narrows its caption");
    assert_eq!(
        key(&changed).snapshot.elements[0].text_clip(),
        changed.elements[0].text_clip()
    );

    let mut changed = base.clone();
    changed.elements[0]
        .descriptor
        .text
        .as_mut()
        .unwrap()
        .content = "Score 1".into();
    assert_ne!(key(&changed), original);
    let mut changed = base.clone();
    changed.elements[0].clip = None;
    assert_ne!(key(&changed), original);
    assert_ne!(
        HudText::new(base.clone(), Some((owner, 0)), VIEWPORT),
        original
    );
    assert_ne!(
        HudText::new(base.clone(), Some((owner, 0)), VIEWPORT),
        HudText::new(base.clone(), Some((owner, 1)), VIEWPORT)
    );
    assert_ne!(HudText::new(base, None, VIEWPORT * 2.0), original);
}

#[test]
fn images_depend_on_everything_their_geometry_reads() {
    let base = snapshot();
    let original = HudImages::new(&base, VIEWPORT);
    let mut other = base.clone();
    other.elements[0].descriptor.text.as_mut().unwrap().content = "Score 1".into();
    other.elements[1].descriptor.color = [1.0; 4];
    other.elements[2].control_state = Some((0.75, false));
    assert_eq!(HudImages::new(&other, VIEWPORT), original);

    // Each edit changes the meshes or their texture, so it must change the key.
    let drawn = |snapshot: &SceneUiSnapshot, viewport| {
        ui_image_batches(snapshot, viewport)
            .unwrap()
            .into_iter()
            .map(|batch| format!("{batch:?}"))
            .collect::<Vec<_>>()
    };
    let edits: [fn(&mut SceneUiSnapshot); 6] = [
        |s| s.elements[1].image.as_mut().unwrap().texture = "other".into(),
        |s| s.elements[1].image.as_mut().unwrap().tint = [0.5; 4],
        |s| s.elements[1].image.as_mut().unwrap().uv_max = [0.5; 2],
        |s| s.elements[1].rect[2] *= 0.5,
        |s| s.elements[1].clip.as_mut().unwrap()[2] *= 0.5,
        |s| s.elements[1].clip = None,
    ];
    for (index, edit) in edits.into_iter().enumerate() {
        let mut changed = base.clone();
        edit(&mut changed);
        assert_ne!(
            drawn(&changed, VIEWPORT),
            drawn(&base, VIEWPORT),
            "edit {index}"
        );
        assert_ne!(HudImages::new(&changed, VIEWPORT), original, "edit {index}");
    }
    assert_ne!(HudImages::new(&base, VIEWPORT * 2.0), original);
}
