use super::{
    super::view::{BG, BORDER, DARK, MINT, MUTED, PANEL, TEXT},
    Condition, Document, Graph, Merge, Selection, Transition,
};
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

const CARD: Vec2 = vec2(184., 78.);
const GOLD: Color32 = Color32::from_rgb(250, 198, 110);
const BLUE: Color32 = Color32::from_rgb(140, 174, 241);

pub(super) struct Viewport {
    pub(super) fit: bool,
    pub(super) zoom: f32,
    center: Vec2,
}
impl Default for Viewport {
    fn default() -> Self {
        Self {
            fit: true,
            zoom: 1.,
            center: Vec2::ZERO,
        }
    }
}

fn coords(doc: &Document, i: usize) -> Vec2 {
    let [x, y] = doc.states[i].position.unwrap_or([0., 0.]);
    vec2(x, y)
}

impl Viewport {
    fn frame(&mut self, doc: &Document, area: Rect) {
        let mut bounds = Rect::NOTHING;
        for i in 0..doc.states.len() {
            bounds.extend_with(coords(doc, i).to_pos2());
        }
        self.center = bounds.center().to_vec2();
        let size = bounds.size() + CARD + vec2(110., 170.);
        self.zoom = (area.width() / size.x)
            .min(area.height() / size.y)
            .clamp(0.0001, 1.);
        self.fit = false;
    }
    pub(super) fn zoom_by(&mut self, ratio: f32, delta: Vec2) {
        let prev = self.zoom;
        self.zoom = (prev * ratio).clamp(0.0001, 2.);
        self.center += delta * (1. / prev - 1. / self.zoom);
    }
    pub(super) fn reveal(&mut self, doc: &Document, i: usize) {
        self.center = coords(doc, i);
        self.zoom = self.zoom.max(0.8);
        self.fit = false;
    }
}

pub(super) fn short(s: &str, limit: usize) -> String {
    if s.chars().nth(limit).is_some() {
        let mut line: String = s.chars().take(limit.saturating_sub(1)).collect();
        line.push('…');
        line
    } else {
        s.into()
    }
}

pub(super) fn label(c: &Condition) -> String {
    match c {
        Condition::Always => "Always".into(),
        Condition::FloatGt { param, value } => format!("{param} > {value}"),
        Condition::FloatLt { param, value } => format!("{param} < {value}"),
        Condition::IntEq { param, value } => format!("{param} = {value}"),
        Condition::Bool { param, value } => format!("{param} = {value}"),
        Condition::Trigger { param } => format!("Fire {param}"),
        Condition::PhaseAtLeast { phase } => format!("Phase >= {phase:.2}"),
        Condition::All { conditions } => format!("All {} rules", conditions.len()),
        Condition::Any { conditions } => format!("Any of {}", conditions.len()),
    }
}

fn grid(p: &Painter, area: Rect, view: &Viewport) {
    p.rect_filled(area, 0, BG);
    let mut step = view.zoom * 26.;
    while step < 15. {
        step *= 2.;
    }
    let offset = area.center() - view.center * view.zoom;
    let x0 = area.left() + (offset.x - area.left()).rem_euclid(step);
    let y0 = area.top() + (offset.y - area.top()).rem_euclid(step);
    let mut x = x0;
    while x < area.right() {
        let mut y = y0;
        while y < area.bottom() {
            p.circle_filled(pos2(x, y), 1., Color32::from_gray(53));
            y += step;
        }
        x += step;
    }
}

// Intersect a ray from the center with the rectangular node boundary.
fn border(r: Rect, d: Vec2) -> Pos2 {
    let inv = (d.x.abs() / r.width())
        .max(d.y.abs() / r.height())
        .max(1e-6);
    r.center() + d * (0.5 / inv)
}

fn curve(edge: &Transition, cards: &[Rect], offset: f32, z: f32) -> [Pos2; 4] {
    let b = cards[edge.to];
    let Some(from) = edge.from else {
        let tip = b.center_top() + vec2(-44. * z, 0.);
        let start = tip + vec2(0., -92. * z - offset);
        return [start, start, tip, tip];
    };
    let a = cards[from];
    let delta = b.center() - a.center();
    if delta.length() < z {
        let ext = vec2(124. * z, 88. * z + offset);
        return [
            a.center_top(),
            a.center_top() - ext,
            a.left_center() - ext,
            a.left_center(),
        ];
    }
    let bend = delta.normalized().rot90() * offset;
    let start = border(a, delta * 0.4 + bend);
    let end = border(b, bend - delta * 0.4);
    [
        start,
        start.lerp(end, 0.34) + bend,
        start.lerp(end, 0.66) + bend,
        end,
    ]
}

fn bezier([a, b, c, d]: [Pos2; 4], u: f32) -> Pos2 {
    let ab = a.lerp(b, u);
    let bc = b.lerp(c, u);
    let cd = c.lerp(d, u);
    ab.lerp(bc, u).lerp(bc.lerp(cd, u), u)
}

fn draw_edges(g: &mut Graph, ui: &Ui, p: &Painter, cards: &[Rect]) {
    let z = g.canvas.zoom;
    let mut picked = None;
    let edges = &g.now.doc.transitions;
    for (i, t) in edges.iter().enumerate() {
        let parallel = edges[..i]
            .iter()
            .filter(|e| e.from == t.from && e.to == t.to)
            .count();
        let reverse = edges
            .iter()
            .any(|e| Some(e.to) == t.from && e.from == Some(t.to));
        let offset = (parallel as f32 * 42. + if reverse { 36. } else { 0. }) * z;
        let points = curve(t, cards, offset, z);
        let title = label(&t.condition);
        let title = if t.from.is_none() {
            format!("Any · {title}")
        } else {
            title
        };
        let at = bezier(points, 0.5);
        let text = short(&title, 16);
        let rect = Rect::from_center_size(
            at,
            vec2((text.chars().count() as f32 * 6.8 + 20.).max(62.), 24.) * z,
        );
        let hit = ui.interact(rect, ui.id().with(("transition", i)), Sense::click());
        if hit.clicked() {
            picked = Some(i);
        }
        let selected = g.now.selection == Selection::Edge(i);
        let color = if selected {
            GOLD
        } else if hit.hovered() {
            TEXT
        } else {
            BLUE
        };
        let path: Vec<_> = (0..=24).map(|j| bezier(points, j as f32 / 24.)).collect();
        let tip = points[3];
        let back = (path[22] - tip).normalized() * (11. * z);
        let side = back.rot90() * 0.5;
        p.add(Shape::line(
            path,
            Stroke::new(if selected { 2.5 } else { 1.6 }, color),
        ));
        p.add(Shape::convex_polygon(
            vec![tip, tip + back + side, tip + back - side],
            color,
            Stroke::NONE,
        ));
        if z > 0.36 {
            p.rect_filled(rect, 5, PANEL);
            p.rect_stroke(
                rect,
                5,
                (1., if selected { color } else { BORDER }),
                StrokeKind::Inside,
            );
            p.text(
                at,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(12. * z),
                color,
            );
            hit.on_hover_text(format!("{title}    {:.2} s", t.duration));
        }
    }
    if let Some(i) = picked {
        g.select(Selection::Edge(i));
    }
}

fn card(g: &Graph, i: usize, r: Rect, p: &Painter, hovered: bool) {
    let state = &g.now.doc.states[i];
    let z = g.canvas.zoom;
    let selected = g.now.selection == Selection::State(i);
    let status = g.preview.as_ref().and_then(super::preview::Preview::status);
    let playing = status.is_some_and(|s| usize::from(s.current.0) == i);
    let fading = status.is_some_and(|s| s.fading_from.is_some_and(|id| usize::from(id.0) == i));
    let entry = g.now.doc.entry == Some(i);
    let accent = if playing || fading {
        GOLD
    } else if selected || entry {
        MINT
    } else {
        BLUE
    };
    let border = if selected || playing || fading {
        accent
    } else if hovered {
        TEXT
    } else {
        BORDER
    };
    p.rect_filled(r, 9, if selected { DARK } else { PANEL });
    p.rect_stroke(
        r,
        9,
        (if selected { 2. } else { 1. }, border),
        StrokeKind::Inside,
    );
    if z < 0.31 {
        return;
    }
    let at = |x, y| r.min + vec2(x, y) * z;
    p.circle_filled(at(17., 20.), 4. * z, accent);
    let tag = match (entry, playing, fading) {
        (_, true, _) => "ACTIVE",
        (_, _, true) => "FADING",
        (true, _, _) => "ENTRY",
        _ => "STATE",
    };
    p.text(
        at(28., 20.),
        Align2::LEFT_CENTER,
        tag,
        FontId::monospace(11. * z),
        accent,
    );
    p.text(
        at(169., 20.),
        Align2::RIGHT_CENTER,
        format!("Node {}", state.node),
        FontId::monospace(11. * z),
        MUTED,
    );
    let clip = p.with_clip_rect(p.clip_rect().intersect(r.shrink(8. * z)));
    clip.text(
        at(14., 49.),
        Align2::LEFT_CENTER,
        short(&state.name, 17),
        FontId::proportional(18. * z),
        TEXT,
    );
    if let Some(s) = status.filter(|_| playing || fading) {
        let w = if playing { s.weight } else { 1. - s.weight };
        p.line_segment([at(9., 72.), at(9. + 166. * w, 72.)], (2., GOLD));
    }
}

pub(super) fn draw(g: &mut Graph, ui: &mut Ui, area: Rect) {
    let p = ui.painter_at(area);
    let surface = ui.interact(area, ui.id().with("board"), Sense::click_and_drag());
    if g.canvas.fit {
        g.canvas.frame(&g.now.doc, area);
    }
    if surface.dragged() {
        g.canvas.center -= surface.drag_delta() / g.canvas.zoom;
    }
    if surface.clicked() {
        g.linking = None;
    }
    if let Some(pos) = ui.ctx().pointer_hover_pos().filter(|p| area.contains(*p)) {
        let ratio = ui.input(|i| i.zoom_delta() * (i.smooth_scroll_delta.y * 0.003).exp());
        if ratio != 1. {
            g.canvas.zoom_by(ratio, pos - area.center());
        }
    }
    grid(&p, area, &g.canvas);
    let z = g.canvas.zoom;
    let cards: Vec<_> = (0..g.now.doc.states.len())
        .map(|i| {
            let center = area.center() + (coords(&g.now.doc, i) - g.canvas.center) * z;
            Rect::from_center_size(center, CARD * z)
        })
        .collect();
    draw_edges(g, ui, &p, &cards);
    for (i, &rect) in cards.iter().enumerate() {
        let hit = ui.interact(
            rect.intersect(area),
            ui.id().with(("node", i)),
            Sense::click_and_drag(),
        );
        if hit.clicked() {
            g.select(Selection::State(i));
        }
        if hit.dragged() && g.linking.is_none() && g.preview.is_none() {
            let delta = if hit.drag_started() {
                hit.total_drag_delta().unwrap_or_default()
            } else {
                hit.drag_delta()
            };
            if delta != Vec2::ZERO {
                let pos =
                    (coords(&g.now.doc, i) + delta / z).clamp(Vec2::splat(-1e6), Vec2::splat(1e6));
                g.edit(Some(Merge::Drag(i)), |r| {
                    r.doc.states[i].position = Some([pos.x, pos.y]);
                    r.selection = Selection::State(i);
                });
                ui.ctx().request_repaint();
            }
        }
        if hit.drag_stopped() {
            g.merge = None;
        }
        card(g, i, rect, &p, hit.hovered());
        if hit.hovered() {
            hit.on_hover_text(&g.now.doc.states[i].name);
        }
    }
    if let Some(from) = g.linking
        && let Some(pos) = ui.ctx().pointer_hover_pos().filter(|p| area.contains(*p))
    {
        let start = border(cards[from], pos - cards[from].center());
        p.line_segment([start, pos], (2., MINT));
    }
}
