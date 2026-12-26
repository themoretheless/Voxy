//! The optical inspector, prefab reset and swatches share a single field order.
use voxy_scene::{FogVolume, SceneObject};

pub(crate) const ID: &str = "scene.fog.v1";
pub(crate) const ALBEDO: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];
const FIELDS: [(&str, &str); 8] = [
    ("Enabled 0/1", "enabled"),
    ("Size X", "size"),
    ("Size Y", "size"),
    ("Size Z", "size"),
    ("Extinction", "extinction_m_inverse"),
    ("Albedo", "single_scattering_albedo"),
    ("Asymmetry", "asymmetry"),
    ("Samples", "samples"),
];

pub(crate) fn shown(object: &SceneObject) -> bool {
    object.components.contains_key(ID) && !object.components.contains_key("editor.material.v1")
}

pub(crate) fn member(index: usize) -> Option<(&'static str, &'static str)> {
    FIELDS.get(index).map(|&(_, name)| (ID, name))
}

pub(crate) fn values(object: &SceneObject) -> Vec<(String, f64)> {
    let fog = &object.components[ID];
    FIELDS
        .into_iter()
        .enumerate()
        .map(|(i, (label, name))| {
            let number = match i {
                0 => Some(f64::from(fog[name].as_bool().unwrap_or(false))),
                1..=3 => fog[name][i - 1].as_f64(),
                _ => fog[name].as_f64(),
            };
            (label.into(), number.unwrap_or_default())
        })
        .collect()
}

pub(crate) fn edit(
    mut fog: FogVolume,
    index: usize,
    text: &str,
) -> Result<FogVolume, Box<dyn std::error::Error>> {
    // Parse the actual field type so a double-precision extinction coefficient
    // survives a round trip and a fractional sample count cannot be truncated.
    match index {
        0 => {
            fog.enabled = match text.parse::<u8>()? {
                0 => false,
                1 => true,
                _ => return Err("enabled must be 0 or 1".into()),
            }
        }
        1..=3 => fog.size[index - 1] = text.parse()?,
        4 => fog.extinction_m_inverse = text.parse()?,
        5 => fog.single_scattering_albedo = text.parse()?,
        6 => fog.asymmetry = text.parse()?,
        7 => fog.samples = text.parse()?,
        _ => return Err("unknown fog property".into()),
    }
    fog.validate()?;
    Ok(fog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optical_fields_preserve_precision_and_reject_unsafe_edits() {
        let fog = FogVolume::default();
        let updated = edit(fog, 4, "0.20123456789012").unwrap();
        assert_eq!(
            updated.extinction_m_inverse.to_bits(),
            0.20123456789012_f64.to_bits()
        );
        assert_eq!(edit(fog, 7, "128").unwrap().samples, 128);
        assert!(!edit(fog, 0, "0").unwrap().enabled);
        for (index, text) in [
            (0, "2"),
            (1, "0"),
            (2, "NaN"),
            (3, "-1"),
            (4, "-0.001"),
            (5, "1.1"),
            (6, "-1"),
            (7, "0"),
            (7, "1.001"),
            (7, "129"),
            (8, "1"),
        ] {
            assert!(edit(fog, index, text).is_err(), "{index} {text}");
        }
        assert_eq!(member(1), member(3));
        assert_eq!(member(7), Some((ID, "samples")));
        assert_eq!(member(8), None);
    }
}
