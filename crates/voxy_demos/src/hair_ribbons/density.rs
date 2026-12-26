//! Volume density, optical depth and hair-to-skin contact light.
use super::*;

const CELL: f32 = 0.007;
const GRID: usize = 160;

// Quadratic line-density splats in groom space. Each guide deposits length,
// not node count, so subdividing a segment does not double its shadow.
#[derive(Debug)]
pub(crate) struct Density {
    size: [usize; 3],
    origin: Vec3,
    cells: Vec<f32>,
    pub(super) cell: f32,
}

impl Density {
    fn stencil(&self, p: Vec3) -> [(usize, f32); 8] {
        let [w, h, _] = self.size;
        let q = ((p - self.origin) / self.cell).clamp(
            Vec3::ZERO,
            Vec3::from_array(self.size.map(|n| (n - 2) as f32)),
        );
        let [x, y, z] = q.as_uvec3().to_array().map(|v| v as usize);
        let [a, b, c] = q.fract().to_array();
        let i = x + w * (y + h * z);
        std::array::from_fn(|k| {
            let index = i + (k & 1) + w * ((k >> 1) & 1) + w * h * (k >> 2);
            let w = if k & 1 == 0 { 1. - a } else { a };
            let w = w * if k & 2 == 0 { 1. - b } else { b };
            (index, w * if k & 4 == 0 { 1. - c } else { c })
        })
    }

    pub(super) fn new(curves: &[Vec<Vec3>]) -> Self {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &v in curves.iter().flatten() {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let cell = (0.0044f32).max((hi - lo).max_element() / (GRID - 10) as f32);
        // Follow the follicles, not the changing extreme point of a loose
        // curl. Growing the grid by one cell preserves the other samples.
        let anchor = curves.iter().map(|c| c[0]).sum::<Vec3>() / (curves.len() as f32);
        let origin = anchor + (((lo - anchor) / cell).floor() - Vec3::splat(4.)) * cell;
        let extent = ((hi - origin) / cell).ceil() + Vec3::splat(5.);
        let size = extent.to_array().map(|n| (n as usize).clamp(10, GRID));
        let mut grid = Self {
            size,
            origin,
            cell,
            cells: vec![0.; size.iter().product()],
        };
        for curve in curves {
            for pair in curve.windows(2) {
                let a = pair[0];
                let b = pair[1];
                let length = a.distance(b) / cell;
                let n = (1.4 * length).ceil().max(1.) as usize;
                for i in 0..n {
                    let p = a.lerp(b, (i as f32 + 0.5) / n as f32);
                    grid.deposit(p, length / n as f32);
                }
            }
        }
        grid
    }

    // Quadratic B-spline footprint of a finite bundle, partitioning
    // guide length over the nearest three nodes on each axis.
    fn deposit(&mut self, p: Vec3, mass: f32) {
        let q = (p - self.origin) / self.cell;
        if q.cmplt(Vec3::ONE).any()
            || q.cmpgt(Vec3::from_array(self.size.map(|n| (n - 2) as f32)))
                .any()
        {
            return;
        }
        let base = q.round();
        let [x, y, z] = base.as_uvec3().to_array().map(|k| k as usize);
        let [wx, wy, wz] = (q - base).to_array().map(|u| {
            [
                0.5 * (0.5 - u).powi(2),
                0.75 - u * u,
                0.5 * (0.5 + u).powi(2),
            ]
        });
        let [w, h, _] = self.size;
        let first = (x - 1) + w * ((y - 1) + h * (z - 1));
        for (k, c) in wz.into_iter().enumerate() {
            for (j, b) in wy.into_iter().enumerate() {
                let idx = first + w * (j + h * k);
                let weight = mass * b * c;
                for (value, a) in self.cells[idx..idx + 3].iter_mut().zip(wx) {
                    *value += weight * a;
                }
            }
        }
    }

    // A direction change at a part can leave two separated guide
    // centrelines above a dense field of interleaved roots. Trace a subset
    // of the actual emerged strands for the short-range skin illumination.
    pub(super) fn include_roots(
        &mut self,
        guides: &[Guide<'_>],
        samples: &Destination<'_>,
        pose: Mat4,
        detail: RibbonDetail,
    ) {
        let (count, gain) = detail.root_sampling();
        let local = pose.inverse();
        let mut base = 0;
        for (i, rod) in guides.iter().enumerate() {
            let span = detail.span(rod) / 2;
            for k in 0..count {
                let strip = detail.root_strip(i, k);
                let start = base + strip * span;
                let mut curve =
                    (start..start + span).map(|j| local.transform_point3(samples.centre(j)));
                let mut p = curve.next().unwrap();
                let mut distance = 0.;
                for q in curve {
                    let len = p.distance(q);
                    let n = (1.2 * len / self.cell).ceil().max(1.) as usize;
                    for k in 0..n {
                        let f = (k as f32 + 0.5) / n as f32;
                        let weight = 1. - ramp((distance + len * f) / 0.026);
                        self.deposit(
                            p.lerp(q, f),
                            len * weight * 0.77 * gain / (n as f32 * self.cell),
                        );
                    }
                    distance += len;
                    if distance > 0.026 {
                        break;
                    }
                    p = q;
                }
            }
            base += span * detail.strips();
        }
    }

    fn sample(&self, p: Vec3) -> f32 {
        self.stencil(p)
            .into_iter()
            .map(|(i, w)| self.cells[i] * w)
            .sum()
    }

    // Outward normal of the lock envelope from a central difference.
    // A low gradient has no reliable orientation in the core.
    pub(super) fn surface(&self, p: Vec3) -> Vec3 {
        let diff =
            |axis: Vec3| self.sample(p - axis * self.cell) - self.sample(p + axis * self.cell);
        let g = Vec3::new(diff(Vec3::X), diff(Vec3::Y), diff(Vec3::Z));
        g / (g.length_squared() + 1.35).sqrt()
    }

    // Short-range contact from the same moving, line-integrated volume
    // used by the fibres. Sample along the face normal, over the sky-facing
    // hemisphere and towards the key. Distance weights limit the footprint
    // to nearby locks. The rest of the face retains its normal lighting.
    fn contact_depth(&self, p: Vec3, normal: Vec3, key: Vec3) -> f32 {
        let sample = |dir: Vec3| {
            (0..5)
                .map(|i| {
                    let t = i as f32;
                    self.sample(p + dir * self.cell * (t + 0.35)) * (1. - 0.14 * t)
                })
                .sum::<f32>()
        };
        let hemi = (normal + key * 0.6).normalize_or_zero();
        (sample(normal) * 0.46 + sample(key) * 0.21 + sample(hemi) * 0.33)
            * (0.0044 / self.cell).powi(2)
    }

    /// Round-39 skin contact absorption in 7-bit units: the exponential
    /// contact curve capped at **20 of the 96-unit range** (hair_visibility
    /// floor ~0.84). Dense seam-root contacts previously drove absorption to
    /// ~94%, painting a near-black band on exposed parting scalp; hair/shadow
    /// geometry is unchanged. Zero at zero depth or strength, monotone, bounded.
    pub(super) fn contact_absorption(depth: f32, strength: f32) -> f32 {
        if strength <= 0.0 || depth <= 0.0 {
            return 0.0;
        }
        (96.0 * (1.0 - (-0.69 * strength * depth).exp()))
            .round()
            .clamp(0.0, 20.0)
    }

    pub(crate) fn shade_face(
        &self,
        body: SceneMesh,
        count: usize,
        pose: Mat4,
        strength: f32,
    ) -> Result<SceneMesh, SceneError> {
        let Some(stream) = body.explicit_material_coordinates() else {
            return Ok(body);
        };
        if strength <= 0. {
            return Ok(body);
        }
        let mut coordinates = stream.to_vec();
        let inverse = pose.inverse();
        let key = inverse
            .transform_vector3(Vec3::new(-0.4, 0.7, 0.6))
            .normalize_or_zero();
        let normals = body.authored_normals();
        let pad = Vec3::splat(5. * self.cell);
        let lo = self.origin - pad;
        let hi = self.origin + Vec3::from_array(self.size.map(|n| n as f32 * self.cell)) + pad;
        for (i, (v, q)) in body
            .vertices()
            .iter()
            .zip(&mut coordinates)
            .take(count)
            .enumerate()
        {
            let [u, t] = v.uv;
            let face = (0.025..=0.475).contains(&u) && (0.05..=0.95).contains(&t);
            let skin = v.uv == [0., 0.] || u >= 2.;
            if !(face || skin) || q[2].abs() >= 0.49 {
                continue;
            }
            let p = inverse.transform_point3(Vec3::from_array(v.position));
            if p.cmplt(lo).any() || p.cmpgt(hi).any() {
                continue;
            }
            let n = normals.map_or(key, |r| {
                inverse
                    .transform_vector3(Vec3::from_array(r[i]))
                    .normalize_or_zero()
            });
            let depth = self.contact_depth(p, n, key);
            // Both textured and procedural scalp vertices need contact.
            // The GPU light pass overwrites RGBA. Carry 7-bit absorption
            // in the whole metres of bind Z, then restore its local fraction
            // in the vertex shader before derivatives or interpolation.
            // Round-39: capped skin contact absorption (see
            // `contact_absorption`) so dense seam-root contact cannot paint an
            // opaque near-black band on exposed scalp/parting skin.
            let loss = Self::contact_absorption(depth, strength);
            if loss > 0. {
                q[2] -= loss + 2.;
            }
        }
        body.with_material_coordinates(coordinates)
    }

    pub(super) fn visibility(&self, p: Vec3, light: Vec3) -> f32 {
        // Include occlusion by neighbouring locks beyond the local shell.
        let depth = self.sample(p + light * self.cell) * 0.60
            + self.sample(p + light * (2. * self.cell)) * 0.35
            + self.sample(p + light * (3. * self.cell)) * 0.24
            + self.sample(p + light * (4. * self.cell)) * 0.13
            + self.sample(p + light * (5.7 * self.cell)) * 0.08;
        1.0 / (1.0 + 0.128 * depth * (CELL / self.cell).powi(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_absorption_is_bounded_capped_and_monotone() {
        // Round-39: dense seam contacts are capped at 20 units (~84% light
        // kept) instead of ~94% absorption; zero at zero, monotone, finite.
        assert_eq!(super::Density::contact_absorption(0.0, 1.0), 0.0);
        assert_eq!(super::Density::contact_absorption(1.0, 0.0), 0.0);
        let mut prev = 0.0f32;
        for step in 1..=200 {
            let depth = step as f32 * 0.05;
            let v = super::Density::contact_absorption(depth, 1.0);
            assert!(v.is_finite() && (0.0..=20.0).contains(&v), "absorption {v}");
            assert!(v >= prev - 1e-6, "absorption not monotone at {depth}");
            prev = v;
        }
        assert_eq!(super::Density::contact_absorption(100.0, 1.0), 20.0);
        assert_eq!(super::Density::contact_absorption(1.0, 2.0), 20.0);
        // Encoding: packed = loss + 2, hair_visibility = 1 - (loss)/128; the
        // cap keeps hair_visibility >= 1 - 20/128 = 0.84375.
        let hv = 1.0 - 20.0f32 / 128.0;
        assert!((hv - 0.84375).abs() < 1e-6);
    }

    #[test]
    fn density_conserves_weight_and_shadows_only_the_incident_side() {
        let mut volume = Density {
            origin: Vec3::ZERO,
            size: [GRID; 3],
            cell: CELL,
            cells: vec![0.; GRID * GRID * GRID],
        };
        let p = Vec3::new(10.2, 10.5, 10.8) * CELL;
        for (index, weight) in volume.stencil(p + Vec3::X * CELL) {
            volume.cells[index] += weight;
        }
        assert!((volume.cells.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert!(volume.visibility(p, Vec3::X) < volume.visibility(p, -Vec3::X));
        assert_eq!(volume.visibility(p, -Vec3::X), 1.);
        assert!(volume.surface(p).x < 0.);
        assert_eq!(volume.surface(p - 4. * CELL * Vec3::X), Vec3::ZERO);
    }
}
