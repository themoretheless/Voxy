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
    let view_count = views.len().max(1) as u32;
    let cell_width = width / view_count;
    let cell_height = (cell_width * height / width).max(1);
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
        "VOXY HAIR GALLERY",
        SHEET_TITLE,
        2,
    );
    let subtitle = format!(
        "{} PRESETS - {} VIEWS - {}X{} OFFSCREEN - PHOTOREAL HAIR BSDF",
        rows.len(),
        views.len(),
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
