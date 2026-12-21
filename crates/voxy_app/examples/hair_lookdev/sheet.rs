//! Deterministic bitmap text and contact/preset sheet composition for the hair gallery.
//!
//! Kept in a submodule so `hair_gallery.rs` stays within the 1500-line file budget.
//! The 5x7 font is built in; no external font or image dependency is required.

/// Muted label colour shared with the gallery contact sheet.
pub(super) const FONT_GLYPHS: &[(char, [u8; 7])] = &[
    (
        'A',
        [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'B',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
    ),
    (
        'C',
        [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
    ),
    (
        'D',
        [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
    ),
    (
        'E',
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
    ),
    (
        'F',
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
    ),
    (
        'G',
        [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
    ),
    (
        'H',
        [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'I',
        [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
    ),
    (
        'J',
        [
            0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
    ),
    (
        'K',
        [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        'L',
        [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
    ),
    (
        'M',
        [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'N',
        [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'O',
        [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        'P',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
    ),
    (
        'Q',
        [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
    ),
    (
        'R',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        'S',
        [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
    ),
    (
        'T',
        [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
    ),
    (
        'U',
        [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        'V',
        [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
    ),
    (
        'W',
        [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
    ),
    (
        'X',
        [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
    ),
    (
        'Y',
        [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
    ),
    (
        'Z',
        [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
    ),
    (
        '0',
        [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
    ),
    (
        '1',
        [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
    ),
    (
        '2',
        [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
    ),
    (
        '3',
        [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
    ),
    (
        '4',
        [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
    ),
    (
        '5',
        [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
    ),
    (
        '6',
        [
            0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        '7',
        [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
    ),
    (
        '8',
        [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        '9',
        [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
        ],
    ),
    (
        '-',
        [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
    ),
    (
        '_',
        [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111,
        ],
    ),
    (
        '.',
        [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
    ),
    (
        '/',
        [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
    ),
    (
        ':',
        [
            0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000,
        ],
    ),
    (
        '=',
        [
            0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000,
        ],
    ),
    (
        '(',
        [
            0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010,
        ],
    ),
    (
        ')',
        [
            0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000,
        ],
    ),
    (' ', [0; 7]),
];

fn glyph(character: char) -> [u8; 7] {
    let upper = character.to_ascii_uppercase();
    FONT_GLYPHS
        .iter()
        .find(|(candidate, _)| *candidate == upper)
        .map_or(FONT_GLYPHS[FONT_GLYPHS.len() - 1].1, |(_, rows)| *rows)
}

fn draw_text(
    image: &mut [u8],
    size: [u32; 2],
    origin: [i32; 2],
    text: &str,
    color: [u8; 3],
    scale: u32,
) {
    let [width, height] = size;
    let [origin_x, origin_y] = origin;
    let mut cursor_x = origin_x;
    for character in text.chars() {
        let rows = glyph(character);
        for (row_index, row) in rows.iter().enumerate() {
            for column in 0..5u32 {
                if row & (1 << (4 - column)) == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let x = cursor_x + (column * scale + dx) as i32;
                        let y = origin_y + (row_index as u32 * scale + dy) as i32;
                        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                            continue;
                        }
                        let index = ((y as u32 * width + x as u32) * 3) as usize;
                        image[index..index + 3].copy_from_slice(&color);
                    }
                }
            }
        }
        cursor_x += 6 * scale as i32;
    }
}

const SHEET_BACKGROUND: [u8; 3] = [18, 21, 26];
const SHEET_LINE: [u8; 3] = [44, 50, 60];
const SHEET_TITLE: [u8; 3] = [224, 176, 122];
const SHEET_TEXT: [u8; 3] = [226, 232, 240];
const SHEET_MUTED: [u8; 3] = [154, 167, 184];

/// One contact-sheet row: preset label plus one downscaled RGB frame per view.
pub(super) struct ContactRow {
    pub label: String,
    pub thumbs: Vec<Vec<u8>>,
}

fn blit_rgb(
    sheet: &mut [u8],
    sheet_width: u32,
    thumb: &[u8],
    thumb_width: u32,
    thumb_height: u32,
    x: u32,
    y: u32,
) {
    for row in 0..thumb_height {
        let destination = (((y + row) * sheet_width + x) * 3) as usize;
        let source = (row * thumb_width * 3) as usize;
        sheet[destination..destination + (thumb_width * 3) as usize]
            .copy_from_slice(&thumb[source..source + (thumb_width * 3) as usize]);
    }
}

pub(super) fn compose_contact_sheet(
    rows: &[ContactRow],
    views: &[String],
    width: u32,
    height: u32,
) -> (Vec<u8>, u32, u32) {
    compose_contact_sheet_labelled(rows, views, width, height, "VOXY HAIR GALLERY", "VIEWS")
}

/// Motion contact sheet: rows = presets, columns = motion phases; each cell is
/// a 2x2 composite (front/side/back/close-up) at 480x270 inside a 1920-wide
/// sheet (240x135 per view), so all presets x phases x views stay compact.
#[allow(dead_code)]
pub(super) fn compose_motion_contact_sheet(
    rows: &[ContactRow],
    phases: &[String],
    width: u32,
    height: u32,
) -> (Vec<u8>, u32, u32) {
    compose_contact_sheet_labelled(
        rows,
        phases,
        width,
        height,
        "VOXY HAIR MOTION",
        "PHASES (4 VIEWS EACH)",
    )
}

fn compose_contact_sheet_labelled(
    rows: &[ContactRow],
    views: &[String],
    width: u32,
    height: u32,
    title: &str,
    unit: &str,
) -> (Vec<u8>, u32, u32) {
    let view_count = views.len().max(1) as u32;
    // Keep cells even so motion 2x2 view composites (half-size cells) line up
    // exactly; standard 1920x1080 inputs are unaffected (480x270 cells).
    let cell_width = (width / view_count) & !1;
    let cell_height = ((cell_width * height / width).max(1)) & !1;
    let label_height = 26u32;
    let header_height = 70u32;
    let sheet_height = header_height + rows.len() as u32 * (label_height + cell_height);
    let mut sheet = vec![0u8; (width * sheet_height * 3) as usize];
    for pixel in sheet.chunks_exact_mut(3) {
        pixel.copy_from_slice(&SHEET_BACKGROUND);
    }
    draw_text(
        &mut sheet,
        [width, sheet_height],
        [16, 8],
        title,
        SHEET_TITLE,
        2,
    );
    // Row count is omitted so shard contact sheets stack under one header.
    let subtitle = format!(
        "{} {} - {}X{} OFFSCREEN - PHOTOREAL HAIR BSDF",
        views.len(),
        unit,
        width,
        height
    );
    draw_text(
        &mut sheet,
        [width, sheet_height],
        [16, 26],
        &subtitle,
        SHEET_MUTED,
        1,
    );
    for (column, view) in views.iter().enumerate() {
        let label = view.to_uppercase();
        let text_width = label.chars().count() as u32 * 6 * 2;
        let x = column as u32 * cell_width + cell_width.saturating_sub(text_width) / 2;
        draw_text(
            &mut sheet,
            [width, sheet_height],
            [x as i32, 46],
            &label,
            SHEET_MUTED,
            2,
        );
    }
    for (row_index, row) in rows.iter().enumerate() {
        let row_top = header_height + row_index as u32 * (label_height + cell_height);
        draw_text(
            &mut sheet,
            [width, sheet_height],
            [12, (row_top + 7) as i32],
            &row.label,
            SHEET_TEXT,
            2,
        );
        for column in 0..view_count {
            let cell_x = column * cell_width;
            let cell_y = row_top + label_height;
            if let Some(thumb) = row.thumbs.get(column as usize) {
                blit_rgb(
                    &mut sheet,
                    width,
                    thumb,
                    cell_width,
                    cell_height,
                    cell_x,
                    cell_y,
                );
            }
            for line_y in cell_y..(cell_y + cell_height).min(sheet_height) {
                for line_x in 0..2u32.min(cell_width) {
                    let x = cell_x + line_x;
                    if x < width {
                        let index = ((line_y * width + x) * 3) as usize;
                        sheet[index..index + 3].copy_from_slice(&SHEET_LINE);
                    }
                }
            }
            if cell_y > 0 {
                let y = cell_y - 1;
                for x in cell_x..(cell_x + cell_width).min(width) {
                    let index = ((y * width + x) * 3) as usize;
                    sheet[index..index + 3].copy_from_slice(&SHEET_LINE);
                }
            }
        }
    }
    (sheet, width, sheet_height)
}

#[allow(dead_code)]
pub(super) fn compose_preset_sheet(
    cells: &[Vec<u8>],
    views: &[String],
    cell_width: u32,
    cell_height: u32,
    columns: usize,
) -> (Vec<u8>, u32, u32) {
    let columns = columns.max(1) as u32;
    let rows = (cells.len() as u32).div_ceil(columns).max(1);
    let width = columns * cell_width;
    let height = rows * cell_height;
    let mut sheet = vec![0u8; (width * height * 3) as usize];
    for (index, cell) in cells.iter().enumerate() {
        let column = index as u32 % columns;
        let row = index as u32 / columns;
        let x = column * cell_width;
        let y = row * cell_height;
        for line in 0..cell_height {
            let destination = (((y + line) * width + x) * 3) as usize;
            let source = (line * cell_width * 3) as usize;
            sheet[destination..destination + (cell_width * 3) as usize]
                .copy_from_slice(&cell[source..source + (cell_width * 3) as usize]);
        }
        if let Some(view) = views.get(index) {
            let label = view.to_uppercase();
            draw_text(
                &mut sheet,
                [width, height],
                [(x + 10) as i32, (y + 10) as i32],
                &label,
                SHEET_MUTED,
                2,
            );
        }
    }
    (sheet, width, height)
}

/// Per-preset motion strip: rows = views (front/side/back/close-up), columns =
/// motion phases, 240x135 cells plus a 78 px label column and 26 px header
/// (1038x566 for 4 phases / 4 views). `phase_views[phase][view]` are RGB cells.
#[allow(dead_code)]
pub(super) fn compose_motion_strip(
    phase_views: &[Vec<Vec<u8>>],
    view_names: &[String],
    phase_labels: &[String],
    cell_width: u32,
    cell_height: u32,
) -> (Vec<u8>, u32, u32) {
    let phases = phase_views.len().max(1);
    let views = view_names.len().max(1);
    let label_width = 78u32;
    let header_height = 26u32;
    let width = label_width + phases as u32 * cell_width;
    let height = header_height + views as u32 * cell_height;
    let mut sheet = vec![0u8; (width * height * 3) as usize];
    for pixel in sheet.chunks_exact_mut(3) {
        pixel.copy_from_slice(&SHEET_BACKGROUND);
    }
    for (phase_index, label) in phase_labels.iter().take(phases).enumerate() {
        let x = label_width + phase_index as u32 * cell_width + 8;
        draw_text(
            &mut sheet,
            [width, height],
            [x as i32, 7],
            &label.to_uppercase(),
            SHEET_MUTED,
            2,
        );
    }
    for (view_index, view) in view_names.iter().take(views).enumerate() {
        let row_top = header_height + view_index as u32 * cell_height;
        draw_text(
            &mut sheet,
            [width, height],
            [6, (row_top + 8) as i32],
            &view.to_uppercase(),
            SHEET_TEXT,
            1,
        );
        for phase_index in 0..phases {
            let cell_x = label_width + phase_index as u32 * cell_width;
            if let Some(thumb) = phase_views
                .get(phase_index)
                .and_then(|views| views.get(view_index))
            {
                blit_rgb(
                    &mut sheet,
                    width,
                    thumb,
                    cell_width,
                    cell_height,
                    cell_x,
                    row_top,
                );
            }
            for line_y in row_top..(row_top + cell_height).min(height) {
                for line_x in [cell_x, cell_x + cell_width - 1] {
                    if line_x < width {
                        let index = ((line_y * width + line_x) * 3) as usize;
                        sheet[index..index + 3].copy_from_slice(&SHEET_LINE);
                    }
                }
            }
        }
        let y = row_top.saturating_sub(1);
        for x in 0..width {
            let index = ((y * width + x) * 3) as usize;
            sheet[index..index + 3].copy_from_slice(&SHEET_LINE);
        }
    }
    (sheet, width, height)
}

// ---------------------------------------------------------------------------
// Task-195 look-dev additions: A/B sheet, reference boards and JPEG output.
// ---------------------------------------------------------------------------

/// Minimal area-average RGB resize used for thumbnails and reference panels.
pub(super) fn scale_rgb(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let (sw, sh, dw, dh) = (
        sw.max(1) as usize,
        sh.max(1) as usize,
        dw.max(1) as usize,
        dh.max(1) as usize,
    );
    let mut out = vec![0u8; dw * dh * 3];
    for dy in 0..dh {
        let y0 = dy * sh / dh;
        let y1 = ((dy + 1) * sh / dh).max(y0 + 1).min(sh);
        for dx in 0..dw {
            let x0 = dx * sw / dw;
            let x1 = ((dx + 1) * sw / dw).max(x0 + 1).min(sw);
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let s = (y * sw + x) * 3;
                    sum[0] += u32::from(src[s]);
                    sum[1] += u32::from(src[s + 1]);
                    sum[2] += u32::from(src[s + 2]);
                    n += 1;
                }
            }
            let d = (dy * dw + dx) * 3;
            for c in 0..3 {
                out[d + c] = ((sum[c] + n / 2) / n.max(1)) as u8;
            }
        }
    }
    out
}

/// Writes an RGB8 JPEG at the requested quality (image/jpeg codec is already
/// enabled by `voxy_render`/`voxy_model` in this workspace).
pub(super) fn write_jpeg_rgb(
    path: &std::path::Path,
    rgb: &[u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut writer = std::io::BufWriter::new(file);
    let mut encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, quality.clamp(1, 100));
    encoder
        .encode(rgb, width, height, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

/// A/B sheet: rows = presets, columns = views; cells are RGB thumbnails already
/// in display order (e.g. flat back, studio back, flat closeup, studio closeup).
pub(super) fn compose_ab_sheet(
    rows: &[ContactRow],
    columns: &[String],
    width: u32,
    height: u32,
) -> (Vec<u8>, u32, u32) {
    compose_contact_sheet_labelled(
        rows,
        columns,
        width,
        height,
        "STUDIO LOOK-DEV A/B",
        "FLAT GREY / STUDIO POST PAIRS",
    )
}

fn fit_in(src: &[u8], sw: u32, sh: u32, max_w: u32, max_h: u32) -> (Vec<u8>, u32, u32) {
    let scale = (max_w as f32 / sw.max(1) as f32).min(max_h as f32 / sh.max(1) as f32);
    let dw = ((sw as f32 * scale).round() as u32).max(1);
    let dh = ((sh as f32 * scale).round() as u32).max(1);
    (scale_rgb(src, sw, sh, dw, dh), dw, dh)
}

fn blit_rgb_at(sheet: &mut [u8], sheet_width: u32, thumb: &[u8], tw: u32, th: u32, x: u32, y: u32) {
    blit_rgb(sheet, sheet_width, thumb, tw, th, x, y);
}

/// Side-by-side reference board: left = studio render (one specific frame),
/// right = a licensed reference photograph. Both panels are letterboxed into
/// fixed boxes; captions carry the frame/reference identity and the explicit
/// "not a calibrated match" mismatch note. No compositing of reference pixels
/// onto the render is performed.
#[expect(clippy::too_many_arguments, reason = "explicit board layout inputs")]
pub(super) fn compose_reference_board(
    render: &[u8],
    render_w: u32,
    render_h: u32,
    reference: &[u8],
    reference_w: u32,
    reference_h: u32,
    title: &str,
    render_caption: &str,
    reference_caption: &str,
    note: &str,
) -> (Vec<u8>, u32, u32) {
    let width = 1600u32;
    let panel_w = 760u32;
    let panel_h = 720u32;
    let header = 64u32;
    let caption_y = header + panel_h + 14;
    let note_y = caption_y + 46;
    let height = note_y + 54;
    let mut sheet = vec![0u8; (width * height * 3) as usize];
    for pixel in sheet.chunks_exact_mut(3) {
        pixel.copy_from_slice(&SHEET_BACKGROUND);
    }
    draw_text(&mut sheet, [width, height], [16, 8], title, SHEET_TITLE, 2);
    draw_text(
        &mut sheet,
        [width, height],
        [16, 34],
        "VOXY STUDIO LOOK-DEV - SIDE-BY-SIDE REFERENCE (NOT A CALIBRATED MATCH)",
        SHEET_MUTED,
        1,
    );
    let panels = [
        (18u32, render, render_w, render_h),
        (width - 18 - panel_w, reference, reference_w, reference_h),
    ];
    for (px, src, sw, sh) in panels {
        for y in 0..panel_h {
            let dst = (((header + y) * width + px) * 3) as usize;
            for x in 0..panel_w {
                let d = dst + x as usize * 3;
                sheet[d] = 10;
                sheet[d + 1] = 12;
                sheet[d + 2] = 15;
            }
        }
        let (thumb, tw, th) = fit_in(src, sw, sh, panel_w - 8, panel_h - 8);
        let tx = px + (panel_w - tw) / 2;
        let ty = header + (panel_h - th) / 2;
        blit_rgb_at(&mut sheet, width, &thumb, tw, th, tx, ty);
    }
    let right = width - 18 - panel_w;
    draw_text(
        &mut sheet,
        [width, height],
        [18, caption_y as i32],
        render_caption,
        SHEET_TEXT,
        1,
    );
    draw_text(
        &mut sheet,
        [width, height],
        [right as i32, caption_y as i32],
        reference_caption,
        SHEET_TEXT,
        1,
    );
    draw_text(
        &mut sheet,
        [width, height],
        [18, note_y as i32],
        note,
        SHEET_MUTED,
        1,
    );
    (sheet, width, height)
}

/// Before/after sheet: round-35 portrait post (v2) vs round-36 depth-DOF post (v3)
/// for the same frames (back, closeup) and presets.
pub(super) fn compose_v30v31_sheet(
    rows: &[ContactRow],
    columns: &[String],
    width: u32,
    height: u32,
) -> (Vec<u8>, u32, u32) {
    compose_contact_sheet_labelled(
        rows,
        columns,
        width,
        height,
        "STUDIO LOOK-DEV V30 -> V31",
        "ROUND 63 V30 / ROUND 64 V31 (SHADER-ONLY RESIDUAL-GUARD TRIM: WISP-BAND + GLINT MICRO-TRIM) SOURCE-CHANGE PAIRS — JPEG-DOMAIN, NOT A POST A/B",
    )
}

/// Round-39 crown macro sheet: 2 crown presets (rows) x 1 view (`macro-crown`).
pub(super) fn compose_crown_sheet(
    rows: &[ContactRow],
    columns: &[String],
    width: u32,
    height: u32,
) -> (Vec<u8>, u32, u32) {
    compose_contact_sheet_labelled(
        rows,
        columns,
        width,
        height,
        "STUDIO LOOK-DEV V8 — CROWN MACRO VIEWS",
        "SLEEK-LONG + BUBBLE-PONYTAIL — HEAD-INCLUDED TOP VIEW OF THE CROWN/WHORL PATCHES",
    )
}

/// Round-41 hairline macro sheet: 3 presets x 1 view (`macro-hairline`), one row.
pub(super) fn compose_hairline_sheet(
    rows: &[ContactRow],
    columns: &[String],
    width: u32,
    height: u32,
) -> (Vec<u8>, u32, u32) {
    compose_contact_sheet_labelled(
        rows,
        columns,
        width,
        height,
        "STUDIO LOOK-DEV V8 — HAIRLINE MACRO VIEWS",
        "WOLF-CUT + CHIGNON + HIGH-PONYTAIL — HEAD-INCLUDED FRONT HAIRLINE/TEMPLE CLOSE-UP (BABY HAIRS / PINK BAND / SILHOUETTE)",
    )
}

/// Round-37 macro contact sheet: 5 macro presets (rows) x 3 macro views.
pub(super) fn compose_macro_sheet(
    rows: &[ContactRow],
    columns: &[String],
    width: u32,
    height: u32,
) -> (Vec<u8>, u32, u32) {
    compose_contact_sheet_labelled(
        rows,
        columns,
        width,
        height,
        "STUDIO LOOK-DEV V4 — MACRO HAIR CLOSEUPS",
        "5 PRESETS x 3 MACRO VIEWS — HAIR-ONLY PLAIT/STRAND + ENDS, HEAD-INCLUDED PARTING/STUBBLE",
    )
}
