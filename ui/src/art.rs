//! El cielo, el sombrero de la app y el personaje que ponga el usuario. Sus imágenes se copian a
//! la carpeta de datos, para que no falten si mueve el original, y no salen de su PC.

use std::path::{Path, PathBuf};

use anisub_core::i18n::tr;
use anisub_core::tf;
use eframe::egui::{self, pos2, vec2, Color32, ColorImage, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions};
use image::{imageops::FilterType, DynamicImage, GenericImageView, RgbaImage};

use crate::circle::Circle;
use crate::skins::Sky;
use crate::theme::{from_hsl, hsl, pal, way, Rgb, EXPLOSION};
use crate::widgets::{cover, glow};

/// Más que esto solo ocupa memoria de vídeo.
pub const MOST: usize = 12;

/// Qué hace el personaje en cada sitio. Con varias imágenes, cada papel usa una distinta.
#[derive(Clone, Copy)]
pub enum Pose {
    Home,
    Cast,
    Listen,
    Happy,
}

/// Una imagen recién leída, todavía sin subir a la gráfica.
pub struct Picture {
    /// La imagen, y la misma cada vez a la mitad.
    pub img: Vec<ColorImage>,
    /// En pequeño, para componer el icono de la ventana.
    pub small: RgbaImage,
    /// Dónde está la cabeza: izquierda, arriba, derecha y abajo, de 0 a 1.
    pub head: [f32; 4],
    pub cut: bool,
    /// Propuestas de colores para una plantilla, sacadas de ella.
    pub colors: Vec<[Rgb; 3]>,
}

pub struct Pic {
    pub path: PathBuf,
    /// Nombre del archivo, que es como la llaman las capas.
    pub name: String,
    pub tex: Shown,
    small: RgbaImage,
    pub head: [f32; 4],
    /// Recortada, con fondo transparente: se pone de pie sobre el cielo. Si no, es una foto.
    pub cut: bool,
    pub colors: Vec<[Rgb; 3]>,
}

/// Algo que se puede dibujar: su forma, y qué textura conviene para verlo a ese alto.
pub trait Sheet {
    fn aspect_ratio(&self) -> f32;
    fn at(&self, px: f32) -> egui::TextureId;
}

impl Sheet for TextureHandle {
    fn aspect_ratio(&self) -> f32 {
        TextureHandle::aspect_ratio(self)
    }
    fn at(&self, _: f32) -> egui::TextureId {
        self.id()
    }
}

/// Una imagen a varios tamaños. Reducir mucho una textura de golpe la llena de motas, así que se
/// dibuja la más pequeña que no haya que agrandar.
pub struct Shown(Vec<TextureHandle>);

impl Shown {
    pub fn new(ctx: &egui::Context, name: &str, levels: Vec<ColorImage>) -> Shown {
        Shown(levels.into_iter().map(|l| ctx.load_texture(name, l, TextureOptions::LINEAR)).collect())
    }
}

impl Sheet for Shown {
    fn aspect_ratio(&self) -> f32 {
        self.0[0].aspect_ratio()
    }
    fn at(&self, px: f32) -> egui::TextureId {
        self.0.iter().rev().find(|t| t.resolution()[1] as f32 >= px).unwrap_or(&self.0[0]).id()
    }
}

/// La imagen y sus mitades. Se reduce con el color ya multiplicado por la transparencia: si no,
/// el color escondido bajo lo transparente asoma por los bordes.
fn levels(img: &RgbaImage) -> Vec<ColorImage> {
    let mut now = img.clone();
    for p in now.pixels_mut() {
        let a = p[3] as u16;
        (0..3).for_each(|i| p[i] = (p[i] as u16 * a / 255) as u8);
    }
    let mut out = Vec::new();
    loop {
        let (w, h) = now.dimensions();
        out.push(ColorImage::from_rgba_premultiplied([w as usize, h as usize], &now));
        if w.min(h) < 40 {
            return out;
        }
        now = image::imageops::resize(&now, w / 2, h / 2, FilterType::Triangle);
    }
}

impl Pic {
    /// Color en ese punto de la imagen, de 0 a 1, suavizado entre vecinos y ya multiplicado por su
    /// transparencia, que va al final de 0 a 1.
    pub fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (w, h) = self.small.dimensions();
        let (x, y) = ((u * w as f32 - 0.5).clamp(0.0, w as f32 - 1.0), (v * h as f32 - 0.5).clamp(0.0, h as f32 - 1.0));
        let (x0, y0) = (x as u32, y as u32);
        let mut c = [0.0; 4];
        for (px, kx) in [(x0, 1.0 - x.fract()), ((x0 + 1).min(w - 1), x.fract())] {
            for (py, ky) in [(y0, 1.0 - y.fract()), ((y0 + 1).min(h - 1), y.fract())] {
                let q = self.small.get_pixel(px, py);
                let a = q[3] as f32 / 255.0 * kx * ky;
                (0..3).for_each(|i| c[i] += q[i] as f32 * a);
                c[3] += a;
            }
        }
        c
    }
}

pub struct Art {
    pub hat: Shown,
    /// Sin cielo, el fondo es liso.
    pub sky: Option<TextureHandle>,
    pub pics: Vec<Pic>,
}

/// El sombrero y el fondo con los colores de una plantilla.
pub struct Dress {
    pub hat: Vec<ColorImage>,
    pub sky: Option<ColorImage>,
}

const HAT: &[u8] = include_bytes!("../arte/sombrero.png");
const DUSK: &[u8] = include_bytes!("../arte/cielo.jpg");
const VALLEY: &[u8] = include_bytes!("../arte/valle.jpg");
const CLOUDS: &[u8] = include_bytes!("../arte/nubes.jpg");
const BRANCHES: &[u8] = include_bytes!("../arte/ramas.jpg");
const FOREST: &[u8] = include_bytes!("../arte/bosque.jpg");

/// `own` es la imagen de fondo del usuario, si puso una.
pub fn dress(colors: [Rgb; 3], sky: &Sky, own: Option<&Path>) -> Dress {
    let ours = |b: &[u8]| {
        let mut img = image::load_from_memory(b).map(|i| i.to_rgba8()).unwrap_or_else(|_| RgbaImage::new(1, 1));
        if colors != EXPLOSION {
            tint(&mut img, colors);
        }
        img
    };
    let sky = match own.and_then(|p| std::fs::read(p).ok()).and_then(|b| image::load_from_memory(&b).ok()) {
        Some(img) => Some(color(&if img.width().max(img.height()) > 2200 { img.thumbnail(2200, 2200) } else { img }.to_rgba8())),
        None => match sky {
            Sky::Plain => None,
            Sky::Valley => Some(color(&ours(VALLEY))),
            Sky::Clouds => Some(color(&ours(CLOUDS))),
            Sky::Branches => Some(color(&ours(BRANCHES))),
            Sky::Forest => Some(color(&ours(FOREST))),
            Sky::Dusk | Sky::Own(_) => Some(color(&ours(DUSK))),
        },
    };
    Dress { hat: levels(&ours(HAT)), sky }
}

/// El arte de la app va del carmesí al dorado: ese camino se lleva al de los colores nuevos.
fn tint(img: &mut RgbaImage, [main, second, night]: [Rgb; 3]) {
    let (from, to) = (hsl(EXPLOSION[0]), hsl(EXPLOSION[1]));
    let ((ha, sa, _), (hb, sb, _), (_, _, dark)) = (hsl(main), hsl(second), hsl(night));
    let (span, new) = (way(from.0, to.0), way(ha, hb));
    let low = (dark.min(0.11) / 0.073).max(0.6);
    // Entre colores opuestos no hay camino bonito: manda el principal, y el otro queda en las luces.
    let far = new.abs() > 80.0;
    let paint = |p: &mut [u8]| {
        if p[3] == 0 {
            return;
        }
        let (h, s, l) = hsl([p[0], p[1], p[2]]);
        let mut t = (way(from.0, h) / span).clamp(0.0, 1.0);
        if far {
            let k = ((t - 0.70) / 0.25).clamp(0.0, 1.0) * ((l - 0.45) / 0.3).clamp(0.0, 1.0);
            t = k * k * (3.0 - 2.0 * k);
        }
        let l = if l < 0.12 { l * low } else { l };
        let c = if far {
            let (a, b) = (from_hsl(ha, s * sa / from.1, l), from_hsl(hb, s * sb / to.1, l));
            [0, 1, 2].map(|i| (a[i] as f32 * (1.0 - t) + b[i] as f32 * t) as u8)
        } else {
            from_hsl(ha + new * t, s * ((sa / from.1) * (1.0 - t) + (sb / to.1) * t), l)
        };
        p[..3].copy_from_slice(&c);
    };
    // Dos millones de puntos: entre varios hilos no se nota la espera.
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    let size = (img.len() / 4).div_ceil(hands).max(1) * 4;
    std::thread::scope(|s| {
        for part in img.chunks_mut(size) {
            s.spawn(|| part.chunks_exact_mut(4).for_each(paint));
        }
    });
}

/// ¿Es de verdad una imagen, y de un tamaño normal?
pub fn valid(bytes: &[u8]) -> bool {
    let size = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok());
    size.is_some_and(|(w, h)| (32..=12_000).contains(&w) && (32..=12_000).contains(&h))
}

/// Con mipmaps no se ve dentada en pequeño.
fn smooth() -> TextureOptions {
    TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR }
}

pub fn is_image(p: &Path) -> bool {
    p.extension().is_some_and(|e| ["png", "jpg", "jpeg", "webp"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn color(img: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img)
}

/// La misma imagen, reducida si la gráfica no admite una tan grande.
fn fit(img: ColorImage, most: usize) -> ColorImage {
    let [w, h] = img.resolution();
    if w.max(h) <= most {
        return img;
    }
    let Some(full) = RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec()) else { return img };
    color(&DynamicImage::from(full).resize(most as u32, most as u32, FilterType::Triangle).to_rgba8())
}

/// Lee una imagen. Con `clear` le quita el fondo si es liso.
pub fn open(path: &Path, clear: bool) -> Result<Picture, String> {
    let bytes = std::fs::read(path).map_err(|e| tf!("No pude leer esa imagen: {}", e))?;
    let img = image::load_from_memory(&bytes).map_err(|_| tr("Esa imagen no se puede abrir. Prueba con un .png, .jpg o .webp."))?;
    if img.width() < 32 || img.height() < 32 {
        return Err(tr("Esa imagen es demasiado pequeña.").into());
    }
    Ok(prepare(img, clear))
}

fn prepare(img: DynamicImage, clear: bool) -> Picture {
    let mut img = if img.width().max(img.height()) > 2000 { img.thumbnail(2000, 2000) } else { img }.to_rgba8();
    if clear {
        knock_out(&mut img);
    }
    let empty = img.pixels().filter(|p| p[3] < 30).count();
    let cut = empty * 12 > (img.width() * img.height()) as usize;
    let img = if cut { trim(&img) } else { img };
    let (x, y, side) = head(&img, cut);
    let (w, h) = (img.width() as f32, img.height() as f32);
    let head = [x as f32 / w, y as f32 / h, (x + side) as f32 / w, (y + side) as f32 / h];
    let most = img.width().max(img.height()).min(512);
    let small = DynamicImage::from(img.clone()).resize(most, most, FilterType::Triangle).to_rgba8();
    let step = (img.len() / 4 / 60_000).max(1);
    let colors = crate::skins::from_image(img.pixels().step_by(step).filter(|p| p[3] > 200).map(|p| [p[0], p[1], p[2]]));
    Picture { head, small, img: levels(&img), cut, colors }
}

/// Quita un fondo liso: se parte del borde y se avanza mientras el color no cambie. Los adornos
/// sueltos que queden flotando se van con él.
fn knock_out(img: &mut RgbaImage) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let far = |a: [u8; 4], b: [u8; 4]| (0..3).map(|i| (a[i] as i32 - b[i] as i32).pow(2)).sum::<i32>();
    let rim: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect();
    let at = |img: &RgbaImage, i: usize| img.get_pixel((i % w) as u32, (i / w) as u32).0;
    // El color del borde: la mediana de cada canal.
    let base: [u8; 4] = std::array::from_fn(|c| {
        let mut v: Vec<u8> = rim.iter().map(|i| at(img, *i)[c]).collect();
        *v.select_nth_unstable(rim.len() / 2).1
    });
    const NEAR: i32 = 46 * 46;
    let (mut out, mut todo) = (vec![false; w * h], Vec::new());
    let next = |i: usize| {
        let (x, y) = (i % w, i / w);
        [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten()
    };
    for &i in &rim {
        if !out[i] && far(at(img, i), base) < NEAR {
            out[i] = true;
            todo.push(i);
        }
    }
    while let Some(i) = todo.pop() {
        for j in next(i) {
            if !out[j] && far(at(img, j), base) < NEAR {
                out[j] = true;
                todo.push(j);
            }
        }
    }
    // Lo que queda, por islas: se guardan la mayor y las que no sean migajas a su lado.
    let (mut isle, mut sizes) = (vec![0u32; w * h], vec![0usize]);
    for i in 0..w * h {
        if out[i] || isle[i] != 0 {
            continue;
        }
        let id = sizes.len() as u32;
        sizes.push(0);
        isle[i] = id;
        todo.push(i);
        while let Some(i) = todo.pop() {
            sizes[id as usize] += 1;
            for j in next(i) {
                if !out[j] && isle[j] == 0 {
                    isle[j] = id;
                    todo.push(j);
                }
            }
        }
    }
    let big = sizes.iter().copied().max().unwrap_or(0);
    for i in 0..w * h {
        let gone = out[i] || sizes[isle[i] as usize] * 12 < big;
        let edge = !gone && next(i).any(|j| out[j]);
        let q = img.get_pixel_mut((i % w) as u32, (i / w) as u32);
        if gone {
            q.0 = [q[0], q[1], q[2], 0];
        } else if edge {
            // El contorno lleva mezcla del fondo: medio transparente no deja halo.
            q[3] = q[3].min((far(q.0, base) as f32 / (150.0 * 150.0) * 255.0).clamp(70.0, 255.0) as u8);
        }
    }
}

/// Quita el borde vacío, para que la figura pise el suelo.
fn trim(img: &RgbaImage) -> RgbaImage {
    let (mut a, mut b) = ((u32::MAX, u32::MAX), (0, 0));
    for (x, y, p) in img.enumerate_pixels().filter(|(_, _, p)| p[3] >= 30) {
        let _ = p;
        a = (a.0.min(x), a.1.min(y));
        b = (b.0.max(x), b.1.max(y));
    }
    if a.0 > b.0 {
        return img.clone();
    }
    img.view(a.0, a.1, b.0 - a.0 + 1, b.1 - a.1 + 1).to_image()
}

/// Cuadrado donde suele estar la cabeza: arriba y, si está recortada, donde hay más figura.
fn head(img: &RgbaImage, cut: bool) -> (u32, u32, u32) {
    let (w, h) = img.dimensions();
    let tall = h as f32 / w as f32;
    let side = if tall > 1.4 { (h as f32 * if cut { 0.42 } else { 0.5 }).min(w as f32) } else { w.min(h) as f32 * 0.86 }.max(1.0) as u32;
    let middle = if cut {
        let (sum, n) = img.enumerate_pixels().filter(|(_, y, p)| *y < side && p[3] > 128).fold((0u64, 0u64), |(s, n), (x, _, _)| (s + x as u64, n + 1));
        sum.checked_div(n).map_or(w / 2, |x| x as u32)
    } else {
        w / 2
    };
    (middle.saturating_sub(side / 2).min(w - side), 0, side)
}

impl Art {
    pub fn new(ctx: &egui::Context) -> Art {
        let d = dress(EXPLOSION, &Sky::Dusk, None);
        let mut art = Art { hat: Shown(Vec::new()), sky: None, pics: Vec::new() };
        art.wear(ctx, d);
        art
    }

    pub fn wear(&mut self, ctx: &egui::Context, d: Dress) {
        self.hat = Shown::new(ctx, "hat", d.hat);
        self.sky = d.sky.map(|s| ctx.load_texture("sky", fit(s, ctx.input(|i| i.max_texture_side)), smooth()));
    }

    pub fn pic(&self, pose: Pose) -> Option<&Pic> {
        self.pics.get(pose as usize % self.pics.len().max(1))
    }

    /// La figura para ese papel, si es de las recortadas.
    pub fn figure(&self, pose: Pose) -> Option<&Pic> {
        self.pic(pose).filter(|p| p.cut).or_else(|| self.pics.iter().find(|p| p.cut))
    }

    pub fn named(&self, name: &str) -> Option<&Pic> {
        self.pics.iter().find(|p| p.name == name)
    }

    /// Coloca una imagen en el orden que manda `order`.
    pub fn put(&mut self, ctx: &egui::Context, path: PathBuf, p: Picture, order: &[PathBuf]) {
        let tex = Shown::new(ctx, "own", p.img);
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.pics.retain(|q| q.path != path);
        self.pics.push(Pic { path, name, tex, small: p.small, head: p.head, cut: p.cut, colors: p.colors });
        self.keep(order);
    }

    /// Se queda con las imágenes de la plantilla puesta, en su orden.
    pub fn keep(&mut self, order: &[PathBuf]) {
        self.pics.retain(|q| order.contains(&q.path));
        self.pics.sort_by_key(|q| order.iter().position(|o| *o == q.path));
    }
}

/// El icono de la app, con los colores de una plantilla.
pub fn icon(colors: [Rgb; 3]) -> RgbaImage {
    let mut i = image::load_from_memory(include_bytes!("../arte/icono.png")).map(|i| i.to_rgba8()).unwrap_or_else(|_| RgbaImage::new(256, 256));
    if colors != EXPLOSION {
        tint(&mut i, colors);
    }
    i
}

const ALL: Rect = Rect { min: Pos2::ZERO, max: pos2(1.0, 1.0) };

/// Dibuja la imagen entera, apoyada en `foot` (centro de su base), sin pasar de ese alto y ancho.
pub fn stand(p: &Painter, t: &impl Sheet, foot: Pos2, h: f32, w: f32) {
    let h = h.min(w / t.aspect_ratio());
    let size = vec2(h * t.aspect_ratio(), h);
    p.image(t.at(h * p.pixels_per_point()), Rect::from_min_size(foot - vec2(size.x / 2.0, h), size), ALL, Color32::WHITE);
}

/// Lo que hay donde aún no hay personaje: el sombrero, que va con la estrella y sus runas, o un
/// destello con los demás círculos.
pub fn emblem(p: &Painter, art: &Art, foot: Pos2, h: f32, w: f32) {
    if pal().circle == Circle::Star {
        return stand(p, &art.hat, foot, h, w);
    }
    let (c, r) = (foot - vec2(0.0, h * 0.5), h * 0.46);
    glow(p, c, r * 1.8, pal().gold.gamma_multiply(0.25));
    let tip = |k: usize| c + egui::Vec2::angled((k as f32 / 8.0 - 0.25) * std::f32::consts::TAU) * if k % 2 == 0 { r } else { r * 0.26 };
    // Cuatro rombos desde el centro: un solo polígono hundido no se rellena bien.
    for k in [0, 2, 4, 6] {
        p.add(Shape::convex_polygon(vec![c, tip((k + 7) % 8), tip(k), tip(k + 1)], if k % 4 == 0 { pal().gold } else { pal().ember }, egui::Stroke::NONE));
    }
}

/// Recorte redondo de la parte alta de una foto.
pub fn portrait(p: &Painter, t: &impl Sheet, c: Pos2, r: f32) {
    let a = t.aspect_ratio();
    let uv = if a < 1.0 { Rect::from_min_size(pos2(0.0, (1.0 - a) * 0.08), vec2(1.0, a)) } else { Rect::from_center_size(pos2(0.5, 0.5), vec2(1.0 / a, 1.0)) };
    let mut m = Mesh::with_texture(t.at(2.0 * r / uv.height() * p.pixels_per_point()));
    let at = |d: egui::Vec2| (c + d * r, uv.center() + vec2(d.x * uv.width(), d.y * uv.height()) / 2.0);
    let mut vertex = |d: egui::Vec2| {
        let (pos, uv) = at(d);
        m.vertices.push(egui::epaint::Vertex { pos, uv, color: Color32::WHITE });
    };
    vertex(vec2(0.0, 0.0));
    const N: u32 = 96;
    for k in 0..N {
        let a = k as f32 / N as f32 * std::f32::consts::TAU;
        vertex(vec2(a.cos(), a.sin()));
    }
    for k in 0..N {
        m.add_triangle(0, 1 + k, 1 + (k + 1) % N);
    }
    p.add(Shape::mesh(m));
}

/// El fondo de la plantilla: el cielo, o liso con un resplandor.
pub fn ground(p: &Painter, r: Rect, art: &Art, round: CornerRadius) {
    match &art.sky {
        Some(t) => cover(p, r, t, round, Color32::WHITE),
        None => {
            p.rect_filled(r, round, pal().surface);
            glow(&p.with_clip_rect(r.intersect(p.clip_rect())), pos2(r.right() - r.width() * 0.25, r.bottom()), r.width().max(r.height()) * 0.7, pal().accent_low.gamma_multiply(0.5));
        }
    }
}

/// Foto a la derecha de un panel ancho, de `w` de ancho, fundida con lo que haya a su izquierda.
pub fn beside(p: &Painter, r: Rect, t: &impl Sheet, w: f32, round: CornerRadius) {
    let at = Rect::from_min_max(pos2(r.right() - w, r.top()), r.max);
    // Lo que no cabe se corta; de alto, sobre todo por abajo: la cara suele estar arriba.
    let (img, hole) = (t.aspect_ratio(), at.aspect_ratio());
    let keep = if hole > img { vec2(1.0, img / hole) } else { vec2(hole / img, 1.0) };
    let from = pos2((1.0 - keep.x) / 2.0, (1.0 - keep.y) * 0.24);
    let uv = |q: Pos2| from + vec2((q.x - at.left()) / at.width() * keep.x, (q.y - at.top()) / at.height() * keep.y);
    let soft = at.left() + w * 0.42;
    let tex = t.at(at.height() / keep.y * p.pixels_per_point());
    let mut m = Mesh::with_texture(tex);
    const N: u32 = 16;
    for k in 0..=N {
        let f = k as f32 / N as f32;
        let x = at.left() + (soft - at.left()) * f;
        for y in [at.top(), at.bottom()] {
            let pos = pos2(x, y);
            m.vertices.push(egui::epaint::Vertex { pos, uv: uv(pos), color: Color32::WHITE.gamma_multiply(f * f * (3.0 - 2.0 * f)) });
        }
    }
    for k in 0..N {
        m.add_triangle(k * 2, k * 2 + 1, k * 2 + 2);
        m.add_triangle(k * 2 + 1, k * 2 + 2, k * 2 + 3);
    }
    p.add(Shape::mesh(m));
    let rest = Rect::from_min_max(pos2(soft, at.top()), at.max);
    let part = Rect::from_min_max(uv(rest.min), uv(rest.max));
    p.add(egui::epaint::RectShape::filled(rest, CornerRadius { nw: 0, sw: 0, ..round }, Color32::WHITE).with_texture(tex, part));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_fondo_cabe_en_la_grafica() {
        let img = || ColorImage::filled([2200, 900], egui::Color32::from_rgb(200, 30, 40));
        assert_eq!((fit(img(), 2048).resolution(), fit(img(), 8192).resolution()), ([2048, 838], [2200, 900]));
        assert_eq!(fit(img(), 2048).pixels()[5], egui::Color32::from_rgb(200, 30, 40));
    }
    use image::Rgba;

    #[test]
    fn tine_el_arte_de_la_app() {
        let blue = [[40, 90, 220], [120, 230, 220], [12, 16, 26]];
        let mut img = RgbaImage::from_fn(2, 1, |x, _| if x == 0 { Rgba([0xD9, 0x2B, 0x3A, 255]) } else { Rgba([0xE9, 0xC4, 0x6A, 255]) });
        tint(&mut img, blue);
        let hue = |x| hsl([img.get_pixel(x, 0)[0], img.get_pixel(x, 0)[1], img.get_pixel(x, 0)[2]]).0;
        assert!((hue(0) - hsl(blue[0]).0).abs() < 4.0 && (hue(1) - hsl(blue[1]).0).abs() < 4.0, "{} {}", hue(0), hue(1));
        // Los de esta imagen (carmesí con dorado) salen de ella misma.
        let sky = prepare(image::load_from_memory(DUSK).unwrap(), false).colors[0];
        assert!(!(25.0..330.0).contains(&hsl(sky[0]).0), "{sky:?}");
        // Opuestos: el principal se queda con casi todo, sin pasar por el malva ni el verde.
        let mut img = RgbaImage::from_fn(60, 1, |x, _| { let c = from_hsl(355.0 + x as f32 * 0.8, 0.7, 0.4); Rgba([c[0], c[1], c[2], 255]) });
        tint(&mut img, [[0xEE, 0x62, 0x1F], [0x7C, 0xC0, 0xF5], [15, 18, 26]]);
        assert!(img.pixels().all(|p| way(hsl([p[0], p[1], p[2]]).0, 19.0).abs() < 6.0));
        let t = std::time::Instant::now();
        dress([[40, 90, 220], [120, 230, 220], [12, 16, 26]], &Sky::Valley, None);
        eprintln!("vestir: {:?}", t.elapsed());
        assert!(!valid(b"hola") && dress(EXPLOSION, &Sky::Plain, None).sky.is_none());
    }

    #[test]
    fn distingue_fotos_de_figuras() {
        let photo = prepare(RgbaImage::from_pixel(300, 400, Rgba([9, 9, 9, 255])).into(), false);
        assert!(!photo.cut && photo.img[0].resolution() == [300, 400]);
        // Una figura a la derecha de un lienzo vacío: se recorta y la cara sale de ella.
        let mut img = RgbaImage::new(400, 400);
        (100..400).for_each(|y| (250..350).for_each(|x| img.put_pixel(x, y, Rgba([200, 30, 40, 255]))));
        let cut = prepare(img.into(), false);
        assert!(cut.cut && cut.img[0].resolution() == [100, 300] && cut.head[3] < 0.5);
        // Vacía del todo: no falla.
        prepare(RgbaImage::new(64, 64).into(), true);
    }

    #[test]
    fn quita_un_fondo_liso() {
        // Fondo casi blanco con un adorno suelto, y una figura con un hueco blanco dentro.
        let mut img = RgbaImage::from_fn(200, 200, |x, y| Rgba([250 - (x % 3) as u8, 250, 248 - (y % 2) as u8, 255]));
        let mut block = |x0: u32, y0: u32, w: u32, h: u32, c: [u8; 3]| (y0..y0 + h).for_each(|y| (x0..x0 + w).for_each(|x| img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]))));
        block(60, 40, 90, 160, [220, 90, 140]);
        block(90, 80, 20, 20, [250, 250, 248]);
        block(10, 10, 12, 12, [255, 150, 180]);
        let p = prepare(img.clone().into(), true);
        assert!(p.cut && p.img[0].resolution() == [90, 160], "{:?}", p.img[0].resolution());
        // El hueco de dentro (los ojos, por ejemplo) no se toca.
        assert_eq!(p.small.get_pixel(40, 50)[3], 255);
        assert!(!prepare(img.into(), false).cut);
    }
}
