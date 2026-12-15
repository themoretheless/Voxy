//! World-space decal authoring, validation and viewport geometry.
use crate::*;
use glam::Vec3;
use voxy_render::{SceneMesh, SceneVertex};

pub(crate) const DECAL_SCHEMA: &str = "game.decal-3d.v1";
pub(crate) const TRIGGER_DECAL_SCHEMA: &str = "game.trigger-decal-3d.v1";

/// Default size, color and finite lifetime for a newly authored decal.
/// A finite lifetime is kept as a real field so the Components inspector
/// always exposes it as editable JSON.
pub(crate) fn default_decal() -> voxy_gameplay::Decal3D {
    voxy_gameplay::Decal3D {
        size: [1.0, 1.0],
        color: [1.0; 4],
        lifetime: Some(5.0),
        fade: true,
    }
}

pub(crate) fn default_trigger_decal() -> voxy_gameplay::TriggerDecal3D {
    voxy_gameplay::TriggerDecal3D {
        decal: default_decal(),
        despawn_on_exit: true,
    }
}

/// Rejects authored decal descriptors outside the runtime codec bounds.
pub(crate) fn validate_document(document: &voxy_scene::SceneDocument) -> Result<(), EditorError> {
    crate::component_fields::validate_decal_descriptors(document)
}

/// Rejects live decal descriptors outside the runtime codec bounds.
pub(crate) fn validate_scene(graph: &voxy_scene::SceneGraph) -> Result<(), EditorError> {
    for (_, decal) in graph.components::<voxy_gameplay::Decal3D>() {
        if !decal.valid() {
            return Err("invalid game.decal-3d.v1 descriptor".into());
        }
    }
    for (_, trigger) in graph.components::<voxy_gameplay::TriggerDecal3D>() {
        if !trigger.valid() {
            return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
        }
    }
    Ok(())
}

struct MeshDecal {
    owner: voxy_scene::NodeId,
    decal: voxy_gameplay::Decal3D,
    alpha: f32,
}

fn collect_decals(
    graph: &voxy_scene::SceneGraph,
    decals: Option<&voxy_gameplay::SceneDecals>,
) -> Result<Vec<MeshDecal>, EditorError> {
    let mut entries = Vec::new();
    if let Some(decals) = decals {
        for (_, trigger) in graph.active_components::<voxy_gameplay::TriggerDecal3D>() {
            if !trigger.valid() {
                return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
            }
        }
        for owner in decals.owners() {
            let Some(decal) = graph.component::<voxy_gameplay::Decal3D>(owner)? else {
                continue;
            };
            if !decal.valid() {
                return Err("invalid game.decal-3d.v1 descriptor".into());
            }
            entries.push(MeshDecal {
                owner,
                decal: *decal,
                alpha: decals.alpha(owner),
            });
        }
        return Ok(entries);
    }
    // Edit mode previews authored decals and trigger-decal templates. Play
    // renders only live `SceneDecals` entries so templates do not linger.
    for (owner, decal) in graph.active_components::<voxy_gameplay::Decal3D>() {
        if !decal.valid() {
            return Err("invalid game.decal-3d.v1 descriptor".into());
        }
        entries.push(MeshDecal {
            owner,
            decal: *decal,
            alpha: 1.0,
        });
    }
    for (owner, trigger) in graph.active_components::<voxy_gameplay::TriggerDecal3D>() {
        if !trigger.valid() {
            return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
        }
        entries.push(MeshDecal {
            owner,
            decal: trigger.decal,
            alpha: 1.0,
        });
    }
    Ok(entries)
}

pub(crate) fn build_mesh(
    graph: &voxy_scene::SceneGraph,
    decals: Option<&voxy_gameplay::SceneDecals>,
    eye: Option<glam::Vec3>,
) -> Result<Option<SceneMesh>, EditorError> {
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut entries = collect_decals(graph, decals)?;
    if let Some(eye) = eye {
        entries.sort_by(|left, right| {
            let distance = |owner| {
                graph
                    .world_matrix(owner)
                    .ok()
                    .map_or(0.0, |world| world.w_axis.truncate().distance_squared(eye))
            };
            distance(right.owner).total_cmp(&distance(left.owner))
        });
    }
    for MeshDecal {
        owner,
        decal,
        alpha,
    } in entries
    {
        if alpha <= 0.0 {
            continue;
        }
        let world = graph.world_matrix(owner)?;
        let base = vertices.len() as u32;
        let normal = world
            .transform_vector3(Vec3::Z)
            .normalize_or_zero()
            .to_array();
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            normals.push(normal);
            vertices.push(SceneVertex {
                position: world
                    .transform_point3(Vec3::new(x * decal.size[0], y * decal.size[1], 0.001))
                    .to_array(),
                uv: [x + 0.5, 0.5 - y],
                color: [
                    decal.color[0],
                    decal.color[1],
                    decal.color[2],
                    decal.color[3] * alpha,
                ],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    if vertices.is_empty() {
        return Ok(None);
    }
    SceneMesh::new(vertices, indices)
        .and_then(|mesh| mesh.with_normals(normals))
        .map(Some)
        .map_err(|error| error.to_string().into())
}

impl App {
    fn check_decal_edit(&self) -> Result<(), EditorError> {
        if self.standalone {
            return Err("open the editor to author decals".into());
        }
        if self.play.playing.is_some() {
            return Err("stop play before editing decals".into());
        }
        if self.editor_file_status().is_some() {
            return Err("finish the current file operation before editing decals".into());
        }
        if self.designing_ui() {
            return Err("leave UI layout mode before authoring decals".into());
        }
        if self.retarget_draft.is_some() {
            return Err("apply or cancel the retarget profile edit first".into());
        }
        Ok(())
    }

    /// World pose for a newly authored decal.
    ///
    /// When an object is selected (and is not an authored camera), the decal is
    /// placed at that object's world origin and adopts its world rotation with
    /// unit scale, so it lies on the selected object's local XY surface. With no
    /// usable selection it is placed at the viewport camera target in front of
    /// the view.
    fn decal_placement(&self) -> Result<voxy_scene::Transform, EditorError> {
        if let Some(&node) = self.instances.get(self.selected)
            && self.scene.component::<EditorCamera>(node)?.is_none()
        {
            let world = self.scene.world_matrix(node)?;
            let (_, rotation, translation) = world.to_scale_rotation_translation();
            if translation.is_finite() && rotation.is_finite() {
                let rotation = if rotation.length_squared() > 1e-8 {
                    rotation.normalize()
                } else {
                    glam::Quat::IDENTITY
                };
                return Ok(voxy_scene::Transform {
                    translation,
                    rotation,
                    scale: Vec3::ONE,
                });
            }
        }
        Ok(voxy_scene::Transform {
            translation: self.camera.target,
            ..Default::default()
        })
    }

    fn decal_component_page(&self, id: &voxy_scene::ObjectId, schema: &str) -> usize {
        self.authoring_document()
            .ok()
            .and_then(|document| {
                let object = document.objects.iter().find(|object| &object.id == id)?;
                let fields = crate::component_fields::fields(object).ok()?;
                fields
                    .iter()
                    .position(|field| field.schema == schema)
                    .map(|index| index / 6)
            })
            .unwrap_or(0)
    }

    fn focus_decal_components(&mut self, id: &voxy_scene::ObjectId, schema: &str) {
        self.inspector = InspectorMode::Components(self.decal_component_page(id, schema));
        self.field = None;
        self.component_edit = None;
        self.parenting = None;
        self.follow_pick = None;
        self.panel_cache = None;
    }

    /// Spawns a new root node carrying `game.decal-3d.v1`, selects it, opens
    /// its Components fields and commits one undoable authoring history step.
    pub(crate) fn add_decal(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.check_decal_edit()?;
        if self.instances.len() >= scene_limits::OBJECTS {
            return Err("scene object capacity reached".into());
        }
        let sequence = self.authoring.next_object_id;
        let id = voxy_scene::ObjectId(format!("object-{sequence}"));
        let placement = self.decal_placement()?;
        let mut document = self.authoring_document()?;
        document.objects.push(voxy_scene::SceneObject {
            id: id.clone(),
            name: format!("Decal {sequence}"),
            parent: None,
            active: true,
            translation: placement.translation.to_array(),
            precise_translation_bits: None,
            rotation: placement.rotation.to_array(),
            scale: [1.0; 3],
            components: std::collections::BTreeMap::from([(
                DECAL_SCHEMA.to_owned(),
                serde_json::to_value(default_decal())?,
            )]),
        });
        validate_document(&document)?;
        let next = self.validate_authoring_document(&document)?;
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit(document, &self.authoring.authoring_project.registry)?;
        self.restore_authoring()?;
        self.authoring.next_object_id = next;
        self.select_object_ids(std::slice::from_ref(&id));
        self.tree_scroll = self.selected.saturating_sub(3);
        self.focus_decal_components(&id, DECAL_SCHEMA);
        self.update_edit_title();
        Ok(())
    }

    /// Adds or removes `game.trigger-decal-3d.v1` on the selected node.
    pub(crate) fn toggle_trigger_decal(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.check_decal_edit()?;
        let index = self.selected;
        if index >= self.instances.len() {
            return Err("select an object to attach a trigger decal".into());
        }
        let id = self.object_ids[index].clone();
        let mut document = self.authoring_document()?;
        let object = document
            .objects
            .get_mut(index)
            .ok_or("select an object to attach a trigger decal")?;
        if object.components.remove(TRIGGER_DECAL_SCHEMA).is_none() {
            object.components.insert(
                TRIGGER_DECAL_SCHEMA.to_owned(),
                serde_json::to_value(default_trigger_decal())?,
            );
        }
        validate_document(&document)?;
        let next = self.validate_authoring_document(&document)?;
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit(document, &self.authoring.authoring_project.registry)?;
        self.restore_authoring()?;
        self.authoring.next_object_id = next;
        self.select_object_ids(std::slice::from_ref(&id));
        self.focus_decal_components(&id, TRIGGER_DECAL_SCHEMA);
        self.update_edit_title();
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn decal_mesh(&self, eye: Option<Vec3>) -> Result<Option<SceneMesh>, EditorError> {
        build_mesh(&self.scene, self.play.decals.as_ref(), eye)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_decal_mesh_builds_world_quad() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::Decal3D {
                    size: [1.0, 2.0],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let mesh = build_mesh(&scene, None, None).unwrap().unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices().len(), 6);
        assert_eq!(mesh.authored_normals().unwrap()[0], [0.0, 0.0, 1.0]);
    }
    #[test]
    fn editor_decal_mesh_sorts_far_to_near() {
        let mut scene = voxy_scene::SceneGraph::new(2);
        for z in [1.0_f32, 5.0] {
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: glam::Vec3::new(0.0, 0.0, z),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::Decal3D {
                        size: [1.0; 2],
                        color: [1.0; 4],
                        lifetime: None,
                        fade: true,
                    },
                )
                .unwrap();
        }
        let mesh = build_mesh(&scene, None, Some(glam::Vec3::new(0.0, 0.0, 10.0)))
            .unwrap()
            .unwrap();
        assert!((mesh.vertices()[0].position[2] - 1.001).abs() < 1e-4);
        assert!((mesh.vertices()[4].position[2] - 5.001).abs() < 1e-4);
    }

    #[test]
    fn trigger_decal_previews_only_in_edit_mode_and_rejects_invalid() {
        let mut scene = voxy_scene::SceneGraph::new(2);
        let trigger = scene
            .spawn(
                None,
                voxy_scene::Transform {
                    translation: glam::Vec3::new(0.0, 0.0, 2.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                trigger,
                voxy_gameplay::TriggerDecal3D {
                    decal: voxy_gameplay::Decal3D {
                        size: [2.0, 4.0],
                        color: [1.0, 0.0, 0.0, 1.0],
                        lifetime: Some(2.0),
                        fade: true,
                    },
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        let mesh = build_mesh(&scene, None, None).unwrap().unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        let xs: Vec<f32> = mesh.vertices().iter().map(|v| v.position[0]).collect();
        let ys: Vec<f32> = mesh.vertices().iter().map(|v| v.position[1]).collect();
        assert!(
            (xs.iter().copied().fold(f32::MIN, f32::max)
                - xs.iter().copied().fold(f32::MAX, f32::min)
                - 2.0)
                .abs()
                < 1e-4
        );
        assert!(
            (ys.iter().copied().fold(f32::MIN, f32::max)
                - ys.iter().copied().fold(f32::MAX, f32::min)
                - 4.0)
                .abs()
                < 1e-4
        );
        assert_eq!(mesh.vertices()[0].color, [1.0, 0.0, 0.0, 1.0]);
        let decals = voxy_gameplay::SceneDecals::build(&scene).unwrap();
        assert!(build_mesh(&scene, Some(&decals), None).unwrap().is_none());
        scene
            .insert_component(
                trigger,
                voxy_gameplay::TriggerDecal3D {
                    decal: voxy_gameplay::Decal3D {
                        size: [0.0, 1.0],
                        color: [1.0; 4],
                        lifetime: None,
                        fade: true,
                    },
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        for decals in [None, Some(&decals)] {
            assert_eq!(
                build_mesh(&scene, decals, None).unwrap_err().to_string(),
                "invalid game.trigger-decal-3d.v1 descriptor"
            );
        }
    }

    #[test]
    fn descriptor_validation_rejects_out_of_range_decal_values() {
        for (size, color, lifetime) in [
            ([0.0, 1.0], [1.0; 4], None),
            ([1.0, 1.0], [1.5, 1.0, 1.0, 1.0], None),
            ([1.0, 1.0], [1.0; 4], Some(0.001)),
            ([1.0, 1.0], [1.0; 4], Some(601.0)),
        ] {
            let mut scene = voxy_scene::SceneGraph::new(1);
            let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::Decal3D {
                        size,
                        color,
                        lifetime,
                        fade: true,
                    },
                )
                .unwrap();
            assert_eq!(
                build_mesh(&scene, None, None).unwrap_err().to_string(),
                "invalid game.decal-3d.v1 descriptor"
            );
            assert_eq!(
                validate_scene(&scene).unwrap_err().to_string(),
                "invalid game.decal-3d.v1 descriptor"
            );
        }
        let valid = voxy_scene::SceneDocument::from_json(
            r#"{"version":1,"objects":[{"id":"d","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true}}}]}"#,
        )
        .unwrap();
        assert!(validate_document(&valid).is_ok());
        for (json, expected) in [
            (
                r#"{"version":1,"objects":[{"id":"d","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[0,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true}}}]}"#,
                "invalid game.decal-3d.v1 descriptor",
            ),
            (
                r#"{"version":1,"objects":[{"id":"d","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.trigger-decal-3d.v1":{"decal":{"size":[1,1],"color":[1,1.5,1,1],"lifetime":5.0,"fade":true},"despawn_on_exit":true}}}]}"#,
                "invalid game.trigger-decal-3d.v1 descriptor",
            ),
        ] {
            let invalid = voxy_scene::SceneDocument::from_json(json).unwrap();
            assert_eq!(
                validate_document(&invalid).unwrap_err().to_string(),
                expected
            );
        }
    }

    #[test]
    fn authored_decal_mesh_reflects_inspector_edits() {
        use crate::project_prefab_tests::Temp;
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("decal-mesh"), "Decal mesh").unwrap();
        let mut app = crate::App::from_project(&project).unwrap();
        app.panel_action(crate::panels::Action::AddDecal).unwrap();
        let before = app.authoring_document().unwrap();
        let fields = crate::component_fields::fields(&before.objects[0]).unwrap();
        let at = |path: &str| {
            fields
                .iter()
                .position(|field| field.schema == "game.decal-3d.v1" && field.path == path)
                .unwrap()
        };
        app.edit_component_field(at("/size/0"), "2.5").unwrap();
        app.edit_component_field(at("/size/1"), "0.5").unwrap();
        app.edit_component_field(at("/color/0"), "0.25").unwrap();
        app.edit_component_field(at("/color/3"), "0.5").unwrap();
        let mesh = build_mesh(&app.scene, None, Some(glam::Vec3::new(0.0, 0.0, 10.0)))
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        let xs: Vec<f32> = mesh.vertices().iter().map(|v| v.position[0]).collect();
        let ys: Vec<f32> = mesh.vertices().iter().map(|v| v.position[1]).collect();
        assert!(
            (xs.iter().copied().fold(f32::MIN, f32::max)
                - xs.iter().copied().fold(f32::MAX, f32::min)
                - 2.5)
                .abs()
                < 1e-4
        );
        assert!(
            (ys.iter().copied().fold(f32::MIN, f32::max)
                - ys.iter().copied().fold(f32::MAX, f32::min)
                - 0.5)
                .abs()
                < 1e-4
        );
        assert_eq!(mesh.vertices()[0].color, [0.25, 1.0, 1.0, 0.5]);
        app.stop_workers().unwrap();
    }
}
