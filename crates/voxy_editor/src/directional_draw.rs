//! A viewport can select another LOD or pose. Keep a separate depth map for
//! each active viewport and one shared directional projection per submission.
use crate::{DirectionalShadow, fog_draw::OpaqueCaster};
use std::sync::{Arc, mpsc};
use voxy_render::{SceneRenderer, ShadowMap, ShadowPass, ShadowSettings};

#[derive(Debug, Default)]
pub(super) struct DirectionalDraw {
    maps: Vec<Arc<ShadowMap>>,
    pending: Vec<Pending>,
}

#[derive(Debug)]
struct Pending {
    maps: Vec<Arc<ShadowMap>>,
    bytes: u64,
    completed: mpsc::Receiver<()>,
}

impl DirectionalDraw {
    pub fn active(&self) -> bool {
        !self.maps.is_empty() || !self.pending.is_empty()
    }

    pub fn allocation_bytes(&self) -> u64 {
        if !self.active() {
            return 0;
        }
        let mut seen = std::collections::HashSet::new();
        let mut bytes = if self.maps.is_empty() { 0 } else { 80 };
        for map in self
            .maps
            .iter()
            .chain(self.pending.iter().flat_map(|p| p.maps.iter()))
        {
            if seen.insert(Arc::as_ptr(map)) {
                bytes += u64::from(map.texture().width()) * u64::from(map.texture().height()) * 4;
            }
        }
        bytes + self.pending.iter().map(|p| p.bytes).sum::<u64>()
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        renderer: &mut SceneRenderer,
        shadow: Option<(DirectionalShadow, ShadowSettings)>,
        views: &[Vec<OpaqueCaster<'_>>],
        budget: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !self.pending.is_empty() {
            device.poll(wgpu::PollType::Poll)?;
            self.pending.retain(|p| p.completed.try_recv().is_err());
        }
        let material = voxy_render::LAMBERT_SCENE_SHADER;
        let Some((config, settings)) = shadow else {
            if !self.maps.is_empty() {
                pollster::block_on(renderer.set_lambert_shadows(material, None))?;
                self.maps.clear();
            }
            return Ok(());
        };
        config.validate()?;
        let size = config.resolution;
        if views.is_empty() || size > device.limits().max_texture_dimension_2d {
            return Err("invalid directional shadow view count or resolution".into());
        }
        // Reserve both the active projection and the snapshot charged
        // until submission completion. The first frame has no active one yet.
        let mut required = self
            .allocation_bytes()
            .saturating_add(if self.maps.is_empty() { 160 } else { 80 });
        for (index, casters) in views.iter().enumerate() {
            if self
                .maps
                .get(index)
                .is_none_or(|m| m.texture().width() != size)
            {
                required = required.saturating_add(u64::from(size) * u64::from(size) * 4);
            }
            required = required.saturating_add((casters.len() as u64).saturating_mul(64));
        }
        if required > budget {
            return Err("directional shadows exceed remaining geometry budget".into());
        }
        let mut maps: Vec<Arc<ShadowMap>> = Vec::with_capacity(views.len());
        for index in 0..views.len() {
            let map = match self.maps.get(index) {
                Some(previous) if previous.texture().width() == size => Arc::clone(previous),
                // Any retained map lends its compiled depth program.
                _ => Arc::new(match maps.first().or(self.maps.first()) {
                    Some(program) => program.with_size(size, size)?,
                    None => ShadowMap::new(device, size, size)?,
                }),
            };
            maps.push(map);
        }
        pollster::block_on(renderer.set_lambert_shadows(material, Some((&maps, settings))))?;
        self.maps = maps;
        Ok(())
    }

    pub fn passes<'a>(
        &'a self,
        views: &[Vec<OpaqueCaster<'a>>],
        projection: glam::Mat4,
    ) -> Result<Vec<ShadowPass<'a>>, voxy_render::SceneError> {
        self.maps
            .iter()
            .zip(views)
            .map(|(map, casters)| {
                let draws = casters
                    .iter()
                    .map(|c| map.prepare(c.geometry, projection * c.world))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(ShadowPass { map, draws })
            })
            .collect()
    }

    pub fn submitted(&mut self, queue: &wgpu::Queue, draws: usize) {
        if self.maps.is_empty() {
            return;
        }
        let (tx, completed) = mpsc::channel();
        self.pending.push(Pending {
            maps: self.maps.clone(),
            bytes: draws as u64 * 64 + 80,
            completed,
        });
        queue.on_submitted_work_done(move || {
            let _ = tx.send(());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a physical GPU"]
    fn two_directional_views_respect_pending_and_replacement_budgets() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut renderer = SceneRenderer::new_msaa4(&device, wgpu::TextureFormat::Rgba8Unorm);
        pollster::block_on(renderer.reload_shader(&device, voxy_render::LAMBERT_SCENE_SHADER))
            .unwrap();
        let mesh = renderer
            .upload_mesh(&device, &voxy_render::SceneMesh::quad([1.; 4]))
            .unwrap();
        let views = [
            vec![OpaqueCaster {
                geometry: &mesh,
                world: glam::Mat4::IDENTITY,
            }],
            vec![],
        ];
        let mut shadow = DirectionalDraw::default();
        let config = DirectionalShadow {
            resolution: 16,
            ..Default::default()
        };
        let settings = ShadowSettings {
            filter: voxy_render::ShadowFilter::Hard,
            light_from_world: glam::Mat4::IDENTITY,
            bias: 0.,
            enabled: true,
        };
        let limit = 2 * 16 * 16 * 4 + 2 * 80 + 64;
        let revision = renderer.shader_revision();
        let input = Some((config, settings));
        assert!(
            shadow
                .prepare(&device, &mut renderer, input, &views, limit - 1)
                .is_err()
        );
        assert_eq!(shadow.allocation_bytes(), 0);
        assert_eq!(renderer.shader_revision(), revision);
        shadow
            .prepare(&device, &mut renderer, input, &views, limit)
            .unwrap();
        let old = Arc::downgrade(&shadow.maps[0]);
        let mut encoder = device.create_command_encoder(&Default::default());
        let passes = shadow.passes(&views, settings.light_from_world).unwrap();
        assert_eq!(passes[0].draws.len(), 1);
        assert!(passes[1].draws.is_empty());
        assert_ne!(passes[0].map.view(), passes[1].map.view());
        for pass in passes {
            pass.map.encode(&mut encoder, &pass.draws).unwrap();
        }
        queue.submit([encoder.finish()]);
        shadow.submitted(&queue, 1);
        assert_eq!(shadow.allocation_bytes(), limit);
        let (tx, gate) = mpsc::channel();
        let real = std::mem::replace(&mut shadow.pending[0].completed, gate);
        let larger = Some((
            DirectionalShadow {
                resolution: 32,
                ..config
            },
            settings,
        ));
        let replacement = limit + 2 * 32 * 32 * 4 + 80 + 64;
        assert!(
            shadow
                .prepare(&device, &mut renderer, larger, &views, replacement - 1)
                .is_err()
        );
        assert!(Arc::ptr_eq(&old.upgrade().unwrap(), &shadow.maps[0]));
        let compiled = voxy_render::scene_pipelines_compiled();
        shadow
            .prepare(&device, &mut renderer, larger, &views, replacement)
            .unwrap();
        assert_eq!(voxy_render::scene_pipelines_compiled(), compiled);
        assert_eq!(renderer.shader_revision(), revision + 1);
        shadow
            .prepare(&device, &mut renderer, None, &views, 0)
            .unwrap();
        assert_eq!(renderer.shader_revision(), revision + 2);
        assert!(old.upgrade().is_some());
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(5)),
            })
            .unwrap();
        real.recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        tx.send(()).unwrap();
        shadow
            .prepare(&device, &mut renderer, None, &views, 0)
            .unwrap();
        assert_eq!(shadow.allocation_bytes(), 0);
        assert!(old.upgrade().is_none());
        assert!(pollster::block_on(scope.pop()).is_none());
    }
}
