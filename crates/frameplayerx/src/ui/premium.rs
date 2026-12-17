//! The look of paid features (passthrough videos, crate::unlock): FramePlayerX's
//! blue-to-violet gradient (the two rings of its icon) on a glowing header
//! card, badges, buttons, swatches and section labels.

use super::theme::{self, Weight};
use egui::epaint::{PathShape, PathStroke};
use egui::text::LayoutJob;
use egui::{Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Ui, Vec2};

/// The gradient's ends, from the icon's rings.
pub const BLUE: Color32 = Color32::from_rgb(92, 160, 255);
pub const VIOLET: Color32 = Color32::from_rgb(170, 110, 255);

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        c(a.r(), b.r()),
        c(a.g(), b.g()),
        c(a.b(), b.b()),
        c(a.a(), b.a()),
    )
}

/// The gradient at `t` (0 blue, 1 violet), at `alpha`.
fn grad(t: f32, alpha: f32) -> Color32 {
    let c = lerp(BLUE, VIOLET, t);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha * 255.0) as u8)
}

/// Points around a rounded rectangle, clockwise.
fn rounded(r: Rect, radius: f32) -> Vec<Pos2> {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let corners = [
        (Pos2::new(r.max.x - rad, r.min.y + rad), -90.0_f32),
        (Pos2::new(r.max.x - rad, r.max.y - rad), 0.0),
        (Pos2::new(r.min.x + rad, r.max.y - rad), 90.0),
        (Pos2::new(r.min.x + rad, r.min.y + rad), 180.0),
    ];
    let mut pts = Vec::with_capacity(4 * 9);
    for (c, start) in corners {
        for i in 0..=8 {
            let a = (start + 90.0 * i as f32 / 8.0).to_radians();
            pts.push(c + rad * Vec2::new(a.cos(), a.sin()));
        }
    }
    pts
}

/// A rounded rectangle filled left to right with the gradient.
fn fill(ui: &Ui, r: Rect, radius: f32, alpha: f32) {
    let mut mesh = egui::Mesh::default();
    let at = |p: Pos2| grad((p.x - r.min.x) / r.width().max(1.0), alpha);
    mesh.colored_vertex(r.center(), at(r.center()));
    let pts = rounded(r, radius);
    for &p in &pts {
        mesh.colored_vertex(p, at(p));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// A gradient outline; `phase` slides the colours round (0..1 loops).
fn outline(ui: &Ui, r: Rect, radius: f32, width: f32, alpha: f32, phase: f32) {
    let stroke = PathStroke::new_uv(width, move |bounds: Rect, p: Pos2| {
        let u = ((p.x - bounds.min.x) / bounds.width().max(1.0) * 0.5 + phase).rem_euclid(1.0);
        grad(1.0 - (2.0 * u - 1.0).abs(), alpha)
    });
    ui.painter().add(Shape::Path(PathShape::closed_line(
        rounded(r, radius),
        stroke,
    )));
}

/// A section label in the gradient, letter by letter.
pub fn label(ui: &mut Ui, text: &str) {
    let text = text.to_uppercase();
    let n = text.chars().count().max(2) as f32 - 1.0;
    let mut job = LayoutJob::default();
    for (i, ch) in text.chars().enumerate() {
        job.append(
            &ch.to_string(),
            0.0,
            egui::TextFormat {
                font_id: theme::font(Weight::SemiBold, 13.0),
                color: grad(i as f32 / n, 1.0),
                extra_letter_spacing: 1.4,
                ..Default::default()
            },
        );
    }
    ui.label(job);
}

/// A colour choice as a round key `size` across, its colour filling it; the
/// chosen one has a gradient ring. Its name belongs in a tip.
pub fn colour_dot(ui: &mut Ui, color: [f32; 3], selected: bool, size: f32) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(r) {
        let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
        let radius = size / 2.0;
        let bg = lerp(theme::SURFACE_2, theme::SURFACE_3, hover);
        ui.painter().circle_filled(r.center(), radius, bg);
        if selected {
            fill(ui, r, radius, 0.16);
            outline(ui, r.shrink(1.0), radius - 1.0, 2.0, 1.0, 0.0);
        }
        let [cr, cg, cb] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
        let dot = radius - 8.0;
        let p = ui.painter();
        p.circle_filled(r.center(), dot, Color32::from_rgb(cr, cg, cb));
        p.circle_stroke(r.center(), dot, (1.0, Color32::from_white_alpha(60)));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A colour choice: a swatch dot and its name; the chosen one has a
/// gradient ring.
pub fn swatch(ui: &mut Ui, label: &str, color: [f32; 3], selected: bool) -> Response {
    let g = ui.painter().layout_no_wrap(
        label.to_string(),
        theme::font(Weight::Medium, 16.0),
        Color32::WHITE,
    );
    let h = 44.0;
    let dot = 20.0;
    let (r, resp) = ui.allocate_exact_size(
        Vec2::new(14.0 + dot + 10.0 + g.size().x + 18.0, h),
        Sense::click(),
    );
    if ui.is_rect_visible(r) {
        let hover = ui.ctx().animate_bool(resp.id, resp.hovered());
        let bg = lerp(theme::SURFACE_2, theme::SURFACE_3, hover);
        ui.painter().rect_filled(r, CornerRadius::same(22), bg);
        if selected {
            fill(ui, r, 22.0, 0.16);
            outline(ui, r.shrink(1.0), 22.0, 2.0, 1.0, 0.0);
        }
        let [cr, cg, cb] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
        let c = Pos2::new(r.min.x + 14.0 + dot / 2.0, r.center().y);
        let p = ui.painter();
        p.circle_filled(c, dot / 2.0, Color32::from_rgb(cr, cg, cb));
        p.circle_stroke(c, dot / 2.0, (1.0, Color32::from_white_alpha(60)));
        let fg = if selected {
            Color32::WHITE
        } else {
            theme::TEXT_2
        };
        p.galley(
            Pos2::new(c.x + dot / 2.0 + 10.0, r.center().y - g.size().y / 2.0),
            g,
            fg,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
