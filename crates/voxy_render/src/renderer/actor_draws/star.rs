//! Bounded local surgery for the closed native sculpts. Keep a cyclic,
//! oriented list of neighbours. Only contract an actual edge if both rings
//! remain disks, with all surviving triangles facing their original side.
//! Unordered, open and high-valence stars stay in the source geometry.
use crate::SkinnedVertex;
use glam::Vec3;

const LIMIT: usize = 20;
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
pub(super) struct Star {
    ring: [u32; LIMIT],
    degree: u32,
}

impl Star {
    const EMPTY: Self = Self {
        ring: [0; LIMIT],
        degree: 0,
    };

    #[inline]
    pub(super) fn ring(&self) -> &[u32] {
        &self.ring[..self.degree as usize]
    }

    fn read(&mut self, mut head: u32, next: &[u32], faces: &[u32]) {
        let mut pairs = [[0, 0]; LIMIT];
        let mut n = 0;
        while head != NONE {
            if n == LIMIT {
                return;
            }
            let at = head as usize;
            let start = at - at % 3;
            pairs[n] = [faces[start + (at + 1) % 3], faces[start + (at + 2) % 3]];
            head = next[at];
            n += 1;
        }
        if n < 3 {
            return;
        }
        let mut value = pairs[0][0];
        for j in 0..n {
            if self.ring[..j].contains(&value) {
                return;
            }
            self.ring[j] = value;
            let Some(k) = pairs[j..n].iter().position(|ab| ab[0] == value) else {
                return;
            };
            pairs.swap(j, j + k);
            value = pairs[j][1];
        }
        if self.ring[0] == value {
            self.degree = n as u32;
        }
    }

    pub(super) fn build(count: usize, indices: &[u32]) -> Vec<Self> {
        let mut head = vec![NONE; count];
        let mut next = Vec::with_capacity(indices.len());
        for (j, &i) in indices.iter().enumerate() {
            next.push(std::mem::replace(&mut head[i as usize], j as u32));
        }
        let mut stars = vec![Self::EMPTY; count];
        for (i, star) in stars.iter_mut().enumerate() {
            star.read(head[i], &next, indices);
        }
        stars
    }
}

/// Return the insertion point on the receiving star. Check orientation and
/// the link condition (only the two incident opposite vertices are common).
pub(super) fn admissible(
    stars: &[Star],
    vertices: &[SkinnedVertex],
    src: u32,
    k: usize,
) -> Option<usize> {
    let fan = stars[src as usize].ring();
    let dst = fan[k];
    let other = stars[dst as usize].ring();
    if fan.len() + other.len() > LIMIT + 4 || (fan.len() == 3 && other.len() == 3) {
        return None;
    }
    let at = other.iter().position(|&v| v == src)?;
    let next = fan[(k + 1) % fan.len()];
    let prev = fan[(k + fan.len() - 1) % fan.len()];
    if stars[next as usize].degree <= 3 || stars[prev as usize].degree <= 3 {
        return None;
    }
    if other[(at + 1) % other.len()] != prev || other[(at + other.len() - 1) % other.len()] != next
    {
        return None;
    }
    let pos = |i: u32| Vec3::from_array(vertices[i as usize].position);
    let v = pos(src);
    let w = pos(dst);
    let mut a = pos(next);
    for j in 2..fan.len() {
        let id = fan[(k + j) % fan.len()];
        if id != prev && other.contains(&id) {
            return None;
        }
        let b = pos(id);
        let edge = b - a;
        let old = edge.cross(v - a);
        let new = edge.cross(w - a);
        // Reject flips and thin slivers. Nearly collinear samples occur at
        // snapped isosurface crossings and are safer left alone.
        let dot = old.dot(new);
        if !(dot > 0. && dot * dot > 0.22 * old.length_squared() * new.length_squared()) {
            return None;
        }
        a = b;
    }
    Some(at)
}

/// The source and target are manifold. Verify that each neighbouring star
/// is writable before mutation; a frozen boundary cannot move.
pub(super) fn writable(stars: &[Star], id: u32) -> bool {
    let ring = stars[id as usize].ring();
    !ring.is_empty()
        && ring
            .iter()
            .all(|&v| v != id && stars[v as usize].ring().contains(&id))
}

pub(super) fn contract(stars: &mut [Star], src: u32, k: usize, at: usize) {
    let removed = std::mem::replace(&mut stars[src as usize], Star::EMPTY);
    let fan = removed.ring();
    let dst = fan[k];
    for j in 1..fan.len() {
        let id = fan[(k + j) % fan.len()];
        let star = &mut stars[id as usize];
        let pos = star
            .ring()
            .iter()
            .position(|&v| v == src)
            .expect("validated link");
        if j == 1 || j + 1 == fan.len() {
            star.ring.copy_within(pos + 1..star.degree as usize, pos);
            star.degree -= 1;
        } else {
            star.ring[pos] = dst;
        }
    }
    // Replace the removed neighbour with the interior of its opposite arc.
    let star = &mut stars[dst as usize];
    let end = at + fan.len() - 3;
    star.ring.copy_within(at + 1..star.degree as usize, end);
    for j in at..end {
        star.ring[j] = fan[(k + 2 + j - at) % fan.len()];
    }
    star.degree = star.degree + fan.len() as u32 - 4;
}
