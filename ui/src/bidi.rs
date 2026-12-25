//! El árabe se lee de derecha a izquierda. egui dibuja bien un tramo árabe entero, pero si hay
//! un nombre en letra latina por medio pone los tramos en el orden equivocado, y al partir un
//! texto largo en renglones empieza por el final. Aquí se arreglan las dos cosas.

use eframe::egui::{Color32, FontId, Painter};

fn is_rtl(w: &str) -> bool {
    w.chars().any(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

/// ¿Hay algo que se lea de derecha a izquierda?
pub fn needed(s: &str) -> bool {
    is_rtl(s)
}

/// Un renglón en el orden en que se ve: los tramos de cada alfabeto, de derecha a izquierda.
fn turn(words: &[&str]) -> String {
    let mut runs: Vec<(bool, Vec<&str>)> = Vec::new();
    for w in words {
        let letters = w.chars().any(char::is_alphanumeric);
        match runs.last_mut() {
            // Un signo suelto va con lo que tiene delante.
            Some((rtl, run)) if !letters || *rtl == is_rtl(w) => run.push(w),
            _ => runs.push((is_rtl(w), vec![w])),
        }
    }
    runs.iter().rev().map(|(_, r)| r.join(" ")).collect::<Vec<_>>().join(" ")
}

/// Texto listo para dibujar en un hueco de ese ancho, con `\n` entre renglones.
pub fn lay(p: &Painter, text: &str, f: &FontId, width: f32, rows: usize) -> String {
    let wide = |s: &str| p.layout_no_wrap(s.to_string(), f.clone(), Color32::PLACEHOLDER).size().x;
    let mut lines: Vec<Vec<&str>> = vec![Vec::new()];
    for w in text.split_whitespace() {
        let line = lines.last_mut().unwrap();
        line.push(w);
        if line.len() > 1 && wide(&line.join(" ")) > width {
            line.pop();
            if lines.len() == rows {
                lines.last_mut().unwrap().push("…");
                break;
            }
            lines.push(vec![w]);
        }
    }
    lines.iter().map(|l| turn(l)).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordena_los_tramos() {
        assert_eq!(turn(&["أنا", "متعبة", "جداً"]), "أنا متعبة جداً");
        assert_eq!(turn(&["مرحبا", "يا", "Rika", "Furude", "كيف", "حالك"]), "كيف حالك Rika Furude مرحبا يا");
        assert_eq!(turn(&["Hola", "Rika"]), "Hola Rika");
    }
}
