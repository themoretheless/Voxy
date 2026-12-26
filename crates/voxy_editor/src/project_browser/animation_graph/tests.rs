//! Drive the same controls as the native window, including capture/release
//! across multiple frames. The preview tests use the engine graph and clips.
use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2};
use voxy_animation::{ParamValue, StateId};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "voxy-graph-{}-{}",
            std::process::id(),
            getrandom::u64().unwrap()
        ));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn graph(&self) -> Graph {
        Graph::open(self.0.clone(), "Project".into(), vec![])
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn frame(ctx: &egui::Context, g: &mut Graph, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_max(Pos2::ZERO, pos2(1120., 720.))),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| g.draw(ui));
    out.textures_delta.clear();
}
fn edge(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
fn click(ctx: &egui::Context, g: &mut Graph, pos: Pos2) {
    frame(ctx, g, vec![Event::PointerMoved(pos)]);
    frame(ctx, g, vec![edge(pos, true)]);
    frame(ctx, g, vec![edge(pos, false)]);
}

#[test]
fn save_after_typing_in_one_frame_uses_the_last_state_name() {
    let root = Temp::new();
    let ctx = egui::Context::default();
    let mut g = root.graph();
    frame(&ctx, &mut g, vec![]);
    click(&ctx, &mut g, pos2(912., 185.));
    frame(
        &ctx,
        &mut g,
        vec![
            Event::Text("Fast".into()),
            Event::Key {
                key: egui::Key::S,
                physical_key: Some(egui::Key::S),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            },
        ],
    );
    assert!(g.now.doc.states[0].name.contains("Fast"));
    let reopened = root.graph();
    assert_eq!(reopened.now.doc, g.now.doc);
    assert!(!g.modified());
}

#[test]
fn pointer_creates_connects_drags_undoes_saves_and_reopens() {
    let root = Temp::new();
    let ctx = egui::Context::default();
    let mut g = root.graph();
    frame(&ctx, &mut g, vec![]);
    assert!(!g.modified());
    assert!(!root.0.join(DEFAULT_FILE).exists());
    click(&ctx, &mut g, pos2(68., 78.));
    assert_eq!(g.now.selection, Selection::State(1));
    click(&ctx, &mut g, pos2(162., 78.));
    assert_eq!(g.linking, Some(1));
    let origin = pos2(255., 395.);
    click(&ctx, &mut g, origin);
    assert_eq!(g.now.selection, Selection::Edge(0));
    let t = &g.now.doc.transitions[0];
    assert_eq!((t.from, t.to), (Some(1), 0));
    let before = g.now.doc.clone();
    frame(&ctx, &mut g, vec![edge(origin, true)]);
    let end = pos2(190., 253.);
    for pos in [pos2(248., 375.), pos2(241., 350.), end] {
        frame(&ctx, &mut g, vec![Event::PointerMoved(pos)]);
    }
    frame(&ctx, &mut g, vec![edge(end, false)]);
    let after = g.now.doc.clone();
    assert_ne!(after.states[0].position, before.states[0].position);
    click(&ctx, &mut g, pos2(338., 78.));
    assert_eq!(g.now.doc, before, "one drag should be one undo");
    click(&ctx, &mut g, pos2(419., 78.));
    assert_eq!(g.now.doc, after);
    click(&ctx, &mut g, pos2(1062., 28.));
    assert_eq!(g.error, None);
    assert!(!g.modified());
    assert_eq!(root.graph().now.doc, after);
    click(&ctx, &mut g, pos2(1040., 78.));
    assert!(g.preview.is_some());
    click(&ctx, &mut g, pos2(42., 78.));
    assert!(!g.preview.as_ref().unwrap().running);
    let samples = g.preview.as_ref().unwrap().samples;
    click(&ctx, &mut g, pos2(144., 78.));
    assert_eq!(g.preview.as_ref().unwrap().samples, samples + 1);
    assert!(!g.modified());
    g.request_close();
    assert!(g.done);
}

#[test]
fn invalid_edit_and_cross_window_conflict_keep_history_and_original() {
    let root = Temp::new();
    let mut a = root.graph();
    a.add_state().unwrap();
    a.save(None).unwrap();
    let mut b = root.graph();
    b.edit(None, |r| r.doc.states[0].name = "Run".into());
    assert!(b.save(None).unwrap_err().contains("Duplicate"));
    assert_eq!(root.graph().now.doc, a.now.doc);
    b.history(false);
    b.edit(None, |r| r.doc.states[0].name = "Walk".into());
    a.link(None, 0).unwrap();
    a.save(None).unwrap();
    assert!(b.save(None).unwrap_err().contains("changed on disk"));
    b.request_close();
    assert!(!b.done && b.dialog == Some(Dialog::Close));
    assert!(b.save(Some(DEFAULT_FILE)).is_err());
    assert_eq!(root.graph().now.doc, a.now.doc);
    b.save(Some("draft.json")).unwrap();
    assert_eq!(
        MachineFile::open(&root.0, "draft.json")
            .unwrap()
            .document()
            .unwrap(),
        b.now.doc
    );
    assert!(b.dialog.is_none() && !b.modified());
    b.edit(None, |r| r.doc.entry = None);
    assert!(b.save(None).is_err());
    b.remove().unwrap();
    assert_eq!(b.now.doc.states.len(), 1);
    assert!(b.remove().is_err());
}

#[test]
fn nested_predicates_use_runtime_triggers_and_detect_conflicting_types() {
    let root = Temp::new();
    let mut g = root.graph();
    g.add_state().unwrap();
    g.link(Some(0), 1).unwrap();
    g.now.doc.transitions[0].condition = Condition::All {
        conditions: vec![
            Condition::Trigger { param: "go".into() },
            Condition::Any {
                conditions: vec![
                    Condition::IntEq {
                        param: "mode".into(),
                        value: 2,
                    },
                    Condition::Bool {
                        param: "grounded".into(),
                        value: true,
                    },
                ],
            },
        ],
    };
    g.save(None).unwrap();
    let original = g.now.doc.clone();
    let mut player = preview::Preview::new(&original, None).unwrap();
    let id = |name: &str| player.params.iter().find(|(n, _)| n == name).unwrap().1;
    let go = id("go");
    let mode = id("mode");
    player.set(go, ParamValue::Bool(true)).unwrap();
    player.tick(0.1).unwrap();
    assert_eq!(player.status().unwrap().current, StateId(0));
    player.set(mode, ParamValue::Int(2)).unwrap();
    player.tick(0.05).unwrap();
    let fade = player.status().unwrap();
    assert_eq!(
        (fade.current, fade.fading_from),
        (StateId(1), Some(StateId(0)))
    );
    assert!(fade.weight > 0. && fade.weight < 1.);
    assert_eq!(player.param(go), Some(ParamValue::Bool(false)));
    player.tick(0.25).unwrap();
    assert_eq!(player.status().unwrap().fading_from, None);
    g.link(Some(1), 0).unwrap();
    g.now.doc.transitions[1].condition = Condition::FloatLt {
        param: "go".into(),
        value: 0.2,
    };
    assert!(g.save(None).unwrap_err().contains("one type"));
    assert_eq!(root.graph().now.doc, original);
}

#[test]
fn imported_fox_uses_sparse_clip_indices_and_real_joint_motion() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../voxy_render/examples/assets");
    let source = SourcePath::new("fox/Fox.glb").unwrap();
    let model = preview::load_model(&path, &source)
        .unwrap()
        .animated
        .unwrap();
    let mut doc = blank();
    doc.states[0].node = 2;
    let mut player = preview::Preview::new(&doc, Some(model.clone())).unwrap();
    player.tick(0.04).unwrap();
    let joints = player.joints.clone();
    assert_eq!(joints.len(), model.skeleton.joints().len());
    player.tick(0.11).unwrap();
    assert!(
        joints
            .iter()
            .zip(&player.joints)
            .any(|(a, b)| a.distance(*b) > 0.01)
    );
    assert_eq!(doc.states[0].node, 2);
    doc.states[0].node = 20;
    assert!(preview::Preview::new(&doc, Some(model)).is_err());
}

#[test]
fn history_and_graph_size_are_bounded() {
    let root = Temp::new();
    let mut g = root.graph();
    for _ in 1..64 {
        g.add_state().unwrap();
    }
    assert!(g.add_state().is_err());
    for _ in 0..MAX_TRANSITIONS {
        g.link(Some(0), 1).unwrap();
    }
    assert!(g.link(Some(0), 1).is_err());
    assert_eq!(g.undo.len(), HISTORY);
    assert!(g.remove().is_ok());
    g.now.selection = Selection::State(1);
    assert!(g.remove().is_err());
    g.layout();
    g.save(None).unwrap();
    assert_eq!(root.graph().now.doc, g.now.doc);
}
