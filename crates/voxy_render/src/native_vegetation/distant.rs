//! Immutable instances, separate from the near, destructible world. All
//! primitives of one species share the same transform storage. Publishing a
//! new horizon cannot evict or resize the player's editable instance rings.
use super::{
    ArchiveInstance, ComputeError, ComputeStorage, InstanceBounds, Mat4, NativeVegetation,
    PlantBounds, Vec3, buffer, vegetation_shadow_matrix,
};
use std::sync::Arc;

pub(super) struct Batch {
    pub(super) instances: Arc<ComputeStorage>,
    pub(super) bounds: InstanceBounds,
}

type Local = Option<(glam::DVec3, glam::DVec3)>;

/// Small, device-independent snapshot of the wind-expanded source envelopes.
/// A window worker can keep a copy without retaining the GPU scene.
#[derive(Default, Clone, Debug)]
pub struct PlantLayout(Arc<[Local]>);

/// Prevalidated, immutable transforms and spatial blocks for the next window.
#[derive(Default)]
pub struct PreparedPlantHorizon {
    layout: PlantLayout,
    groups: Vec<(Vec<ArchiveInstance>, Vec<InstanceBounds>)>,
}

impl std::fmt::Debug for PreparedPlantHorizon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedPlantHorizon")
            .field("instances", &self.instance_count())
            .finish_non_exhaustive()
    }
}

impl PreparedPlantHorizon {
    #[must_use]
    pub fn instance_count(&self) -> usize {
        self.groups.iter().map(|(values, _)| values.len()).sum()
    }
}

impl PlantLayout {
    /// Build the culling hierarchy in variant order on a terrain worker.
    ///
    /// # Errors
    /// Rejects mismatched variant counts, unaddressable or nonfinite transforms.
    pub fn prepare(
        &self,
        groups: Vec<Vec<ArchiveInstance>>,
        primitives: usize,
    ) -> Result<PreparedPlantHorizon, ComputeError> {
        if groups.is_empty() {
            return Ok(PreparedPlantHorizon::default());
        }
        if primitives == 0 || groups.len().checked_mul(primitives) != Some(self.0.len()) {
            return Err(ComputeError::Validation(
                "bad horizon vegetation groups".into(),
            ));
        }
        let mut prepared = Vec::with_capacity(groups.len());
        for (values, sources) in groups.into_iter().zip(self.0.chunks_exact(primitives)) {
            if values.len() > u32::MAX as usize
                || values.iter().any(|i| {
                    i.world
                        .iter()
                        .flatten()
                        .chain(i.normal.iter().flatten())
                        .any(|v| !v.is_finite())
                })
            {
                return Err(ComputeError::Validation("invalid distant transform".into()));
            }
            let bounds = sources
                .iter()
                .map(|&local| {
                    values
                        .iter()
                        .map(|v| PlantBounds::transformed(local, v))
                        .collect()
                })
                .collect();
            prepared.push((values, bounds));
        }
        Ok(PreparedPlantHorizon {
            layout: self.clone(),
            groups: prepared,
        })
    }
}

impl NativeVegetation {
    #[must_use]
    pub fn plant_layout(&self) -> PlantLayout {
        PlantLayout(self.meshes.iter().map(|mesh| mesh.local_bounds).collect())
    }

    /// Publish all variants together, without transforming individual crowns
    /// on the rendering thread. The mesh owner can change during streaming.
    ///
    /// # Errors
    /// Rejects stale source envelopes or failed buffer reservations before
    /// replacing a single active instance stream.
    pub fn set_plant_horizon(
        &mut self,
        device: &wgpu::Device,
        plan: PreparedPlantHorizon,
    ) -> Result<(), ComputeError> {
        if plan.groups.is_empty() {
            self.clear_distant();
            return Ok(());
        }
        if self
            .meshes
            .iter()
            .map(|m| m.local_bounds)
            .ne(plan.layout.0.iter().copied())
        {
            return Err(ComputeError::Validation(
                "stale horizon vegetation layout".into(),
            ));
        }
        let mut prepared = Vec::with_capacity(self.meshes.len());
        for (values, primitives) in plan.groups {
            if values.is_empty() {
                prepared.extend(primitives.into_iter().map(|_| None));
                continue;
            }
            let instances = Arc::new(buffer(
                device,
                "static horizon plants",
                bytemuck::cast_slice(&values),
                wgpu::BufferUsages::VERTEX,
            )?);
            prepared.extend(primitives.into_iter().map(|bounds| {
                Some(Batch {
                    instances: Arc::clone(&instances),
                    bounds,
                })
            }));
        }
        for (mesh, batch) in self.meshes.iter_mut().zip(prepared) {
            mesh.distant = batch;
        }
        Ok(())
    }

    pub(crate) fn clear_distant(&mut self) {
        for mesh in &mut self.meshes {
            mesh.distant = None;
        }
    }

    // Keep the original, stable shadow texel density for proximity and
    // first-person views. Expand in powers of two only on wide overviews.
    pub(super) fn light_for_view(&self, vp: Mat4) -> Mat4 {
        if vp.row(3) != glam::Vec4::W || self.meshes.iter().all(|m| m.distant.is_none()) {
            return self.shadow_vp;
        }
        let (lo, hi) = self.near_bounds;
        let center = (lo + hi) * 0.5;
        let span = (hi - lo).length().max(1.);
        let visible = 2.
            / vp.row(0)
                .truncate()
                .length()
                .min(vp.row(1).truncate().length());
        if !visible.is_finite() || visible <= 0.5 * span {
            return self.shadow_vp;
        }
        let scale = (visible * 2. / span).log2().ceil().exp2();
        let half = Vec3::splat(span * scale / (2. * 3_f32.sqrt()));
        vegetation_shadow_matrix((center - half, center + half)).unwrap_or(self.shadow_vp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    #[test]
    fn horizon_validates_before_upload_and_preserves_variant_domains() {
        let layout = PlantLayout(vec![Some((-DVec3::ONE, DVec3::ONE)); 6].into());
        let mut data = vec![vec![ArchiveInstance::new(Mat4::IDENTITY); 80], Vec::new()];
        assert!(layout.prepare(data.clone(), 0).is_err());
        assert!(layout.prepare(data.clone(), 2).is_err());
        let result = layout.prepare(data.clone(), 3).unwrap();
        assert_eq!(result.instance_count(), 80);
        for bounds in &result.groups[0].1 {
            assert_eq!(bounds.items.len(), 80);
        }
        for bounds in &result.groups[1].1 {
            assert!(bounds.items.is_empty());
        }
        data[0][43].normal[0][0] = f32::NAN;
        assert!(layout.prepare(data, 3).is_err());
    }
}
