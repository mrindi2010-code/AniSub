//! Subtítulos web (.vtt). Se convierten a .srt al abrirlos: VLC carga mejor ese formato
//! y así todo lo demás funciona igual.

use std::sync::OnceLock;

use regex::Regex;

pub fn is_vtt(content: &str) -> bool {
    content.trim_start_matches('\u{feff}').trim_start().starts_with("WEBVTT")
}

pub fn to_srt(content: &str) -> String {
    static TIME: OnceLock<Regex> = OnceLock::new();
    static TAG: OnceLock<Regex> = OnceLock::new();
    // Las horas son opcionales y detrás pueden venir ajustes de posición.
    let time = TIME.get_or_init(|| {
        Regex::new(r"^\s*(?:(\d+):)?(\d{2}:\d{2})\.(\d{3})\s+-->\s+(?:(\d+):)?(\d{2}:\d{2})\.(\d{3})").unwrap()
    });
    let tag = TAG.get_or_init(|| Regex::new(r"<(/?)([^>]*)>").unwrap());

    let norm = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::new();
    let mut n = 0;
    let mut lines = norm.lines().peekable();
    while let Some(l) = lines.next() {
        // Lo que no cuelga de un tiempo (cabecera, notas, estilos, identificadores) se ignora.
        let Some(t) = time.captures(l) else { continue };
        let stamp = |h: usize| {
            let hours: u32 = t.get(h).map_or(0, |x| x.as_str().parse().unwrap_or(0));
            format!("{hours:02}:{},{}", &t[h + 1], &t[h + 2])
        };
        let mut text = Vec::new();
        while let Some(x) = lines.next_if(|x| !x.trim().is_empty() && !time.is_match(x)) {
            // Solo sobreviven cursiva, negrita y subrayado, que un .srt también entiende.
            let x = tag.replace_all(x, |c: &regex::Captures| {
                match c[2].split(['.', ' ']).next().unwrap_or_default() {
                    k @ ("i" | "b" | "u") => format!("<{}{k}>", &c[1]),
                    _ => String::new(),
                }
            });
            let x = x.replace("&nbsp;", " ").replace("&lrm;", "").replace("&rlm;", "");
            text.push(x.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"));
        }
        if text.iter().all(|x| x.trim().is_empty()) {
            continue;
        }
        n += 1;
        out += &format!("{n}\n{} --> {}\n{}\n\n", stamp(1), stamp(4), text.join("\n"));
    }
    out
}
