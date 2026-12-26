//! Flat outlines that are pulled or turned into solids.

use crate::{Result, error, positive, snap};
use std::f64::consts::TAU;
use std::sync::Arc;

/// How far a flat side may be from the curve it stands for, in mm.
const DEVIATION: f64 = 0.01;

/// The number of flat sides for a circle, a multiple of four.
pub(crate) fn sides(radius: f64) -> usize {
    let step = 2.0 * (1.0 - DEVIATION / radius.max(DEVIATION)).acos();
    ((TAU / step / 4.0).ceil() as usize * 4).clamp(16, 256)
}

/// Closed outlines. An outline inside of another one is a hole.
#[derive(Clone, Debug)]
pub struct Profile {
    /// Shared, so that a profile with many holes can grow hole by hole.
    pub(crate) outlines: Vec<Arc<Outline>>,
    weight: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Outline {
    /// Counterclockwise corners.
    pub points: Vec<[f64; 2]>,
    /// A number for the side that starts at each corner. Sides of one curve
    /// have the same number.
    pub sides: Vec<u32>,
}

impl Profile {
    /// # Errors
    /// The radius must be positive.
    pub fn circle(radius: f64) -> Result<Self> {
        positive("a radius", radius)?;
        let count = sides(radius);
        Ok(Self::one(
            (0..count)
                .map(|i| {
                    let (sin, cos) = (TAU * i as f64 / count as f64).sin_cos();
                    [radius * cos, radius * sin]
                })
                .collect(),
            vec![0; count],
        ))
    }

    /// A rectangle around the origin with rounded corners.
    ///
    /// # Errors
    /// The sizes must be positive and the corners must fit.
    pub fn rectangle(width: f64, height: f64, radius: f64) -> Result<Self> {
        positive("the size along X", width)?;
        positive("the size along Y", height)?;
        if !(0.0..=width.min(height) / 2.0).contains(&radius) {
            return error(format!(
                "corners of {radius} mm do not fit in {width} x {height} mm"
            ));
        }
        let steps = if radius > 0.0 { sides(radius) / 4 } else { 0 };
        let (mut points, mut numbers) = (Vec::new(), Vec::new());
        for quarter in 0..4u32 {
            let right = quarter == 0 || quarter == 3;
            let center = [
                (width / 2.0 - radius) * if right { 1.0 } else { -1.0 },
                (height / 2.0 - radius) * if quarter < 2 { 1.0 } else { -1.0 },
            ];
            for step in 0..=steps {
                let turn = f64::from(quarter) + step as f64 / steps.max(1) as f64;
                let (sin, cos) = (TAU / 4.0 * turn).sin_cos();
                let point = [center[0] + radius * cos, center[1] + radius * sin];
                // With the largest radius, the straight sides vanish.
                let same =
                    |other: &[f64; 2]| (other[0] - point[0]).hypot(other[1] - point[1]) < 1e-9;
                if points.last().is_some_and(same) {
                    numbers.pop();
                    points.pop();
                }
                if step == steps && points.first().is_some_and(same) {
                    continue;
                }
                points.push(point);
                numbers.push(2 * quarter + u32::from(step == steps));
            }
        }
        Ok(Self::one(points, numbers))
    }

    /// # Errors
    /// An outline needs three corners and must enclose an area.
    pub fn polygon(mut points: Vec<[f64; 2]>) -> Result<Self> {
        if points.len() < 3 {
            return error("an outline needs at least 3 points");
        }
        let area: f64 = (0..points.len())
            .map(|i| {
                let ([ax, ay], [bx, by]) = (points[i], points[(i + 1) % points.len()]);
                ax * by - ay * bx
            })
            .sum();
        if !area.is_finite() || area == 0.0 {
            return error("an outline must enclose an area");
        }
        if area < 0.0 {
            points.reverse();
        }
        let numbers = (0..points.len() as u32).collect();
        Ok(Self::one(points, numbers))
    }

    fn one(points: Vec<[f64; 2]>, sides: Vec<u32>) -> Self {
        Self {
            weight: points.len(),
            outlines: vec![Arc::new(Outline { points, sides })],
        }
    }

    pub(crate) fn corners(&self) -> usize {
        self.outlines.iter().map(|o| o.points.len()).sum()
    }

    /// How much this step alone keeps in memory, in corners or outlines.
    #[must_use]
    pub fn weight(&self) -> usize {
        self.weight
    }

    /// Adds the outlines of `hole` as openings.
    #[must_use]
    pub fn with_hole(mut self, hole: Self) -> Self {
        self.outlines.extend(hole.outlines);
        self.weight = self.outlines.len();
        self
    }

    #[must_use]
    pub fn moved(mut self, by: [f64; 2]) -> Self {
        for outline in &mut self.outlines {
            for point in &mut Arc::make_mut(outline).points {
                *point = [point[0] + by[0], point[1] + by[1]];
            }
        }
        self.weight = self.corners();
        self
    }

    /// Triangles that fill the profile, by corner number.
    pub(crate) fn fill(&self) -> Result<Vec<[u32; 3]>> {
        let snapped = self
            .outlines
            .iter()
            .map(|outline| {
                let point = |p: &[f64; 2]| Ok([snap(p[0])?, snap(p[1])?]);
                outline.points.iter().map(point).collect()
            })
            .collect::<Result<Vec<Vec<_>>>>()?;
        crate::kernel::polygon(&snapped)
            .ok_or_else(|| crate::Error("the outlines of a profile touch or cross".into()))
    }

    /// For each outline, whether it runs around material and not around a hole.
    pub(crate) fn solid_sides(&self, fill: &[[u32; 3]]) -> Vec<bool> {
        let mut start = 0;
        self.outlines
            .iter()
            .map(|outline| {
                let next = start + 1;
                let forward = fill
                    .iter()
                    .any(|t| (0..3).any(|i| t[i] == start && t[(i + 1) % 3] == next));
                start += outline.points.len() as u32;
                forward
            })
            .collect()
    }
}
