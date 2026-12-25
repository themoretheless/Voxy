//! Part files from start to finish.

use voxy_part::{build, glb};

const BRACKET: &str = include_str!("../parts/bracket.r");
const SHELF: &str = include_str!("../parts/shelf.r");

fn set(name: &str, value: f64) -> (String, f64) {
    (name.to_owned(), value)
}

/// The volume of a printable file, and whether every edge is used once in each
/// direction, read from the bytes alone.
fn read_stl(file: &[u8]) -> (f64, bool) {
    let count = u32::from_le_bytes(file[80..84].try_into().unwrap()) as usize;
    assert_eq!(file.len(), 84 + 50 * count);
    let mut edges = std::collections::HashMap::<_, i32>::new();
    let mut volume = 0.0;
    for triangle in file[84..].chunks_exact(50) {
        let values: Vec<f32> = triangle[12..48]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        let [a, b, c]: [[f64; 3]; 3] =
            std::array::from_fn(|i| std::array::from_fn(|k| f64::from(values[3 * i + k])));
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
        let keys: Vec<_> = values
            .chunks_exact(3)
            .map(|p| [p[0], p[1], p[2]].map(|x| (x + 0.0).to_bits()))
            .collect();
        for i in 0..3 {
            let (from, to) = (keys[i], keys[(i + 1) % 3]);
            *edges.entry((from.min(to), from.max(to))).or_default() +=
                if from < to { 1 } else { -1 };
        }
    }
    (volume, edges.values().all(|sum| *sum == 0))
}

#[test]
fn the_bracket_is_printable_at_all_sizes() {
    for changes in [
        vec![],
        vec![set("width", 20.0), set("screw", 2.0)],
        vec![set("depth", 300.0), set("height", 300.0), set("wall", 12.0)],
        vec![set("width", 120.0), set("screw", 8.0), set("wall", 3.0)],
    ] {
        let assembly = build(BRACKET, &changes).unwrap();
        let model = &assembly.parts[0].model;
        assert!(model.is_closed());
        let (volume, closed) = read_stl(&model.stl());
        assert!(closed, "{changes:?}");
        assert!((volume / model.volume() - 1.0).abs() < 1e-4);
        let size = |name| {
            assembly
                .sizes
                .iter()
                .find(|s| s.name == name)
                .unwrap()
                .value
        };
        let [low, high] = model.bounds().unwrap();
        assert!((high[0] - low[0] - size("depth")).abs() < 1e-3);
        assert!((high[1] - low[1] - size("width")).abs() < 1e-3);
        assert!((high[2] - low[2] - size("height")).abs() < 1e-3);
    }
}

#[test]
fn the_shelves_fill_their_grooves() {
    let assembly = build(SHELF, &[set("shelves", 6.0)]).unwrap();
    assert_eq!(assembly.parts.len(), 9);
    let volume = |name: &str| {
        let part = assembly.parts.iter().find(|part| part.name == name);
        part.unwrap().model.volume()
    };
    let groove = 6.0 * 290.0 * 18.0;
    let side = 18.0 * 300.0 * 1200.0 - 6.0 * groove;
    assert!((volume("left side") - side).abs() < 1.0);
    assert!((volume("right side") - side).abs() < 1.0);
    let model = glb(&assembly.parts);
    assert_eq!(&model[..4], b"glTF");
    assert_eq!(
        u32::from_le_bytes(model[8..12].try_into().unwrap()) as usize,
        model.len()
    );
}

#[test]
fn mistakes_are_explained() {
    let fails = |source: &str, changes: &[(String, f64)]| build(source, changes).unwrap_err();
    assert_eq!(
        fails(BRACKET, &[set("wall", 50.0)]),
        "line 6, column 12: `wall` must be from 3 to 12, not 50"
    );
    assert!(fails(BRACKET, &[set("wal", 5.0)]).starts_with("no size is called `wal`, only: width"));
    assert!(fails(SHELF, &[set("shelves", 2.5)]).ends_with("must be a whole number, not 2.5"));
    assert_eq!(
        fails("let a = 1\npart(\"a\", \"#ffffff\", block(1, 0, 1))", &[]),
        "line 2, column 22: the size along Y must be greater than 0, not 0"
    );
    assert_eq!(
        fails("block(1, 1, 1)", &[]),
        "the file has no `part(name, color, solid)`"
    );
    assert_eq!(fails("while true { }", &[]), "Execution limit exceeded");
    assert_eq!(
        fails(
            "let a = block(1, 1, 1)\npart(\"none\", \"#000000\", a | cut([a]))",
            &[]
        ),
        "part `none` has no material"
    );
}

#[test]
fn a_project_never_replaces_a_folder() {
    let folder = std::env::temp_dir().join(format!("voxy-part-{}", std::process::id()));
    let assembly = build(BRACKET, &[]).unwrap();
    voxy_part::project(&assembly, &folder).unwrap();
    let error = voxy_part::project(&assembly, &folder).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
    for file in [
        "project.voxy",
        "assets.json",
        "main.scene.json",
        "model.glb",
    ] {
        assert!(folder.join(file).is_file());
    }
    std::fs::remove_dir_all(folder).unwrap();
}
