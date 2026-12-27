use super::*;
use crate::{ImportSettings, crc32};

/// A square of two triangles that looks along z, and a picture of one pixel.
const SQUARE: &[[f32; 3]] = &[
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
];

/// Writes numbers one after another and tells how to find them.
#[derive(Default)]
struct Builder {
    data: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
}

impl Builder {
    fn view(&mut self, bytes: &[u8]) -> usize {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let (at, len) = (self.data.len(), bytes.len());
        self.data.extend_from_slice(bytes);
        self.views.push(format!(
            r#"{{"buffer":0,"byteOffset":{at},"byteLength":{len}}}"#
        ));
        self.views.len() - 1
    }

    fn accessor(&mut self, bytes: &[u8], count: usize, kind: usize, shape: &str) -> usize {
        let view = self.view(bytes);
        self.accessors.push(format!(
            r#"{{"bufferView":{view},"componentType":{kind},"count":{count},"type":"{shape}"}}"#
        ));
        self.accessors.len() - 1
    }

    fn floats(&mut self, values: &[f32], shape: &str) -> usize {
        let width = match shape {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.accessor(&bytes, values.len() / width, FLOAT, shape)
    }

    /// A `.glb` with `rest` beside the lists that are known here.
    fn glb(&self, rest: &str) -> Vec<u8> {
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{}],"accessors":[{}],{rest}}}"#,
            self.data.len(),
            self.views.join(","),
            self.accessors.join(",")
        );
        pack(json.as_bytes(), &self.data)
    }
}

fn pack(json: &[u8], data: &[u8]) -> Vec<u8> {
    let mut chunks = Vec::new();
    for (kind, bytes, fill) in [(b"JSON", json, b' '), (b"BIN\0", data, 0)] {
        let len = bytes.len().next_multiple_of(4);
        chunks.extend((len as u32).to_le_bytes());
        chunks.extend(kind);
        chunks.extend(bytes);
        chunks.resize(chunks.len() + len - bytes.len(), fill);
    }
    let len = (chunks.len() as u32 + 12).to_le_bytes();
    [b"glTF", &2u32.to_le_bytes()[..], &len, &chunks].concat()
}

fn read(bytes: &[u8]) -> Result<ModelData, String> {
    parse_gltf(bytes, &mut |uri| Err(format!("asked for `{uri}`")))
}

/// The square as accessor 0 with its corners as accessor 1.
fn square() -> Builder {
    let mut b = Builder::default();
    b.floats(SQUARE.as_flattened(), "VEC3");
    let corners: Vec<u8> = [0u16, 1, 2, 0, 2, 3]
        .iter()
        .flat_map(|i| i.to_le_bytes())
        .collect();
    b.accessor(&corners, 6, SHORT, "SCALAR");
    b
}

const MESH: &str = r#""meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}]"#;

/// A PNG of one pixel in pieces that are not compressed.
fn pixel(rgb: [u8; 3]) -> Vec<u8> {
    let chunk = |tag: &[u8], data: &[u8]| {
        let body = [tag, data].concat();
        let sum = crc32(&body).to_be_bytes();
        [&(data.len() as u32).to_be_bytes()[..], &body, &sum].concat()
    };
    let row = [0, rgb[0], rgb[1], rgb[2]];
    let (a, b) = row
        .iter()
        .fold((1u32, 0u32), |(a, b), &v| (a + v as u32, b + a + v as u32));
    let sum = (b << 16 | a).to_be_bytes();
    let packed = [&[0x78, 1, 1, 4, 0, 0xFB, 0xFF][..], &row, &sum].concat();
    [
        crate::png::SIGNATURE,
        &chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]),
        &chunk(b"IDAT", &packed),
        &chunk(b"IEND", &[]),
    ]
    .concat()
}

/// Two materials on one mesh, the first of them with a picture.
fn textured(sampler: &str, material: &str) -> Vec<u8> {
    let mut b = square();
    let uvs = b.floats(&[0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], "VEC2");
    let colors: Vec<u8> = (0..16)
        .flat_map(|i: u16| (i * 4369).to_le_bytes())
        .collect();
    let colors = b.accessor(&colors, 4, SHORT, "VEC4");
    let picture = b.view(&pixel([10, 20, 30]));
    b.glb(&format!(
        r#""meshes":[{{"primitives":[
            {{"attributes":{{"POSITION":0,"TEXCOORD_0":{uvs}}},"indices":1,"material":0}},
            {{"attributes":{{"POSITION":0,"COLOR_0":{colors}}},"indices":1,"material":1}},
            {{"attributes":{{"POSITION":0}},"indices":1}}]}}],
        "nodes":[{{"mesh":0,"name":"Sign"}}],
        "images":[{{"bufferView":{picture},"mimeType":"image/png"}}],
        "samplers":[{{{sampler}}}],
        "textures":[{{"source":0,"sampler":0}}],
        "materials":[
            {{"name":"  Old \t wood ","pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}{material}}}}},
            {{"name":"Grün","doubleSided":true,"alphaMode":"MASK","emissiveFactor":[0,0.5,1],
              "pbrMetallicRoughness":{{"baseColorFactor":[1,0.5,0.25,0.75],"metallicFactor":0.25,"roughnessFactor":0.5}}}}]"#
    ))
}

#[test]
fn gltf_defaults_for_missing_colour_uv_and_indices() {
    let mut b = Builder::default();
    b.floats(SQUARE[..3].as_flattened(), "VEC3");
    let mesh = r#""meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"nodes":[{"mesh":0}]"#;
    let model = read(&b.glb(mesh)).unwrap();
    let [part] = &model.baked()[..] else {
        panic!("one part")
    };
    assert_eq!(part.mesh.indices, [0, 1, 2]);
    assert_eq!(part.mesh.positions, SQUARE[..3]);
    let MeshData {
        normals,
        uvs,
        colors,
        ..
    } = &part.mesh;
    assert!(normals.is_empty() && uvs.is_empty() && colors.is_empty());
    assert_eq!(model.materials, [Material::default()]);
}

#[test]
fn gltf_bakes_node_transforms_and_flips_mirrored_triangles() {
    let mut b = square();
    let slope = 0.5f32.sqrt();
    let normals = b.floats(&[slope, 0.0, slope].repeat(4), "VEC3");
    let model = read(&b.glb(&format!(
        r#""meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":{normals}}},"indices":1}}]}}],
        "nodes":[
            {{"mesh":0,"scale":[-2,1,1]}},
            {{"translation":[0,0,5],"children":[0]}},
            {{"mesh":0,"matrix":[0,1,0,0, -1,0,0,0, 0,0,1,0, 3,0,0,1]}}]"#
    )))
    .unwrap();
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    let baked = model.baked();
    let mesh = &baked[0].mesh;
    assert_eq!(
        (baked.len(), mesh.positions.len(), mesh.indices.len()),
        (1, 8, 12)
    );
    assert!(near(mesh.positions[1], [-2.0, 0.0, 5.0]));
    // A quarter turn around z, and then a step along x.
    assert!(
        near(mesh.positions[5], [3.0, 1.0, 0.0]),
        "{:?}",
        mesh.positions[5]
    );
    assert_eq!(mesh.indices[..6], [0, 2, 1, 0, 3, 2]);
    assert_eq!(mesh.indices[6..], [4, 5, 6, 4, 6, 7]);
    // Twice as wide means half as steep, and the mirror turns it to the other side.
    let long = 1.25f32.sqrt();
    assert!(
        near(mesh.normals[0], [-0.5 / long, 0.0, 1.0 / long]),
        "{:?}",
        mesh.normals[0]
    );
    assert!(near(mesh.normals[4], [0.0, slope, slope]));
    // One node alone is in its own space.
    let alone = model.shown(Some(0)).unwrap();
    assert_eq!(alone[0].mesh.positions, SQUARE);
    assert!(model.shown(Some(1)).unwrap().is_empty());
    assert!(model.shown(Some(3)).unwrap_err().contains("no node 3"));
}

#[test]
fn gltf_node_with_two_primitives_has_two_materials() {
    let model = read(&textured("", "")).unwrap();
    assert_eq!(model.nodes[0].name, "Sign");
    assert_eq!(model.nodes[0].parts, 0..3);
    let used: Vec<_> = model.baked().iter().map(|p| p.material).collect();
    assert_eq!(used, [0, 1, 2]);
    let [wood, green, plain] = &model.materials[..] else {
        panic!("three materials")
    };
    assert_eq!(
        (&wood.key[..], wood.surface),
        ("Old wood", Some([1.0, 1.0]))
    );
    assert_eq!((wood.double_sided, wood.cutoff), (false, None));
    assert_eq!(model.images[wood.image.unwrap()].rgba, [10, 20, 30, 255]);
    assert_eq!(green.key, "material#1");
    assert_eq!(green.color, [1.0, 0.5, 0.25, 0.75]);
    assert_eq!(
        (green.surface, green.emissive),
        (Some([0.25, 0.5]), [0.0, 0.5, 1.0])
    );
    assert_eq!((green.double_sided, green.cutoff), (true, Some(0.5)));
    assert_eq!(*plain, Material::default());
    let colors = &model.parts[1].mesh.colors;
    assert_eq!(colors[0], [0.0, 1.0 / 15.0, 2.0 / 15.0, 0.2]);
    assert_eq!(colors[3][3], 1.0);
}

#[test]
fn gltf_sampler_settings() {
    let sampler = |text: &str| read(&textured(text, "")).map(|m| m.materials[0].sampler);
    let plain = Sampler::default();
    assert_eq!(sampler("").unwrap(), plain);
    let wrapped = sampler(r#""wrapS":33071,"wrapT":33648"#).unwrap();
    assert_eq!(wrapped.wrap, [Wrap::Clamp, Wrap::Mirror]);
    assert!(!sampler(r#""magFilter":9728"#).unwrap().linear_mag);
    for (filter, linear_min, mips, linear_mip) in [
        (9728, false, false, false),
        (9729, true, false, false),
        (9984, false, true, false),
        (9985, true, true, false),
        (9986, false, true, true),
        (9987, true, true, true),
    ] {
        let want = Sampler {
            linear_min,
            mips,
            linear_mip,
            ..plain
        };
        assert_eq!(sampler(&format!(r#""minFilter":{filter}"#)).unwrap(), want);
    }
    assert!(sampler(r#""minFilter":1"#).is_err());
    assert!(sampler(r#""wrapS":1"#).is_err());
}

#[test]
fn gltf_refuses_each_broken_file() {
    let refused = |bytes: &[u8], why: &str| {
        let error = read(bytes).map(|_| ()).unwrap_err();
        assert!(error.contains(why), "{why}: {error}");
    };
    let node = r#""nodes":[{"mesh":0}]"#;
    let with = |rest: &str| square().glb(&format!("{MESH},{rest}"));
    assert!(read(&with(node)).is_ok());
    refused(
        &with(&format!(r#"{node},"extensionsRequired":["KHR_draco"]"#)),
        "`KHR_draco`",
    );
    refused(&with(r#""nodes":[{"mesh":1}]"#), "no mesh 1");
    refused(&with(r#""nodes":[]"#), "no triangles");
    refused(
        &with(r#""nodes":[{"mesh":0,"children":[1]},{"children":[2]},{"children":[1]}]"#),
        "two parents",
    );
    refused(
        &with(r#""nodes":[{"mesh":0},{"children":[2]},{"children":[1]}]"#),
        "circle",
    );
    refused(&with(r#""nodes":[{"mesh":0,"children":[0]}]"#), "circle");
    refused(&with(r#""nodes":[{"mesh":0,"children":[7]}]"#), "child");
    let many = vec!["{}"; MAX_NODES].join(",");
    refused(&with(&format!(r#""nodes":[{{"mesh":0}},{many}]"#)), "nodes");
    for (place, why) in [
        (
            r#","matrix":[1,0,0,0, 1,1,0,0, 0,0,1,0, 0,0,0,1]"#,
            "matrix",
        ),
        (
            r#","matrix":[1,0,0,0, 0,0,0,0, 0,0,1,0, 0,0,0,1]"#,
            "matrix",
        ),
        (
            r#","matrix":[1,0,0,1, 0,1,0,0, 0,0,1,0, 0,0,0,1]"#,
            "matrix",
        ),
        (r#","rotation":[0,0,0,2]"#, "rotation"),
        (r#","scale":[1,1]"#, "scale"),
        (r#","translation":[1e300,0,0]"#, "translation"),
    ] {
        refused(
            &square().glb(&format!(r#"{MESH},"nodes":[{{"mesh":0{place}}}]"#)),
            why,
        );
    }

    let mesh = |primitive: &str| {
        let mut b = square();
        b.floats(&[0.0; 6], "VEC2");
        b.accessor(&[9; 4], 4, BYTE, "SCALAR");
        b.accessors.push(
            r#"{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","sparse":{}}"#.into(),
        );
        b.accessors
            .push(r#"{"componentType":5126,"count":4,"type":"VEC3"}"#.into());
        b.accessors
            .push(r#"{"bufferView":0,"componentType":5126,"count":5,"type":"VEC3"}"#.into());
        b.accessors.push(
            r#"{"bufferView":0,"componentType":5126,"count":4294967295,"type":"VEC3"}"#.into(),
        );
        b.accessors
            .push(r#"{"bufferView":99,"componentType":5126,"count":4,"type":"VEC3"}"#.into());
        b.accessors
            .push(r#"{"bufferView":0,"componentType":5126,"count":0,"type":"VEC3"}"#.into());
        b.accessor(&[9; 3], 3, BYTE, "SCALAR");
        b.floats(&[f32::NAN; 12], "VEC3");
        b.glb(&format!(
            r#""meshes":[{{"primitives":[{primitive}]}}],{node}"#
        ))
    };
    for (primitive, why) in [
        ("", "empty"),
        (r#"{"attributes":{}}"#, "no positions"),
        (
            r#"{"attributes":{"POSITION":0},"indices":1,"mode":1}"#,
            "triangles",
        ),
        (r#"{"attributes":{"POSITION":1}}"#, "cannot be"),
        (r#"{"attributes":{"POSITION":0}}"#, "not complete"),
        (
            r#"{"attributes":{"POSITION":0,"TEXCOORD_0":2},"indices":1}"#,
            "different length",
        ),
        (
            r#"{"attributes":{"POSITION":0},"indices":3}"#,
            "not complete",
        ),
        (r#"{"attributes":{"POSITION":4},"indices":1}"#, "sparse"),
        (
            r#"{"attributes":{"POSITION":5},"indices":1}"#,
            "no buffer view",
        ),
        (
            r#"{"attributes":{"POSITION":6},"indices":1}"#,
            "out of range",
        ),
        (
            r#"{"attributes":{"POSITION":7},"indices":1}"#,
            "out of range",
        ),
        (
            r#"{"attributes":{"POSITION":8},"indices":1}"#,
            "bufferViews",
        ),
        (r#"{"attributes":{"POSITION":9},"indices":1}"#, "empty"),
        (
            r#"{"attributes":{"POSITION":0},"indices":10}"#,
            "out of range",
        ),
        (r#"{"attributes":{"POSITION":11},"indices":1}"#, "finite"),
        (r#"{"attributes":{"POSITION":99},"indices":1}"#, "accessors"),
        (
            r#"{"attributes":{"POSITION":0},"indices":1,"material":0}"#,
            "materials",
        ),
        (
            r#"{"attributes":{"POSITION":0,"JOINTS_0":3},"indices":1}"#,
            "JOINTS_0",
        ),
    ] {
        refused(&mesh(primitive), why);
    }

    refused(&textured("", r#","baseColorFactor":[2,0,0,1]"#), "0 to 1");
    refused(&textured("", r#","roughnessFactor":-1"#), "roughnessFactor");
    let swap = |from: &str, to: &str| {
        let bytes = textured("", "");
        let at = bytes
            .windows(from.len())
            .position(|w| w == from.as_bytes())
            .unwrap();
        let mut bytes = bytes;
        bytes[at..at + from.len()].copy_from_slice(to.as_bytes());
        bytes
    };
    refused(&swap(r#"{"index":0}"#, r#"{"index":4}"#), "textures");
    refused(&swap(r#""TEXCOORD_0""#, r#""TEXCOORD_1""#), "no UVs");
    refused(&swap("IHDR", "IHDX"), "checksum");
    let second = r#""baseColorTexture":{"texCoord":1,"index":0}"#;
    let bytes = textured("", "");
    let json = String::from_utf8_lossy(&bytes).into_owned();
    assert!(json.contains("baseColorTexture"));
    let one = square().glb(&format!(
        r#"{MESH},{node},"textures":[{{"source":0}}],"materials":[{{"pbrMetallicRoughness":{{{second}}}}}]"#
    ));
    refused(&one, "second set");

    // Many nodes can make a large model of a small mesh.
    let mut b = Builder {
        data: vec![0; 36_000],
        ..Builder::default()
    };
    b.views.push(r#"{"buffer":0,"byteLength":36000}"#.into());
    b.accessors
        .push(r#"{"bufferView":0,"componentType":5126,"count":3000,"type":"VEC3"}"#.into());
    let nodes = vec![r#"{"mesh":0}"#; 400].join(",");
    let mesh = r#""meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]"#;
    refused(&b.glb(&format!(r#"{mesh},"nodes":[{nodes}]"#)), "together");
    let primitives = vec![r#"{"attributes":{"POSITION":0}}"#; 400].join(",");
    refused(
        &b.glb(&format!(
            r#""meshes":[{{"primitives":[{primitives}]}}],{node}"#
        )),
        "more than",
    );

    let many = vec![r#"{"byteLength":0}"#; MAX_BUFFERS + 1].join(",");
    let text = format!(r#"{{"asset":{{"version":"2.0"}},"buffers":[{many}]}}"#);
    refused(text.as_bytes(), "buffers");
    refused(&vec![b' '; MAX_JSON + 1], "MiB");
    // Every material has a picture of its own.
    let each = |write: &dyn Fn(usize) -> String| {
        let all: Vec<_> = (0..=MAX_IMAGES).map(write).collect();
        all.join(",")
    };
    let mut b = square();
    let uv = b.floats(&[0.0; 8], "VEC2");
    let picture = pixel([1, 2, 3]);
    let view = b.view(&picture);
    let text = format!(
        r#""images":[{}],"textures":[{}],"materials":[{}],"meshes":[{{"primitives":[{}]}}],{node}"#,
        each(&|_| format!(r#"{{"bufferView":{view}}}"#)),
        each(&|i| format!(r#"{{"source":{i}}}"#)),
        each(&|i| format!(r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{i}}}}}}}"#)),
        each(&|i| format!(
            r#"{{"attributes":{{"POSITION":0,"TEXCOORD_0":{uv}}},"indices":1,"material":{i}}}"#
        )),
    );
    refused(&b.glb(&text), "images");

    let good = with(node);
    refused(&good[..good.len() - 1], "truncated");
    refused(&good[..11], "truncated");
    refused(b"glTF\x01\0\0\0\x0c\0\0\0", "GLB 2");
    refused(b"{}", "2.0");
    refused(b"[", "JSON");
}

#[test]
fn gltf_uri_cannot_leave_the_asset_folder() {
    let resolve = |uri| resolve_uri("models/house/a.gltf", uri);
    assert_eq!(resolve("a.bin").unwrap(), "models/house/a.bin");
    assert_eq!(
        resolve("./maps/my%20wood.png").unwrap(),
        "models/house/maps/my wood.png"
    );
    assert_eq!(resolve("../../wood.png").unwrap(), "wood.png");
    for uri in [
        "../../../secret",
        "%2e%2e/../../secret",
        "/etc/passwd",
        "%2Fetc/passwd",
        "http://x/y",
        "file:a",
        "C:\\a",
        "a\\..\\b",
        "",
        "../..",
        "a%2",
        "a%zz",
        "a%00",
        "%ff",
    ] {
        assert!(resolve(uri).is_err(), "{uri}");
    }
}

#[test]
fn gltf_reads_files_beside_it_and_data_in_its_text() {
    let b = square();
    let text = |uri: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{},"uri":"{uri}"}}],
            "bufferViews":[{}],"accessors":[{}],{MESH},"nodes":[{{"mesh":0}}]}}"#,
            b.data.len(),
            b.views.join(","),
            b.accessors.join(",")
        )
    };
    let mut asked = Vec::new();
    let mut read_file = |uri: &str| {
        asked.push(uri.to_string());
        Ok(b.data.clone())
    };
    let outside = parse_gltf(text("a.bin").as_bytes(), &mut read_file).unwrap();
    assert_eq!(asked, ["a.bin"]);
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let encode = |group: &[u8]| {
        let bits = group.iter().fold(0u32, |b, v| b << 8 | *v as u32) << (8 * (3 - group.len()));
        let digit = |i: usize| match i <= group.len() {
            true => digits[(bits >> (18 - 6 * i) & 63) as usize] as char,
            false => '=',
        };
        [0, 1, 2, 3].map(digit)
    };
    let data: String = b.data.chunks(3).flat_map(encode).collect();
    let uri = format!("data:application/octet-stream;base64,{data}");
    assert_eq!(read(text(&uri).as_bytes()).unwrap(), outside);
    assert!(
        read(text("data:,abc").as_bytes())
            .unwrap_err()
            .contains("base64")
    );
    assert!(
        read(text("data:x;base64,A*==").as_bytes())
            .unwrap_err()
            .contains("base64")
    );
    assert!(
        read(text("data:x;base64,AAAA").as_bytes())
            .unwrap_err()
            .contains("less than")
    );
}

/// The square on two joints, the second of which goes up in one second and comes back.
fn skinned(change: impl Fn(String) -> String) -> Vec<u8> {
    let mut b = square();
    let joints = b.accessor(&[0, 1, 0, 0].repeat(4), 4, BYTE, "VEC4");
    let shares: Vec<u8> = [
        [255, 0, 0, 0],
        [255, 0, 0, 0],
        [0, 255, 0, 0],
        [51, 51, 0, 0],
    ]
    .concat();
    let weights = b.accessor(&shares, 4, BYTE, "VEC4");
    let mut binds = Mat4::IDENTITY.to_cols_array().to_vec();
    binds.extend(
        Mat4::from_trs(Vec3::new(0.0, -1.0, 0.0), Quat::IDENTITY, Vec3::ONE).to_cols_array(),
    );
    let binds = b.floats(&binds, "MAT4");
    let times = b.floats(&[0.0, 1.0, 2.0], "SCALAR");
    let moves = b.floats(&[0.0, 1.0, 0.0, 0.0, 3.0, 0.0, 0.0, 1.0, 0.0], "VEC3");
    let turns: Vec<u8> = [0, 0, 0, i16::MAX]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let turns = b.accessor(&turns.repeat(9), 9, 5122, "VEC4");
    b.glb(&change(format!(
        r#""meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"JOINTS_0":{joints},"WEIGHTS_0":{weights}}},"indices":1}}]}}],
        "nodes":[{{"mesh":0,"skin":0,"translation":[50,0,0]}},{{"children":[2],"translation":[0,0,4]}},{{"translation":[0,2,0]}}],
        "skins":[{{"joints":[1,2],"inverseBindMatrices":{binds}}}],
        "animations":[{{"name":"Jump","samplers":[
            {{"input":{times},"output":{moves}}},
            {{"input":{times},"output":{turns},"interpolation":"CUBICSPLINE"}}],
          "channels":[
            {{"sampler":0,"target":{{"node":2,"path":"translation"}}}},
            {{"sampler":1,"target":{{"node":1,"path":"rotation"}}}}]}},
          {{"channels":[{{"sampler":0,"target":{{"path":"translation"}}}}],"samplers":[]}}]"#
    )))
}

#[test]
fn gltf_reads_skins_and_animations() {
    let model = read(&skinned(|s| s)).unwrap();
    let mesh = &model.parts[0].mesh;
    assert_eq!(mesh.joints[2], [0, 1, 0, 0]);
    assert_eq!(mesh.weights[3], [0.5, 0.5, 0.0, 0.0]);
    assert_eq!(model.skins[0].joints, [1, 2]);
    assert_eq!(
        model.skins[0].inverse_binds[1].cols[3],
        [0.0, -1.0, 0.0, 1.0]
    );
    let [jump, still] = &model.animations[..] else {
        panic!("two animations")
    };
    assert_eq!((&jump.name[..], jump.duration), ("Jump", 2.0));
    assert_eq!(
        (&still.name[..], still.duration, still.channels.len()),
        ("animation", 0.0, 0)
    );
    let [moves, turns] = &jump.channels[..] else {
        panic!("two channels")
    };
    assert_eq!((moves.node, moves.property), (2, Property::Translation));
    assert_eq!(
        (moves.interpolation, &moves.times[..]),
        (Interpolation::Linear, &[0.0, 1.0, 2.0][..])
    );
    assert_eq!(moves.values[1], [0.0, 3.0, 0.0, 0.0]);
    assert_eq!(
        (turns.interpolation, turns.values.len()),
        (Interpolation::Cubic, 9)
    );
    assert_eq!(turns.values[0], [0.0, 0.0, 0.0, 1.0]);
    assert!(model.notes.is_empty(), "{:?}", model.notes);

    // The joints carry the mesh; the place of its own node means nothing.
    let baked = &model.baked()[0].mesh.positions;
    assert_eq!(baked[1], [1.0, 0.0, 4.0]);
    assert_eq!(baked[2], [1.0, 2.0, 4.0]);
    assert_eq!(baked[3], [0.0, 1.5, 4.0]);
}

#[test]
fn gltf_refuses_broken_skins_and_animations() {
    for (from, to, why) in [
        (r#""joints":[1,2]"#, r#""joints":[1,1]"#, "twice"),
        (r#""joints":[1,2]"#, r#""joints":[1,9]"#, "unknown"),
        (r#""joints":[1,2]"#, r#""joints":[]"#, "joints"),
        (r#""joints":[1,2]"#, r#""joints":[1]"#, "one matrix"),
        (
            r#""joints":[1,2],"inverseBindMatrices":4"#,
            r#""joints":[1]"#,
            "unknown joint",
        ),
        (r#""skin":0"#, r#""skin":3"#, "no skin"),
        (r#","WEIGHTS_0":3"#, "", "joints without weights"),
        (r#""node":2"#, r#""node":3"#, "no node 3"),
        (r#""path":"rotation""#, r#""path":"twist""#, "property"),
        (
            r#""node":2,"path":"translation""#,
            r#""node":1,"path":"rotation""#,
            "cannot be",
        ),
        (r#""CUBICSPLINE""#, r#""LINEAR""#, "per key"),
        (r#""CUBICSPLINE""#, r#""BENT""#, "interpolation"),
        (
            r#""sampler":1,"target":{"node":1,"path":"rotation"}"#,
            r#""sampler":0,"target":{"node":2,"path":"translation"}"#,
            "two channels",
        ),
        (r#""sampler":1"#, r#""sampler":5"#, "sampler"),
        (r#""input":5"#, r#""input":0"#, "cannot be"),
    ] {
        let bytes = skinned(|s| {
            assert!(s.contains(from), "{from}");
            s.replacen(from, to, 1)
        });
        let error = read(&bytes).map(|_| ()).unwrap_err();
        assert!(error.contains(why), "{why}: {error}");
    }
    let good = skinned(|s| s);
    let ones = [1.0f32, 2.0].map(f32::to_le_bytes).concat();
    let twos = [2.0f32, 1.0].map(f32::to_le_bytes).concat();
    for (from, to, why) in [
        (&[51, 51, 0, 0][..], &[0; 4][..], "without weight"),
        (&ones, &twos, "do not grow"),
    ] {
        let at = good.windows(from.len()).position(|w| w == from).unwrap();
        let mut bytes = good.clone();
        bytes[at..at + to.len()].copy_from_slice(to);
        let error = read(&bytes).map(|_| ()).unwrap_err();
        assert!(error.contains(why), "{why}: {error}");
    }
}

fn settings(text: &str) -> Result<ImportSettings, String> {
    ImportSettings::parse(format!(r#"{{"version":1{text}}}"#).as_bytes())
}

fn applied(bytes: &[u8], text: &str) -> ModelData {
    let mut model = read(bytes).unwrap();
    settings(text).unwrap().apply(&mut model);
    model
}

#[test]
fn sidecar_replaces_the_sampler() {
    let bytes = textured(r#""magFilter":9728,"wrapS":33648"#, "");
    let sampler = |text| applied(&bytes, text).materials[0].sampler;
    let plain = Sampler {
        wrap: [Wrap::Clamp; 2],
        ..Sampler::default()
    };
    assert_eq!(sampler(""), plain);
    let sharp = Sampler {
        linear_mag: false,
        linear_min: false,
        linear_mip: false,
        mips: false,
        ..plain
    };
    assert_eq!(
        sampler(r#","texture_linear":false,"texture_mips":false"#),
        sharp
    );
    let far = Sampler {
        wrap: [Wrap::Repeat; 2],
        anisotropy: 8,
        ..plain
    };
    assert_eq!(
        sampler(r#","texture_wrap":"repeat","texture_anisotropy":8"#),
        far
    );
}

#[test]
fn sidecar_moves_the_whole_tree() {
    let near = |a: &[f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    // What is baked comes out the same whether the change is made before or after it.
    let turned = r#"[{"mesh":0,"translation":[1,2,3],"rotation":[0.6,0,0,0.8],"scale":[1,2,3]},
        {"children":[0],"translation":[0,1,0],"rotation":[0,0.8,0,0.6]}]"#;
    let plain = square().glb(&format!(r#"{MESH},"nodes":{turned}"#));
    for bytes in [plain, skinned(|s| s)] {
        let before = read(&bytes).unwrap().baked();
        let after = applied(&bytes, r#","swap_yz":true,"uniform_scale":2"#).baked();
        for (a, b) in after[0]
            .mesh
            .positions
            .iter()
            .zip(&before[0].mesh.positions)
        {
            assert!(
                near(a, [2.0 * b[0], 2.0 * b[2], -2.0 * b[1]]),
                "{a:?} {b:?}"
            );
        }
    }
    let jump = &applied(&skinned(|s| s), r#","swap_yz":true"#).animations[0];
    assert_eq!(jump.channels[0].values[1], [0.0, 0.0, -3.0, 0.0]);

    let model = applied(&textured("", ""), r#","flip_v":true,"normals":"calculate""#);
    assert_eq!(model.parts[0].mesh.uvs[0], [0.0, 0.0]);
    assert_eq!(model.parts[0].mesh.normals, [[0.0, 0.0, 1.0]; 4]);
}

#[test]
fn sidecar_rejects_bad_values() {
    for text in [
        r#","uniform_scale":0"#,
        r#","uniform_scale":1001"#,
        r#","uniform_scale":"1""#,
        r#","swap_yz":1"#,
        r#","normals":"guess""#,
        r#","texture_wrap":"tile""#,
        r#","texture_anisotropy":17"#,
        r#","texture_anisotropy":1.5"#,
        r#","texture_anisotropy":2,"texture_mips":false"#,
        r#","texture_anisotropy":2,"texture_linear":false"#,
        r#","texture_scale":1"#,
        r#","color":1"#,
        r#","materials":[]"#,
        r#","materials":{"a":{}}"#,
        r#","materials":{"a":{"color":1}}"#,
        r#","materials":{"a":{"mips":true}}"#,
        r#","materials":{"":{"texture_mips":true}}"#,
        r#","materials":{"a/b":{"texture_mips":true}}"#,
        r#","materials":{" a":{"texture_mips":true}}"#,
        r#","materials":{"a  b":{"texture_mips":true}}"#,
        r#","materials":{"a":{"texture_anisotropy":4,"texture_mips":false}}"#,
    ] {
        assert!(settings(text).is_err(), "{text}");
    }
    assert!(
        ImportSettings::parse(b"{}")
            .unwrap_err()
            .contains("version")
    );
    assert!(ImportSettings::parse(br#"{"version":2}"#).is_err());
    assert!(
        ImportSettings::parse(&[b' '; 4097])
            .unwrap_err()
            .contains("4096")
    );
    let entries = |n: usize| {
        let entry = |i| format!(r#""m{i}":{{"texture_mips":true}}"#);
        let all: Vec<_> = (0..n).map(entry).collect();
        settings(&format!(r#","materials":{{{}}}"#, all.join(",")))
    };
    assert!(entries(32).is_ok());
    assert!(entries(33).is_err());
}

#[test]
fn material_override_inherits_unset_fields() {
    let text = r#","texture_wrap":"mirror","texture_anisotropy":4,
        "materials":{"Old wood":{"texture_wrap":"repeat"},
        "material#1":{"texture_linear":false,"texture_anisotropy":1}}"#;
    let model = applied(&textured("", ""), text);
    let all = Sampler {
        wrap: [Wrap::Mirror; 2],
        anisotropy: 4,
        ..Sampler::default()
    };
    assert_eq!(
        model.materials[0].sampler,
        Sampler {
            wrap: [Wrap::Repeat; 2],
            ..all
        }
    );
    let second = model.materials[1].sampler;
    assert_eq!(
        (second.wrap, second.anisotropy, second.mips),
        (all.wrap, 1, true)
    );
    assert!(!second.linear_mag && !second.linear_mip);
    assert_eq!(model.materials[2].sampler, all);
}

/// Two sides of a ridge in two materials, whose edge is at x = 0.
fn ridge(normals: bool) -> Vec<u8> {
    let mut b = Builder::default();
    let mut side = |x: f32| {
        let mut corners = [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [x, 0.0, 0.0]];
        if x < 0.0 {
            corners.swap(0, 1);
        }
        let mut has = format!(r#""POSITION":{}"#, b.floats(corners.as_flattened(), "VEC3"));
        if normals && x < 0.0 {
            let up = b.floats(&[0.0, 1.0, 0.0].repeat(3), "VEC3");
            has += &format!(r#","NORMAL":{up}"#);
        }
        format!(r#"{{"attributes":{{{has}}}}}"#)
    };
    let sides = [side(-1.0), side(1.0)].join(",");
    b.glb(&format!(
        r#""meshes":[{{"primitives":[{sides}]}}],"nodes":[{{"mesh":0}}]"#
    ))
}

#[test]
fn missing_normals_are_smooth_across_the_parts_of_a_mesh() {
    let load = |bytes: Vec<u8>, settings: Option<&str>| {
        let mut files = std::collections::BTreeMap::from([("a.glb".to_string(), bytes)]);
        if let Some(text) = settings {
            files.insert("a.glb.import.json".into(), text.into());
        }
        let mut server = crate::AssetServer::new(Box::new(std::rc::Rc::new(files)));
        let handle = server.load_model("a.glb").unwrap();
        let parts = &server.models.get(handle).unwrap().parts;
        [0, 1].map(|i| parts[i].mesh.normals.first().copied().unwrap_or_default())
    };
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    let up = [0.0, 1.0, 0.0];
    let slope = 0.5f32.sqrt();
    let got = load(ridge(false), None);
    assert!(got.iter().all(|n| near(*n, up)), "{got:?}");
    // What the file tells stays, also beside a part that tells nothing.
    let got = load(ridge(true), None);
    assert!(got.iter().all(|n| near(*n, up)), "{got:?}");
    let calculate = r#"{"version":1,"normals":"calculate","swap_yz":true}"#;
    let got = load(ridge(true), Some(calculate));
    assert!(got.iter().all(|n| near(*n, [0.0, 0.0, -1.0])), "{got:?}");
    // One side alone looks where its triangle does.
    let model = read(&ridge(false)).unwrap();
    let mut mesh = model.parts[1].mesh.clone();
    mesh.smooth();
    assert!(near(mesh.normals[0], [slope, slope, 0.0]), "{mesh:?}");
}

#[test]
fn small_places_keep_normals() {
    let mut b = square();
    let normals = b.floats(&[0.0, 0.0, 1.0].repeat(4), "VEC3");
    let small = r#""scale":[0.001,0.001,0.001]"#;
    let model = read(&b.glb(&format!(
        r#""meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":{normals}}},"indices":1}}]}}],
        "nodes":[{{{small},"children":[1]}},{{{small},"mesh":0}}]"#
    )))
    .unwrap();
    assert_eq!(model.baked()[0].mesh.normals, [[0.0, 0.0, 1.0]; 4]);
}

#[test]
fn places_beyond_all_numbers_are_refused() {
    let far = |scale: &str| {
        let node = |rest: &str| format!(r#"{{"scale":[{scale},1,1]{rest}}}"#);
        let nodes = [node(r#","children":[1]"#), node(r#","mesh":0"#)].join(",");
        read(&square().glb(&format!(r#"{MESH},"nodes":[{nodes}]"#)))
    };
    assert!(far("1e10").is_ok());
    assert!(far("1e30").unwrap_err().contains("too large"));
}

#[test]
fn joints_that_mirror_turn_the_triangles_round() {
    let mirror = |s: String| s.replacen(r#""translation":[0,0,4]"#, r#""scale":[-1,1,1]"#, 1);
    let model = read(&skinned(mirror)).unwrap();
    assert_eq!(model.baked()[0].mesh.indices[..3], [0, 2, 1]);
}

#[test]
fn random_bytes_never_panic() {
    let files: [&[u8]; 7] = [
        include_bytes!("../tests/data/baseline_420.jpg"),
        include_bytes!("../tests/data/progressive_420.jpg"),
        include_bytes!("../tests/data/restart_420.jpg"),
        include_bytes!("../tests/data/baseline_420.png"),
        include_bytes!("../tests/data/dynamic.z"),
        &textured(r#""wrapS":33071"#, ""),
        &skinned(|s| s),
    ];
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut random = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 16) as usize % below
    };
    let (mut read_well, mut deep) = (0, 0);
    for round in 0..20_000 {
        let kind = round % files.len();
        let mut bytes = files[kind].to_vec();
        for _ in 0..1 + random(4) {
            let at = random(bytes.len());
            match random(5) {
                0 => bytes[at] ^= 1 << random(8),
                1 => bytes[at] = random(256) as u8,
                2 => bytes[at] = [0, 0xFF][random(2)],
                // Digits make other numbers, but still a text that can be read.
                3 => {
                    let digits: Vec<_> = (0..bytes.len())
                        .filter(|&i| bytes[i].is_ascii_digit())
                        .collect();
                    if !digits.is_empty() {
                        bytes[digits[random(digits.len())]] = b'0' + random(10) as u8;
                    }
                }
                _ if random(8) == 0 => bytes.truncate(at + 1),
                _ => {}
            }
        }
        let is_read = match kind {
            0..=3 => {
                if kind == 3 {
                    repair(&mut bytes);
                }
                decode_within(&bytes, 256, 1 << 20).is_ok()
            }
            4 => crate::inflate::inflate_zlib(&bytes, 7_000 + random(9_000)).is_ok(),
            _ => match read(&bytes) {
                Ok(mut model) => {
                    settings(r#","swap_yz":true,"normals":"calculate""#)
                        .unwrap()
                        .apply(&mut model);
                    deep += model.baked().len();
                    true
                }
                Err(_) => false,
            },
        };
        read_well += is_read as usize;
    }
    // Enough of them get past the first check.
    assert!(read_well > 2_000 && deep > 500, "{read_well} {deep}");
}

/// Makes the checksums of a PNG right again, which would hide everything behind them.
fn repair(png: &mut [u8]) {
    let mut at = 8;
    while let Some(head) = png.get(at..at + 4) {
        let len = u32::from_be_bytes([0, 1, 2, 3].map(|i| head[i])) as usize;
        let end = at.saturating_add(8).saturating_add(len);
        let Some(body) = png.get(at + 4..end) else {
            return;
        };
        let sum = crc32(body).to_be_bytes();
        let Some(place) = png.get_mut(end..end + 4) else {
            return;
        };
        place.copy_from_slice(&sum);
        at = end + 4;
    }
}
