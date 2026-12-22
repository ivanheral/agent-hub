use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::f32::consts::TAU;

/// Iconos vectoriales minimalistas dibujados con `egui::Painter`
/// (sin depender de fuentes de emojis ni símbolos Unicode del SO).
#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Hub,
    Search,
    Refresh,
    Folder,
    Download,
    Update,
    Play,
    Globe,
    Sliders,
    Check,
    Code,
    Trash,
    Sun,
    Moon,
    Copy,
    Close,
    Plug,
    Edit,
    Eye,
    EyeOff,
}

pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, stroke_w: f32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let stroke = Stroke::new(stroke_w, color);

    match icon {
        Icon::Hub => {
            let s = r * 0.72;
            let gap = r * 0.18;
            let boxes = [
                Rect::from_min_max(
                    Pos2::new(c.x - s - gap * 0.5, c.y - s - gap * 0.5),
                    Pos2::new(c.x - gap * 0.5, c.y - gap * 0.5),
                ),
                Rect::from_min_max(
                    Pos2::new(c.x + gap * 0.5, c.y - s - gap * 0.5),
                    Pos2::new(c.x + s + gap * 0.5, c.y - gap * 0.5),
                ),
                Rect::from_min_max(
                    Pos2::new(c.x - s - gap * 0.5, c.y + gap * 0.5),
                    Pos2::new(c.x - gap * 0.5, c.y + s + gap * 0.5),
                ),
                Rect::from_min_max(
                    Pos2::new(c.x + gap * 0.5, c.y + gap * 0.5),
                    Pos2::new(c.x + s + gap * 0.5, c.y + s + gap * 0.5),
                ),
            ];
            for (i, b) in boxes.iter().enumerate() {
                if i == 1 {
                    painter.rect_filled(*b, CornerRadius::same(1), color);
                } else {
                    painter.rect_stroke(
                        *b,
                        CornerRadius::same(1),
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        Icon::Search => {
            let center = Pos2::new(c.x - r * 0.16, c.y - r * 0.16);
            painter.circle_stroke(center, r * 0.58, stroke);
            let p1 = Pos2::new(center.x + r * 0.42, center.y + r * 0.42);
            let p2 = Pos2::new(c.x + r * 0.85, c.y + r * 0.85);
            painter.line_segment([p1, p2], stroke);
        }
        Icon::Refresh => {
            let steps = 16;
            let start = -0.35_f32;
            let sweep = TAU * 0.78;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = start + sweep * (i as f32 / steps as f32);
                pts.push(Pos2::new(
                    c.x + r * 0.78 * t.cos(),
                    c.y + r * 0.78 * t.sin(),
                ));
            }
            painter.add(egui::Shape::line(pts, stroke));
            let tip = Pos2::new(c.x + r * 0.78 * start.cos(), c.y + r * 0.78 * start.sin());
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.42, tip.y - r * 0.08)], stroke);
            painter.line_segment([tip, Pos2::new(tip.x + r * 0.04, tip.y - r * 0.42)], stroke);
        }
        Icon::Folder => {
            let top = c.y - r * 0.55;
            let bot = c.y + r * 0.65;
            let left = c.x - r * 0.85;
            let right = c.x + r * 0.85;
            let pts = vec![
                Pos2::new(left, bot),
                Pos2::new(left, top),
                Pos2::new(c.x - r * 0.22, top),
                Pos2::new(c.x, top + r * 0.28),
                Pos2::new(right, top + r * 0.28),
                Pos2::new(right, bot),
                Pos2::new(left, bot),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Download => {
            let top = c.y - r * 0.75;
            let mid = c.y + r * 0.25;
            let bot = c.y + r * 0.72;
            painter.line_segment([Pos2::new(c.x, top), Pos2::new(c.x, mid)], stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.46, mid - r * 0.38),
                    Pos2::new(c.x, mid),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.46, mid - r * 0.38),
                    Pos2::new(c.x, mid),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, bot),
                    Pos2::new(c.x + r * 0.75, bot),
                ],
                stroke,
            );
        }
        Icon::Update => {
            let top = c.y - r * 0.72;
            let bot = c.y + r * 0.72;
            painter.line_segment([Pos2::new(c.x, bot), Pos2::new(c.x, top)], stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.48, top + r * 0.46),
                    Pos2::new(c.x, top),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.48, top + r * 0.46),
                    Pos2::new(c.x, top),
                ],
                stroke,
            );
        }
        Icon::Play => {
            let pts = vec![
                Pos2::new(c.x - r * 0.45, c.y - r * 0.65),
                Pos2::new(c.x + r * 0.65, c.y),
                Pos2::new(c.x - r * 0.45, c.y + r * 0.65),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Globe => {
            let rad = r * 0.8;
            painter.circle_stroke(c, rad, stroke);
            painter.line_segment(
                [Pos2::new(c.x - rad, c.y), Pos2::new(c.x + rad, c.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - rad), Pos2::new(c.x, c.y + rad)],
                stroke,
            );
        }
        Icon::Sliders => {
            let x1 = c.x - r * 0.75;
            let x2 = c.x + r * 0.75;
            let ys = [c.y - r * 0.42, c.y + r * 0.42];
            let knobs = [c.x + r * 0.22, c.x - r * 0.24];
            for (y, k) in ys.iter().zip(knobs.iter()) {
                painter.line_segment([Pos2::new(x1, *y), Pos2::new(x2, *y)], stroke);
                painter.circle_filled(Pos2::new(*k, *y), r * 0.24, color);
            }
        }
        Icon::Check => {
            let pts = vec![
                Pos2::new(c.x - r * 0.7, c.y + r * 0.05),
                Pos2::new(c.x - r * 0.18, c.y + r * 0.56),
                Pos2::new(c.x + r * 0.75, c.y - r * 0.48),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Code => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y),
                    Pos2::new(c.x - r * 0.28, c.y - r * 0.48),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.75, c.y),
                    Pos2::new(c.x - r * 0.28, c.y + r * 0.48),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.75, c.y),
                    Pos2::new(c.x + r * 0.28, c.y - r * 0.48),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.75, c.y),
                    Pos2::new(c.x + r * 0.28, c.y + r * 0.48),
                ],
                stroke,
            );
        }
        Icon::Trash => {
            let lid_y = c.y - r * 0.42;
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.72, lid_y),
                    Pos2::new(c.x + r * 0.72, lid_y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.26, lid_y - r * 0.28),
                    Pos2::new(c.x + r * 0.26, lid_y - r * 0.28),
                ],
                stroke,
            );
            let body = Rect::from_min_max(
                Pos2::new(c.x - r * 0.54, lid_y),
                Pos2::new(c.x + r * 0.54, c.y + r * 0.72),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.18, lid_y + r * 0.3),
                    Pos2::new(c.x - r * 0.18, c.y + r * 0.46),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.18, lid_y + r * 0.3),
                    Pos2::new(c.x + r * 0.18, c.y + r * 0.46),
                ],
                stroke,
            );
        }
        Icon::Sun => {
            painter.circle_stroke(c, r * 0.38, stroke);
            for i in 0..8 {
                let a = (i as f32) * (TAU / 8.0);
                let p1 = Pos2::new(c.x + r * 0.62 * a.cos(), c.y + r * 0.62 * a.sin());
                let p2 = Pos2::new(c.x + r * 0.88 * a.cos(), c.y + r * 0.88 * a.sin());
                painter.line_segment([p1, p2], stroke);
            }
        }
        Icon::Moon => {
            let steps = 18;
            let start = -1.1_f32;
            let sweep = TAU * 0.68;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = start + sweep * (i as f32 / steps as f32);
                pts.push(Pos2::new(
                    c.x + r * 0.72 * a.cos(),
                    c.y + r * 0.72 * a.sin(),
                ));
            }
            let inner_steps = 10;
            let offset_c = Pos2::new(c.x + r * 0.3, c.y - r * 0.18);
            let mut inner_pts = Vec::with_capacity(inner_steps + 1);
            for i in (0..=inner_steps).rev() {
                let t = i as f32 / inner_steps as f32;
                let a = 0.6 + 2.6 * t;
                inner_pts.push(Pos2::new(
                    offset_c.x + r * 0.56 * a.cos(),
                    offset_c.y + r * 0.56 * a.sin(),
                ));
            }
            pts.extend(inner_pts);
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Copy => {
            let back = Rect::from_min_max(
                Pos2::new(c.x - r * 0.68, c.y - r * 0.72),
                Pos2::new(c.x + r * 0.34, c.y + r * 0.34),
            );
            let front = Rect::from_min_max(
                Pos2::new(c.x - r * 0.28, c.y - r * 0.28),
                Pos2::new(c.x + r * 0.72, c.y + r * 0.76),
            );
            painter.rect_stroke(
                back,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                front,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Close => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.56, c.y - r * 0.56),
                    Pos2::new(c.x + r * 0.56, c.y + r * 0.56),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.56, c.y - r * 0.56),
                    Pos2::new(c.x - r * 0.56, c.y + r * 0.56),
                ],
                stroke,
            );
        }
        Icon::Plug => {
            // Dos patillas superiores + cuerpo del enchufe + cable inferior.
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.34, c.y - r * 0.78),
                    Pos2::new(c.x - r * 0.34, c.y - r * 0.25),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.34, c.y - r * 0.78),
                    Pos2::new(c.x + r * 0.34, c.y - r * 0.25),
                ],
                stroke,
            );
            let body = Rect::from_min_max(
                Pos2::new(c.x - r * 0.58, c.y - r * 0.25),
                Pos2::new(c.x + r * 0.58, c.y + r * 0.32),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y + r * 0.32),
                    Pos2::new(c.x, c.y + r * 0.8),
                ],
                stroke,
            );
        }
        Icon::Edit => {
            let pts = vec![
                Pos2::new(c.x - r * 0.68, c.y + r * 0.68),
                Pos2::new(c.x - r * 0.55, c.y + r * 0.12),
                Pos2::new(c.x + r * 0.38, c.y - r * 0.72),
                Pos2::new(c.x + r * 0.74, c.y - r * 0.36),
                Pos2::new(c.x - r * 0.14, c.y + r * 0.55),
                Pos2::new(c.x - r * 0.68, c.y + r * 0.68),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Eye => {
            let steps = 12;
            let mut top = Vec::with_capacity(steps + 1);
            let mut bot = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = c.x - r * 0.82 + t * r * 1.64;
                let curve = (t * std::f32::consts::PI).sin() * r * 0.52;
                top.push(Pos2::new(x, c.y - curve));
                bot.push(Pos2::new(x, c.y + curve));
            }
            painter.add(egui::Shape::line(top, stroke));
            painter.add(egui::Shape::line(bot, stroke));
            painter.circle_filled(c, r * 0.24, color);
        }
        Icon::EyeOff => {
            let steps = 12;
            let mut top = Vec::with_capacity(steps + 1);
            let mut bot = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = c.x - r * 0.82 + t * r * 1.64;
                let curve = (t * std::f32::consts::PI).sin() * r * 0.48;
                top.push(Pos2::new(x, c.y - curve));
                bot.push(Pos2::new(x, c.y + curve));
            }
            painter.add(egui::Shape::line(top, stroke));
            painter.add(egui::Shape::line(bot, stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.72, c.y + r * 0.68),
                    Pos2::new(c.x + r * 0.72, c.y - r * 0.68),
                ],
                stroke,
            );
        }
    }
}

/// Dibuja un icono pequeño alineado en línea dentro de un layout.
pub fn inline_icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32, stroke_w: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, icon, color, stroke_w);
    resp
}

/// Botón cuadrado minimalista solo con icono (para menubar y acciones secundarias).
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    box_size: f32,
    icon_color: Color32,
    active_bg: Option<Color32>,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(box_size), sense);
    let hover_bg = if ui.visuals().dark_mode {
        Color32::from_rgb(42, 51, 68)
    } else {
        Color32::from_rgb(226, 232, 240)
    };
    let bg = if let Some(active) = active_bg {
        active
    } else if resp.hovered() && enabled {
        hover_bg
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    }
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(box_size * 0.56));
    let fg = if enabled {
        icon_color
    } else {
        Color32::from_rgb(180, 190, 204)
    };
    paint(ui.painter(), inner, icon, fg, 1.5);
    resp
}

/// Botón cuadrado relleno solo con icono (para acciones principales compactas).
pub fn filled_icon_button(
    ui: &mut Ui,
    icon: Icon,
    box_size: f32,
    fill: Color32,
    fg: Color32,
    stroke: Stroke,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(box_size), sense);
    let effective_fill = if enabled && resp.hovered() {
        brighten(fill, -14)
    } else {
        fill
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        effective_fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(box_size * 0.56));
    paint(ui.painter(), inner, icon, fg, 1.55);
    resp
}

fn brighten(c: Color32, delta: i16) -> Color32 {
    let adj = |v: u8| -> u8 { (v as i16 + delta).clamp(0, 255) as u8 };
    Color32::from_rgba_unmultiplied(adj(c.r()), adj(c.g()), adj(c.b()), c.a())
}
