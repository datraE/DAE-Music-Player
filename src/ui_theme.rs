use eframe::egui::{self, Color32, CornerRadius, Mesh, Pos2, Rect, Shape, Stroke, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const BG_SHELL: Color32 = Color32::from_rgb(236, 236, 234);
pub const BG_RAIL: Color32 = Color32::from_rgb(242, 242, 240);
pub const BG_BAR: Color32 = Color32::from_rgb(246, 246, 244);
pub const BG_CARD_ACTIVE: Color32 = Color32::from_rgb(255, 255, 255);
pub const BORDER_LINE: Color32 = Color32::from_rgb(220, 220, 216);
pub const TEXT_INK: Color32 = Color32::from_rgb(36, 36, 38);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(132, 132, 130);
pub const ACCENT_WARM: Color32 = Color32::from_rgb(205, 132, 62);
static DARK_THEME: AtomicBool = AtomicBool::new(false);
pub fn set_dark_theme(dark: bool) {
    DARK_THEME.store(dark, Ordering::Relaxed);
}
pub fn is_dark() -> bool {
    DARK_THEME.load(Ordering::Relaxed)
}
pub fn bg_shell() -> Color32 {
    if is_dark() { Color32::from_rgb(24, 25, 29) } else { BG_SHELL }
}
pub fn bg_rail() -> Color32 {
    if is_dark() { Color32::from_rgb(30, 31, 36) } else { BG_RAIL }
}
pub fn bg_bar() -> Color32 {
    if is_dark() { Color32::from_rgb(32, 34, 40) } else { BG_BAR }
}
pub fn bg_card() -> Color32 {
    if is_dark() { Color32::from_rgb(38, 40, 47) } else { BG_CARD_ACTIVE }
}
pub fn bg_subcard() -> Color32 {
    if is_dark() { Color32::from_rgb(46, 48, 56) } else { Color32::from_rgb(247, 247, 244) }
}
pub fn bg_input() -> Color32 {
    if is_dark() { Color32::from_rgb(28, 30, 36) } else { Color32::from_rgb(244, 244, 241) }
}
pub fn bg_hover() -> Color32 {
    if is_dark() { Color32::from_rgb(48, 50, 58) } else { Color32::from_rgb(243, 243, 241) }
}
pub fn bg_active_row() -> Color32 {
    if is_dark() { Color32::from_rgb(52, 46, 40) } else { Color32::from_rgb(246, 244, 240) }
}
pub fn bg_pill() -> Color32 {
    if is_dark() { Color32::from_rgb(54, 56, 65) } else { Color32::from_rgb(235, 235, 231) }
}
pub fn track_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(66, 68, 76) } else { Color32::from_rgb(218, 218, 214) }
}
pub fn border_line() -> Color32 {
    if is_dark() { Color32::from_rgb(60, 62, 70) } else { BORDER_LINE }
}
pub fn divider_line() -> Color32 {
    if is_dark() { Color32::from_rgb(46, 48, 55) } else { Color32::from_rgb(224, 224, 220) }
}
pub fn text_ink() -> Color32 {
    if is_dark() { Color32::from_rgb(236, 236, 238) } else { TEXT_INK }
}
pub fn text_muted() -> Color32 {
    if is_dark() { Color32::from_rgb(154, 156, 164) } else { TEXT_MUTED }
}
pub fn btn_primary_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(236, 236, 238) } else { TEXT_INK }
}
pub fn btn_primary_fg() -> Color32 {
    if is_dark() { Color32::from_rgb(24, 25, 29) } else { Color32::WHITE }
}


pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

pub fn paint_3d_shadow(p: &egui::Painter, rect: Rect, rounding: u8, elevation: f32) {
    let steps = 6;
    for i in (1..=steps).rev() {
        let t = i as f32 / steps as f32;
        let expand = t * elevation * 0.95;
        let offset_y = t * elevation * 0.85;
        let alpha = ((1.0 - t * 0.72) * 26.0) as u8;
        let r = rect.translate(Vec2::new(0.0, offset_y)).expand(expand);
        p.rect_filled(
            r,
            CornerRadius::same(rounding.saturating_add((expand * 0.4) as u8)),
            Color32::from_black_alpha(alpha),
        );
    }
}

pub fn draw_icon_disc(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    p.circle_stroke(c, r, Stroke::new(1.5, col));
    p.circle_stroke(c, r * 0.52, Stroke::new(1.3, col));
    p.circle_filled(c, 2.0, col);
}

pub fn draw_icon_home(p: &egui::Painter, c: Pos2, col: Color32) {
    let pts = [
        c + Vec2::new(-6.5, 0.0),
        c + Vec2::new(0.0, -6.0),
        c + Vec2::new(6.5, 0.0),
        c + Vec2::new(5.0, 0.0),
        c + Vec2::new(5.0, 6.0),
        c + Vec2::new(-5.0, 6.0),
        c + Vec2::new(-5.0, 0.0),
    ];
    p.add(Shape::closed_line(pts.to_vec(), Stroke::new(1.4, col)));
}

pub fn draw_icon_list(p: &egui::Painter, c: Pos2, col: Color32) {
    for i in -1..=1 {
        let y = c.y + i as f32 * 4.5;
        p.line_segment([Pos2::new(c.x - 6.0, y), Pos2::new(c.x + 6.0, y)], Stroke::new(1.4, col));
    }
}

pub fn draw_icon_playlist(p: &egui::Painter, c: Pos2, col: Color32) {
    p.line_segment([c + Vec2::new(-6.5, -4.5), c + Vec2::new(5.5, -4.5)], Stroke::new(1.4, col));
    p.line_segment([c + Vec2::new(-6.5, 0.0), c + Vec2::new(5.5, 0.0)], Stroke::new(1.4, col));
    p.line_segment([c + Vec2::new(-6.5, 4.5), c + Vec2::new(0.5, 4.5)], Stroke::new(1.4, col));
    p.add(Shape::convex_polygon(
        vec![c + Vec2::new(2.8, 2.0), c + Vec2::new(2.8, 7.0), c + Vec2::new(6.8, 4.5)],
        col,
        Stroke::NONE,
    ));
}

pub fn draw_icon_eq(p: &egui::Painter, c: Pos2, col: Color32) {
    for (i, ky) in [-2.5_f32, 2.5, -1.0].iter().enumerate() {
        let x = c.x + (i as f32 - 1.0) * 4.5;
        p.line_segment([Pos2::new(x, c.y - 6.0), Pos2::new(x, c.y + 6.0)], Stroke::new(1.3, col));
        p.circle_filled(Pos2::new(x, c.y + ky), 2.0, col);
    }
}

pub fn draw_icon_heart(p: &egui::Painter, c: Pos2, col: Color32, filled: bool) {
    let pts = [
        c + Vec2::new(0.0, 5.5),
        c + Vec2::new(-5.5, 0.0),
        c + Vec2::new(-4.5, -4.0),
        c + Vec2::new(-1.5, -4.5),
        c + Vec2::new(0.0, -2.2),
        c + Vec2::new(1.5, -4.5),
        c + Vec2::new(4.5, -4.0),
        c + Vec2::new(5.5, 0.0),
    ];
    if filled {
        p.add(Shape::convex_polygon(pts.to_vec(), col, Stroke::NONE));
    } else {
        p.add(Shape::closed_line(pts.to_vec(), Stroke::new(1.4, col)));
    }
}

pub fn draw_icon_plus(p: &egui::Painter, c: Pos2, col: Color32) {
    p.line_segment([Pos2::new(c.x - 5.5, c.y), Pos2::new(c.x + 5.5, c.y)], Stroke::new(1.5, col));
    p.line_segment([Pos2::new(c.x, c.y - 5.5), Pos2::new(c.x, c.y + 5.5)], Stroke::new(1.5, col));
}

pub fn calc_cover_uv(tex_size: Vec2, box_size: Vec2, offset: Vec2) -> Rect {
    let ia = tex_size.x / tex_size.y.max(1.0);
    let ba = box_size.x / box_size.y.max(1.0);
    let base = if ia > ba {
        let w = ba / ia;
        Rect::from_min_max(Pos2::new((1.0 - w) * 0.5, 0.0), Pos2::new((1.0 + w) * 0.5, 1.0))
    } else {
        let h = ia / ba;
        Rect::from_min_max(Pos2::new(0.0, (1.0 - h) * 0.5), Pos2::new(1.0, (1.0 + h) * 0.5))
    };
    let shifted = base.translate(offset);
    Rect::from_min_max(
        Pos2::new(shifted.min.x.clamp(0.0, 1.0), shifted.min.y.clamp(0.0, 1.0)),
        Pos2::new(shifted.max.x.clamp(0.0, 1.0), shifted.max.y.clamp(0.0, 1.0)),
    )
}

pub fn draw_thumb_3d(
    ui: &mut egui::Ui,
    tex: Option<&egui::TextureHandle>,
    title: &str,
    size: Vec2,
    rounding: u8,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    paint_3d_shadow(p, rect, rounding, 3.5);
    if let Some(t) = tex {
        let uv = calc_cover_uv(t.size_vec2(), size, Vec2::ZERO);
        p.image(t.id(), rect, uv, Color32::WHITE);
    } else {
        p.rect_filled(rect, CornerRadius::same(rounding), Color32::from_rgb(66, 70, 74));
        let initial = title.chars().next().unwrap_or('M').to_uppercase().to_string();
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            egui::FontId::proportional((size.x * 0.38).max(12.0)),
            Color32::from_rgb(235, 235, 233),
        );
    }
    p.rect_stroke(rect, CornerRadius::same(rounding), Stroke::new(0.8, Color32::from_white_alpha(65)), egui::StrokeKind::Inside);
}

pub fn paint_gradient_rect(painter: &egui::Painter, rect: Rect, tl: Color32, tr: Color32, br: Color32, bl: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

pub fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

pub fn draw_icon_lyrics(p: &egui::Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, Vec2::new(13.0, 12.0));
    p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.3, col), egui::StrokeKind::Inside);
    p.line_segment([c + Vec2::new(-3.5, -2.5), c + Vec2::new(3.5, -2.5)], Stroke::new(1.3, col));
    p.line_segment([c + Vec2::new(-3.5, 0.2), c + Vec2::new(3.5, 0.2)], Stroke::new(1.3, col));
    p.line_segment([c + Vec2::new(-3.5, 2.9), c + Vec2::new(1.0, 2.9)], Stroke::new(1.3, col));
}

pub fn draw_icon_fullscreen(p: &egui::Painter, c: Pos2, col: Color32, active: bool) {
    let st = Stroke::new(1.4, col);
    if !active {
        p.line_segment([c + Vec2::new(-5.5, -5.5), c + Vec2::new(-2.0, -5.5)], st);
        p.line_segment([c + Vec2::new(-5.5, -5.5), c + Vec2::new(-5.5, -2.0)], st);
        p.line_segment([c + Vec2::new(5.5, -5.5), c + Vec2::new(2.0, -5.5)], st);
        p.line_segment([c + Vec2::new(5.5, -5.5), c + Vec2::new(5.5, -2.0)], st);
        p.line_segment([c + Vec2::new(-5.5, 5.5), c + Vec2::new(-2.0, 5.5)], st);
        p.line_segment([c + Vec2::new(-5.5, 5.5), c + Vec2::new(-5.5, 2.0)], st);
        p.line_segment([c + Vec2::new(5.5, 5.5), c + Vec2::new(2.0, 5.5)], st);
        p.line_segment([c + Vec2::new(5.5, 5.5), c + Vec2::new(5.5, 2.0)], st);
    } else {
        p.line_segment([c + Vec2::new(-2.2, -2.2), c + Vec2::new(-5.8, -2.2)], st);
        p.line_segment([c + Vec2::new(-2.2, -2.2), c + Vec2::new(-2.2, -5.8)], st);
        p.line_segment([c + Vec2::new(2.2, -2.2), c + Vec2::new(5.8, -2.2)], st);
        p.line_segment([c + Vec2::new(2.2, -2.2), c + Vec2::new(2.2, -5.8)], st);
        p.line_segment([c + Vec2::new(-2.2, 2.2), c + Vec2::new(-5.8, 2.2)], st);
        p.line_segment([c + Vec2::new(-2.2, 2.2), c + Vec2::new(-2.2, 5.8)], st);
        p.line_segment([c + Vec2::new(2.2, 2.2), c + Vec2::new(5.8, 2.2)], st);
        p.line_segment([c + Vec2::new(2.2, 2.2), c + Vec2::new(2.2, 5.8)], st);
    }
}

pub fn draw_icon_floating(p: &egui::Painter, c: Pos2, col: Color32) {
    let outer = Rect::from_center_size(c, Vec2::new(14.0, 11.5));
    p.rect_stroke(outer, CornerRadius::same(2), Stroke::new(1.3, col), egui::StrokeKind::Inside);
    let pip = Rect::from_min_max(c + Vec2::new(-0.5, -0.5), c + Vec2::new(5.2, 4.0));
    p.rect_filled(pip, CornerRadius::same(1), col);
}
