//! Protege los tags de override de .ass (`{\...}`), los saltos `\N` y las etiquetas
//! HTML de los .srt (`<i>`, `<font ...>`) para que el traductor no los toque: se
//! reemplazan por centinelas ⟦0⟧, ⟦1⟧… antes de traducir y se restauran después.

use regex::Regex;
use std::sync::OnceLock;

fn tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // El orden importa: un dibujo vectorial ({\p1}m 0 0 l … {\p0}) es UN solo bloque.
    RE.get_or_init(|| {
        Regex::new(concat!(
            r"(?s)\{[^}]*\\p[1-9][^}]*\}.*?(?:\{[^}]*\\p0[^}]*\}|$)", // dibujos
            r"|\{[^}]*\}",                                             // override
            r"|\\N|\\n|\\h",                                           // saltos de ASS
            r"|(?i:</?(?:i|b|u|s|font)(?:\s[^>]*)?>)",                 // HTML de SRT
        ))
        .unwrap()
    })
}

fn sentinel_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Tolera centinelas a medias: "⟦ 0 ⟧", "⟦0", "⟧0⟧".
    RE.get_or_init(|| {
        Regex::new("\u{27e6}\\s*(\\d+)\\s*\u{27e7}?|\u{27e7}\\s*(\\d+)\\s*\u{27e7}").unwrap()
    })
}

const L: char = '\u{27e6}'; // ⟦
const R: char = '\u{27e7}'; // ⟧

/// Devuelve (texto_enmascarado, tags). El traductor recibe el enmascarado.
pub fn protect(text: &str) -> (String, Vec<String>) {
    let re = tag_re();
    let mut tags: Vec<String> = Vec::new();
    let mut out = String::new();
    let mut last = 0usize;
    for m in re.find_iter(text) {
        out.push_str(&text[last..m.start()]);
        out.push(L);
        out.push_str(&tags.len().to_string());
        out.push(R);
        tags.push(m.as_str().to_string());
        last = m.end();
    }
    out.push_str(&text[last..]);
    (out, tags)
}

/// Reinserta los tags originales en el texto ya traducido.
pub fn restore(masked: &str, tags: &[String]) -> String {
    let mut s = masked.to_string();
    for (i, t) in tags.iter().enumerate() {
        let token = format!("{L}{i}{R}");
        s = s.replace(&token, t);
    }
    s
}

/// El texto que lee una persona: sin tags y con los saltos como espacios.
pub fn visible(text: &str) -> String {
    let t = tag_re().replace_all(text, |c: &regex::Captures| {
        if c[0].starts_with('\\') { " " } else { "" }
    });
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// ¿Tiene algo que traducir? Falso en dibujos, tags sueltos, "..." o "♪".
pub fn has_words(text: &str) -> bool {
    visible(text).chars().any(|c| c.is_alphabetic())
}

/// Separa los tags del principio y del final, que no necesitan pasar por el modelo:
/// (prefijo, cuerpo, sufijo). Concatenados dan exactamente el texto original.
pub fn split_affixes(text: &str) -> (&str, &str, &str) {
    let spans: Vec<(usize, usize)> = tag_re().find_iter(text).map(|m| (m.start(), m.end())).collect();
    let mut a = 0;
    for &(s, e) in &spans {
        if text[a..s].trim().is_empty() {
            a = e;
        } else {
            break;
        }
    }
    let mut z = text.len();
    for &(s, e) in spans.iter().rev() {
        if s >= a && text[e..z].trim().is_empty() {
            z = s;
        } else {
            break;
        }
    }
    (&text[..a], &text[a..z], &text[z..])
}

/// Quita los centinelas para leer el texto limpio.
pub fn strip_sentinels(s: &str) -> String {
    let t = sentinel_re().replace_all(s, " ");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Resultado de restaurar comprobando que no falte ningún tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restored {
    pub text: String,
    /// El modelo perdió, repitió o inventó algún centinela y hubo que recolocarlo.
    pub repaired: bool,
}

/// Como `restore`, pero garantiza que cada tag aparezca exactamente una vez: descarta
/// los centinelas repetidos o inventados y recoloca los perdidos en la misma
/// proporción de la frase, siempre entre palabras.
pub fn restore_checked(masked: &str, tags: &[String], source_masked: &str) -> Restored {
    let mut repaired = false;
    let mut seen = vec![false; tags.len()];
    // 1) Normaliza "⟦ 0 ⟧" y elimina los que sobran.
    let mut s = String::with_capacity(masked.len());
    let mut last = 0;
    for c in sentinel_re().captures_iter(masked) {
        let m = c.get(0).unwrap();
        s.push_str(&masked[last..m.start()]);
        last = m.end();
        match c.get(1).or(c.get(2)).map_or("", |d| d.as_str()).parse::<usize>() {
            Ok(i) if i < tags.len() && !seen[i] => {
                seen[i] = true;
                s.push_str(&format!("{L}{i}{R}"));
            }
            _ => repaired = true,
        }
    }
    s.push_str(&masked[last..]);
    // Corchetes sueltos que el modelo dejó a medias.
    let clean = |t: &str| sentinel_re().replace_all(t, "").contains([L, R]);
    if clean(&s) {
        let mut kept = String::with_capacity(s.len());
        let mut p = 0;
        for m in sentinel_re().find_iter(&s) {
            kept.extend(s[p..m.start()].chars().filter(|c| *c != L && *c != R));
            kept.push_str(m.as_str());
            p = m.end();
        }
        kept.extend(s[p..].chars().filter(|c| *c != L && *c != R));
        s = kept;
        repaired = true;
    }
    // 2) Recoloca los perdidos.
    for i in 0..tags.len() {
        if seen[i] {
            continue;
        }
        repaired = true;
        let token = format!("{L}{i}{R}");
        let ratio = source_masked
            .find(&token)
            .map(|p| p as f64 / source_masked.len().max(1) as f64)
            .unwrap_or(1.0);
        let want = (ratio * s.len() as f64) as usize;
        let pos = s
            .char_indices()
            .filter(|(_, c)| *c == ' ')
            .map(|(p, _)| p)
            .chain([0, s.len()])
            .min_by_key(|p| p.abs_diff(want))
            .unwrap_or(s.len());
        s.insert_str(pos, &token);
    }
    let mut text = restore(&s, tags);
    // Un salto de línea no debe dejar espacios colgando a los lados.
    for br in ["\\N", "\n"] {
        while text.contains(&format!(" {br}")) {
            text = text.replace(&format!(" {br}"), br);
        }
        while text.contains(&format!("{br} ")) {
            text = text.replace(&format!("{br} "), br);
        }
    }
    Restored { text, repaired }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_de_srt_protegido() {
        let (m, t) = protect("<i>I'm tired</i> <font color=\"#fff\">x</font>");
        assert!(!m.contains('<'), "{m}");
        assert_eq!(t.len(), 4);
        // Un "<3" o "a < b" no es una etiqueta.
        assert!(protect("I <3 you, a < b").1.is_empty());
    }

    #[test]
    fn dibujo_es_un_solo_bloque() {
        let d = "{\\an7\\p1}m 0 0 l 100 0 100 50{\\p0}";
        assert_eq!(protect(d).1.len(), 1);
        assert!(!has_words(d));
        assert!(!has_words("{\\p1}m 0 0 l 100 0"));
        assert!(has_words("{\\pos(10,20)}Exit"), "\\pos no es un dibujo");
        assert!(!has_words("..."));
    }

    #[test]
    fn afijos_reconstruyen_el_original() {
        for s in ["{\\an8}{\\i1}Hola{\\i0}", "Hola", "{\\i1}", "a{\\i1}b{\\i0}", "", "<i>x</i>", " {\\b1} hola \\N"] {
            let (a, b, c) = split_affixes(s);
            assert_eq!(format!("{a}{b}{c}"), s);
        }
        assert_eq!(split_affixes("{\\an8}{\\i1}Hola{\\i0}").1, "Hola");
        assert_eq!(split_affixes("a{\\i1}b{\\i0}").1, "a{\\i1}b");
    }

    #[test]
    fn restaurar_repara_perdidos_repetidos_e_inventados() {
        let src = "Hello\\Nmy {\\i1}dear{\\i0} friend";
        let (m, t) = protect(src);
        let ok = restore_checked("Hola⟦0⟧mi ⟦1⟧querido⟦2⟧ amigo", &t, &m);
        assert_eq!(ok, Restored { text: "Hola\\Nmi {\\i1}querido{\\i0} amigo".into(), repaired: false });
        for bad in ["Hola mi querido amigo", "Hola⟦0⟧⟦0⟧mi ⟦1⟧querido⟦2⟧ ⟦9⟧amigo", "Hola⟦0 mi ⟦ 1 ⟧querido⟧ amigo", "Hola⟧0⟧mi amigo"] {
            let r = restore_checked(bad, &t, &m);
            assert!(r.repaired, "{bad}");
            for tag in &t {
                assert_eq!(r.text.matches(tag.as_str()).count(), 1, "{bad} -> {}", r.text);
            }
            assert!(!r.text.contains(['⟦', '⟧']), "{}", r.text);
            // Tampoco queda suelto el número de un centinela roto.
            assert!(!visible(&r.text).contains(|c: char| c.is_ascii_digit()), "{}", r.text);
        }
    }
}
