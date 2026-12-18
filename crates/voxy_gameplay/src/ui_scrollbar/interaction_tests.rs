//! Exercise input through refreshed layout, including the visible end of the child.
use crate::{SceneUiRuntime, UiElement, UiScroll, scrollbar_rects};
use voxy_scene::{SceneGraph, Transform};

fn element(origin: [f32; 2], size: [f32; 2]) -> UiElement {
    UiElement {
        origin,
        size,
        color: [1.; 4],
        layer: 0,
        enabled: true,
        action: None,
        text: None,
    }
}

#[test]
fn dragging_a_thumb_keeps_it_under_the_pointer_and_shows_the_far_edge() {
    for axis in 0..=1 {
        let mut scene = SceneGraph::new(3);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, element([0.; 2], [1.; 2]))
            .unwrap();
        scene
            .insert_component(
                owner,
                UiScroll {
                    offset: [0.; 2],
                    zoom: 1.,
                    ..Default::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(owner), Transform::default()).unwrap();
        let mut size = [1.; 2];
        size[axis] = 2.;
        scene
            .insert_component(child, element([0.; 2], size))
            .unwrap();
        let mut ui = SceneUiRuntime::new(3);
        ui.refresh(&scene, [100.; 2]).unwrap();
        let mut pos = [98.; 2];
        pos[axis] = 10.;
        assert!(ui.begin_scrollbar_drag(&scene, pos));
        for delta in [25., 50., 0.] {
            pos[axis] = 10. + delta;
            assert!(ui.drag_scrollbar(&mut scene, pos).unwrap());
            ui.refresh(&scene, [100.; 2]).unwrap();
            let snapshot = ui.snapshot().unwrap();
            let body = snapshot.elements.iter().find(|e| e.owner == child).unwrap();
            assert_eq!(body.rect[axis], -2. * delta);
            assert_eq!(body.clip, Some([0., 0., 100., 100.]));
            assert_eq!(scrollbar_rects(snapshot, &scene)[0].1[axis], delta);
        }
        ui.cancel();
        assert!(!ui.scroll_drag_active());
        assert!(!ui.drag_scrollbar(&mut scene, pos).unwrap());
    }
}

#[test]
fn track_click_uses_the_track_origin_even_after_scrolling_and_skips_empty_panels() {
    let mut scene = SceneGraph::new(4);
    let empty = scene.spawn(None, Transform::default()).unwrap();
    let owner = scene.spawn(None, Transform::default()).unwrap();
    for node in [empty, owner] {
        scene
            .insert_component(node, element([0.; 2], [1.; 2]))
            .unwrap();
        scene
            .insert_component(
                node,
                UiScroll {
                    offset: [0.; 2],
                    zoom: 2.,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let child = scene.spawn(Some(owner), Transform::default()).unwrap();
    scene
        .insert_component(child, element([0.; 2], [0.5, 2.]))
        .unwrap();
    let mut ui = SceneUiRuntime::new(4);
    for (position, desired) in [(37.5, 100.), (62.5, 200.), (0., 0.), (100., 300.)] {
        ui.refresh(&scene, [100.; 2]).unwrap();
        assert!(
            ui.scrollbar_track_click(&mut scene, [98., position])
                .unwrap()
        );
        assert_eq!(
            scene.component::<UiScroll>(owner).unwrap().unwrap().offset,
            [0., desired]
        );
        assert_eq!(
            scene.component::<UiScroll>(empty).unwrap().unwrap().offset,
            [0.; 2]
        );
    }
    scene
        .component_mut::<UiElement>(owner)
        .unwrap()
        .unwrap()
        .enabled = false;
    ui.refresh(&scene, [100.; 2]).unwrap();
    assert!(!ui.begin_scrollbar_drag(&scene, [98., 90.]));
    assert!(!ui.scrollbar_track_click(&mut scene, [98., 1.]).unwrap());
}

#[test]
fn scrolling_keeps_leading_gaps_and_reaches_negative_content_but_not_blank_space() {
    let mut scene = SceneGraph::new(3);
    let panel = scene.spawn(None, Transform::default()).unwrap();
    scene
        .insert_component(panel, element([0.; 2], [1.; 2]))
        .unwrap();
    scene
        .insert_component(
            panel,
            UiScroll {
                offset: [0.; 2],
                zoom: 1.,
                ..Default::default()
            },
        )
        .unwrap();
    let child = scene.spawn(Some(panel), Transform::default()).unwrap();
    scene
        .insert_component(child, element([-0.5, 1.25], [0.25; 2]))
        .unwrap();
    let mut ui = SceneUiRuntime::new(3);
    ui.refresh(&scene, [100.; 2]).unwrap();
    assert_eq!(scrollbar_rects(ui.snapshot().unwrap(), &scene).len(), 2);
    assert!(ui.scroll_at(&mut scene, [30.; 2], [-150., 150.]).unwrap());
    ui.refresh(&scene, [100.; 2]).unwrap();
    let item = ui
        .snapshot()
        .unwrap()
        .elements
        .iter()
        .find(|e| e.owner == child)
        .unwrap();
    assert_eq!(item.clip, Some([0., 75., 25., 25.]));
    assert!(ui.scroll_owner(&mut scene, panel, [300., -300.]).unwrap());
    assert_eq!(
        scene.component::<UiScroll>(panel).unwrap().unwrap().offset,
        [0.; 2]
    );
}
