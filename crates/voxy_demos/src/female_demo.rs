//! Real anatomical CC0 mesh with a nonlinear full-body skin shell bound to its rendered surface.
#[path = "resident_body.rs"]
pub mod resident_body;
use crate::DemoError;
use glam::Vec3;
use physics_bio::secondary_motion::{Config as SecondaryConfig, ContactPlane, SecondaryMotion};
mod hair_controls;
pub(crate) mod secondary_eyes;
#[path = "skin_light_diffusion.rs"]
mod skin_light_diffusion;
#[path = "surface_normals.rs"]
mod surface_normals;
#[cfg(test)]
#[path = "surface_normals_profile.rs"]
mod surface_normals_profile;
use crate::model_presentation as presentation_receipts;
use crate::{tissue_diagnostics, view_settings};
use physics_bio::skin::{
    Attachment, ContactScene, ContactSphere, Skin, SkinEmbedding, SkinMaterial, SolverConfig,
    SurfaceBinding,
};
use presentation_receipts::record as presentation_record;
use std::collections::HashMap;
use voxy_render::{ObjAsset, ObjLimits, SceneMesh, SceneVertex};
const BODY: &str =
    include_str!("../../../assets/characters/blender-female/prepared/body-forehead-refined.obj");
#[derive(Debug, PartialEq)]
struct SurfaceLightInput {
    points: Vec<[f32; 3]>,
    triangles: Vec<[usize; 3]>,
    source: Vec<[f64; 3]>,
}
const EYES: [&str; 2] = [
    include_str!("../../../assets/characters/blender-female/eye-l.obj"),
    include_str!("../../../assets/characters/blender-female/eye-r.obj"),
];
const PATCH: &str = include_str!(
    "../../../assets/characters/blender-female/prepared/body-forehead-refined-skin.json"
);
#[derive(Debug)]
pub struct FemaleDemo {
    rig: crate::female_rig::FemaleRig,
    grasp_mesh: Option<SceneMesh>,
    grasp_cache:
        std::collections::HashMap<String, (SceneMesh, Vec<Vec3>, crate::female_rig::PreparedGrasp)>,
    grasp_normals: Vec<Vec3>,
    pub hand_focus: bool,
    features: crate::female_features::FaceFeatures,
    pub pelvic: crate::female_pelvic::PelvicAnatomy,
    lid_contour: Option<crate::female_face::LidContour>,
    hair: crate::female_hair::FemaleHair,
    pub film: Option<crate::surface_film_preview::FilmPreview>,
    pub simulate_hair: bool,
    pub show_hair: bool,
    pub surface_diffusion_enabled: bool,
    pub resident_surface_light: bool,
    transmission_cache: std::cell::RefCell<crate::female_transmission::Cache>,
    relief_cache: std::cell::RefCell<crate::female_complexion::ReliefCache>,
    surface_light_guess: std::cell::RefCell<Option<Vec<[f64; 3]>>>,
    surface_light_input: std::cell::RefCell<Option<SurfaceLightInput>>,
    surface_light_normals: std::cell::RefCell<Vec<[f32; 3]>>,
    vertices: Vec<SceneVertex>,
    indices: Vec<u32>,
    // Immutable source topology: render mouth opening must not open the collider.
    body_collision_indices: Vec<u32>,
    body_vertices: usize,
    normals: Vec<Vec3>,
    prepared_normals: surface_normals::PreparedNormals,
    film_normal_selection: surface_normals::NormalSelection,
    embedding: SkinEmbedding,
    skin_rig: crate::female_rig::FemaleRig,
    targets: Vec<[f64; 3]>,
    last_residual: f64,
    min_area_ratio: f64,
    last_step_ms: f64,
    /// Elapsed solver time in milliseconds, skin then hair (they run concurrently).
    pub solver_ms: [f64; 2],
    skin: Skin,
    skin_reference_rest: Vec<[f64; 3]>,
    attachments: Vec<Attachment>,
    probe_anchor: usize,
    probe_center: [f64; 3],
    probe_depth: f64,
    probe_force: f64,
    pub probe_enabled: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub pressing: bool,
    pub show_skin: bool,
    pub show_complexion: bool,
    pub preview_camera_eye: Option<Vec3>,
    pub preview_expression: Option<crate::female_face::FacePose>,
    pub show_strain: bool,
    pub parameter_file: Option<std::path::PathBuf>,
    parameter_revision: Option<std::time::SystemTime>,
    film_revision: Option<std::time::SystemTime>,
    view_revision: Option<std::time::SystemTime>,
    last_hot_reload_poll: Option<std::time::Instant>,
    last_presentation_receipt: Option<std::time::Instant>,
    pub face_parameters: crate::face_parameters::FaceParameters,
    pub face_parameter_file: Option<std::path::PathBuf>,
    face_parameter_revision: Option<std::time::SystemTime>,
    pub hair_parameters: crate::hair_parameters::HairParameters,
    pub hair_parameter_file: Option<std::path::PathBuf>,
    hair_parameter_revision: Option<std::time::SystemTime>,
    pub body_parameters: crate::body_parameters::BodyParameters,
    cold_response: Option<crate::body_parameters::ColdResponse>,
    pub secondary_only: bool,
    pub gpu_secondary_fast: bool,
    last_pelvic_vertex_range: std::cell::Cell<[usize; 2]>,
    pub rig_pose_only: bool,
    pub animation_only: bool,
    /// Opt-in: when `animation_only` + authored grounded gait (walk/jog/...)
    /// are active, step the hair solver once per `advance` against the freshly
    /// published gait pose (roots follow the head; collider uses the posed
    /// body). Default `false` keeps skeleton-preview callers hair-free.
    pub gait_hair_physics: bool,
    grounded_playback: Option<crate::humanoid_locomotion::GroundedPlayback>,
    physical_stance: Option<crate::female_physical_stance::PhysicalStance>,
    regions: Vec<crate::volume_regions::Region>,
    secondary: [SecondaryMotion; 4],
    animation_time: f64,
    time: f64,
    accumulator: f64,
    pub steps: usize,
    max_displacement: f64,
}
// Own only mutable substep candidates, never clone immutable model/groom data.
struct PreparedDemoSubstep {
    skin: Skin,
    hair: Option<crate::female_hair::PreparedHairStep>,
    lashes: Vec<SecondaryMotion>,
    secondary: [SecondaryMotion; 4],
    regions: Option<Vec<crate::volume_regions::Region>>,
    attachments: Vec<Attachment>,
    cold_response: Option<crate::body_parameters::ColdResponse>,
    targets: Vec<[f64; 3]>,
    time: f64,
    animation_time: f64,
    steps: usize,
    accumulator: f64,
    max_displacement: f64,
    solver_ms: [f64; 2],
    last_step_ms: f64,
    last_residual: f64,
    min_area_ratio: f64,
    probe_center: [f64; 3],
    probe_depth: f64,
    probe_force: f64,
}
fn point(value: &serde_json::Value) -> Result<[f64; 3], Box<dyn std::error::Error>> {
    let a = value.as_array().ok_or("invalid skin vector")?;
    if a.len() != 3 {
        return Err("invalid skin vector size".into());
    }
    Ok([
        a[0].as_f64().ok_or("invalid skin number")?,
        a[1].as_f64().ok_or("invalid skin number")?,
        a[2].as_f64().ok_or("invalid skin number")?,
    ])
}
fn ids(value: &serde_json::Value) -> Result<[usize; 3], Box<dyn std::error::Error>> {
    let a = value.as_array().ok_or("invalid skin indices")?;
    if a.len() != 3 {
        return Err("invalid skin indices size".into());
    }
    Ok([
        usize::try_from(a[0].as_u64().ok_or("invalid index")?)?,
        usize::try_from(a[1].as_u64().ok_or("invalid index")?)?,
        usize::try_from(a[2].as_u64().ok_or("invalid index")?)?,
    ])
}
#[cfg(test)]
mod repaired_pose_export_tests {
    #[test]
    #[ignore = "exports actual repaired render surface for static posed collision audit"]
    fn export_repaired_body_pose_surfaces() {
        use std::io::Write;
        let directory = std::env::var("VOXY_BODY_POSE_EXPORT")
            .unwrap_or_else(|_| "/tmp/voxy-repaired-body-poses".into());
        std::fs::create_dir_all(&directory).unwrap();
        let mut model = super::FemaleDemo::male_from_assets(
            include_str!(
                "../../../assets/characters/blender-male/body-repaired-render-candidate.obj"
            ),
            include_str!(
                "../../../assets/characters/blender-male/body-repaired-skin-candidate.json"
            ),
        )
        .unwrap();
        model.animation_only = true;
        model.surface_diffusion_enabled = false;
        let baseline = model.body_parameters;
        let configurations = if std::env::var_os("VOXY_BODY_MORPH_EXPORT").is_some() {
            vec![
                (1.75, serde_json::json!({"height_cm":190.})),
                (
                    1.75,
                    serde_json::json!({"weight_kg":100.,"leg_length":1.2,"arm_length":1.2}),
                ),
            ]
        } else {
            vec![
                (0., serde_json::json!({})),
                (1.75, serde_json::json!({})),
                (3., serde_json::json!({})),
            ]
        };
        let mut samples = Vec::new();
        for (index, (time, patch)) in configurations.into_iter().enumerate() {
            model
                .set_body_parameters(baseline.patched(&patch).unwrap())
                .unwrap();
            model.preview_pose(time);
            let mesh = model.mesh().unwrap();
            let path = std::path::Path::new(&directory).join(format!("pose-{index}.obj"));
            let mut file = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
            for vertex in &mesh.vertices()[..model.body_vertices] {
                let p = vertex.position;
                assert!(p.iter().all(|x| x.is_finite()));
                writeln!(file, "v {} {} {}", p[0], p[1], p[2]).unwrap();
            }
            let mut triangles = 0;
            for t in mesh.indices().chunks_exact(3) {
                if t.iter().all(|&v| (v as usize) < model.body_vertices) {
                    writeln!(file, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1).unwrap();
                    triangles += 1;
                }
            }
            file.flush().unwrap();
            samples.push(serde_json::json!({"path":path,"time_s":time,"parameters":model.body_parameters.to_json(),"vertices":model.body_vertices,"triangles":triangles}));
        }
        let report = serde_json::json!({"samples":samples,"animation_only":true,"scope":"actual body render vertices after rig/face deformation and mouth-seal removal; no XPBD dynamic advance or CCD"});
        std::fs::write(
            std::path::Path::new(&directory).join("samples.json"),
            report.to_string(),
        )
        .unwrap();
        println!("{report}");
    }
}
#[allow(dead_code)]
impl FemaleDemo {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Self::from_assets(BODY, EYES, PATCH)
    }
    pub fn female_from_assets(
        body_source: &str,
        patch: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::from_assets(body_source, EYES, patch)
    }
    /// Install one shared immutable source asset with separate bindings for the
    /// render and physical-shell rig identities. Only a fresh model can switch.
    pub fn enable_authored_jump(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.steps != 0 || self.time != 0. {
            return Err("authored jump must be selected before simulation".into());
        }
        self.install_authored_jump_source(Self::load_authored_locomotion_source()?)
    }
    fn load_authored_locomotion_source()
    -> Result<std::sync::Arc<voxy_model::ModelAsset>, Box<dyn std::error::Error>> {
        let source = voxy_model::ModelAsset::parse(
            include_bytes!(
                "../../../assets/animation/quaternius-universal/glTF/AnimationLibrary_Godot_Standard.gltf"
            ),
            &[include_bytes!(
                "../../../assets/animation/quaternius-universal/glTF/AnimationLibrary_Godot_Standard.bin"
            )],
            voxy_model::ModelLimits::default(),
        )?;
        Ok(std::sync::Arc::new(
            crate::humanoid_locomotion::prepare_quaternius_gait_source(source)?,
        ))
    }
    pub fn enable_authored_gait(
        &mut self,
        clip: crate::humanoid_locomotion::LocomotionClip,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.steps != 0 || self.time != 0. || !self.animation_only {
            return Err("grounded preview must be selected before animation starts".into());
        }
        self.install_authored_gait_source(Self::load_authored_locomotion_source()?, clip)
    }
    fn install_authored_gait_source(
        &mut self,
        source: std::sync::Arc<voxy_model::ModelAsset>,
        clip: crate::humanoid_locomotion::LocomotionClip,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let render = std::sync::Arc::new(crate::humanoid_locomotion::VoxyHumanoidLocomotion::new(
            source.clone(),
            &self.rig.skeleton,
        )?);
        let shell = std::sync::Arc::new(crate::humanoid_locomotion::VoxyHumanoidLocomotion::new(
            source,
            &self.skin_rig.skeleton,
        )?);
        // Validate both identities before publishing either rig binding.
        render.pose_phase_in_place(clip, 0., &self.rig.skeleton)?;
        shell.pose_phase_in_place(clip, 0., &self.skin_rig.skeleton)?;
        let player = crate::humanoid_locomotion::GroundedPlayback::new(&render, clip)?;
        self.rig.install_authored_gait(render, clip)?;
        self.skin_rig.install_authored_gait(shell, clip)?;
        self.publish_grounded_player(player)?;
        Ok(())
    }
    pub fn enable_physical_stance(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.time != 0. || self.steps != 0 || self.grounded_playback.is_some() {
            return Err("physical stance must be selected before playback".into());
        }
        if std::env::var_os("VOXY_GPU_SECONDARY").is_some() {
            return Err("physical stance palette is not connected to GPU secondary preview".into());
        }
        let mut stance =
            crate::female_physical_stance::PhysicalStance::new(&self.rig, &self.vertices)?;
        stance.step(&self.rig, crate::female_physical_stance::STEP)?;
        self.time = crate::female_physical_stance::STEP;
        self.animation_time = self.time;
        self.animation_only = true;
        self.pressing = false;
        self.physical_stance = Some(stance);
        Ok(())
    }
    pub fn has_grounded_playback(&self) -> bool {
        self.grounded_playback.is_some()
    }
    fn publish_grounded_player(
        &mut self,
        player: crate::humanoid_locomotion::GroundedPlayback,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let render = player
            .pose_in_place(
                self.rig
                    .grounded_binding()
                    .ok_or("missing render gait binding")?,
                &self.rig.skeleton,
            )?
            .0;
        let shell = player
            .pose_in_place(
                self.skin_rig
                    .grounded_binding()
                    .ok_or("missing shell gait binding")?,
                &self.skin_rig.skeleton,
            )?
            .0;
        let selected = player.selected();
        self.rig.publish_grounded_pose(render, selected);
        self.skin_rig.publish_grounded_pose(shell, selected);
        self.grounded_playback = Some(player);
        Ok(())
    }
    pub fn select_grounded_gait(
        &mut self,
        clip: crate::humanoid_locomotion::LocomotionClip,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut candidate = self
            .grounded_playback
            .clone()
            .ok_or("grounded preview is not enabled")?;
        candidate.transition_to(clip, 0.25)?;
        self.publish_grounded_player(candidate)
    }
    fn install_authored_jump_source(
        &mut self,
        source: std::sync::Arc<voxy_model::ModelAsset>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let render = std::sync::Arc::new(crate::humanoid_locomotion::VoxyHumanoidLocomotion::new(
            source.clone(),
            &self.rig.skeleton,
        )?);
        let shell = std::sync::Arc::new(crate::humanoid_locomotion::VoxyHumanoidLocomotion::new(
            source,
            &self.skin_rig.skeleton,
        )?);
        // Validate both before publishing either binding.
        self.rig.authored_jump_pose(&render, 0.)?;
        self.skin_rig.authored_jump_pose(&shell, 0.)?;
        self.rig.install_authored_jump(render);
        self.skin_rig.install_authored_jump(shell);
        self.grounded_playback = None;
        Ok(())
    }
    pub fn new_male() -> Result<Self, Box<dyn std::error::Error>> {
        Self::male_from_assets(
            include_str!(
                "../../../assets/characters/blender-male/body-repaired-render-candidate.obj"
            ),
            include_str!(
                "../../../assets/characters/blender-male/body-repaired-skin-candidate.json"
            ),
        )
    }
    pub fn male_from_assets(
        body_source: &str,
        patch: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut model = Self::from_assets(
            body_source,
            [
                include_str!("../../../assets/characters/blender-male/eye-l.obj"),
                include_str!("../../../assets/characters/blender-male/eye-r.obj"),
            ],
            patch,
        )?;
        model.body_parameters.body_model = crate::body_parameters::BodyModel::Male;
        model.show_hair = false;
        model.simulate_hair = false;
        Ok(model)
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn from_assets(
        body_source: &str,
        eyes: [&str; 2],
        patch: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let body = ObjAsset::parse(body_source, ObjLimits::default())?;
        let mut vertices = body.mesh.vertices().to_vec();
        let mut indices = body.mesh.indices().to_vec();
        let body_vertices = vertices.len();
        let mut normals: Vec<Vec3> = body
            .normals
            .into_iter()
            .map(|n| Vec3::from_array(n.unwrap_or([0.0, 1.0, 0.0])))
            .collect();
        let mut lookup: HashMap<[u32; 3], Vec<usize>> = HashMap::new();
        for (i, v) in vertices.iter().enumerate() {
            lookup
                .entry(v.position.map(f32::to_bits))
                .or_default()
                .push(i);
        }
        for eye in eyes {
            let eye = ObjAsset::parse(eye, ObjLimits::default())?;
            let (eye_vertices, eye_indices) = crate::female_eyes::refined_globe(&eye.mesh);
            let offset = u32::try_from(vertices.len())?;
            normals.extend(eye_vertices.iter().map(|v| {
                let p = Vec3::from_array(v.position);
                (p - crate::female_eyes::center(p.x)).normalize()
            }));
            vertices.extend(eye_vertices);
            indices.extend(eye_indices.iter().map(|i| i + offset));
        }
        let data: serde_json::Value = serde_json::from_str(patch)?;
        let positions: Vec<_> = data["positions"]
            .as_array()
            .ok_or("missing skin points")?
            .iter()
            .map(point)
            .collect::<Result<_, _>>()?;
        let triangles: Vec<_> = data["triangles"]
            .as_array()
            .ok_or("missing skin triangles")?
            .iter()
            .map(ids)
            .collect::<Result<_, _>>()?;
        let pins: Vec<_> = data["pins"]
            .as_array()
            .ok_or("missing skin pins")?
            .iter()
            .map(|v| {
                usize::try_from(v.as_u64().ok_or("invalid skin pin")?).map_err(|_| "invalid pin")
            })
            .collect::<Result<_, _>>()?;
        let count = triangles.len();
        let mut skin = Skin::new(
            positions,
            triangles,
            &pins,
            SkinMaterial::default(),
            data["directions"]
                .as_array()
                .ok_or("missing skin directions")?
                .iter()
                .map(point)
                .collect::<Result<_, _>>()?,
        )?;
        skin.set_element_workers(
            std::thread::available_parallelism().map_or(1, |n| n.get().min(8)),
        )?;
        // Illustrative regional stiffness; topology and surface mass density are retained.
        let stiffness: Vec<_> = skin
            .triangles()
            .iter()
            .map(|ids| {
                let p: [f64; 3] = std::array::from_fn(|k| {
                    ids.iter().map(|&i| skin.rest_positions()[i][k] / 3.).sum()
                });
                if p[0].abs() > 0.30 && p[1] < 0.15 {
                    1.6
                } else if (0.24..0.48).contains(&p[1]) && p[0].abs() < 0.18 {
                    0.7
                } else if (0.02..0.24).contains(&p[1]) && p[0].abs() < 0.17 {
                    0.85
                } else {
                    1.0
                }
            })
            .collect();
        skin.set_face_properties(&stiffness, &vec![1.; stiffness.len()])?;
        let mut bindings = Vec::new();
        let mut covered = vec![false; body_vertices];
        for b in data["bindings"].as_array().ok_or("missing skin bindings")? {
            let position = point(&b["position"])?;
            let key = position.map(|v| (v as f32).to_bits());
            let matches = lookup
                .get(&key)
                .ok_or("skin binding has no rendered vertex")?;
            let triangle = usize::try_from(b["triangle"].as_u64().ok_or("invalid binding face")?)?;
            let weights = point(&b["weights"])?;
            for &vertex in matches {
                if covered[vertex] {
                    continue;
                }
                covered[vertex] = true;
                bindings.push(SurfaceBinding {
                    vertex,
                    triangle,
                    weights,
                });
            }
        }
        let embedding = SkinEmbedding::new(
            body_vertices,
            skin.positions().len(),
            skin.triangles().to_vec(),
            bindings,
            true,
        )?;
        let skin_vertices: Vec<_> = skin
            .rest_positions()
            .iter()
            .map(|p| SceneVertex {
                position: p.map(|v| v as f32),
                uv: [0.; 2],
                color: [1.; 4],
            })
            .collect();
        let skin_rig = crate::female_rig::FemaleRig::new(&skin_vertices)?;
        let targets = skin_rig.pose_points(skin.rest_positions(), 0.);
        let attachments = skin
            .rest_positions()
            .iter()
            .enumerate()
            .map(|(i, &target)| {
                let smooth = |a: f64, b: f64, x: f64| {
                    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                };
                // Thin skin over the forearm/hand is supported more tightly
                // than soft torso tissue. Blend the foundation across the elbow.
                let bony =
                    smooth(0.20, 0.27, target[0].abs()) * (1.0 - smooth(0.24, 0.36, target[1]));
                Attachment {
                    vertex: i,
                    target,
                    velocity: [0.0; 3],
                    stiffness: skin.masses()[i] / skin.material().area_density()
                        * 250_000.0
                        * (1.0 + 3.0 * bony),
                    viscosity: skin.masses()[i] / skin.material().area_density() * 1_000.0,
                }
            })
            .collect();
        println!(
            "BODY MODEL: {} vertices, {} triangles; actual surface skin: {} vertices, {} triangles; {} render bindings",
            body_vertices,
            body.mesh.indices().len() / 3,
            skin.positions().len(),
            count,
            embedding.bindings().len()
        );
        let mut rig = crate::female_rig::FemaleRig::new(&vertices)?;
        rig.bind_hand_surface(&vertices, &indices)?;
        let hair =
            crate::female_hair::FemaleHair::new(&vertices[..body_vertices], body.mesh.indices())?;
        let probe_anchor = skin
            .rest_positions()
            .iter()
            .enumerate()
            .filter(|(_, p)| p[0].abs() < 0.06 && (0.08..0.24).contains(&p[1]))
            .max_by(|(_, a), (_, b)| a[2].total_cmp(&b[2]))
            .map(|(i, _)| i)
            .ok_or("missing anterior probe anchor")?;
        let mut probe_center = targets[probe_anchor];
        probe_center[2] += 0.031;
        let regions = crate::volume_regions::Region::build(&vertices[..body_vertices])?;
        let features =
            crate::female_features::FaceFeatures::new(&vertices[..body_vertices], &indices);
        let pelvic = crate::female_pelvic::PelvicAnatomy::new(&vertices[..body_vertices], &indices);
        let lid_contour = (std::env::var("VOXY_EXPERIMENTAL_LID_CONTOUR").as_deref() != Ok("0"))
            .then(|| crate::female_face::LidContour::new(&vertices[..body_vertices], &indices));
        let lip_triangles = crate::female_features::open_mouth_surface(&vertices, &mut indices);
        eprintln!("Facial render mouth opening: {lip_triangles} seal triangles");
        let prepared_normals = surface_normals::PreparedNormals::new(&vertices, &indices);
        let film_normal_selection =
            prepared_normals.prepare_selection(vertices.len(), pelvic.body_recess_indices());
        Ok(Self {
            prepared_normals,
            film_normal_selection,
            grasp_mesh: None,
            grasp_cache: std::collections::HashMap::new(),
            grasp_normals: Vec::new(),
            hand_focus: false,
            rig,
            features,
            pelvic,
            lid_contour,
            hair,
            film: None,
            show_hair: true,
            simulate_hair: std::env::var("VOXY_SKIN_ONLY").as_deref() != Ok("1"),
            surface_diffusion_enabled: true,
            resident_surface_light: false,
            transmission_cache: Default::default(),
            relief_cache: Default::default(),
            surface_light_guess: Default::default(),
            surface_light_input: Default::default(),
            surface_light_normals: Default::default(),
            vertices,
            indices,
            body_collision_indices: body.mesh.indices().to_vec(),
            body_vertices,
            normals,
            embedding,
            skin_rig,
            targets,
            last_residual: 0.,
            min_area_ratio: 1.,
            last_step_ms: 0.,
            solver_ms: [0.; 2],
            skin_reference_rest: skin.rest_positions().to_vec(),
            skin,
            attachments,
            probe_anchor,
            probe_center,
            probe_depth: 0.,
            probe_force: 0.,
            probe_enabled: false,
            yaw: 0.15,
            pitch: 0.0,
            distance: 2.4,
            pressing: false,
            show_skin: false,
            show_complexion: true,
            preview_camera_eye: None,
            preview_expression: None,
            show_strain: false,
            regions,
            parameter_file: None,
            parameter_revision: None,
            film_revision: None,
            view_revision: None,
            last_hot_reload_poll: None,
            last_presentation_receipt: None,
            body_parameters: Default::default(),
            cold_response: None,
            face_parameters: Default::default(),
            face_parameter_file: None,
            face_parameter_revision: None,
            hair_parameters: Default::default(),
            hair_parameter_file: None,
            hair_parameter_revision: None,
            secondary_only: false,
            gpu_secondary_fast: false,
            last_pelvic_vertex_range: std::cell::Cell::new([0, 0]),
            rig_pose_only: false,
            animation_only: false,
            gait_hair_physics: false,
            grounded_playback: None,
            physical_stance: None,
            secondary: std::array::from_fn(|i| {
                SecondaryMotion::new(SecondaryConfig {
                    frequency: if i < 2 { 3.5 } else { 3.8 },
                    damping_ratio: 0.16,
                })
                .expect("valid secondary material")
            }),
            animation_time: 0.0,
            time: 0.0,
            accumulator: 0.0,
            steps: 0,
            max_displacement: 0.0,
        })
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn set_body_parameters(
        &mut self,
        parameters: crate::body_parameters::BodyParameters,
    ) -> Result<(), &'static str> {
        parameters.validate()?;
        if parameters == self.body_parameters {
            return Ok(());
        }
        let mut geometry_parameters = parameters;
        geometry_parameters.areola_radius_mm = self.body_parameters.areola_radius_mm;
        geometry_parameters.areola_pigmentation = self.body_parameters.areola_pigmentation;
        geometry_parameters.left_areola_size = self.body_parameters.left_areola_size;
        geometry_parameters.right_areola_size = self.body_parameters.right_areola_size;
        if geometry_parameters == self.body_parameters {
            self.body_parameters = parameters;
            return Ok(());
        }
        if parameters.body_model != self.body_parameters.body_model || self.film.is_some() {
            let mut replacement = match parameters.body_model {
                crate::body_parameters::BodyModel::Male => Self::new_male(),
                crate::body_parameters::BodyModel::Female => Self::new(),
            }
            .map_err(|_| "cannot load requested body source")?;
            if let Some(source) = self.rig.authored_jump_source() {
                replacement
                    .install_authored_jump_source(source)
                    .map_err(|_| "cannot bind authored jump to replacement model")?;
            }
            if let Some((source, clip)) = self.rig.authored_gait_source() {
                replacement
                    .install_authored_gait_source(source, clip)
                    .map_err(|_| "cannot bind authored gait to replacement model")?;
                if let Some(player) = &self.grounded_playback {
                    replacement
                        .publish_grounded_player(player.clone())
                        .map_err(|_| "cannot preserve grounded playback on replacement model")?;
                }
            }
            let same_source = parameters.body_model == self.body_parameters.body_model;
            replacement.animation_only = self.animation_only;
            replacement.secondary_only = self.secondary_only;
            replacement.gpu_secondary_fast = self.gpu_secondary_fast;
            replacement.rig_pose_only = self.rig_pose_only;
            if same_source {
                // Force a rebase even when resetting to source defaults at a nonzero pose time.
                replacement.body_parameters = self.body_parameters;
                replacement.time = self.time;
                replacement.animation_time = self.animation_time;
                replacement.accumulator = self.accumulator;
                replacement.steps = self.steps;
                replacement.simulate_hair = self.simulate_hair;
                replacement.show_hair = self.show_hair;
                replacement.pressing = self.pressing;
                replacement.probe_enabled = self.probe_enabled;
            }
            replacement.set_body_parameters(parameters)?;
            if let Some(film) = &self.film {
                let indices: Vec<_> = replacement
                    .indices
                    .chunks_exact(3)
                    .filter(|t| t.iter().all(|&i| (i as usize) < replacement.body_vertices))
                    .flatten()
                    .copied()
                    .collect();
                replacement.film = Some(if same_source {
                    film.rebound_same_body(
                        &replacement.vertices[..replacement.body_vertices],
                        &indices,
                    )?
                } else {
                    film.remapped_body(
                        &replacement.vertices[..replacement.body_vertices],
                        &indices,
                        self.body_parameters.body_model,
                    )?
                });
            }
            replacement.parameter_file.clone_from(&self.parameter_file);
            replacement.parameter_revision = self.parameter_revision;
            replacement.film_revision = self.film_revision;
            replacement.view_revision = self.view_revision;
            replacement.last_hot_reload_poll = self.last_hot_reload_poll;
            replacement
                .face_parameter_file
                .clone_from(&self.face_parameter_file);
            replacement.face_parameter_revision = self.face_parameter_revision;
            replacement.face_parameters = self.face_parameters.clone();
            replacement
                .hair_parameter_file
                .clone_from(&self.hair_parameter_file);
            replacement.hair_parameter_revision = self.hair_parameter_revision;
            replacement
                .rebuild_hair(self.hair_parameters.clone())
                .map_err(|_| "cannot rebuild requested hairstyle on replacement model")?;
            replacement.show_skin = self.show_skin;
            replacement.show_strain = self.show_strain;
            replacement.show_complexion = self.show_complexion;
            replacement.surface_diffusion_enabled = self.surface_diffusion_enabled;
            replacement.resident_surface_light = self.resident_surface_light;
            replacement.animation_only = self.animation_only;
            replacement.secondary_only = self.secondary_only;
            replacement.gpu_secondary_fast = self.gpu_secondary_fast;
            replacement.rig_pose_only = self.rig_pose_only;
            replacement.yaw = self.yaw;
            replacement.pitch = self.pitch;
            replacement.distance = self.distance;
            replacement.preview_camera_eye = self.preview_camera_eye;
            replacement.preview_expression = self.preview_expression;
            replacement.cold_response = self.cold_response;
            replacement.hand_focus = self.hand_focus;
            if replacement.film.is_some() {
                let mesh = replacement
                    .mesh()
                    .map_err(|_| "invalid replacement fluid substrate")?;
                if let Some(film) = replacement.film.as_mut() {
                    film.update_substrate(mesh.vertices())?;
                }
            }
            *self = replacement;
            return Ok(());
        }
        let body_indices = &self.body_collision_indices;
        parameters.surface_quality(&self.vertices[..self.body_vertices], body_indices)?;
        let hair =
            crate::female_hair::FemaleHair::new_parameterized_with_groom_and_hair_parameters(
                &self.vertices[..self.body_vertices],
                body_indices,
                parameters,
                false,
                self.hair_parameters.clone(),
            )?;
        let regions = crate::volume_regions::Region::build_parameterized(
            &self.vertices[..self.body_vertices],
            parameters,
        )?;
        let rest: Vec<_> = self
            .skin_reference_rest
            .iter()
            .map(|p| {
                if parameters == Default::default() {
                    *p
                } else {
                    parameters.transform(p.map(|x| x as f32)).map(f64::from)
                }
            })
            .collect();
        let mut skin = self.skin.rebased(rest)?;
        let mut targets = if self.secondary_only {
            if self.animation_only {
                self.skin_reference_rest.clone()
            } else {
                self.skin_rig
                    .jump_pose_points(&self.skin_reference_rest, self.time)
            }
        } else {
            self.skin_rig
                .pose_points(&self.skin_reference_rest, self.time as f32)
        };
        for target in &mut targets {
            if !self.animation_only {
                target[1] += self.root_bob(self.time);
            }
            if parameters != Default::default() {
                *target = parameters
                    .transform(target.map(|x| x as f32))
                    .map(f64::from);
            }
        }
        skin.set_state(targets.clone(), vec![[0.; 3]; targets.len()])?;
        let mut attachments = self.attachments.clone();
        for (i, attachment) in attachments.iter_mut().enumerate() {
            let scale = skin.masses()[i] / self.skin.masses()[i];
            attachment.stiffness *= scale;
            attachment.viscosity *= scale;
            attachment.target = targets[i];
            attachment.velocity = [0.; 3];
        }
        // Publish only after the rebuilt shell and all dependent state validate.
        self.skin = skin;
        self.hair = hair;
        self.targets = targets;
        self.attachments = attachments;
        self.probe_center = self.targets[self.probe_anchor];
        self.probe_center[2] += 0.031;
        self.probe_depth = 0.;
        self.probe_force = 0.;
        self.regions = regions;
        self.body_parameters = parameters;
        for state in &mut self.secondary {
            state.reset();
        }
        Ok(())
    }
    pub fn enable_film(
        &mut self,
        center: [f64; 3],
        radius: f64,
        volume_m3: f64,
    ) -> Result<(), &'static str> {
        self.film = Some(crate::surface_film_preview::FilmPreview::new(
            &self.vertices[..self.body_vertices],
            &self
                .indices
                .chunks_exact(3)
                .filter(|t| t.iter().all(|&i| (i as usize) < self.body_vertices))
                .flatten()
                .copied()
                .collect::<Vec<_>>(),
            center,
            radius,
            volume_m3,
        )?);
        Ok(())
    }
    // One trajectory drives the rendered root, hair attachments and tissue excitation.
    // The returned acceleration is the analytic second derivative of the position.
    fn root_motion(&self, time: f64) -> (f64, f64) {
        if !self.secondary_only || self.animation_only {
            return (0.0, 0.0);
        }
        let motion = crate::jump_motion::sample(time);
        (motion.height, motion.acceleration)
    }
    fn root_bob(&self, time: f64) -> f64 {
        self.root_motion(time).0
    }
    fn face_pose(&self) -> crate::female_face::FacePose {
        let mut pose = self
            .preview_expression
            .unwrap_or_else(|| crate::female_face::FacePose::sample(self.time as f32));
        let camera = self.preview_camera_eye.unwrap_or_else(|| self.eye());
        let local = self
            .hair_head_matrix(self.time)
            .inverse()
            .transform_point3(camera);
        for (index, side) in [1., -1.].into_iter().enumerate() {
            let direction = (local - crate::female_eyes::center(side)).normalize();
            if direction.z > 0.3 {
                pose.gaze_offsets[index] = [
                    direction.x.atan2(direction.z).clamp(-0.22, 0.22),
                    (-direction.y).asin().clamp(-0.15, 0.15),
                ];
            }
        }
        pose
    }
    /// Head transform, gaze, pupil and lid closure for the generated eyes at the
    /// current pose; the same values that place the legacy globes.
    #[must_use]
    pub fn eye_frame(&self) -> crate::female_generated_eyes::EyeFrame {
        crate::female_generated_eyes::EyeFrame::from_pose(
            self.hair_head_matrix(self.time),
            self.face_pose(),
            self.face_parameters
                .value("pupil_diameter_mm")
                .unwrap_or(4.05)
                * 0.0005,
        )
    }
}

mod presentation;

#[allow(dead_code)]
impl FemaleDemo {
    fn exchange_substep(&mut self, staged: &mut PreparedDemoSubstep) {
        macro_rules! exchange {($($field:ident),*)=>{$(std::mem::swap(&mut self.$field,&mut staged.$field);)*};}
        exchange!(
            skin,
            secondary,
            attachments,
            cold_response,
            targets,
            time,
            animation_time,
            steps,
            accumulator,
            max_displacement,
            solver_ms,
            last_step_ms,
            last_residual,
            min_area_ratio,
            probe_center,
            probe_depth,
            probe_force
        );
        if let Some(hair) = &mut staged.hair {
            self.hair.exchange_prepared(hair);
        }
        if let Some(regions) = &mut staged.regions {
            std::mem::swap(&mut self.regions, regions);
        }
        self.features.exchange_lashes(&mut staged.lashes);
    }
    fn publish_substep(
        &mut self,
        mut staged: PreparedDemoSubstep,
        dt: f64,
    ) -> Result<(), &'static str> {
        self.exchange_substep(&mut staged);
        let result = (|| {
            if self.film.is_some() {
                let vertices = self.film_substrate_vertices()?;
                if let Some(film) = self.film.as_mut() {
                    film.advance(&vertices, dt)?;
                }
            }
            Ok(())
        })();
        if result.is_err() {
            self.exchange_substep(&mut staged);
        }
        result
    }
    pub fn advance(&mut self, dt: f64) -> Result<(), &'static str> {
        self.advance_impl(dt, None, None)
    }
    pub fn advance_with_hair_solver(
        &mut self,
        dt: f64,
        solver: &mut (dyn physics::hair::HairLinearSolver + Send),
    ) -> Result<(), &'static str> {
        self.advance_impl(dt, Some(solver), None)
    }
    // On a grounded animation the rig has already sampled this exact
    // pose before the independent groom solve. Let a synchronous native
    // scene build its CPU-lit body during that solve, without queuing
    // another frame or advancing either clock again.
    pub(crate) fn advance_with_gait_body(
        &mut self,
        dt: f64,
    ) -> Result<Option<Result<voxy_render::SceneMesh, voxy_render::SceneError>>, &'static str> {
        let mut body = None;
        self.advance_impl(dt, None, Some(&mut body))?;
        Ok(body)
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn advance_impl(
        &mut self,
        dt: f64,
        mut hair_solver: Option<&mut (dyn physics::hair::HairLinearSolver + Send)>,
        gait_body: Option<&mut Option<Result<voxy_render::SceneMesh, voxy_render::SceneError>>>,
    ) -> Result<(), &'static str> {
        if self.rig_pose_only {
            return Err("pose-only rig preview cannot advance physical state");
        }
        let uninitialized_watch = (self.face_parameter_file.is_some()
            && self.face_parameter_revision.is_none())
            || (self.hair_parameter_file.is_some() && self.hair_parameter_revision.is_none())
            || (self.parameter_file.is_some() && self.parameter_revision.is_none());
        let should_poll_hot_reload = (self.face_parameter_file.is_some()
            || self.hair_parameter_file.is_some()
            || self.parameter_file.is_some())
            && (uninitialized_watch
                || self
                    .last_hot_reload_poll
                    .is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(250)));
        if should_poll_hot_reload {
            self.last_hot_reload_poll = Some(std::time::Instant::now());
            if let Some(path) = &self.face_parameter_file
                && let Ok(revision) = std::fs::metadata(path).and_then(|m| m.modified())
                && self.face_parameter_revision != Some(revision)
            {
                match std::fs::read_to_string(path)
                    .map_err(DemoError::from)
                    .and_then(|text| crate::face_parameters::FaceParameters::from_json(&text))
                {
                    Ok(parameters) => {
                        self.face_parameters = parameters;
                        eprintln!("Face preset applied: {}", path.display());
                    }
                    Err(error) => eprintln!("Face parameter reload rejected: {error}"),
                }
                self.face_parameter_revision = Some(revision);
            }
            self.poll_hair_parameter_file();
            if let Some(path) = &self.parameter_file
                && let Ok(revision) = std::fs::metadata(path).and_then(|m| m.modified())
                && self.parameter_revision != Some(revision)
            {
                match std::fs::read_to_string(path)
                    .map_err(DemoError::from)
                    .and_then(|text| {
                        crate::body_parameters::BodyParameters::from_json(&text)
                            .map_err(|e| DemoError::Message(e.to_string()))
                    }) {
                    Ok(parameters) => {
                        if let Err(error) = self.set_body_parameters(parameters) {
                            eprintln!("Body geometry rebuild rejected: {error}");
                        }
                    }
                    Err(error) => eprintln!("Body parameter reload rejected: {error}"),
                }
                self.parameter_revision = Some(revision);
            }

            if let Some(body_path) = &self.parameter_file {
                let path = view_settings::path(body_path);
                if let Ok(revision) = std::fs::metadata(&path).and_then(|m| m.modified())
                    && self.view_revision != Some(revision)
                {
                    match view_settings::ViewSettings::read(&path) {
                        Ok(settings) => {
                            self.show_strain = settings.mode == "strain";
                            self.show_skin = settings.mode == "displacement";
                        }
                        Err(error) => eprintln!("View reload rejected: {error}"),
                    }
                    self.view_revision = Some(revision);
                }
            }
            if let (Some(body_path), Some(film)) = (&self.parameter_file, &mut self.film) {
                let path = crate::film_settings::path(body_path);
                if let Ok(revision) = std::fs::metadata(&path).and_then(|m| m.modified())
                    && self.film_revision != Some(revision)
                {
                    match crate::film_settings::FilmSettings::read(&path) {
                        Ok(settings) => {
                            if let Err(error) = film.configure(settings) {
                                eprintln!("Film settings rejected: {error}");
                            }
                        }
                        Err(error) => eprintln!("Film settings reload rejected: {error}"),
                    }
                    self.film_revision = Some(revision);
                }
            }
        }
        if !dt.is_finite() || dt < 0.0 {
            return Err("invalid animation timestep");
        }
        self.solver_ms = [0.; 2];
        if let Some(stance) = &mut self.physical_stance {
            self.accumulator = (self.accumulator + dt.min(0.1)).min(0.1);
            let h = crate::female_physical_stance::STEP;
            let mut steps = 0;
            while self.accumulator + 1e-12 >= h && steps < 6 {
                stance
                    .step(&self.rig, self.time + h)
                    .map_err(|_| "physical stance tick rejected")?;
                self.time += h;
                self.animation_time = self.time;
                self.steps += 1;
                self.accumulator -= h;
                steps += 1;
            }
            return Ok(());
        }
        if self.animation_only {
            let previous_player = self.grounded_playback.clone();
            if let Some(mut candidate) = previous_player.clone() {
                candidate
                    .advance(dt)
                    .map_err(|_| "grounded animation sampling failed")?;
                self.publish_grounded_player(candidate)
                    .map_err(|_| "grounded animation binding failed")?;
            }
            let previous = (self.time, self.animation_time, self.cold_response);
            let result = (|| {
                self.advance_cold_response(dt)?;
                self.time += dt;
                self.animation_time = self.time;
                if self.gait_hair_physics && self.grounded_playback.is_some() && self.simulate_hair
                {
                    let head = self.hair_physics_head_matrix(self.time);
                    if let Some(body) = gait_body {
                        let posed = self.hair_collider_pose(self.time);
                        let hair = &self.hair;
                        let time = self.time;
                        let collider = &posed[..self.body_vertices];
                        let (staged, mesh) = std::thread::scope(|scope| {
                            let job =
                                scope.spawn(physics::hair::inherit_contact_frame(move || {
                                    hair.prepare_advance(dt, time, head, collider)
                                }));
                            let mesh = self.mesh_without_hair();
                            (job.join().expect("gait solver panicked"), mesh)
                        });
                        self.hair.publish_prepared(staged?);
                        *body = Some(mesh);
                    } else {
                        self.advance_hair(dt, self.time, head)?;
                    }
                }
                if self.film.is_some() && dt > 0. {
                    if dt > 0.1 {
                        return Err("film animation timestep exceeds 0.1 seconds");
                    }
                    let vertices = self.film_substrate_vertices()?;
                    if let Some(film) = self.film.as_mut() {
                        film.advance(&vertices, dt)?;
                    }
                }
                Ok(())
            })();
            if result.is_err() {
                (self.time, self.animation_time, self.cold_response) = previous;
                if let Some(player) = previous_player {
                    self.publish_grounded_player(player)
                        .expect("previous admitted grounded bindings remain valid");
                }
            }
            return result;
        }
        // Integrate elapsed frame time, with a bounded implicit step and backlog.
        // Hair independently subdivides this interval to at most 1/240 s.
        self.accumulator = (self.accumulator + dt.min(0.1)).min(0.1);
        let h = 1.0 / 120.0;
        let mut count = 0;
        while self.accumulator + 1e-12 >= h && count < 6 {
            let time = self.time + h;
            // Driven damped springs in metres; base excitation is the same root bob
            // rendered below. Separate stiffness for anterior/posterior soft regions.
            let acceleration = self.root_motion(time).1;
            let mut next_secondary = self.secondary.clone();
            for (index, state) in next_secondary.iter_mut().enumerate() {
                let size = f64::from(if index < 2 {
                    self.body_parameters.breast_size
                        * if index % 2 == 0 {
                            self.body_parameters.left_breast_size
                        } else {
                            self.body_parameters.right_breast_size
                        }
                } else {
                    self.body_parameters.buttock_size
                        * if index % 2 == 0 {
                            self.body_parameters.left_buttock_size
                        } else {
                            self.body_parameters.right_buttock_size
                        }
                });
                state.configure(SecondaryConfig {
                    frequency: (if index < 2 { 3.5 } else { 3.8 }) / size.sqrt(),
                    damping_ratio: 0.16,
                })?;
                state.step_nonlinear(
                    h,
                    [0.0, acceleration, 0.0],
                    [0.0; 3],
                    1800.0,
                    &[
                        ContactPlane {
                            normal: [0.0, 1.0, 0.0],
                            limit: -0.04,
                            friction: 0.35,
                        },
                        ContactPlane {
                            normal: [0.0, -1.0, 0.0],
                            limit: -0.04,
                            friction: 0.35,
                        },
                    ],
                )?;
            }
            let next_lashes = self.features.prepare_lashes(h, [0., acceleration, 0.])?;
            let next_cold_response = self.prepare_cold_response(h)?;
            let mut next_attachments = self.attachments.clone();
            if self.secondary_only {
                let bob = self.root_bob(time);
                let next_regions = self
                    .regions
                    .iter()
                    .map(|region| region.prepare_step(h, bob))
                    .collect::<Result<Vec<_>, _>>()?;
                let next_max_displacement = next_regions
                    .iter()
                    .fold(self.max_displacement, |maximum, region| {
                        maximum.max(region.maximum_local_displacement(bob))
                    });
                if self.gpu_secondary_fast && self.film.is_none() {
                    let mut next_lashes = next_lashes;
                    self.features.exchange_lashes(&mut next_lashes);
                    self.secondary = next_secondary;
                    self.regions = next_regions;
                    self.cold_response = next_cold_response;
                    self.time = time;
                    self.animation_time = time;
                    self.steps += 1;
                    self.accumulator -= h;
                    self.max_displacement = next_max_displacement;
                    count += 1;
                    continue;
                }
                // Retain the elastic skin solver in the inertial demo instead of freezing its state.
                let posed_shell = self
                    .skin_rig
                    .jump_pose_points(&self.skin_reference_rest, time);
                let targets: Vec<_> = posed_shell
                    .iter()
                    .zip(&self.skin_reference_rest)
                    .map(|(posed, rest)| {
                        let mut p = *posed;
                        p[1] += self.support_offset_with_secondary(*rest, time, &next_secondary);
                        self.body_parameters
                            .transform(p.map(|v| v as f32))
                            .map(f64::from)
                    })
                    .collect();
                for (i, attachment) in next_attachments.iter_mut().enumerate() {
                    attachment.target = self.targets[i];
                    attachment.velocity =
                        std::array::from_fn(|k| (targets[i][k] - self.targets[i][k]) / h);
                }
                let head = self.hair_physics_head_matrix(time);
                let hair_pose = self.simulate_hair.then(|| self.hair_collider_pose(time));
                let skin = &mut self.skin;
                let hair = &mut self.hair;
                let attachments = &next_attachments;
                let body_vertices = self.body_vertices;
                // Hair contacts use the independently posed canonical body,
                // so neither solver reads the other solver's mutable state.
                let backend = hair_solver.as_mut().map(|backend| {
                    &mut **backend as &mut (dyn physics::hair::HairLinearSolver + Send)
                });
                let (next_skin, next_hair, skin_ms, hair_ms) = std::thread::scope(|scope| {
                    let hair_step = hair_pose.as_ref().map(|posed| {
                        scope.spawn(physics::hair::inherit_contact_frame(move || {
                            let started = std::time::Instant::now();
                            let result = match backend {
                                Some(backend) => hair.prepare_advance_with_solver(
                                    h,
                                    time,
                                    head,
                                    &posed[..body_vertices],
                                    backend,
                                ),
                                None => {
                                    hair.prepare_advance(h, time, head, &posed[..body_vertices])
                                }
                            };
                            (result, started.elapsed().as_secs_f64() * 1000.)
                        }))
                    });
                    let started = std::time::Instant::now();
                    let skin_result = skin.prepare_adaptive_with_contacts(
                        h,
                        [0., -9.81, 0.],
                        &vec![[0.; 3]; targets.len()],
                        attachments,
                        &ContactScene::default(),
                        SolverConfig {
                            force_tolerance: 1e-6,
                            ..Default::default()
                        },
                        6,
                    );
                    let skin_ms = started.elapsed().as_secs_f64() * 1000.;
                    let (next_hair, hair_ms) = if let Some(hair_step) = hair_step {
                        let (result, elapsed) =
                            hair_step.join().map_err(|_| "hair worker panicked")?;
                        (Some(result?), elapsed)
                    } else {
                        (None, 0.)
                    };
                    let (next_skin, _) = skin_result?;
                    Ok::<_, &'static str>((next_skin, next_hair, skin_ms, hair_ms))
                })?;
                self.publish_substep(
                    PreparedDemoSubstep {
                        skin: next_skin,
                        hair: next_hair,
                        lashes: next_lashes,
                        secondary: next_secondary,
                        regions: Some(next_regions),
                        attachments: next_attachments,
                        cold_response: next_cold_response,
                        targets,
                        time,
                        animation_time: time,
                        steps: self.steps + 1,
                        accumulator: self.accumulator - h,
                        max_displacement: next_max_displacement,
                        solver_ms: [self.solver_ms[0] + skin_ms, self.solver_ms[1] + hair_ms],
                        last_step_ms: self.last_step_ms,
                        last_residual: self.last_residual,
                        min_area_ratio: self.min_area_ratio,
                        probe_center: self.probe_center,
                        probe_depth: self.probe_depth,
                        probe_force: self.probe_force,
                    },
                    h,
                )?;
                count += 1;
                continue;
            }
            let pressure = if self.pressing {
                900.0 * (0.5 - 0.5 * (time * 2.0).cos())
            } else {
                0.0
            };
            let forces: Vec<_> = self
                .skin
                .rest_positions()
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let r = (p[0] / 0.045).powi(2)
                        + ((p[1] - 0.2) / 0.045).powi(2)
                        + ((p[2] - 0.12) / 0.06).powi(2);
                    let area = self.skin.masses()[i] / self.skin.material().area_density();
                    [0.0, 0.0, -pressure * (-r).exp() * area]
                })
                .collect();
            let mut targets = self
                .skin_rig
                .pose_points(&self.skin_reference_rest, time as f32);
            for (target, rest) in targets.iter_mut().zip(&self.skin_reference_rest) {
                target[1] += self.support_offset_with_secondary(*rest, time, &next_secondary);
                if self.body_parameters != Default::default() {
                    *target = self
                        .body_parameters
                        .transform(target.map(|x| x as f32))
                        .map(f64::from);
                }
            }
            for (i, attachment) in next_attachments.iter_mut().enumerate() {
                attachment.target = self.targets[i];
                attachment.velocity =
                    std::array::from_fn(|k| (targets[i][k] - self.targets[i][k]) / h);
            }
            let started = std::time::Instant::now();
            let next_depth = if self.probe_enabled {
                (self.probe_depth + h * 0.02).min(0.012)
            } else {
                (self.probe_depth - h * 0.02).max(0.)
            };
            let mut next_center = targets[self.probe_anchor];
            next_center[2] += 0.031 - next_depth;
            let contacts = ContactScene {
                spheres: if self.probe_enabled || self.probe_depth > 0. {
                    vec![ContactSphere {
                        center: self.probe_center,
                        radius: 0.02,
                        velocity: std::array::from_fn(|i| {
                            (next_center[i] - self.probe_center[i]) / h
                        }),
                    }]
                } else {
                    vec![]
                },
                distance: 0.003,
                stiffness: 100_000.,
                ..ContactScene::default()
            };
            let head = self.hair_physics_head_matrix(time);
            let hair_pose = self.simulate_hair.then(|| self.hair_collider_pose(time));
            let skin = &mut self.skin;
            let hair = &mut self.hair;
            let attachments = &next_attachments;
            let body_vertices = self.body_vertices;
            let backend = hair_solver
                .as_mut()
                .map(|backend| &mut **backend as &mut (dyn physics::hair::HairLinearSolver + Send));
            let (next_skin, next_hair, report, skin_ms, hair_ms) = std::thread::scope(|scope| {
                let hair_step = hair_pose.as_ref().map(|posed| {
                    scope.spawn(physics::hair::inherit_contact_frame(move || {
                        let started = std::time::Instant::now();
                        let result = match backend {
                            Some(backend) => hair.prepare_advance_with_solver(
                                h,
                                time,
                                head,
                                &posed[..body_vertices],
                                backend,
                            ),
                            None => hair.prepare_advance(h, time, head, &posed[..body_vertices]),
                        };
                        (result, started.elapsed().as_secs_f64() * 1000.)
                    }))
                });
                let started = std::time::Instant::now();
                let report = skin.prepare_adaptive_with_contacts(
                    h,
                    [0.0, -9.81, 0.0],
                    &forces,
                    attachments,
                    &contacts,
                    SolverConfig {
                        force_tolerance: 1e-6,
                        ..SolverConfig::default()
                    },
                    6,
                );
                let skin_ms = started.elapsed().as_secs_f64() * 1000.;
                let (next_hair, hair_ms) = if let Some(hair_step) = hair_step {
                    let (result, elapsed) = hair_step.join().map_err(|_| "hair worker panicked")?;
                    (Some(result?), elapsed)
                } else {
                    (None, 0.)
                };
                let (next_skin, report) = report?;
                Ok::<_, &'static str>((next_skin, next_hair, report, skin_ms, hair_ms))
            })?;
            let endpoint_contacts = ContactScene {
                spheres: contacts
                    .spheres
                    .iter()
                    .map(|sphere| ContactSphere {
                        center: next_center,
                        velocity: [0.; 3],
                        ..*sphere
                    })
                    .collect(),
                ..contacts
            };
            let next_probe_force = if endpoint_contacts.spheres.is_empty() {
                0.
            } else {
                next_skin
                    .contact_forces(&endpoint_contacts)?
                    .iter()
                    .map(|f| f[2])
                    .sum::<f64>()
                    .abs()
            };
            let mut next_max_displacement = self.max_displacement;
            for (p, r) in next_skin.positions().iter().zip(&targets) {
                let d = p
                    .iter()
                    .zip(r)
                    .map(|(p, r)| (p - r).powi(2))
                    .sum::<f64>()
                    .sqrt();
                next_max_displacement = next_max_displacement.max(d);
            }
            self.publish_substep(
                PreparedDemoSubstep {
                    skin: next_skin,
                    hair: next_hair,
                    lashes: next_lashes,
                    secondary: next_secondary,
                    regions: None,
                    attachments: next_attachments,
                    cold_response: next_cold_response,
                    targets,
                    time,
                    animation_time: time,
                    steps: self.steps + 1,
                    accumulator: self.accumulator - h,
                    max_displacement: next_max_displacement,
                    solver_ms: [self.solver_ms[0] + skin_ms, self.solver_ms[1] + hair_ms],
                    last_step_ms: started.elapsed().as_secs_f64() * 1000.,
                    last_residual: report.residual,
                    min_area_ratio: report.min_area_ratio,
                    probe_center: next_center,
                    probe_depth: next_depth,
                    probe_force: next_probe_force,
                },
                h,
            )?;
            count += 1;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "exports actual lash centerlines and strict skin crossings"]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn audit_lash_skin_crossings() {
        let mut demo = super::FemaleDemo::new().unwrap();
        if let Ok(path) = std::env::var("VOXY_FACE_DIAGNOSTIC_PRESET") {
            demo.face_parameters = crate::face_parameters::FaceParameters::from_json(
                &std::fs::read_to_string(path).unwrap(),
            )
            .unwrap();
        }
        demo.animation_only = true;
        demo.show_hair = false;
        let mut frames = Vec::new();
        let tube_audit = std::env::var("VOXY_FACE_DIAGNOSTIC_LASH_TUBE").as_deref() == Ok("1");
        let closures: Vec<_> = if tube_audit {
            vec![0., 0.5, 1.]
        } else if std::env::var("VOXY_FACE_DIAGNOSTIC_LASH_CONTACT_TRACE").as_deref() == Ok("1") {
            vec![0.996, 0.997]
        } else if std::env::var("VOXY_FACE_DIAGNOSTIC_LASH_CLOSE_SWEEP").as_deref() == Ok("1") {
            (0..=50).map(|step| 0.95 + step as f32 * 0.001).collect()
        } else {
            (0..=20).map(|step| step as f32 / 20.).collect()
        };
        for closure in closures {
            if std::env::var("VOXY_FACE_DIAGNOSTIC_LASH_CONTACT_TRACE").as_deref() == Ok("1") {
                eprintln!("LASH CONTACT FRAME closure={closure}");
            }
            demo.preview_expression = Some(crate::female_face::FacePose {
                blink: closure,
                ..Default::default()
            });
            let mesh = demo.mesh().unwrap();
            let triangle_sources: Vec<[u32; 3]> = mesh
                .indices()
                .chunks_exact(3)
                .filter(|ids| {
                    ids.iter().all(|&i| (i as usize) < demo.body_vertices)
                        && ids.iter().any(|&i| {
                            let p = demo.vertices[i as usize].position;
                            p[0].abs() < 0.06 && (0.685..0.74).contains(&p[1]) && p[2] > 0.10
                        })
                })
                .map(|ids| [ids[0], ids[1], ids[2]])
                .collect();
            let triangles: Vec<_> = triangle_sources
                .iter()
                .map(|ids| {
                    std::array::from_fn::<_, 3, _>(|k| {
                        glam::DVec3::from_array(
                            mesh.vertices()[ids[k] as usize].position.map(f64::from),
                        )
                    })
                })
                .collect();
            let lashes: Vec<_> = mesh
                .vertices()
                .iter()
                .filter(|v| v.uv == [-0.25, 0.45])
                .collect();
            assert_eq!(
                lashes.len(),
                2 * crate::female_features::LASHES_PER_SIDE * 102
            );
            let mut curves = Vec::new();
            let mut distal_crossings = 0;
            let mut root_crossings = 0;
            let mut tube_crossings = 0;
            for (index, strand) in lashes.chunks_exact(102).enumerate() {
                let centers: Vec<_> = strand
                    .chunks_exact(6)
                    .map(|ring| {
                        ring.iter()
                            .map(|v| glam::DVec3::from_array(v.position.map(f64::from)))
                            .sum::<glam::DVec3>()
                            / 6.
                    })
                    .collect();
                let mut hits = Vec::new();
                for (span, pair) in centers.windows(2).enumerate() {
                    let a = pair[0];
                    let b = pair[1];
                    if triangles.iter().any(|tri| {
                        (0..3).all(|k| {
                            a[k].max(b[k]) >= tri.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min)
                                && a[k].min(b[k])
                                    <= tri.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max)
                        }) && crate::female_face::tests::segment_crosses_triangle(a, b, *tri)
                    }) {
                        hits.push(span);
                    }
                }
                root_crossings += usize::from(hits.contains(&0));
                distal_crossings += usize::from(hits.iter().any(|&span| span > 0));
                let mut tube_hits = Vec::new();
                if tube_audit {
                    for row in 0..17 {
                        let mut edges = Vec::new();
                        for side in 0..6 {
                            edges.push((row * 6 + side, row * 6 + (side + 1) % 6));
                            if row < 16 {
                                edges.push((row * 6 + side, (row + 1) * 6 + side));
                                edges.push((row * 6 + (side + 1) % 6, (row + 1) * 6 + side));
                            }
                        }
                        if edges.iter().any(|&(a,b)| {
                            let a=glam::DVec3::from_array(strand[a].position.map(f64::from));
                            let b=glam::DVec3::from_array(strand[b].position.map(f64::from));
                            let hit = triangles.iter().enumerate().find(|(_,tri)| (0..3).all(|k|
                                a[k].max(b[k]) >= tri.iter().map(|p|p[k]).fold(f64::INFINITY,f64::min)
                                && a[k].min(b[k]) <= tri.iter().map(|p|p[k]).fold(f64::NEG_INFINITY,f64::max))
                                && crate::female_face::tests::segment_crosses_triangle(a,b,**tri));
                            if let Some((triangle,_)) = hit {
                                let ids = triangle_sources[triangle];
                                let p=ids.map(|i|glam::Vec3::from_array(demo.vertices[i as usize].position));
                                let center=(p[0]+p[1]+p[2])/3.;
                                let normal=(p[1]-p[0]).cross(p[2]-p[0]);
                                let included=center.y>0.685 && center.y<0.74 && center.z>0.105
                                    && center.x.abs()<0.09 && normal.z>0.;
                                eprintln!("LASH TUBE TRI closure={closure} strand={index} row={row} source={ids:?} bind_center={center:?} bind_normal={normal:?} collider_filter={included}");
                                eprintln!("LASH TUBE DETAIL {}",serde_json::json!({
                                    "closure":closure,"strand":index,"row":row,"edge":[a.to_array(),b.to_array()],
                                    "triangle":triangles[triangle].map(|p|p.to_array()),
                                    "centers":centers.iter().map(glam::DVec3::to_array).collect::<Vec<_>>(),
                                    "rings":strand.iter().map(|v|v.position).collect::<Vec<_>>()
                                }));
                            }
                            hit.is_some()
                        }) {tube_hits.push(row);}
                    }
                    tube_crossings += usize::from(!tube_hits.is_empty());
                }
                curves.push(serde_json::json!({"strand":index,"upper":index%72<48,
                    "points":centers.iter().map(glam::DVec3::to_array).collect::<Vec<_>>(),"crossingSpans":hits,"tubeCrossingSpans":tube_hits}));
            }
            eprintln!(
                "LASH SKIN closure={closure} root_crossing_strands={root_crossings} distal_crossing_strands={distal_crossings}"
            );
            if tube_audit {
                eprintln!("LASH TUBE closure={closure} crossing_strands={tube_crossings}");
            }
            frames.push(serde_json::json!({"closure":closure,"skinTriangles":triangles.len(),
                "rootCrossingStrands":root_crossings,"distalCrossingStrands":distal_crossings,"tubeCrossingStrands":tube_crossings,"curves":curves}));
        }
        std::fs::write(
            "/tmp/voxy-lash-skin-crossings.json",
            serde_json::to_string(&frames).unwrap(),
        )
        .unwrap();
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn surface_light_control_changes_irradiance_without_rebuilding_diffusion_or_geometry() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.show_hair = false;
        demo.preview_expression = Some(crate::female_face::FacePose {
            brow: 1.,
            ..Default::default()
        });
        demo.face_parameters = demo
            .face_parameters
            .patched(&serde_json::json!({"skin_surface_light":0.}))
            .unwrap();
        let scattered = demo.mesh().unwrap();
        let light = demo.surface_light_guess.borrow().clone().unwrap();
        let signature = demo.face_parameters.material_signature();
        demo.face_parameters = demo
            .face_parameters
            .patched(&serde_json::json!({"skin_surface_light":1.}))
            .unwrap();
        let local = demo.mesh().unwrap();
        assert_eq!(signature, demo.face_parameters.material_signature());
        assert_eq!(light, *demo.surface_light_guess.borrow().as_ref().unwrap());
        assert_eq!(scattered.indices(), local.indices());
        let mut changed = 0;
        for (a, b) in scattered.vertices().iter().zip(local.vertices()) {
            assert_eq!(a.position, b.position);
            assert_eq!(a.uv, b.uv);
            if a.color != b.color {
                changed += 1;
            }
        }
        assert!(
            changed > 100,
            "surface-light control did not change skin irradiance"
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn forehead_wrinkle_relief_follows_brow_pose_without_reapplying_mask() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.show_complexion = false;
        demo.preview_expression = Some(crate::female_face::FacePose::default());
        let parameters = crate::face_parameters::FaceParameters::default()
            .patched(&serde_json::json!({"wrinkles_forehead":0.8}))
            .unwrap();
        let neutral = demo.mesh().unwrap();
        demo.face_parameters = parameters.clone();
        let creased = demo.mesh().unwrap();
        let index = (0..demo.body_vertices)
            .filter(|&i| {
                let p = demo.vertices[i].position;
                p[1] > 0.750 && p[1] < 0.790 && p[0].abs() < 0.04
            })
            .max_by(|&a, &b| {
                let distance = |i: usize| {
                    glam::Vec3::from_array(neutral.vertices()[i].position)
                        .distance(glam::Vec3::from_array(creased.vertices()[i].position))
                };
                distance(a).total_cmp(&distance(b))
            })
            .unwrap();
        let depth = |a: &voxy_render::SceneMesh, b: &voxy_render::SceneMesh| {
            glam::Vec3::from_array(a.vertices()[index].position)
                .distance(glam::Vec3::from_array(b.vertices()[index].position))
        };
        let neutral_depth = depth(&neutral, &creased);
        assert!(neutral_depth > 0.0001);
        demo.face_parameters = Default::default();
        demo.preview_expression = Some(crate::female_face::FacePose {
            brow: 1.,
            ..Default::default()
        });
        let raised = demo.mesh().unwrap();
        assert!(
            depth(&neutral, &raised) > 0.0003,
            "test vertex did not move with the brow"
        );
        demo.face_parameters = parameters;
        let raised_creased = demo.mesh().unwrap();
        assert!(
            depth(&raised, &raised_creased) > neutral_depth * 0.8,
            "brow motion lost the wrinkle attached to its original vertex"
        );
        assert_eq!(raised.indices(), raised_creased.indices());
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn camera_gaze_converges_from_both_eye_centers() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.preview_expression = Some(Default::default());
        let head = demo.hair_head_matrix(demo.time);
        let local_target = glam::Vec3::new(0., 0.712416, 0.45);
        demo.preview_camera_eye = Some(head.transform_point3(local_target));
        let pose = demo.face_pose();
        for side in [-1., 1.] {
            let desired = (local_target - crate::female_eyes::center(side)).normalize();
            let actual = pose.eye_rotation(side) * glam::Vec3::Z;
            assert!(actual.distance(desired) < 0.0001);
        }
    }
    use super::*;
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn grasp_preset_switch_preserves_pose_and_failed_load_keeps_target() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.animation_only = true;
        let cold = std::time::Instant::now();
        demo.prepare_grasp_presets().unwrap();
        let cold_ms = cold.elapsed().as_secs_f64() * 1000.;
        demo.set_grasp_target("cylinder").unwrap();
        demo.set_grasp_cycle(true);
        demo.preview_pose(1.75);
        let before = demo.mesh().unwrap();
        let light_before = demo
            .surface_light_input
            .borrow()
            .as_ref()
            .map(|v| (v.points.clone(), v.triangles.clone(), v.source.clone()));
        let original_distance = demo.distance;
        demo.set_hand_focus(true);
        demo.distance = 0.32;
        let focus = demo.focus();
        demo.zoom(-0.15);
        assert!((demo.distance - 0.29).abs() < 1e-6, "hand zoom jumps away");
        assert_eq!(demo.focus(), focus, "zoom moved the tracked hand focus");
        for _ in 0..20 {
            demo.zoom(-0.15);
        }
        assert!((demo.distance - 0.18).abs() < 1e-6);
        demo.set_hand_focus(false);
        demo.distance = original_distance;
        demo.preview_pose(0.0);
        let open = demo.mesh().unwrap();
        assert!(
            before.vertices().iter().zip(open.vertices()).any(|(a, b)| {
                Vec3::from_array(a.position).distance(Vec3::from_array(b.position)) > 0.005
            }),
            "grasp timeline does not change the rendered mesh"
        );
        demo.preview_pose(1.75);
        let hot = std::time::Instant::now();
        for index in 0..60 {
            demo.set_grasp_target(["cylinder", "sphere", "handle"][index % 3])
                .unwrap();
        }
        let hot_us = hot.elapsed().as_secs_f64() * 1e6 / 60.;
        demo.set_grasp_target("cylinder").unwrap();
        assert!(demo.set_grasp_target("\0").is_err());
        let after = demo.mesh().unwrap();
        if let (Some((p, t, s)), Some(now)) =
            (light_before, demo.surface_light_input.borrow().as_ref())
        {
            println!(
                "lighting inputs: points_equal={} triangles_equal={} source_equal={}",
                p == now.points,
                t == now.triangles,
                s == now.source
            );
        }
        assert_eq!(before.indices(), after.indices());
        assert_eq!(before.vertices().len(), after.vertices().len());
        for (index, (a, b)) in before.vertices().iter().zip(after.vertices()).enumerate() {
            assert_eq!(
                a.position, b.position,
                "reselecting target changed animation pose"
            );
            assert_eq!(
                a.color, b.color,
                "reselecting target changed its shading at vertex {index}"
            );
        }
        println!("preset preparation {cold_ms:.2} ms; cached selection mean {hot_us:.2} us");
        let cycling = demo.rig.grasp_amount(demo.time as f32);
        demo.adjust_grasp(-0.1).unwrap();
        let manual = (cycling - 0.1).clamp(0., 1.);
        assert!((demo.rig.grasp_amount(5.) - manual).abs() < 1e-6);
        assert_eq!(demo.rig.grasp_amount(5.), demo.skin_rig.grasp_amount(5.));
        assert!(demo.adjust_grasp(f32::NAN).is_err());
        assert!((demo.rig.grasp_amount(5.) - manual).abs() < 1e-6);
        demo.adjust_grasp(2.).unwrap();
        assert_eq!(demo.rig.grasp_amount(0.), 1.);
        demo.adjust_grasp(-2.).unwrap();
        assert_eq!(demo.rig.grasp_amount(5.), 0.);
        demo.set_grasp_cycle(true);
        assert!(demo.rig.grasp_amount(3.) > 0.99);
        assert_eq!(demo.rig.grasp_amount(0.), 0.);
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn full_character_follows_elapsed_frame_time() {
        for frames in [180, 120] {
            let mut demo = FemaleDemo::new().unwrap();
            demo.simulate_hair = true;
            for dt in [f64::NAN, f64::INFINITY, -0.01] {
                assert!(demo.advance(dt).is_err());
                assert_eq!(demo.time, 0.0);
                assert_eq!(demo.steps, 0);
            }
            for _ in 0..frames {
                demo.advance(6.0 / f64::from(u32::try_from(frames).unwrap()))
                    .unwrap();
                assert!(demo.min_area_ratio > 0.5);
                demo.verify()
                    .or_else(|error| if demo.steps < 8 { Ok(()) } else { Err(error) })
                    .unwrap();
            }
            assert!(
                (demo.time - 6.0).abs() < 1e-10,
                "timeline drift: {}",
                demo.time
            );
            assert_eq!(
                demo.steps, 720,
                "six seconds must consume 120 Hz physical steps at either render cadence"
            );
            assert!(demo.min_area_ratio > 0.5);
            println!(
                "FULL FRAME CADENCE: {frames} elapsed frames reached {:.3} simulated seconds",
                demo.time
            );
        }
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn physical_skin_preserves_forearm_surface() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.simulate_hair = false;
        demo.show_complexion = false;
        let mut minimum_area = f32::INFINITY;
        let mut maximum_stretch = 0f32;
        let mut minimum_orientation = 1f32;
        let mut worst = Vec3::ZERO;
        for step in 1..=120 {
            demo.advance(0.05).unwrap();
            if step % 5 != 0 {
                continue;
            }
            let rendered = demo.mesh().unwrap();
            let mut reference = demo.vertices.clone();
            demo.rig.deform(&mut reference, demo.time as f32);
            for triangle in demo.indices.chunks_exact(3) {
                if !triangle.iter().all(|&i| {
                    let p = Vec3::from_array(demo.vertices[i as usize].position);
                    p.x.abs() > 0.24 && (-0.12..0.32).contains(&p.y)
                }) {
                    continue;
                }
                let before = [triangle[0], triangle[1], triangle[2]]
                    .map(|i| Vec3::from_array(reference[i as usize].position));
                let after = [triangle[0], triangle[1], triangle[2]]
                    .map(|i| Vec3::from_array(rendered.vertices()[i as usize].position));
                let a = (before[1] - before[0]).cross(before[2] - before[0]);
                let b = (after[1] - after[0]).cross(after[2] - after[0]);
                if a.length() > 1e-10 {
                    minimum_area = minimum_area.min(b.length() / a.length());
                    minimum_orientation =
                        minimum_orientation.min(a.normalize().dot(b.normalize_or_zero()));
                }
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    let ratio = after[i].distance(after[j]) / before[i].distance(before[j]);
                    if ratio > maximum_stretch {
                        maximum_stretch = ratio;
                        worst = before[i];
                    }
                }
            }
        }
        println!(
            "PHYSICAL FOREARM: area {minimum_area}, edge {maximum_stretch}, normal {minimum_orientation}, worst {worst:?}"
        );
        assert!(minimum_area > 0.5);
        assert!(maximum_stretch < 1.5);
        assert!(minimum_orientation > 0.0);
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn probe_contacts_actual_surface_and_retracts() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.simulate_hair = false;
        demo.pressing = false;
        let before = demo.mesh().unwrap();
        demo.probe_enabled = true;
        let mut maximum_force: f64 = 0.;
        for _ in 0..80 {
            demo.advance(1. / 120.).unwrap();
            maximum_force = maximum_force.max(demo.probe_force);
        }
        assert!(
            maximum_force > 1e-5,
            "probe did not contact: {maximum_force}"
        );
        assert!(demo.min_area_ratio > 0.5);
        let loaded = demo.mesh().unwrap();
        assert_eq!(before.indices(), loaded.indices());
        assert_eq!(before.vertices().len(), loaded.vertices().len());
        demo.probe_enabled = false;
        for _ in 0..80 {
            demo.advance(1. / 120.).unwrap();
        }
        assert_eq!(demo.probe_depth, 0.);
        assert_eq!(demo.probe_force, 0.);
        assert_eq!(demo.mesh().unwrap().indices(), before.indices());
        assert!(
            demo.skin
                .positions()
                .iter()
                .flatten()
                .all(|v| v.is_finite())
        );
        println!("SKIN PROBE: peak axial reaction {maximum_force:.6} N; retracts without overlap");
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn complexion_follows_face_animation_and_leaves_eyes_untinted() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.preview_pose(0.);
        let rest = demo.mesh().unwrap();
        demo.preview_pose(3.);
        let posed = demo.mesh().unwrap();
        assert_eq!(rest.indices(), posed.indices());
        for (index, (a, b)) in rest.vertices().iter().zip(posed.vertices()).enumerate() {
            assert_eq!(
                a.uv, b.uv,
                "material coordinates changed at vertex {index}, position {:?} -> {:?}",
                a.position, b.position
            );
        }
        let mapped = posed.vertices()[..demo.body_vertices]
            .iter()
            .filter(|v| v.uv != [0.; 2])
            .count();
        assert!(mapped > 1000, "facial atlas missed the mesh: {mapped}");
        assert!(
            posed.vertices()[demo.body_vertices..demo.vertices.len()]
                .iter()
                .all(|v| v.uv == [0.; 2] || crate::female_eyes::is_eye_uv(v.uv))
        );
        demo.show_complexion = false;
        let bare = demo.mesh().unwrap();
        assert!(
            bare.vertices()[..demo.body_vertices]
                .iter()
                .all(|v| v.uv == [0.; 2])
        );
        assert!(
            posed.vertices()[demo.body_vertices..demo.vertices.len()]
                .iter()
                .zip(&bare.vertices()[demo.body_vertices..demo.vertices.len()])
                .all(|(a, b)| a.uv == b.uv)
        );
        assert!(
            posed.vertices()[demo.body_vertices..demo.vertices.len()]
                .iter()
                .zip(&bare.vertices()[demo.body_vertices..demo.vertices.len()])
                .all(|(a, b)| a.position == b.position)
        );
        let relieved = posed.vertices()[..demo.body_vertices]
            .iter()
            .zip(&bare.vertices()[..demo.body_vertices])
            .filter(|(a, b)| {
                Vec3::from_array(a.position).distance(Vec3::from_array(b.position)) > 1e-6
            })
            .count();
        assert!(
            relieved > 10,
            "blemish relief missed render vertices: {relieved}"
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn animation_preview_uses_elapsed_time_without_skin_solver() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.animation_only = true;
        for _ in 0..60 {
            demo.advance(1.0 / 60.0).unwrap();
        }
        assert!((demo.time - 1.).abs() < 1e-9);
        assert_eq!(demo.steps, 0);
        assert_eq!(demo.skin.positions(), demo.skin.rest_positions());
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn ordinary_gesture_keeps_rendered_feet_at_their_support_height() {
        let mut demo = FemaleDemo::new().unwrap();
        let rest = demo.mesh().unwrap();
        let feet: Vec<_> = rest.vertices()[..demo.body_vertices]
            .iter()
            .enumerate()
            .filter(|(_, vertex)| vertex.position[1] < -0.74)
            .map(|(index, vertex)| (index, vertex.position))
            .collect();
        assert!(feet.len() > 100);
        for sample in 0..=24 {
            demo.preview_pose(sample as f64 * 0.25);
            let posed = demo.mesh().unwrap();
            for &(index, position) in &feet {
                assert!(
                    Vec3::from_array(position)
                        .distance(Vec3::from_array(posed.vertices()[index].position))
                        < 1e-6,
                    "foot drift at sample {sample}, vertex {index}"
                );
            }
        }
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn secondary_face_and_hair_colliders_share_the_rendered_head_pose() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        for time in [0.0, 0.5, 1.25, 2.75, 4.5] {
            let head = demo.hair_head_matrix(time);
            let posed = demo.hair_collider_pose(time);
            let bob = demo.root_bob(time) as f32;
            for point in [
                Vec3::new(-0.025, 0.646, 0.148),
                Vec3::new(0.025, 0.646, 0.148),
            ] {
                assert!(
                    head.transform_point3(point).distance(
                        demo.rig.jump_head_matrix(time).transform_point3(point) + Vec3::Y * bob
                    ) < 1e-7
                );
            }
            for (rest, posed) in demo.vertices[..demo.body_vertices].iter().zip(&posed) {
                let point = Vec3::from_array(rest.position);
                if point.y > 0.62 {
                    assert!(
                        Vec3::from_array(posed.position).distance(head.transform_point3(point))
                            < 1e-7
                    );
                }
            }
        }
        demo.secondary_only = false;
        assert!(demo.hair_head_matrix(1.25).abs_diff_eq(
            glam::Mat4::from_translation(Vec3::Y * demo.root_bob(1.25) as f32)
                * demo.rig.head_matrix(1.25),
            1e-7
        ));
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn jump_excitation_matches_visible_root_and_stops_during_settling() {
        let mut demo = FemaleDemo::new().unwrap();
        // A stationary root must not receive an invisible jump force.
        assert_eq!(demo.root_motion(0.25), (0.0, 0.0));
        demo.secondary_only = true;
        let epsilon = 1e-5;
        for time in [0.07, 0.25, 0.43, 1.27, 3.73] {
            let (position, acceleration) = demo.root_motion(time);
            let numerical = (demo.root_bob(time + epsilon) - 2.0 * position
                + demo.root_bob(time - epsilon))
                / (epsilon * epsilon);
            assert!((numerical - acceleration).abs() < 1e-5);
        }
        for time in [4.0, 4.5, 5.99] {
            assert_eq!(demo.root_motion(time), (0.0, 0.0));
        }
        demo.animation_only = true;
        assert_eq!(demo.root_motion(0.25), (0.0, 0.0));
    }
    #[test]
    #[ignore = "export full-model native systems for GPU qualification"]
    fn export_hair_linear_systems() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        let times: &[f64] = if std::env::var_os("VOXY_HAIR_QUALIFY_CYCLE").is_some() {
            &[1. / 120., 0.25, 0.5, 1., 2., 4., 5.95]
        } else {
            &[1. / 120.]
        };
        let mut rows = Vec::new();
        for &target in times {
            while demo.time + 1e-10 < target {
                demo.advance(1. / 120.).unwrap();
            }
            let systems = demo.hair.qualification_systems(1. / 240.).unwrap();
            assert_eq!(systems.len(), 469);
            rows.extend(systems.iter().map(|s| serde_json::json!({"simulation_seconds":demo.time,"band":s.band_width,"first":s.active.start,"end":s.active.end,"matrix":s.matrix,"rhs":s.rhs})));
        }
        let path =
            std::env::var("VOXY_HAIR_SYSTEM_FILE").expect("absolute qualification output path");
        assert!(std::path::Path::new(&path).is_absolute());
        std::fs::write(path, serde_json::to_vec(&rows).unwrap()).unwrap();
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn delayed_full_model_frame_matches_six_fixed_physics_steps() {
        let mut delayed = FemaleDemo::new().unwrap();
        let mut fixed = FemaleDemo::new().unwrap();
        delayed.secondary_only = true;
        fixed.secondary_only = true;
        let started = std::time::Instant::now();
        delayed.advance(0.05).unwrap();
        eprintln!(
            "FULL SIX-STEP POSE wall_ms={:.3} skin_ms={:.3} hair_ms={:.3}",
            started.elapsed().as_secs_f64() * 1000.,
            delayed.solver_ms[0],
            delayed.solver_ms[1]
        );
        let mut summed = [0.; 2];
        for _ in 0..6 {
            fixed.advance(1. / 120.).unwrap();
            for (total, elapsed) in summed.iter_mut().zip(fixed.solver_ms) {
                *total += elapsed;
            }
        }
        assert!(
            delayed
                .solver_ms
                .iter()
                .all(|ms| ms.is_finite() && *ms > 0.)
        );
        assert!(summed.iter().all(|ms| *ms > 0.));
        assert_eq!(delayed.steps, 6);
        assert_eq!(delayed.time, fixed.time);
        assert_eq!(delayed.skin.positions(), fixed.skin.positions());
        assert_eq!(delayed.skin.velocities(), fixed.skin.velocities());
        let a = delayed.gpu_hair_surface_frames();
        let b = fixed.gpu_hair_surface_frames();
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(a.position_arc, b.position_arc);
            assert_eq!(a.u_red, b.u_red);
            assert_eq!(a.v_green, b.v_green);
            assert_eq!(a.w_blue, b.w_blue);
        }
        delayed
            .hair
            .verify(delayed.hair_physics_head_matrix(delayed.time))
            .unwrap();
        delayed.advance(0.).unwrap();
        assert_eq!(
            delayed.solver_ms, [0.; 2],
            "a frame without substeps must not report stale solver costs"
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn gpu_body_stream_preserves_every_non_hair_vertex() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.advance(1. / 120.).unwrap();
        let full = demo.mesh().unwrap();
        let body = demo.mesh_without_hair().unwrap();
        let non_hair: Vec<_> = full.vertices().iter().filter(|v| v.uv[0] != -7.).collect();
        assert_eq!(body.vertices().len(), non_hair.len());
        assert!(body.vertices().iter().all(|v| v.uv[0] != -7.));
        assert!(
            body.vertices()
                .iter()
                .zip(non_hair)
                .all(|(a, b)| a.position == b.position && a.uv == b.uv && a.color == b.color)
        );
        assert_eq!(
            body.indices().len(),
            full.indices()
                .chunks_exact(3)
                .filter(|ids| full.vertices()[ids[0] as usize].uv[0] != -7.)
                .count()
                * 3
        );
        assert!(
            demo.show_hair,
            "separate body publication must preserve the full model setting"
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn parallel_full_secondary_preserves_skin_and_hair_contacts() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = true;
        let before = demo.skin.positions().to_vec();
        // Cross the first crouch/contact failure observed after 0.05 s in
        // the full example, with the complete groom and original strain gate.
        for _ in 0..8 {
            demo.advance(1. / 120.).unwrap();
            demo.hair
                .verify(demo.hair_physics_head_matrix(demo.time))
                .unwrap();
            assert!(demo.solver_ms.iter().all(|ms| ms.is_finite() && *ms > 0.));
            eprintln!(
                "FULL SECONDARY SOLVERS step={} skin_ms={:.3} hair_ms={:.3}",
                demo.steps, demo.solver_ms[0], demo.solver_ms[1]
            );
            assert!(
                demo.skin
                    .positions()
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite())
            );
        }
        assert!(
            demo.skin
                .positions()
                .iter()
                .zip(&before)
                .any(|(a, b)| (a[1] - b[1]).abs() > 1e-6)
        );
        assert_eq!(demo.steps, 8);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn film_substrate_matches_rendered_body_without_visual_work() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.simulate_hair = false;
        demo.secondary_only = true;
        demo.advance(1. / 120.).unwrap();
        assert!(demo.surface_light_guess.borrow().is_none());
        demo.film_substrate_vertices().unwrap();
        assert!(
            demo.surface_light_guess.borrow().is_none(),
            "film geometry performed light diffusion"
        );
        demo.face_parameters = demo
            .face_parameters
            .patched(&serde_json::json!({"nose_width":1.1,"jaw_width":0.95}))
            .unwrap();
        for edited in [false, true] {
            if edited {
                let parameters = demo
                    .body_parameters
                    .patched(&serde_json::json!({"height_cm":182.,"head_size":1.05}))
                    .unwrap();
                demo.set_body_parameters(parameters).unwrap();
            }
            for (secondary, animation, rig_only) in [
                (false, false, false),
                (true, false, false),
                (true, true, false),
                (true, false, true),
            ] {
                demo.secondary_only = secondary;
                demo.animation_only = animation;
                demo.rig_pose_only = rig_only;
                for time in [0.38, 0.81, 1.26] {
                    demo.time = time;
                    let substrate = demo.film_substrate_vertices().unwrap();
                    let rendered = demo.mesh().unwrap();
                    assert_eq!(substrate.len(), demo.body_vertices);
                    assert!(
                        substrate
                            .iter()
                            .zip(rendered.vertices())
                            .all(|(a, b)| a.position == b.position),
                        "film/render geometry diverged: edited={edited} secondary={secondary} animation={animation} rig={rig_only} time={time}"
                    );
                }
            }
        }
        let mut geometry = Vec::new();
        let mut visual = Vec::new();
        for pair in 0..6 {
            for full in [pair % 2 == 0, pair % 2 != 0] {
                let started = std::time::Instant::now();
                if full {
                    std::hint::black_box(demo.mesh().unwrap());
                    visual.push(started.elapsed().as_secs_f64() * 1000.);
                } else {
                    std::hint::black_box(demo.film_substrate_vertices().unwrap());
                    geometry.push(started.elapsed().as_secs_f64() * 1000.);
                }
            }
        }
        geometry.sort_by(f64::total_cmp);
        visual.sort_by(f64::total_cmp);
        eprintln!(
            "FILM SUBSTRATE CPU body_vertices={} exact_rendered_positions=true geometry_median_ms={} full_mesh_median_ms={} scope=cpu_geometry_only_not_rendered_fps",
            demo.body_vertices, geometry[3], visual[3]
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn rejected_skin_step_preserves_secondary_regions_and_attachment_state() {
        let snapshot = |demo: &FemaleDemo| {
            format!(
                "{:?}",
                (
                    &demo.secondary,
                    &demo.regions,
                    &demo.attachments,
                    &demo.targets,
                    demo.skin.positions(),
                    demo.time,
                    demo.animation_time,
                    demo.steps,
                    demo.max_displacement,
                    demo.cold_response,
                )
            )
        };
        for secondary_only in [false, true] {
            let mut demo = FemaleDemo::new().unwrap();
            demo.secondary_only = secondary_only;
            demo.simulate_hair = false;
            demo.time = 0.2;
            demo.attachments[0].stiffness = -1.;
            let before = snapshot(&demo);
            assert!(demo.advance(1. / 120.).is_err());
            assert_eq!(
                snapshot(&demo),
                before,
                "partial early state escaped rejected skin step; secondary_only={secondary_only}"
            );
        }
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn full_secondary_demo_advances_skin_and_all_volume_regions() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false; // This regression isolates the skin and volume owners.
        assert_eq!(demo.regions.len(), 5, "paired chest/hip cages plus abdomen");
        let before = demo.skin.positions().to_vec();
        for _ in 0..4 {
            demo.advance(1. / 120.).unwrap();
        }
        let mut abdomen_surface = demo.vertices.clone();
        demo.regions[4].apply(
            &demo.vertices,
            &mut abdomen_surface,
            demo.root_bob(demo.time),
        );
        assert!(
            abdomen_surface
                .iter()
                .zip(&demo.vertices)
                .any(|(posed, rest)| {
                    let p = Vec3::from_array(rest.position);
                    p.x.abs() < 0.10
                        && (0.0..0.25).contains(&p.y)
                        && p.z > 0.04
                        && Vec3::from_array(posed.position).distance(p) > 1e-6
                }),
            "the abdomen cage must move the visible abdominal surface"
        );
        assert!(
            demo.skin
                .positions()
                .iter()
                .zip(&before)
                .any(|(a, b)| (a[1] - b[1]).abs() > 1e-6)
        );
        assert!(
            demo.regions
                .iter()
                .all(|r| r.maximum_local_displacement(demo.root_bob(demo.time)) > 1e-6)
        );
        assert!(
            demo.skin
                .positions()
                .iter()
                .flatten()
                .all(|v| v.is_finite())
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn preview_has_visible_soft_region_motion_and_settles() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false;
        let mut peak = [0.0_f64; 4];
        let mut rendered_peak = [0.0_f64; 4];
        for frame in 0..696 {
            demo.advance(1.0 / 120.0).unwrap();
            if frame % 12 == 0 {
                let mesh = demo.mesh().unwrap();
                for (v, r) in mesh
                    .vertices()
                    .iter()
                    .zip(&demo.vertices)
                    .take(demo.body_vertices)
                {
                    for i in 0..4 {
                        let center = [
                            if i % 2 == 0 { -0.10 } else { 0.10 },
                            if i < 2 { 0.36 } else { -0.10 },
                            if i < 2 { 0.10 } else { -0.11 },
                        ];
                        let d: f64 = (0..3)
                            .map(|k| ((f64::from(r.position[k]) - center[k]) / 0.11).powi(2))
                            .sum();
                        if d < 1.0 {
                            rendered_peak[i] = rendered_peak[i].max(
                                (f64::from(v.position[1] - r.position[1])
                                    - demo.root_bob(demo.time))
                                .abs(),
                            );
                        }
                    }
                }

                for (i, state) in demo.secondary.iter().enumerate() {
                    peak[i] = peak[i].max(state.offset()[1].abs());
                }
            }
        }
        eprintln!("region support peak mm: {:?}", peak.map(|x| x * 1000.0));
        assert!(peak.iter().all(|x| *x > 0.01));
        eprintln!("rendered peak mm: {:?}", rendered_peak.map(|x| x * 1000.0));
        assert!(rendered_peak.iter().all(|x| *x > 0.005));
        assert!(demo.secondary.iter().all(|s| s.velocity()[1].abs() < 0.003));
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn secondary_motion_changes_actual_model_vertices() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.simulate_hair = false;
        demo.secondary_only = true;
        for _ in 0..12 {
            demo.advance(1.0 / 120.0).unwrap();
        }
        let moving = demo.mesh().unwrap();
        let states = demo.secondary.clone();
        assert!(states.iter().all(|s| s.offset()[1].abs() > 1e-5));
        for state in &mut demo.secondary {
            state.reset();
        }
        let reference = demo.mesh().unwrap();
        let changed = moving
            .vertices()
            .iter()
            .zip(reference.vertices())
            .filter(|(a, b)| (a.position[1] - b.position[1]).abs() > 1e-5)
            .count();
        assert!(
            changed > 100,
            "secondary motion did not reach model: {changed}"
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn real_mesh_loads_and_skin_deforms_rendered_surface() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.simulate_hair = false;
        let before = demo.mesh().unwrap();
        for _ in 0..30 {
            demo.advance(1.0 / 60.0).unwrap();
        }
        demo.verify().unwrap();
        let after = demo.mesh().unwrap();
        assert_eq!(before.indices(), after.indices());
        assert_eq!(demo.embedding.bindings().len(), demo.body_vertices);
        assert!(demo.min_area_ratio > 0.5);
        let transfer = demo
            .embedding
            .deform(
                demo.skin.positions(),
                &demo.targets,
                &vec![[0.; 3]; demo.body_vertices],
            )
            .unwrap();
        for (name, predicate) in [("head", 0), ("arms", 1), ("torso", 2), ("legs", 3)] {
            let count = demo.vertices[..demo.body_vertices]
                .iter()
                .zip(&transfer)
                .filter(|(v, d)| {
                    let p = v.position;
                    let region = match predicate {
                        0 => p[1] > 0.65,
                        1 => p[0].abs() > 0.25,
                        2 => p[1] > -0.1 && p[1] < 0.45 && p[0].abs() < 0.2,
                        _ => p[1] < -0.25,
                    };
                    region && d.iter().any(|v| v.abs() > 1e-6)
                })
                .count();
            assert!(
                count > 10,
                "skin displacement did not cover {name}: {count}"
            );
        }
        assert!(
            before
                .vertices()
                .iter()
                .zip(after.vertices())
                .any(|(a, b)| (a.position[2] - b.position[2]).abs() > 1e-6)
        );
        assert!(
            demo.skin
                .thicknesses()
                .unwrap()
                .iter()
                .all(|v| v.is_finite() && *v > 0.0)
        );
    }
}

#[cfg(test)]
mod morphology_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn face_live_reload_keeps_last_valid_preset() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        let path =
            std::env::temp_dir().join(format!("voxy-face-reload-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"nose_width":1.2}"#).unwrap();
        demo.face_parameter_file = Some(path.clone());
        demo.advance(0.).unwrap();
        assert_eq!(demo.face_parameters.value("nose_width"), Some(1.2));
        let good = demo.face_parameters.clone();
        std::fs::write(&path, r#"{"eyes_width":9}"#).unwrap();
        demo.face_parameter_revision = None;
        demo.advance(0.).unwrap();
        assert_eq!(demo.face_parameters, good);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn hair_live_reload_rebuilds_only_on_change_and_keeps_last_valid_preset() {
        use crate::hair_parameters::{HairParameters, Hairstyle};

        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        let path =
            std::env::temp_dir().join(format!("voxy-hair-reload-{}.json", std::process::id()));
        let write = |text: &str| std::fs::write(&path, text).unwrap();
        write(r#"{"style":"bob","length_m":0.2,"density":0.5}"#);
        demo = demo.with_hair_parameter_file(path.clone()).unwrap();
        assert_eq!(demo.hair_parameters.style, Hairstyle::Bob);
        assert_eq!(demo.hair_parameters.value("length_m"), Some(0.2));
        let bob_guides = demo.hair.gpu_surface_frames().len() / 21;
        assert!(
            bob_guides < 469,
            "bob should use fewer guides: {bob_guides}"
        );
        let bob_state = demo.hair.state_debug();
        let bob_mesh = demo.mesh().unwrap();
        let bob_hair_vertices = bob_mesh
            .vertices()
            .iter()
            .filter(|vertex| vertex.uv[0] == -7.0)
            .count();
        assert_eq!(
            bob_hair_vertices,
            bob_guides * 21 * crate::hair_parameters::FOLLOWERS_PER_GUIDE * 4
        );

        // Unchanged content: touching/rewriting the same JSON must not rebuild
        // the live solver state (the hair keeps its simulated positions).
        write(r#"{"style":"bob","length_m":0.2,"density":0.5}"#);
        demo.hair_parameter_revision = None;
        demo.advance(0.).unwrap();
        assert_eq!(
            demo.hair.state_debug(),
            bob_state,
            "unchanged preset rebuilt hair"
        );
        assert_eq!(demo.hair_parameters.style, Hairstyle::Bob);

        // Invalid JSON and out-of-range controls keep the last valid groom.
        write("{not json");
        demo.hair_parameter_revision = None;
        demo.advance(0.02).unwrap();
        assert_eq!(demo.hair_parameters.style, Hairstyle::Bob);
        assert_eq!(demo.hair_parameters.value("length_m"), Some(0.2));
        write(r#"{"style":"mohawk"}"#);
        demo.hair_parameter_revision = None;
        demo.advance(0.04).unwrap();
        assert_eq!(demo.hair_parameters.style, Hairstyle::Bob);
        write(r#"{"style":"bob","length_m":0.2,"density":0.5,"eumelanin":0.2}"#);
        demo.hair_parameter_revision = None;
        demo.advance(0.06).unwrap();
        assert_eq!(demo.hair_parameters.style, Hairstyle::Bob);
        assert_eq!(demo.hair_parameters.eumelanin, 0.2);
        // Pigment-only changes rebuild the canonical groom with identical guide
        // state and change the appended fibre colour.
        assert_eq!(
            demo.hair.state_debug(),
            bob_state,
            "pigment-only preset changed guide state"
        );
        assert_eq!(demo.hair.gpu_surface_frames().len() / 21, bob_guides);
        let pigment_mesh = demo.mesh().unwrap();
        let recoloured = bob_mesh
            .vertices()
            .iter()
            .zip(pigment_mesh.vertices())
            .filter(|(a, b)| a.uv[0] == -7.0 && a.color != b.color)
            .count();
        assert!(
            recoloured > 0,
            "pigment-only preset did not recolour the hair"
        );
        // A geometry change rebuilds and changes the solver state.
        write(r#"{"style":"bob","length_m":0.23,"density":0.5,"eumelanin":0.2}"#);
        demo.hair_parameter_revision = None;
        demo.advance(0.08).unwrap();
        assert_eq!(demo.hair_parameters.value("length_m"), Some(0.23));
        assert_ne!(
            demo.hair.state_debug(),
            bob_state,
            "geometry preset did not rebuild"
        );

        // `set_hair_parameters` accepts a parsed preset and is a no-op when equal.
        let same = demo.hair_parameters.clone();
        let before = demo.hair.state_debug();
        demo.set_hair_parameters(same).unwrap();
        assert_eq!(
            demo.hair.state_debug(),
            before,
            "equal parameters rebuilt hair"
        );
        let invalid = HairParameters::default().patched(&serde_json::json!({"length_m": 9.0}));
        assert!(invalid.is_err());
        let invalid_direct = HairParameters {
            length_m: 99.0,
            ..HairParameters::default()
        };
        assert!(demo.set_hair_parameters(invalid_direct).is_err());
        assert_eq!(demo.hair_parameters.style, Hairstyle::Bob);

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn face_constructor_preserves_animated_topology_and_attachment_density() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.preview_pose(0.9);
        let base = demo.mesh().unwrap();
        demo.face_parameters=crate::face_parameters::FaceParameters::default().patched(&serde_json::json!({"nose_width":1.3,"eyes_spacing":2.,"lips_height":1.2,"lashes_length":1.8,"brow_hair_density":0.})).unwrap();
        let changed = demo.mesh().unwrap();
        assert_eq!(base.indices(), changed.indices());
        assert_eq!(base.vertices().len(), changed.vertices().len());
        assert!(
            base.vertices()
                .iter()
                .zip(changed.vertices())
                .filter(|(a, b)| glam::Vec3::from_array(a.position)
                    .distance(glam::Vec3::from_array(b.position))
                    > 0.0001)
                .count()
                > 100
        );
        assert!(
            changed
                .vertices()
                .iter()
                .filter(|v| v.color[3] == 0.)
                .count()
                > base.vertices().iter().filter(|v| v.color[3] == 0.).count()
        );
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn parameters_preserve_real_model_topology_and_motion() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false;
        let baseline = demo.mesh().unwrap();
        demo.body_parameters = crate::body_parameters::BodyParameters::from_json(include_str!(
            "../../../assets/characters/blender-female/presets/tall.json"
        ))
        .unwrap();
        let changed = demo.mesh().unwrap();
        assert_eq!(baseline.indices(), changed.indices());
        assert_eq!(baseline.vertices().len(), changed.vertices().len());
        assert!(
            baseline
                .vertices()
                .iter()
                .zip(changed.vertices())
                .any(|(a, b)| (a.position[1] - b.position[1]).abs() > 0.1)
        );
        for _ in 0..120 {
            demo.advance(1. / 120.).unwrap();
        }
        let moving = demo.mesh().unwrap();
        assert!(
            moving
                .vertices()
                .iter()
                .all(|v| v.position.iter().all(|p| p.is_finite()))
        );
        assert!(
            changed
                .vertices()
                .iter()
                .zip(moving.vertices())
                .any(|(a, b)| (a.position[1] - b.position[1]).abs() > 0.005)
        );
    }
}

#[cfg(test)]
mod parameter_reload_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn watched_file_updates_and_invalid_json_keeps_last_body() {
        let path = std::env::temp_dir().join(format!("voxy-reload-{}.json", std::process::id()));
        std::fs::write(&path, "{\"height_cm\":182,\"breast_size\":1.3}").unwrap();
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false;
        demo.parameter_file = Some(path.clone());
        demo.advance(1. / 120.).unwrap();
        assert_eq!(demo.body_parameters.height_cm, 182.);
        let valid = demo.body_parameters;
        std::fs::write(&path, "{\"weight_kg\":0}").unwrap();
        demo.parameter_revision = None;
        demo.advance(1. / 120.).unwrap();
        assert_eq!(demo.body_parameters, valid);
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod film_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn actual_model_accepts_film_and_advances_a_frame() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false;
        demo.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        demo.advance(1. / 120.).unwrap();
        assert!(
            demo.mesh()
                .unwrap()
                .vertices()
                .iter()
                .all(|v| v.color.iter().all(|c| c.is_finite()))
        );
    }
}

#[cfg(test)]
mod parameter_skin_rebase_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn pupil_parameter_changes_only_eye_metadata_not_geometry_or_skin() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.simulate_hair = false;
        let small = demo
            .face_parameters
            .patched(&serde_json::json!({"pupil_diameter_mm":2.}))
            .unwrap();
        demo.face_parameters = small;
        let a = demo.mesh().unwrap();
        demo.face_parameters = demo
            .face_parameters
            .patched(&serde_json::json!({"pupil_diameter_mm":8.}))
            .unwrap();
        let b = demo.mesh().unwrap();
        assert_eq!(a.vertices(), b.vertices());
        let mut eyes = 0;
        for ((vertex, x), y) in a
            .vertices()
            .iter()
            .zip(a.explicit_material_coordinates().unwrap())
            .zip(b.explicit_material_coordinates().unwrap())
        {
            if crate::female_eyes::is_eye_uv(vertex.uv) {
                eyes += 1;
                assert!((x[2] - 0.001).abs() < 1e-7 && (y[2] - 0.004).abs() < 1e-7);
            } else {
                assert_eq!(x, y);
            }
        }
        assert!(eyes > 100);
        assert!(
            demo.face_parameters
                .patched(&serde_json::json!({"pupil_diameter_mm":9.}))
                .is_err()
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn skin_material_coordinates_stay_attached_across_morph_and_animation() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.simulate_hair = false;
        let reference = demo.mesh().unwrap();
        let count = demo.body_vertices;
        let coordinates = reference.explicit_material_coordinates().unwrap()[..count].to_vec();
        let positions: Vec<_> = reference.vertices()[..count]
            .iter()
            .map(|v| v.position)
            .collect();
        let mut parameters = demo.body_parameters;
        parameters.height_cm = 190.;
        parameters.torso_depth = 1.3;
        demo.set_body_parameters(parameters).unwrap();
        demo.advance(0.5).unwrap();
        let changed = demo.mesh().unwrap();
        assert_eq!(
            &changed.explicit_material_coordinates().unwrap()[..count],
            coordinates.as_slice()
        );
        let maximum_displacement = changed.vertices()[..count]
            .iter()
            .zip(&positions)
            .map(|(v, p)| {
                (0..3)
                    .map(|k| f64::from(v.position[k] - p[k]).powi(2))
                    .sum::<f64>()
                    .sqrt()
            })
            .fold(0.0_f64, f64::max);
        assert!(
            maximum_displacement > 0.1,
            "fixture must actually deform geometry"
        );
        demo.set_body_parameters(Default::default()).unwrap();
        demo.advance(0.5).unwrap();
        let restored = demo.mesh().unwrap();
        assert_eq!(
            &restored.explicit_material_coordinates().unwrap()[..count],
            coordinates.as_slice()
        );
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn parameter_edit_rebases_shell_without_accumulating_morphs() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false;
        let original_rest = demo.skin.rest_positions().to_vec();
        let original_mass: f64 = demo.skin.masses().iter().sum();
        let original_attachments = demo.attachments.clone();
        let mut parameters = demo.body_parameters;
        parameters.height_cm = 190.;
        parameters.torso_depth = 1.3;
        demo.set_body_parameters(parameters).unwrap();
        assert!(demo.skin.masses().iter().sum::<f64>() > original_mass);
        let changed_rest = demo.skin.rest_positions().to_vec();
        assert_eq!(demo.skin.positions(), demo.targets);
        demo.set_body_parameters(parameters).unwrap();
        assert_eq!(demo.skin.rest_positions(), changed_rest);
        demo.set_body_parameters(Default::default()).unwrap();
        assert_eq!(demo.skin.rest_positions(), original_rest);
        assert!((demo.skin.masses().iter().sum::<f64>() - original_mass).abs() < 1e-10);
        for (a, b) in demo.attachments.iter().zip(original_attachments) {
            assert!((a.stiffness - b.stiffness).abs() < 1e-8);
            assert!((a.viscosity - b.viscosity).abs() < 1e-8);
        }
        let before = demo.skin.rest_positions().to_vec();
        parameters.height_cm = f32::NAN;
        assert!(demo.set_body_parameters(parameters).is_err());
        assert_eq!(demo.skin.rest_positions(), before);
        parameters.height_cm = 190.;
        demo.secondary_only = false;
        demo.set_body_parameters(parameters).unwrap();
        demo.advance(1. / 240.).unwrap();
        assert!(
            demo.skin
                .positions()
                .iter()
                .flatten()
                .all(|x| x.is_finite())
        );
        assert!(
            demo.mesh()
                .unwrap()
                .vertices()
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
    }
}

#[cfg(test)]
mod parameterized_hair_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn edited_groom_and_collider_advance_in_the_same_space() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        let mut parameters = demo.body_parameters;
        parameters.height_cm = 182.;
        parameters.head_size = 1.2;
        demo.set_body_parameters(parameters).unwrap();
        let posed = demo.hair_collider_pose(0.);
        assert!(
            posed[..demo.body_vertices]
                .iter()
                .zip(&demo.vertices)
                .any(|(a, b)| (a.position[1] - b.position[1]).abs() > 0.02)
        );
        demo.advance(1. / 240.).unwrap();
        demo.hair
            .verify(demo.hair_physics_head_matrix(demo.time))
            .unwrap();
        assert!(
            demo.mesh()
                .unwrap()
                .vertices()
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
    }
}

#[cfg(test)]
mod nipple_refinement_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn response_advances_with_animation_time_and_survives_target_changes() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.surface_diffusion_enabled = false;
        let target = demo
            .body_parameters
            .patched(&serde_json::json!({"nipple_type":"projecting","nipple_cold_response":1.}))
            .unwrap();
        demo.set_body_parameters(target).unwrap();
        demo.enable_cold_response(0., 2., 8.).unwrap();
        let before = demo.mesh().unwrap();
        let shell = demo.skin.positions().to_vec();
        let bindings = demo.embedding.bindings().len();
        demo.advance(2.).unwrap();
        assert!((demo.cold_response.unwrap().response() - (1. - (-1_f64).exp())).abs() < 1e-12);
        assert_eq!(demo.skin.positions(), shell);
        assert_eq!(demo.embedding.bindings().len(), bindings);
        // Compare at the same animation pose to isolate response geometry.
        demo.preview_pose(0.);
        let after = demo.mesh().unwrap();
        assert!(
            before.vertices()[..demo.body_vertices]
                .iter()
                .zip(&after.vertices()[..demo.body_vertices])
                .filter(|(a, b)| (a.position[2] - b.position[2]).abs() > 0.0001)
                .count()
                > 30
        );
        let state = demo.cold_response.unwrap();
        assert!(demo.enable_cold_response(0., 0., 8.).is_err());
        assert_eq!(demo.cold_response, Some(state));
        assert!(demo.advance(f64::NAN).is_err());
        assert_eq!(demo.cold_response, Some(state));
        demo.set_body_parameters(
            target
                .patched(&serde_json::json!({"nipple_cold_response":0.}))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(demo.cold_response, Some(state));
        demo.advance(8.).unwrap();
        assert!(
            (demo.cold_response.unwrap().response() - state.response() * (-1_f64).exp()).abs()
                < 1e-12
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn response_uses_integrated_solver_time_instead_of_unconsumed_frame_time() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false;
        demo.set_body_parameters(
            demo.body_parameters
                .patched(&serde_json::json!({"nipple_cold_response":1.}))
                .unwrap(),
        )
        .unwrap();
        demo.enable_cold_response(0., 2., 8.).unwrap();
        demo.advance(0.001).unwrap();
        assert_eq!(demo.time, 0.);
        assert_eq!(demo.cold_response.unwrap().response(), 0.);
        demo.advance(0.1).unwrap();
        assert!(demo.time > 0. && demo.time <= 0.05);
        assert!(
            (demo.cold_response.unwrap().response() - (1. - (-demo.time / 2.).exp())).abs() < 1e-12
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn refined_landmarks_have_complete_bindings_and_visible_cold_deformation() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.surface_diffusion_enabled = false;
        demo.simulate_hair = false;
        demo.animation_only = true;
        assert_eq!(demo.body_vertices, 60_866);
        assert_eq!(demo.embedding.bindings().len(), demo.body_vertices);
        let neutral = demo
            .body_parameters
            .patched(&serde_json::json!({"nipple_type":"projecting"}))
            .unwrap();
        demo.set_body_parameters(neutral).unwrap();
        let warm = demo.mesh().unwrap();
        let cold = neutral
            .patched(&serde_json::json!({"nipple_cold_response":1.}))
            .unwrap();
        demo.set_body_parameters(cold).unwrap();
        let chilled = demo.mesh().unwrap();
        let changed = warm.vertices()[..demo.body_vertices]
            .iter()
            .zip(&chilled.vertices()[..demo.body_vertices])
            .filter(|(a, b)| (a.position[2] - b.position[2]).abs() > 0.0001)
            .count();
        assert!(
            changed > 30,
            "too few vertices resolve the nipple response: {changed}"
        );
        assert!(
            chilled
                .vertices()
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
        let render: Vec<_> = demo.vertices[..demo.body_vertices]
            .iter()
            .map(|v| v.position.map(f64::from))
            .collect();
        let unchanged = demo
            .embedding
            .deform(
                demo.skin.rest_positions(),
                demo.skin.rest_positions(),
                &render,
            )
            .unwrap();
        assert_eq!(unchanged, render);
    }
}

#[cfg(test)]
mod film_state_capture_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn moving_body_film_conserves_source_adjusted_mass_over_two_seconds() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = false;
        demo.surface_diffusion_enabled = false;
        demo.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        let settings = crate::film_settings::FilmSettings::default()
            .patched(&serde_json::json!({"source_rate_m3_s":1e-9,"self_contact_enabled":true}))
            .unwrap();
        demo.film.as_mut().unwrap().configure(settings).unwrap();
        let mut maximum_error = 0_f64;
        for _ in 0..120 {
            demo.advance(1. / 60.).unwrap();
            maximum_error = maximum_error.max(
                demo.film
                    .as_ref()
                    .unwrap()
                    .verify_mass_balance(1e-9)
                    .unwrap(),
            );
        }
        assert!((demo.time - 2.).abs() < 1e-10);
        assert!(demo.max_displacement > 1e-6);
        let mesh = demo.mesh().unwrap();
        let state = demo.film.as_ref().unwrap().state_snapshot();
        let representatives: Vec<usize> =
            serde_json::from_value(state["representatives"].clone()).unwrap();
        let points: Vec<[f64; 3]> =
            serde_json::from_value(state["physics"]["pointsM"].clone()).unwrap();
        let triangles: Vec<[usize; 3]> =
            serde_json::from_value(state["physics"]["triangles"].clone()).unwrap();
        for index in triangles
            .iter()
            .flatten()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            assert_eq!(
                points[index],
                mesh.vertices()[representatives[index]]
                    .position
                    .map(f64::from)
            );
        }
        assert!(
            (state["measurements"]["sourceAddedMassKg"].as_f64().unwrap() - 2e-6).abs() < 1e-15
        );
        println!(
            "MOVING FILM MASS: 120 frames, time={} s, max relative error={maximum_error:.9e}, contact transfer={} m3",
            demo.time, state["measurements"]["selfContact"]["grossTransferredVolumeM3"]
        );
    }
    fn check_physical_film_clock(secondary_only: bool) {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.secondary_only = secondary_only;
        demo.simulate_hair = false;
        demo.surface_diffusion_enabled = false;
        demo.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        let settings = crate::film_settings::FilmSettings::default()
            .patched(&serde_json::json!({"source_rate_m3_s":1e-9}))
            .unwrap();
        demo.film.as_mut().unwrap().configure(settings).unwrap();
        let before = demo.film.as_ref().unwrap().state_snapshot();
        demo.advance(0.001).unwrap();
        assert_eq!(demo.time, 0.);
        assert_eq!(demo.film.as_ref().unwrap().state_snapshot(), before);
        demo.advance(0.1).unwrap();
        // Six consumed 1/120 s steps may differ from the decimal literal by
        // a few rounding ulps; no elapsed backlog may reach the film clock.
        assert!((demo.time - 0.05).abs() <= 4. * f64::EPSILON * 0.05);
        let mesh = demo.mesh().unwrap();
        let state = demo.film.as_ref().unwrap().state_snapshot();
        let representatives: Vec<usize> =
            serde_json::from_value(state["representatives"].clone()).unwrap();
        let points: Vec<[f64; 3]> =
            serde_json::from_value(state["physics"]["pointsM"].clone()).unwrap();
        let triangles: Vec<[usize; 3]> =
            serde_json::from_value(state["physics"]["triangles"].clone()).unwrap();
        for index in triangles
            .iter()
            .flatten()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            assert_eq!(
                points[index],
                mesh.vertices()[representatives[index]]
                    .position
                    .map(f64::from)
            );
        }
        let initial = before["measurements"]["massKg"].as_f64().unwrap();
        let actual = state["measurements"]["massKg"].as_f64().unwrap();
        let density = state["physics"]["material"]["density"].as_f64().unwrap();
        assert!((actual - initial - demo.time * 1e-9 * density).abs() < initial * 1e-12);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn physical_film_uses_consumed_solver_time_and_current_surface() {
        check_physical_film_clock(true);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn full_skin_solver_film_uses_consumed_time_and_current_surface() {
        check_physical_film_clock(false);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn animated_film_uses_current_pose_and_rejects_truncated_time() {
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.simulate_hair = false;
        demo.surface_diffusion_enabled = false;
        demo.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        let settings = crate::film_settings::FilmSettings::default()
            .patched(&serde_json::json!({"source_rate_m3_s":1e-9}))
            .unwrap();
        demo.film.as_mut().unwrap().configure(settings).unwrap();
        let before = demo.film.as_ref().unwrap().state_snapshot();
        demo.advance(0.05).unwrap();
        let mesh = demo.mesh().unwrap();
        let state = demo.film.as_ref().unwrap().state_snapshot();
        let representatives: Vec<usize> =
            serde_json::from_value(state["representatives"].clone()).unwrap();
        let points: Vec<[f64; 3]> =
            serde_json::from_value(state["physics"]["pointsM"].clone()).unwrap();
        let previous: Vec<[f64; 3]> =
            serde_json::from_value(before["physics"]["pointsM"].clone()).unwrap();
        assert!(
            points
                .iter()
                .zip(previous)
                .any(|(a, b)| a.iter().zip(b).any(|(x, y)| (x - y).abs() > 1e-5))
        );
        let triangles: Vec<[usize; 3]> =
            serde_json::from_value(state["physics"]["triangles"].clone()).unwrap();
        let used: std::collections::BTreeSet<_> = triangles.iter().flatten().copied().collect();
        assert_eq!(points.len(), representatives.len());
        // Numerical snapshots store coordinates for referenced film vertices;
        // unused OBJ slots are zero and do not belong to the substrate.
        for index in used {
            assert_eq!(
                points[index],
                mesh.vertices()[representatives[index]]
                    .position
                    .map(f64::from)
            );
        }
        let initial = before["measurements"]["massKg"].as_f64().unwrap();
        let actual = state["measurements"]["massKg"].as_f64().unwrap();
        let density = state["physics"]["material"]["density"].as_f64().unwrap();
        assert!((actual - initial - 0.05 * 1e-9 * density).abs() < initial * 1e-12);
        let time = demo.time;
        let animation_time = demo.animation_time;
        let cold = demo.cold_response;
        assert!(demo.advance(0.101).is_err());
        assert_eq!(demo.time, time);
        assert_eq!(demo.animation_time, animation_time);
        assert_eq!(demo.cold_response, cold);
        assert_eq!(demo.film.as_ref().unwrap().state_snapshot(), state);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn viewer_callback_exports_actual_film_once_for_the_requested_frame() {
        let directory = std::env::temp_dir().join(format!(
            "voxy-viewer-film-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("body.json");
        let mut demo = super::FemaleDemo::new().unwrap();
        demo.animation_only = true;
        demo.simulate_hair = false;
        demo.surface_diffusion_enabled = false;
        std::fs::write(&path, demo.body_parameters.to_json().to_string()).unwrap();
        demo.parameter_file = Some(path.clone());
        demo.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        demo.advance(0.01).unwrap();
        let mass = demo.film.as_ref().unwrap().measurements()["massKg"]
            .as_f64()
            .unwrap();
        let request = crate::model_presentation::request_film_state(&path).unwrap();
        let id = request["requestId"].as_str().unwrap();
        demo.record_presentation(42, [800, 600]);
        let result = crate::model_presentation::film_state_status(&path, id).unwrap();
        assert_eq!(result["status"], "ready");
        assert_eq!(result["frame"], 42);
        assert_eq!(result["filmEnabled"], true);
        let snapshot_path = std::path::Path::new(result["path"].as_str().unwrap());
        let bytes = std::fs::read(snapshot_path).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            saved["state"]["measurements"]["massKg"].as_f64().unwrap(),
            mass
        );
        assert_eq!(saved["state"]["format"], "voxy.surface-film-state.v1");
        demo.record_presentation(43, [800, 600]);
        assert_eq!(std::fs::read(snapshot_path).unwrap(), bytes);
        std::fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(test)]
mod male_asset_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn male_source_has_complete_bindings_and_advances() {
        let mut male = super::FemaleDemo::new_male().unwrap();
        assert_eq!(male.body_vertices, 44_880);
        assert_eq!(male.embedding.bindings().len(), male.body_vertices);
        assert!(!male.show_hair);
        male.animation_only = true;
        male.surface_diffusion_enabled = false;
        let parameters=male.body_parameters.patched(&serde_json::json!({"nipple_type":"projecting","nipple_radius_mm":4.,"nipple_projection_mm":2.,"nipple_cold_response":1.,"areola_radius_mm":10.})).unwrap();
        male.set_body_parameters(parameters).unwrap();
        male.advance(1. / 120.).unwrap();
        assert!(
            male.mesh()
                .unwrap()
                .vertices()
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
    }
}

#[cfg(test)]
mod model_selection_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn source_switch_rebuilds_bindings_and_preserves_view_controls() {
        let mut model = super::FemaleDemo::new().unwrap();
        model.show_strain = true;
        model.animation_only = true;
        model.yaw = 0.7;
        let male = model
            .body_parameters
            .patched(&serde_json::json!({"body_model":"male"}))
            .unwrap();
        model.set_body_parameters(male).unwrap();
        assert_eq!(model.body_vertices, 44_880);
        assert_eq!(model.embedding.bindings().len(), 44_880);
        assert!(model.show_strain && model.animation_only);
        assert_eq!(model.yaw, 0.7);
        let female = model
            .body_parameters
            .patched(&serde_json::json!({"body_model":"female"}))
            .unwrap();
        model.set_body_parameters(female).unwrap();
        assert_eq!(model.body_vertices, 60_866);
        assert_eq!(model.embedding.bindings().len(), 60_866);
        assert!(
            model
                .body_parameters
                .patched(&serde_json::json!({"body_model":"unknown"}))
                .is_err()
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn source_switch_transfers_existing_fluid_without_mass_loss() {
        let mut model = super::FemaleDemo::new().unwrap();
        model.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        let before = model.body_parameters;
        let male = before
            .patched(&serde_json::json!({"body_model":"male"}))
            .unwrap();
        model.animation_only = true;
        model.surface_diffusion_enabled = false;
        model.simulate_hair = false;
        let settings = crate::film_settings::FilmSettings::default()
            .patched(&serde_json::json!({"source_rate_m3_s":1e-9}))
            .unwrap();
        model.film.as_mut().unwrap().configure(settings).unwrap();
        model.advance(1. / 240.).unwrap();
        let old = model.film.as_ref().unwrap().measurements();
        model.set_body_parameters(male).unwrap();
        let new = model.film.as_ref().unwrap().measurements();
        let mass = old["massKg"].as_f64().unwrap();
        assert!((new["massKg"].as_f64().unwrap() - mass).abs() / mass < 1e-12);
        assert_eq!(new["initialMassKg"], old["initialMassKg"]);
        assert_eq!(new["sourceAddedMassKg"], old["sourceAddedMassKg"]);
        model.set_body_parameters(before).unwrap();
        let restored = model.film.as_ref().unwrap().measurements();
        assert!((restored["massKg"].as_f64().unwrap() - mass).abs() / mass < 1e-12);
        model.advance(1. / 240.).unwrap();
        let advanced = model.film.as_ref().unwrap().measurements();
        let addition = advanced["sourceAddedMassKg"].as_f64().unwrap()
            - restored["sourceAddedMassKg"].as_f64().unwrap();
        assert!((addition - 1000. * 1e-9 / 240.).abs() < 1e-15);
        assert!((advanced["massKg"].as_f64().unwrap() - mass - addition).abs() < 1e-15);
    }
}

#[cfg(test)]
mod source_switch_geometry_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn switched_film_uses_morphed_geometry_in_the_first_frame() {
        let mut model = super::FemaleDemo::new().unwrap();
        model.animation_only = true;
        model.simulate_hair = false;
        model.surface_diffusion_enabled = false;
        model.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        let mass = model.film.as_ref().unwrap().measurements()["massKg"]
            .as_f64()
            .unwrap();
        let parameters = model
            .body_parameters
            .patched(&serde_json::json!({"body_model":"male","height_cm":190.,"torso_depth":1.2}))
            .unwrap();
        model.set_body_parameters(parameters).unwrap();
        let first = model.film.as_ref().unwrap().measurements();
        let mesh = model.mesh().unwrap();
        model
            .film
            .as_mut()
            .unwrap()
            .update_substrate(mesh.vertices())
            .unwrap();
        let refreshed = model.film.as_ref().unwrap().measurements();
        assert_eq!(
            first["maximumCellThicknessM"],
            refreshed["maximumCellThicknessM"]
        );
        assert!((first["massKg"].as_f64().unwrap() - mass).abs() / mass < 1e-12);
        assert_eq!(first["sourceAddedMassKg"], refreshed["sourceAddedMassKg"]);
    }
}

#[cfg(test)]
mod same_source_film_morph_tests {
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn morphed_film_updates_immediately_without_resetting_time_or_mass() {
        let mut model = super::FemaleDemo::new().unwrap();
        model.animation_only = true;
        model.simulate_hair = false;
        model.surface_diffusion_enabled = false;
        model.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        model.advance(1. / 120.).unwrap();
        let before = model.film.as_ref().unwrap().measurements();
        let time = model.time;
        let parameters = model
            .body_parameters
            .patched(&serde_json::json!({"height_cm":190.,"torso_depth":1.2}))
            .unwrap();
        model.set_body_parameters(parameters).unwrap();
        assert_eq!(model.time, time);
        assert!(!model.simulate_hair);
        let first = model.film.as_ref().unwrap().measurements();
        let mesh = model.mesh().unwrap();
        model
            .film
            .as_mut()
            .unwrap()
            .update_substrate(mesh.vertices())
            .unwrap();
        let refreshed = model.film.as_ref().unwrap().measurements();
        assert_eq!(
            first["maximumCellThicknessM"],
            refreshed["maximumCellThicknessM"]
        );
        let mass = before["massKg"].as_f64().unwrap();
        assert!((first["massKg"].as_f64().unwrap() - mass).abs() / mass < 1e-12);
        assert_eq!(first["sourceAddedMassKg"], before["sourceAddedMassKg"]);
        assert_ne!(
            first["maximumCellThicknessM"],
            before["maximumCellThicknessM"]
        );
        model
            .set_body_parameters(super::super::body_parameters::BodyParameters::default())
            .unwrap();
        assert_eq!(model.time, time);
        let reset = model.film.as_ref().unwrap().measurements();
        assert!((reset["massKg"].as_f64().unwrap() - mass).abs() / mass < 1e-12);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn appearance_only_edit_preserves_live_physics_and_film() {
        let mut model = super::FemaleDemo::new().unwrap();
        model.animation_only = true;
        model.simulate_hair = false;
        model.surface_diffusion_enabled = false;
        model.enable_film([0., 0.20, 0.13], 0.04, 5e-8).unwrap();
        model.advance(1. / 120.).unwrap();
        let before = model.film.as_ref().unwrap().measurements();
        let positions = model.skin.positions().to_vec();
        let time = model.time;
        let params = model
            .body_parameters
            .patched(&serde_json::json!({"areola_radius_mm":25.,"areola_pigmentation":0.4}))
            .unwrap();
        model.set_body_parameters(params).unwrap();
        assert_eq!(model.time, time);
        assert_eq!(model.skin.positions(), positions);
        assert_eq!(model.film.as_ref().unwrap().measurements(), before);
        assert_eq!(model.body_parameters, params);
    }
}

#[cfg(test)]
mod warm_light_tests {
    #[test]
    #[ignore = "checks warm/cold lighting on real posed render geometry"]
    fn actual_blink_warm_light_matches_cold() {
        let mut model = super::FemaleDemo::new().unwrap();
        model.animation_only = true;
        model.simulate_hair = false;
        model.show_hair = false;
        model.preview_pose(0.);
        model.mesh().unwrap();
        model.preview_pose(0.9);
        let warm = model.mesh().unwrap();
        *model.surface_light_guess.borrow_mut() = None;
        let cold = model.mesh().unwrap();
        assert_eq!(warm.indices(), cold.indices());
        let mut maximum = 0_f32;
        for (a, b) in warm.vertices().iter().zip(cold.vertices()) {
            assert_eq!(a.position, b.position);
            for channel in 0..3 {
                maximum = maximum.max((a.color[channel] - b.color[channel]).abs());
            }
        }
        assert!(maximum <= 1e-6, "lighting error {maximum}");
        println!("ACTUAL BLINK WARM/COLD max_rgb_error={maximum}");
    }
}

#[cfg(test)]
mod authored_jump_integration_tests {
    use super::*;
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct JumpFrameCheckpoint {
        version: u32,
        executable_blake3: String,
        frame: usize,
        continuous_contacts: bool,
        rows: Vec<serde_json::Value>,
        time: f64,
        animation_time: f64,
        accumulator: f64,
        max_displacement: f64,
        targets: Vec<[f64; 3]>,
        secondary: [[[f64; 3]; 2]; 4],
        lashes: Vec<[[f64; 3]; 2]>,
        regions: Vec<physics_bio::tissue::TissueCheckpoint>,
        skin: physics_bio::skin::SkinCheckpoint,
        hair: crate::female_hair::FemaleHairCheckpoint,
    }

    fn jump_pose_digest(demo: &FemaleDemo) -> String {
        let mut pose = blake3::Hasher::new();
        for position in demo.skin.positions() {
            for coordinate in position {
                pose.update(&coordinate.to_le_bytes());
            }
        }
        for frame in demo.hair.gpu_surface_frames() {
            for vector in [frame.position_arc, frame.u_red, frame.v_green, frame.w_blue] {
                for coordinate in vector {
                    pose.update(&coordinate.to_le_bytes());
                }
            }
        }
        pose.finalize().to_hex().to_string()
    }

    impl JumpFrameCheckpoint {
        fn executable_digest() -> &'static str {
            static DIGEST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
            DIGEST.get_or_init(|| {
                let executable = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
                let mut hash = blake3::Hasher::new();
                hash.update_reader(executable).unwrap();
                hash.finalize().to_hex().to_string()
            })
        }

        fn restore(self, demo: &mut FemaleDemo) -> Result<(), &'static str> {
            if self.version != 2
                || self.executable_blake3 != Self::executable_digest()
                || self.frame > 720
                || [self.time, self.animation_time, self.accumulator]
                    .iter()
                    .any(|v| !v.is_finite())
                || !self.max_displacement.is_finite()
                || self.max_displacement < 0.
                || self.targets.len() != demo.targets.len()
                || !self.targets.iter().flatten().all(|v| v.is_finite())
                || self.regions.len() != demo.regions.len()
            {
                return Err("invalid jump checkpoint");
            }

            let mut skin = demo.skin.clone();
            skin.restore_checkpoint(self.skin)?;
            let mut hair = demo.hair.prepare_checkpoint(self.hair)?;
            let mut secondary = demo.secondary.clone();
            for (motion, state) in secondary.iter_mut().zip(self.secondary) {
                motion.restore_kinematics(state)?;
            }
            let lashes = demo.features.prepare_lash_checkpoint(self.lashes)?;
            let mut regions = demo.regions.clone();
            for (region, state) in regions.iter_mut().zip(self.regions) {
                region.restore_checkpoint(state)?;
            }

            demo.skin = skin;
            demo.hair.exchange_prepared(&mut hair);
            demo.secondary = secondary;
            demo.features.publish_lashes(lashes);
            demo.regions = regions;
            demo.targets = self.targets;
            demo.time = self.time;
            demo.animation_time = self.animation_time;
            demo.steps = self.frame;
            demo.accumulator = self.accumulator;
            demo.max_displacement = self.max_displacement;
            Ok(())
        }

        fn write(
            demo: &FemaleDemo,
            directory: &std::path::Path,
            continuous_contacts: bool,
            rows: &[serde_json::Value],
        ) -> std::io::Result<()> {
            let checkpoint = Self {
                version: 2,
                executable_blake3: Self::executable_digest().to_owned(),
                frame: demo.steps,
                continuous_contacts,
                rows: rows.to_vec(),
                time: demo.time,
                animation_time: demo.animation_time,
                accumulator: demo.accumulator,
                max_displacement: demo.max_displacement,
                targets: demo.targets.clone(),
                secondary: demo
                    .secondary
                    .each_ref()
                    .map(|motion| [motion.offset(), motion.velocity()]),
                lashes: demo.features.lash_checkpoint(),
                regions: demo
                    .regions
                    .iter()
                    .map(crate::volume_regions::Region::checkpoint)
                    .collect(),
                skin: demo.skin.checkpoint(),
                hair: demo.hair.checkpoint(),
            };
            let temporary = directory.join("frame-state.json.tmp");
            let file = std::fs::File::create(&temporary)?;
            let mut writer = std::io::BufWriter::new(file);
            serde_json::to_writer(&mut writer, &checkpoint)?;
            std::io::Write::flush(&mut writer)?;
            std::fs::rename(temporary, directory.join("frame-state.json"))
        }
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn jump_checkpoint_repeats_next_authored_frame() {
        compare_next_authored_frame_after_checkpoint(false);
    }

    #[test]
    #[ignore = "full-density continuous contacts can take several minutes per frame"]
    fn jump_checkpoint_repeats_next_continuous_authored_frame() {
        compare_next_authored_frame_after_checkpoint(true);
    }

    fn compare_next_authored_frame_after_checkpoint(continuous_contacts: bool) {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = true;
        demo.enable_authored_jump().unwrap();
        if continuous_contacts {
            demo.hair.qualify_continuous_contacts();
        }
        demo.advance(1. / 120.).unwrap();

        let path = std::env::temp_dir().join(format!(
            "voxy-jump-checkpoint-{}-{continuous_contacts}",
            std::process::id()
        ));
        std::fs::create_dir(&path).unwrap();
        let state_path = path.join("frame-state.json");
        JumpFrameCheckpoint::write(&demo, &path, continuous_contacts, &[]).unwrap();
        let checkpoint: JumpFrameCheckpoint =
            serde_json::from_slice(&std::fs::read(&state_path).unwrap()).unwrap();

        demo.advance(1. / 120.).unwrap();
        JumpFrameCheckpoint::write(&demo, &path, continuous_contacts, &[]).unwrap();
        let expected = std::fs::read(&state_path).unwrap();

        let mut restored = FemaleDemo::new().unwrap();
        restored.secondary_only = true;
        restored.simulate_hair = true;
        restored.enable_authored_jump().unwrap();
        if continuous_contacts {
            restored.hair.qualify_continuous_contacts();
        }
        checkpoint.restore(&mut restored).unwrap();
        restored.advance(1. / 120.).unwrap();
        JumpFrameCheckpoint::write(&restored, &path, continuous_contacts, &[]).unwrap();
        let actual = std::fs::read(&state_path).unwrap();
        std::fs::remove_dir_all(path).unwrap();
        assert_eq!(blake3::hash(&actual), blake3::hash(&expected));
    }

    #[test]
    #[ignore = "real GPU and original full-density coupled authored jump with continuous contacts"]
    fn coupled_authored_jump_real_gpu_hair_first_frame() {
        qualify_coupled_gpu_frames(true, 1, true, None);
    }
    #[test]
    #[ignore = "real GPU and original full-density coupled authored jump in default runtime contact mode"]
    fn coupled_authored_jump_real_gpu_hair_default_first_frame() {
        qualify_coupled_gpu_frames(false, 1, true, None);
    }
    #[test]
    #[ignore = "real GPU, full-density continuous-contact authored jump including the difficult second frame"]
    fn coupled_authored_jump_real_gpu_hair_two_frames() {
        qualify_coupled_gpu_frames(true, 2, true, None);
    }
    #[test]
    #[ignore = "requires real GPU; paired first frame of the full-density continuous-contact jump"]
    fn coupled_authored_jump_real_gpu_refinement_readback_parity() {
        let full = qualify_coupled_gpu_frames(true, 1, true, None);
        let tail = qualify_coupled_gpu_frames(true, 1, false, None);
        assert!(
            full == tail,
            "readback changed the published pose or GPU work"
        );
    }
    #[test]
    #[ignore = "requires real GPU; paired full-density first frame with selective precision fallback"]
    fn coupled_authored_jump_real_gpu_five_fallback_parity() {
        let ordinary = qualify_coupled_gpu_frames(true, 1, true, Some(false));
        let selective = qualify_coupled_gpu_frames(true, 1, true, Some(true));
        assert!(
            ordinary == selective,
            "selective fallback changed the pose or GPU work"
        );
    }

    #[derive(PartialEq)]
    struct CoupledFrameResult {
        skin_bits: Vec<u64>,
        hair_bits: Vec<u32>,
        contact_submissions: usize,
        native_fallbacks: usize,
    }
    fn qualify_coupled_gpu_frames(
        continuous: bool,
        frames: usize,
        full_readback: bool,
        five_fallback: Option<bool>,
    ) -> CoupledFrameResult {
        assert!((1..=2).contains(&frames));
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let info = adapter.get_info();
        assert_ne!(info.device_type, wgpu::DeviceType::Cpu);
        eprintln!("COUPLED HAIR GPU adapter={info:?}");
        let (device, queue) = pollster::block_on(adapter.request_device(
            &crate::gpu_hair_solver::qualification_device_descriptor(&adapter),
        ))
        .unwrap();
        let mut solver = pollster::block_on(
            crate::gpu_hair_solver::GpuHairLinearSolver::new_coupled(&device, &queue),
        )
        .unwrap();
        solver.joint_full_refinement_readback = full_readback;
        if let Some(enabled) = five_fallback {
            solver.set_five_fallback_for_qualification(enabled);
        }
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = true;
        demo.enable_authored_jump().unwrap();
        if continuous {
            demo.hair.qualify_continuous_contacts();
        }
        assert_eq!(demo.hair.gpu_surface_frames().len(), 469 * 21);
        for frame in 1..=frames {
            eprintln!(
                "COUPLED HAIR GPU BEGIN frame={frame} bounded_frames={frames} required_full_cycle=720"
            );
            let before = (solver.calls, solver.joint_equality_dispatches);
            let began = std::time::Instant::now();
            demo.advance_with_hair_solver(1. / 120., &mut solver)
                .unwrap_or_else(|error| {
                    panic!(
                        "coupled GPU preparation: {error}; backend={:?}",
                        solver.last_error
                    )
                });
            // The swept Newton owner keeps structural factors native and may use
            // only GPU contact coordinates. Count actual equality dispatches,
            // not just callback attempts which could all choose native fallback.
            assert!(
                solver.calls > before.0 || solver.joint_equality_dispatches > before.1,
                "coupled physical step bypassed all GPU dispatch paths"
            );
            assert_eq!(demo.steps, frame);
            demo.hair
                .verify(demo.hair_physics_head_matrix(demo.time))
                .unwrap();
            assert!(
                demo.skin
                    .positions()
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite())
            );
            eprintln!(
                "COUPLED HAIR GPU passed_frames={frame} bounded_frames={frames} required_full_cycle=720 continuous_contacts={continuous} full_refinement_readback={full_readback} elapsed_s={} structural_calls={} refinement_dispatches={} joint_coordinate_calls={} joint_equality_dispatches={} joint_equality_submissions={} coordinate_batches={} reused_qr_columns={} dual_hint_attempts={} early_release_directions={} admitted={} native_fallbacks={} scope=bounded_frames_only_no_full_cycle_or_FPS_claim",
                began.elapsed().as_secs_f64(),
                solver.calls,
                solver.refinement_dispatches,
                solver.joint_coordinate_calls,
                solver.joint_equality_dispatches,
                solver.joint_equality_submissions,
                solver.joint_coordinate_batches,
                solver.joint_qr_columns_reused,
                solver.joint_dual_hint_attempts,
                solver.joint_early_release_direction_calls,
                solver.joint_admitted,
                solver.joint_native_fallbacks
            );
        }
        CoupledFrameResult {
            skin_bits: demo
                .skin
                .positions()
                .iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect(),
            hair_bits: demo
                .hair
                .gpu_surface_frames()
                .into_iter()
                .flat_map(|frame| {
                    [frame.position_arc, frame.u_red, frame.v_green, frame.w_blue]
                        .into_iter()
                        .flatten()
                        .map(f32::to_bits)
                })
                .collect(),
            contact_submissions: solver.joint_equality_submissions,
            native_fallbacks: solver.joint_native_fallbacks,
        }
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn coupled_hair_backend_preserves_publication_and_native_retry() {
        struct Backend {
            calls: usize,
            reject: bool,
        }
        impl physics::hair::HairLinearSolver for Backend {
            fn solve(
                &mut self,
                systems: &[physics::hair::HairLinearSystem],
            ) -> Result<Vec<Vec<f64>>, &'static str> {
                self.calls += 1;
                if self.reject {
                    return Err("injected coupled hair backend failure");
                }
                systems
                    .iter()
                    .map(physics::hair::HairLinearSystem::solve_native)
                    .collect()
            }
        }
        let guides = |demo: &FemaleDemo| {
            demo.hair
                .gpu_surface_frames()
                .into_iter()
                .map(|frame| [frame.position_arc, frame.u_red, frame.v_green, frame.w_blue])
                .collect::<Vec<_>>()
        };
        for secondary_only in [false, true] {
            let mut actual = FemaleDemo::new().unwrap();
            actual.secondary_only = secondary_only;
            actual.enable_authored_jump().unwrap();
            let mut reference = FemaleDemo::new().unwrap();
            reference.secondary_only = secondary_only;
            reference.enable_authored_jump().unwrap();
            let skin = actual.skin.positions().to_vec();
            let hair = guides(&actual);
            let time = actual.time;
            let steps = actual.steps;
            let mut rejected = Backend {
                calls: 0,
                reject: true,
            };
            assert_eq!(
                actual.advance_with_hair_solver(1. / 120., &mut rejected),
                Err("injected coupled hair backend failure")
            );
            assert!(
                rejected.calls > 0,
                "coupled simulation bypassed the injected backend"
            );
            assert_eq!(actual.skin.positions(), skin);
            assert_eq!(guides(&actual), hair);
            assert_eq!((actual.time, actual.steps), (time, steps));
            // Failed physical preparation retains queued time for retry.
            let mut native = Backend {
                calls: 0,
                reject: false,
            };
            actual.advance_with_hair_solver(0., &mut native).unwrap();
            reference.advance(1. / 120.).unwrap();
            assert!(native.calls > 0);
            assert_eq!(
                (actual.time, actual.steps),
                (reference.time, reference.steps)
            );
            assert_eq!(actual.skin.positions(), reference.skin.positions());
            assert_eq!(guides(&actual), guides(&reference));
        }
    }
    #[test]
    #[ignore = "full 720-frame authored jump with original skin and 469-guide groom"]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn authored_jump_full_coupled_cycle_qualification() {
        const FULL_CYCLE_FRAMES: usize = 720;
        let frame_limit = std::env::var("VOXY_AUTHORED_JUMP_FRAME_LIMIT")
            .ok()
            .map_or(FULL_CYCLE_FRAMES, |limit| {
                limit.parse::<usize>().expect("invalid frame limit")
            });
        assert!((1..=FULL_CYCLE_FRAMES).contains(&frame_limit));
        let directory = std::path::PathBuf::from(
            std::env::var("VOXY_AUTHORED_JUMP_QUALIFICATION_DIR")
                .expect("set qualification output directory"),
        );
        std::fs::create_dir_all(&directory).unwrap();
        assert!(
            !directory.join("summary.json").exists(),
            "preserve existing qualification; use a new directory"
        );
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        demo.simulate_hair = true;
        demo.enable_authored_jump().unwrap();
        let continuous_contacts =
            std::env::var("VOXY_AUTHORED_JUMP_CONTINUOUS_CONTACTS").as_deref() == Ok("1");
        if continuous_contacts {
            demo.hair.qualify_continuous_contacts();
        }
        let gpu_enabled = std::env::var("VOXY_AUTHORED_JUMP_GPU_HAIR").as_deref() == Ok("1");
        let mut gpu = if gpu_enabled {
            let instance = voxy_render::GraphicsOptions::default().create_instance();
            let adapter =
                pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
            let info = adapter.get_info();
            assert_ne!(info.device_type, wgpu::DeviceType::Cpu);
            eprintln!("AUTHORED FULL CYCLE GPU {info:?}");
            let (device, queue) = pollster::block_on(adapter.request_device(
                &crate::gpu_hair_solver::qualification_device_descriptor(&adapter),
            ))
            .unwrap();
            Some(
                pollster::block_on(crate::gpu_hair_solver::GpuHairLinearSolver::new_coupled(
                    &device, &queue,
                ))
                .unwrap(),
            )
        } else {
            None
        };
        assert_eq!(demo.hair.gpu_surface_frames().len(), 469 * 21);
        let resume = std::env::var_os("VOXY_AUTHORED_JUMP_RESUME_FRAME_STATE");
        let requested_frame_state = std::env::var_os("VOXY_AUTHORED_JUMP_WRITE_FRAME_STATE");
        assert!(
            !gpu_enabled || (resume.is_none() && requested_frame_state.is_none()),
            "GPU checkpoint support requires preserving backend state"
        );
        let write_frame_state = !gpu_enabled;
        let mut rows = if let Some(path) = resume {
            let checkpoint: JumpFrameCheckpoint = serde_json::from_reader(std::io::BufReader::new(
                std::fs::File::open(path).unwrap(),
            ))
            .unwrap();
            assert_eq!(checkpoint.continuous_contacts, continuous_contacts);
            assert!(checkpoint.frame <= frame_limit);
            assert_eq!(checkpoint.rows.len(), checkpoint.frame);
            for (index, row) in checkpoint.rows.iter().enumerate() {
                assert_eq!(row["frame"].as_u64(), Some(index as u64 + 1));
            }
            let rows = checkpoint.rows.clone();
            checkpoint.restore(&mut demo).unwrap();
            if let Some(last) = rows.last() {
                assert_eq!(last["time_s"].as_f64(), Some(demo.time));
                assert_eq!(
                    last["published_pose_blake3"].as_str(),
                    Some(jump_pose_digest(&demo).as_str()),
                    "checkpoint pose differs from the last accepted frame"
                );
            }
            rows
        } else {
            Vec::new()
        };
        let resumed_after_frame = write_frame_state
            .then_some(demo.steps)
            .filter(|&frame| frame > 0);
        let write = |status: &str,
                     phase: &str,
                     frame: usize,
                     error: Option<&str>,
                     rows: &Vec<serde_json::Value>| {
            let report = serde_json::json!({"status":status,"phase":phase,"process_id":std::process::id(),"updated_unix_ms":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(),"attempted_frame":frame,"completed_frames":rows.len(),"resumed_after_frame":resumed_after_frame,"required_frames":FULL_CYCLE_FRAMES,"requested_frames":frame_limit,"simulated_seconds":rows.len() as f64/120.,"guide_count":469,"segments_per_guide":20,"authored_jump":true,"continuous_contacts":continuous_contacts,"gpu_hair_backend":gpu_enabled,"error":error,"steps":rows,"scope":"actual coupled simulation; skin and geometric admission CPU; no rendering or FPS claim"});
            let temporary = directory.join("summary.json.tmp");
            std::fs::write(&temporary, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
            std::fs::rename(temporary, directory.join("summary.json")).unwrap();
        };
        write("running", "initializing", demo.steps, None, &rows);
        for frame in demo.steps + 1..=frame_limit {
            let previous_time = demo.time;
            let previous_steps = demo.steps;
            let previous_skin = demo.skin.positions().to_vec();
            let guide_state = |demo: &FemaleDemo| {
                demo.hair
                    .gpu_surface_frames()
                    .into_iter()
                    .map(|f| [f.position_arc, f.u_red, f.v_green, f.w_blue])
                    .collect::<Vec<_>>()
            };
            let previous_hair = guide_state(&demo);
            let started = std::time::Instant::now();
            write("running", "preparing", frame, None, &rows);
            eprintln!(
                "AUTHORED FULL CYCLE BEGIN frame={frame}/720 completed={}",
                rows.len()
            );
            let advance = physics::hair::observe_contact_frame(frame, || match gpu.as_mut() {
                Some(solver) => demo.advance_with_hair_solver(1. / 120., solver),
                None => demo.advance(1. / 120.),
            });
            if let Err(error) = advance {
                let preserved = demo.time == previous_time
                    && demo.steps == previous_steps
                    && demo.skin.positions() == previous_skin
                    && guide_state(&demo) == previous_hair;
                std::fs::write(directory.join("failure-state.json"),serde_json::to_vec_pretty(&serde_json::json!({"frame":frame,"error":error,"published_time_s":demo.time,"published_steps":demo.steps,"time_skin_guide_frames_preserved":preserved,"scope":"displayed pose state, not every internal cache"})).unwrap()).unwrap();
                write("failed", "preparing", frame, Some(error), &rows);
                assert!(preserved, "failed coupled step changed published state");
                panic!("authored coupled frame {frame}: {error}");
            }
            write("running", "verifying", frame, None, &rows);
            if let Err(error) = demo.hair.verify(demo.hair_physics_head_matrix(demo.time)) {
                write(
                    "verification_failed",
                    "verifying",
                    frame,
                    Some(error),
                    &rows,
                );
                panic!("authored hair admission frame {frame}: {error}");
            }
            if !demo
                .skin
                .positions()
                .iter()
                .flatten()
                .all(|x| x.is_finite())
            {
                write(
                    "verification_failed",
                    "verifying",
                    frame,
                    Some("nonfinite skin position"),
                    &rows,
                );
                panic!("nonfinite skin position at authored frame {frame}");
            }
            let elapsed = started.elapsed().as_secs_f64() * 1000.;
            let gpu_counts=gpu.as_ref().map(|solver|serde_json::json!({"structural_calls":solver.calls,"joint_coordinate_calls":solver.joint_coordinate_calls,"joint_equality_dispatches":solver.joint_equality_dispatches,"joint_equality_submissions":solver.joint_equality_submissions,"joint_result_cache_hits":solver.joint_result_cache_hits,"workspace_creations":solver.joint_workspace_creations,"workspace_reuses":solver.joint_workspace_reuses,"coordinate_batches":solver.joint_coordinate_batches,"joint_admitted":solver.joint_admitted,"native_contact_fallbacks":solver.joint_native_fallbacks}));
            if frame == 1 && std::env::var_os("VOXY_AUTHORED_JUMP_EXPORT_FIRST_POSE").is_some() {
                let hair: Vec<_> = demo
                    .hair
                    .gpu_surface_frames()
                    .iter()
                    .map(|f| [f.position_arc, f.u_red, f.v_green, f.w_blue])
                    .collect();
                serde_json::to_writer(
                    std::fs::File::create(directory.join("first-pose.json")).unwrap(),
                    &serde_json::json!({"skin": demo.skin.positions(), "hair": hair}),
                )
                .unwrap();
            }
            let published_pose_blake3 = jump_pose_digest(&demo);
            rows.push(serde_json::json!({"frame":frame,"time_s":demo.time,"elapsed_ms":elapsed,"skin_ms":demo.solver_ms[0],"hair_ms":demo.solver_ms[1],"gpu_counts":gpu_counts,"published_pose_blake3":published_pose_blake3,"hair_substeps":demo.hair.last_step_substeps()}));
            if write_frame_state {
                JumpFrameCheckpoint::write(&demo, &directory, continuous_contacts, &rows).unwrap();
            }
            write("running", "completed_frame", frame, None, &rows);
            eprintln!(
                "AUTHORED FULL CYCLE frame={frame}/720 time_s={} elapsed_ms={elapsed:.3} skin_ms={:.3} hair_ms={:.3}",
                demo.time, demo.solver_ms[0], demo.solver_ms[1]
            );
        }
        assert_eq!(demo.steps, frame_limit);
        let status = if frame_limit == FULL_CYCLE_FRAMES {
            "passed"
        } else {
            "partial"
        };
        write(status, "complete", frame_limit, None, &rows);
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn authored_jump_initialization_preserves_rest_and_advances_coupled_skin_hair() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.secondary_only = true;
        let skin_before = demo.skin.positions().to_vec();
        let targets_before = demo.targets.clone();
        demo.enable_authored_jump().unwrap();
        let source = demo.rig.authored_jump_source().unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &source,
            &demo.skin_rig.authored_jump_source().unwrap()
        ));
        assert_eq!(demo.skin.positions(), skin_before);
        for matrix in demo.gpu_jump_palette() {
            assert!(
                matrix.abs_diff_eq(glam::Mat4::IDENTITY, 2e-6),
                "authored initialization changed render rest pose"
            );
        }
        let shell = demo
            .skin_rig
            .jump_pose_points(&demo.skin_reference_rest, 0.);
        for (a, b) in shell.iter().zip(&targets_before) {
            assert!(
                (0..3).all(|k| (a[k] - b[k]).abs() < 2e-6),
                "authored initialization changed skin targets"
            );
        }
        let replica = demo.background_view_replica().unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &source,
            &replica.rig.authored_jump_source().unwrap()
        ));
        for time in [0., 0.38, 0.81, 1.26, 5.] {
            assert_eq!(demo.rig.jump_palette(time), replica.rig.jump_palette(time));
        }
        for _ in 0..8 {
            demo.advance(1. / 120.).unwrap();
            demo.hair
                .verify(demo.hair_physics_head_matrix(demo.time))
                .unwrap();
            assert!(
                demo.skin
                    .positions()
                    .iter()
                    .flatten()
                    .all(|x| x.is_finite())
            );
            assert!(demo.solver_ms.iter().all(|ms| ms.is_finite() && *ms > 0.));
            eprintln!(
                "AUTHORED COUPLED step={} time_s={} skin_ms={} hair_ms={}",
                demo.steps, demo.time, demo.solver_ms[0], demo.solver_ms[1]
            );
        }
        assert_eq!(demo.steps, 8);
        assert!(
            demo.skin
                .positions()
                .iter()
                .zip(&skin_before)
                .any(|(a, b)| a != b)
        );
        assert!(demo.enable_authored_jump().is_err());
        assert!(std::sync::Arc::ptr_eq(
            &source,
            &demo.rig.authored_jump_source().unwrap()
        ));
    }
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "slow: authored gait asset parse in debug"
    )]
    fn gait_hair_physics_opt_in_steps_hair_under_authored_gait() {
        use crate::humanoid_locomotion::LocomotionClip;
        let snapshot = |frames: &[voxy_render::FiberSurfaceFrame]| {
            frames
                .iter()
                .map(|frame| (frame.position_arc, frame.u_red, frame.v_green, frame.w_blue))
                .collect::<Vec<_>>()
        };
        // One gait binding, two ticks: default (false) must leave hair untouched;
        // opting in steps the solver against the freshly published gait pose.
        let mut gait = FemaleDemo::new().unwrap();
        gait.animation_only = true;
        assert!(!gait.gait_hair_physics);
        gait.enable_authored_gait(LocomotionClip::Walk).unwrap();
        let before = snapshot(&gait.gpu_hair_surface_frames());
        gait.advance(1. / 120.).unwrap();
        assert!(!gait.hair_in_posed_space());
        assert_eq!(gait.gpu_hair_surface_transform(), gait.hair_head_pose());
        let after_skeleton_only = snapshot(&gait.gpu_hair_surface_frames());
        assert_eq!(
            before, after_skeleton_only,
            "gait_hair_physics=false must leave hair untouched"
        );
        assert_eq!(gait.steps, 0);
        gait.gait_hair_physics = true;
        let before_opt_in = snapshot(&gait.gpu_hair_surface_frames());
        gait.advance(1. / 120.).unwrap();
        assert!(gait.hair_in_posed_space());
        assert_eq!(gait.gpu_hair_surface_transform(), glam::Mat4::IDENTITY);
        let after_opt_in = snapshot(&gait.gpu_hair_surface_frames());
        assert_ne!(
            before_opt_in, after_opt_in,
            "gait_hair_physics=true must advance the hair solver"
        );
        assert_eq!(
            gait.steps, 0,
            "gait hair stepping must not claim nonlinear physical steps"
        );
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn grounded_preview_keeps_shared_source_when_replacing_the_body() {
        use crate::humanoid_locomotion::LocomotionClip;
        let mut demo = FemaleDemo::new().unwrap();
        assert!(demo.enable_authored_gait(LocomotionClip::Walk).is_err());
        demo.animation_only = true;
        demo.enable_authored_gait(LocomotionClip::Walk).unwrap();
        let source = demo.rig.authored_gait_source().unwrap().0;
        assert!(std::sync::Arc::ptr_eq(
            &source,
            &demo.skin_rig.authored_gait_source().unwrap().0
        ));
        demo.advance(0.1).unwrap();
        let points = demo
            .skin_rig
            .pose_points(&demo.skin_reference_rest, demo.time as f32);
        demo.select_grounded_gait(LocomotionClip::Jog).unwrap();
        let transitioned = demo
            .skin_rig
            .pose_points(&demo.skin_reference_rest, demo.time as f32);
        let maximum = points
            .iter()
            .zip(transitioned)
            .flat_map(|(a, b)| (0..3).map(move |i| (a[i] - b[i]).abs()))
            .fold(0f64, f64::max);
        assert!(
            maximum < 1e-6,
            "render-precision transition displacement {maximum}m"
        );
        demo.advance(0.08).unwrap();
        let points = demo
            .skin_rig
            .pose_points(&demo.skin_reference_rest, demo.time as f32);
        demo.select_grounded_gait(LocomotionClip::Sprint).unwrap();
        let interrupted = demo
            .skin_rig
            .pose_points(&demo.skin_reference_rest, demo.time as f32);
        assert!(
            points
                .iter()
                .zip(interrupted)
                .all(|(a, b)| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5))
        );
        let phase = demo.grounded_playback.as_ref().unwrap().normalized_phase();
        let parameters = demo
            .body_parameters
            .patched(&serde_json::json!({"body_model":"male"}))
            .unwrap();
        demo.set_body_parameters(parameters).unwrap();
        assert!(demo.animation_only);
        assert!(std::sync::Arc::ptr_eq(
            &source,
            &demo.rig.authored_gait_source().unwrap().0
        ));
        assert!(std::sync::Arc::ptr_eq(
            &source,
            &demo.skin_rig.authored_gait_source().unwrap().0
        ));
        assert!(demo.title().contains("Sprint"));
        assert_eq!(
            demo.grounded_playback.as_ref().unwrap().normalized_phase(),
            phase
        );
        demo.advance(1. / 120.).unwrap();
        assert!(demo.time > 0.);
        assert_eq!(
            demo.steps, 0,
            "preview must not claim a nonlinear physical step"
        );
        assert!(demo.enable_authored_gait(LocomotionClip::Sprint).is_err());
    }

    #[test]
    #[ignore = "full-resolution mesh timing diagnostic; run explicitly with VOXY_FACE_MESH_TRACE=1"]
    fn physical_stance_full_mesh_profile() {
        physical_stance_full_mesh_samples(&[1, 2, 3, 4]);
    }

    #[test]
    #[ignore = "full-resolution physical cycle fixtures for the independent GPU light solver gate"]
    fn physical_stance_diffusion_cycle_fixtures() {
        physical_stance_full_mesh_samples(&[1, 31, 61, 91, 121, 151]);
    }

    #[allow(
        clippy::await_holding_refcell_ref,
        reason = "single-threaded test: the input is only borrowed immutably while the GPU work awaits"
    )]
    fn physical_stance_full_mesh_samples(ticks: &[usize]) {
        let mut demo = FemaleDemo::new().unwrap();
        demo.enable_physical_stance().unwrap();
        for (sample, &tick) in ticks.iter().enumerate() {
            while demo.steps < tick {
                demo.advance(crate::female_physical_stance::STEP).unwrap();
            }
            let started = std::time::Instant::now();
            let mesh = demo.mesh_with_full_hair().unwrap();
            assert!(mesh.vertices().len() > demo.body_vertices);
            assert!(
                mesh.vertices()
                    .iter()
                    .all(|v| v.position.iter().all(|x| x.is_finite()))
            );
            eprintln!(
                "PHYSICAL_STANCE_FULL_MESH sample={sample} vertices={} elapsed_ms={:.3}",
                mesh.vertices().len(),
                started.elapsed().as_secs_f64() * 1000.
            );
            if let Ok(directory) = std::env::var("VOXY_STANCE_DIFFUSION_FIXTURES") {
                let input = demo.surface_light_input.borrow();
                let input = input.as_ref().expect("full model surface light input");
                let reference = demo.surface_light_guess.borrow();
                let mut fixture = skin_light_diffusion::gpu_parity_fixture(
                    &input.points,
                    &input.triangles,
                    &input.source,
                    reference.as_deref().unwrap(),
                )
                .unwrap();
                fixture["time_seconds"] = serde_json::json!(demo.time);
                std::fs::create_dir_all(&directory).unwrap();
                std::fs::write(
                    std::path::Path::new(&directory).join(format!("stance-{sample}.json")),
                    serde_json::to_vec(&fixture).unwrap(),
                )
                .unwrap();
            }
        }
    }

    #[test]
    #[ignore = "actual full-character GPU incident-light source parity"]
    #[allow(
        clippy::await_holding_refcell_ref,
        reason = "single-threaded test: the input is only borrowed immutably while the GPU work awaits"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn physical_stance_gpu_incident_matches_cpu_equation() {
        pollster::block_on(async {
            let mut demo = FemaleDemo::new().unwrap();
            demo.enable_physical_stance().unwrap();
            demo.advance(crate::female_physical_stance::STEP).unwrap();
            let (mesh, bindings) = demo.mesh_with_gpu_light_bindings(true).unwrap();
            assert!(!bindings.is_empty());
            let mut color_error = 0f32;
            for binding in &bindings {
                let target = mesh.vertices()[binding.target as usize];
                for c in 0..4 {
                    let expected = (0..3)
                        .map(|i| {
                            mesh.vertices()[binding.sources[i] as usize].color[c]
                                * binding.weights[i]
                        })
                        .sum::<f32>();
                    color_error = color_error.max((target.color[c] - expected).abs());
                }
            }
            eprintln!(
                "FULL MODEL INHERITED COLORS bindings={} maximum_error={color_error}",
                bindings.len()
            );
            assert!(color_error < 3e-7);
            let input_guard = demo.surface_light_input.borrow();
            let input = input_guard.as_ref().unwrap();
            let instance = voxy_render::GraphicsOptions::default().create_instance();
            let adapter = instance
                .request_adapter(&Default::default())
                .await
                .expect("GPU required");
            let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
            eprintln!("FULL MODEL INCIDENT {:?}", adapter.get_info());
            let renderer =
                voxy_render::SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let geometry = renderer.upload_compute_mesh(&device, &mesh).unwrap();
            let triangles: Vec<_> = input
                .triangles
                .iter()
                .map(|t| t.map(|i| i as u32))
                .collect();
            let settings = voxy_render::SurfaceLightFrameSettings {
                key_direction: crate::female_transmission::key_direction().to_array(),
                key_weight: 0.6,
                fill_direction: [0.8, 0.2, 0.5],
                fill_weight: 0.2,
                ambient: 0.2,
                albedo: [0.72, 0.46, 0.34, 1.],
                surface_fraction: 0.35,
                radii: [0.002, 0.001, 0.0005],
            };
            let mut light = voxy_render::SurfaceLightFrame::new_with_reference_normals(
                &device,
                &geometry,
                &triangles,
                settings,
                &demo.surface_light_normals(),
            )
            .await
            .unwrap();
            let mut encoder = device.create_command_encoder(&Default::default());
            light.encode(&mut encoder, 64).unwrap();
            let size = demo.body_vertices as u64 * 16;
            let dispatch = voxy_render::ComputeDispatch::gather_buffers(
                &device,
                &mut encoder,
                &[
                    (light.incident_buffer(), 0, 0, size),
                    (light.admission().accepted_buffer(), 0, size, size * 2),
                    (light.admission().header_buffer(), 0, size * 3, 32),
                ],
                size * 3 + 32,
            )
            .unwrap();
            queue.submit([encoder.finish()]);
            let mut pending = dispatch.begin_read();
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let bytes = pending.try_read().unwrap().unwrap();
            let values: Vec<_> = bytes[..size as usize]
                .chunks_exact(16)
                .map(|row| {
                    std::array::from_fn::<f32, 4, _>(|c| {
                        f32::from_le_bytes(row[c * 4..c * 4 + 4].try_into().unwrap())
                    })
                })
                .collect();
            let mut maximum = 0f64;
            let mut worst = 0;
            for (i, (actual, reference)) in values.iter().zip(&input.source).enumerate() {
                assert!(
                    actual.iter().all(|c| c.is_finite() && *c >= 0.),
                    "invalid incident vertex {i}"
                );
                for c in 0..3 {
                    let error = (f64::from(actual[c]) - reference[c]).abs();
                    if error > maximum {
                        maximum = error;
                        worst = i;
                    }
                }
            }
            eprintln!(
                "FULL MODEL INCIDENT vertices={} maximum_error={maximum} worst_vertex={worst}",
                values.len()
            );
            assert!(
                maximum < 3e-6,
                "GPU direct source differs from existing CPU light equation: {maximum}"
            );
            let header: Vec<_> = bytes[(size * 3) as usize..]
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .collect();
            assert_eq!(&header[..4], &[0, 1, 1, 1]);
            let accepted: Vec<_> = bytes[size as usize..(size * 2) as usize]
                .chunks_exact(16)
                .map(|row| {
                    std::array::from_fn::<f32, 4, _>(|c| {
                        f32::from_le_bytes(row[c * 4..c * 4 + 4].try_into().unwrap())
                    })
                })
                .collect();
            let reference_guard = demo.surface_light_guess.borrow();
            let reference = reference_guard.as_ref().unwrap();
            let mut diffuse_error = 0f64;
            for (actual, reference) in accepted.iter().zip(reference) {
                for c in 0..3 {
                    diffuse_error = diffuse_error.max((f64::from(actual[c]) - reference[c]).abs());
                }
            }
            eprintln!(
                "FULL MODEL DIFFUSE maximum_error={diffuse_error} error_estimate={}",
                f32::from_bits(header[4])
            );
            assert!(
                diffuse_error < 1e-3,
                "full-model resident light equation drift {diffuse_error}"
            );
            drop(reference_guard);
            drop(input_guard);
            demo.resident_surface_light = true;
            *demo.surface_light_input.borrow_mut() = None;
            *demo.surface_light_guess.borrow_mut() = None;
            let started = std::time::Instant::now();
            let gpu_mesh = demo.mesh_with_full_hair().unwrap();
            assert!(
                demo.surface_light_input.borrow().is_none()
                    && demo.surface_light_guess.borrow().is_none(),
                "resident frame executed the CPU diffusion solver"
            );
            assert_eq!(gpu_mesh.indices(), mesh.indices());
            assert_eq!(gpu_mesh.authored_normals(), mesh.authored_normals());
            assert_eq!(
                gpu_mesh.explicit_material_coordinates(),
                mesh.explicit_material_coordinates()
            );
            let inherited: std::collections::HashSet<_> =
                bindings.iter().map(|b| b.target as usize).collect();
            for (i, (actual, original)) in
                gpu_mesh.vertices().iter().zip(mesh.vertices()).enumerate()
            {
                assert_eq!(actual.position, original.position);
                assert_eq!(actual.uv, original.uv);
                if i >= demo.body_vertices && !inherited.contains(&i) {
                    assert_eq!(
                        actual.color, original.color,
                        "independent feature color changed at {i}"
                    );
                }
            }
            eprintln!(
                "FULL MODEL CPU DIFFUSION SKIPPED vertices={} elapsed_ms={:.3} other_geometry_and_materials_preserved=true",
                gpu_mesh.vertices().len(),
                started.elapsed().as_secs_f64() * 1000.
            );
        });
    }

    #[test]
    #[ignore = "full-density actual posed groom GPU geometry parity"]
    fn physical_stance_resident_hair_matches_full_cpu_groom() {
        pollster::block_on(async {
            let mut demo = FemaleDemo::new().unwrap();
            demo.enable_physical_stance().unwrap();
            demo.resident_surface_light = true;
            let instance = voxy_render::GraphicsOptions::default().create_instance();
            let adapter = instance
                .request_adapter(&Default::default())
                .await
                .expect("GPU required");
            let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
            eprintln!("ACTUAL GROOM GPU {:?}", adapter.get_info());
            let initial_input = demo.gpu_hair_surface_input().unwrap();
            let _pool = voxy_render::ComputeReadbackPool::configure(
                &device,
                voxy_render::ComputeReadbackLimits {
                    max_bytes: initial_input.bytes().len() as u64,
                    max_buffers: 1,
                },
            )
            .unwrap();
            let program =
                voxy_render::ComputeProgram::new(&device, voxy_render::FIBER_SURFACE_SHADER)
                    .await
                    .unwrap();
            for tick in [1, 31] {
                while demo.steps < tick {
                    demo.advance(crate::female_physical_stance::STEP).unwrap();
                }
                let mesh = demo.mesh_with_full_hair().unwrap();
                let cpu: Vec<_> = mesh
                    .vertices()
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| v.uv[0] == -7.)
                    .collect();
                let input = demo.gpu_hair_surface_input().unwrap();
                assert_eq!(cpu.len(), input.vertex_count() as usize);
                assert_eq!(cpu.len(), 2_363_760);
                let job = program.create_job(&device, input.bytes()).unwrap();
                let mut encoder = device.create_command_encoder(&Default::default());
                let dispatch = job
                    .encode(&mut encoder, [input.vertex_count().div_ceil(64), 1, 1])
                    .unwrap();
                queue.submit([encoder.finish()]);
                let mut pending = dispatch.begin_read();
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                let bytes = pending.try_read().unwrap().unwrap();
                let output = input.output(&bytes).unwrap();
                let normals = mesh.authored_normals().unwrap();
                let mut position_error = 0f32;
                let mut normal_error = 0f32;
                for ((original_index, v), row) in cpu.iter().zip(output.chunks_exact(48)) {
                    let values: [f32; 12] = std::array::from_fn(|c| {
                        f32::from_le_bytes(row[c * 4..c * 4 + 4].try_into().unwrap())
                    });
                    position_error = position_error
                        .max(Vec3::from_slice(&values[..3]).distance(Vec3::from(v.position)));
                    normal_error = normal_error.max(
                        Vec3::from_slice(&values[9..12])
                            .distance(Vec3::from(normals[*original_index])),
                    );
                    assert_eq!(&values[3..5], &v.uv);
                    assert_eq!(&values[5..9], &v.color);
                }
                eprintln!(
                    "ACTUAL GROOM PARITY tick={tick} vertices={} max_position_error_m={position_error} max_normal_error={normal_error}",
                    cpu.len()
                );
                assert!(
                    position_error < 3e-7 && normal_error < 3e-7,
                    "posed groom mismatch"
                );
                let body = demo.mesh_without_hair().unwrap();
                let expected: Vec<_> = mesh.vertices().iter().filter(|v| v.uv[0] != -7.).collect();
                assert_eq!(body.vertices().len(), expected.len());
                for (actual, expected) in body.vertices().iter().zip(expected) {
                    assert_eq!(actual, expected);
                }
            }
        });
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn physical_stance_preview_renders_the_accepted_pose() {
        let mut demo = FemaleDemo::new().unwrap();
        demo.enable_physical_stance().unwrap();
        let initial = demo.posed_surface_vertices();
        for _ in 0..12 {
            demo.advance(crate::female_physical_stance::STEP).unwrap();
        }
        let vertices = demo.posed_surface_vertices();
        let stance = demo.physical_stance.as_ref().unwrap();
        let actor = glam::Mat4::from_translation(stance.offset.as_vec3());
        let expected: Vec<_> = stance
            .pose
            .skin_matrices(&demo.rig.skeleton)
            .unwrap()
            .into_iter()
            .map(|matrix| actor * matrix)
            .collect();
        assert_eq!(
            demo.gpu_jump_palette(),
            expected,
            "GPU palette must retain accepted physical IK and actor displacement"
        );
        assert_eq!(demo.hair_head_matrix(demo.time), expected[3]);
        let floor_height = stance.floor_height;
        let lowest = vertices[..demo.body_vertices]
            .iter()
            .map(|v| f64::from(v.position[1]))
            .fold(f64::INFINITY, f64::min);
        assert!(
            (lowest - floor_height).abs() < 3e-6,
            "rendered physical stance floor clearance {}",
            lowest - floor_height
        );
        assert!(vertices.iter().zip(&initial).any(|(a, b)| {
            Vec3::from_array(a.position).distance(Vec3::from_array(b.position)) > 0.001
        }));
        assert_eq!(demo.steps, 12);
        assert!(demo.enable_physical_stance().is_err());
        eprintln!(
            "PHYSICAL_STANCE_RENDER {}",
            serde_json::json!({"steps":demo.steps,
            "body_vertices":demo.body_vertices,"floor_clearance_m":lowest-floor_height})
        );
    }
}

#[cfg(test)]
#[path = "female_groom_gpu_tests.rs"]
mod resident_groom_render_tests;
