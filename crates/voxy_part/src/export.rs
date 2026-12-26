//! Files for other programs and for the Voxy editor.

use crate::{Built, Part, Record};
use serde_json::{Value, json};
use std::path::Path;

/// The editor and the player import no more points in a model, and no more
/// triangles in one of its meshes.
const MODEL_POINTS: usize = 65_536;

/// Millimetres with Z up become metres with Y up, as glTF wants it.
fn place([x, y, z]: [f64; 3], scale: f64) -> [f32; 3] {
    [x * scale, z * scale, -y * scale].map(|x| x as f32)
}

/// A binary glTF model with one coloured node for each part.
#[must_use]
pub fn glb(parts: &[Part]) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    let (mut views, mut accessors) = (Vec::new(), Vec::new());
    let (mut meshes, mut nodes, mut materials) = (Vec::new(), Vec::new(), Vec::new());
    for (index, part) in parts.iter().enumerate() {
        let (positions, normals, triangles) = part.model.shaded();
        let positions: Vec<_> = positions.into_iter().map(|p| place(p, 1e-3)).collect();
        let normals: Vec<_> = normals.into_iter().map(|n| place(n, 1.0)).collect();
        let end = |start: f32, choose: fn(f32, f32) -> f32| -> [f32; 3] {
            positions.iter().fold([start; 3], |all, point| {
                std::array::from_fn(|axis| choose(all[axis], point[axis]))
            })
        };
        let first = accessors.len();
        for (target, values) in [(34962, &positions), (34962, &normals)] {
            let start = data.len();
            data.extend(values.iter().flatten().flat_map(|x| x.to_le_bytes()));
            accessors.push(json!({
                "bufferView": views.len(), "componentType": 5126, "count": values.len(), "type": "VEC3",
            }));
            views.push(json!({
                "buffer": 0, "byteOffset": start, "byteLength": data.len() - start, "target": target,
            }));
        }
        accessors[first]["min"] = json!(end(f32::INFINITY, f32::min));
        accessors[first]["max"] = json!(end(f32::NEG_INFINITY, f32::max));
        let start = data.len();
        data.extend(triangles.iter().flatten().flat_map(|i| i.to_le_bytes()));
        accessors.push(json!({
            "bufferView": views.len(), "componentType": 5125, "count": triangles.len() * 3, "type": "SCALAR",
        }));
        views.push(json!({
            "buffer": 0, "byteOffset": start, "byteLength": data.len() - start, "target": 34963,
        }));
        let [r, g, b] = part.color.map(linear);
        materials.push(json!({
            "name": part.name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [r, g, b, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.6,
            },
        }));
        meshes.push(json!({
            "name": part.name,
            "primitives": [{
                "attributes": { "POSITION": first, "NORMAL": first + 1 },
                "indices": first + 2, "material": index,
            }],
        }));
        nodes.push(json!({ "name": part.name, "mesh": index }));
    }
    let document = json!({
        "asset": { "version": "2.0", "generator": "Voxy" },
        "scene": 0,
        "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "nodes": nodes, "meshes": meshes, "materials": materials,
        "accessors": accessors, "bufferViews": views,
        "buffers": [{ "byteLength": data.len() }],
    });
    let mut text = document.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut file = b"glTF".to_vec();
    for number in [2, 28 + text.len() + data.len(), text.len()] {
        file.extend((number as u32).to_le_bytes());
    }
    file.extend(b"JSON");
    file.extend(text);
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(b"BIN\0");
    file.extend(data);
    file
}

/// glTF colours are linear, colours of images are not.
fn linear(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn object(name: &str, components: &Value) -> Value {
    json!({
        "id": name, "parent": null, "name": name, "active": true,
        "translation": [0, 0, 0], "rotation": [0, 0, 0, 1], "scale": [1, 1, 1],
        "components": components,
    })
}

/// Writes a folder that the Voxy editor opens as a project, with the model in
/// the middle of the view. The part file goes along, so that its sizes can be
/// changed in the editor.
///
/// # Errors
/// The folder must not exist yet, so that no other project is overwritten, and
/// the model must not be too detailed for Voxy.
pub fn project(built: &Built, source: &str, folder: &Path) -> std::io::Result<()> {
    let assembly = &built.assembly;
    let mut points = 0;
    for part in &assembly.parts {
        let (positions, _, triangles) = part.model.shaded();
        points += positions.len();
        if points.max(triangles.len()) > MODEL_POINTS {
            return Err(std::io::Error::other(format!(
                "the model is too detailed for a project: at most {MODEL_POINTS} points and as many triangles fit"
            )));
        }
    }
    std::fs::create_dir(folder)?;
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for [from, to] in assembly.parts.iter().filter_map(|part| part.model.bounds()) {
        low = std::array::from_fn(|i| low[i].min(from[i]));
        high = std::array::from_fn(|i| high[i].max(to[i]));
    }
    let half = (0..3)
        .map(|i| (high[i] - low[i]).powi(2))
        .sum::<f64>()
        .sqrt()
        / 2.0;
    // The view always shows a ball of two units, whatever the size of the model.
    let scale = 2.0 / (half * 1e-3);
    let middle = place(
        std::array::from_fn(|i| f64::midpoint(low[i], high[i])),
        1e-3 * scale,
    );
    let mut model = object("model", &json!({ "editor.model.v1": "model" }));
    model["scale"] = json!([scale, scale, scale]);
    model["translation"] = json!(middle.map(|x| -x));
    // The camera comes first, since the editor selects the first object.
    let camera = json!({ "editor.camera.v1": {
        "legacy": false, "perspective": true, "target": [0, 0, 0],
        "distance": 4.4, "yaw": 0.6, "pitch": 0.45,
    }});
    let sun = json!({ "editor.light.v1": { "direction": [0.35, 0.85, 0.66], "intensity": 1.2 } });
    let write =
        |name: &str, value: &Value| std::fs::write(folder.join(name), format!("{value:#}\n"));
    std::fs::write(folder.join(&built.record.source), source)?;
    std::fs::write(folder.join("model.glb"), &built.glb)?;
    std::fs::write(
        folder.join(Record::path("model.glb")),
        built.record.to_json(),
    )?;
    write(
        "assets.json",
        &json!({ "version": 1, "assets": [{ "asset": "model", "source": "model.glb" }] }),
    )?;
    write(
        "main.scene.json",
        &json!({ "version": 1, "objects": [object("camera", &camera), object("sun", &sun), model] }),
    )?;
    write(
        "project.voxy",
        &json!({
            "version": 1, "name": "Voxy part",
            "asset_manifest": "assets.json", "startup_scene": "main.scene.json",
        }),
    )
}
