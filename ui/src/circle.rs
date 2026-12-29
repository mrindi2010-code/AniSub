//! Los círculos de invocación. Cada plantilla lleva el suyo: todos giran mientras el modelo
//! trabaja y se llenan de oro con el avance. Son dibujos propios, hechos con trazos.

use std::f32::consts::TAU;

use anisub_core::i18n::mark;
use eframe::egui::{vec2, Color32, Painter, Pos2, Shape, Stroke, Vec2};
use serde::{Deserialize, Serialize};

use crate::theme::pal;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Circle {
    None,
    /// Estrella de siete puntas y runas. El de Megumin.
    #[default]
    Star,
    Flower,
    Aura,
    Swirl,
    Petals,
    Moon,
    Flame,
    Vine,
}

pub const ALL: [(Circle, &str); 9] = [
    (Circle::Star, mark("Estrella y runas")),
    (Circle::Flower, mark("Flor arcana")),
    (Circle::Aura, mark("Rayos de energía")),
    (Circle::Swirl, mark("Espiral de viento")),
    (Circle::Flame, mark("Sol de fuego")),
    (Circle::Petals, mark("Flor de cerezo")),
    (Circle::Moon, mark("Luna y estrellas")),
    (Circle::Vine, mark("Enredadera")),
    (Circle::None, mark("Sin círculo")),
];

struct Pen<'a> {
    p: &'a Painter,
    c: Pos2,
    r: f32,
    thin: Stroke,
    bold: Stroke,
    /// Hay sitio para los detalles pequeños.
    fine: bool,
}

fn dir(a: f32) -> Vec2 {
    vec2(a.cos(), a.sin())
}

impl Pen<'_> {
    /// Punto a ese ángulo y a esa distancia del centro, de 0 a 1.
    fn at(&self, a: f32, k: f32) -> Pos2 {
        self.c + dir(a) * self.r * k
    }
    fn ring(&self, k: f32, s: Stroke) {
        self.p.circle_stroke(self.c, self.r * k, s);
    }
    fn line(&self, pts: Vec<Pos2>, s: Stroke) {
        self.p.add(Shape::line(pts, s));
    }
    fn closed(&self, pts: Vec<Pos2>, s: Stroke) {
        self.p.add(Shape::closed_line(pts, s));
    }
    fn arc(&self, from: f32, to: f32, k: f32, s: Stroke) {
        let n = ((to - from).abs() / TAU * 90.0).ceil().max(4.0) as usize;
        self.line((0..=n).map(|i| self.at(from + (to - from) * i as f32 / n as f32, k)).collect(), s);
    }
    fn dot(&self, at: Pos2, k: f32, s: Stroke) {
        self.p.circle(at, self.r * k, s.color.gamma_multiply(0.25), s);
    }
    /// Hoja o pétalo entre dos distancias del centro, con la punta hacia fuera.
    fn leaf(&self, a: f32, from: f32, to: f32, wide: f32, s: Stroke) {
        let (out, side) = (dir(a), dir(a + TAU / 4.0));
        let edge = |sign: f32| (0..=8).map(move |i| {
            let t = i as f32 / 8.0;
            (t, sign * wide * (t * std::f32::consts::PI).sin().powf(0.8))
        });
        let at = |(t, w): (f32, f32)| self.c + (out * (from + (to - from) * t) + side * w) * self.r;
        self.closed(edge(1.0).map(at).chain(edge(-1.0).rev().skip(1).take(7).map(at)).collect(), s);
    }
    /// Destello de cuatro puntas.
    fn spark(&self, at: Pos2, k: f32, s: Stroke) {
        let r = self.r * k;
        self.closed((0..8).map(|i| at + dir(i as f32 / 8.0 * TAU - TAU / 4.0) * if i % 2 == 0 { r } else { r * 0.28 }).collect(), s);
    }
}

/// Dibuja el círculo de la plantilla. `turn` son radianes; `charge`, de 0 a 1, lo llena de oro.
pub fn draw(p: &Painter, c: Pos2, r: f32, turn: f32, charge: f32, color: Color32) {
    let kind = pal().circle;
    if kind == Circle::None {
        return;
    }
    let pen = Pen {
        p,
        c,
        r,
        thin: Stroke::new((r / 90.0).clamp(0.8, 1.6), color.gamma_multiply(0.75)),
        bold: Stroke::new((r / 60.0).clamp(1.0, 2.4), color),
        fine: r >= 40.0,
    };
    match kind {
        Circle::None => {}
        Circle::Star => star(&pen, turn),
        Circle::Flower => flower(&pen, turn),
        Circle::Aura => aura(&pen, turn),
        Circle::Swirl => swirl(&pen, turn),
        Circle::Petals => petals(&pen, turn),
        Circle::Moon => moon(&pen, turn),
        Circle::Flame => flame(&pen, turn),
        Circle::Vine => vine(&pen, turn),
    }
    if charge > 0.0 {
        pen.arc(-TAU / 4.0, -TAU / 4.0 + charge.min(1.0) * TAU, 0.965, Stroke::new((r * 0.05).max(2.0), pal().gold));
    }
}

fn star(d: &Pen, turn: f32) {
    for (k, s) in [(1.0, d.bold), (0.93, d.thin), (0.72, d.bold), (0.68, d.thin), (0.40, d.thin)] {
        d.ring(k, s);
    }
    // La estrella gira al revés que las runas.
    let tips: Vec<Pos2> = (0..7).map(|k| d.at(-TAU / 4.0 - turn * 0.6 + k as f32 * 3.0 / 7.0 * TAU, 0.68)).collect();
    d.closed(tips.clone(), d.thin);
    tips.into_iter().for_each(|t| d.dot(t, 0.045, d.bold));
    if !d.fine {
        return;
    }
    // Runas: trazos sencillos, de pie hacia fuera.
    const RUNES: [&[(f32, f32)]; 5] = [
        &[(-0.5, 1.0), (-0.5, -1.0), (0.6, -0.1), (-0.5, 0.3)],
        &[(0.0, 1.0), (0.0, -1.0), (0.7, -0.3), (0.0, 0.2), (-0.7, -0.3)],
        &[(-0.6, 1.0), (0.0, -1.0), (0.6, 1.0), (-0.3, 0.1)],
        &[(-0.6, -1.0), (0.6, -0.2), (-0.6, 0.4), (0.6, 1.0)],
        &[(-0.6, 1.0), (-0.6, -0.6), (0.6, 0.6), (0.6, -1.0)],
    ];
    for k in 0..21 {
        let a = turn + k as f32 / 21.0 * TAU;
        let (out, side) = (dir(a), dir(a + TAU / 4.0));
        let at = d.at(a, 0.825);
        d.line(RUNES[k * 3 % 5].iter().map(|&(x, y)| at + side * x * d.r * 0.042 - out * y * d.r * 0.058).collect(), d.thin);
    }
}

/// Ocho círculos que se cruzan forman una flor; alrededor, hojas y escala, como en un grimorio.
fn flower(d: &Pen, turn: f32) {
    for (k, s) in [(1.0, d.bold), (0.95, d.thin), (0.66, d.bold), (0.625, d.thin), (0.11, d.bold)] {
        d.ring(k, s);
    }
    for k in 0..8 {
        let a = -turn * 0.6 + k as f32 / 8.0 * TAU;
        d.p.circle_stroke(d.at(a, 0.31), d.r * 0.31, d.thin);
        let b = turn + k as f32 / 8.0 * TAU;
        d.leaf(b, 0.69, 0.92, 0.055, d.bold);
        d.dot(d.at(b + TAU / 16.0, 0.80), 0.032, d.bold);
        if d.fine {
            d.line(vec![d.at(b + TAU / 16.0, 0.69), d.at(b + TAU / 16.0, 0.75)], d.thin);
            d.line(vec![d.at(b + TAU / 16.0, 0.85), d.at(b + TAU / 16.0, 0.92)], d.thin);
            d.line(vec![d.at(b, 0.70), d.at(b, 0.84)], d.thin);
        }
    }
    if d.fine {
        for k in 0..64 {
            let a = -turn * 0.3 + k as f32 / 64.0 * TAU;
            d.line(vec![d.at(a, 0.955), d.at(a, if k % 8 == 0 { 0.995 } else { 0.975 })], d.thin);
        }
    }
}

/// Anillos rotos, rayos que salen de dentro y chispas.
fn aura(d: &Pen, turn: f32) {
    for k in 0..3 {
        let a = turn + k as f32 / 3.0 * TAU;
        d.arc(a, a + TAU * 0.28, 1.0, d.bold);
        d.arc(a + 0.25, a + TAU * 0.24, 0.94, d.thin);
        let b = -turn * 1.4 + k as f32 / 3.0 * TAU;
        d.arc(b, b + TAU * 0.24, 0.885, d.bold);
    }
    d.ring(0.52, d.bold);
    d.ring(0.475, d.thin);
    d.ring(0.16, d.thin);
    // Largos distintos, siempre los mismos.
    const LONG: [f32; 9] = [0.20, 0.08, 0.13, 0.25, 0.10, 0.17, 0.07, 0.22, 0.12];
    let n = if d.fine { 45 } else { 18 };
    for k in 0..n {
        let a = turn * 0.5 + k as f32 / n as f32 * TAU;
        d.line(vec![d.at(a, 0.56), d.at(a, 0.56 + LONG[k % 9])], if k % 3 == 0 { d.bold } else { d.thin });
    }
    for k in 0..4 {
        let a = -turn + k as f32 / 4.0 * TAU;
        d.line(vec![d.at(a, 0.475), d.at(a + 0.22, 0.37), d.at(a - 0.10, 0.33), d.at(a + 0.16, 0.16)], d.bold);
        d.spark(d.at(a + 0.5, 0.80), 0.07, d.bold);
    }
}

/// Tres brazos de viento que se enroscan, y pinceladas en el borde.
fn swirl(d: &Pen, turn: f32) {
    d.ring(1.0, d.bold);
    d.ring(0.955, d.thin);
    d.dot(d.c, 0.075, d.bold);
    let arm = |first: f32, from: f32, to: f32| -> Vec<Pos2> {
        (0..=40).map(|i| {
            let k = from * (to / from).powf(i as f32 / 40.0);
            d.at(first + 1.75 * (k / 0.1).ln(), k)
        }).collect()
    };
    for k in 0..3 {
        let a = turn * 1.6 + k as f32 / 3.0 * TAU;
        d.line(arm(a, 0.11, 0.80), d.bold);
        d.line(arm(a + 0.30, 0.16, 0.78), d.thin);
        d.line(arm(a + 1.05, 0.34, 0.74), d.thin);
    }
    let n = if d.fine { 24 } else { 12 };
    for k in 0..n {
        let a = -turn * 0.7 + k as f32 / n as f32 * TAU;
        d.line((0..=5).map(|i| i as f32 / 5.0).map(|t| d.at(a + 0.17 * t, 0.835 + 0.085 * t * t)).collect(), if k % 2 == 0 { d.bold } else { d.thin });
    }
}

/// Flor de cerezo de cinco pétalos y otros sueltos alrededor.
fn petals(d: &Pen, turn: f32) {
    for (k, s) in [(1.0, d.bold), (0.95, d.thin), (0.62, d.thin)] {
        d.ring(k, s);
    }
    // Pétalo con su muesca en la punta.
    const HALF: [(f32, f32); 7] = [(0.0, 0.0), (0.22, 0.17), (0.50, 0.31), (0.76, 0.30), (0.93, 0.18), (1.0, 0.09), (0.90, 0.0)];
    let petal = |o: Pos2, a: f32, long: f32, s: Stroke| {
        let (out, side) = (dir(a), dir(a + TAU / 4.0));
        let at = |&(x, y): &(f32, f32), sign: f32| o + (out * x + side * y * sign) * long * d.r;
        d.closed(HALF.iter().map(|q| at(q, 1.0)).chain(HALF[1..6].iter().rev().map(|q| at(q, -1.0))).collect(), s);
    };
    for k in 0..5 {
        let a = -TAU / 4.0 - turn * 0.5 + k as f32 / 5.0 * TAU;
        petal(d.c, a, 0.57, d.bold);
        d.line(vec![d.c, d.at(a + 0.12, 0.20)], d.thin);
        d.line(vec![d.c, d.at(a - 0.12, 0.20)], d.thin);
        d.dot(d.at(a + 0.12, 0.215), 0.016, d.thin);
        d.dot(d.at(a - 0.12, 0.215), 0.016, d.thin);
    }
    let n = if d.fine { 14 } else { 8 };
    for k in 0..n {
        let a = turn + k as f32 / n as f32 * TAU;
        petal(d.at(a, if k % 2 == 0 { 0.74 } else { 0.82 }), a + 1.1 + k as f32 * 0.9, 0.12, if k % 2 == 0 { d.bold } else { d.thin });
    }
}

/// Un astrolabio: escala, fases de la luna y una constelación.
fn moon(d: &Pen, turn: f32) {
    for (k, s) in [(1.0, d.bold), (0.93, d.thin), (0.71, d.bold)] {
        d.ring(k, s);
    }
    if d.fine {
        for k in 0..72 {
            let a = turn * 0.4 + k as f32 / 72.0 * TAU;
            d.line(vec![d.at(a, 0.935), d.at(a, if k % 6 == 0 { 0.995 } else { 0.965 })], d.thin);
        }
    }
    // Las fases: el borde de sombra es media elipse, más o menos abierta.
    for k in 0..8 {
        let a = turn + k as f32 / 8.0 * TAU;
        let (o, r) = (d.at(a, 0.82), d.r * 0.065);
        d.p.circle_stroke(o, r, d.bold);
        let open = (k as f32 / 8.0 * TAU).cos();
        d.line((0..=10).map(|i| (i as f32 / 10.0 - 0.5) * TAU / 2.0).map(|t| o + vec2(t.cos() * open, t.sin()) * r).collect(), d.thin);
    }
    // Luna creciente en el centro.
    let (big, small) = (0.27, 0.235);
    let rim = |r: f32, dx: f32, lim: f32| (0..=24).map(move |i| lim - 2.0 * lim * i as f32 / 24.0).map(move |t| (std::f32::consts::PI + t, r, dx));
    let at = |(a, r, dx): (f32, f32, f32)| d.c + (dir(a) * r + vec2(dx, 0.0)) * d.r;
    d.closed(rim(big, 0.0, 2.25).map(at).chain(rim(small, 0.115, 2.02).map(at).collect::<Vec<_>>().into_iter().rev()).collect(), d.bold);
    const SKY: [(f32, f32, f32); 8] = [(0.1, 0.52, 0.07), (0.75, 0.40, 0.04), (1.3, 0.60, 0.055), (2.2, 0.50, 0.04), (3.0, 0.61, 0.07), (3.9, 0.47, 0.04), (4.7, 0.58, 0.055), (5.5, 0.44, 0.04)];
    let stars: Vec<Pos2> = SKY.iter().map(|s| d.at(s.0 - turn * 0.5, s.1)).collect();
    d.line(stars.clone(), d.thin);
    stars.iter().zip(SKY).for_each(|(at, s)| d.spark(*at, s.2, d.bold));
}

/// Un sol de lenguas de fuego.
fn flame(d: &Pen, turn: f32) {
    const N: f32 = 14.0;
    // Cada lengua sube de golpe y baja en curva: el fuego parece girar.
    let tongue = |high: f32, base: f32, spin: f32| -> Vec<Pos2> {
        (0..(N as usize * 8)).map(|i| {
            let f = i as f32 / 8.0;
            let t = f.fract();
            let k = if t < 0.25 { (t / 0.25).powf(1.6) } else { (1.0 - (t - 0.25) / 0.75).powf(1.8) };
            d.at(spin + f / N * TAU, base + high * k)
        }).collect()
    };
    d.closed(tongue(0.30, 0.68, turn), d.bold);
    d.closed(tongue(0.17, 0.66, turn + 0.10), d.thin);
    for (k, s) in [(0.61, d.bold), (0.565, d.thin), (0.28, d.bold), (0.235, d.thin)] {
        d.ring(k, s);
    }
    for k in 0..14 {
        let a = -turn * 0.8 + k as f32 / 14.0 * TAU;
        if k % 2 == 0 {
            d.leaf(a, 0.31, 0.54, 0.045, d.bold);
        } else {
            d.dot(d.at(a, 0.47), 0.02, d.thin);
        }
    }
    d.spark(d.c, 0.17, d.bold);
}

/// Dos tallos que se trenzan, con sus hojas, y una flor de seis en el centro.
fn vine(d: &Pen, turn: f32) {
    for (k, s) in [(1.0, d.thin), (0.68, d.bold), (0.64, d.thin), (0.10, d.bold)] {
        d.ring(k, s);
    }
    for phase in [0.0, TAU / 2.0] {
        d.closed((0..120).map(|i| i as f32 / 120.0 * TAU).map(|t| d.at(t + turn, 0.835 + 0.045 * (t * 9.0 + phase).sin())).collect(), if phase == 0.0 { d.bold } else { d.thin });
    }
    for k in 0..18 {
        let a = turn + (k as f32 + 0.5) / 18.0 * TAU;
        let (o, tilt) = (d.at(a, 0.835), if k % 2 == 0 { 0.75 } else { 0.75 + TAU / 2.0 });
        let small = Pen { p: d.p, c: o, r: d.r, thin: d.thin, bold: d.bold, fine: d.fine };
        small.leaf(a + tilt, 0.02, 0.135, 0.032, d.bold);
        if d.fine {
            d.line(vec![small.at(a + tilt, 0.02), small.at(a + tilt, 0.09)], d.thin);
        }
    }
    for k in 0..6 {
        let a = -turn * 0.6 + k as f32 / 6.0 * TAU;
        d.leaf(a, 0.11, 0.60, 0.115, d.bold);
        d.line(vec![d.at(a, 0.13), d.at(a, 0.46)], d.thin);
        d.leaf(a + TAU / 12.0, 0.11, 0.42, 0.05, d.thin);
    }
}
