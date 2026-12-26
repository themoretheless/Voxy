use crate::{Color, Mat4, Vec2, Vec3, Vec4};

/// Safe, zero-`unsafe` binary buffer builder for GPU vertex and uniform uploads.
#[derive(Clone, Debug, Default)]
pub struct ByteBuf {
    data: Vec<u8>,
}

impl ByteBuf {
    #[inline]
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    #[inline]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            data: Vec::with_capacity(cap),
        }
    }

    #[inline]
    pub fn clear(&mut self) {
        self.data.clear();
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    #[inline]
    pub fn push_f32(&mut self, v: f32) {
        self.data.extend_from_slice(&v.to_ne_bytes());
    }

    #[inline]
    pub fn push_u32(&mut self, v: u32) {
        self.data.extend_from_slice(&v.to_ne_bytes());
    }

    #[inline]
    pub fn push_vec2(&mut self, v: Vec2) {
        self.push_f32(v.x);
        self.push_f32(v.y);
    }

    #[inline]
    pub fn push_vec3(&mut self, v: Vec3) {
        self.push_f32(v.x);
        self.push_f32(v.y);
        self.push_f32(v.z);
    }

    #[inline]
    pub fn push_vec4(&mut self, v: Vec4) {
        self.push_f32(v.x);
        self.push_f32(v.y);
        self.push_f32(v.z);
        self.push_f32(v.w);
    }

    #[inline]
    pub fn push_color(&mut self, c: Color) {
        self.push_f32(c.r);
        self.push_f32(c.g);
        self.push_f32(c.b);
        self.push_f32(c.a);
    }

    #[inline]
    pub fn push_f32_array<const N: usize>(&mut self, arr: [f32; N]) {
        for v in arr {
            self.push_f32(v);
        }
    }

    #[inline]
    pub fn push_mat4(&mut self, m: Mat4) {
        for v in m.to_cols_array() {
            self.push_f32(v);
        }
    }

    #[inline]
    pub fn pad_to(&mut self, align: usize) {
        if align > 1 {
            let rem = self.data.len() % align;
            if rem != 0 {
                self.data.resize(self.data.len() + (align - rem), 0);
            }
        }
    }
}
