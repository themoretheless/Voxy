//! Import settings that lie next to a model as `<model>.import.json`.

use crate::gltf::is_material_key;
use crate::model::*;
use std::collections::BTreeMap;
use v2_ecs::{JsonValue, parse_json};
use v2_math::{Mat4, Quat, Vec3};

const MAX_BYTES: usize = 4096;
const MAX_MATERIALS: usize = 32;

pub fn import_key(model: &str) -> String {
    format!("{model}.import.json")
}

/// How to read a texture, where anything that is not told is left open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct TextureSettings {
    linear: Option<bool>,
    mips: Option<bool>,
    wrap: Option<Wrap>,
    anisotropy: Option<u16>,
}

impl TextureSettings {
    /// Takes one setting, or tells that it is none of these.
    fn read(&mut self, key: &str, value: &JsonValue) -> Result<bool, String> {
        let wrong = || format!("wrong value for `{key}`");
        match key.strip_prefix("texture_").unwrap_or_default() {
            "linear" => self.linear = Some(value.as_bool().ok_or_else(wrong)?),
            "mips" => self.mips = Some(value.as_bool().ok_or_else(wrong)?),
            "wrap" => {
                self.wrap = Some(match value.as_str().ok_or_else(wrong)? {
                    "clamp" => Wrap::Clamp,
                    "repeat" => Wrap::Repeat,
                    "mirror" => Wrap::Mirror,
                    _ => return Err(wrong()),
                });
            }
            "anisotropy" => {
                let number = value.as_f64().filter(|n| n.fract() == 0.0);
                let number = number.filter(|n| (1.0..=16.0).contains(n));
                self.anisotropy = Some(number.ok_or_else(wrong)? as u16);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn sampler(self, all: Self) -> Result<Sampler, String> {
        let linear = self.linear.or(all.linear).unwrap_or(true);
        let mips = self.mips.or(all.mips).unwrap_or(true);
        let anisotropy = self.anisotropy.or(all.anisotropy).unwrap_or(1);
        if anisotropy > 1 && !(linear && mips) {
            return Err("anisotropy needs linear filtering and mips".into());
        }
        Ok(Sampler {
            wrap: [self.wrap.or(all.wrap).unwrap_or(Wrap::Clamp); 2],
            linear_mag: linear,
            linear_min: linear,
            linear_mip: linear,
            mips,
            anisotropy,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportSettings {
    scale: f32,
    /// From z up to y up.
    swap_yz: bool,
    flip_v: bool,
    calculate_normals: bool,
    sampler: Sampler,
    materials: BTreeMap<String, Sampler>,
}

impl ImportSettings {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err(format!("import settings of more than {MAX_BYTES} bytes"));
        }
        let text = std::str::from_utf8(bytes).map_err(|e| format!("import settings: {e}"))?;
        let root = parse_json(text).map_err(|e| format!("import settings: {e}"))?;
        let root = root.as_object().ok_or("import settings are no object")?;
        if root.get("version").and_then(JsonValue::as_f64) != Some(1.0) {
            return Err("import settings need `version` 1".into());
        }
        let mut settings = Self {
            scale: 1.0,
            swap_yz: false,
            flip_v: false,
            calculate_normals: false,
            sampler: Sampler::default(),
            materials: BTreeMap::new(),
        };
        let (mut all, mut own) = (TextureSettings::default(), None);
        for (key, value) in root {
            let wrong = || format!("import settings: wrong value for `{key}`");
            let flag = || value.as_bool().ok_or_else(wrong);
            match &key[..] {
                "version" => {}
                "uniform_scale" => {
                    let scale = value.as_f64().filter(|s| (0.001..=1000.0).contains(s));
                    settings.scale = scale.ok_or_else(wrong)? as f32;
                }
                "swap_yz" => settings.swap_yz = flag()?,
                "flip_v" => settings.flip_v = flag()?,
                "normals" => {
                    settings.calculate_normals = match value.as_str() {
                        Some("import") => false,
                        Some("calculate") => true,
                        _ => return Err(wrong()),
                    };
                }
                "materials" => own = Some(value.as_object().ok_or_else(wrong)?),
                _ => {
                    let known = all.read(key, value);
                    if !known.map_err(|e| format!("import settings: {e}"))? {
                        return Err(format!("import settings: unknown `{key}`"));
                    }
                }
            }
        }
        settings.sampler = TextureSettings::default().sampler(all)?;
        let own = own.into_iter().flatten();
        for (i, (name, values)) in own.enumerate() {
            let place = |e: String| format!("import settings of `{name}`: {e}");
            if i == MAX_MATERIALS {
                return Err(format!("settings for more than {MAX_MATERIALS} materials"));
            }
            if !is_material_key(name) {
                return Err(place("not the name of a material".into()));
            }
            let values = values.as_object().filter(|v| !v.is_empty());
            let values = values.ok_or_else(|| place("nothing is set".into()))?;
            let mut texture = TextureSettings::default();
            for (key, value) in values {
                if !texture.read(key, value).map_err(place)? {
                    return Err(place(format!("unknown `{key}`")));
                }
            }
            let sampler = texture.sampler(all).map_err(place)?;
            settings.materials.insert(name.clone(), sampler);
        }
        Ok(settings)
    }

    pub fn apply(&self, model: &mut ModelData) {
        for material in &mut model.materials {
            let own = self.materials.get(&material.key);
            material.sampler = *own.unwrap_or(&self.sampler);
        }
        for ModelPart { mesh, .. } in &mut model.parts {
            for p in &mut mesh.positions {
                *p = self.point((*p).into()).to_array();
            }
            for n in &mut mesh.normals {
                *n = self.turn((*n).into()).to_array();
            }
            if self.flip_v {
                for uv in &mut mesh.uvs {
                    uv[1] = 1.0 - uv[1];
                }
            }
        }
        if self.calculate_normals {
            model.smooth(|_| true);
        }
        // The same change on both sides of every place keeps the tree as it was.
        for node in &mut model.nodes {
            node.translation = self.point(node.translation);
            node.rotation = self.rotation(node.rotation);
            node.scale = self.extent(node.scale);
        }
        for bind in model.skins.iter_mut().flat_map(|s| &mut s.inverse_binds) {
            *bind = self.place(bind);
        }
        for channel in model.animations.iter_mut().flat_map(|a| &mut a.channels) {
            for v in &mut channel.values {
                let [x, y, z, w] = *v;
                let xyz = Vec3::new(x, y, z);
                *v = match channel.property {
                    Property::Translation => self.point(xyz).extend(w).to_array(),
                    Property::Scale => self.extent(xyz).extend(w).to_array(),
                    Property::Rotation => self.rotation(Quat::new(x, y, z, w)).to_array(),
                };
            }
        }
    }

    fn turn(&self, v: Vec3) -> Vec3 {
        if self.swap_yz {
            Vec3::new(v.x, v.z, -v.y)
        } else {
            v
        }
    }

    fn point(&self, p: Vec3) -> Vec3 {
        self.turn(p) * self.scale
    }

    fn rotation(&self, q: Quat) -> Quat {
        let axis = self.turn(Vec3::new(q.x, q.y, q.z));
        Quat::new(axis.x, axis.y, axis.z, q.w)
    }

    fn extent(&self, s: Vec3) -> Vec3 {
        if self.swap_yz {
            Vec3::new(s.x, s.z, s.y)
        } else {
            s
        }
    }

    fn place(&self, m: &Mat4) -> Mat4 {
        let column = |i: usize| Vec3::new(m.cols[i][0], m.cols[i][1], m.cols[i][2]);
        let [x, y, z] = [0, 1, 2].map(|i| self.turn(column(i)));
        let [y, z] = if self.swap_yz { [z, y * -1.0] } else { [y, z] };
        let end = self.point(column(3));
        Mat4 {
            cols: [x.extend(0.0), y.extend(0.0), z.extend(0.0), end.extend(1.0)]
                .map(|c| c.to_array()),
        }
    }
}
