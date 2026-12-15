//! Translating box against triangle via the 13 separating axes. For a
//! vertical capsule, expand the triangle by its medial segment and cast
//! the spherical end against the faces, edges and vertices of that prism.
use super::rounded::{Gap, Hit, Shape, sphere_roots};
use crate::{
    math::{add, cross, dot, norm, scale, sub},
    triangle_3d::{StaticTriangle3D, closest_point_segment_triangle, in_face},
};

type V = [f64; 3];

fn unit(v: V) -> Option<V> {
    let length = norm(v);
    (length > 0.).then(|| scale(v, length.recip()))
}

impl Shape {
    pub(super) fn triangle_gap(self, p: V, v: V, tri: &StaticTriangle3D) -> Gap {
        if self.radius > 0. {
            let h = [0., self.half[1], 0.];
            let (a, b) = if self.half[1] == 0. {
                (p, tri.closest_point(p))
            } else {
                closest_point_segment_triangle(sub(p, h), add(p, h), tri)
            };
            let delta = sub(a, b);
            let d = norm(delta);
            if d > 0. {
                return Gap {
                    distance: d - self.radius,
                    normal: scale(delta, d.recip()),
                };
            }
        }
        // Also handles a capsule whose centre line already crosses the face.
        self.sat(p, v, tri).0
    }

    fn sat(self, p: V, v: V, tri: &StaticTriangle3D) -> (Gap, Option<Hit>) {
        let edges = [sub(tri.b, tri.a), sub(tri.c, tri.a), sub(tri.c, tri.b)];
        let axes = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let directions = axes
            .into_iter()
            .chain(unit(cross(edges[0], edges[1])))
            .chain(
                axes.into_iter()
                    .flat_map(|a| edges.into_iter().filter_map(move |e| unit(cross(a, e)))),
            );
        let relative = sub(p, tri.a);
        let mut first = Hit {
            time: f64::NEG_INFINITY,
            normal: [0.; 3],
        };
        let mut last = f64::INFINITY;
        let mut gap = Gap {
            distance: f64::NEG_INFINITY,
            normal: [0.; 3],
        };
        for axis in directions {
            let b = dot(edges[0], axis);
            let c = dot(edges[1], axis);
            let d = dot(relative, axis);
            let r = dot(self.half, axis.map(f64::abs)) + self.radius;
            let l = b.min(c).min(0.) - d - r;
            let h = d - b.max(c).max(0.) - r;
            for (distance, normal) in [(l, scale(axis, -1.)), (h, axis)] {
                if distance > gap.distance
                    || (distance == gap.distance && dot(v, normal) > dot(v, gap.normal))
                {
                    gap = Gap { distance, normal };
                }
                let speed = dot(v, normal);
                if speed < 0. {
                    let time = -distance / speed;
                    if time > first.time {
                        first = Hit { time, normal };
                    }
                } else if speed > 0. {
                    last = last.min(-distance / speed);
                } else if distance >= 0. {
                    last = f64::NEG_INFINITY;
                }
            }
        }
        (gap, (first.time > 0. && first.time < last).then_some(first))
    }

    pub(super) fn cast_triangle(self, p: V, v: V, max: f64, tri: &StaticTriangle3D) -> Option<Hit> {
        if self.radius == 0. {
            return self.sat(p, v, tri).1.filter(|h| h.time <= max);
        }
        let mut sweep = Sweep {
            p,
            v,
            max,
            radius: self.radius,
            best: None,
        };
        let points = [tri.a, tri.b, tri.c];
        let h = [0., self.half[1], 0.];
        let top = points.map(|q| add(q, h));
        sweep.layer(top);
        if h[1] > 0. {
            let bottom = points.map(|q| sub(q, h));
            sweep.layer(bottom);
            for i in 0..3 {
                let j = (i + 1) % 3;
                sweep.face(top[i], bottom[i], top[j]);
                sweep.face(top[j], bottom[i], bottom[j]);
                sweep.edge(bottom[i], top[i]);
            }
        }
        sweep.best
    }
}

struct Sweep {
    p: V,
    v: V,
    max: f64,
    radius: f64,
    best: Option<Hit>,
}

impl Sweep {
    fn consider(&mut self, hit: Hit) {
        if hit.time > 0.
            && hit.time <= self.max
            && dot(self.v, hit.normal) < 0.
            && self.best.is_none_or(|b| hit.time < b.time)
        {
            self.best = Some(hit);
        }
    }

    fn layer(&mut self, vertices: [V; 3]) {
        self.face(vertices[0], vertices[1], vertices[2]);
        for i in 0..3 {
            let corner = vertices[i];
            self.edge(corner, vertices[(i + 1) % 3]);
            if let Some([entry, _]) = sphere_roots(sub(self.p, corner), self.v, self.radius) {
                self.consider(entry);
            }
        }
    }

    fn face(&mut self, a: V, b: V, c: V) {
        let Some(axis) = unit(cross(sub(b, a), sub(c, a))) else {
            return;
        };
        let speed = dot(self.v, axis);
        if speed == 0. {
            return;
        }
        let normal = scale(axis, -speed.signum());
        let time = (dot(sub(self.p, a), normal) - self.radius) / speed.abs();
        if time > 0. && time <= self.max && in_face(add(self.p, scale(self.v, time)), a, b, c, axis)
        {
            self.consider(Hit { time, normal });
        }
    }

    fn edge(&mut self, a: V, b: V) {
        let edge = sub(b, a);
        let len = norm(edge);
        if len == 0. {
            return;
        }
        let axis = scale(edge, len.recip());
        let perpendicular = |x| sub(x, scale(axis, dot(x, axis)));
        let p = sub(self.p, a);
        if let Some([entry, _]) = sphere_roots(perpendicular(p), perpendicular(self.v), self.radius)
        {
            let along = dot(add(p, scale(self.v, entry.time)), axis);
            if (0.0..=len).contains(&along) {
                self.consider(entry);
            }
        }
    }
}
