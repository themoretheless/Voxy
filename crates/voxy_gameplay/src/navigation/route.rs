//! Authored world-space NPC route representation and validation.

use glam::DVec3;

use super::{PhysicsError, RouteCursor, planar_delta};

/// Authored world-space route for the ordinary character tick.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "NpcRouteWire")]
pub struct NpcRoute {
    pub(super) waypoints: Vec<[f64; 3]>,
    #[serde(skip)]
    pub(super) signature: [u8; 32],
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct NpcRouteWire {
    waypoints: Vec<[f64; 3]>,
}

impl TryFrom<NpcRouteWire> for NpcRoute {
    type Error = PhysicsError;

    fn try_from(value: NpcRouteWire) -> Result<Self, Self::Error> {
        Self::new(value.waypoints)
    }
}

pub(super) fn waypoint_signature(values: impl IntoIterator<Item = f64>) -> [u8; 32] {
    let mut hash = blake3::Hasher::new();
    for value in values {
        hash.update(&value.to_bits().to_le_bytes());
    }
    *hash.finalize().as_bytes()
}

impl NpcRoute {
    /// Maximum waypoint count of one validated route (also the dynamic route
    /// and navigation follower cursor bound).
    pub const MAX_WAYPOINTS: usize = 1024;
    pub(super) const ARRIVAL_TOLERANCE: f64 = 1e-5;

    /// # Errors
    /// Rejects empty, oversized or nonfinite routes and coordinates outside the solver bounds.
    pub fn new(waypoints: Vec<[f64; 3]>) -> Result<Self, PhysicsError> {
        if waypoints.is_empty() || waypoints.len() > Self::MAX_WAYPOINTS {
            return Err(PhysicsError::InvalidMotion);
        }
        if waypoints
            .iter()
            .flatten()
            .any(|value| !value.is_finite() || value.abs() > 1e6)
        {
            return Err(PhysicsError::InvalidMotion);
        }
        Ok(Self {
            signature: waypoint_signature(waypoints.iter().flat_map(|point| *point)),
            waypoints,
        })
    }

    /// The final world-space waypoint of this validated route.
    #[must_use]
    pub fn goal(&self) -> DVec3 {
        DVec3::from_array(*self.waypoints.last().expect("nonempty route"))
    }

    /// World-space waypoints of this validated route, including both endpoints.
    #[must_use]
    pub fn waypoints(&self) -> &[[f64; 3]] {
        &self.waypoints
    }

    pub(crate) fn completed(&self, cursor: RouteCursor) -> bool {
        cursor.signature == self.signature && cursor.next == self.waypoints.len()
    }

    pub(crate) fn advance(&self, cursor: &mut RouteCursor, position: DVec3) {
        while self.waypoints.get(cursor.next).is_some_and(|target| {
            planar_delta(DVec3::from_array(*target), position).length_squared()
                <= Self::ARRIVAL_TOLERANCE * Self::ARRIVAL_TOLERANCE
        }) {
            cursor.next += 1;
        }
    }

    pub(crate) fn steering(
        &self,
        previous: Option<RouteCursor>,
        position: DVec3,
        max_speed: f64,
        dt: f64,
    ) -> Result<(RouteCursor, [f64; 2]), PhysicsError> {
        let signature = self.signature;
        let mut cursor = previous
            .filter(|cursor| cursor.signature == signature)
            .unwrap_or(RouteCursor { signature, next: 0 });
        if cursor.next > self.waypoints.len() {
            return Err(PhysicsError::InvalidMotion);
        }
        self.advance(&mut cursor, position);
        let speed = self
            .waypoints
            .get(cursor.next)
            .map_or(DVec3::ZERO, |target| {
                (planar_delta(DVec3::from_array(*target), position) / dt)
                    .clamp_length_max(max_speed)
            });
        Ok((cursor, [speed.x, speed.z]))
    }
}
