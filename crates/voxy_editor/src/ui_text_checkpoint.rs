//! Exact accepted UI text publication, including original input observations.
use super::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use voxy_assets::{ImportedArchiveLimits, ImportedAsset};
use voxy_scene::{NodeId, ObjectId};
use voxy_text::{
    EditableTextLayoutCheckpoint, EditableTextLineCheckpoint, FontLimits, GlyphAtlasCheckpoint,
    PlacedGlyphCheckpoint, TextFontCheckpoint, TextRun, TextRunCheckpoint,
};
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct UiTextArchiveLimits {
    pub imported: ImportedArchiveLimits,
    pub max_payload_bytes: usize,
    pub max_fonts: usize,
    pub max_runs: usize,
    pub max_pixels: usize,
    pub max_glyphs_per_run: usize,
    pub max_total_glyphs: usize,
    pub font: FontLimits,
}
macro_rules! primitive_record {
    ($native:ident,$wire:ident {$($field:ident:$ty:ty),* $(,)?})=>{
        #[derive(Clone,Debug,Serialize,Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $wire{$($field:$ty),*}
        impl From<$native> for $wire {
            fn from(value:$native)->Self {let $native{$($field),*}=value;Self{$($field),*}}
        }
        impl From<$wire> for $native {
            fn from(value:$wire)->Self {let $wire{$($field),*}=value;Self{$($field),*}}
        }
    };
}
primitive_record!(TextFontCheckpoint,FontWire{version:u32,bytes:Vec<u8>,max_font_bytes:usize,max_glyph_pixels:usize,max_size:u32});
primitive_record!(GlyphAtlasCheckpoint,AtlasWire{version:u32,dimensions:[usize;2],alpha:Vec<u8>,cursor:[usize;3],entries:usize,max_entries:usize});
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GlyphWire {
    origin: [u32; 2],
    region_origin: [usize; 2],
    region_size: [usize; 2],
    cluster: u32,
    /// Mixed-size run line index; omitted for uniform runs so legacy payloads
    /// stay byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    line: Option<u32>,
}
impl From<PlacedGlyphCheckpoint> for GlyphWire {
    fn from(value: PlacedGlyphCheckpoint) -> Self {
        let PlacedGlyphCheckpoint {
            origin,
            region_origin,
            region_size,
            cluster,
            line,
        } = value;
        Self {
            origin,
            region_origin,
            region_size,
            cluster,
            line,
        }
    }
}
impl From<GlyphWire> for PlacedGlyphCheckpoint {
    fn from(value: GlyphWire) -> Self {
        let GlyphWire {
            origin,
            region_origin,
            region_size,
            cluster,
            line,
        } = value;
        Self {
            origin,
            region_origin,
            region_size,
            cluster,
            line,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineWire {
    baseline: u32,
    size: u32,
    height: u32,
}
impl From<voxy_text::TextLineMetricCheckpoint> for LineWire {
    fn from(value: voxy_text::TextLineMetricCheckpoint) -> Self {
        let voxy_text::TextLineMetricCheckpoint {
            baseline,
            size,
            height,
        } = value;
        Self {
            baseline,
            size,
            height,
        }
    }
}
impl From<LineWire> for voxy_text::TextLineMetricCheckpoint {
    fn from(value: LineWire) -> Self {
        let LineWire {
            baseline,
            size,
            height,
        } = value;
        Self {
            baseline,
            size,
            height,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditableLineWire {
    start: usize,
    end: usize,
    newline: bool,
    top: u32,
    height: u32,
    advance: u32,
    boundaries: Vec<(usize, u32)>,
}
impl From<EditableTextLineCheckpoint> for EditableLineWire {
    fn from(value: EditableTextLineCheckpoint) -> Self {
        let EditableTextLineCheckpoint {
            start,
            end,
            newline,
            top,
            height,
            advance,
            boundaries,
        } = value;
        Self {
            start,
            end,
            newline,
            top,
            height,
            advance,
            boundaries,
        }
    }
}
impl From<EditableLineWire> for EditableTextLineCheckpoint {
    fn from(value: EditableLineWire) -> Self {
        let EditableLineWire {
            start,
            end,
            newline,
            top,
            height,
            advance,
            boundaries,
        } = value;
        Self {
            start,
            end,
            newline,
            top,
            height,
            advance,
            boundaries,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditableLayoutWire {
    lines: Vec<EditableLineWire>,
}
impl From<EditableTextLayoutCheckpoint> for EditableLayoutWire {
    fn from(value: EditableTextLayoutCheckpoint) -> Self {
        Self {
            lines: value.lines.into_iter().map(Into::into).collect(),
        }
    }
}
impl From<EditableLayoutWire> for EditableTextLayoutCheckpoint {
    fn from(value: EditableLayoutWire) -> Self {
        Self {
            lines: value.lines.into_iter().map(Into::into).collect(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunWire {
    version: u32,
    atlas: AtlasWire,
    glyphs: Vec<GlyphWire>,
    advance: [u32; 2],
    /// Mixed-size per-line metrics; omitted for uniform runs (legacy bytes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lines: Vec<LineWire>,
    /// Multiline editable row geometry; omitted for every other run so legacy
    /// payloads stay byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    editable: Option<EditableLayoutWire>,
}
impl From<&TextRun> for RunWire {
    fn from(value: &TextRun) -> Self {
        let TextRunCheckpoint {
            version,
            atlas,
            glyphs,
            advance,
            lines,
            editable,
        } = value.checkpoint();
        Self {
            version,
            atlas: atlas.into(),
            glyphs: glyphs.into_iter().map(Into::into).collect(),
            advance,
            lines: lines.into_iter().map(Into::into).collect(),
            editable: editable.map(Into::into),
        }
    }
}
impl From<RunWire> for TextRunCheckpoint {
    fn from(value: RunWire) -> Self {
        let RunWire {
            version,
            atlas,
            glyphs,
            advance,
            lines,
            editable,
        } = value;
        Self {
            version,
            atlas: atlas.into(),
            glyphs: glyphs.into_iter().map(Into::into).collect(),
            advance,
            lines: lines.into_iter().map(Into::into).collect(),
            editable: editable.map(Into::into),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextWire {
    font: String,
    content: String,
    size: u32,
    color: [u32; 4],
}
impl From<&voxy_gameplay::UiText> for TextWire {
    fn from(value: &voxy_gameplay::UiText) -> Self {
        let voxy_gameplay::UiText {
            font,
            content,
            size,
            color,
        } = value;
        Self {
            font: font.clone(),
            content: content.clone(),
            size: size.to_bits(),
            color: color.map(f32::to_bits),
        }
    }
}
impl From<TextWire> for voxy_gameplay::UiText {
    fn from(value: TextWire) -> Self {
        Self {
            font: value.font,
            content: value.content,
            size: f32::from_bits(value.size),
            color: value.color.map(f32::from_bits),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    owner: ObjectId,
    origin: [u32; 2],
    #[serde(default)]
    align_offset: u32,
    #[serde(default)]
    valign_offset: u32,
    clip: [u32; 4],
    source: TextWire,
    /// Resolved best-fit font size bits. Omitted when it equals the authored
    /// `source.size`, so legacy payloads stay byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    font_size: Option<u32>,
    /// Overflow-resolved metadata for a truncated label only (visible text,
    /// visible line count, truncation flag). Non-overflow labels omit all
    /// three keys, so legacy payloads stay byte-identical; every value is
    /// re-derived by `prepare_ui_text*` normally and only archived so a
    /// restored accepted publication keeps the clipped run's visible text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    line_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    truncated: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    visible_text: Option<String>,
    run: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    version: u32,
    fonts: Vec<(String, FontWire)>,
    runs: Vec<RunWire>,
    labels: Vec<Label>,
}
fn invalid(message: &str) -> InputError {
    InputError::Read(message.into())
}
#[allow(dead_code)]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(crate) fn encode(
    publication: &ImportedAsset<UiTextPreparation>,
    identify: impl Fn(NodeId) -> Option<ObjectId>,
    limits: UiTextArchiveLimits,
) -> Result<Vec<u8>, EditorError> {
    let UiTextPreparation {
        fonts,
        runs,
        observations,
    } = publication.value();
    if observations != publication.inputs().observations() {
        return Err("UI publication observations disagree".into());
    }
    if fonts.len() > limits.max_fonts || runs.len() > limits.max_runs {
        return Err("UI publication count budget".into());
    }
    let mut archive = Vec::<Arc<TextRun>>::new();
    let mut owners = BTreeSet::new();
    let labels = runs
        .iter()
        .map(|label| {
            let PreparedUiText {
                owner,
                origin,
                align_offset,
                valign_offset,
                clip,
                source,
                font_size,
                line_count,
                truncated,
                visible_text,
                run,
            } = label;
            let owner = identify(*owner)
                .filter(|id| !id.0.is_empty())
                .ok_or("unidentified accepted text owner")?;
            if !owners.insert(owner.clone()) {
                return Err("duplicate accepted text owner".into());
            }
            let index = archive
                .iter()
                .position(|old| Arc::ptr_eq(old, run))
                .unwrap_or_else(|| {
                    archive.push(run.clone());
                    archive.len() - 1
                });
            Ok(Label {
                owner,
                origin: origin.map(f32::to_bits),
                align_offset: align_offset.to_bits(),
                valign_offset: valign_offset.to_bits(),
                clip: clip.map(f32::to_bits),
                source: source.into(),
                font_size: (font_size.to_bits() != source.size.to_bits())
                    .then(|| font_size.to_bits()),
                line_count: if *truncated {
                    Some(u32::try_from(*line_count).map_err(|_| "UI text line count overflow")?)
                } else {
                    None
                },
                truncated: truncated.then_some(true),
                visible_text: truncated.then(|| visible_text.clone()),
                run: index,
            })
        })
        .collect::<Result<Vec<_>, EditorError>>()?;
    if !limits.font.max_size.is_finite() || limits.font.max_size <= 0. {
        return Err("invalid UI font policy".into());
    }
    let encoded_runs: Vec<_> = archive
        .iter()
        .map(|run| RunWire::from(run.as_ref()))
        .collect();
    let pixels = encoded_runs
        .iter()
        .try_fold(0usize, |total, run| {
            total.checked_add(run.atlas.alpha.len())
        })
        .ok_or("UI pixel budget overflow")?;
    let glyphs = runs
        .iter()
        .try_fold(0usize, |total, label| {
            total.checked_add(label.run.glyphs().len())
        })
        .ok_or("UI glyph budget overflow")?;
    if pixels > limits.max_pixels
        || glyphs > limits.max_total_glyphs
        || encoded_runs.iter().any(|run| {
            run.glyphs.len() > limits.max_glyphs_per_run
                || run.atlas.max_entries > limits.max_glyphs_per_run
        })
    {
        return Err("UI accepted run budget".into());
    }
    let fonts = fonts
        .iter()
        .map(|(id, font)| {
            let checkpoint = font.checkpoint();
            if checkpoint.bytes.len() > limits.font.max_font_bytes
                || checkpoint.max_font_bytes > limits.font.max_font_bytes
                || checkpoint.max_glyph_pixels > limits.font.max_glyph_pixels
                || f32::from_bits(checkpoint.max_size) > limits.font.max_size
            {
                return Err("UI accepted font policy".into());
            }
            if !observations
                .values()
                .filter_map(|input| input.as_ref().ok())
                .any(|input| input.bytes.as_ref() == checkpoint.bytes.as_slice())
            {
                return Err("UI font has no original input observation".into());
            }
            Ok((id.0.clone(), FontWire::from(checkpoint)))
        })
        .collect::<Result<Vec<_>, EditorError>>()?;
    let wire = Wire {
        version: 1,
        fonts,
        runs: encoded_runs,
        labels,
    };
    let payload = serde_json::to_vec(&wire)?;
    if payload.len() > limits.max_payload_bytes {
        return Err("UI publication payload budget".into());
    }
    publication
        .to_checkpoint_bytes(|_| Ok(payload), limits.imported)
        .map_err(|error| format!("UI publication archive: {error:?}").into())
}
#[allow(dead_code)]
pub(crate) fn decode(
    bytes: &[u8],
    scene: &SceneGraph,
    resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    limits: UiTextArchiveLimits,
) -> Result<ImportedAsset<UiTextPreparation>, EditorError> {
    decode_inner(bytes, scene, resolve, limits, false)
}
#[allow(dead_code)]
pub(crate) fn decode_historical(
    bytes: &[u8],
    view: &voxy_scene::SceneCheckpointView<'_>,
    limits: UiTextArchiveLimits,
) -> Result<ImportedAsset<UiTextPreparation>, EditorError> {
    decode_inner(
        bytes,
        view.graph,
        |id: &ObjectId| view.reserved_node(id),
        limits,
        true,
    )
}
fn decode_inner(
    bytes: &[u8],
    scene: &SceneGraph,
    resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    limits: UiTextArchiveLimits,
    history: bool,
) -> Result<ImportedAsset<UiTextPreparation>, EditorError> {
    decode_inner_with_runs(bytes, scene, resolve, limits, history, |saved| {
        saved
            .prepare(limits.max_pixels, limits.max_glyphs_per_run)
            .map(Arc::new)
            .map_err(|_| invalid("invalid accepted text run"))
    })
}

/// Bundle-local allocation identities. Equal records do not imply shared runs.
/// On any failure neither the caller's pool nor any live publication is changed.
#[allow(dead_code)]
pub(crate) fn decode_historical_interned(
    bytes: &[u8],
    view: &voxy_scene::SceneCheckpointView<'_>,
    limits: UiTextArchiveLimits,
    run_ids: &[usize],
    pool: &mut Vec<Arc<TextRun>>,
) -> Result<ImportedAsset<UiTextPreparation>, EditorError> {
    if run_ids.len() > limits.max_runs
        || run_ids.iter().copied().collect::<BTreeSet<_>>().len() != run_ids.len()
    {
        return Err("invalid UI bundle run identities".into());
    }
    let mut candidate = pool.clone();
    let mut index = 0;
    let publication = decode_inner_with_runs(
        bytes,
        view.graph,
        |id| view.reserved_node(id),
        limits,
        true,
        |saved| {
            let id = *run_ids
                .get(index)
                .ok_or_else(|| invalid("missing UI bundle run identity"))?;
            index += 1;
            if id == candidate.len() {
                let run = saved
                    .prepare(limits.max_pixels, limits.max_glyphs_per_run)
                    .map_err(|_| invalid("invalid accepted text run"))?;
                candidate.push(Arc::new(run));
            } else if candidate
                .get(id)
                .is_none_or(|run| run.checkpoint() != saved)
            {
                return Err(invalid("UI bundle shared run disagrees"));
            }
            Ok(candidate[id].clone())
        },
    )?;
    if index != run_ids.len() {
        return Err("unused UI bundle run identities".into());
    }
    *pool = candidate;
    Ok(publication)
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn decode_inner_with_runs(
    bytes: &[u8],
    scene: &SceneGraph,
    resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    limits: UiTextArchiveLimits,
    history: bool,
    mut restore_run: impl FnMut(TextRunCheckpoint) -> Result<Arc<TextRun>, InputError>,
) -> Result<ImportedAsset<UiTextPreparation>, EditorError> {
    ImportedAsset::from_checkpoint_bytes_with_inputs(
        bytes,
        |payload, inputs| {
            if payload.len() > limits.max_payload_bytes {
                return Err(InputError::Capacity);
            }
            let wire: Wire = serde_json::from_slice(payload)
                .map_err(|_| invalid("invalid UI publication encoding"))?;
            if wire.version != 1 {
                return Err(invalid("unsupported UI publication version"));
            }
            if wire.fonts.len() > limits.max_fonts
                || wire.runs.len() > limits.max_runs
                || wire.labels.len() > limits.max_runs
            {
                return Err(InputError::Capacity);
            }
            let mut fonts = BTreeMap::new();
            let mut previous = None;
            for (id, font) in wire.fonts {
                if id.is_empty()
                    || id.len() > 1024
                    || id.chars().any(char::is_control)
                    || previous.as_ref().is_some_and(|old: &String| old >= &id)
                {
                    return Err(invalid("invalid UI font identity"));
                }
                if !inputs
                    .observations()
                    .values()
                    .filter_map(|input| input.as_ref().ok())
                    .any(|input| input.bytes.as_ref() == font.bytes.as_slice())
                {
                    return Err(invalid("archived font has no original input"));
                }
                let font = TextFontCheckpoint::from(font)
                    .prepare(limits.font)
                    .map_err(|_| invalid("invalid archived UI font"))?;
                previous = Some(id.clone());
                fonts.insert(AssetId(id), font);
            }
            let mut pixels = 0_usize;
            let mut archive = Vec::new();
            for run in wire.runs {
                if run.glyphs.len() > limits.max_glyphs_per_run
                    || run.atlas.max_entries > limits.max_glyphs_per_run
                {
                    return Err(InputError::Capacity);
                }
                pixels = pixels
                    .checked_add(run.atlas.alpha.len())
                    .ok_or(InputError::Capacity)?;
                if pixels > limits.max_pixels {
                    return Err(InputError::Capacity);
                }
                archive.push(restore_run(TextRunCheckpoint::from(run))?);
            }
            let mut glyphs = 0_usize;
            let mut text_bytes = 0_usize;
            let mut owners = BTreeSet::new();
            let mut ids = BTreeSet::new();
            let mut used = BTreeSet::new();
            let mut runs = Vec::new();
            for label in wire.labels {
                if label.owner.0.is_empty() || !ids.insert(label.owner.clone()) {
                    return Err(invalid("duplicate accepted UI identity"));
                }
                let owner =
                    resolve(&label.owner).ok_or_else(|| invalid("missing accepted UI owner"))?;
                if history {
                    if !scene.owns_handle(owner) {
                        return Err(invalid("foreign historical text owner"));
                    }
                } else {
                    scene
                        .local(owner)
                        .map_err(|_| invalid("foreign accepted UI owner"))?;
                }
                if !owners.insert(owner) {
                    return Err(invalid("aliased accepted UI owner"));
                }
                let run = archive
                    .get(label.run)
                    .ok_or_else(|| invalid("invalid accepted run reference"))?
                    .clone();
                if used.insert(label.run) && label.run != used.len() - 1 {
                    return Err(invalid("noncanonical accepted run order"));
                }
                glyphs = glyphs
                    .checked_add(run.glyphs().len())
                    .ok_or(InputError::Capacity)?;
                text_bytes = text_bytes
                    .checked_add(label.source.content.len())
                    .ok_or(InputError::Capacity)?;
                if glyphs > limits.max_total_glyphs || text_bytes > 65536 {
                    return Err(InputError::Capacity);
                }
                let source: voxy_gameplay::UiText = label.source.into();
                let font_size = label.font_size.map_or(source.size, f32::from_bits);
                let origin = label.origin.map(f32::from_bits);
                let clip = label.clip.map(f32::from_bits);
                let truncated = label.truncated.unwrap_or(false);
                if !truncated && (label.line_count.is_some() || label.visible_text.is_some()) {
                    return Err(invalid("unexpected accepted overflow metadata"));
                }
                let visible_text = match label.visible_text {
                    Some(text) if truncated => text,
                    Some(_) => return Err(invalid("unexpected accepted overflow text")),
                    None if truncated => return Err(invalid("missing accepted overflow text")),
                    None => source.content.clone(),
                };
                let line_count = match label.line_count {
                    Some(count) => usize::try_from(count)
                        .map_err(|_| invalid("invalid accepted overflow line count"))?,
                    None if truncated => {
                        return Err(invalid("missing accepted overflow line count"));
                    }
                    None => archived_line_count(&run, font_size, &visible_text),
                };
                if visible_text.len() > 4096
                    || line_count > 64
                    || (truncated && (line_count == 0 || line_count > 16))
                {
                    return Err(invalid("invalid accepted overflow metadata"));
                }
                let descriptor = UiElement {
                    origin: [0.; 2],
                    size: [1.; 2],
                    color: [1.; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(source.clone()),
                };
                let line_type = if run.editable_layout().is_some() {
                    voxy_gameplay::UiTextInputLineType::MultiLineNewline
                } else {
                    voxy_gameplay::UiTextInputLineType::SingleLine
                };
                if !descriptor.valid_for_text_input(line_type)
                    || !font_size.is_finite()
                    || !(1.0..=128.0).contains(&font_size)
                    || !fonts.contains_key(&AssetId(source.font.clone()))
                    || origin.iter().chain(&clip).any(|v| !v.is_finite())
                    || clip[2] <= 0.
                    || clip[3] <= 0.
                    || !(clip[0] + clip[2]).is_finite()
                    || !(clip[1] + clip[3]).is_finite()
                    || run.glyphs().iter().any(|glyph| {
                        let cluster = glyph.cluster as usize;
                        cluster >= visible_text.len() || !visible_text.is_char_boundary(cluster)
                    })
                {
                    return Err(invalid("invalid accepted UI label"));
                }
                let align_offset = f32::from_bits(label.align_offset);
                let valign_offset = f32::from_bits(label.valign_offset);
                if !align_offset.is_finite() || !valign_offset.is_finite() {
                    return Err(invalid("invalid accepted UI alignment"));
                }
                runs.push(PreparedUiText {
                    owner,
                    origin,
                    align_offset,
                    valign_offset,
                    clip,
                    source,
                    font_size,
                    line_count,
                    truncated,
                    visible_text,
                    run,
                });
            }
            if used.len() != archive.len() {
                return Err(invalid("unreferenced accepted UI run"));
            }
            Ok(UiTextPreparation {
                fonts,
                runs,
                observations: inputs.observations().clone(),
            })
        },
        limits.imported,
    )
    .map_err(|error| format!("UI publication restore: {error:?}").into())
}

/// Best-effort line count for archive payloads written before overflow
/// metadata existed: recovers rows from glyph baseline geometry with the
/// default paragraph line height (the archive does not carry line spacing).
fn archived_line_count(run: &TextRun, font_size: f32, text: &str) -> usize {
    // Multiline editable runs carry exact row geometry (including blank rows).
    if let Some(layout) = run.editable_layout() {
        return layout.lines.len();
    }
    // Mixed-size runs carry exact per-glyph line indexes.
    if !run.lines().is_empty() {
        if let Some(line) = run.glyphs().iter().map(|glyph| glyph.line).max() {
            return line as usize + 1;
        }
        return if text.is_empty() {
            0
        } else {
            text.split('\n').count()
        };
    }
    let line_height = voxy_text::paragraph_line_height(font_size);
    if !line_height.is_finite() || line_height <= 0.0 {
        return usize::from(!text.is_empty());
    }
    let mut max_line: Option<f32> = None;
    for glyph in run.glyphs() {
        let height = glyph.region.size[1] as f32;
        if height <= 0.0 {
            continue;
        }
        let line = ((glyph.origin[1] + height - font_size) / line_height)
            .round()
            .max(0.0);
        if line.is_finite() {
            max_line = Some(max_line.map_or(line, |old| old.max(line)));
        }
    }
    match max_line {
        Some(line) => line as usize + 1,
        None if text.is_empty() => 0,
        None => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;
    fn limits() -> UiTextArchiveLimits {
        UiTextArchiveLimits {
            imported: ImportedArchiveLimits {
                max_inputs: 9,
                max_input_bytes: 16 * 1024 * 1024,
                max_archive_bytes: 128 * 1024 * 1024,
            },
            max_payload_bytes: 64 * 1024 * 1024,
            max_fonts: 8,
            max_runs: 128,
            max_pixels: 16 * 1024 * 1024,
            max_glyphs_per_run: 1024,
            max_total_glyphs: 8192,
            font: FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.,
            },
        }
    }
    struct Temp(std::path::PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "voxy-ui-text-archive-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn fixture() -> (
        Temp,
        SceneGraph,
        Vec<NodeId>,
        Arc<ImportedAsset<UiTextPreparation>>,
    ) {
        let temp = Temp::new();
        let root = temp.0.join("source");
        std::fs::create_dir(&root).unwrap();
        let font = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode font fixture required");
        std::fs::write(root.join("font.ttf"), &font).unwrap();
        std::fs::write(root.join("font-alias.ttf"), &font).unwrap();
        std::fs::write(root.join("assets.json"),r#"{"version":1,"assets":[{"asset":"interface","source":"font.ttf"},{"asset":"alias","source":"font-alias.ttf"}]}"#).unwrap();
        let project = AuthoringProject::new(
            &root,
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let mut scene = SceneGraph::new(8);
        let mut nodes = Vec::new();
        for i in 0..4 {
            let node = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    node,
                    UiElement {
                        origin: [0., i as f32 * 0.25],
                        size: [1., 0.25],
                        color: [0.1, 0.2, 0.3, 1.],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: Some(voxy_gameplay::UiText {
                            font: if i < 2 { "interface" } else { "alias" }.into(),
                            content: "office e\u{301} café".into(),
                            size: 18.,
                            color: [1.; 4],
                        }),
                    },
                )
                .unwrap();
            nodes.push(node);
        }
        let publication = UiTextPreparation::prepare_import(&scene, &project, [512.; 2]).unwrap();
        (temp, scene, nodes, publication)
    }
    fn identify(nodes: &[NodeId], node: NodeId) -> Option<ObjectId> {
        nodes
            .iter()
            .position(|old| *old == node)
            .map(|i| ObjectId(format!("owner-{i}")))
    }
    fn geometry(mesh: &voxy_render::SceneMesh) -> Vec<u32> {
        mesh.vertices()
            .iter()
            .flat_map(|v| {
                v.position
                    .into_iter()
                    .chain(v.uv)
                    .chain(v.color)
                    .map(f32::to_bits)
            })
            .collect()
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn real_file_restores_original_font_observations_arc_sharing_and_120_draws_without_sources() {
        let (temp, scene, nodes, original) = fixture();
        assert!(Arc::ptr_eq(
            &original.value().runs[0].run,
            &original.value().runs[1].run
        ));
        assert!(Arc::ptr_eq(
            &original.value().runs[2].run,
            &original.value().runs[3].run
        ));
        assert!(!Arc::ptr_eq(
            &original.value().runs[0].run,
            &original.value().runs[2].run
        ));
        assert_eq!(
            original.value().runs[0].run.checkpoint(),
            original.value().runs[2].run.checkpoint()
        );
        let bytes = encode(&original, |node| identify(&nodes, node), limits()).unwrap();
        let path = temp.0.join("publication.bin");
        std::fs::write(&path, &bytes).unwrap();
        std::fs::remove_dir_all(temp.0.join("source")).unwrap();
        let bytes = std::fs::read(path).unwrap();
        let mut target = SceneGraph::new(8);
        let mut fresh = vec![nodes[0]; 4];
        for i in (0..4).rev() {
            let owner = target.spawn(None, Transform::default()).unwrap();
            target
                .insert_component(
                    owner,
                    scene
                        .component::<UiElement>(nodes[i])
                        .unwrap()
                        .unwrap()
                        .clone(),
                )
                .unwrap();
            fresh[i] = owner;
        }
        let resolve = |id: &ObjectId| {
            fresh
                .iter()
                .enumerate()
                .find(|(i, _)| id.0 == format!("owner-{i}"))
                .map(|(_, node)| *node)
        };
        let restored = decode(&bytes, &target, resolve, limits()).unwrap();
        assert_eq!(
            restored.inputs().observations(),
            original.inputs().observations()
        );
        assert_eq!(restored.value().observations, original.value().observations);
        for (id, input) in &restored.value().observations {
            assert!(Arc::ptr_eq(
                &input.as_ref().unwrap().bytes,
                &restored.inputs().observations()[id].as_ref().unwrap().bytes
            ));
        }
        let runs = &restored.value().runs;
        assert!(Arc::ptr_eq(&runs[0].run, &runs[1].run));
        assert!(Arc::ptr_eq(&runs[2].run, &runs[3].run));
        assert!(!Arc::ptr_eq(&runs[0].run, &runs[2].run));
        assert_eq!(
            encode(&restored, |node| identify(&fresh, node), limits()).unwrap(),
            bytes
        );
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [512.; 2], 128).unwrap();
        let snapshot_record = snapshot
            .checkpoint(|node| identify(&nodes, node), 100000)
            .unwrap();
        let mapped = snapshot_record
            .prepare(&target, resolve, 128, 100000)
            .unwrap();
        for i in 0..120 {
            let mut a = snapshot.clone();
            let mut b = mapped.clone();
            for view in [&mut a, &mut b] {
                view.viewport = [512. + i as f32, 512.];
                for element in &mut view.elements {
                    element.descriptor.color[0] = (i % 10) as f32 * 0.1;
                    element.clip.as_mut().unwrap()[2] = 20. + (i % 40) as f32;
                }
            }
            let left = crate::ui_draw::build(&a, &original.value().runs).unwrap();
            let right = crate::ui_draw::build(&b, runs).unwrap();
            assert_eq!(left.len(), right.len());
            for (a, b) in left.iter().zip(&right) {
                assert_eq!(geometry(&a.mesh), geometry(&b.mesh));
                assert_eq!(a.mesh.indices(), b.mesh.indices());
                assert_eq!(identify(&nodes, a.owner), identify(&fresh, b.owner));
                if let (Some(a), Some(b)) = (&a.atlas, &b.atlas) {
                    assert_eq!(a.checkpoint(), b.checkpoint());
                }
            }
        }
        let before = encode(&original, |node| identify(&nodes, node), limits()).unwrap();
        assert!(decode(&bytes, &target, |_| None, limits()).is_err());
        assert!(decode(&bytes, &target, |_| Some(fresh[0]), limits()).is_err());
        assert_eq!(
            encode(&original, |node| identify(&nodes, node), limits()).unwrap(),
            before
        );
    }
    #[test]
    fn retired_visual_owners_restore_as_history_without_reviving_scene_objects() {
        let (temp, mut scene, nodes, original) = fixture();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [512.; 2], 128).unwrap();
        scene.remove_subtree(nodes[0]).unwrap();
        scene.remove_subtree(nodes[2]).unwrap();
        let replacement = scene.spawn(None, Transform::default()).unwrap();
        let mut bindings: Vec<_> = nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (ObjectId(format!("owner-{i}")), *node))
            .collect();
        bindings.push((ObjectId("replacement".into()), replacement));
        let view = voxy_scene::SceneCheckpointView::new(&scene, bindings).unwrap();
        let identify = |node| view.reserved_identity(node).cloned();
        let bytes = encode(&original, identify, limits()).unwrap();
        let layout = snapshot.checkpoint(identify, 100000).unwrap();
        let mut registry = voxy_scene::ComponentRegistry::default();
        voxy_gameplay::register_components(&mut registry).unwrap();
        let policy = voxy_scene::SimulationLimits {
            fixed_step: 0.01,
            max_steps: 4,
            max_behaviors: 4,
            max_commands: 4,
        };
        let simulation = voxy_scene::SceneSimulation::new(&scene, policy).unwrap();
        let saved = simulation
            .checkpoint_view(&view, &registry, 100000)
            .unwrap();
        let (target, _) = saved
            .prepare(
                &registry,
                &voxy_scene::BehaviorCheckpointRegistry::default(),
                policy,
                8,
                100000,
            )
            .unwrap();
        std::fs::remove_dir_all(temp.0.join("source")).unwrap();
        let target_view = target.checkpoint_view();
        assert!(
            decode(
                &bytes,
                &target.graph,
                |id| target.reserved_node(id),
                limits()
            )
            .is_err()
        );
        assert!(
            layout
                .prepare(&target.graph, |id| target.reserved_node(id), 128, 100000)
                .is_err()
        );
        let restored = decode_historical(&bytes, &target_view, limits()).unwrap();
        let accepted = layout
            .prepare_historical(&target_view, 128, 100000)
            .unwrap();
        assert_eq!(
            encode(
                &restored,
                |node| target_view.reserved_identity(node).cloned(),
                limits()
            )
            .unwrap(),
            bytes
        );
        let old = target.reserved_node(&ObjectId("owner-0".into())).unwrap();
        let other = target.reserved_node(&ObjectId("owner-2".into())).unwrap();
        assert_ne!(old, other);
        assert!(target.graph.local(old).is_err());
        assert!(target.resolve(&ObjectId("owner-0".into())).is_none());
        let left = crate::ui_draw::build(&snapshot, &original.value().runs).unwrap();
        let right = crate::ui_draw::build(&accepted, &restored.value().runs).unwrap();
        for (a, b) in left.iter().zip(&right) {
            assert_eq!(geometry(&a.mesh), geometry(&b.mesh));
            assert_eq!(a.mesh.indices(), b.mesh.indices());
        }
        assert_eq!(left.len(), right.len());
        assert_eq!(target.graph.len(), 3);
        let mut actions = voxy_gameplay::UiActionHandlers::new(&target.graph, 4, 4, 4);
        assert!(
            actions
                .enqueue(
                    &target.graph,
                    voxy_gameplay::UiActionEvent {
                        owner: old,
                        action: "not-live".into()
                    }
                )
                .is_err()
        );
    }

    fn payload(bytes: &[u8]) -> Wire {
        let start = 56 + u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&bytes[start..]).unwrap()
    }
    #[test]
    fn malformed_payloads_and_tight_policies_reject_without_reinterpreting_accepted_runs() {
        let (_temp, scene, nodes, original) = fixture();
        let bytes = encode(&original, |node| identify(&nodes, node), limits()).unwrap();
        let resolve = |id: &ObjectId| {
            nodes
                .iter()
                .enumerate()
                .find(|(i, _)| id.0 == format!("owner-{i}"))
                .map(|(_, node)| *node)
        };
        for cap in [
            UiTextArchiveLimits {
                max_fonts: 1,
                ..limits()
            },
            UiTextArchiveLimits {
                max_runs: 1,
                ..limits()
            },
            UiTextArchiveLimits {
                max_pixels: 1,
                ..limits()
            },
            UiTextArchiveLimits {
                max_glyphs_per_run: 1,
                ..limits()
            },
            UiTextArchiveLimits {
                max_total_glyphs: 1,
                ..limits()
            },
            UiTextArchiveLimits {
                max_payload_bytes: 1,
                ..limits()
            },
        ] {
            assert!(decode(&bytes, &scene, resolve, cap).is_err());
            assert!(encode(&original, |node| identify(&nodes, node), cap).is_err());
        }
        for n in [0, 7, 55, 56, bytes.len() / 2, bytes.len() - 1] {
            assert!(decode(&bytes[..n], &scene, resolve, limits()).is_err());
        }
        let mut corrupt = bytes.clone();
        let midpoint = corrupt.len() / 2;
        corrupt[midpoint] ^= 1;
        assert!(decode(&corrupt, &scene, resolve, limits()).is_err());
        for mode in 0..8 {
            let mut wire = payload(&bytes);
            match mode {
                0 => wire.version = 2,
                1 => wire.labels[0].run = usize::MAX,
                2 => wire.labels[1].owner = wire.labels[0].owner.clone(),
                3 => wire.runs[0].glyphs[0].origin[0] = f32::NAN.to_bits(),
                4 => wire.runs[0].glyphs[0].cluster = u32::MAX,
                5 => wire.fonts[0].1.bytes.push(0),
                6 => wire.runs.push(wire.runs[0].clone()),
                _ => {
                    wire.labels[0].clip[0] = f32::MAX.to_bits();
                    wire.labels[0].clip[2] = f32::MAX.to_bits();
                }
            }
            let bad = original
                .to_checkpoint_bytes(
                    |_| Ok(serde_json::to_vec(&wire).unwrap()),
                    limits().imported,
                )
                .unwrap();
            assert!(
                decode(&bad, &scene, resolve, limits()).is_err(),
                "accepted malformed case {mode}"
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one archive roundtrip covers legacy, tamper and chosen-size wire cases"
    )]
    fn best_fit_publication_roundtrips_chosen_size_and_legacy_wire_stays_exact() {
        let (temp, mut scene, nodes, legacy) = fixture();
        let legacy_bytes = encode(&legacy, |node| identify(&nodes, node), limits()).unwrap();
        assert!(
            payload(&legacy_bytes)
                .labels
                .iter()
                .all(|label| label.font_size.is_none()),
            "legacy labels must not serialize the new size field"
        );
        assert!(
            legacy
                .value()
                .runs
                .iter()
                .all(|label| label.font_size == 18.0)
        );

        let best_fit = voxy_gameplay::UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        scene.insert_component(nodes[0], best_fit).unwrap();
        let project = AuthoringProject::new(
            &temp.0.join("source"),
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let publication = UiTextPreparation::prepare_import(&scene, &project, [512.; 2]).unwrap();
        let chosen = publication
            .value()
            .runs
            .iter()
            .find(|label| label.owner == nodes[0])
            .unwrap()
            .font_size;
        assert_eq!(chosen, 32.0, "the wide fixture label must pick max_size");
        assert_ne!(chosen, 18.0);

        let bytes = encode(&publication, |node| identify(&nodes, node), limits()).unwrap();
        let wire = payload(&bytes);
        let index = wire
            .labels
            .iter()
            .position(|label| label.owner == ObjectId("owner-0".into()))
            .unwrap();
        assert_eq!(wire.labels[index].font_size, Some(chosen.to_bits()));
        assert_eq!(wire.labels[index].source.size, 18.0_f32.to_bits());

        let resolve = |id: &ObjectId| {
            nodes
                .iter()
                .enumerate()
                .find(|(i, _)| id.0 == format!("owner-{i}"))
                .map(|(_, node)| *node)
        };
        let restored = decode(&bytes, &scene, resolve, limits()).unwrap();
        let restored_label = restored
            .value()
            .runs
            .iter()
            .find(|label| label.owner == nodes[0])
            .unwrap();
        assert_eq!(restored_label.font_size.to_bits(), chosen.to_bits());
        assert_eq!(restored_label.source.size, 18.0);
        assert_eq!(restored_label.run.checkpoint(), {
            publication
                .value()
                .runs
                .iter()
                .find(|label| label.owner == nodes[0])
                .unwrap()
                .run
                .checkpoint()
        });
        assert_eq!(
            encode(&restored, |node| identify(&nodes, node), limits()).unwrap(),
            bytes
        );

        // A wire without font_size restores the authored source.size (legacy).
        let mut legacy_wire: serde_json::Value =
            serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
        legacy_wire["labels"][index]
            .as_object_mut()
            .unwrap()
            .remove("font_size");
        let legacy_bytes_without_size = publication
            .to_checkpoint_bytes(
                |_| Ok(serde_json::to_vec(&legacy_wire).unwrap()),
                limits().imported,
            )
            .unwrap();
        let decoded = decode(&legacy_bytes_without_size, &scene, resolve, limits()).unwrap();
        assert_eq!(
            decoded
                .value()
                .runs
                .iter()
                .find(|label| label.owner == nodes[0])
                .unwrap()
                .font_size,
            18.0
        );

        // Tampered resolved sizes are rejected like any other accepted label.
        for bad in [0.5_f32, 129.0, f32::NAN] {
            let mut bad_wire: serde_json::Value =
                serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
            bad_wire["labels"][index]["font_size"] = serde_json::json!(bad.to_bits());
            let bad_bytes = publication
                .to_checkpoint_bytes(
                    |_| Ok(serde_json::to_vec(&bad_wire).unwrap()),
                    limits().imported,
                )
                .unwrap();
            assert!(
                decode(&bad_bytes, &scene, resolve, limits()).is_err(),
                "font_size {bad} must reject"
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one archive roundtrip covers truncated wire metadata and tamper cases"
    )]
    fn overflow_publication_roundtrips_visible_text_and_tamper_rejects() {
        let (temp, mut scene, nodes, _legacy) = fixture();
        let mut element = scene
            .component::<voxy_gameplay::UiElement>(nodes[0])
            .unwrap()
            .unwrap()
            .clone();
        element.size[0] = 0.12;
        scene.insert_component(nodes[0], element).unwrap();
        let overflow = voxy_gameplay::UiTextOverflow {
            max_lines: 1,
            ellipsis: true,
        };
        scene.insert_component(nodes[0], overflow).unwrap();
        let project = AuthoringProject::new(
            &temp.0.join("source"),
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let publication = UiTextPreparation::prepare_import(&scene, &project, [512.; 2]).unwrap();
        let original = publication
            .value()
            .runs
            .iter()
            .find(|label| label.owner == nodes[0])
            .unwrap();
        assert!(original.truncated);
        assert_eq!(original.line_count, 1);
        assert!(original.visible_text.ends_with('\u{2026}'));
        assert_eq!(original.source.content, "office e\u{301} café");
        assert_ne!(original.visible_text, original.source.content);

        let bytes = encode(&publication, |node| identify(&nodes, node), limits()).unwrap();
        let wire = payload(&bytes);
        let index = wire
            .labels
            .iter()
            .position(|label| label.owner == ObjectId("owner-0".into()))
            .unwrap();
        assert_eq!(wire.labels[index].line_count, Some(1));
        assert_eq!(wire.labels[index].truncated, Some(true));
        assert_eq!(
            wire.labels[index].visible_text.as_deref(),
            Some(original.visible_text.as_str())
        );
        // Non-truncated labels omit all overflow metadata keys.
        assert!(
            wire.labels
                .iter()
                .enumerate()
                .filter(|(at, _)| *at != index)
                .all(|(_, label)| label.line_count.is_none()
                    && label.truncated.is_none()
                    && label.visible_text.is_none())
        );

        let resolve = |id: &ObjectId| {
            nodes
                .iter()
                .enumerate()
                .find(|(i, _)| id.0 == format!("owner-{i}"))
                .map(|(_, node)| *node)
        };
        let restored = decode(&bytes, &scene, resolve, limits()).unwrap();
        let restored_label = restored
            .value()
            .runs
            .iter()
            .find(|label| label.owner == nodes[0])
            .unwrap();
        assert!(restored_label.truncated);
        assert_eq!(restored_label.line_count, original.line_count);
        assert_eq!(restored_label.visible_text, original.visible_text);
        assert_eq!(restored_label.run.checkpoint(), original.run.checkpoint());
        assert_eq!(
            encode(&restored, |node| identify(&nodes, node), limits()).unwrap(),
            bytes
        );

        // Tampered overflow metadata is rejected like any accepted label.
        for mode in 0..5 {
            let mut bad_wire: serde_json::Value =
                serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
            match mode {
                0 => bad_wire["labels"][index]["line_count"] = serde_json::json!(0),
                1 => bad_wire["labels"][index]["line_count"] = serde_json::json!(17),
                2 => {
                    bad_wire["labels"][index]
                        .as_object_mut()
                        .unwrap()
                        .remove("line_count");
                }
                3 => {
                    bad_wire["labels"][index]
                        .as_object_mut()
                        .unwrap()
                        .remove("visible_text");
                }
                _ => bad_wire["labels"][index]["visible_text"] = serde_json::json!(""),
            }
            let bad_bytes = publication
                .to_checkpoint_bytes(
                    |_| Ok(serde_json::to_vec(&bad_wire).unwrap()),
                    limits().imported,
                )
                .unwrap();
            assert!(
                decode(&bad_bytes, &scene, resolve, limits()).is_err(),
                "tampered overflow metadata mode {mode} must reject"
            );
        }
        // A non-truncated label carrying overflow metadata is rejected too.
        let mut bad_wire: serde_json::Value =
            serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
        let clean = (0..wire.labels.len()).find(|at| *at != index).unwrap();
        bad_wire["labels"][clean]["line_count"] = serde_json::json!(1);
        let bad_bytes = publication
            .to_checkpoint_bytes(
                |_| Ok(serde_json::to_vec(&bad_wire).unwrap()),
                limits().imported,
            )
            .unwrap();
        assert!(decode(&bad_bytes, &scene, resolve, limits()).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one archive roundtrip covers mixed line wire, legacy wire and tamper cases"
    )]
    fn sized_rich_text_publication_roundtrips_mixed_lines_and_legacy_wire_stays_exact() {
        let (temp, mut scene, nodes, legacy) = fixture();
        let legacy_bytes = encode(&legacy, |node| identify(&nodes, node), limits()).unwrap();
        let legacy_wire = payload(&legacy_bytes);
        assert!(
            legacy_wire.runs.iter().all(|run| run.lines.is_empty()),
            "legacy runs must not serialize mixed-size line metrics"
        );
        assert!(
            legacy_wire
                .runs
                .iter()
                .flat_map(|run| &run.glyphs)
                .all(|glyph| glyph.line.is_none()),
            "legacy glyphs must not serialize a line index"
        );

        scene
            .insert_component(nodes[0], voxy_gameplay::UiRichText {})
            .unwrap();
        scene
            .component_mut::<voxy_gameplay::UiElement>(nodes[0])
            .unwrap()
            .unwrap()
            .text
            .as_mut()
            .unwrap()
            .content = "<size=40>B</size>ig <u>word</u>".into();
        let project = AuthoringProject::new(
            &temp.0.join("source"),
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let publication = UiTextPreparation::prepare_import(&scene, &project, [512.; 2]).unwrap();
        let original = publication
            .value()
            .runs
            .iter()
            .find(|label| label.owner == nodes[0])
            .unwrap();
        assert!(
            !original.run.lines().is_empty(),
            "the size span must produce mixed-size line metrics"
        );
        assert!(original.run.glyphs().iter().any(|glyph| glyph.line == 0));

        let bytes = encode(&publication, |node| identify(&nodes, node), limits()).unwrap();
        let wire = payload(&bytes);
        let index = wire
            .labels
            .iter()
            .position(|label| label.owner == ObjectId("owner-0".into()))
            .unwrap();
        let run_index = wire.labels[index].run;
        assert!(!wire.runs[run_index].lines.is_empty());
        assert!(
            wire.runs[run_index]
                .glyphs
                .iter()
                .all(|glyph| glyph.line.is_some()),
            "mixed-size glyphs carry their line index"
        );
        let legacy_index = wire
            .labels
            .iter()
            .find(|label| label.owner == ObjectId("owner-3".into()))
            .unwrap()
            .run;
        assert!(wire.runs[legacy_index].lines.is_empty());
        assert!(
            wire.runs[legacy_index]
                .glyphs
                .iter()
                .all(|glyph| glyph.line.is_none())
        );

        let resolve = |id: &ObjectId| {
            nodes
                .iter()
                .enumerate()
                .find(|(i, _)| id.0 == format!("owner-{i}"))
                .map(|(_, node)| *node)
        };
        let restored = decode(&bytes, &scene, resolve, limits()).unwrap();
        let restored_label = restored
            .value()
            .runs
            .iter()
            .find(|label| label.owner == nodes[0])
            .unwrap();
        assert_eq!(restored_label.run.lines(), original.run.lines());
        assert_eq!(restored_label.run.glyphs(), original.run.glyphs());
        assert_eq!(restored_label.line_count, original.line_count);
        assert_eq!(restored_label.visible_text, original.visible_text);
        assert_eq!(restored_label.font_size, original.font_size);
        assert_eq!(
            encode(&restored, |node| identify(&nodes, node), limits()).unwrap(),
            bytes
        );

        // A mixed-size glyph without its line index is rejected.
        let mut bad_wire: serde_json::Value =
            serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
        bad_wire["runs"][run_index]["glyphs"][0]
            .as_object_mut()
            .unwrap()
            .remove("line");
        let bad_bytes = publication
            .to_checkpoint_bytes(
                |_| Ok(serde_json::to_vec(&bad_wire).unwrap()),
                limits().imported,
            )
            .unwrap();
        assert!(decode(&bad_bytes, &scene, resolve, limits()).is_err());

        // Invalid line metrics reject.
        for (field, value) in [
            ("size", 0u32),
            ("height", 0u32),
            ("baseline", f32::NAN.to_bits()),
        ] {
            let mut bad_wire: serde_json::Value =
                serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
            bad_wire["runs"][run_index]["lines"][0][field] = serde_json::json!(value);
            let bad_bytes = publication
                .to_checkpoint_bytes(
                    |_| Ok(serde_json::to_vec(&bad_wire).unwrap()),
                    limits().imported,
                )
                .unwrap();
            assert!(
                decode(&bad_bytes, &scene, resolve, limits()).is_err(),
                "bad line {field} must reject"
            );
        }
        // An out-of-range glyph line index rejects.
        let mut bad_wire: serde_json::Value =
            serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
        bad_wire["runs"][run_index]["glyphs"][0]["line"] = serde_json::json!(99u32);
        let bad_bytes = publication
            .to_checkpoint_bytes(
                |_| Ok(serde_json::to_vec(&bad_wire).unwrap()),
                limits().imported,
            )
            .unwrap();
        assert!(decode(&bad_bytes, &scene, resolve, limits()).is_err());
    }

    #[test]
    fn multiline_editable_publication_roundtrips_row_geometry() {
        let (temp, mut scene, nodes, _legacy) = fixture();
        let owner = nodes[0];
        let mut element = scene
            .component::<voxy_gameplay::UiElement>(owner)
            .unwrap()
            .unwrap()
            .clone();
        element.size = [0.45, 1.0];
        element.text.as_mut().unwrap().content = "ab\ncd".into();
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextInput {
                    text: "ab\ncd".into(),
                    max_bytes: 64,
                    line_type: voxy_gameplay::UiTextInputLineType::MultiLineNewline,
                    ..Default::default()
                },
            )
            .unwrap();
        let project = AuthoringProject::new(
            &temp.0.join("source"),
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let publication = UiTextPreparation::prepare_import(&scene, &project, [512.; 2]).unwrap();
        let original = publication
            .value()
            .runs
            .iter()
            .find(|label| label.owner == owner)
            .unwrap();
        let original_layout = original
            .run
            .editable_layout()
            .expect("multiline editable layout")
            .clone();
        assert_eq!(original.line_count, original_layout.lines.len());
        assert!(original_layout.lines.len() >= 2);
        let bytes = encode(&publication, |node| identify(&nodes, node), limits()).unwrap();
        let wire = payload(&bytes);
        let run_index = wire
            .runs
            .iter()
            .position(|run| run.editable.is_some())
            .expect("multiline run keeps its editable row wire");
        assert_eq!(
            wire.runs[run_index].editable.as_ref().unwrap().lines.len(),
            original_layout.lines.len()
        );
        // Every other run in the fixture is a legacy static label without the
        // editable sidecar, so its wire stays byte-identical to before.
        assert!(
            wire.runs
                .iter()
                .enumerate()
                .all(|(index, run)| index == run_index || run.editable.is_none())
        );
        let resolve = |id: &ObjectId| {
            nodes
                .iter()
                .enumerate()
                .find(|(i, _)| id.0 == format!("owner-{i}"))
                .map(|(_, node)| *node)
        };
        let restored = decode(&bytes, &scene, resolve, limits()).unwrap();
        let restored_label = restored
            .value()
            .runs
            .iter()
            .find(|label| label.owner == owner)
            .unwrap();
        assert_eq!(restored_label.run.editable_layout(), Some(&original_layout));
        assert_eq!(restored_label.line_count, original.line_count);
        assert_eq!(restored_label.visible_text, original.visible_text);
        assert_eq!(restored_label.run.checkpoint(), original.run.checkpoint());
        assert_eq!(
            encode(&restored, |node| identify(&nodes, node), limits()).unwrap(),
            bytes
        );
        // A tampered boundary x rejects on restore through checkpoint validation.
        let mut bad_wire: serde_json::Value =
            serde_json::from_slice(&serde_json::to_vec(&wire).unwrap()).unwrap();
        bad_wire["runs"][run_index]["editable"]["lines"][0]["boundaries"][0][1] =
            serde_json::json!(f32::NAN.to_bits());
        let bad_bytes = publication
            .to_checkpoint_bytes(
                |_| Ok(serde_json::to_vec(&bad_wire).unwrap()),
                limits().imported,
            )
            .unwrap();
        assert!(decode(&bad_bytes, &scene, resolve, limits()).is_err());
    }
}
