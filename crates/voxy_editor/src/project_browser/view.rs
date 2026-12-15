//! The project browser draws the actual sample scenes, captured by voxy_player.
use super::{Choice, Projects, Template};
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

pub(super) const BG: Color32 = Color32::from_rgb(19, 22, 26);
pub(super) const BORDER: Color32 = Color32::from_rgb(58, 65, 73);
pub(super) const PANEL: Color32 = Color32::from_rgb(31, 36, 42);
pub(super) const TEXT: Color32 = Color32::from_rgb(241, 244, 248);
pub(super) const MUTED: Color32 = Color32::from_rgb(161, 172, 185);
pub(super) const MINT: Color32 = Color32::from_rgb(110, 234, 194);
pub(super) const DARK: Color32 = Color32::from_rgb(13, 38, 32);

pub(super) fn label(painter: &Painter, at: Pos2, size: f32, text: &str, color: Color32) {
    painter.text(
        at,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(size),
        color,
    );
}

pub(super) fn cube(painter: &Painter, center: Pos2, r: f32, solid: bool) {
    let offsets = [
        (-0.87, -0.5),
        (0., -1.),
        (0.87, -0.5),
        (0.87, 0.5),
        (0., 1.),
        (-0.87, 0.5),
    ];
    let p = offsets.map(|(x, y)| center + vec2(x, y) * r);
    let faces = [
        ([center, p[0], p[1], p[2]], MINT),
        ([center, p[4], p[5], p[0]], Color32::from_rgb(46, 153, 139)),
        ([center, p[2], p[3], p[4]], Color32::from_rgb(69, 197, 165)),
    ];
    for (vertices, color) in faces {
        let (fill, line) = if solid {
            (color, Stroke::new(1.2, BG))
        } else {
            (color.gamma_multiply(0.11), Stroke::new(1.35, MINT))
        };
        painter.add(Shape::convex_polygon(vertices.into(), fill, line));
    }
}

fn blueprint(painter: &Painter, rect: Rect) {
    let painter = painter.with_clip_rect(rect);
    let c = rect.center();
    painter.rect_filled(rect, 0, Color32::from_rgb(21, 40, 42));
    for i in -10..=10 {
        for slope in [-0.5, 0.5] {
            let start = c + vec2(0., i as f32 * 14.);
            let d = vec2(rect.width(), rect.width() * slope);
            painter.line_segment(
                [start - d, start + d],
                Stroke::new(0.8, Color32::from_rgb(39, 61, 63)),
            );
        }
    }
    cube(&painter, c, 0.255 * rect.height(), false);
}

pub(super) fn button(ui: &mut Ui, rect: Rect, text: &str, primary: bool) -> bool {
    let (fill, color, stroke) = if primary {
        (MINT, DARK, Stroke::NONE)
    } else {
        (PANEL, TEXT, Stroke::new(1., BORDER))
    };
    let text = egui::RichText::new(text).size(15.).color(color).strong();
    ui.put(
        rect,
        egui::Button::new(text)
            .min_size(rect.size())
            .fill(fill)
            .stroke(stroke)
            .corner_radius(7),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

fn template_card(ui: &Ui, rect: Rect, id: usize, projects: &Projects) -> bool {
    let response = ui
        .interact(
            rect,
            ui.make_persistent_id(("template", id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let selected = projects.selected == id;
    let active = response.hovered() || response.has_focus();
    let p = ui.painter();
    let line = if selected {
        MINT
    } else if active {
        MUTED
    } else {
        BORDER
    };
    let bg = if selected {
        Color32::from_rgb(30, 52, 50)
    } else {
        PANEL
    };
    p.rect_filled(rect, 9, bg);
    let cover = Rect::from_min_max(rect.min + vec2(5., 5.), rect.right_bottom() - vec2(5., 60.));
    let (title, kind) = if id == 0 {
        blueprint(p, cover);
        ("Blank scene", "Empty project")
    } else {
        let template = Template::ALL[id - 1];
        p.image(
            projects.images[id - 1].id(),
            cover,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        (
            template.title(),
            match template {
                Template::SkyRelay => "3D platformer",
                Template::RiverRun => "Voxel adventure",
                Template::Atelier => "Interactive gallery",
            },
        )
    };
    p.rect_stroke(
        rect,
        9,
        Stroke::new(if selected { 2. } else { 1. }, line),
        StrokeKind::Inside,
    );
    label(p, rect.left_bottom() + vec2(15., -38.), 17., title, TEXT);
    label(p, rect.left_bottom() + vec2(15., -18.), 13., kind, MUTED);
    if selected {
        let c = rect.right_bottom() - vec2(22., 32.);
        p.circle_filled(c, 9., MINT);
        p.add(Shape::line(
            vec![c + vec2(-4., 0.), c + vec2(-1., 3.), c + vec2(4., -3.)],
            Stroke::new(1.8, DARK),
        ));
    }
    response.clicked()
}

pub(super) fn draw(projects: &mut Projects, ui: &mut Ui) -> Option<Choice> {
    let mut choice = None;
    let whole = ui.max_rect();
    let w = (whole.width() - 80.).clamp(700., 1030.);
    let x = whole.center().x - w / 2.;
    let padding = 14.;
    let card_w = (w - padding * 3.) / 4.;
    let card_h = (card_w - 10.) * 9. / 16. + 65.;
    let y = whole.center().y - card_h.midpoint(398.);
    let r = |dx, dy, width, height| Rect::from_min_size(pos2(x + dx, y + dy), vec2(width, height));
    let p = ui.painter().clone();
    p.rect_filled(whole, 0, BG);
    cube(&p, pos2(x + 16., y + 20.), 18., true);
    label(&p, pos2(x + 44., y + 19.), 25., "Voxy", TEXT);
    label(&p, pos2(x + 112., y + 21.), 14., "Engine", MUTED);
    if button(ui, r(w - 288., 1., 129., 38.), "Rust game…", false) {
        choice = Some(Choice::Rust);
    }
    let open = button(ui, r(w - 149., 1., 149., 38.), "Open project…", false);
    if open || ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
        choice = Some(Choice::Open);
    }
    p.hline(x..=x + w, y + 61., Stroke::new(1., BORDER));
    label(&p, pos2(x, y + 101.), 29., "New project", TEXT);
    label(
        &p,
        pos2(x, y + 135.),
        15.,
        "Start with a blank scene or an editable sample.",
        MUTED,
    );
    for id in 0..=3 {
        let rect = r((card_w + padding) * id as f32, 162., card_w, card_h);
        if template_card(ui, rect, id, projects) {
            projects.select(id);
        }
    }
    let line = 162. + card_h + 37.;
    label(&p, pos2(x, y + line), 14., "Project name", TEXT);
    let location_x = w * 0.375;
    label(&p, pos2(x + location_x, y + line), 14., "Location", TEXT);
    let fields = line + 17.;
    let input = r(0., fields, location_x - padding, 42.);
    p.rect_filled(input, 6, PANEL);
    let field = ui.put(
        input.shrink2(vec2(12., 0.)),
        egui::TextEdit::singleline(&mut projects.name)
            .font(FontId::proportional(16.))
            .desired_width(f32::INFINITY)
            .vertical_align(egui::Align::Center)
            .hint_text("Project name")
            .char_limit(96)
            .frame(egui::Frame::NONE)
            .text_color(TEXT),
    );
    if field.changed() {
        projects.error = None;
    }
    p.rect_stroke(
        input,
        6,
        Stroke::new(1., if field.has_focus() { MINT } else { BORDER }),
        StrokeKind::Inside,
    );
    let folder = r(location_x, fields, w - location_x - 110., 42.);
    p.rect_filled(folder, 6, PANEL);
    p.rect_stroke(folder, 6, Stroke::new(1., BORDER), StrokeKind::Inside);
    let browse = folder_button(ui, projects, folder);
    if button(ui, r(w - 100., fields, 100., 42.), "Browse…", false) || browse {
        choice = Some(Choice::Browse);
    }
    let footer = fields + 91.;
    p.hline(x..=x + w, y + footer - 21., Stroke::new(1., BORDER));
    let info = r(0., footer - 1., w - 192., 46.);
    let hint = projects
        .error
        .as_deref()
        .unwrap_or("A new folder will be created at the selected location.");
    let color = if projects.error.is_some() {
        Color32::from_rgb(255, 151, 132)
    } else {
        MUTED
    };
    let galley = p.layout(
        hint.to_owned(),
        FontId::proportional(14.),
        color,
        info.width(),
    );
    p.with_clip_rect(info).galley(
        info.left_center() - vec2(0., galley.size().y * 0.5),
        galley,
        color,
    );
    if button(ui, r(w - 170., footer, 170., 44.), "Create project", true)
        || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
    {
        choice = Some(Choice::Create);
    }
    choice
}

fn folder_button(ui: &Ui, projects: &Projects, folder: Rect) -> bool {
    let p = ui.painter();
    let path = projects.parent.display().to_string();
    let crop = folder.shrink2(Vec2::new(12., 1.));
    let location = p.layout_no_wrap(path.clone(), FontId::proportional(15.), TEXT);
    let left = crop.left().min(crop.right() - location.size().x);
    p.with_clip_rect(crop).galley(
        pos2(left, crop.center().y - location.size().y / 2.),
        location,
        TEXT,
    );
    ui.interact(folder, ui.make_persistent_id("folder"), Sense::click())
        .on_hover_text(path)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
