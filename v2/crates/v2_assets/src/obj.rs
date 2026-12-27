//! Self-written Wavefront `.obj` mesh parser with fan triangulation and smoothing groups.

use crate::model::{MeshData, ModelData, check_counts};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use v2_math::Vec3;

/// What two corners have to share to get one normal.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shading {
    Given(usize),
    Flat(usize),
    Smooth(u32),
}

fn resolve_idx(raw: i32, len: usize) -> Result<usize, String> {
    let idx = if raw > 0 {
        raw - 1
    } else if raw < 0 {
        len as i32 + raw
    } else {
        return Err("OBJ indices cannot be 0".into());
    };
    if idx < 0 || (idx as usize) >= len {
        return Err(format!("OBJ index {raw} out of bounds for length {len}"));
    }
    Ok(idx as usize)
}

pub fn parse_obj(source: &str) -> Result<MeshData, String> {
    let mut raw_pos: Vec<[f32; 3]> = Vec::new();
    let mut raw_uv: Vec<[f32; 2]> = Vec::new();
    let mut raw_norm: Vec<[f32; 3]> = Vec::new();
    let mut out = MeshData::default();
    let mut cache: HashMap<(usize, Option<usize>, Shading), u32> = HashMap::new();
    // Every vertex adds to the normal of the first one with its position and shading.
    let mut firsts: HashMap<(usize, Shading), u32> = HashMap::new();
    let mut links: Vec<u32> = Vec::new();
    // Without a word about it everything is smooth.
    let mut group = Shading::Smooth(0);
    let mut has_groups = false;
    let mut faces = 0;

    for (line_no, raw_line) in source.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        let mut parts = line.split_whitespace();
        match parts.next().unwrap_or("") {
            "v" => raw_pos.push(numbers(&mut parts, line_no)?),
            "vt" => raw_uv.push(numbers(&mut parts, line_no)?),
            "vn" => {
                let n: [f32; 3] = numbers(&mut parts, line_no)?;
                raw_norm.push(Vec3::from(n).normalize_or_zero().to_array());
            }
            "s" => {
                has_groups = true;
                let word = parts.next().unwrap_or("").to_ascii_lowercase();
                group = match &word[..] {
                    "off" | "0" => Shading::Flat(0),
                    "on" => Shading::Smooth(1),
                    n => Shading::Smooth(n.parse().map_err(|_| {
                        format!("line {}: invalid smoothing group `{n}`", line_no + 1)
                    })?),
                };
            }
            "f" => {
                let mut corners = Vec::new();
                for tok in parts {
                    let mut segs = tok.split('/');
                    let mut index = |what: &str, len: usize| match segs.next() {
                        Some(s) if !s.is_empty() => {
                            let raw = s.parse().map_err(|_| {
                                format!("line {}: invalid {what} index `{tok}`", line_no + 1)
                            })?;
                            resolve_idx(raw, len).map(Some)
                        }
                        _ => Ok(None),
                    };
                    let pos = index("vertex", raw_pos.len())?;
                    let pos = pos.ok_or_else(|| {
                        format!("line {}: invalid vertex index `{tok}`", line_no + 1)
                    })?;
                    // Some programs count uvs that they do not write.
                    let uv = match raw_uv.len() {
                        0 => index("uv", usize::MAX >> 33).map(|_| None),
                        len => index("uv", len),
                    }?;
                    let shading = match (index("normal", raw_norm.len())?, group) {
                        (Some(n), _) => Shading::Given(n),
                        (None, Shading::Flat(_)) => Shading::Flat(faces),
                        (None, group) => group,
                    };
                    let id = match cache.entry((pos, uv, shading)) {
                        Entry::Occupied(known) => *known.get(),
                        Entry::Vacant(free) => {
                            let id = out.positions.len() as u32;
                            out.positions.push(raw_pos[pos]);
                            out.uvs.push(uv.map_or([0.0; 2], |uv| raw_uv[uv]));
                            out.normals.push(match shading {
                                Shading::Given(n) => raw_norm[n],
                                _ => [0.0; 3],
                            });
                            links.push(*firsts.entry((pos, shading)).or_insert(id));
                            *free.insert(id)
                        }
                    };
                    corners.push(id);
                }
                if corners.len() < 3 {
                    return Err(format!("line {}: face needs >= 3 vertices", line_no + 1));
                }
                faces += 1;
                // Fan-triangulate arbitrary convex n-gons.
                for pair in corners[1..].windows(2) {
                    out.indices.extend([corners[0], pair[0], pair[1]]);
                }
                check_counts(out.positions.len(), out.indices.len())?;
            }
            _ => {}
        }
    }
    if out.indices.is_empty() {
        return Err("OBJ contains no faces".into());
    }
    if raw_uv.is_empty() {
        out.uvs.clear();
    }
    let is_given = |shading: &Shading| matches!(shading, Shading::Given(_));
    if !cache.keys().all(|(.., shading)| is_given(shading)) {
        // Without groups points at one place are one, however often the file has them.
        let links = if has_groups { links } else { out.same_places() };
        let smooth = out.linked_normals(&links);
        for ((.., shading), &id) in &cache {
            if !is_given(shading) {
                out.normals[id as usize] = smooth[id as usize];
            }
        }
    }
    Ok(out)
}

/// The mesh of a file as a model of one part. Nobody knows which way such files wind their faces.
pub(crate) fn parse_obj_model(bytes: &[u8]) -> Result<ModelData, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("OBJ UTF-8 error: {e}"))?;
    Ok(ModelData::from_mesh(parse_obj(text)?))
}

fn numbers<'a, const N: usize>(
    parts: &mut impl Iterator<Item = &'a str>,
    line_no: usize,
) -> Result<[f32; N], String> {
    let mut out = [0.0; N];
    for value in &mut out {
        let word = parts
            .next()
            .ok_or_else(|| format!("line {}: missing float", line_no + 1))?;
        *value = word
            .parse()
            .ok()
            .filter(|v: &f32| v.is_finite())
            .ok_or_else(|| format!("line {}: invalid float", line_no + 1))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two halves of a ridge along z, whose sides look up and to the left or the right.
    const RIDGE: &str = "\
        v -1 0 0\nv 0 1 0\nv 0 1 1\nv -1 0 1\nv 1 0 0\nv 1 0 1\n\
        vt 0 0\nvt 1 0\nvt 0.5 0.25\n";

    fn ridge(faces: &str) -> MeshData {
        parse_obj(&format!("{RIDGE}{faces}")).unwrap()
    }

    /// All normals at one end of the top of the ridge.
    fn top(mesh: &MeshData) -> Vec<[f32; 3]> {
        let corners = mesh.positions.iter().zip(&mesh.normals);
        let is_top = |p: &[f32; 3]| *p == [0.0, 1.0, 0.0];
        let mut top: Vec<_> = corners.filter(|(p, _)| is_top(p)).map(|c| *c.1).collect();
        top.dedup();
        top
    }

    #[test]
    fn obj_reads_uvs_and_keeps_seams() {
        let mesh = ridge("f 1/1 4/1 3/2 2/2\nf 2/3 3/2 6/1 5/1\n");
        // The two ends of the ridge: one has the same uv on both sides, the other has not.
        assert_eq!(mesh.positions.len(), 7);
        assert_eq!(mesh.uvs.len(), 7);
        assert_eq!(mesh.uvs[2], [1.0, 0.0]);
        assert_eq!(mesh.uvs[4], [0.5, 0.25]);
        // A seam in the picture is no edge in the shape.
        assert_eq!(top(&mesh).len(), 1);
        assert!(ridge("f 1 4 3 2\n").uvs.iter().all(|uv| *uv == [0.0; 2]));
        assert!(
            parse_obj("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n")
                .unwrap()
                .uvs
                .is_empty()
        );
    }

    #[test]
    fn obj_smoothing_groups() {
        let (left, right) = ("f 1 4 3 2\n", "f 2 3 6 5\n");
        let slope = 0.5f32.sqrt();
        let sides = [[-slope, slope, 0.0], [slope, slope, 0.0]];
        let is_smooth = |faces: &str| {
            let top = top(&ridge(faces));
            let near =
                |a: &[f32; 3], b: &[f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
            if top.len() == 1 {
                // One triangle of the left side meets two of the right one.
                assert!(
                    near(&top[0], &[0.1f32.sqrt(), 0.9f32.sqrt(), 0.0]),
                    "{top:?}"
                );
                return true;
            }
            assert!(top.iter().zip(&sides).all(|(a, b)| near(a, b)), "{top:?}");
            false
        };
        assert!(is_smooth(&format!("{left}{right}")));
        assert!(is_smooth(&format!("s on\n{left}s 1\n{right}")));
        assert!(!is_smooth(&format!("s 1\n{left}s 2\n{right}")));
        assert!(!is_smooth(&format!("s off\n{left}{right}")));
        assert!(!is_smooth(&format!("s 0\n{left}{right}")));
        // A normal that is given wins over the group.
        let mesh = ridge(&format!("vn 0 0 2\ns 1\n{left}f 2//1 3//1 6//1 5//1\n"));
        assert_eq!(top(&mesh).len(), 2);
        assert_eq!(top(&mesh)[1], [0.0, 0.0, 1.0]);
        assert!(parse_obj("s maybe\n").is_err());
        assert!(parse_obj("v 0 nan 0\n").is_err());
    }

    #[test]
    fn obj_without_groups_is_smooth_where_points_are_there_twice() {
        let points = "v -1 0 0\nv 0 1 0\nv 0 1 1\nv 1 0 0\nv -0 1 0\nv 0 1 1\n";
        let faces = "f 1 3 2\nf 4 5 6\n";
        let at_top = |text: String| {
            let mesh = parse_obj(&text).unwrap();
            [mesh.normals[2], mesh.normals[4]]
        };
        let up = [0.0, 1.0, 0.0];
        assert_eq!(at_top(format!("{points}{faces}")), [up; 2]);
        // Whoever speaks of groups means the numbers of the points.
        let apart = at_top(format!("{points}s 1\n{faces}"));
        assert!(apart[0][0] < -0.7 && apart[1][0] > 0.7, "{apart:?}");
        // A normal that is given stays.
        let faces = "vn 0 0 1\nf 1 3 2//1\nf 4 5 6\n";
        assert_eq!(at_top(format!("{points}{faces}")), [[0.0, 0.0, 1.0], up]);
    }

    #[test]
    fn obj_refuses_broken_faces() {
        let points = "v 0 0 0\nv 1 0 0\nv 0 1 0\n";
        for (face, why) in [
            ("f 1 2 4", "out of"),
            ("f -4 1 2", "out of"),
            ("f 0 1 2", ""),
            ("f 1 2", ">= 3"),
            ("", "no faces"),
        ] {
            let error = parse_obj(&format!("{points}{face}\n")).unwrap_err();
            assert!(error.contains(why), "{face}: {error}");
        }
    }
}
