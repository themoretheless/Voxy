//! Self-written Wavefront `.obj` mesh parser with fan triangulation and normal fallback.

use std::collections::HashMap;
use v2_math::Vec3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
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
    let mut raw_norm: Vec<[f32; 3]> = Vec::new();
    let mut out = MeshData::default();
    let mut cache: HashMap<(usize, Option<usize>), u32> = HashMap::new();

    for (line_no, raw_line) in source.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        match parts.next().unwrap_or("") {
            "v" => {
                let x = next_f32(&mut parts, line_no)?;
                let y = next_f32(&mut parts, line_no)?;
                let z = next_f32(&mut parts, line_no)?;
                raw_pos.push([x, y, z]);
            }
            "vn" => {
                let x = next_f32(&mut parts, line_no)?;
                let y = next_f32(&mut parts, line_no)?;
                let z = next_f32(&mut parts, line_no)?;
                let n = Vec3::new(x, y, z).normalize_or_zero();
                raw_norm.push(n.to_array());
            }
            "f" => {
                let mut corners: Vec<(usize, Option<usize>)> = Vec::new();
                for tok in parts {
                    let mut segs = tok.split('/');
                    let v_raw: i32 = segs
                        .next()
                        .ok_or_else(|| format!("line {}: empty face token", line_no + 1))?
                        .parse()
                        .map_err(|_| {
                            format!("line {}: invalid vertex index `{tok}`", line_no + 1)
                        })?;
                    let _vt = segs.next();
                    let vn_idx = match segs.next() {
                        Some(s) if !s.is_empty() => {
                            let n_raw: i32 = s.parse().map_err(|_| {
                                format!("line {}: invalid normal index `{tok}`", line_no + 1)
                            })?;
                            Some(resolve_idx(n_raw, raw_norm.len())?)
                        }
                        _ => None,
                    };
                    corners.push((resolve_idx(v_raw, raw_pos.len())?, vn_idx));
                }
                if corners.len() < 3 {
                    return Err(format!("line {}: face needs >= 3 vertices", line_no + 1));
                }

                // Fan-triangulate arbitrary convex n-gons.
                for i in 1..(corners.len() - 1) {
                    let tri = [corners[0], corners[i], corners[i + 1]];
                    let p0 = Vec3::new(
                        raw_pos[tri[0].0][0],
                        raw_pos[tri[0].0][1],
                        raw_pos[tri[0].0][2],
                    );
                    let p1 = Vec3::new(
                        raw_pos[tri[1].0][0],
                        raw_pos[tri[1].0][1],
                        raw_pos[tri[1].0][2],
                    );
                    let p2 = Vec3::new(
                        raw_pos[tri[2].0][0],
                        raw_pos[tri[2].0][1],
                        raw_pos[tri[2].0][2],
                    );
                    let fallback_n = (p1 - p0).cross(p2 - p0).normalize_or_zero().to_array();

                    for c in tri {
                        let idx = if let Some(n_idx) = c.1 {
                            if let Some(&existing) = cache.get(&(c.0, Some(n_idx))) {
                                existing
                            } else {
                                let new_i = out.positions.len() as u32;
                                out.positions.push(raw_pos[c.0]);
                                out.normals.push(raw_norm[n_idx]);
                                cache.insert((c.0, Some(n_idx)), new_i);
                                new_i
                            }
                        } else {
                            let new_i = out.positions.len() as u32;
                            out.positions.push(raw_pos[c.0]);
                            out.normals.push(fallback_n);
                            new_i
                        };
                        out.indices.push(idx);
                    }
                }
            }
            _ => {}
        }
    }
    if out.indices.is_empty() {
        return Err("OBJ contains no faces".into());
    }
    Ok(out)
}

fn next_f32<'a>(parts: &mut impl Iterator<Item = &'a str>, line_no: usize) -> Result<f32, String> {
    parts
        .next()
        .ok_or_else(|| format!("line {}: missing float", line_no + 1))?
        .parse::<f32>()
        .map_err(|_| format!("line {}: invalid float", line_no + 1))
}
