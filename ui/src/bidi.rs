//! El árabe se lee de derecha a izquierda. egui sabe unir las letras de una palabra, pero coloca de
//! izquierda a derecha las palabras que salen de letras distintas, y al partir un texto largo en
//! renglones empieza por el final. Aquí se parte y se ordena antes, con el algoritmo de Unicode, y
//! cada palabra va en su propia sección: así da igual de qué letra salga cada una.

use std::sync::Arc;

use eframe::egui::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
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

/// Letra o marca árabe: las que se unen con sus vecinas y no se pueden separar.
fn joins(c: char) -> bool {
    is_rtl(c) && !matches!(c, '،' | '؛' | '؟')
}

/// Los trozos de un renglón, de izquierda a derecha tal como se ven. Cada palabra árabe va entera y
/// como se escribe: egui ya le da la vuelta.
fn runs(line: &str) -> Vec<String> {
    let info = BidiInfo::new(line, Some(Level::rtl()));
    let Some(p) = info.paragraphs.first() else { return Vec::new() };
    let (levels, runs) = info.visual_runs(p, p.range.clone());
    let mut out = Vec::new();
    for r in runs {
        let text = &line[r.clone()];
        if !levels[r.start].is_rtl() {
            out.push(text.to_string());
            continue;
        }
        let mut words: Vec<String> = Vec::new();
        let mut open = false;
        for c in text.chars() {
            match words.last_mut().filter(|_| open && joins(c)) {
                Some(w) => w.push(c),
                None => words.push(if joins(c) { c } else { mirror(c) }.to_string()),
            }
            open = joins(c);
        }
        out.extend(words.into_iter().rev());
    }
    out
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
    // No con `append`: junta las secciones de igual formato, y las palabras volverían a mezclarse.
    let mut add = |text: &str, leading_space: f32| {
        let start = job.text.len();
        job.text.push_str(text);
        let range = ByteIndex(start)..ByteIndex(job.text.len());
        job.sections.push(LayoutSection { leading_space, ..LayoutSection::new(range, format.clone()) });
    };
    for (k, line) in rows(text, width, most.max(1), wide).iter().enumerate() {
        if k > 0 {
            add("\n", 0.0);
        }
        let parts = runs(line);
        let full: f32 = parts.iter().map(|r| wide(r)).sum();
        // Cada renglón se empuja a su lado; así el conjunto se pinta como cualquier otro.
        let mut push = if width.is_finite() { (width - full).max(0.0) * align.to_factor() } else { 0.0 };
        for r in parts {
            add(&r, std::mem::take(&mut push));
        }
    }
    p.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordena_los_tramos() {
        // De izquierda a derecha se ve primero el final; cada palabra árabe va entera.
        assert_eq!(runs("أنا متعبة جداً"), ["جداً", " ", "متعبة", " ", "أنا"]);
        // El nombre latino queda del derecho, con su espacio a cada lado.
        assert_eq!(runs("مرحبا يا Rika Furude كيف"), ["كيف", " ", "Rika Furude", " ", "يا", " ", "مرحبا"]);
        assert_eq!(runs("ترجمة 24 حلقة"), ["حلقة", " ", "24", " ", "ترجمة"]);
        // Aunque empiece por un nombre latino, la frase es árabe.
        assert_eq!(runs("AniSub يترجم."), [".", "يترجم", " ", "AniSub"]);
        assert_eq!(runs("مرحبا (VLC)؟").concat(), "؟(VLC) مرحبا");
    }

    #[test]
    fn cada_palabra_va_en_su_seccion() {
        let ctx = eframe::egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let f = FontId::proportional(14.0);
            let g = lay(ui.painter(), "أنا متعبة، جداً", &f, Color32::WHITE, f32::INFINITY, 1, Align::Min);
            let parts: Vec<&str> = g.job.sections.iter().map(|s| &g.job.text[s.byte_range.start.0..s.byte_range.end.0]).collect();
            assert_eq!(parts, ["جداً", " ", "،", "متعبة", " ", "أنا"]);
        });
        out.textures_delta.clear();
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
