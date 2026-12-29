//! El árabe se lee de derecha a izquierda. egui da forma a cada tramo de texto en un solo sentido
//! y parte los renglones empezando por el principio de lo dibujado, así que un nombre latino en
//! medio sale al revés y un texto largo empieza por el final. Aquí se parte y se ordena antes,
//! con el algoritmo de Unicode, y cada tramo va en su propia sección para que no se mezclen.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Align, Color32, FontId, Galley, Painter};
use unicode_bidi::{BidiInfo, Level};

fn is_rtl(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

/// ¿Hay algo que se lea de derecha a izquierda?
pub fn needed(s: &str) -> bool {
    s.chars().any(is_rtl)
}

/// Un signo suelto, visto desde el otro lado.
fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '«' => '»',
        '»' => '«',
        '<' => '>',
        '>' => '<',
        c => c,
    }
}

/// Los tramos de un renglón, de izquierda a derecha tal como se ven. Los que llevan letras árabes
/// se quedan como se escriben: egui ya les da la vuelta.
fn runs(line: &str) -> Vec<String> {
    let info = BidiInfo::new(line, Some(Level::rtl()));
    let Some(p) = info.paragraphs.first() else { return Vec::new() };
    let (levels, runs) = info.visual_runs(p, p.range.clone());
    runs.into_iter()
        .map(|r| {
            let (text, rtl) = (&line[r.clone()], levels[r.start].is_rtl());
            if rtl && !needed(text) { text.chars().rev().map(mirror).collect() } else { text.to_string() }
        })
        .collect()
}

/// Parte un texto en renglones que quepan en `width`, según lo que mida `wide`.
fn rows(text: &str, width: f32, most: usize, wide: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for w in paragraph.split_whitespace() {
            let longer = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if line.is_empty() || wide(&longer) <= width {
                line = longer;
                continue;
            }
            if out.len() + 1 >= most {
                // No cabe más: se quitan letras hasta que entren los puntos suspensivos.
                let mut cut = longer;
                while cut.pop().is_some() && wide(&format!("{cut}…")) > width {}
                out.push(format!("{}…", cut.trim_end()));
                return out;
            }
            out.push(std::mem::replace(&mut line, w.to_string()));
        }
        if out.len() >= most {
            return out;
        }
        out.push(line);
    }
    out
}

/// Texto listo para pintar en un hueco de ese ancho, con lo que se lee al revés en su sitio.
pub fn lay(p: &Painter, text: &str, f: &FontId, color: Color32, width: f32, most: usize, align: Align) -> Arc<Galley> {
    let wide = |s: &str| p.layout_no_wrap(s.to_string(), f.clone(), Color32::PLACEHOLDER).size().x;
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let format = TextFormat::simple(f.clone(), color);
    for (k, line) in rows(text, width, most.max(1), wide).iter().enumerate() {
        if k > 0 {
            job.append("\n", 0.0, format.clone());
        }
        let parts = runs(line);
        let full: f32 = parts.iter().map(|r| wide(r)).sum();
        // Cada renglón se empuja a su lado; así el conjunto se pinta como cualquier otro.
        let mut push = if width.is_finite() { (width - full).max(0.0) * align.to_factor() } else { 0.0 };
        for r in parts {
            job.append(&r, std::mem::take(&mut push), format.clone());
        }
    }
    p.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordena_los_tramos() {
        assert_eq!(runs("أنا متعبة جداً"), ["أنا متعبة جداً"]);
        // De izquierda a derecha se ve primero el final; el nombre latino queda del derecho.
        assert_eq!(runs("مرحبا يا Rika Furude كيف حالك"), [" كيف حالك", "Rika Furude", "مرحبا يا "]);
        assert_eq!(runs("ترجمة 24 حلقة"), [" حلقة", "24", "ترجمة "]);
        // Aunque empiece por un nombre latino, la frase es árabe.
        assert_eq!(runs("AniSub يترجم"), [" يترجم", "AniSub"]);
        assert_eq!(runs("مرحبا (VLC)"), ["(", "VLC", "مرحبا ("].map(String::from));
    }

    #[test]
    fn parte_por_el_principio() {
        let wide = |s: &str| s.chars().count() as f32;
        assert_eq!(rows("uno dos tres", 7.0, 9, wide), ["uno dos", "tres"]);
        assert_eq!(rows("uno dos tres", 7.0, 1, wide), ["uno do…"]);
        assert_eq!(rows("uno\ndos", f32::INFINITY, 9, wide), ["uno", "dos"]);
        assert_eq!(rows("larguísimo", 4.0, 2, wide), ["larguísimo"]);
    }
}
