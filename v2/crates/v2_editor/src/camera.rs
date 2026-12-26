use v2_math::{DVec3, Quat, Ray, Vec2, Vec3};
use v2_render::RenderCamera;

/// Orbit/fly camera owned exclusively by the editor overlay (never stored in game scenes).
#[derive(Clone, Copy, Debug)]
pub struct EditorCamera {
    pub target: DVec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
}

impl Default for EditorCamera {
    fn default() -> Self {
        Self {
            target: DVec3::new(0.0, 6.2, -2.5),
            distance: 24.5,
            yaw: 0.42,
            pitch: -0.42,
            fov_deg: 55.0,
        }
    }
}

impl EditorCamera {
    pub fn orbit(&mut self, delta: Vec2) {
        self.yaw -= delta.x * 0.006;
        self.pitch = (self.pitch - delta.y * 0.006).clamp(-1.45, 0.25);
    }

    pub fn zoom(&mut self, scroll: f32) {
        self.distance = (self.distance * (1.0 - scroll * 0.1).clamp(0.5, 1.5)).clamp(4.0, 90.0);
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_euler_yxz(self.yaw, self.pitch, 0.0)
    }

    pub fn position(&self) -> DVec3 {
        let back = self.rotation().rotate_vec3(Vec3::Z);
        self.target + (back * self.distance).as_dvec3()
    }

    pub fn to_render_camera(&self) -> RenderCamera {
        RenderCamera {
            position: self.position(),
            rotation: self.rotation(),
            fov_deg: self.fov_deg,
            near: 0.1,
            far: 450.0,
        }
    }

    /// Viewport-local pixel of a world point, or `None` when it is behind the camera.
    pub fn project(&self, p: DVec3, viewport_size: Vec2) -> Option<Vec2> {
        let to = (p - self.position()).as_vec3();
        let v = self.rotation().conjugate().rotate_vec3(to);
        if v.z > -0.05 {
            return None;
        }
        let half = viewport_size * 0.5;
        let scale = half.y / (self.fov_deg.to_radians() * 0.5).tan() / -v.z;
        Some(Vec2::new(half.x + v.x * scale, half.y - v.y * scale))
    }

    /// Generates a world-space pick ray from viewport-local pixel coordinates.
    pub fn screen_ray(&self, local_pos: Vec2, viewport_size: Vec2) -> Ray {
        let w = viewport_size.x.max(1.0);
        let h = viewport_size.y.max(1.0);
        let ndc_x = (local_pos.x / w) * 2.0 - 1.0;
        let ndc_y = 1.0 - (local_pos.y / h) * 2.0;
        let tan_half_fov = (self.fov_deg.to_radians() * 0.5).tan();
        let aspect = w / h;
        let dir_view = Vec3::new(ndc_x * aspect * tan_half_fov, ndc_y * tan_half_fov, -1.0);
        let dir_world = self.rotation().rotate_vec3(dir_view).normalize_or_zero();
        Ray::new(self.position(), dir_world)
    }
}
