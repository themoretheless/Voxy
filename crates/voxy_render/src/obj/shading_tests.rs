use super::{ObjAsset, ObjLimits};

const WEDGE: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\n";

fn source(faces: &str) -> String {
    format!("{WEDGE}{faces}")
}

fn parse(faces: &str) -> ObjAsset {
    ObjAsset::parse(&source(faces), ObjLimits::default()).unwrap()
}

#[test]
fn explicit_normals_reach_the_render_stream_even_at_a_uv_seam() {
    let asset =
        parse("vn -1 0 0\nvn 0 0 1\nvt 1 0\nvt 0 1\nf 1/1/1 2/1/1 3/1/1\nf 1/2/2 4/2/2 2/2/2");
    assert_eq!(
        asset.mesh.authored_normals().unwrap(),
        &[
            [-1., 0., 0.],
            [-1., 0., 0.],
            [-1., 0., 0.],
            [0., 0., 1.],
            [0., 0., 1.],
            [0., 0., 1.]
        ]
    );
    let mixed = parse("vn -1 0 0\nf 1//-1 2 3");
    assert_eq!(
        mixed.mesh.authored_normals().unwrap(),
        &[[-1., 0., 0.], [0., 0., 1.], [0., 0., 1.]]
    );
    assert_eq!(mixed.normals[1], None);
}

#[test]
fn faceted_and_separate_groups_keep_a_right_angle() {
    for faces in [
        "s off\nf 1 2 3\nf 1 4 2",
        "s 0\nf 1 2 3\nf 1 4 2",
        "s 3\nf 1 2 3\ns 5\nf 1 4 2",
    ] {
        let parsed = parse(faces);
        assert_eq!(parsed.mesh.vertices().len(), 6);
        let normals = parsed.mesh.authored_normals().unwrap();
        assert_eq!(normals[..3], [[0., 0., 1.]; 3]);
        assert_eq!(normals[3..], [[0., 1., 0.]; 3]);
        let limits = ObjLimits {
            vertices: 5,
            ..Default::default()
        };
        let err = ObjAsset::parse(&source(faces), limits).unwrap_err();
        assert_eq!(err.reason, "vertex budget exceeded");
    }
}

#[test]
fn smooth_groups_weld_uv_seams_but_preserve_unmarked_legacy_assets() {
    let plain = parse("f 1 2 3\nf 1 4 2");
    assert_eq!(plain.mesh.vertices().len(), 4);
    assert!(plain.mesh.authored_normals().is_none());
    let joined = parse("vt 1 0\nvt 0 1\ns on\nf 1/1 2/1 3/1\ns 1\nf 1/2 4/2 2/2");
    let normals = joined.mesh.authored_normals().unwrap();
    assert_eq!(normals[0], normals[3]);
    assert_eq!(normals[1], normals[5]);
    assert!((normals[0][1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    assert_eq!(normals[0][1], normals[0][2]);
    assert_eq!(normals[2], [0., 0., 1.]);
    assert_eq!(normals[4], [0., 1., 0.]);
}

#[test]
fn bad_smoothing_directives_are_not_silently_ignored() {
    for text in ["s", "s 2 3", "s -1", "s invalid", "s 4294967296"] {
        let data = source(&format!("{text}\nf 1 2 3"));
        assert_eq!(
            ObjAsset::parse(&data, ObjLimits::default())
                .unwrap_err()
                .line,
            5
        );
    }
}
