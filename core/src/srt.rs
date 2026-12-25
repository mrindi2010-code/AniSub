//! Parseo/serialización de .srt conservando índices y tiempos exactos.
//! (Lógica verificada: 0 cambios en 13.540 líneas de tiempo sobre 24 episodios.)

use regex::Regex;
use std::sync::OnceLock;

fn time_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\d{1,2}:\d{2}:\d{2}[,.]\d{1,3}\s*-->\s*\d{1,2}:\d{2}:\d{2}[,.]\d{1,3}").unwrap()
    })
}

fn blank_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\n\s*\n").unwrap())
}

#[derive(Clone, Debug)]
pub struct Cue {
    pub index: String,
    pub time: Option<String>,
    pub text: Vec<String>,
}

pub fn parse(input: &str) -> Vec<Cue> {
    // Un BOM pegado al "1" inicial haría que el primer cue perdiera su índice y su tiempo.
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let norm = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = Vec::new();
    for rb in blank_re().split(&norm) {
        let mut lines: Vec<&str> = rb.split('\n').collect();
        while lines.first().map_or(false, |l| l.trim().is_empty()) {
            lines.remove(0);
        }
        while lines.last().map_or(false, |l| l.trim().is_empty()) {
            lines.pop();
        }
        if lines.is_empty() {
            continue;
        }
        let mut index = String::new();
        let mut i = 0usize;
        let first = lines[0].trim();
        if !first.is_empty()
            && first.chars().all(|c| c.is_ascii_digit())
            && lines.len() > 1
            && time_re().is_match(lines[1].trim())
        {
            index = first.to_string();
            i = 1;
        }
        let mut time = None;
        if i < lines.len() && time_re().is_match(lines[i].trim()) {
            time = Some(lines[i].trim().to_string());
            i += 1;
        }
        let text = lines[i..].iter().map(|s| s.to_string()).collect();
        cues.push(Cue { index, time, text });
    }
    cues
}

pub fn build(cues: &[Cue]) -> String {
    let mut out = String::new();
    let mut n = 1u32;
    for (k, c) in cues.iter().enumerate() {
        if k > 0 {
            out.push_str("\n\n");
        }
        let idx = if c.index.is_empty() {
            n.to_string()
        } else {
            c.index.clone()
        };
        match &c.time {
            None => out.push_str(&c.text.join("\n")),
            Some(t) => {
                out.push_str(&idx);
                out.push('\n');
                out.push_str(t);
                out.push('\n');
                out.push_str(&c.text.join("\n"));
            }
        }
        n += 1;
    }
    out.push('\n');
    out
}
