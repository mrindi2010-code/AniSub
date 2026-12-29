//! Cada pantalla con ilustración es una escena: un montón de capas, de atrás hacia delante. Si el
//! usuario no la ha tocado, la app las coloca sola; si la edita, se guardan tal cual.
//!
//! Las medidas van en altos del panel y desde su lado más cercano, para que la composición se
//! mantenga al cambiar el tamaño de la ventana.

use anisub_core::i18n::mark;
use eframe::egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2};
use serde::{Deserialize, Serialize};

use crate::art::{emblem, Art, Pic, Pose, Sheet};
use crate::theme::pal;
use crate::widgets::{glow, paint_rect, sigil};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scene {
    /// La bienvenida, sin episodios.
    Cover,
    /// La cabecera de Episodios.
    Header,
    /// El panel de Traducir.
    Side,
    /// Mientras traduce.
    Run,
    /// El icono junto al título y el de la barra de tareas.
    Icon,
}

pub const SCENES: [(Scene, &str); 5] =
    [(Scene::Cover, mark("Portada")), (Scene::Header, mark("Episodios")), (Scene::Side, mark("Traducir")), (Scene::Run, mark("Mientras traduce")), (Scene::Icon, mark("Icono"))];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    #[default]
    Circle,
    /// La penumbra que deja leer el texto.
    Shade,
    /// El fotograma del episodio, en la cabecera.
    Frame,
    /// Una imagen de la plantilla, por su nombre de archivo.
    Picture(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub what: What,
    pub side: Side,
    /// Del lado elegido al centro de la capa. Hacia dentro si es un borde.
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// Lo que se ve de la imagen: izquierda, arriba, derecha y abajo, de 0 a 1.
    pub crop: [f32; 4],
    pub soft: f32,
    pub alpha: f32,
    pub round: bool,
    pub flip: bool,
    pub hidden: bool,
}

impl Default for Layer {
    fn default() -> Self {
        Layer { what: What::Circle, side: Side::Center, x: 0.0, y: 0.5, size: 0.9, crop: [0.0, 0.0, 1.0, 1.0], soft: 0.0, alpha: 1.0, round: false, flip: false, hidden: false }
    }
}

impl Layer {
    pub fn new(what: What) -> Layer {
        Layer { what, ..Default::default() }
    }
    pub fn picture(&self) -> Option<&str> {
        match &self.what {
            What::Picture(n) => Some(n),
            _ => None,
        }
    }
    /// Lo que se puede mover y agrandar.
    pub fn movable(&self) -> bool {
        matches!(self.what, What::Circle | What::Picture(_))
    }

    /// Valores posibles, venga de donde venga el archivo.
    pub fn tame(&mut self) {
        let fix = |v: &mut f32, a: f32, b: f32, or: f32| *v = if v.is_finite() { v.clamp(a, b) } else { or };
        fix(&mut self.x, -6.0, 6.0, 0.0);
        fix(&mut self.y, -3.0, 4.0, 0.5);
        fix(&mut self.size, 0.03, 6.0, 0.9);
        fix(&mut self.soft, 0.0, 1.0, 0.0);
        fix(&mut self.alpha, 0.0, 1.0, 1.0);
        let [l, t, r, b] = &mut self.crop;
        for (a, z) in [(l, r), (t, b)] {
            fix(a, 0.0, 0.98, 0.0);
            fix(z, 0.02, 1.0, 1.0);
            if *z - *a < 0.02 {
                (*a, *z) = (0.0, 1.0);
            }
        }
    }

    /// Ancho entre alto de lo que se ve.
    fn aspect(&self, art: &Art) -> Option<f32> {
        match &self.what {
            What::Circle => Some(1.0),
            What::Picture(n) => {
                let [l, t, r, b] = self.crop;
                Some(art.named(n)?.tex.aspect_ratio() * (r - l) / (b - t))
            }
            _ => None,
        }
    }

    /// Dónde cae la capa en ese panel. Una redonda ocupa solo el cuadrado del centro.
    pub fn place(&self, panel: Rect, art: &Art) -> Option<Rect> {
        let hh = panel.height();
        let h = self.size * hh;
        let mut size = vec2(h * self.aspect(art)?, h);
        if self.round {
            size = Vec2::splat(size.min_elem());
        }
        let x = match self.side {
            Side::Left => panel.left() + self.x * hh,
            Side::Center => panel.center().x + self.x * hh,
            Side::Right => panel.right() - self.x * hh,
        };
        Some(Rect::from_center_size(pos2(x, panel.top() + self.y * hh), size))
    }

    /// Lleva el centro de la capa a ese punto, medido desde el lado que le quede más cerca.
    pub fn move_to(&mut self, panel: Rect, c: Pos2) {
        let (hh, part) = (panel.height(), (c.x - panel.left()) / panel.width());
        (self.side, self.x) = if part < 0.36 {
            (Side::Left, (c.x - panel.left()) / hh)
        } else if part > 0.64 {
            (Side::Right, (panel.right() - c.x) / hh)
        } else {
            (Side::Center, (c.x - panel.center().x) / hh)
        };
        self.y = (c.y - panel.top()) / hh;
    }

    /// Cambia el recorte sin que se mueva ni cambie de tamaño lo que se sigue viendo.
    pub fn recrop(&mut self, panel: Rect, art: &Art, new: [f32; 4]) {
        let square = std::mem::take(&mut self.round);
        if let Some(r) = self.place(panel, art) {
            let [l, t, rr, b] = self.crop;
            let full = vec2(r.width() / (rr - l), r.height() / (b - t));
            let flip = |a: f32, z: f32| if self.flip { (1.0 - z, 1.0 - a) } else { (a, z) };
            let ((l0, _), (l1, r1)) = (flip(l, rr), flip(new[0], new[2]));
            let min = r.min + vec2((l1 - l0) * full.x, (new[1] - t) * full.y);
            let size = vec2((r1 - l1) * full.x, (new[3] - new[1]) * full.y);
            self.crop = new;
            self.size = size.y / panel.height();
            self.move_to(panel, min + size / 2.0);
        }
        self.round = square;
    }
}

/// Lo que cambia de un fotograma a otro.
pub struct Env<'a> {
    pub art: &'a Art,
    pub turn: f32,
    pub charge: f32,
    /// Color del círculo.
    pub color: Color32,
    pub glow: f32,
    /// Vaivén de las figuras, en puntos.
    pub bob: f32,
    /// Fotograma anterior y nuevo del episodio, y cuánto lleva de cambio.
    pub frame: Option<(Option<&'a TextureHandle>, &'a TextureHandle, f32)>,
}

impl<'a> Env<'a> {
    pub fn still(art: &'a Art, scene: Scene) -> Env<'a> {
        let color = match scene {
            Scene::Run => pal().accent_hot,
            Scene::Header => pal().ember.gamma_multiply(0.55),
            _ => pal().ember.gamma_multiply(0.5),
        };
        Env { art, turn: 0.2, charge: 0.0, color, glow: 0.22, bob: 0.0, frame: None }
    }
}

/// Recorte de una imagen para llenar un hueco. De alto se corta más por abajo: la cara suele
/// estar arriba.
pub fn fill(img: f32, hole: f32) -> [f32; 4] {
    if hole > img {
        let (keep, top) = (img / hole, (1.0 - img / hole) * 0.24);
        [0.0, top, 1.0, top + keep]
    } else {
        let keep = hole / img;
        [(1.0 - keep) / 2.0, 0.0, (1.0 + keep) / 2.0, 1.0]
    }
}

/// Las capas que pone la app si el usuario no ha editado esa escena.
pub fn auto(scene: Scene, art: &Art, panel: Vec2, pose: Pose) -> Vec<Layer> {
    let (ratio, hh) = (panel.x / panel.y, panel.y);
    let pic = art.pic(pose);
    let circle = |side, x, y, size| Layer { side, x, y, size, ..Default::default() };
    let picture = |q: &Pic, side, x, y, size| Layer { what: What::Picture(q.name.clone()), side, x, y, size, ..Default::default() };
    let shade = Layer::new(What::Shade);
    // Foto pegada a la derecha, fundida por su izquierda con lo que tenga detrás.
    let beside = |q: &Pic, wide: f32| Layer { crop: fill(q.tex.aspect_ratio(), wide), soft: 0.84, ..picture(q, Side::Right, wide / 2.0, 0.5, 1.0) };
    match scene {
        Scene::Cover => {
            let h = (620.0 / hh).min(0.94);
            let foot = (ratio * 0.235).max(h * 0.37);
            let mut v = vec![circle(Side::Right, foot - h * 0.02, 1.0 - h * 0.51, h * 0.94)];
            match pic {
                Some(q) if q.cut => {
                    let tall = h.min(ratio * 0.5 / q.tex.aspect_ratio());
                    v.push(picture(q, Side::Right, foot, 1.0 + h * 0.05 - tall / 2.0, tall));
                }
                Some(q) => v.push(beside(q, q.tex.aspect_ratio().clamp(ratio * 0.44, ratio * 0.58))),
                None => {}
            }
            v.push(shade);
            v
        }
        Scene::Header => match pic {
            Some(q) if !q.cut => vec![circle(Side::Right, ratio * 0.40, 0.5, 1.24), beside(q, ratio * 0.42), shade],
            _ => {
                let mut v = vec![Layer::new(What::Frame), shade];
                if let Some(q) = pic {
                    // De cintura para arriba si es alta y estrecha; entera si no.
                    let a = q.tex.aspect_ratio();
                    let tall = if a < 0.75 { 1.45f32 } else { 0.98 }.min(ratio * 0.34 / a);
                    v.push(picture(q, Side::Right, tall * a / 2.0 + 18.0 / hh, 10.0 / hh + tall / 2.0, tall));
                }
                v
            }
        },
        Scene::Side => {
            let h = 0.86f32.min(ratio * 1.32);
            let mut v = vec![circle(Side::Center, -h * 0.02, 1.0 - h * 0.51, h * 0.92)];
            match pic {
                Some(q) if q.cut => {
                    let tall = h.min(ratio * 0.80 / q.tex.aspect_ratio());
                    v.push(picture(q, Side::Center, -h * 0.02, 1.0 + h * 0.04 - tall / 2.0, tall));
                }
                Some(q) => v.push(Layer { crop: fill(q.tex.aspect_ratio(), ratio), ..picture(q, Side::Center, 0.0, 0.5, 1.0) }),
                None => {}
            }
            v
        }
        Scene::Run => {
            // Deja sitio abajo para lo que se está traduciendo.
            let h = (hh - 130.0).max(200.0) / hh;
            let mut v = vec![shade, circle(Side::Center, 0.0, h * 0.5, h * 0.88)];
            match pic {
                Some(q) if q.cut => {
                    // Una figura ancha se queda más pequeña: que el círculo se vea alrededor.
                    let tall = (h * 0.92).min(h * 0.68 / q.tex.aspect_ratio());
                    v.push(picture(q, Side::Center, 0.0, (h - tall / 2.0).min(h * 0.56), tall));
                }
                Some(q) => v.push(Layer { crop: fill(q.tex.aspect_ratio(), 1.0), round: true, ..picture(q, Side::Center, 0.0, h * 0.5, h * 0.60) }),
                None => {}
            }
            v
        }
        Scene::Icon => pic.map(|q| Layer { crop: q.head, ..picture(q, Side::Center, 0.0, 0.5, 1.0) }).into_iter().collect(),
    }
}

/// Dibuja las capas de una escena sobre su fondo.
pub fn show(p: &Painter, panel: Rect, radius: f32, scene: Scene, layers: &[Layer], env: &Env) {
    for l in layers.iter().filter(|l| !l.hidden && l.alpha > 0.0) {
        match &l.what {
            What::Circle => {
                let Some(r) = l.place(panel, env.art) else { continue };
                let half = r.width() / 2.0;
                if env.glow > 0.0 {
                    glow(p, r.center(), half * 1.2, pal().ember.gamma_multiply(env.glow * l.alpha));
                }
                sigil(p, r.center(), half, env.turn, env.charge, env.color.gamma_multiply(l.alpha));
            }
            What::Shade => shadow(p, panel, radius, scene, l.alpha),
            What::Frame => {
                let Some((old, new, t)) = env.frame else { continue };
                let right = Rect::from_min_max(pos2(panel.left() + panel.width() * 0.34, panel.top()), panel.max);
                let one = |tex: &TextureHandle, alpha: f32| {
                    patch(p, panel, radius, tex, right, right, &Layer { crop: fill(tex.aspect_ratio(), right.width() / right.height()), soft: 0.7, alpha: alpha * l.alpha, ..Default::default() });
                };
                if let Some(old) = old.filter(|_| t < 1.0) {
                    one(old, 1.0);
                }
                one(new, 1.0 - (1.0 - t).powi(3));
            }
            What::Picture(name) => {
                let (Some(q), Some(mut r)) = (env.art.named(name), l.place(panel, env.art)) else { continue };
                if q.cut && !l.round {
                    r = r.translate(vec2(0.0, env.bob));
                }
                // En una redonda, la imagen entera sigue midiendo lo mismo alrededor del recorte.
                let whole = if l.round {
                    let a = l.aspect(env.art).unwrap_or(1.0);
                    Rect::from_center_size(r.center(), vec2(l.size * a, l.size) * panel.height())
                } else {
                    r
                };
                patch(p, panel, radius, &q.tex, whole, r, l);
                if l.round && l.soft < 0.05 {
                    p.circle_stroke(r.center(), r.width() / 2.0, Stroke::new((r.width() / 170.0).clamp(1.0, 2.0), env.color.gamma_multiply(l.alpha)));
                }
            }
        }
    }
}

fn shadow(p: &Painter, r: Rect, radius: f32, scene: Scene, force: f32) {
    match scene {
        Scene::Cover | Scene::Header => {
            let (color, most, reach) = if scene == Scene::Cover { (pal().bg, 0.86, 0.72) } else { (pal().surface, 0.94, 0.62) };
            // En franjas: de una vez, el degradado se deforma en los paneles anchos.
            const N: usize = 14;
            let dark = |x: f32| color.gamma_multiply(most * force * (1.0 - x * x).max(0.0));
            let outline = outline(r, radius, parts(radius));
            for k in 0..N {
                let x = |k: usize| r.left() + r.width() * reach * k as f32 / N as f32;
                let (a, b) = (x(k), x(k + 1));
                let cell = vec![pos2(a, r.top()), pos2(b, r.top()), pos2(b, r.bottom()), pos2(a, r.bottom())];
                let mut m = Mesh::default();
                fan(&mut m, &clip(cell, &outline), |q| (Pos2::ZERO, dark((q.x - r.left()) / r.width() / reach)));
                m.vertices.iter_mut().for_each(|v| v.uv = eframe::egui::epaint::WHITE_UV);
                p.add(Shape::mesh(m));
            }
        }
        Scene::Run => paint_rect(p, r, radius, |q| {
            let y = (q.y - r.top()) / r.height();
            pal().bg.gamma_multiply((0.38 + 0.5 * y * y) * force)
        }),
        _ => {}
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// En cuántas partes se dibuja cada esquina.
fn parts(radius: f32) -> usize {
    (radius * 0.6).clamp(7.0, 40.0) as usize
}

/// Contorno de un panel de esquinas redondas, como polígono convexo.
fn outline(r: Rect, radius: f32, n: usize) -> Vec<Pos2> {
    let k = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let turn = std::f32::consts::TAU / 4.0;
    [(r.right_bottom() - vec2(k, k), 0.0), (r.left_bottom() + vec2(k, -k), 1.0), (r.min + vec2(k, k), 2.0), (r.right_top() + vec2(-k, k), 3.0)]
        .into_iter()
        .flat_map(|(c, q)| (0..=n).map(move |i| c + Vec2::angled((q + i as f32 / n as f32) * turn) * k))
        .collect()
}

/// La parte de un polígono convexo que cae dentro de otro.
fn clip(mut poly: Vec<Pos2>, by: &[Pos2]) -> Vec<Pos2> {
    for i in 0..by.len() {
        let (a, b) = (by[i], by[(i + 1) % by.len()]);
        if (b - a).length_sq() < 1e-6 {
            continue;
        }
        let out = |q: Pos2| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
        if poly.iter().all(|q| out(*q) >= -1e-3) {
            continue;
        }
        let mut kept = Vec::with_capacity(poly.len() + 1);
        for k in 0..poly.len() {
            let (q, n) = (poly[k], poly[(k + 1) % poly.len()]);
            let (dq, dn) = (out(q), out(n));
            if dq >= 0.0 {
                kept.push(q);
            }
            if (dq >= 0.0) != (dn >= 0.0) {
                kept.push(q + (n - q) * (dq / (dq - dn)));
            }
        }
        poly = kept;
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    poly
}

fn fan(m: &mut Mesh, poly: &[Pos2], at: impl Fn(Pos2) -> (Pos2, Color32)) {
    if poly.len() < 3 {
        return;
    }
    let first = m.vertices.len() as u32;
    for &pos in poly {
        let (uv, color) = at(pos);
        m.vertices.push(eframe::egui::epaint::Vertex { pos, uv, color });
    }
    for k in 1..poly.len() as u32 - 1 {
        m.add_triangle(first, first + k, first + k + 1);
    }
}

/// Cuánto se ve la imagen en ese punto: los bordes se funden, salvo los que tocan el del panel.
fn veil(l: &Layer, panel: Rect, r: Rect, q: Pos2) -> f32 {
    if l.round {
        let half = r.width() / 2.0;
        // Al menos punto y medio, para que el borde no salga dentado.
        let edge = l.soft.max(1.5 / half.max(1.0));
        return ease((1.0 - (q - r.center()).length() / half) / edge);
    }
    let (w, h) = (r.width() * l.soft * 0.5, r.height() * l.soft * 0.5);
    let side = |inside: bool, far: f32, len: f32| if inside && len > 0.5 { ease(far / len) } else { 1.0 };
    side(r.left() > panel.left() + 1.0, q.x - r.left(), w)
        * side(r.right() < panel.right() - 1.0, r.right() - q.x, w)
        * side(r.top() > panel.top() + 1.0, q.y - r.top(), h)
        * side(r.bottom() < panel.bottom() - 1.0, r.bottom() - q.y, h)
}

/// Pinta una imagen recortada: `whole` es lo que mide el recorte entero, y `r`, lo que se ve.
fn patch(p: &Painter, panel: Rect, radius: f32, tex: &impl Sheet, whole: Rect, r: Rect, l: &Layer) {
    let [cl, ct, cr, cb] = l.crop;
    let point = |q: Pos2| {
        let t = (q - whole.min) / whole.size();
        let x = if l.flip { 1.0 - t.x } else { t.x };
        (pos2(cl + (cr - cl) * x, ct + (cb - ct) * t.y), Color32::WHITE.gamma_multiply(l.alpha * veil(l, panel, r, q)))
    };
    // Por dentro del borde del panel, y luego una orilla de un punto que se desvanece: así el
    // redondeo sale suave.
    let edge = outline(panel.shrink(0.5), radius - 0.5, parts(radius));
    let calm = panel.shrink(radius * 0.3 + 1.0);
    let mut m = Mesh::with_texture(tex.at(whole.height() / (cb - ct) * p.pixels_per_point()));
    let mut cell = |poly: Vec<Pos2>| {
        if poly.iter().all(|q| calm.contains(*q)) {
            fan(&mut m, &poly, point);
        } else {
            fan(&mut m, &clip(poly, &edge), point);
        }
    };
    if l.round {
        let half = r.width() / 2.0;
        let soft = l.soft.max(1.5 / half.max(1.0)).min(1.0);
        let rings: Vec<f32> = std::iter::once(0.0).chain((0..=6).map(|k| 1.0 - soft + soft * k as f32 / 6.0)).collect();
        const N: usize = 72;
        for pair in rings.windows(2).filter(|w| w[1] > w[0]) {
            for k in 0..N {
                let at = |k: usize, d: f32| r.center() + Vec2::angled(k as f32 / N as f32 * std::f32::consts::TAU) * half * d;
                let mut poly = vec![at(k, pair[0]), at(k, pair[1]), at(k + 1, pair[1])];
                if pair[0] > 0.0 {
                    poly.push(at(k + 1, pair[0]));
                }
                cell(poly);
            }
        }
    } else {
        let seen = r.intersect(panel);
        if !seen.is_positive() {
            return;
        }
        let n = if l.soft > 0.0 { 20 } else { 1 };
        // Las divisiones siguen a la imagen, no a lo visible, para que el fundido no tiemble al moverla.
        let cut = |a: f32, z: f32, from: f32, to: f32| -> Vec<f32> {
            let mut v: Vec<f32> = (0..=n).map(|k| a + (z - a) * k as f32 / n as f32).filter(|x| *x > from && *x < to).collect();
            v.insert(0, from);
            v.push(to);
            v
        };
        let (xs, ys) = (cut(r.left(), r.right(), seen.left(), seen.right()), cut(r.top(), r.bottom(), seen.top(), seen.bottom()));
        for x in xs.windows(2) {
            for y in ys.windows(2) {
                cell(vec![pos2(x[0], y[0]), pos2(x[1], y[0]), pos2(x[1], y[1]), pos2(x[0], y[1])]);
            }
        }
    }
    let far = outline(panel.expand(0.5), radius + 0.5, parts(radius));
    // Una imagen que no llega al borde no tiene orilla ahí.
    let reach = r.expand(1.0);
    let frame = [reach.left_top(), reach.right_top(), reach.right_bottom(), reach.left_bottom()];
    if !calm.contains_rect(r) {
        for i in 0..edge.len() {
            let j = (i + 1) % edge.len();
            fan(&mut m, &clip(vec![edge[i], edge[j], far[j], far[i]], &frame), |q| {
                let (uv, color) = point(q);
                (uv, color.gamma_multiply((0.5 - beyond(panel, radius, q)).clamp(0.0, 1.0)))
            });
        }
    }
    p.add(Shape::mesh(m));
}

/// A qué distancia queda un punto del borde redondo del panel; negativa por dentro.
fn beyond(r: Rect, radius: f32, q: Pos2) -> f32 {
    let d = (q - r.center()).abs() - r.size() / 2.0 + Vec2::splat(radius);
    d.max(Vec2::ZERO).length() + d.x.max(d.y).min(0.0) - radius
}

/// Redondeo del icono, sobre su lado.
pub const ROUND: f32 = 0.27;

/// El icono: sus capas sobre los colores de la plantilla, o el emblema si no hay imágenes.
pub fn icon(p: &Painter, r: Rect, layers: &[Layer], art: &Art) {
    let radius = r.width() * ROUND;
    paint_rect(p, r, radius, |q| pal().accent_low.lerp_to_gamma(pal().bg, (q.y - r.top()) / r.height() * 0.6));
    if layers.iter().any(|l| l.picture().is_some_and(|n| art.named(n).is_some())) {
        show(p, r, radius, Scene::Icon, layers, &Env { glow: 0.0, ..Env::still(art, Scene::Icon) });
    } else {
        emblem(p, art, r.center_bottom() - vec2(0.0, r.height() * 0.19), r.height() * 0.64, r.width() * 0.86);
    }
}

/// El mismo icono en píxeles, para Windows.
pub fn raster(layers: &[Layer], art: &Art, side: usize) -> Option<image::RgbaImage> {
    if !layers.iter().any(|l| !l.hidden && l.picture().is_some_and(|n| art.named(n).is_some())) {
        return None;
    }
    let panel = Rect::from_min_size(Pos2::ZERO, Vec2::splat(side as f32));
    let (top, low) = (pal().accent_low, pal().accent_low.lerp_to_gamma(pal().bg, 0.6));
    let round = side as f32 * ROUND;
    let spots: Vec<(&Layer, &Pic, Rect, Rect)> = layers
        .iter()
        .filter(|l| !l.hidden)
        .filter_map(|l| {
            let (q, r) = (art.named(l.picture()?)?, l.place(panel, art)?);
            let whole = Rect::from_center_size(r.center(), vec2(l.size * l.aspect(art)?, l.size) * panel.height());
            Some((l, q, r, if l.round { whole } else { r }))
        })
        .collect();
    let mut out = Vec::with_capacity(side * side * 4);
    for i in 0..side * side {
        let q = pos2((i % side) as f32 + 0.5, (i / side) as f32 + 0.5);
        let back = top.lerp_to_gamma(low, q.y / side as f32);
        let mut c = [back.r(), back.g(), back.b()].map(f32::from);
        for (l, pic, r, whole) in &spots {
            if !r.contains(q) {
                continue;
            }
            let t = (q - whole.min) / whole.size();
            let x = if l.flip { 1.0 - t.x } else { t.x };
            let [cl, ct, cr, cb] = l.crop;
            let s = pic.sample(cl + (cr - cl) * x, ct + (cb - ct) * t.y);
            let a = l.alpha * veil(l, panel, *r, q);
            (0..3).for_each(|k| c[k] += (s[k] - c[k] * s[3]) * a);
        }
        // Esquinas redondas, con el borde suave.
        out.extend(c.map(|v| v.round() as u8));
        out.push(((0.5 - beyond(panel, round, q)).clamp(0.0, 1.0) * 255.0) as u8);
    }
    image::RgbaImage::from_raw(side as u32, side as u32, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorta_por_el_borde_redondo() {
        let panel = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 100.0));
        let edge = outline(panel, 20.0, 9);
        let area = |v: &[Pos2]| (0..v.len()).map(|i| { let (a, b) = (v[i], v[(i + 1) % v.len()]); a.x * b.y - b.x * a.y }).sum::<f32>().abs() / 2.0;
        let quad = |r: Rect| vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        // Un cuadro mayor que el panel queda en el panel; uno de dentro, igual; uno de fuera, en nada.
        let all = clip(quad(panel.expand(50.0)), &edge);
        assert!((area(&all) - area(&edge)).abs() < 1.0 && area(&all) < 20_000.0);
        let inner = Rect::from_center_size(panel.center(), vec2(40.0, 40.0));
        assert_eq!(clip(quad(inner), &edge), quad(inner));
        assert!(clip(quad(panel.translate(vec2(500.0, 0.0))), &edge).is_empty());
    }

    #[test]
    fn el_borde_redondo_es_suave() {
        let panel = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        for radius in [13.0, 27.0, 78.0f32.min(50.0)] {
            let (a, b) = (outline(panel.shrink(0.5), radius - 0.5, 9), outline(panel.expand(0.5), radius + 0.5, 9));
            assert_eq!(a.len(), b.len());
            assert!(a.iter().all(|q| (beyond(panel, radius, *q) + 0.5).abs() < 0.02));
            assert!(b.iter().all(|q| (beyond(panel, radius, *q) - 0.5).abs() < 0.02));
        }
        assert!(beyond(panel, 20.0, pos2(50.0, 50.0)) < -40.0 && beyond(panel, 20.0, Pos2::ZERO) > 5.0);
    }

    #[test]
    fn se_queda_en_su_lado() {
        let art = Layer { size: 0.5, ..Default::default() };
        let (small, big) = (Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0)), Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 400.0)));
        for (x, side) in [(60.0, Side::Left), (200.0, Side::Center), (330.0, Side::Right)] {
            let mut l = art.clone();
            l.move_to(small, pos2(x, 100.0));
            assert_eq!(l.side, side);
            let far = |r: Rect, l: &Layer| match l.side { Side::Left => l.x, Side::Center => l.x, Side::Right => l.x } * r.height();
            assert_eq!(far(big, &l), far(small, &l) * 2.0);
        }
    }

    #[test]
    fn doma_lo_imposible() {
        let mut l = Layer { x: f32::NAN, size: 1e9, crop: [0.9, 0.0, 0.1, f32::INFINITY], alpha: -3.0, ..Default::default() };
        l.tame();
        assert_eq!((l.x, l.size, l.crop, l.alpha), (0.0, 6.0, [0.0, 0.0, 1.0, 1.0], 0.0));
        let c = fill(1.0, 2.0);
        assert!((c[3] - c[1] - 0.5).abs() < 1e-6 && c[1] < 0.25);
    }
}
