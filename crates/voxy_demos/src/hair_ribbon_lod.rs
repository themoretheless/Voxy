//! Nested samples of one groom. The physical guides, the follicle seeds,
//! the twist of the braid and the optical density volume never change LOD.
use super::*;
use voxy_render::{LodPolicy, SceneBounds, SceneMesh};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RibbonDetail {
    #[default]
    Full,
    Portrait,
    Figure,
    Distant,
    Tiny,
}

impl RibbonDetail {
    const LEVELS: [Self; 5] = [
        Self::Full,
        Self::Portrait,
        Self::Figure,
        Self::Distant,
        Self::Tiny,
    ];
    const EDGES: [f32; 4] = [152., 84., 46., 24.];

    // Apply hysteresis to each crossed edge, including jumps of multiple
    // levels after a camera cut. No timer or consecutive-frame dependency.
    pub(crate) fn in_view(self, roots: SceneBounds, mvp: Mat4, size: [u32; 2]) -> Option<Self> {
        roots
            .project(mvp, size)
            .map(|r| LodPolicy::automatic().map_or(Self::Full, |p| self.select(r.diameter_px(), p)))
    }

    fn select(self, pixels: f32, policy: LodPolicy) -> Self {
        if !pixels.is_finite() || pixels <= 0. {
            return Self::Full;
        }
        let pixels = pixels / (policy.target_pixels as f32).clamp(0.25, 2.);
        let mut level = self as usize;
        let margin = policy.hysteresis as f32;
        while level > 0 && pixels > Self::EDGES[level - 1] * (1. + margin) {
            level -= 1;
        }
        while level < Self::EDGES.len() && pixels < Self::EDGES[level] * (1. - margin) {
            level += 1;
        }
        Self::LEVELS[level]
    }

    pub(super) fn strips(self) -> usize {
        STRIPS >> self as usize
    }

    pub(crate) fn relative_width(self, resident: Self) -> f32 {
        debug_assert!(self >= resident);
        (resident.strips() / self.strips()) as f32
    }

    pub(super) fn slot(self, guide: usize, strip: usize) -> usize {
        // Rotate the subset across guides. An even stride on every guide
        // would systematically miss some pigment and clump families.
        let step = STRIPS / self.strips();
        strip * step + guide % step
    }

    pub(super) fn follower(self, guide: usize, strip: usize) -> usize {
        let sample = self.slot(guide, strip);
        (sample * FOLLOWERS / STRIPS + guide) % FOLLOWERS
    }

    // At a distance the original knots suffice. Always emit both ends and
    // use the full curve for derivatives, so that lighting stays continuous.
    pub(super) fn stride(self) -> usize {
        if matches!(self, Self::Full | Self::Portrait) {
            1
        } else {
            2
        }
    }

    pub(super) fn span(self, rod: &Guide<'_>) -> usize {
        let steps = (rod.solved.positions().len() - 1) * 2;
        (steps / self.stride() + 1) * 2
    }

    pub(super) fn root_sampling(self) -> (usize, f32) {
        let step = (self.strips() / 8).max(1);
        (step, 8. / (self.strips() / step) as f32)
    }
}

impl FemaleHair {
    pub(crate) fn detail_for_view(
        &self,
        mvp: Mat4,
        size: [u32; 2],
        previous: RibbonDetail,
    ) -> Option<RibbonDetail> {
        // Long plaits and swinging tips must not change the sampling rate of
        // the entire groom. Use the projected extent of its moving scalp.
        // A clipped scalp may still have large visible locks, so fail open.
        previous.in_view(self.scalp_bounds(), mvp, size)
    }
    pub(crate) fn scalp_bounds(&self) -> SceneBounds {
        SceneBounds::from_positions(
            self.system
                .rods()
                .iter()
                .map(|rod| Vec3::from_array(rod.positions()[0].map(|x| x as f32))),
        )
    }
}

// The vertex shader displaces a centreline along a unit vector, with the
// projected footprint capped at 21 radii. Include this expansion on all axes.
// Use the rendered trajectories, never the rest pose or the scalp box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RibbonBounds {
    centres: SceneBounds,
    expansion: f32,
}

impl RibbonBounds {
    pub(crate) fn from_stations(samples: &[voxy_render::SceneRibbonSample]) -> Self {
        let mut radius = 0_f32;
        let centres = SceneBounds::from_positions(samples.iter().map(|s| {
            radius = radius.max(s.profile[0].abs());
            Vec3::from_array(s.centre.position)
        }));
        Self {
            centres,
            expansion: 21.01 * radius,
        }
    }

    pub(crate) fn visible(self, mvp: Mat4, size: [u32; 2], width: f32) -> bool {
        let pad = Vec3::splat(self.expansion * width);
        SceneBounds {
            min: self.centres.min - pad,
            max: self.centres.max + pad,
        }
        .project(mvp, size)
        .is_some()
    }
}

pub(crate) fn ribbon_bounds(mesh: &SceneMesh) -> RibbonBounds {
    let centres = SceneBounds::from_mesh(mesh);
    let Some(coords) = mesh.explicit_material_coordinates() else {
        return RibbonBounds {
            centres,
            expansion: f32::INFINITY,
        };
    };
    let radius = coords.iter().fold(0.0_f32, |r, c| r.max(c[0].abs()));
    RibbonBounds {
        centres,
        expansion: 21.01 * radius,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follower_sets_are_unique_nested_and_keep_the_full_groom() {
        for i in 0..271 {
            let mut previous = (0..STRIPS)
                .map(|s| (s * FOLLOWERS / STRIPS + i) % FOLLOWERS)
                .collect::<Vec<_>>();
            for detail in RibbonDetail::LEVELS {
                let sample = (0..detail.strips())
                    .map(|s| detail.follower(i, s))
                    .collect::<Vec<_>>();
                assert!(sample.iter().all(|x| previous.contains(x)));
                for (j, x) in sample.iter().enumerate() {
                    assert!(!sample[..j].contains(x));
                }
                let (step, gain) = detail.root_sampling();
                assert!(
                    ((i % step..sample.len()).step_by(step).count() as f32 * gain - 8.).abs()
                        < 0.001
                );
                previous = sample;
            }
        }
    }

    #[test]
    fn jitter_preserves_the_previous_level_but_zoom_crosses_multiple_edges() {
        let policy = LodPolicy {
            target_pixels: 1.,
            hysteresis: 0.15,
        };
        for (i, &edge) in RibbonDetail::EDGES.iter().enumerate() {
            let [fine, coarse] = [RibbonDetail::LEVELS[i], RibbonDetail::LEVELS[i + 1]];
            assert_eq!(fine.select(edge * 0.92, policy), fine);
            assert_eq!(coarse.select(edge * 1.08, policy), coarse);
            assert_eq!(fine.select(edge * 0.80, policy), coarse);
            assert_eq!(coarse.select(edge * 1.20, policy), fine);
        }
        assert_eq!(RibbonDetail::Full.select(13., policy), RibbonDetail::Tiny);
        for px in [333., f32::INFINITY, f32::NAN, 0.] {
            assert_eq!(RibbonDetail::Tiny.select(px, policy), RibbonDetail::Full);
        }
    }
}
