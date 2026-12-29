//! Piezas propias: iconos trazados a mano (un solo grosor), botones, avisos, avance.

use std::sync::Arc;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Galley, Margin, Painter, Pos2, Rect, Response,
    RichText, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetText,
};

use crate::bidi;
use crate::theme::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Plus,
    Close,
    Refresh,
    Check,
    Warn,
    Folder,
    Film,
    Text,
    Download,
    Left,
    Right,
    Up,
    Down,
    Stop,
    Save,
    Book,
    Gear,
    Ear,
    Spark,
    Image,
    Brush,
    Eye,
    EyeOff,
    Globe,
}

pub fn icon(p: &Painter, r: Rect, i: Icon, color: Color32) {
    let s = Stroke::new(1.6, color);
    // Coordenadas en una cuadrícula de 16.
    let at = |x: f32, y: f32| pos2(r.left() + x / 16.0 * r.width(), r.top() + y / 16.0 * r.height());
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(pts.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    match i {
        Icon::Eye | Icon::EyeOff => {
            let lid = |sign: f32| (0..=10).map(|k| k as f32 / 10.0).map(|t| (1.5 + 13.0 * t, 8.0 + sign * 4.6 * (t * std::f32::consts::PI).sin())).collect::<Vec<_>>();
            line(&lid(1.0));
            line(&lid(-1.0));
            p.circle_stroke(at(8.0, 8.0), r.width() * 0.13, s);
            if i == Icon::EyeOff {
                line(&[(3.0, 13.0), (13.0, 3.0)]);
            }
        }
        Icon::Globe => {
            let (c, k) = (at(8.0, 8.0), r.width() / 16.0);
            p.circle_stroke(c, 6.2 * k, s);
            p.add(Shape::ellipse_stroke(c, vec2(2.8, 6.2) * k, s));
            line(&[(1.8, 8.0), (14.2, 8.0)]);
        }
        Icon::Brush => {
            line(&[(13.5, 2.5), (7.2, 8.8)]);
            line(&[(13.5, 2.5), (9.0, 10.4)]);
            closed(&[(7.2, 8.8), (9.0, 10.4), (7.4, 13.0), (2.4, 13.6), (4.6, 11.6), (4.8, 9.6)]);
        }
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::Close => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::Check => line(&[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)]),
        Icon::Left => line(&[(10.0, 3.5), (5.5, 8.0), (10.0, 12.5)]),
        Icon::Right => line(&[(6.0, 3.5), (10.5, 8.0), (6.0, 12.5)]),
        Icon::Up => line(&[(3.5, 10.0), (8.0, 5.5), (12.5, 10.0)]),
        Icon::Down => line(&[(3.5, 6.0), (8.0, 10.5), (12.5, 6.0)]),
        Icon::Stop => closed(&[(4.0, 4.0), (12.0, 4.0), (12.0, 12.0), (4.0, 12.0)]),
        Icon::Warn => {
            closed(&[(8.0, 2.5), (14.5, 13.5), (1.5, 13.5)]);
            line(&[(8.0, 6.5), (8.0, 9.8)]);
            p.circle_filled(at(8.0, 11.7), 0.9, color);
        }
        Icon::Folder => closed(&[(2.0, 4.0), (6.0, 4.0), (7.5, 5.8), (14.0, 5.8), (14.0, 13.0), (2.0, 13.0)]),
        Icon::Film => {
            closed(&[(2.0, 3.5), (14.0, 3.5), (14.0, 12.5), (2.0, 12.5)]);
            line(&[(5.0, 3.5), (5.0, 12.5)]);
            line(&[(11.0, 3.5), (11.0, 12.5)]);
        }
        Icon::Text => {
            closed(&[(2.0, 3.5), (14.0, 3.5), (14.0, 12.5), (2.0, 12.5)]);
            line(&[(4.5, 9.8), (11.5, 9.8)]);
            line(&[(4.5, 7.0), (8.0, 7.0)]);
        }
        Icon::Download => {
            line(&[(8.0, 2.5), (8.0, 10.0)]);
            line(&[(4.8, 7.0), (8.0, 10.2), (11.2, 7.0)]);
            line(&[(3.0, 13.2), (13.0, 13.2)]);
        }
        Icon::Book => {
            closed(&[(2.5, 3.0), (7.0, 3.6), (8.0, 4.6), (9.0, 3.6), (13.5, 3.0), (13.5, 12.4), (9.0, 12.9), (8.0, 13.8), (7.0, 12.9), (2.5, 12.4)]);
            line(&[(8.0, 4.6), (8.0, 13.6)]);
        }
        Icon::Gear => {
            let c = at(8.0, 8.0);
            let k = r.width() / 16.0;
            let pts = (0..32)
                .map(|i| {
                    let a = i as f32 / 32.0 * std::f32::consts::TAU;
                    c + vec2(a.cos(), a.sin()) * k * if i % 4 < 2 { 6.3 } else { 4.7 }
                })
                .collect();
            p.add(Shape::closed_line(pts, s));
            p.circle_stroke(c, 2.0 * k, s);
        }
        Icon::Ear => {
            line(&[(2.8, 9.0), (3.0, 6.4), (4.8, 3.9), (8.0, 3.0), (11.2, 3.9), (13.0, 6.4), (13.2, 9.0)]);
            closed(&[(2.4, 9.0), (4.6, 9.0), (4.6, 13.0), (2.4, 13.0)]);
            closed(&[(11.4, 9.0), (13.6, 9.0), (13.6, 13.0), (11.4, 13.0)]);
        }
        Icon::Spark => closed(&[(8.0, 1.8), (9.5, 6.5), (14.2, 8.0), (9.5, 9.5), (8.0, 14.2), (6.5, 9.5), (1.8, 8.0), (6.5, 6.5)]),
        Icon::Image => {
            closed(&[(2.0, 3.0), (14.0, 3.0), (14.0, 13.0), (2.0, 13.0)]);
            line(&[(2.5, 11.5), (6.0, 7.5), (8.6, 10.4), (10.4, 8.6), (13.5, 11.8)]);
            p.circle_stroke(at(10.8, 5.8), r.width() * 0.07, s);
        }
        Icon::Save => {
            closed(&[(2.5, 2.5), (11.0, 2.5), (13.5, 5.0), (13.5, 13.5), (2.5, 13.5)]);
            line(&[(5.0, 13.5), (5.0, 9.0), (11.0, 9.0), (11.0, 13.5)]);
        }
        Icon::Refresh => {
            let (c, rad) = (at(8.0, 8.0), r.width() * 0.34);
            let dir = |deg: f32| vec2(deg.to_radians().cos(), deg.to_radians().sin());
            p.add(Shape::line((0..=20).map(|k| c + dir(35.0 + k as f32 * 14.0) * rad).collect(), s));
            // La punta sigue el sentido del giro.
            let tip = c + dir(315.0) * rad;
            let wing = r.width() * 0.25;
            p.add(Shape::line(vec![tip + dir(182.0) * wing, tip, tip + dir(272.0) * wing], s));
        }
    }
}

/// Contorno de un rectángulo redondeado, para rellenos que egui no sabe hacer solo.
fn outline(r: Rect, radius: f32) -> Vec<Pos2> {
    let radius = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let corners = [(r.right_top(), -1.0, 1.0, -90f32), (r.right_bottom(), -1.0, -1.0, 0.0), (r.left_bottom(), 1.0, -1.0, 90.0), (r.left_top(), 1.0, 1.0, 180.0)];
    corners
        .iter()
        .flat_map(|(p, sx, sy, from)| {
            let c = *p + vec2(sx * radius, sy * radius);
            (0..=8).map(move |k| {
                let a = (from + k as f32 * 90.0 / 8.0).to_radians();
                c + vec2(a.cos(), a.sin()) * radius
            })
        })
        .collect()
}

/// Rectángulo redondeado con el color que diga `at` en cada punto, y el borde suavizado.
pub fn paint_rect(p: &Painter, r: Rect, radius: f32, at: impl Fn(Pos2) -> Color32) {
    if r.width() < 1.0 || r.height() < 1.0 {
        return;
    }
    let edge = outline(r.shrink(0.5), radius);
    let out = outline(r.expand(0.5), radius + 0.5);
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.center(), at(r.center()));
    edge.iter().for_each(|q| m.colored_vertex(*q, at(*q)));
    out.iter().for_each(|q| m.colored_vertex(*q, Color32::TRANSPARENT));
    let n = edge.len() as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        m.add_triangle(0, 1 + i, 1 + j);
        m.add_triangle(1 + i, 1 + n + i, 1 + j);
        m.add_triangle(1 + j, 1 + n + i, 1 + n + j);
    }
    p.add(Shape::mesh(m));
}

/// Superficie carmesí con brillo arriba: la acción principal y la sección abierta.
pub fn gloss(p: &Painter, r: Rect, radius: f32, hot: bool) {
    let (a, b) = if hot { (pal().accent_hot, pal().accent) } else { (pal().accent, pal().accent_low) };
    paint_rect(p, r, radius, |q| a.lerp_to_gamma(b, ((q.y - r.top()) / r.height()).clamp(0.0, 1.0)));
    p.rect_stroke(r.shrink(0.5), CornerRadius::same(radius as u8), Stroke::new(1.0, Color32::from_white_alpha(34)), StrokeKind::Inside);
}

/// Resplandor grande y suave, de fondo.
pub fn glow(p: &Painter, c: Pos2, r: f32, color: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, color);
    // Tres anillos: un solo degradado recto se nota como un cono.
    let rings = [(0.35, 0.62), (0.68, 0.2), (1.0, 0.0)];
    const N: u32 = 40;
    for (k, a) in rings {
        for i in 0..N {
            let t = i as f32 / N as f32 * std::f32::consts::TAU;
            m.colored_vertex(c + vec2(t.cos(), t.sin()) * r * k, color.gamma_multiply(a));
        }
    }
    for i in 0..N {
        let j = (i + 1) % N;
        m.add_triangle(0, 1 + i, 1 + j);
        for k in 0..2 {
            let (a, b) = (1 + k * N, 1 + (k + 1) * N);
            m.add_triangle(a + i, b + i, a + j);
            m.add_triangle(a + j, b + i, b + j);
        }
    }
    p.add(Shape::mesh(m));
}

/// Tarjeta: la superficie de casi todo.
pub fn card_bg(p: &Painter, r: Rect) {
    p.rect(r, PANEL_RADIUS, pal().surface, Stroke::new(1.0, pal().line), StrokeKind::Inside);
}

/// Un texto en un solo renglón, listo para pintar.
pub fn line(p: &Painter, text: impl Into<String>, f: FontId, color: Color32) -> Arc<Galley> {
    let text = text.into();
    if bidi::needed(&text) { bidi::lay(p, &text, &f, color, f32::INFINITY, 1, Align::Min) } else { p.layout_no_wrap(text, f, color) }
}

/// Un texto en los renglones que haga falta. El árabe se pega a la derecha.
pub fn block(p: &Painter, text: impl Into<String>, f: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let text = text.into();
    if bidi::needed(&text) { bidi::lay(p, &text, &f, color, width, usize::MAX, Align::Max) } else { p.layout(text, f, color, width) }
}

/// Un texto de un renglón, colocado respecto a un punto.
pub fn write(p: &Painter, at: Pos2, align: Align2, text: impl Into<String>, f: FontId, color: Color32) {
    let g = line(p, text, f, color);
    p.galley(align.anchor_size(at, g.size()).min, g, color);
}

/// Etiquetas y ayudas que también saben de textos de derecha a izquierda.
pub trait Say {
    /// Como `label`.
    fn say(&mut self, text: impl Into<RichText>) -> Response;
    /// En los renglones que haga falta, aunque esté en una fila.
    fn para(&mut self, text: impl Into<RichText>) -> Response;
    /// En un renglón, recortado si no cabe.
    fn brief(&mut self, text: impl Into<RichText>) -> Response;
}

fn rtl_label(ui: &mut Ui, text: RichText, width: f32, most: usize) -> Response {
    let job = WidgetText::from(text).into_layout_job(ui.style(), egui::FontSelection::Default, Align::Center);
    let f = &job.sections[0].format;
    let g = bidi::lay(ui.painter(), &job.text, &f.font_id, f.color, f32::INFINITY, usize::MAX, Align::Min);
    // Si cabe entero ocupa lo suyo, y el resto de la fila se coloca detrás.
    let g = if g.size().x > width { bidi::lay(ui.painter(), &job.text, &f.font_id, f.color, width, most, Align::Max) } else { g };
    let (r, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
    let (enabled, said) = (ui.is_enabled(), job.text.clone());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, enabled, &said));
    ui.painter().galley(r.min, g, ui.visuals().text_color());
    resp
}

impl Say for Ui {
    fn say(&mut self, text: impl Into<RichText>) -> Response {
        let text = text.into();
        if !bidi::needed(text.text()) {
            return self.label(text);
        }
        let w = if self.layout().is_horizontal() && !self.layout().main_wrap() { f32::INFINITY } else { self.available_width() };
        rtl_label(self, text, w, usize::MAX)
    }
    fn para(&mut self, text: impl Into<RichText>) -> Response {
        let text = text.into();
        if !bidi::needed(text.text()) {
            return self.add(egui::Label::new(text).wrap());
        }
        let w = self.available_width();
        rtl_label(self, text, w, usize::MAX)
    }
    fn brief(&mut self, text: impl Into<RichText>) -> Response {
        let text = text.into();
        if !bidi::needed(text.text()) {
            return self.add(egui::Label::new(text).truncate());
        }
        let w = self.available_width();
        rtl_label(self, text, w, 1)
    }
}

pub trait Tip {
    /// Como `on_hover_text`.
    fn tip(self, text: impl Into<String>) -> Response;
}

impl Tip for Response {
    fn tip(self, text: impl Into<String>) -> Response {
        let text = text.into();
        if bidi::needed(&text) {
            self.on_hover_ui(|ui| {
                ui.set_max_width(ui.spacing().tooltip_width);
                ui.para(text);
            })
        } else {
            self.on_hover_text(text)
        }
    }
}

/// Un texto para lo que dibuja egui por su cuenta: listas, menús y casillas de escribir.
pub fn plain(ui: &Ui, text: impl Into<RichText>) -> WidgetText {
    let text = text.into();
    if !bidi::needed(text.text()) {
        return text.into();
    }
    let job = WidgetText::from(text).into_layout_job(ui.style(), egui::FontSelection::Default, Align::Center);
    let f = &job.sections[0].format;
    WidgetText::Galley(bidi::lay(ui.painter(), &job.text, &f.font_id, f.color, f32::INFINITY, 1, Align::Min))
}

/// Interruptor con texto y explicación.
pub fn switch(ui: &mut Ui, on: &mut bool, text: &str, why: &str) -> Response {
    let w = ui.available_width();
    let g = block(ui.painter(), why, font(SMALL), MUTED, w - 58.0);
    let (r, mut resp) = ui.allocate_exact_size(vec2(w, 24.0 + g.size().y), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let (enabled, now) = (ui.is_enabled(), *on);
    resp.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, now, text));
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.14);
    let p = ui.painter();
    let track = Rect::from_min_size(r.min + vec2(0.0, 2.0), vec2(40.0, 22.0));
    focus_ring(p, track, &resp);
    p.rect(track, CornerRadius::same(11), pal().hover.lerp_to_gamma(pal().accent, t), Stroke::new(1.0, pal().line.lerp_to_gamma(pal().accent_hot, t)), StrokeKind::Inside);
    p.circle_filled(pos2(track.left() + 11.0 + 18.0 * t, track.center().y), 7.5, MUTED.lerp_to_gamma(pal().on_accent, t));
    let h = line(p, text, bold(BODY), TEXT);
    p.galley(r.min + vec2(52.0, 1.0), h, TEXT);
    p.galley(r.min + vec2(52.0, 23.0), g, MUTED);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Título de un apartado, con su marca carmesí.
pub fn section(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(4.0, 18.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(2), pal().accent_hot);
        ui.say(RichText::new(text).font(bold(HEAD)));
    });
}

/// El círculo de invocación de la plantilla puesta.
pub fn sigil(p: &Painter, c: Pos2, r: f32, turn: f32, charge: f32, color: Color32) {
    crate::circle::draw(p, c, r, turn, charge, color);
}

/// Imagen que llena `r` sin deformarse; sobra por donde haga falta.
pub fn cover(p: &Painter, r: Rect, tex: &impl crate::art::Sheet, round: CornerRadius, tint: Color32) {
    let (img, box_) = (tex.aspect_ratio(), r.aspect_ratio());
    let keep = if box_ > img { vec2(1.0, img / box_) } else { vec2(box_ / img, 1.0) };
    // Un poco por encima del centro: es donde suelen estar las caras.
    let uv = Rect::from_center_size(pos2(0.5, 0.5 - (1.0 - keep.y) * 0.2), keep);
    p.add(egui::epaint::RectShape::filled(r, round, tint).with_texture(tex.at(r.height() / keep.y * p.pixels_per_point()), uv));
}

/// Casilla con texto.
pub fn check(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let g = line(ui.painter(), text, font(BODY), Color32::PLACEHOLDER);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 30.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let (enabled, now) = (ui.is_enabled(), *on);
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, now, text));
    let p = ui.painter();
    focus_ring(p, rect, &resp);
    check_box(p, Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), Vec2::splat(18.0)), *on, resp.hovered());
    p.galley(pos2(rect.left() + 28.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Casilla dibujada. Quien la usa pone el clic.
pub fn check_box(p: &Painter, r: Rect, on: bool, hot: bool) {
    let line = if on { pal().accent } else if hot { TEXT } else { MUTED };
    p.rect(r, CornerRadius::same(5), if on { pal().accent } else { pal().bg.gamma_multiply(0.8) }, Stroke::new(1.3, line), StrokeKind::Inside);
    if on {
        icon(p, r.shrink(2.0), Icon::Check, pal().on_accent);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
}

pub struct Btn<'a> {
    kind: Kind,
    icon: Option<Icon>,
    text: &'a str,
    enabled: bool,
    tall: bool,
}

pub fn btn(kind: Kind, text: &str) -> Btn<'_> {
    Btn { kind, icon: None, text, enabled: true, tall: false }
}

impl Btn<'_> {
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn tall(mut self) -> Self {
        self.tall = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let f = if self.kind == Kind::Primary { bold(BODY) } else { font(BODY) };
        let galley = line(ui.painter(), self.text, f, Color32::PLACEHOLDER);
        let h = if self.tall { 42.0 } else { 34.0 };
        let pad = if self.kind == Kind::Ghost { 10.0 } else { 18.0 };
        let gap = if self.icon.is_some() && !self.text.is_empty() { 7.0 } else { 0.0 };
        let icon_w = if self.icon.is_some() { 16.0 } else { 0.0 };
        let w = (galley.size().x + icon_w + gap + pad * 2.0).max(h);
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), sense);
        let (enabled, text) = (self.enabled, self.text.to_owned());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &text));
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let hot = self.enabled && (resp.hovered() || resp.has_focus());
        let down = self.enabled && resp.is_pointer_button_down_on();
        let (fill, line, fg) = match (self.kind, self.enabled) {
            (Kind::Ghost, false) => (Color32::TRANSPARENT, Color32::TRANSPARENT, MUTED.gamma_multiply(0.55)),
            (_, false) => (pal().surface, pal().line, MUTED.gamma_multiply(0.7)),
            (Kind::Primary, _) => (if hot { pal().accent_hot } else { pal().accent }, Color32::TRANSPARENT, pal().on_accent),
            (Kind::Secondary, _) => (if hot { pal().hover } else { pal().raised }, pal().line, TEXT),
            (Kind::Ghost, _) => (if hot { pal().raised } else { Color32::TRANSPARENT }, Color32::TRANSPARENT, if hot { TEXT } else { MUTED }),
        };
        let rect_p = if down { rect.shrink(1.0) } else { rect };
        let p = ui.painter();
        if self.kind == Kind::Primary && self.enabled {
            gloss(p, rect_p, rect.height() / 2.0, hot);
        } else {
            p.rect(rect_p, CornerRadius::same((rect.height() / 2.0) as u8), fill, Stroke::new(1.0, line), StrokeKind::Inside);
        }
        focus_ring(p, rect, &resp);
        let mut x = rect.center().x - (galley.size().x + icon_w + gap) / 2.0;
        // La flecha de seguir va detrás del texto; los demás iconos, delante.
        if let (Some(Icon::Right), false) = (self.icon, self.text.is_empty()) {
            let at = pos2(x + galley.size().x + gap + 8.0, rect.center().y);
            icon(p, Rect::from_center_size(at, Vec2::splat(16.0)), Icon::Right, fg);
        } else if let Some(i) = self.icon {
            icon(p, Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0)), i, fg);
            x += icon_w + gap;
        }
        p.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
        if self.enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }
}

pub fn icon_btn(ui: &mut Ui, i: Icon, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip));
    let hot = resp.hovered() || resp.has_focus();
    if hot {
        ui.painter().rect_filled(rect, RADIUS, pal().hover);
    }
    focus_ring(ui.painter(), rect, &resp);
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(15.0)), i, if hot { TEXT } else { MUTED });
    resp.tip(tip)
}

fn focus_ring(p: &Painter, rect: Rect, resp: &Response) {
    if resp.has_focus() {
        p.rect_stroke(rect.expand(2.0), CornerRadius::same(9), Stroke::new(1.5, pal().gold), StrokeKind::Outside);
    }
}

pub struct Tab<'a> {
    pub icon: Icon,
    pub text: &'a str,
    pub badge: String,
    pub on: bool,
    pub enabled: bool,
    pub why: &'a str,
}

/// Cuánto enseña la navegación, según el sitio que haya.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    /// Icono y nombre.
    Full,
    /// Solo el nombre.
    Names,
    /// Solo el icono, y el nombre de la abierta.
    Icons,
}

/// Navegación: una píldora con las secciones y la abierta encendida. Devuelve la pulsada.
pub fn nav(ui: &mut Ui, tabs: &[Tab], room: f32) -> Option<usize> {
    const H: f32 = 44.0;
    let lay = |t: &str, f: FontId| line(ui.painter(), t, f, Color32::PLACEHOLDER);
    let made: Vec<_> = tabs.iter().map(|t| (lay(t.text, bold(BODY - 0.5)), lay(&t.badge, bold(SMALL - 1.0)))).collect();
    // Ancho del icono con su hueco, del nombre y del aviso de cada una.
    let parts = |k: usize, fit: Fit| {
        let (g, b) = &made[k];
        let glyph = if fit == Fit::Names { 0.0 } else { 24.0 };
        let name = if fit == Fit::Icons && !tabs[k].on { 0.0 } else { g.size().x };
        let badge = if tabs[k].badge.is_empty() { 0.0 } else { b.size().x + 6.0 };
        (glyph, name, badge)
    };
    let pad = |fit: Fit| if fit == Fit::Names { 24.0 } else { 28.0 };
    let width = |k: usize, fit: Fit| {
        let (glyph, name, badge) = parts(k, fit);
        pad(fit) + glyph + name + badge - if name == 0.0 { 7.0 } else { 0.0 }
    };
    let total = |fit: Fit| (0..tabs.len()).map(|k| width(k, fit)).sum::<f32>() + 8.0;
    let fit = [Fit::Full, Fit::Names].into_iter().find(|f| total(*f) <= room).unwrap_or(Fit::Icons);
    let (rect, _) = ui.allocate_exact_size(vec2(total(fit), H), Sense::hover());
    let p = ui.painter().clone();
    paint_rect(&p, rect, H / 2.0, |q| pal().raised.lerp_to_gamma(pal().surface, (q.y - rect.top()) / H));
    p.rect_stroke(rect, CornerRadius::same(22), Stroke::new(1.0, pal().line), StrokeKind::Inside);
    let (mut x, mut hit) = (rect.left() + 4.0, None);
    for (k, t) in tabs.iter().enumerate() {
        let (glyph, name, _) = parts(k, fit);
        let r = Rect::from_min_size(pos2(x, rect.top() + 4.0), vec2(width(k, fit), H - 8.0));
        x += r.width();
        let resp = ui.interact(r, ui.scope_id().with(("nav", k)), if t.enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::selected(Role::Tab, t.enabled, t.on, t.text));
        let hot = t.enabled && (resp.hovered() || resp.has_focus());
        if t.on {
            gloss(&p, r, r.height() / 2.0, false);
        } else if hot {
            p.rect_filled(r, CornerRadius::same(18), pal().hover);
        }
        focus_ring(&p, r, &resp);
        let fg = if t.on { pal().on_accent } else if hot { TEXT } else if t.enabled { MUTED } else { MUTED.gamma_multiply(0.5) };
        let mut tx = r.left() + pad(fit) / 2.0;
        if glyph > 0.0 {
            icon(&p, Rect::from_center_size(pos2(tx + 8.0, r.center().y), Vec2::splat(17.0)), t.icon, fg);
            tx += glyph;
        }
        let (g, b) = made[k].clone();
        if name > 0.0 {
            p.galley(pos2(tx, r.center().y - g.size().y / 2.0), g, fg);
            tx += name + 6.0;
        }
        if !t.badge.is_empty() {
            p.galley(pos2(tx, r.center().y - b.size().y / 2.0), b, if t.on { pal().on_accent } else { pal().gold });
        }
        if resp.clicked() {
            hit = Some(k);
        }
        if t.enabled {
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if name == 0.0 {
                resp.tip(t.text);
            }
        } else {
            resp.tip(t.why);
        }
    }
    hit
}

/// Barra de avance con el degradado de brasa. `None` = no se sabe cuánto falta.
pub fn bar(ui: &mut Ui, width: f32, frac: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    if frac.is_none() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    mana(ui.painter(), rect, frac, ui.input(|i| i.time) as f32);
}

pub fn mana(p: &Painter, rect: Rect, frac: Option<f32>, time: f32) {
    let r = rect.height() / 2.0;
    p.rect_filled(rect, CornerRadius::same(r as u8), Color32::from_black_alpha(130));
    let fill = match frac {
        Some(f) => Rect::from_min_size(rect.min, vec2((rect.width() * f.clamp(0.0, 1.0)).max(rect.height()), rect.height())),
        None => {
            let w = rect.width() * 0.3;
            let x = (time * 0.5).fract() * (rect.width() + w) - w;
            Rect::from_min_size(rect.min + vec2(x, 0.0), vec2(w, rect.height())).intersect(rect)
        }
    };
    if fill.width() > 1.0 {
        let full = if frac.is_some() { rect } else { fill };
        paint_rect(p, fill, r, |q| {
            let t = ((q.x - full.left()) / full.width()).clamp(0.0, 1.0);
            if t < 0.5 { pal().accent_low.lerp_to_gamma(pal().accent_hot, t * 2.0) } else { pal().accent_hot.lerp_to_gamma(pal().ember, t * 2.0 - 1.0) }
        });
    }
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED)
}

pub fn small(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED).size(SMALL)
}

pub fn panel_frame() -> Frame {
    Frame::new().fill(pal().surface).stroke(Stroke::new(1.0, pal().line)).corner_radius(PANEL_RADIUS).inner_margin(Margin::same(18))
}

/// Aviso con icono y, si hace falta, un botón a la derecha.
pub fn notice(ui: &mut Ui, color: Color32, i: Icon, text: &str, action: Option<(&str, bool)>) -> bool {
    let mut hit = false;
    Frame::new()
        .fill(pal().surface)
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
        .corner_radius(PANEL_RADIUS)
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                icon(ui.painter(), r, i, color);
                let room = action.map_or(0.0, |(t, _)| line(ui.painter(), t, font(BODY), color).size().x + 50.0);
                let w = (ui.available_width() - room).max(120.0);
                ui.allocate_ui_with_layout(vec2(w, 20.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(w);
                    ui.para(text);
                });
                if let Some((label, on)) = action {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        hit = btn(Kind::Secondary, label).enabled(on).show(ui).clicked();
                    });
                }
            });
        });
    hit
}

/// Texto recortado con "…" dentro de un rectángulo, alineado a la izquierda y centrado.
pub fn clipped(ui: &Ui, rect: Rect, text: &str, f: FontId, color: Color32, rows: usize) {
    if bidi::needed(text) {
        return clipped_rtl(ui, rect, text, f, color, rows, if rows > 1 { Align::Max } else { Align::Min });
    }
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), f, color, rect.width());
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    let g = ui.painter().layout_job(job);
    let y = rect.center().y - g.size().y / 2.0;
    ui.painter().with_clip_rect(rect.expand(1.0).intersect(ui.clip_rect())).galley(pos2(rect.left(), y), g, color);
}

/// Lo mismo para un texto que se lee de derecha a izquierda, pegado al lado que se diga.
pub fn clipped_rtl(ui: &Ui, rect: Rect, text: &str, f: FontId, color: Color32, rows: usize, align: Align) {
    let g = bidi::lay(ui.painter(), text, &f, color, rect.width(), rows, align);
    let y = rect.center().y - g.size().y / 2.0;
    ui.painter().with_clip_rect(rect.expand(1.0).intersect(ui.clip_rect())).galley(pos2(rect.left(), y), g, color);
}
