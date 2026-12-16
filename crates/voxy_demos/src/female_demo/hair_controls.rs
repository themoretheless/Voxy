//! Hairstyle preset application, live reload polling and hair pose helpers.
use super::*;

impl FemaleDemo {
    /// Replaces the active hairstyle, rebuilding only the hair groom and solver
    /// state. Body, skin and presentation state are preserved. Equal parameters
    /// are a no-op.
    ///
    /// # Errors
    /// Rejects invalid parameters, collider/fitting failures and initial hair
    /// contact/admission failures; on error the previous groom remains active.
    pub fn set_hair_parameters(
        &mut self,
        parameters: crate::hair_parameters::HairParameters,
    ) -> Result<(), &'static str> {
        parameters.validate()?;
        if parameters == self.hair_parameters {
            return Ok(());
        }
        self.rebuild_hair(parameters)
    }
    pub(super) fn rebuild_hair(
        &mut self,
        parameters: crate::hair_parameters::HairParameters,
    ) -> Result<(), &'static str> {
        parameters.validate()?;
        let hair =
            crate::female_hair::FemaleHair::new_parameterized_with_groom_and_hair_parameters(
                &self.vertices[..self.body_vertices],
                &self.body_collision_indices,
                self.body_parameters,
                false,
                parameters.clone(),
            )?;
        // Publish only after the rebuilt groom and its solver initialization
        // have been accepted.
        self.hair = hair;
        self.hair_parameters = parameters;
        Ok(())
    }
    /// Applies a hairstyle parameter set at construction time.
    ///
    /// # Errors
    /// Rejects invalid parameters or an unbuildable groom.
    pub fn with_hair_parameters(
        mut self,
        parameters: crate::hair_parameters::HairParameters,
    ) -> Result<Self, DemoError> {
        self.set_hair_parameters(parameters)?;
        Ok(self)
    }
    /// Watches a hairstyle preset file; malformed or out-of-range JSON keeps the
    /// previous valid groom and unchanged content is not rebuilt.
    ///
    /// # Errors
    /// Rejects unreadable paths, malformed JSON and invalid controls.
    pub fn with_hair_parameter_file(
        mut self,
        path: impl Into<std::path::PathBuf>,
    ) -> Result<Self, DemoError> {
        let path = path.into();
        let parameters =
            crate::hair_parameters::HairParameters::from_json(&std::fs::read_to_string(&path)?)?;
        self.set_hair_parameters(parameters)?;
        self.hair_parameter_file = Some(path);
        Ok(self)
    }
    /// Number of active physical hair guides in the current groom.
    pub fn hair_guide_count(&self) -> usize {
        self.hair.gpu_surface_frames().len() / crate::hair_generator::GUIDE_NODES
    }
    /// Active hairstyle/material parameters of the current groom.
    pub fn hair_parameters(&self) -> &crate::hair_parameters::HairParameters {
        self.hair.hair_parameters()
    }
    /// Shader-facing hair material profile of the current groom.
    pub fn hair_surface_material(&self) -> crate::hair_parameters::HairSurfaceMaterial {
        self.hair.hair_surface_material()
    }
    #[allow(
        dead_code,
        reason = "retained hair-only stepping helper; main loop advances via hair_physics_head_matrix"
    )]
    pub(super) fn advance_hair(
        &mut self,
        h: f64,
        time: f64,
        head: glam::Mat4,
    ) -> Result<(), &'static str> {
        if !self.simulate_hair {
            return Ok(());
        }
        let posed = self.hair_collider_pose(time);
        self.hair
            .advance(h, time, head, &posed[..self.body_vertices])
    }
    pub(super) fn hair_collider_pose(&self, time: f64) -> Vec<SceneVertex> {
        let mut posed = self.vertices.clone();
        if self.secondary_only {
            if !self.animation_only {
                self.rig.deform_jump(&mut posed, time);
            }
        } else {
            self.rig.deform(&mut posed, time as f32);
        }
        let bob = self.root_bob(time);
        for v in &mut posed {
            v.position[1] += bob as f32;
        }
        self.body_parameters.apply(&mut posed);
        posed
    }
    pub(super) fn hair_head_matrix(&self, time: f64) -> glam::Mat4 {
        if let Some(stance) = &self.physical_stance {
            return glam::Mat4::from_translation(stance.offset.as_vec3()) * stance.palette[3];
        }
        let bob = self.root_bob(time) as f32;
        let head = if self.secondary_only {
            if self.animation_only {
                glam::Mat4::IDENTITY
            } else {
                self.rig.jump_head_matrix(time)
            }
        } else {
            self.rig.head_matrix(time as f32)
        };
        glam::Mat4::from_translation(Vec3::new(0.0, bob, 0.0)) * head
    }
    // Conjugate the canonical head pose into the edited head's local affine
    // frame. Collider/root positions still come from the full nonlinear morph.
    pub(super) fn hair_physics_head_matrix(&self, time: f64) -> glam::Mat4 {
        if self.body_parameters == Default::default() {
            return self.hair_head_matrix(time);
        }
        let center = Vec3::new(0., 0.72, 0.06);
        let morph = |p: Vec3| Vec3::from_array(self.body_parameters.transform(p.to_array()));
        let mapped = morph(center);
        let x = (morph(center + Vec3::X * 0.01) - mapped) / 0.01;
        let y = (morph(center + Vec3::Y * 0.01) - mapped) / 0.01;
        let z = (morph(center + Vec3::Z * 0.01) - mapped) / 0.01;
        let translation = mapped - x * center.x - y * center.y - z * center.z;
        let frame = glam::Mat4::from_cols(
            x.extend(0.),
            y.extend(0.),
            z.extend(0.),
            translation.extend(1.),
        );
        frame * self.hair_head_matrix(time) * frame.inverse()
    }
    /// Polls the watched hairstyle preset; unchanged content or invalid edits keep the
    /// live groom, valid changes rebuild only the hair.
    pub(super) fn poll_hair_parameter_file(&mut self) {
        if let Some(path) = self.hair_parameter_file.clone()
            && let Ok(revision) = std::fs::metadata(&path).and_then(|m| m.modified())
            && self.hair_parameter_revision != Some(revision)
        {
            match std::fs::read_to_string(&path)
                .map_err(DemoError::from)
                .and_then(|text| crate::hair_parameters::HairParameters::from_json(&text))
            {
                Ok(parameters) => {
                    if parameters == self.hair_parameters {
                        // Unchanged content (for example a touched preset file):
                        // keep the live solver state without rebuilding the groom.
                    } else if let Err(error) = self.set_hair_parameters(parameters) {
                        eprintln!("Hair preset rebuild rejected: {error}");
                    } else {
                        eprintln!("Hair preset applied: {}", path.display());
                    }
                }
                Err(error) => eprintln!("Hair parameter reload rejected: {error}"),
            }
            self.hair_parameter_revision = Some(revision);
        }
    }
}
