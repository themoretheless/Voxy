//! Current camera pass only. A plant is a receiver in the light pass
//! even when a closer wall covers its entire wind envelope.
use super::PlantBounds;
use crate::{SceneBounds, renderer::TerrainWalls};

pub(in crate::native_vegetation) struct SurfaceCover<'a> {
    walls: &'a TerrainWalls,
    // Keep separate allowances so that partially visible runs do not
    // consume the budget for larger groups farther down the stream.
    remaining: [usize; 2],
}

impl<'a> SurfaceCover<'a> {
    pub(in crate::native_vegetation) fn new(walls: &'a TerrainWalls) -> Self {
        Self {
            walls,
            remaining: [2048, 1024],
        }
    }

    pub(in crate::native_vegetation) fn active(&self) -> bool {
        self.remaining != [0, 0]
    }

    pub(super) fn hidden(&mut self, b: PlantBounds, group: bool) -> bool {
        let budget = &mut self.remaining[usize::from(group)];
        if *budget == 0 || b.transform_magnitude.max_element() > 8192. {
            return false;
        }
        *budget -= 1;
        // Include signed cancellation inside the model transform and
        // round outward before projecting with the terrain view matrix.
        let guard = (b.transform_magnitude + 1.) * (64. * f64::from(f32::EPSILON));
        let half = b.half_extent + guard;
        self.walls.hides_object(SceneBounds {
            min: (b.center - half).as_vec3(),
            max: (b.center + half).as_vec3(),
        })
    }
}
