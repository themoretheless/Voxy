//! Optional authored material overrides and a bounded directional light.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneMaterial {
    pub tint: [f32; 4],
    pub lit: bool,
}
impl Default for SceneMaterial {
    fn default() -> Self {
        Self {
            tint: [1.; 4],
            lit: true,
        }
    }
}
impl SceneMaterial {
    /// An authored light applies only to lit receivers. Absence is different
    /// from choosing to create a light with its default settings.
    pub fn direct_light(self, active: Option<DirectionalLight>) -> [f32; 4] {
        match active {
            Some(DirectionalLight {
                direction: [x, y, z],
                intensity,
                ..
            }) if self.lit => [x, y, z, intensity],
            _ => [0., 0., 1., 0.],
        }
    }

    /// Authored RGB light color for a lit receiver. Absence of a light keeps
    /// the default white (uncolored) behavior; unlit receivers get no color.
    pub fn light_color(self, active: Option<DirectionalLight>) -> [f32; 3] {
        if !self.lit {
            return [0.; 3];
        }
        active.map_or([1.; 3], |light| light.color)
    }

    pub fn valid(self) -> bool {
        self.tint[3].to_bits() == 1_f32.to_bits()
            && self
                .tint
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectionalLight {
    pub direction: [f32; 3],
    /// Authored RGB light color. Missing legacy JSON keeps the default white.
    #[serde(default = "default_light_color")]
    pub color: [f32; 3],
    pub intensity: f32,
}
fn default_light_color() -> [f32; 3] {
    [1.; 3]
}
impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            direction: [0.4, 0.8, 1.],
            color: [1.; 3],
            intensity: 0.8,
        }
    }
}
impl DirectionalLight {
    pub fn active(scene: &crate::SceneGraph) -> Option<(crate::NodeId, Self)> {
        scene
            .active_components::<Self>()
            .next()
            .map(|(owner, light)| (owner, *light))
    }

    pub fn valid(self) -> bool {
        let direction = glam::Vec3::from_array(self.direction);
        direction.is_finite()
            && direction.length_squared() > 1e-8
            && self
                .color
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
            && self.intensity.is_finite()
            && (0.0..=10.0).contains(&self.intensity)
    }

    /// Intensity-weighted RGB irradiance for volumetric scattering hosts.
    /// A default white light reproduces the old `[intensity; 3]` exactly.
    pub fn irradiance(self) -> [f32; 3] {
        [
            self.color[0] * self.intensity,
            self.color[1] * self.intensity,
            self.color[2] * self.intensity,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_receiver_requires_an_active_light() {
        let mut scene = crate::SceneGraph::new(2);
        let root = scene.spawn(None, Default::default()).unwrap();
        let lamp = scene.spawn(Some(root), Default::default()).unwrap();
        let material = SceneMaterial::default();
        let light = |scene: &crate::SceneGraph| DirectionalLight::active(scene).map(|(_, l)| l);
        let unlit = [0., 0., 1., 0.];
        assert_eq!(material.direct_light(light(&scene)), unlit);
        scene
            .insert_component(lamp, DirectionalLight::default())
            .unwrap();
        assert_eq!(material.direct_light(light(&scene)), [0.4, 0.8, 1., 0.8]);
        assert_eq!(
            SceneMaterial {
                lit: false,
                ..material
            }
            .direct_light(light(&scene)),
            unlit
        );
        scene.set_active(root, false).unwrap();
        assert_eq!(material.direct_light(light(&scene)), unlit);
    }

    #[test]
    fn light_color_is_authored_per_light_and_ignored_when_unlit() {
        let material = SceneMaterial::default();
        let light = DirectionalLight {
            direction: [0., 1., 0.],
            color: [0.9, 0.4, 0.2],
            intensity: 1.5,
        };
        assert_eq!(material.light_color(None), [1.; 3]);
        assert_eq!(material.light_color(Some(light)), [0.9, 0.4, 0.2]);
        let unlit = SceneMaterial {
            lit: false,
            ..material
        };
        assert_eq!(unlit.light_color(None), [0.; 3]);
        assert_eq!(unlit.light_color(Some(light)), [0.; 3]);
        assert_eq!(material.direct_light(Some(light)), [0., 1., 0., 1.5]);
        assert_eq!(light.irradiance(), [0.9 * 1.5, 0.4 * 1.5, 0.2 * 1.5]);
        assert_eq!(
            DirectionalLight::default().irradiance(),
            [DirectionalLight::default().intensity; 3]
        );
    }

    #[test]
    fn light_color_defaults_white_for_legacy_json_and_validates_range() {
        let legacy: DirectionalLight =
            serde_json::from_str(r#"{"direction":[0.4,0.8,1.0],"intensity":0.8}"#).unwrap();
        assert_eq!(legacy.color, [1.; 3]);
        assert_eq!(legacy.direction, DirectionalLight::default().direction);
        assert_eq!(legacy.intensity, DirectionalLight::default().intensity);
        assert!(legacy.valid());
        let colored: DirectionalLight = serde_json::from_str(
            r#"{"direction":[0.4,0.8,1.0],"color":[0.25,0.5,0.75],"intensity":0.8}"#,
        )
        .unwrap();
        assert_eq!(colored.color, [0.25, 0.5, 0.75]);
        assert!(colored.valid());
        let encoded = serde_json::to_value(colored).unwrap();
        assert_eq!(encoded["color"], serde_json::json!([0.25, 0.5, 0.75]));
        for color in [
            [-0.1, 0.5, 0.5],
            [1.1, 0.5, 0.5],
            [f32::NAN, 0.5, 0.5],
            [f32::INFINITY, 0.5, 0.5],
        ] {
            let invalid = DirectionalLight {
                color,
                ..DirectionalLight::default()
            };
            assert!(!invalid.valid(), "{color:?} must be rejected");
        }
        assert!(
            serde_json::from_str::<DirectionalLight>(
                r#"{"direction":[0.4,0.8,1.0],"color":[0.5,0.5],"intensity":0.8}"#
            )
            .is_err()
        );
    }
}
