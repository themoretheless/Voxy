//! Model files and pictures on their way to the screen, read back pixel by pixel.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use v2_assets::{decode_image, parse_gltf};
use v2_ecs::{
    Camera3D, DirectionalLight, Entity, JsonValue, MaterialSource, MeshRenderer, Name, Parent,
    TransformComponent, World, parse_json, to_json_string,
};
use v2_editor::{EditorState, McpServer};
use v2_math::{Color, DVec3, Quat, Vec2, Vec3};
use v2_physics::{CollisionMesh, MeshCollider};
use v2_render::{builtin_mesh, encode_png_rgba};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, InputState, MouseBtn, SceneDocument,
    capture_frame, load_game,
};
use v2_sandbox_game::{SIGNPOST, SandboxGame};
use v2_world::VoxelWorld;

const SIZE: u32 = 200;

/// Triangles of one material. What a file does not have is empty.
#[derive(Clone, Default)]
struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    material: Option<usize>,
}

impl Shape {
    /// Faces +z with `half` of its size to each side, without anything but places and uvs.
    fn quad(x: f32, half: f32) -> Self {
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0f32]];
        Self {
            positions: corners.map(|[a, b]| [x + a * half, b * half, 0.0]).to_vec(),
            uvs: corners
                .map(|[a, b]| [a * 0.5 + 0.5, 0.5 - b * 0.5])
                .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
            ..Self::default()
        }
    }

    fn colored(self, color: [f32; 4]) -> Self {
        let colors = vec![color; self.positions.len()];
        Self { colors, ..self }
    }

    fn with(self, material: usize) -> Self {
        let material = Some(material);
        Self { material, ..self }
    }

    fn cuboid(&mut self, min: [f32; 3], max: [f32; 3], color: impl Fn(f32) -> [f32; 4]) {
        let (vertices, indices) = builtin_mesh("cube").unwrap();
        let base = self.positions.len() as u32;
        for v in vertices {
            let at = [0, 1, 2].map(|i| min[i] + (v.pos[i] + 0.5) * (max[i] - min[i]));
            self.positions.push(at);
            self.normals.push(v.normal);
            self.uvs.push(v.uv);
            self.colors.push(color(at[1]));
        }
        self.indices.extend(indices.iter().map(|i| base + i));
    }
}

/// Writes a `.glb` out of its meshes, pictures and the JSON of everything else.
fn glb(meshes: &[&[Shape]], pictures: &[Vec<u8>], rest: &str) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut written) = (Vec::new(), Vec::new(), Vec::new());
    let mut view = |bytes: &[u8]| {
        let (at, size) = (bin.len(), bytes.len());
        bin.extend_from_slice(bytes);
        bin.resize(bin.len().next_multiple_of(4), 0);
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{at},"byteLength":{size}}}"#
        ));
        views.len() - 1
    };
    let floats = |values: &mut dyn Iterator<Item = f32>| -> Vec<u8> {
        values.flat_map(f32::to_le_bytes).collect()
    };
    for shapes in meshes {
        let mut parts = Vec::new();
        for s in *shapes {
            let mut add = |bytes: &[u8], count: usize, what: &str| {
                let view = view(bytes);
                let accessor = format!(r#"{{"bufferView":{view},"count":{count},{what}}}"#);
                accessors.push(accessor);
                accessors.len() - 1
            };
            let float = |n: u32| format!(r#""componentType":5126,"type":"VEC{n}""#);
            let count = s.positions.len();
            let places = floats(&mut s.positions.iter().flatten().copied());
            let edge = |pick: fn(f32, f32) -> f32| {
                let ends = s.positions.iter().copied();
                ends.reduce(|a, b| [0, 1, 2].map(|i| pick(a[i], b[i])))
                    .unwrap()
            };
            let (min, max) = (edge(f32::min), edge(f32::max));
            let what = format!(r#"{},"min":{min:?},"max":{max:?}"#, float(3));
            let mut has = format!(r#""POSITION":{}"#, add(&places, count, &what));
            if !s.normals.is_empty() {
                let bytes = floats(&mut s.normals.iter().flatten().copied());
                has += &format!(r#","NORMAL":{}"#, add(&bytes, count, &float(3)));
            }
            if !s.uvs.is_empty() {
                let bytes = floats(&mut s.uvs.iter().flatten().copied());
                has += &format!(r#","TEXCOORD_0":{}"#, add(&bytes, count, &float(2)));
            }
            if !s.colors.is_empty() {
                let shares = s.colors.iter().flatten();
                let shares = shares.map(|c| (c * 65535.0).round() as u16);
                let bytes: Vec<u8> = shares.flat_map(u16::to_le_bytes).collect();
                let what = r#""componentType":5123,"normalized":true,"type":"VEC4""#;
                has += &format!(r#","COLOR_0":{}"#, add(&bytes, count, what));
            }
            let corners: Vec<u8> = s
                .indices
                .iter()
                .flat_map(|&i| (i as u16).to_le_bytes())
                .collect();
            let what = r#""componentType":5123,"type":"SCALAR""#;
            let indices = add(&corners, s.indices.len(), what);
            let material = s
                .material
                .map_or(String::new(), |m| format!(r#","material":{m}"#));
            parts.push(format!(
                r#"{{"attributes":{{{has}}},"indices":{indices}{material}}}"#
            ));
        }
        written.push(format!(r#"{{"primitives":[{}]}}"#, parts.join(",")));
    }
    let images: Vec<_> = pictures
        .iter()
        .map(|png| format!(r#"{{"bufferView":{},"mimeType":"image/png"}}"#, view(png)))
        .collect();
    let images = match images.len() {
        0 => String::new(),
        _ => format!(r#""images":[{}],"#, images.join(",")),
    };
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{}],"accessors":[{}],"meshes":[{}],{images}{rest}}}"#,
        bin.len(),
        views.join(","),
        accessors.join(","),
        written.join(",")
    );
    while !json.len().is_multiple_of(4) {
        json.push(' ');
    }
    let words = |v: &[usize]| -> Vec<u8> {
        let words = v.iter().map(|&w| w as u32);
        words.flat_map(u32::to_le_bytes).collect()
    };
    let size = 28 + json.len() + bin.len();
    [
        &b"glTF"[..],
        &words(&[2, size, json.len()]),
        b"JSON",
        json.as_bytes(),
        &words(&[bin.len()]),
        b"BIN\0",
        &bin,
    ]
    .concat()
}

const ONE_NODE: &str = r#""nodes":[{"mesh":0}]"#;

fn png(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    encode_png_rgba(width, height, pixels.as_flattened()).unwrap()
}

/// What a share of light looks like as a byte of a picture.
fn shown(linear: f32) -> i32 {
    let c = match linear <= 0.0031308 {
        true => linear * 12.92,
        false => 1.055 * linear.powf(1.0 / 2.4) - 0.055,
    };
    (c * 255.0).round() as i32
}

type Pixel = [i32; 3];

fn assert_near(got: Pixel, wanted: Pixel, by: i32) {
    let near = (0..3).all(|i| (got[i] - wanted[i]).abs() <= by);
    assert!(near, "{got:?} instead of {wanted:?}");
}

fn sum(p: Pixel) -> i32 {
    p.iter().sum()
}

/// An empty world with a sun from behind the camera, which looks at the origin along -z.
struct Studio {
    ctx: EngineContext,
    game: EngineRuntime,
    camera: Entity,
    sun: Entity,
}

struct Picture(Vec<u8>);

impl Picture {
    /// `x` and `y` go from -1 to 1, to the right and up.
    fn at(&self, x: f32, y: f32) -> Pixel {
        let to = |v: f32| ((v * 0.5 + 0.5) * SIZE as f32) as usize;
        let at = 4 * (to(-y) * SIZE as usize + to(x));
        [0, 1, 2].map(|i| self.0[at + i] as i32)
    }

    fn difference(&self, other: &Self) -> f32 {
        let pairs = self.0.iter().zip(&other.0);
        let sum: u32 = pairs.map(|(a, b)| a.abs_diff(*b) as u32).sum();
        sum as f32 / self.0.len() as f32
    }

    /// For a look by eye: set `VOXY_V2_PICTURES` to a folder.
    fn keep(&self, name: &str) {
        if let Some(dir) = std::env::var_os("VOXY_V2_PICTURES") {
            let bytes = encode_png_rgba(SIZE, SIZE, &self.0).unwrap();
            fs::write(Path::new(&dir).join(format!("{name}.png")), bytes).unwrap();
        }
    }
}

impl Studio {
    fn new(files: &[(&str, Vec<u8>)]) -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        let files = files.iter().map(|(name, b)| (name.to_string(), b.clone()));
        let files: BTreeMap<String, Vec<u8>> = files.collect();
        ctx.set_asset_source(Box::new(Rc::new(files)));
        let mut game = EngineRuntime::new(&ctx).unwrap();
        let world = &mut game.world;
        let camera = world.spawn();
        let place = TransformComponent::from_position(DVec3::new(0.0, 0.0, 3.0));
        world.insert(camera, place);
        let eye = Camera3D {
            fov_deg: 53.130_1, // 1.5 m to each side at the origin
            active: true,
            ..Camera3D::default()
        };
        world.insert(camera, eye);
        let sun = world.spawn();
        let light = DirectionalLight {
            direction: Vec3::new(0.0, 0.2, 1.0),
            cast_shadows: false,
            ..DirectionalLight::default()
        };
        world.insert(sun, light);
        Self {
            ctx,
            game,
            camera,
            sun,
        }
    }

    fn add(&mut self, place: TransformComponent, look: MeshRenderer) -> Entity {
        let e = self.game.world.spawn();
        self.game.world.insert(e, place);
        self.game.world.insert(e, look);
        e
    }

    /// Shows it as it is, without light.
    fn show(&mut self, mesh: &str) -> Entity {
        self.add(TransformComponent::default(), plain(mesh))
    }

    fn look(&mut self, e: Entity) -> &mut MeshRenderer {
        self.game.world.get_mut::<MeshRenderer>(e).unwrap()
    }

    fn place(&mut self, e: Entity) -> &mut TransformComponent {
        self.game.world.get_mut::<TransformComponent>(e).unwrap()
    }

    fn light(&mut self) -> &mut DirectionalLight {
        self.game
            .world
            .get_mut::<DirectionalLight>(self.sun)
            .unwrap()
    }

    fn try_picture(&mut self) -> Picture {
        Picture(
            capture_frame(&mut self.ctx, &mut self.game, None, SIZE, SIZE)
                .unwrap()
                .0,
        )
    }

    fn picture(&mut self) -> Picture {
        let picture = self.try_picture();
        assert_eq!(self.ctx.asset_error(), None);
        picture
    }
}

fn plain(mesh: &str) -> MeshRenderer {
    MeshRenderer {
        lit: false,
        ..white(mesh)
    }
}

fn white(mesh: &str) -> MeshRenderer {
    MeshRenderer {
        mesh: mesh.into(),
        base_color: Color::WHITE,
        ..MeshRenderer::default()
    }
}

#[test]
fn vertex_colours_reach_the_picture() {
    let (left, right) = ([0.2, 0.02, 0.6, 1.0], [0.9, 0.5, 0.0, 1.0]);
    let shapes = [
        Shape::quad(-0.75, 0.7).colored(left),
        Shape::quad(0.75, 0.7).colored(right),
    ];
    // A dark ramp of many narrow strips shows whether colours are stored finely enough.
    let mut ramp = Shape::default();
    let strips = 60;
    for i in 0..=strips {
        let t = i as f32 / strips as f32;
        for y in [-1.0, 1.0] {
            ramp.positions.push([t * 2.8 - 1.4, y, 0.0]);
            ramp.colors.push([t * 0.02, t * 0.02, t * 0.02, 1.0]);
        }
        if i < strips {
            let a = 2 * i as u32;
            ramp.indices.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
        }
    }
    let files = [
        ("two.glb", glb(&[&shapes], &[], ONE_NODE)),
        ("ramp.glb", glb(&[&[ramp]], &[], ONE_NODE)),
    ];
    let mut studio = Studio::new(&files);
    let e = studio.show("two.glb");
    let picture = studio.picture();
    let wanted = |c: [f32; 4]| [shown(c[0]), shown(c[1]), shown(c[2])];
    assert_near(picture.at(-0.5, 0.0), wanted(left), 3);
    assert_near(picture.at(0.5, 0.0), wanted(right), 3);

    studio.look(e).mesh = "ramp.glb".into();
    let picture = studio.picture();
    for i in 1..60 {
        let x = i as f32 / 30.0 - 1.0;
        let center = (((x * 0.5 + 0.5) * SIZE as f32).floor() + 0.5) / SIZE as f32 * 2.0 - 1.0;
        let t = (center * 1.5 + 1.4) / 2.8;
        if (0.0..1.0).contains(&t) {
            assert_near(picture.at(x, 0.0), [shown(t * 0.02); 3], 4);
        }
    }
}

#[test]
fn texture_times_colour_times_tint() {
    let picture = png(2, 1, &[[255, 128, 64, 255], [32, 200, 255, 255]]);
    let quad = Shape::quad(0.0, 1.0).colored([0.5, 1.0, 0.8, 1.0]).with(0);
    let rest = format!(
        r#"{ONE_NODE},"materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}},"baseColorFactor":[1,0.5,1,1]}}}}],"textures":[{{"source":0,"sampler":0}}],"samplers":[{{"magFilter":9728,"minFilter":9728}}]"#
    );
    let other = png(1, 1, &[[0, 255, 0, 255]]);
    let (quads, pictures) = ([std::slice::from_ref(&quad)], [picture]);
    let files = [
        ("a.glb", glb(&quads, &pictures, &rest)),
        (
            "soft.glb",
            glb(&quads, &pictures, &rest.replace("9728", "9729")),
        ),
        ("green.png", other),
        ("flat.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n".to_vec()),
    ];
    let mut studio = Studio::new(&files);
    let e = studio.show("a.glb");
    let tint = Color {
        r: 1.0,
        g: 0.5,
        b: 0.25,
        a: 1.0,
    };
    studio.look(e).base_color = tint;
    let linear = |byte: i32| {
        let c = byte as f32 / 255.0;
        match c <= 0.04045 {
            true => c / 12.92,
            false => ((c + 0.055) / 1.055).powf(2.4),
        }
    };
    let wanted = |texel: Pixel| {
        [
            shown(linear(texel[0]) * 0.5),
            shown(linear(texel[1]) * 0.5 * 0.5),
            shown(linear(texel[2]) * 0.8 * 0.25),
        ]
    };
    let picture = studio.picture();
    assert_near(picture.at(-0.3, 0.0), wanted([255, 128, 64]), 3);
    assert_near(picture.at(0.3, 0.0), wanted([32, 200, 255]), 3);
    studio.look(e).mesh = "soft.glb".into();
    let soft = studio.picture().at(-0.05, 0.0);
    assert!(soft[0] > 60 && soft[0] < 170, "{soft:?}");
    studio.look(e).mesh = "a.glb".into();
    // A picture of the object takes the place of that in the file and keeps the colours.
    studio.look(e).texture = "green.png".into();
    let picture = studio.picture();
    assert_near(picture.at(0.3, 0.0), wanted([0, 255, 0]), 3);
    // Also on built-in shapes.
    studio.look(e).mesh = "cube".into();
    let picture = studio.picture();
    assert_near(picture.at(0.0, 0.0), [0, shown(0.5), 0], 3);
}

#[test]
fn an_unlit_object_ignores_the_sun() {
    let mut studio = Studio::new(&[]);
    let e = studio.show("cube");
    studio.look(e).base_color = Color::hex(0x336699);
    let mut views = Vec::new();
    for lit in [false, true] {
        for intensity in [0.0, 6.0] {
            studio.look(e).lit = lit;
            studio.light().intensity = intensity;
            views.push(studio.picture().at(0.0, 0.0));
        }
    }
    assert_near(views[0], [0x33, 0x66, 0x99], 3);
    assert_eq!(views[0], views[1]);
    assert!(sum(views[3]) - sum(views[2]) > 60, "{views:?}");
}

#[test]
fn a_material_can_glow() {
    let quad = [Shape::quad(0.0, 1.0).with(0)];
    let rest = format!(
        r#"{ONE_NODE},"materials":[{{"emissiveFactor":[0,0.5,0],"pbrMetallicRoughness":{{"baseColorFactor":[0,0,0,1]}}}}]"#
    );
    let mut studio = Studio::new(&[("glow.glb", glb(&[&quad], &[], &rest))]);
    let e = studio.add(TransformComponent::default(), white("glow.glb"));
    let [r, g, b] = studio.picture().at(0.0, 0.0);
    assert!(g > r + 100 && g > b + 100, "{r} {g} {b}");
    studio.look(e).material = MaterialSource::Own;
    let own = studio.picture().at(0.0, 0.0);
    assert!((own[1] - own[0]).abs() < 10, "{own:?}");
    studio.look(e).emissive = Vec3::new(0.0, 0.0, 0.5);
    let blue = studio.picture().at(0.0, 0.0);
    assert!(blue[2] > 100, "{blue:?}");
}

#[test]
fn normals_survive_uneven_scale() {
    let (vertices, indices) = builtin_mesh("sphere").unwrap();
    let scale = Vec3::new(0.5, 2.0, 0.5);
    let ellipsoid = Shape {
        positions: vertices
            .iter()
            .map(|v| (Vec3::from(v.pos) * scale).to_array())
            .collect(),
        normals: vertices
            .iter()
            .map(|v| {
                let n = Vec3::from(v.normal);
                Vec3::new(n.x / scale.x, n.y / scale.y, n.z / scale.z).normalize()
            })
            .map(Vec3::to_array)
            .collect(),
        indices,
        ..Shape::default()
    };
    let mut studio = Studio::new(&[("egg.glb", glb(&[&[ellipsoid]], &[], ONE_NODE))]);
    studio.light().direction = Vec3::new(0.6, 0.7, 0.4);
    let turned = TransformComponent {
        rotation: Quat::from_rotation_z(0.7),
        ..TransformComponent::default()
    };
    let e = studio.add(turned, white("egg.glb"));
    let wanted = studio.picture();
    studio.look(e).mesh = "sphere".into();
    studio.place(e).scale = scale;
    let squeezed = studio.picture();
    let off = squeezed.difference(&wanted);
    assert!(off < 0.05, "{off}");
    let center = wanted.at(0.0, 0.0);
    assert!(sum(center) != sum(wanted.at(-0.12, 0.0)), "nothing to see");
}

#[test]
fn a_double_sided_leaf_is_seen_from_behind() {
    let leaf = |material: Option<usize>| Shape {
        material,
        normals: vec![[0.0, 0.0, 1.0]; 4],
        ..Shape::quad(0.0, 1.0)
    };
    let rest = format!(r#"{ONE_NODE},"materials":[{{"doubleSided":true}},{{}}]"#);
    let files = [
        ("double.glb", glb(&[&[leaf(Some(0))]], &[], &rest)),
        ("single.glb", glb(&[&[leaf(Some(1))]], &[], &rest)),
        ("bare.glb", glb(&[&[leaf(None)]], &[], ONE_NODE)),
        ("flat.glb", glb(&[&[Shape::quad(0.0, 1.0)]], &[], ONE_NODE)),
        (
            "leaf.obj",
            b"v -1 -1 0\nv 1 -1 0\nv 1 1 0\nv -1 1 0\nf 1 2 3 4\n".to_vec(),
        ),
    ];
    let mut studio = Studio::new(&files);
    let sky = studio.picture().at(0.0, 0.0);
    let e = studio.add(TransformComponent::default(), white("double.glb"));
    let mut seen = Vec::new();
    for (mesh, is_double) in [
        ("double.glb", true),
        ("single.glb", false),
        ("bare.glb", true),
        ("flat.glb", true),
        ("leaf.obj", true),
    ] {
        studio.look(e).mesh = mesh.into();
        studio.place(e).rotation = Quat::IDENTITY;
        let front = studio.picture().at(0.0, 0.0);
        assert!((sum(front) - sum(sky)).abs() > 60, "{mesh} {front:?}");
        seen.push(front);
        studio.place(e).rotation = Quat::from_rotation_y(std::f32::consts::PI);
        let back = studio.picture().at(0.0, 0.0);
        match is_double {
            // The sun shines on the side that is seen.
            true => assert_near(back, front, 2),
            false => assert_near(back, sky, 12),
        }
    }
    // It is the same whether the file tells the normals or not.
    assert_near(seen[3], seen[2], 2);
}

/// A picture whose left half is a hole.
fn half_hole() -> Vec<u8> {
    let row = [[255, 255, 255, 0]; 4].into_iter();
    let row: Vec<_> = row.chain([[255, 255, 255, 255]; 4]).collect();
    png(8, 1, &row)
}

#[test]
fn a_cutout_casts_a_cutout_shadow() {
    let quad = Shape::quad(0.0, 1.0).with(0);
    let rest = |mode: &str| {
        format!(
            r#"{ONE_NODE},"materials":[{{"doubleSided":true,"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}{mode}}}],"textures":[{{"source":0}}]"#
        )
    };
    let quads = [std::slice::from_ref(&quad)];
    let mask = |cutoff: f32| rest(&format!(r#","alphaMode":"MASK","alphaCutoff":{cutoff}"#));
    let grey: Vec<_> = [100, 200].map(|a| [255, 255, 255, a]).to_vec();
    let files = [
        ("hole.glb", glb(&quads, &[half_hole()], &mask(0.5))),
        ("plain.glb", glb(&quads, &[half_hole()], &rest(""))),
        ("grey.glb", glb(&quads, &[png(2, 1, &grey)], &mask(0.5))),
        ("low.glb", glb(&quads, &[png(2, 1, &grey)], &mask(0.2))),
    ];
    let mut studio = Studio::new(&files);
    // Seen from above: a floor, and over it a sheet that throws its shadow to the far side.
    let camera = studio.camera;
    *studio.place(camera) = TransformComponent {
        position: DVec3::new(0.0, 8.0, 0.0),
        rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        ..TransformComponent::default()
    };
    studio.light().cast_shadows = true;
    studio.light().direction = Vec3::new(0.0, 1.0, 1.0);
    let floor = TransformComponent {
        scale: Vec3::new(20.0, 1.0, 20.0),
        ..TransformComponent::default()
    };
    studio.add(floor, white("plane"));
    let sheet = TransformComponent {
        position: DVec3::new(0.0, 2.5, 1.0),
        rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        ..TransformComponent::default()
    };
    let e = studio.add(sheet, white("hole.glb"));
    // The shadow lies around z = -1.5 on the floor, where 1 m is a quarter of the half picture.
    let shadow = |p: &Picture| [-0.12, 0.12].map(|x| sum(p.at(x, 0.375)));
    let sheet = |p: &Picture| [-0.09, 0.09].map(|x| p.at(x, -0.18));
    for (mesh, has_hole) in [
        ("hole.glb", true),
        ("plain.glb", true),
        ("grey.glb", true),
        ("low.glb", false),
    ] {
        studio.look(e).mesh = mesh.into();
        let picture = studio.picture();
        picture.keep(&format!("cutout_{mesh}"));
        let ([left, right], [seen, solid]) = (shadow(&picture), sheet(&picture));
        let open = sum(picture.at(0.6, 0.375));
        assert!(open - right > 100, "{mesh}: no shadow, {open} {right}");
        assert_eq!((left - right) > 100, has_hole, "{mesh}: {left} {right}");
        let through = sum(seen) - sum(solid);
        assert_eq!(through.abs() > 3, has_hole, "{mesh}: {seen:?} {solid:?}");
    }
    let is_dark = |picture: &Picture| {
        let open = sum(picture.at(0.6, 0.375));
        shadow(picture).map(|s| open - s > 100)
    };
    assert_eq!(is_dark(&studio.picture()), [true; 2]);
    studio.look(e).cast_shadows = false;
    assert_eq!(is_dark(&studio.picture()), [false; 2]);
    studio.look(e).cast_shadows = true;
    studio.light().cast_shadows = false;
    assert_eq!(is_dark(&studio.picture()), [false; 2]);
    studio.light().cast_shadows = true;
    // A colour without any alpha hides the object with its shadow.
    studio.look(e).base_color.a = 0.0;
    assert_eq!(is_dark(&studio.picture()), [false; 2]);
}

#[test]
fn what_has_no_alpha_is_not_there() {
    let clear = Shape::quad(0.0, 1.0).colored([1.0, 0.0, 0.0, 0.0]);
    let faint = Shape::quad(0.0, 1.0).colored([1.0, 0.0, 0.0, 0.1]);
    let files = [
        ("clear.glb", glb(&[&[clear]], &[], ONE_NODE)),
        ("faint.glb", glb(&[&[faint]], &[], ONE_NODE)),
    ];
    let mut studio = Studio::new(&files);
    let sky = studio.picture().at(0.0, 0.0);
    let e = studio.show("clear.glb");
    assert_eq!(studio.picture().at(0.0, 0.0), sky);
    // There is no mixing of colours: a little is all.
    studio.look(e).mesh = "faint.glb".into();
    assert_near(studio.picture().at(0.0, 0.0), [255, 0, 0], 3);
    studio.look(e).mesh = "cube".into();
    assert_ne!(studio.picture().at(0.0, 0.0), sky);
    studio.look(e).base_color.a = 0.0;
    assert_eq!(studio.picture().at(0.0, 0.0), sky);
}

/// A red square at the left and a blue one at the right, and a node with nothing.
fn pair() -> Vec<u8> {
    let red = Shape::quad(0.0, 0.5).colored([1.0, 0.0, 0.0, 1.0]);
    let blue = Shape::quad(0.0, 0.5).colored([0.0, 0.0, 1.0, 1.0]);
    let nodes = r#""nodes":[{"name":"Both","children":[1,2]},{"name":"Red","mesh":0,"translation":[-0.8,0,0]},{"name":"Blue","mesh":1,"translation":[0.8,0,0],"scale":[1,2,1]},{"name":"Same","mesh":0,"translation":[0,0,-1]}]"#;
    glb(&[&[red], &[blue]], &[], nodes)
}

#[test]
fn one_part_of_a_model_is_drawn_alone() {
    let mut studio = Studio::new(&[("pair.glb", pair())]);
    let e = studio.show("pair.glb");
    let (red, blue) = ([255, 0, 0], [0, 0, 255]);
    let whole = studio.picture();
    assert_near(whole.at(-0.6, 0.0), red, 3);
    assert_near(whole.at(0.55, 0.5), blue, 3);
    // A node is shown in its own space.
    studio.look(e).mesh = "pair.glb#2".into();
    let part = studio.picture();
    assert_near(part.at(0.0, 0.0), blue, 3);
    let sky = part.at(0.55, 0.0);
    assert_ne!(sky, blue);
    studio.look(e).mesh = "pair.glb#0".into();
    assert_near(studio.picture().at(0.0, 0.0), sky, 12);
    let problem = |studio: &mut Studio| {
        // What is no longer in use is forgotten after two rounds.
        studio.ctx.poll_assets();
        studio.ctx.poll_assets();
        studio.try_picture();
        studio.ctx.asset_error().map(str::to_string)
    };
    studio.look(e).mesh = "pair.glb#9".into();
    let error = problem(&mut studio).unwrap();
    assert!(error.contains("no node 9"), "{error}");
    studio.look(e).mesh = "pair.glb#1".into();
    assert_eq!(problem(&mut studio), None);
    // Colliders name parts in the same way.
    for (mesh, count) in [("", 2), ("pair.glb", 6)] {
        let mesh = mesh.into();
        let collider = MeshCollider {
            mesh,
            ..MeshCollider::default()
        };
        studio.game.world.insert(e, collider);
        studio.picture();
        let solid = studio.game.world.get::<CollisionMesh>(e).unwrap();
        assert_eq!(solid.0.triangle_count(), count);
    }
}

#[test]
fn equal_objects_are_drawn_at_once() {
    let mut studio = Studio::new(&[("pair.glb", pair())]);
    let draws = |studio: &mut Studio| {
        studio.picture();
        studio.game.last_stats.mesh_draws
    };
    for i in 0..40 {
        if i == 20 {
            studio.show("cube");
        }
        let place = TransformComponent::from_position(DVec3::new(i as f64, 0.0, -9.0));
        let look = MeshRenderer {
            cast_shadows: i % 2 == 0,
            base_color: Color::hex(0x010101 * i),
            ..white(["pair.glb#1", "pair.glb#3"][i as usize % 2])
        };
        studio.add(place, look);
    }
    assert_eq!(draws(&mut studio), 2);
    // Seventy more do not fit where the others were.
    for i in 0..70 {
        let place = TransformComponent::from_position(DVec3::new(i as f64, 0.0, -9.0));
        studio.add(place, white("cube"));
    }
    assert_eq!(draws(&mut studio), 2);
}

#[test]
fn the_file_or_the_object_tells_how_metallic_it_is() {
    let quad = Shape {
        normals: vec![[0.0, 0.0, 1.0]; 4],
        ..Shape::quad(0.0, 1.0)
    };
    let rest = format!(
        r#"{ONE_NODE},"materials":[{{"pbrMetallicRoughness":{{"metallicFactor":0.9,"roughnessFactor":0.3}},"emissiveFactor":[0.3,0,0]}}]"#
    );
    let files = [
        ("metal.glb", glb(&[&[quad.clone().with(0)]], &[], &rest)),
        ("bare.glb", glb(&[&[quad]], &[], ONE_NODE)),
    ];
    let mut studio = Studio::new(&files);
    studio.light().intensity = 0.5;
    let e = studio.add(TransformComponent::default(), white("metal.glb"));
    let mut view = |mesh: &str, material, [metallic, roughness, glow]: [f32; 3]| {
        *studio.look(e) = MeshRenderer {
            material,
            metallic,
            roughness,
            emissive: Vec3::new(glow, 0.0, 0.0),
            ..white(mesh)
        };
        studio.picture().at(0.3, 0.3)
    };
    use MaterialSource::{Model, Own};
    let (dull, metal) = ([0.0, 0.8, 0.0], [0.9, 0.3, 0.3]);
    let as_metal = view("bare.glb", Own, metal);
    let as_dull = view("bare.glb", Own, dull);
    assert!((sum(as_metal) - sum(as_dull)).abs() > 20);
    assert_eq!(view("metal.glb", Model, dull), as_metal);
    assert_eq!(view("metal.glb", Own, dull), as_dull);
    // Without a material the file has nothing to tell.
    assert_eq!(view("bare.glb", Model, metal), as_metal);
}

#[test]
fn the_png_writer_and_reader_agree() {
    let (width, height) = (37, 300);
    let rgba: Vec<u8> = (0..width * height * 4)
        .map(|i| (i * i / 7 % 251) as u8)
        .collect();
    let back = decode_image(&encode_png_rgba(width, height, &rgba).unwrap()).unwrap();
    assert_eq!((back.width, back.height), (width, height));
    assert!(back.rgba == rgba);
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("voxy_v2_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("assets/models")).unwrap();
        Self(dir)
    }

    /// Writes an asset with a later date than all before it.
    fn write(&self, name: &str, bytes: &[u8], age: u64) {
        let path = self.0.join("assets").join(name);
        fs::write(&path, bytes).unwrap();
        let file = fs::File::options().append(true).open(&path).unwrap();
        let time = SystemTime::now() + Duration::from_secs(2 * age);
        file.set_modified(time).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One object in an empty world, seen by a camera of the game.
struct Exhibit;

impl GamePlugin for Exhibit {
    fn name(&self) -> &'static str {
        "Exhibit"
    }

    fn setup_world(&mut self, world: &mut World, _: &mut VoxelWorld) {
        let e = world.spawn();
        world.insert(e, Name::new("Exhibit"));
        world.insert(e, TransformComponent::default());
        world.insert(e, plain("cube"));
        let camera = world.spawn();
        world.insert(camera, Name::new("Camera"));
        let place = TransformComponent::from_position(DVec3::new(0.0, 0.0, 3.0));
        world.insert(camera, place);
        let eye = Camera3D {
            fov_deg: 53.130_1,
            active: true,
            ..Camera3D::default()
        };
        world.insert(camera, eye);
    }

    fn fixed_update(&mut self, _: &mut World, _: &mut VoxelWorld, _: &InputState, _: f32) {}
}

fn open(dir: &TempDir) -> EditorState {
    let ctx = EngineContext::new_headless().unwrap();
    EditorState::open(ctx, &mut Exhibit, &dir.0).unwrap()
}

/// Calls a tool like a real client. Errors come back as text.
fn call(editor: &mut EditorState, tool: &str, args: &str) -> Result<String, String> {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
    );
    let reply = McpServer.handle_line(editor, &mut Exhibit, &line).unwrap();
    match reply.contains(r#""error":"#) {
        true => Err(reply),
        false => Ok(reply),
    }
}

fn named(world: &World, name: &str) -> Entity {
    let mut names = world.iter::<Name>();
    names.find(|(_, n)| n.value == name).unwrap().0
}

fn set(editor: &mut EditorState, field: &str, value: &str) {
    let index = named(&editor.edit_runtime.world, "Exhibit").index;
    let args = format!(
        r#"{{"entity":{index},"component":"core.mesh_renderer","field":"{field}","value":"{value}"}}"#
    );
    call(editor, "entity.patch", &args).unwrap();
}

fn picture(editor: &mut EditorState) -> Picture {
    editor.ctx.poll_assets();
    let runtime = &mut editor.edit_runtime;
    let pixels = capture_frame(&mut editor.ctx, runtime, None, SIZE, SIZE);
    Picture(pixels.unwrap().0)
}

fn scene(editor: &EditorState) -> String {
    let runtime = &editor.edit_runtime;
    let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &editor.ctx.types);
    scene.to_json().unwrap()
}

#[test]
fn expand_then_undo_restores_the_scene() {
    let dir = TempDir::new("expand");
    dir.write("models/pair.glb", &pair(), 0);
    let quad = [Shape::quad(0.0, 1.0)];
    let mirrored = r#""nodes":[{"name":"Mirror","mesh":0,"scale":[-1,1,1]}]"#;
    dir.write("models/mirror.glb", &glb(&[&quad], &[], mirrored), 0);
    let rigged = r#""nodes":[{"mesh":0,"skin":0},{}],"skins":[{"joints":[1]}]"#;
    dir.write("models/rigged.glb", &glb(&[&quad], &[], rigged), 0);
    dir.write("models/bare.glb", &glb(&[&quad], &[], ONE_NODE), 0);
    let triangle = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    dir.write("models/bare.obj", triangle, 0);
    let mut editor = open(&dir);
    let list = call(&mut editor, "asset.list", "{}").unwrap();
    assert!(list.contains("models/pair.glb") && list.contains("models/mirror.glb"));

    let e = named(&editor.edit_runtime.world, "Exhibit");
    let args = format!(r#"{{"entity":{}}}"#, e.index);
    let mut refused = |mesh: &str, why: &str| {
        set(&mut editor, "mesh", mesh);
        let before = scene(&editor);
        let error = call(&mut editor, "model.expand", &args).unwrap_err();
        assert!(error.contains(why), "{error}");
        assert_eq!(scene(&editor), before);
    };
    refused("cube", "built-in");
    refused("models/pair.glb#1", "already one node");
    refused("models/none.glb", "failed to read");
    refused("models/bare.obj", "no nodes");
    refused("models/mirror.glb", "`Mirror` is mirrored");
    refused("models/rigged.glb", "skeleton");

    // Every object has a name to find it by.
    set(&mut editor, "mesh", "models/bare.glb");
    call(&mut editor, "model.expand", &args).unwrap();
    let part = named(&editor.edit_runtime.world, "Node 0");
    assert_eq!(editor.edit_runtime.world.descendants(e), [part]);
    call(&mut editor, "editor.undo", "{}").unwrap();

    set(&mut editor, "mesh", "models/pair.glb");
    let world = &mut editor.edit_runtime.world;
    world.insert(e, MeshCollider::default());
    let turn = Quat::from_rotation_z(0.4);
    *world.get_mut::<TransformComponent>(e).unwrap() = TransformComponent {
        position: DVec3::new(0.2, -0.1, 0.0),
        rotation: turn,
        scale: Vec3::splat(0.8),
    };
    let (before, whole) = (scene(&editor), picture(&mut editor));
    call(&mut editor, "editor.play", "{}").unwrap();
    let error = call(&mut editor, "model.expand", &args).unwrap_err();
    assert!(error.contains("editor.stop"), "{error}");
    call(&mut editor, "editor.stop", "{}").unwrap();
    call(&mut editor, "model.expand", &args).unwrap();
    let world = &editor.edit_runtime.world;
    let part = named(world, "Blue");
    assert_eq!(
        world.get::<MeshRenderer>(part).unwrap().mesh,
        "models/pair.glb#2"
    );
    assert!(!world.get::<MeshRenderer>(part).unwrap().lit, "same look");
    assert_eq!(
        world.get::<Parent>(part).unwrap().entity,
        named(world, "Both")
    );
    assert_eq!(world.get::<Parent>(named(world, "Both")).unwrap().entity, e);
    assert!(!world.has::<MeshRenderer>(named(world, "Both")));
    assert!(!world.has::<MeshRenderer>(e));
    assert_eq!(
        world.get::<MeshCollider>(e).unwrap().mesh,
        "models/pair.glb"
    );
    let apart = picture(&mut editor);
    assert!(apart.difference(&whole) < 0.02);
    let error = call(&mut editor, "model.expand", &args).unwrap_err();
    assert!(error.contains("shows no model"), "{error}");
    let expanded = scene(&editor);

    call(&mut editor, "editor.undo", "{}").unwrap();
    assert_eq!(scene(&editor), before);
    call(&mut editor, "editor.redo", "{}").unwrap();
    assert_eq!(scene(&editor), expanded);
}

#[test]
fn scenes_from_before_materials_still_load() {
    fn forget(value: &mut JsonValue) {
        match value {
            JsonValue::Object(map) => {
                if map.contains_key("base_color") {
                    for field in ["lit", "material", "texture"] {
                        assert!(map.remove(field).is_some(), "{field}");
                    }
                }
                map.values_mut().for_each(forget);
            }
            JsonValue::Array(items) => items.iter_mut().for_each(forget),
            _ => {}
        }
    }
    let dir = TempDir::new("old_scene");
    let mut editor = open(&dir);
    let e = named(&editor.edit_runtime.world, "Exhibit");
    let look = MeshRenderer {
        roughness: 0.25,
        ..MeshRenderer::default()
    };
    editor.edit_runtime.world.insert(e, look.clone());
    let path = editor.scene_path();
    let mut old = parse_json(&scene(&editor)).unwrap();
    forget(&mut old);
    fs::write(&path, to_json_string(&old)).unwrap();
    editor.load_scene(&path).unwrap();
    let world = &editor.edit_runtime.world;
    let loaded = world.get::<MeshRenderer>(named(world, "Exhibit"));
    assert_eq!(loaded, Some(&look));
}

#[test]
fn models_are_added_and_expanded_by_hand() {
    let dir = TempDir::new("by_hand");
    dir.write("models/pair.glb", &pair(), 0);
    let mut editor = open(&dir);
    let click = |editor: &mut EditorState, x: f32, y: f32| {
        editor.pointer_moved(Vec2::new(x, y));
        for pressed in [true, false] {
            editor.pointer_button(MouseBtn::Left, pressed);
            editor.capture(&mut Exhibit, 1280, 720).unwrap();
        }
    };
    editor.capture(&mut Exhibit, 1280, 720).unwrap();
    click(&mut editor, 39.0, 88.0); // Add
    click(&mut editor, 59.0, 118.0 + 10.0 * 27.0); // the first one behind the kinds
    let e = editor.selected.unwrap();
    let world = &editor.edit_runtime.world;
    assert_eq!(world.get::<Name>(e).unwrap().value, "Pair");
    let look = world.get::<MeshRenderer>(e).unwrap();
    assert_eq!(
        (&look.mesh[..], look.base_color),
        ("models/pair.glb", Color::WHITE)
    );
    assert!(world.has::<CollisionMesh>(e), "cannot be clicked");
    let place = world.get::<TransformComponent>(e).unwrap().position;
    assert!((place.y - 1.0 - place.y.floor()).abs() < 1e-6 || place.y.fract() == 0.0);
    click(&mut editor, 121.0, 88.0); // Join
    click(&mut editor, 59.0, 118.0 + 3.0 * 27.0);
    assert!(
        editor.last_status.contains("4 objects"),
        "{}",
        editor.last_status
    );
    assert_eq!(editor.edit_runtime.world.descendants(e).len(), 4);
    assert!(editor.undo().unwrap() && editor.undo().unwrap());
    assert!(!editor.edit_runtime.world.is_alive(e));
}

#[test]
fn a_changed_texture_or_sidecar_shows_without_restart() {
    let dir = TempDir::new("texture_reload");
    let color = |c: [u8; 3]| png(1, 1, &[[c[0], c[1], c[2], 255]]);
    let quad = [Shape::quad(0.0, 0.5).with(0)];
    let rest = format!(
        r#"{ONE_NODE},"images":[{{"uri":"skin.png"}}],"textures":[{{"source":0}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}]"#
    );
    dir.write("models/a.glb", &glb(&[&quad], &[], &rest), 0);
    dir.write("models/skin.png", &color([250, 10, 20]), 0);
    dir.write("own.png", &color([10, 250, 20]), 0);
    let mut editor = open(&dir);
    set(&mut editor, "mesh", "models/a.glb");
    let first = picture(&mut editor);
    assert_near(first.at(0.0, 0.0), [250, 10, 20], 3);
    let sky = first.at(0.5, 0.0);

    // A file that the model reads.
    dir.write("models/skin.png", &color([90, 80, 200]), 1);
    assert_near(picture(&mut editor).at(0.0, 0.0), [90, 80, 200], 3);
    // One that was not there before.
    let sidecar = "models/a.glb.import.json";
    dir.write(sidecar, br#"{"version":1,"uniform_scale":2}"#, 2);
    let large = picture(&mut editor);
    assert_near(large.at(0.5, 0.0), [90, 80, 200], 3);
    fs::remove_file(dir.0.join("assets").join(sidecar)).unwrap();
    assert_eq!(picture(&mut editor).at(0.5, 0.0), sky);
    // One that the object names.
    set(&mut editor, "texture", "own.png");
    assert_near(picture(&mut editor).at(0.0, 0.0), [10, 250, 20], 3);
    let old = Arc::downgrade(editor.ctx.meshes.texture("own.png").unwrap());
    dir.write("own.png", &color([200, 200, 0]), 3);
    assert_near(picture(&mut editor).at(0.0, 0.0), [200, 200, 0], 3);
    assert!(old.upgrade().is_none(), "the old one still takes memory");
    // A model that is drawn by its parts and collided with.
    let e = named(&editor.edit_runtime.world, "Exhibit");
    let world = &mut editor.edit_runtime.world;
    world.insert(e, MeshCollider::default());
    set(&mut editor, "texture", "");
    let count = |editor: &EditorState| {
        let solid = editor.edit_runtime.world.get::<CollisionMesh>(e).unwrap();
        solid.0.triangle_count()
    };
    let shape = |c: [f32; 4]| Shape::quad(0.0, 0.5).colored(c);
    let red = shape([1.0, 0.0, 0.0, 1.0]);
    let green = shape([0.0, 1.0, 0.0, 1.0]);
    dir.write("models/b.glb", &glb(&[&[red]], &[], ONE_NODE), 0);
    set(&mut editor, "mesh", "models/b.glb#0");
    let first = picture(&mut editor);
    assert_near(first.at(0.0, 0.0), [255, 0, 0], 3);
    assert_eq!(count(&editor), 2);
    let two = [green.clone(), green];
    dir.write("models/b.glb", &glb(&[&two], &[], ONE_NODE), 1);
    let second = picture(&mut editor);
    assert_near(second.at(0.0, 0.0), [0, 255, 0], 3);
    assert_eq!(count(&editor), 4);
    assert_eq!(editor.ctx.asset_error(), None);
}

#[test]
fn a_broken_texture_keeps_the_last_good_one() {
    let dir = TempDir::new("broken_texture");
    let good = png(1, 1, &[[10, 250, 20, 255]]);
    dir.write("own.png", &good, 0);
    let mut editor = open(&dir);
    set(&mut editor, "texture", "own.png");
    let before = picture(&mut editor).at(0.0, 0.0);
    assert_near(before, [10, 250, 20], 3);
    dir.write("own.png", &good[..30], 1);
    assert_eq!(picture(&mut editor).at(0.0, 0.0), before);
    let error = editor.ctx.asset_error().unwrap().to_string();
    assert!(error.contains("own.png"), "{error}");
    dir.write("own.png", &png(1, 1, &[[0, 0, 200, 255]]), 2);
    assert_near(picture(&mut editor).at(0.0, 0.0), [0, 0, 200], 3);
    assert_eq!(editor.ctx.asset_error(), None);
}

/// The pole of a signpost and its two arrows, which are the same mesh with a picture on it.
fn signpost() -> Vec<u8> {
    let wood = |y: f32| {
        // Darker where it stands in the ground, with rings.
        let ring = if (y * 7.0).fract() < 0.5 { 1.0 } else { 0.82 };
        let c = (0.35 + 0.25 * y) * ring;
        [c, c * 0.62, c * 0.33, 1.0]
    };
    let mut pole = Shape::default().with(0);
    let steps = 12;
    for i in 0..steps {
        let y = |i: usize| 1.9 * i as f32 / steps as f32;
        let half = 0.07 - 0.002 * i as f32;
        pole.cuboid([-half, y(i), -half], [half, y(i + 1), half], wood);
    }
    pole.cuboid([-0.1, 1.9, -0.1], [0.1, 1.96, 0.1], |_| {
        [0.5, 0.31, 0.16, 1.0]
    });

    // An arrow to +x: the picture is on the front and the back.
    let outline = [
        [-0.25, -0.13],
        [0.5, -0.13],
        [0.72, 0.0],
        [0.5, 0.13],
        [-0.25, 0.13f32],
    ];
    let mut board = Shape::default().with(1);
    let uv = |[x, y]: [f32; 2]| [(x + 0.25) / 0.97, 0.5 - y / 0.26];
    for (z, normal) in [(0.12, 1.0), (0.07, -1.0f32)] {
        let base = board.positions.len() as u32;
        for p in outline {
            board.positions.push([p[0], p[1], z]);
            board.normals.push([0.0, 0.0, normal]);
            board.uvs.push(uv(p));
        }
        for i in 1..4 {
            let (a, b) = if normal > 0.0 { (i, i + 1) } else { (i + 1, i) };
            board.indices.extend([base, base + a, base + b]);
        }
    }
    for (i, p) in outline.iter().enumerate() {
        let q = outline[(i + 1) % outline.len()];
        let n = Vec3::new(q[1] - p[1], p[0] - q[0], 0.0)
            .normalize()
            .to_array();
        let base = board.positions.len() as u32;
        for (p, z) in [(*p, 0.07), (q, 0.07), (q, 0.12), (*p, 0.12)] {
            board.positions.push([p[0], p[1], z]);
            board.normals.push(n);
            board.uvs.push([0.02, 0.02]);
        }
        let quad = [0, 1, 2, 0, 2, 3].map(|i| base + i);
        board.indices.extend(quad);
    }

    // Planks with a painted arrow.
    let (width, height) = (60, 14);
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let plank =
                [214, 178, 120].map(|c| c - (y % 5 == 4) as u8 * 50 - (x * 7 + y * 3) as u8 % 11);
            let middle = (y as f32 - 6.5).abs();
            let shaft = (10..40).contains(&x) && middle < 1.6;
            let head = (38..52).contains(&x) && middle < (52 - x) as f32 * 0.42;
            let [r, g, b] = if shaft || head { [150, 38, 30] } else { plank };
            pixels.push([r, g, b, 255]);
        }
    }
    let rest = r#""nodes":[{"name":"Signpost","children":[1,2,3]},{"name":"Pole","mesh":0},{"name":"ArrowHigh","mesh":1,"translation":[0,1.68,0]},{"name":"ArrowLow","mesh":1,"translation":[0,1.36,0],"rotation":[0,0.8191520,0,0.5735764]}],"materials":[{"name":"Wood","pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":0.85}},{"name":"Board","pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":0.6,"baseColorTexture":{"index":0}}}],"textures":[{"source":0}]"#;
    glb(&[&[pole], &[board]], &[png(width, height, &pixels)], rest)
}

#[test]
fn the_signpost_is_what_its_generator_makes() {
    let bytes = signpost();
    if std::env::var_os("VOXY_V2_WRITE_ASSETS").is_some() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../game/assets");
        fs::create_dir_all(dir.join("models")).unwrap();
        fs::write(dir.join(SIGNPOST), &bytes).unwrap();
        return;
    }
    let files = SandboxGame.assets();
    let (_, shipped) = files.iter().find(|(name, _)| *name == SIGNPOST).unwrap();
    assert!(*shipped == bytes, "run this with VOXY_V2_WRITE_ASSETS=1");
    assert!(bytes.len() < 20_000, "{}", bytes.len());
    let model = parse_gltf(&bytes, &mut |_| Err("nothing outside".into())).unwrap();
    assert_eq!((model.materials.len(), model.images.len()), (2, 1));

    let mut studio = Studio::new(&[(SIGNPOST, bytes)]);
    let place = TransformComponent {
        position: DVec3::new(0.0, -1.0, 0.6),
        ..TransformComponent::default()
    };
    studio.add(place, white(SIGNPOST));
    studio.picture().keep("signpost");
}

#[test]
fn a_textured_model_plays_the_same_from_its_pak() {
    let dir = TempDir::new("textured_pak");
    let own = png(
        2,
        2,
        &[
            [200, 40, 40, 255],
            [40, 200, 40, 255],
            [40, 40, 200, 255],
            [9, 9, 9, 0],
        ],
    );
    dir.write("own.png", &own, 0);
    let quad = [Shape::quad(0.0, 0.8).with(0)];
    let rest = format!(
        r#"{ONE_NODE},"images":[{{"uri":"../own.png"}}],"textures":[{{"source":0}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}]"#
    );
    dir.write("models/a.glb", &glb(&[&quad], &[], &rest), 0);
    dir.write(
        "models/a.glb.import.json",
        br#"{"version":1,"uniform_scale":1.25}"#,
        0,
    );

    // The game brings its signpost, the project the rest.
    let ctx = EngineContext::new_headless().unwrap();
    let mut editor = EditorState::open(ctx, &mut SandboxGame, &dir.0).unwrap();
    let list = editor.ctx.list_assets().unwrap();
    assert!(list.contains(&SIGNPOST.to_string()), "{list:?}");
    let world = &mut editor.edit_runtime.world;
    let eye = *world
        .get::<TransformComponent>(named(world, "Player"))
        .unwrap();
    for (name, mesh, x) in [
        ("Model", "models/a.glb", -1.0),
        ("Part", "models/a.glb#0", 1.0),
    ] {
        let e = world.spawn();
        world.insert(e, Name::new(name));
        let position = eye.position + DVec3::new(x, 0.8, -3.0);
        world.insert(e, TransformComponent::from_position(position));
        world.insert(e, white(mesh));
    }
    let path = editor.scene_path();
    editor.save_scene(&path).unwrap();
    editor.export_pak(&editor.pak_path()).unwrap();
    let pak = editor.pak_path();
    let snapshot = |ctx: &mut EngineContext, game: &mut EngineRuntime| {
        let pixels = capture_frame(ctx, game, None, 640, 360).unwrap().0;
        assert_eq!(ctx.asset_error(), None);
        assert!(ctx.meshes.contains(SIGNPOST) && ctx.meshes.contains("models/a.glb#0"));
        pixels
    };
    let wanted = snapshot(&mut editor.ctx, &mut editor.edit_runtime);
    drop(editor);
    fs::remove_dir_all(dir.0.join("assets")).unwrap();
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut game = load_game(&mut ctx, &mut SandboxGame, &GameSource::Pak(pak)).unwrap();
    let got = snapshot(&mut ctx, &mut game);
    if let Some(dir) = std::env::var_os("VOXY_V2_PICTURES") {
        let bytes = encode_png_rgba(640, 360, &got).unwrap();
        fs::write(Path::new(&dir).join("pak.png"), bytes).unwrap();
    }
    assert!(got == wanted, "the picture differs");
}

#[test]
fn a_missing_texture_blocks_packing() {
    let dir = TempDir::new("missing_texture");
    let mut editor = open(&dir);
    let mut refused = |field: &str, value: &str, wanted: &[&str]| {
        set(&mut editor, field, value);
        let error = call(&mut editor, "project.pack", "{}").unwrap_err();
        for part in [&["Exhibit", value], wanted].concat() {
            assert!(error.contains(part), "{error}");
        }
        assert!(!editor.pak_path().exists());
    };
    refused("texture", "none.png", &["no such file"]);
    dir.write("bad.png", b"\x89PNG\r\n\x1a\nnothing", 0);
    refused("texture", "bad.png", &[]);
    dir.write("good.png", &png(1, 1, &[[1, 2, 3, 255]]), 0);
    dir.write("models/pair.glb", &pair(), 0);
    let quad = [Shape::quad(0.0, 0.5).with(0)];
    let rest = format!(
        r#"{ONE_NODE},"images":[{{"uri":"skin.png"}}],"textures":[{{"source":0}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}]"#
    );
    dir.write("models/a.glb", &glb(&[&quad], &[], &rest), 0);
    set(&mut editor, "texture", "good.png");
    let mut refused = |value: &str, why: &str| {
        set(&mut editor, "mesh", value);
        let error = call(&mut editor, "project.pack", "{}").unwrap_err();
        assert!(error.contains(why), "{error}");
    };
    refused("models/pair.glb#7", "no node 7");
    refused("models/a.glb", "skin.png");
    set(&mut editor, "mesh", "models/pair.glb#1");
    call(&mut editor, "project.pack", "{}").unwrap();
}
