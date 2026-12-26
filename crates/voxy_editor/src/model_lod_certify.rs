//! Deterministic offline LOD authoring: certify a coarse variant/index list
//! against a static OBJ/glTF, skinned GLB or morph-aware GLB base and encode a
//! bounded `VOXYLCD1`/`VOXYMCD1` certificate archive.
//!
//! The command reuses the same witness generators, archives and decoders as the
//! runtime importers, then re-verifies the archive before writing the output
//! atomically (same-directory temporary file plus rename). Output is
//! deterministic for identical inputs and options.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;
use voxy_model::{
    ImportedGltf, ModelAsset, ModelGeometry, ModelImportConfig, ModelLimits, StaticPart,
    import_project_gltf,
};
use voxy_render::{
    CertifiedLodSubdivisionVariant, LodArchiveLimits, LodSearchBudget, LodSurface, ObjAsset,
    ObjLimits,
};

/// Default `VOXYLCD1`/`VOXYMCD1` archive limits shared with the editor importer.
pub const DEFAULT_LIMITS: CertifyLodLimits = CertifyLodLimits {
    bytes: 16 * 1024 * 1024,
    positions: 65_536,
    levels: 8,
    indices: 1_572_864,
    cells: 262_144,
    morphs: 256,
    morph_vectors: 1_500_000,
};
const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_DEPTH: u8 = 0;
const MAX_DEPTH: u8 = 8;
const DEFAULT_TRIANGLE_BUDGET: u64 = 4_000_000;

/// Certified geometry kind selected for the base model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CertifyLodKind {
    Static,
    Skinned,
    Morph,
}

/// Witness coverage generator used for the coarse level.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CertifyLodSearch {
    /// Indexed triangle-BVH search (`generate_indexed_lod_witnesses`).
    Indexed,
    /// Uniform subdivision producer (`generate_subdivided_lod_witnesses`).
    Subdivided,
}

/// Archive and certification limits. Static/skinned archives use the common
/// geometry fields; morph archives additionally bound morph targets and delta
/// vectors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CertifyLodLimits {
    pub bytes: usize,
    pub positions: usize,
    pub levels: usize,
    pub indices: usize,
    pub cells: usize,
    pub morphs: usize,
    pub morph_vectors: usize,
}

impl CertifyLodLimits {
    fn static_limits(self) -> LodArchiveLimits {
        LodArchiveLimits {
            bytes: self.bytes,
            positions: self.positions,
            levels: self.levels,
            indices: self.indices,
            cells: self.cells,
        }
    }

    fn morph_limits(self) -> voxy_render::MorphLodArchiveLimits {
        voxy_render::MorphLodArchiveLimits {
            bytes: self.bytes,
            positions: self.positions,
            levels: self.levels,
            indices: self.indices,
            cells: self.cells,
            morphs: self.morphs,
            morph_vectors: self.morph_vectors,
        }
    }
}

/// Options for one authoring run. Explicit `kind`/`search` override detection;
/// defaults pick static/skinned indexed search, morph subdivided search and
/// authored morph weight bounds.
#[derive(Clone, Debug)]
pub struct CertifyLodOptions {
    pub kind: Option<CertifyLodKind>,
    pub search: Option<CertifyLodSearch>,
    /// Certify one static glTF node's local mesh for `editor.model-part.v1`
    /// instead of the whole combined base.
    pub part: Option<u32>,
    pub depth: u8,
    pub triangle_budget: u64,
    pub weight_bounds: Option<Vec<f32>>,
    pub limits: CertifyLodLimits,
}

impl Default for CertifyLodOptions {
    fn default() -> Self {
        Self {
            kind: None,
            search: None,
            part: None,
            depth: DEFAULT_DEPTH,
            triangle_budget: DEFAULT_TRIANGLE_BUDGET,
            weight_bounds: None,
            limits: DEFAULT_LIMITS,
        }
    }
}

/// Deterministic result of a successful authoring run.
#[derive(Debug)]
pub struct CertifyLodReport {
    pub kind: CertifyLodKind,
    pub search: CertifyLodSearch,
    /// Selected glTF node for a per-part archive, or `None` for a whole model.
    pub part: Option<u32>,
    pub archive: Vec<u8>,
    pub base_indices: usize,
    pub level_indices: Vec<usize>,
    pub level_errors: Vec<f64>,
    pub weight_bounds: Vec<f32>,
}

fn read_bounded(path: &Path, cap: u64) -> Result<Vec<u8>, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if metadata.len() > cap {
        return Err(format!("{}: input byte limit exceeded", path.display()));
    }
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn read_indices(path: &Path) -> Result<Vec<u32>, String> {
    let bytes = read_bounded(path, 8 * 1024 * 1024)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| format!("{}: coarse index list is not UTF-8", path.display()))?;
    let indices = text
        .split_whitespace()
        .map(|value| {
            value
                .parse::<u32>()
                .map_err(|_| format!("{}: invalid index {value:?}", path.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if indices.is_empty() {
        return Err(format!("{}: coarse index list is empty", path.display()));
    }
    Ok(indices)
}

fn parse_weight_bounds(text: &str) -> Result<Vec<f32>, String> {
    let values = text
        .split(',')
        .map(|value| {
            value
                .trim()
                .parse::<f32>()
                .map_err(|_| format!("invalid weight bound {value:?}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if values.is_empty()
        || values
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err("weight bounds must be finite and nonnegative".into());
    }
    Ok(values)
}

fn apply_limits(text: &str, limits: &mut CertifyLodLimits) -> Result<(), String> {
    for entry in text.split(',').filter(|entry| !entry.trim().is_empty()) {
        let (key, value) = entry
            .split_once('=')
            .ok_or_else(|| format!("invalid limit {entry:?}; expected key=value"))?;
        let value: usize = value
            .trim()
            .parse()
            .map_err(|_| format!("invalid limit value {value:?}"))?;
        match key.trim() {
            "bytes" => limits.bytes = value,
            "positions" => limits.positions = value,
            "levels" => limits.levels = value,
            "indices" => limits.indices = value,
            "cells" => limits.cells = value,
            "morphs" => limits.morphs = value,
            "morph_vectors" => limits.morph_vectors = value,
            other => return Err(format!("unknown limit {other:?}")),
        }
    }
    Ok(())
}

/// Parses `--certify-lod` arguments: `BASE COARSE OUTPUT [options]`.
pub fn parse_cli(
    arguments: &[String],
) -> Result<
    (
        std::path::PathBuf,
        std::path::PathBuf,
        std::path::PathBuf,
        CertifyLodOptions,
    ),
    String,
> {
    let mut positional = Vec::new();
    let mut options = CertifyLodOptions::default();
    let mut index = 0;
    while index < arguments.len() {
        let argument = &arguments[index];
        if !argument.starts_with("--") {
            positional.push(argument.clone());
            index += 1;
            continue;
        }
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_owned())),
            None => (argument.as_str(), None),
        };
        let take = |index: &mut usize| -> Result<String, String> {
            if let Some(value) = inline.clone() {
                return Ok(value);
            }
            *index += 1;
            arguments
                .get(*index)
                .cloned()
                .ok_or_else(|| format!("{flag} requires a value"))
        };
        match flag {
            "--kind" => {
                options.kind = Some(match take(&mut index)?.as_str() {
                    "static" => CertifyLodKind::Static,
                    "skinned" => CertifyLodKind::Skinned,
                    "morph" => CertifyLodKind::Morph,
                    other => return Err(format!("unknown LOD kind {other:?}")),
                });
            }
            "--search" => {
                options.search = Some(match take(&mut index)?.as_str() {
                    "indexed" => CertifyLodSearch::Indexed,
                    "subdivided" => CertifyLodSearch::Subdivided,
                    other => return Err(format!("unknown witness search {other:?}")),
                });
            }
            "--part" => {
                options.part = Some(
                    take(&mut index)?
                        .parse()
                        .map_err(|_| "invalid --part".to_owned())?,
                );
            }
            "--depth" => {
                options.depth = take(&mut index)?
                    .parse()
                    .map_err(|_| "invalid --depth".to_owned())?;
            }
            "--triangle-budget" => {
                options.triangle_budget = take(&mut index)?
                    .parse()
                    .map_err(|_| "invalid --triangle-budget".to_owned())?;
            }
            "--weight-bound" => {
                options.weight_bounds = Some(parse_weight_bounds(&take(&mut index)?)?);
            }
            "--limits" => apply_limits(&take(&mut index)?, &mut options.limits)?,
            other => return Err(format!("unknown --certify-lod option {other:?}")),
        }
        index += 1;
    }
    let [base, coarse, output] = positional.as_slice() else {
        return Err("usage: --certify-lod BASE COARSE OUTPUT [--kind static|skinned|morph] [--search indexed|subdivided] [--part N] [--depth N] [--triangle-budget N] [--weight-bound F[,F...]] [--limits key=value,...]".into());
    };
    Ok((base.into(), coarse.into(), output.into(), options))
}

/// Entry point used by `voxy_editor --certify-lod`.
pub fn run_cli(arguments: &[String]) -> Result<(), String> {
    let (base, coarse, output, options) = parse_cli(arguments)?;
    let report = certify_lod(&base, &coarse, &options)?;
    write_atomic(&output, &report.archive)?;
    println!(
        "kind={:?} search={:?} part={:?} archive_bytes={} levels={} base_indices={} level_indices={:?} level_errors={:?} weight_bounds={:?}",
        report.kind,
        report.search,
        report.part,
        report.archive.len(),
        report.level_errors.len(),
        report.base_indices,
        report.level_indices,
        report.level_errors,
        report.weight_bounds
    );
    Ok(())
}

/// Writes `bytes` atomically: a uniquely named temporary file in the output's
/// directory is completely written and synced before rename over `path`.
/// Existing outputs survive write/sync/rename failures and the temporary file
/// is removed; same-directory placement keeps the replacement on one filesystem.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| format!("{}: output path has no file name", path.display()))?;
    let mut temporary = None;
    let mut file = None;
    for attempt in 0..32_u32 {
        let candidate = parent.join(format!(
            ".{}.tmp.{}.{attempt}",
            name.to_string_lossy(),
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(opened) => {
                temporary = Some(candidate);
                file = Some(opened);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    let temporary = temporary
        .ok_or_else(|| format!("{}: could not allocate a temporary output", path.display()))?;
    let mut file = file.ok_or_else(|| format!("{}: could not create output", path.display()))?;
    if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("{}: {error}", path.display()));
    }
    drop(file);
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("{}: {error}", path.display()));
    }
    Ok(())
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn read_obj(path: &Path) -> Result<ObjAsset, String> {
    let bytes = read_bounded(path, MAX_INPUT_BYTES)?;
    let text =
        std::str::from_utf8(&bytes).map_err(|_| format!("{}: OBJ is not UTF-8", path.display()))?;
    ObjAsset::parse(text, ObjLimits::default())
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn obj_key(asset: &ObjAsset, index: usize) -> ([u32; 3], [u32; 2], [u32; 4], Option<[u32; 3]>) {
    let vertex = &asset.mesh.vertices()[index];
    (
        vertex.position.map(f32::to_bits),
        vertex.uv.map(f32::to_bits),
        vertex.color.map(f32::to_bits),
        asset.normals[index].map(|normal| normal.map(f32::to_bits)),
    )
}

fn remap_obj_candidate(
    base: &ObjAsset,
    candidate: &ObjAsset,
) -> Result<(Vec<[f32; 3]>, Vec<u32>), String> {
    let mut vertices = HashMap::new();
    for index in 0..base.mesh.vertices().len() {
        vertices.entry(obj_key(base, index)).or_insert(index as u32);
    }
    let remap = (0..candidate.mesh.vertices().len())
        .map(|index| {
            vertices
                .get(&obj_key(candidate, index))
                .copied()
                .ok_or_else(|| {
                    "coarse OBJ vertex must reuse an exact base position/UV/color/normal".to_owned()
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let indices = candidate
        .mesh
        .indices()
        .iter()
        .map(|index| remap[*index as usize])
        .collect();
    let positions = base
        .mesh
        .vertices()
        .iter()
        .map(|vertex| vertex.position)
        .collect();
    Ok((positions, indices))
}

fn read_gltf(path: &Path) -> Result<(Vec<u8>, ImportedGltf), String> {
    let bytes = read_bounded(path, MAX_INPUT_BYTES)?;
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let imported = import_project_gltf::<Box<dyn std::error::Error>>(&bytes, |uri| {
        let sibling = directory.join(uri);
        read_bounded(&sibling, MAX_INPUT_BYTES)
            .map_err(|error| Box::new(std::io::Error::other(error)) as Box<dyn std::error::Error>)
    })
    .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok((bytes, imported))
}

fn read_import_sidecar(base: &Path) -> Result<Option<ModelImportConfig>, String> {
    let name = base
        .file_name()
        .map(|name| format!("{}.import.json", name.to_string_lossy()))
        .ok_or_else(|| format!("{}: base has no file name", base.display()))?;
    let path = base.with_file_name(name);
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = read_bounded(&path, voxy_model::MAX_IMPORT_CONFIG_BYTES as u64)?;
    let config = ModelImportConfig::from_json(&bytes)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    config
        .validate()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Some(config))
}

/// Applies a base `.import.json` sidecar to a static glTF/GLB import exactly as
/// the editor/native/web LOD loaders do before certificate identity checks.
fn apply_static_gltf_sidecar(
    imported: ImportedGltf,
    sidecar: Option<&ModelImportConfig>,
) -> Result<ImportedGltf, String> {
    let Some(cfg) = sidecar else {
        return Ok(imported);
    };
    let ImportedGltf::Static {
        mesh,
        mut nodes,
        images,
    } = imported
    else {
        return Ok(imported);
    };
    let mesh = cfg
        .static_mesh(&mesh)
        .map_err(|error| format!("base sidecar: {error}"))?;
    for node in &mut nodes {
        node.local.translation = cfg.translation(node.local.translation);
        if let Some(mesh) = &node.mesh {
            node.mesh = Some(
                cfg.static_mesh(mesh)
                    .map_err(|error| format!("base sidecar: {error}"))?,
            );
        }
    }
    Ok(ImportedGltf::Static {
        mesh,
        nodes,
        images,
    })
}

fn coarse_indices(
    base: &Path,
    coarse: &Path,
    kind: CertifyLodKind,
    obj: Option<&ObjAsset>,
) -> Result<Vec<u32>, String> {
    if kind == CertifyLodKind::Static
        && extension(coarse) == "obj"
        && let Some(obj) = obj
    {
        let candidate = read_obj(coarse)?;
        let (_, indices) = remap_obj_candidate(obj, &candidate)?;
        return Ok(indices);
    }
    if extension(coarse) == "obj" {
        return Err(format!(
            "{}: coarse OBJ variants are only supported for static OBJ bases",
            coarse.display()
        ));
    }
    let _ = base;
    read_indices(coarse)
}

fn generate_witnesses(
    positions: &[[f32; 3]],
    base: &[u32],
    coarse: &[u32],
    depth: u8,
    budget: u64,
    search: CertifyLodSearch,
) -> Result<voxy_render::LodSubdivisionWitnesses, String> {
    let source = LodSurface {
        positions,
        indices: base,
    };
    let approximation = LodSurface {
        positions,
        indices: coarse,
    };
    match search {
        CertifyLodSearch::Indexed => {
            let limits = LodSearchBudget {
                indexed_triangles: 2_000_000,
                output_cells: 1_000_000,
                triangle_tests: budget,
                node_visits: budget
                    .checked_mul(16)
                    .ok_or_else(|| "node budget overflow".to_owned())?,
            };
            voxy_render::generate_indexed_lod_witnesses(source, approximation, depth, limits)
                .map(|(generated, _)| generated)
                .map_err(|error| format!("indexed witness generation: {error:?}"))
        }
        CertifyLodSearch::Subdivided => {
            voxy_render::generate_subdivided_lod_witnesses(source, approximation, depth, budget)
                .map_err(|error| format!("subdivided witness generation: {error:?}"))
        }
    }
}

fn weights_for_targets(
    requested: Option<&[f32]>,
    authored: &[f32],
    count: usize,
) -> Result<Vec<f32>, String> {
    match requested {
        None => {
            if authored.len() != count {
                return Err("authored morph weight bounds do not match target count".into());
            }
            Ok(authored.to_vec())
        }
        Some(bounds) if bounds.len() == 1 && count != 1 => Ok(vec![bounds[0]; count]),
        Some(bounds) if bounds.len() == count => Ok(bounds.to_vec()),
        Some(_) => Err(format!(
            "weight bound count must be 1 or match the {count} morph targets"
        )),
    }
}

fn model_limits() -> ModelLimits {
    ModelLimits {
        bytes: 32 * 1024 * 1024,
        vertices: 65_536,
        indices: 196_608,
        keys: 65_536,
    }
}

fn resolve_kind(
    base: &Path,
    requested: Option<CertifyLodKind>,
    bytes: Option<&[u8]>,
    imported: Option<&ImportedGltf>,
) -> Result<CertifyLodKind, String> {
    if let Some(kind) = requested {
        return Ok(kind);
    }
    match extension(base).as_str() {
        "obj" => Ok(CertifyLodKind::Static),
        "gltf" | "glb" => match imported {
            Some(ImportedGltf::Static { .. }) => Ok(CertifyLodKind::Static),
            Some(ImportedGltf::Animated { buffers, .. }) => {
                let refs: Vec<_> = buffers.iter().map(Vec::as_slice).collect();
                let model = ModelAsset::parse_animated(
                    bytes.ok_or("missing imported base bytes")?,
                    &refs,
                    model_limits(),
                )
                .map_err(|error| format!("animated model import: {error}"))?;
                Ok(if model.has_morph() {
                    CertifyLodKind::Morph
                } else {
                    CertifyLodKind::Skinned
                })
            }
            None => Err("missing imported base".into()),
        },
        other => Err(format!(
            "unsupported base extension {other:?}; expected OBJ, glTF or GLB"
        )),
    }
}

/// Certifies and encodes one coarse LOD level from `base` and `coarse`.
///
/// `coarse` is a coarse OBJ variant for static OBJ bases, or a whitespace-
/// separated index-list file for any base. The output archive is re-verified by
/// the same decoders used at import time; nothing is written by this function.
/// # Errors
/// Rejects malformed/oversized inputs, mismatched base/coarse domains, witness
/// or certificate failures, invalid weight bounds and exhausted limits.
#[expect(
    clippy::too_many_lines,
    reason = "static, skinned and morph certification share one ordered certificate path"
)]
pub fn certify_lod(
    base: &Path,
    coarse: &Path,
    options: &CertifyLodOptions,
) -> Result<CertifyLodReport, String> {
    if options.depth > MAX_DEPTH {
        return Err(format!("depth exceeds offline budget of {MAX_DEPTH}"));
    }
    let base_extension = extension(base);
    let (bytes, imported) = if matches!(base_extension.as_str(), "gltf" | "glb") {
        let (bytes, imported) = read_gltf(base)?;
        (Some(bytes), Some(imported))
    } else {
        (None, None)
    };
    let kind = resolve_kind(base, options.kind, bytes.as_deref(), imported.as_ref())?;
    if options.part.is_some() && kind != CertifyLodKind::Static {
        return Err("--part requires a static glTF/GLB base".into());
    }
    if options.part.is_some() && base_extension == "obj" {
        return Err("--part requires a static glTF/GLB base".into());
    }
    let search = options.search.unwrap_or(match kind {
        CertifyLodKind::Morph => CertifyLodSearch::Subdivided,
        CertifyLodKind::Static | CertifyLodKind::Skinned => CertifyLodSearch::Indexed,
    });
    match kind {
        CertifyLodKind::Static => {
            let sidecar = read_import_sidecar(base)?;
            let (positions, base_indices, base_obj) = match options.part {
                Some(part) => {
                    let Some(ImportedGltf::Static { nodes, .. }) = imported
                        .map(|imported| apply_static_gltf_sidecar(imported, sidecar.as_ref()))
                        .transpose()?
                    else {
                        return Err(format!(
                            "{}: --part requires a static glTF/GLB base",
                            base.display()
                        ));
                    };
                    let node = match voxy_model::select_static_part(&nodes, part) {
                        Ok(StaticPart::Mesh(node)) => node,
                        Ok(StaticPart::Empty) => {
                            return Err(format!("model part {part} has no mesh"));
                        }
                        Err(error) => return Err(error.message(part)),
                    };
                    let mesh = node
                        .mesh
                        .as_ref()
                        .ok_or_else(|| format!("model part {part} has no mesh"))?;
                    (
                        mesh.vertices()
                            .iter()
                            .map(|vertex| vertex.position)
                            .collect::<Vec<[f32; 3]>>(),
                        mesh.indices().to_vec(),
                        None,
                    )
                }
                None => {
                    if base_extension == "obj" {
                        let mut base_obj = read_obj(base)?;
                        if let Some(cfg) = sidecar.as_ref() {
                            base_obj.mesh = cfg
                                .static_mesh(&base_obj.mesh)
                                .map_err(|error| format!("base sidecar: {error}"))?;
                        }
                        let positions: Vec<[f32; 3]> = base_obj
                            .mesh
                            .vertices()
                            .iter()
                            .map(|vertex| vertex.position)
                            .collect();
                        let indices = base_obj.mesh.indices().to_vec();
                        (positions, indices, Some(base_obj))
                    } else {
                        let Some(ImportedGltf::Static { mesh, .. }) = imported else {
                            return Err(format!(
                                "{}: --kind static requires an OBJ, glTF or GLB static base",
                                base.display()
                            ));
                        };
                        let mesh = match sidecar.as_ref() {
                            Some(cfg) => cfg
                                .static_mesh(&mesh)
                                .map_err(|error| format!("base sidecar: {error}"))?,
                            None => mesh,
                        };
                        (
                            mesh.vertices()
                                .iter()
                                .map(|vertex| vertex.position)
                                .collect::<Vec<[f32; 3]>>(),
                            mesh.indices().to_vec(),
                            None,
                        )
                    }
                }
            };
            let coarse_indices = coarse_indices(base, coarse, kind, base_obj.as_ref())?;
            let generated = generate_witnesses(
                &positions,
                &base_indices,
                &coarse_indices,
                options.depth,
                options.triangle_budget,
                search,
            )?;
            let limits = options.limits.static_limits();
            let variants = [CertifiedLodSubdivisionVariant {
                indices: coarse_indices.clone(),
                source_to_variant: generated.source_to_approximation,
                variant_to_source: generated.approximation_to_source,
            }];
            let archive =
                voxy_render::encode_lod_archive(&positions, &base_indices, &variants, limits)
                    .map_err(|error| format!("archive encoding: {error:?}"))?;
            let decoded = voxy_render::decode_lod_archive(&archive, limits)
                .map_err(|error| format!("archive re-verification: {error:?}"))?;
            Ok(CertifyLodReport {
                kind,
                search,
                part: options.part,
                archive,
                base_indices: base_indices.len(),
                level_indices: decoded
                    .indices()
                    .levels()
                    .iter()
                    .map(|level| level.index_count as usize)
                    .collect(),
                level_errors: decoded
                    .indices()
                    .levels()
                    .iter()
                    .map(|level| level.object_error)
                    .collect(),
                weight_bounds: Vec::new(),
            })
        }
        CertifyLodKind::Skinned | CertifyLodKind::Morph => {
            let Some(bytes) = bytes else {
                return Err("animated base must be GLB or glTF".into());
            };
            let buffers = match imported {
                Some(ImportedGltf::Animated { buffers, .. }) => buffers,
                Some(ImportedGltf::Static { .. }) => {
                    return Err("animated certificate requires an animated/skinned base".into());
                }
                None => Vec::new(),
            };
            let refs: Vec<_> = buffers.iter().map(Vec::as_slice).collect();
            let model = ModelAsset::parse_animated(&bytes, &refs, model_limits())
                .map_err(|error| format!("animated model import: {error}"))?;
            if model.primitives.len() != 1 {
                return Err("certified skeletal/morph LOD requires one primitive".into());
            }
            let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
                return Err("animated LOD requires a skinned primitive".into());
            };
            if kind == CertifyLodKind::Morph && !model.has_morph() {
                return Err("--kind morph requires a morph-capable base".into());
            }
            if kind == CertifyLodKind::Skinned && model.has_morph() {
                return Err("--kind skinned cannot certify a morph base; use --kind morph".into());
            }
            let positions: Vec<_> = mesh.vertices().iter().map(|v| v.position).collect();
            let base_indices = mesh.indices().to_vec();
            let coarse_indices_found = coarse_indices(base, coarse, kind, None)?;
            let generated = generate_witnesses(
                &positions,
                &base_indices,
                &coarse_indices_found,
                options.depth,
                options.triangle_budget,
                search,
            )?;
            let variants = [CertifiedLodSubdivisionVariant {
                indices: coarse_indices_found,
                source_to_variant: generated.source_to_approximation,
                variant_to_source: generated.approximation_to_source,
            }];
            if kind == CertifyLodKind::Skinned {
                let limits = options.limits.static_limits();
                let archive =
                    voxy_render::encode_lod_archive(&positions, &base_indices, &variants, limits)
                        .map_err(|error| format!("archive encoding: {error:?}"))?;
                let decoded = voxy_render::decode_lod_archive(&archive, limits)
                    .map_err(|error| format!("archive re-verification: {error:?}"))?;
                voxy_render::decode_skinned_lod_archive(
                    std::sync::Arc::new(mesh.clone()),
                    &archive,
                    limits,
                )
                .map_err(|error| format!("skeletal LOD verification: {error}"))?;
                Ok(CertifyLodReport {
                    kind,
                    search,
                    part: None,
                    archive,
                    base_indices: base_indices.len(),
                    level_indices: decoded
                        .indices()
                        .levels()
                        .iter()
                        .map(|level| level.index_count as usize)
                        .collect(),
                    level_errors: decoded
                        .indices()
                        .levels()
                        .iter()
                        .map(|level| level.object_error)
                        .collect(),
                    weight_bounds: Vec::new(),
                })
            } else {
                let morph = model
                    .morph_source(0)
                    .map_err(|error| format!("morph LOD source: {error}"))?
                    .ok_or("morph LOD requires a morph source")?;
                let names = model
                    .morph_target_names(0)
                    .map_err(|error| format!("morph LOD schema: {error}"))?;
                let authored = model
                    .morph_weight_bounds()
                    .map_err(|error| format!("morph weight bounds: {error}"))?;
                let authored = authored.first().map_or(&[][..], Vec::as_slice);
                let bounds = weights_for_targets(
                    options.weight_bounds.as_deref(),
                    authored,
                    morph.targets().len(),
                )?;
                let limits = options.limits.morph_limits();
                let archive = voxy_render::encode_skinned_morph_lod_archive(
                    mesh, &morph, &names, &bounds, &variants, limits,
                )
                .map_err(|error| format!("archive encoding: {error:?}"))?;
                let decoded = voxy_render::decode_morph_lod_archive(&archive, limits)
                    .map_err(|error| format!("archive re-verification: {error:?}"))?;
                let skinned = voxy_render::decode_skinned_morph_lod_archive(
                    std::sync::Arc::new(mesh.clone()),
                    std::sync::Arc::new(morph),
                    &names,
                    &archive,
                    limits,
                )
                .map_err(|error| format!("morph LOD verification: {error}"))?;
                let palette = model
                    .skin_matrices(&model.skeleton.bind_pose())
                    .map_err(|error| format!("morph LOD palette: {error}"))?;
                let frame = model
                    .bind_frame()
                    .map_err(|error| format!("morph LOD palette: {error}"))?;
                let weights = model
                    .frame_weights(&frame)
                    .map_err(|error| format!("morph LOD palette: {error}"))?;
                let bind_weights = weights.first().map_or(&[][..], Vec::as_slice);
                if let Err(error) =
                    skinned.prepare_morph(&palette, glam::Mat4::IDENTITY, bind_weights)
                {
                    if !matches!(error, voxy_render::SkinnedLodError::MorphWeightOutOfBounds) {
                        return Err(format!("morph LOD palette: {error}"));
                    }
                    let zeros = vec![0.0_f32; bind_weights.len()];
                    skinned
                        .prepare_morph(&palette, glam::Mat4::IDENTITY, &zeros)
                        .map_err(|error| format!("morph LOD palette: {error}"))?;
                }
                Ok(CertifyLodReport {
                    kind,
                    search,
                    part: None,
                    archive,
                    base_indices: base_indices.len(),
                    level_indices: decoded
                        .indices()
                        .levels()
                        .iter()
                        .map(|level| level.index_count as usize)
                        .collect(),
                    level_errors: decoded
                        .indices()
                        .levels()
                        .iter()
                        .map(|level| level.object_error)
                        .collect(),
                    weight_bounds: bounds,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(relative: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/engine-status-2026-12-12/vmodel")
            .join(relative)
    }

    fn write_indices(name: &str, values: &[u32]) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "voxy-certify-lod-{name}-{}.txt",
            std::process::id()
        ));
        std::fs::write(
            &path,
            values
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" "),
        )
        .unwrap();
        path
    }

    #[test]
    fn static_fixture_certificate_reproduces_byte_identically() {
        let base = fixture("project/base.obj");
        let coarse = fixture("project/lod-1.obj");
        let expected = std::fs::read(fixture("project/proof.lod")).unwrap();
        let options = CertifyLodOptions {
            depth: 1,
            triangle_budget: 1_000_000,
            ..CertifyLodOptions::default()
        };
        let report = certify_lod(&base, &coarse, &options).unwrap();
        assert_eq!(report.kind, CertifyLodKind::Static);
        assert_eq!(report.search, CertifyLodSearch::Indexed);
        assert_eq!(report.archive, expected);
        assert_eq!(report.archive.len(), 139_436);
        assert_eq!(report.level_indices, vec![1_536, 768]);
        assert!(report.level_errors[1] > 0.047 && report.level_errors[1] < 0.048);
    }

    #[test]
    fn skinned_fixture_certificate_reproduces_byte_identically() {
        let base = fixture("skinned/project/base.glb");
        let expected = std::fs::read(fixture("skinned/project/proof.lod")).unwrap();
        let coarse = write_indices("skinned", &[0, 1, 2, 0, 2, 3]);
        let report = certify_lod(&base, &coarse, &CertifyLodOptions::default()).unwrap();
        let _ = std::fs::remove_file(coarse);
        assert_eq!(report.kind, CertifyLodKind::Skinned);
        assert_eq!(report.search, CertifyLodSearch::Indexed);
        assert_eq!(report.archive, expected);
        assert_eq!(report.archive.len(), 377);
        assert_eq!(report.weight_bounds, Vec::<f32>::new());
    }

    #[test]
    fn morph_fixture_certificate_reproduces_byte_identically() {
        let base = fixture("morph-lod/project/base.glb");
        let expected = std::fs::read(fixture("morph-lod/project/proof.lod")).unwrap();
        let coarse = write_indices("morph", &[0, 1, 2, 0, 2, 3]);
        let options = CertifyLodOptions {
            weight_bounds: Some(vec![0.5]),
            ..CertifyLodOptions::default()
        };
        let report = certify_lod(&base, &coarse, &options).unwrap();
        let _ = std::fs::remove_file(coarse);
        assert_eq!(report.kind, CertifyLodKind::Morph);
        assert_eq!(report.search, CertifyLodSearch::Subdivided);
        assert_eq!(report.archive, expected);
        assert_eq!(report.archive.len(), 467);
        assert_eq!(report.weight_bounds, vec![0.5]);
        assert!(report.level_errors[1] >= 0.008 && report.level_errors[1] < 0.008_000_1);
    }

    #[test]
    fn cli_errors_and_determinism_are_bounded() {
        let base = fixture("morph-lod/project/base.glb");
        let coarse = write_indices("cli", &[0, 1, 2, 0, 2, 3]);
        let output =
            std::env::temp_dir().join(format!("voxy-certify-lod-cli-{}.lod", std::process::id()));
        let args = vec![
            base.to_string_lossy().into_owned(),
            coarse.to_string_lossy().into_owned(),
            output.to_string_lossy().into_owned(),
            "--weight-bound".into(),
            "0.5".into(),
        ];
        run_cli(&args).unwrap();
        let first = std::fs::read(&output).unwrap();
        run_cli(&args).unwrap();
        assert_eq!(std::fs::read(&output).unwrap(), first);
        let _ = std::fs::remove_file(&output);
        let _ = std::fs::remove_file(&coarse);

        assert!(parse_cli(&[]).is_err());
        assert!(
            parse_cli(&[
                "a.obj".into(),
                "b.obj".into(),
                "c.lod".into(),
                "--depth".into(),
                "99".into()
            ])
            .is_ok()
        );
        let base = fixture("morph-lod/project/base.glb");
        let options = CertifyLodOptions {
            kind: Some(CertifyLodKind::Skinned),
            ..CertifyLodOptions::default()
        };
        let coarse = write_indices("bad-kind", &[0, 1, 2]);
        assert!(certify_lod(&base, &coarse, &options).is_err());
        let _ = std::fs::remove_file(coarse);
    }

    #[test]
    fn part_certificates_use_the_node_local_mesh() {
        let base = fixture("parts/project/base.glb");
        let coarse = write_indices("part", &[0, 1, 2, 0, 2, 3]);
        for part in [1, 2] {
            let options = CertifyLodOptions {
                part: Some(part),
                ..CertifyLodOptions::default()
            };
            let report = certify_lod(&base, &coarse, &options).unwrap();
            assert_eq!(report.part, Some(part));
            assert_eq!(report.kind, CertifyLodKind::Static);
            assert_eq!(report.base_indices, 9);
            assert_eq!(report.level_indices, vec![9, 6]);
            let decoded =
                voxy_render::decode_lod_archive(&report.archive, DEFAULT_LIMITS.static_limits())
                    .unwrap();
            assert_eq!(decoded.indices().levels().len(), 2);
        }
        // The whole combined mesh uses different local vertex domains per node.
        let whole_coarse = write_indices("part-whole", &[0, 1, 2, 0, 2, 3, 5, 6, 7, 5, 7, 8]);
        let error = certify_lod(
            &base,
            &whole_coarse,
            &CertifyLodOptions {
                part: Some(1),
                ..CertifyLodOptions::default()
            },
        )
        .unwrap_err();
        assert!(
            error.contains("coarse") || error.contains("witness generation"),
            "{error}"
        );
        // Non-mesh node 0, out-of-range nodes and OBJ bases reject.
        let non_mesh = certify_lod(
            &base,
            &coarse,
            &CertifyLodOptions {
                part: Some(0),
                ..CertifyLodOptions::default()
            },
        )
        .unwrap_err();
        assert!(non_mesh.contains("model part 0 has no mesh"), "{non_mesh}");
        let out_of_range = certify_lod(
            &base,
            &coarse,
            &CertifyLodOptions {
                part: Some(99),
                ..CertifyLodOptions::default()
            },
        )
        .unwrap_err();
        assert!(
            out_of_range.contains("invalid imported model part 99"),
            "{out_of_range}"
        );
        let obj = certify_lod(
            &fixture("project/base.obj"),
            &fixture("project/lod-1.obj"),
            &CertifyLodOptions {
                part: Some(0),
                ..CertifyLodOptions::default()
            },
        )
        .unwrap_err();
        assert!(
            obj.contains("--part requires a static glTF/GLB base"),
            "{obj}"
        );
        let skinned = certify_lod(
            &fixture("skinned/project/base.glb"),
            &coarse,
            &CertifyLodOptions {
                part: Some(0),
                ..CertifyLodOptions::default()
            },
        )
        .unwrap_err();
        assert!(
            skinned.contains("--part requires a static glTF/GLB base"),
            "{skinned}"
        );
        let _ = std::fs::remove_file(coarse);
        let _ = std::fs::remove_file(whole_coarse);
    }

    fn temp_test_dir(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "voxy-certify-lod-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn directory_names(directory: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn assert_no_temporary_outputs(directory: &Path) {
        let leftovers: Vec<_> = directory_names(directory)
            .into_iter()
            .filter(|name| name.contains(".tmp."))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temporary outputs left behind: {leftovers:?}"
        );
    }

    #[test]
    fn cli_output_write_is_atomic_and_preserves_existing_output() {
        let dir = temp_test_dir("atomic");
        let output = dir.join("proof.lod");
        std::fs::write(&output, b"existing-output").unwrap();
        write_atomic(&output, b"replacement-bytes").unwrap();
        assert_eq!(std::fs::read(&output).unwrap(), b"replacement-bytes");
        assert_eq!(directory_names(&dir), vec!["proof.lod"]);

        // Rename failure (target is a directory) removes the temporary file and
        // leaves the target untouched.
        let target_directory = dir.join("target");
        std::fs::create_dir(&target_directory).unwrap();
        assert!(write_atomic(&target_directory, b"never").is_err());
        assert!(target_directory.is_dir());
        assert_no_temporary_outputs(&dir);
        assert_eq!(directory_names(&dir), vec!["proof.lod", "target"]);

        // Missing parent directories and nameless paths fail before writing.
        assert!(write_atomic(&dir.join("missing/out.lod"), b"never").is_err());
        assert!(write_atomic(Path::new("/"), b"never").is_err());
        assert_no_temporary_outputs(&dir);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cli_failures_preserve_existing_output_and_clean_temporaries() {
        let dir = temp_test_dir("preserve");
        let base = fixture("morph-lod/project/base.glb");
        let coarse = write_indices("preserve", &[0, 1, 2, 0, 2, 3]);
        let output = dir.join("existing.lod");
        std::fs::write(&output, b"accepted-earlier-certificate").unwrap();
        let args = vec![
            base.to_string_lossy().into_owned(),
            coarse.to_string_lossy().into_owned(),
            output.to_string_lossy().into_owned(),
            "--weight-bound".into(),
            "0.5".into(),
        ];
        run_cli(&args).unwrap();
        let deterministic = std::fs::read(&output).unwrap();
        assert_eq!(deterministic.len(), 467);
        assert_no_temporary_outputs(&dir);

        // A failed certification (invalid coarse index) leaves the existing
        // output byte-identical and writes no temporary file.
        let bad_indices = dir.join("bad.indices");
        std::fs::write(&bad_indices, "0 1 99").unwrap();
        let bad_args = vec![
            base.to_string_lossy().into_owned(),
            bad_indices.to_string_lossy().into_owned(),
            output.to_string_lossy().into_owned(),
        ];
        assert!(run_cli(&bad_args).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), deterministic);
        assert_no_temporary_outputs(&dir);

        // A failed rename over an existing directory also preserves it.
        let directory_output = dir.join("directory-output");
        std::fs::create_dir(&directory_output).unwrap();
        let failed_path = vec![
            base.to_string_lossy().into_owned(),
            coarse.to_string_lossy().into_owned(),
            directory_output.to_string_lossy().into_owned(),
            "--weight-bound".into(),
            "0.5".into(),
        ];
        assert!(run_cli(&failed_path).is_err());
        assert!(directory_output.is_dir());
        assert_no_temporary_outputs(&dir);
        assert_eq!(
            directory_names(&dir),
            vec!["bad.indices", "directory-output", "existing.lod"]
        );
        let _ = std::fs::remove_file(coarse);
        std::fs::remove_dir_all(&dir).ok();
    }
}
