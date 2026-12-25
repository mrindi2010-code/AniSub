//! Colores, letras y medidas. Carbón cálido, carmesí para actuar y para lo elegido, oro para
//! tiempos, idiomas y lo terminado. El degradado de brasa se reserva para el avance.

use crate::circle::Circle;
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2};

pub const TEXT: Color32 = Color32::from_rgb(0xF5, 0xF0, 0xF2);
pub const MUTED: Color32 = Color32::from_rgb(0xB8, 0xA8, 0xAE);
pub const WARN: Color32 = Color32::from_rgb(0xFF, 0xB7, 0x03);
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x90);
pub const GREEN: Color32 = Color32::from_rgb(0x7F, 0xCF, 0x86);

/// Los colores que cambian con la plantilla. Salen de tres: principal, detalles y fondo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub accent_hot: Color32,
    pub accent_low: Color32,
    pub accent_dim: Color32,
    pub on_accent: Color32,
    pub gold: Color32,
    pub ember: Color32,
    pub circle: Circle,
}

pub type Rgb = [u8; 3];
/// Principal, detalles y fondo de la plantilla "Explosión".
pub const EXPLOSION: [Rgb; 3] = [[0xD9, 0x2B, 0x3A], [0xE9, 0xC4, 0x6A], [0x14, 0x11, 0x13]];

const FIRST: Palette = Palette {
    bg: Color32::from_rgb(0x14, 0x11, 0x13),
    surface: Color32::from_rgb(0x1E, 0x18, 0x1B),
    raised: Color32::from_rgb(0x28, 0x20, 0x24),
    hover: Color32::from_rgb(0x35, 0x29, 0x2E),
    line: Color32::from_rgb(0x45, 0x2E, 0x35),
    accent: Color32::from_rgb(0xD9, 0x2B, 0x3A),
    accent_hot: Color32::from_rgb(0xE6, 0x39, 0x46),
    accent_low: Color32::from_rgb(0xA8, 0x1A, 0x2A),
    accent_dim: Color32::from_rgb(0x46, 0x1A, 0x22),
    on_accent: Color32::from_rgb(0xFF, 0xF8, 0xF6),
    gold: Color32::from_rgb(0xE9, 0xC4, 0x6A),
    ember: Color32::from_rgb(0xF4, 0xA2, 0x61),
    circle: Circle::Star,
};

thread_local! {
    static NOW: std::cell::Cell<Palette> = const { std::cell::Cell::new(FIRST) };
}

/// Los colores de ahora. Solo se dibuja desde un hilo.
pub fn pal() -> Palette {
    NOW.get()
}

/// Dibuja algo con otros colores: las tarjetas de las demás plantillas.
pub fn with<R>(p: Palette, draw: impl FnOnce() -> R) -> R {
    let before = NOW.replace(p);
    let r = draw();
    NOW.set(before);
    r
}

/// Tono de 0 a 360; saturación y luz de 0 a 1.
pub fn hsl(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    if d < 1e-4 {
        return (0.0, 0.0, l);
    }
    let h = if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

/// Cuántos grados van de un tono a otro por el lado corto de la rueda, con su signo.
pub fn way(a: f32, b: f32) -> f32 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

pub fn from_hsl(h: f32, s: f32, l: f32) -> Rgb {
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    [f(0.0), f(8.0), f(4.0)]
}

/// Claridad que percibe el ojo, para saber si encima se lee mejor en blanco o en negro.
pub fn light(c: Rgb) -> f32 {
    let f = |v: u8| (v as f32 / 255.0).powf(2.2);
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn solid(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl Palette {
    /// De los tres colores salen los demás. Se elija lo que se elija, el texto se lee: el fondo
    /// siempre es oscuro, y lo que destaca, ni muy apagado ni casi blanco.
    pub fn new([main, second, night]: [Rgb; 3], circle: Circle) -> Palette {
        if [main, second, night] == EXPLOSION {
            return Palette { circle, ..FIRST };
        }
        // Un azul puro se ve mucho más oscuro que un amarillo con la misma luz: se aclara hasta leerse.
        let lift = |h, s, mut l: f32, least: f32| {
            while light(from_hsl(h, s, l)) < least && l < 0.95 {
                l += 0.02;
            }
            l
        };
        let (h, s, l) = hsl(main);
        let l = lift(h, s, l.clamp(0.44, 0.70), 0.11);
        let accent = from_hsl(h, s, l);
        let (gh, gs, gl) = hsl(second);
        let gold = from_hsl(gh, gs, lift(gh, gs, gl.clamp(0.64, 0.86), 0.34));
        let (nh, ns, nl) = hsl(night);
        let (ns, nl) = (ns.min(0.38), nl.clamp(0.05, 0.11));
        let step = |more: f32, up: f32| solid(from_hsl(nh, ns + more, nl + up));
        // Entre los dos; si son opuestos (naranja y azul) la mezcla sería un gris: queda el principal.
        let mix = |a: u8, b: u8| (a as f32 * 0.40 + b as f32 * 0.60) as u8;
        let (eh, es, el) = if way(h, gh).abs() > 80.0 { (h, s, 0.66) } else { hsl([mix(accent[0], gold[0]), mix(accent[1], gold[1]), mix(accent[2], gold[2])]) };
        Palette {
            bg: step(0.0, 0.0),
            surface: step(0.0, 0.033),
            raised: step(0.0, 0.068),
            hover: step(0.0, 0.112),
            line: step(0.08, 0.152),
            accent: solid(accent),
            accent_hot: solid(from_hsl(h, s, l + 0.05)),
            accent_low: solid(from_hsl(h, s, l * 0.74)),
            accent_dim: solid(from_hsl(h, (s * 0.66).min(0.5), 0.185)),
            on_accent: if light(accent) > 0.28 { Color32::from_rgb(0x1A, 0x10, 0x14) } else { FIRST.on_accent },
            gold: solid(gold),
            ember: solid(from_hsl(eh, es.max(0.35 * gs.min(1.0)), el.clamp(0.62, 0.8))),
            circle,
        }
    }
}

pub const RADIUS: CornerRadius = CornerRadius::same(8);
pub const PANEL_RADIUS: CornerRadius = CornerRadius::same(16);

pub const SMALL: f32 = 12.5;
pub const BODY: f32 = 14.5;
pub const HEAD: f32 = 17.0;
pub const TITLE: f32 = 21.0;
pub const HERO: f32 = 38.0;

pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// Solo para el nombre de la serie y la bienvenida.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// Las dos letras que elige el usuario: la del título y la de la frase.
const LETTERS: [&str; 2] = ["title", "motto"];

thread_local! {
    static BASE: std::cell::RefCell<Option<FontDefinitions>> = const { std::cell::RefCell::new(None) };
}

/// Pone una de las dos letras, o vuelve a la de la app. Lo que le falte sale de la de siempre.
pub fn letter(ctx: &egui::Context, k: usize, data: Option<(Vec<u8>, u32)>) {
    BASE.with_borrow_mut(|b| {
        let Some(fonts) = b else { return };
        let family = FontFamily::Name(LETTERS[k].into());
        let mut list = fonts.families[&FontFamily::Name("display".into())].clone();
        let key = format!("{}-own", LETTERS[k]);
        fonts.font_data.remove(&key);
        if let Some((bytes, index)) = data {
            fonts.font_data.insert(key.clone(), FontData { index, ..FontData::from_owned(bytes) }.into());
            list.insert(0, key);
        }
        fonts.families.insert(family, list);
        ctx.set_fonts(fonts.clone());
    });
}

pub fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(LETTERS[0].into()))
}

pub fn motto(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(LETTERS[1].into()))
}

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, strong())
}

pub fn install(ctx: &egui::Context) {
    // Segoe UI viene con Windows; si no estuviera, queda la letra que trae egui.
    let mut fonts = FontDefinitions::default();
    let base = fonts.families[&FontFamily::Proportional].clone();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let mut load = |file: &str, name: &str| {
        std::fs::read(format!("{dir}\\Fonts\\{file}"))
            .map(|b| fonts.font_data.insert(name.into(), FontData::from_owned(b).into()))
            .is_ok()
    };
    let (regular, semibold, black) =
        (load("segoeui.ttf", "segoe"), load("seguisb.ttf", "segoe-sb"), load("seguibl.ttf", "segoe-black"));
    let with = |first: &str, ok: bool| {
        let mut v = base.clone();
        if ok {
            v.insert(0, first.to_string());
        }
        v
    };
    fonts.families.insert(FontFamily::Proportional, with("segoe", regular));
    fonts.families.insert(strong(), with("segoe-sb", semibold));
    fonts.families.insert(FontFamily::Name("display".into()), with("segoe-black", black));
    // Los tiempos, en una letra de ancho fijo para que las cifras no bailen.
    if load("CascadiaMono.ttf", "mono") || load("consola.ttf", "mono") {
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    }
    for k in LETTERS {
        fonts.families.insert(FontFamily::Name(k.into()), with("segoe-black", black));
    }
    BASE.set(Some(fonts.clone()));
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    wear(ctx, FIRST);
}

/// Cambia los colores de toda la app.
pub fn wear(ctx: &egui::Context, p: Palette) {
    NOW.set(p);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, font(SMALL)),
            (TextStyle::Body, font(BODY)),
            (TextStyle::Button, font(BODY)),
            (TextStyle::Heading, bold(TITLE)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        s.animation_time = 0.16;
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(12.0, 7.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.combo_width = 120.0;
        s.spacing.menu_margin = Margin::same(6);
        s.spacing.tooltip_width = 320.0;
        s.interaction.tooltip_delay = 0.35;
        s.interaction.selectable_labels = false;

        let v = &mut s.visuals;
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = p.surface;
        v.window_stroke = Stroke::new(1.0, p.line);
        v.window_corner_radius = PANEL_RADIUS;
        v.menu_corner_radius = PANEL_RADIUS;
        v.extreme_bg_color = p.bg;
        v.text_edit_bg_color = Some(p.bg);
        v.faint_bg_color = p.surface;
        v.hyperlink_color = p.gold;
        v.warn_fg_color = WARN;
        v.error_fg_color = RED;
        v.weak_text_color = Some(MUTED);
        v.selection.bg_fill = p.accent_low;
        v.selection.stroke = Stroke::new(1.0, TEXT);
        v.text_cursor.stroke = Stroke::new(2.0, p.accent);
        v.slider_trailing_fill = true;
        let w = &mut v.widgets;
        for (st, bg, line, fg) in [
            (&mut w.noninteractive, p.surface, p.line, TEXT),
            (&mut w.inactive, p.raised, p.line, TEXT),
            (&mut w.hovered, p.hover, MUTED, TEXT),
            (&mut w.active, p.hover, p.accent, TEXT),
            (&mut w.open, p.hover, p.accent, TEXT),
        ] {
            st.bg_fill = bg;
            st.weak_bg_fill = bg;
            st.bg_stroke = Stroke::new(1.0, line);
            st.fg_stroke = Stroke::new(1.0, fg);
            st.corner_radius = RADIUS;
            st.expansion = 0.0;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siempre_se_lee() {
        let ratio = |a: Color32, b: Color32| {
            let f = |c: Color32| light([c.r(), c.g(), c.b()]) + 0.05;
            f(a).max(f(b)) / f(a).min(f(b))
        };
        // Colores imposibles incluidos: blanco, negro, amarillo chillón.
        let tries = [[255, 255, 255], [0, 0, 0], [255, 240, 0], [0, 0, 255], [20, 90, 30], [224, 86, 143], [120, 120, 120]];
        for a in tries {
            for b in tries {
                for n in tries {
                    let p = Palette::new([a, b, n], Circle::Moon);
                    assert!(ratio(TEXT, p.bg) > 9.0 && ratio(TEXT, p.raised) > 7.0 && ratio(MUTED, p.surface) > 4.5, "{a:?} {b:?} {n:?}");
                    assert!(ratio(TEXT, p.accent_dim) > 6.0 && ratio(p.on_accent, p.accent) > 3.0, "{a:?} {}", ratio(p.on_accent, p.accent));
                    assert!(ratio(p.gold, p.surface) > 4.5, "{b:?}");
                }
            }
        }
        for c in tries {
            let (h, s, l) = hsl(c);
            assert!(from_hsl(h, s, l).iter().zip(c).all(|(x, y)| x.abs_diff(y) <= 1));
        }
        assert_eq!(Palette::new(EXPLOSION, Circle::Star), FIRST);
    }
}
