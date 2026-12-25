//! Parseo/serialización de .ass (SubStation Alpha v4+) conservando TODO
//! (cabecera, estilos, tiempos, tags) y tocando solo el campo de texto de los
//! `Dialogue:` que elijamos traducir.
//!
//! El formato de un evento es:
//!   Dialogue: Layer,Start,End,Style,Name,MarginL,MarginR,MarginV,Effect,Text
//! es decir 9 campos y luego el Texto (que puede llevar comas y tags {\...}).

#[derive(Clone, Debug)]
pub enum Line {
    /// Cualquier línea que no sea un evento traducible (cabecera, estilos,
    /// comentarios, Format:, karaoke, etc.). Se conserva tal cual.
    Raw(String),
    Event(Event),
}

#[derive(Clone, Debug)]
pub struct Event {
    pub kind: String,        // "Dialogue" | "Comment"
    pub fields: Vec<String>, // 9 campos previos (Layer..Effect), con su espaciado original
    pub text: String,        // 10º campo: el texto (con tags)
}

impl Event {
    pub fn style(&self) -> &str {
        self.fields.get(3).map(|s| s.trim()).unwrap_or("")
    }
    /// Karaoke = tiene tags \k / \K; no se traduce (son sílabas de opening/ending).
    pub fn is_karaoke(&self) -> bool {
        self.text.contains("\\k") || self.text.contains("\\K")
    }
}

/// Aspecto de un estilo: lo que se puede personalizar antes de exportar.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleLook {
    pub font: String,
    pub size: f32,
    pub color: [u8; 3], // RGB
}

/// Cambios a aplicar a un estilo; `None` deja el valor original.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleEdit {
    pub font: Option<String>,
    pub size: Option<f32>,
    pub color: Option<[u8; 3]>,
}

fn color_value(s: &str) -> Option<u32> {
    let t = s.trim().trim_end_matches('&');
    if let Some(h) = t.strip_prefix("&H").or_else(|| t.strip_prefix("&h")) {
        return u32::from_str_radix(h, 16).ok();
    }
    t.parse::<i64>().ok().map(|v| v as u32) // SSA antiguo: decimal
}

/// `&HAABBGGRR` (BGR) -> RGB.
pub fn parse_color(s: &str) -> Option<[u8; 3]> {
    color_value(s).map(|v| [v as u8, (v >> 8) as u8, (v >> 16) as u8])
}

fn color_alpha(s: &str) -> u8 {
    color_value(s).map_or(0, |v| (v >> 24) as u8)
}

/// RGB + transparencia -> `&HAABBGGRR`.
pub fn format_color([r, g, b]: [u8; 3], alpha: u8) -> String {
    format!("&H{alpha:02X}{b:02X}{g:02X}{r:02X}")
}

#[derive(Clone)]
pub struct AssFile {
    pub lines: Vec<Line>,
    pub bom: bool,
    pub crlf: bool,
}

impl AssFile {
    pub fn parse(input: &str) -> AssFile {
        let bom = input.starts_with('\u{feff}');
        let crlf = input.contains("\r\n");
        let body = input.strip_prefix('\u{feff}').unwrap_or(input);

        let mut lines = Vec::new();
        let mut in_events = false;
        for raw in body.split('\n') {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            let trimmed = line.trim_start();

            if trimmed.starts_with('[') {
                in_events = trimmed.eq_ignore_ascii_case("[Events]");
                lines.push(Line::Raw(line.to_string()));
                continue;
            }

            if in_events && (trimmed.starts_with("Dialogue:") || trimmed.starts_with("Comment:")) {
                let kind = if trimmed.starts_with("Dialogue:") {
                    "Dialogue"
                } else {
                    "Comment"
                };
                // Todo lo que va tras "Dialogue:" (incluye el espacio inicial del Layer).
                let rest = &trimmed[kind.len() + 1..];
                let mut fields: Vec<String> = Vec::with_capacity(9);
                let mut remainder = rest;
                let mut ok = true;
                for _ in 0..9 {
                    if let Some(pos) = remainder.find(',') {
                        fields.push(remainder[..pos].to_string());
                        remainder = &remainder[pos + 1..];
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok && fields.len() == 9 {
                    lines.push(Line::Event(Event {
                        kind: kind.to_string(),
                        fields,
                        text: remainder.to_string(),
                    }));
                    continue;
                }
            }

            lines.push(Line::Raw(line.to_string()));
        }

        AssFile { lines, bom, crlf }
    }

    pub fn build(&self) -> String {
        let eol = if self.crlf { "\r\n" } else { "\n" };
        let mut out = String::new();
        if self.bom {
            out.push('\u{feff}');
        }
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 {
                out.push_str(eol);
            }
            match l {
                Line::Raw(s) => out.push_str(s),
                Line::Event(e) => {
                    out.push_str(&e.kind);
                    out.push(':');
                    out.push_str(&e.fields.join(","));
                    out.push(',');
                    out.push_str(&e.text);
                }
            }
        }
        out
    }

    /// Índices de líneas traducibles según el alcance elegido.
    pub fn translatable(&self, scope: &crate::translate::TranslateScope) -> Vec<usize> {
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| match l {
                Line::Event(e)
                    if e.kind == "Dialogue"
                        && scope.includes(e.style())
                        && !e.is_karaoke()
                        && crate::tags::has_words(&e.text) =>
                {
                    Some(i)
                }
                _ => None,
            })
            .collect()
    }

    pub fn text_at(&self, i: usize) -> Option<&str> {
        match self.lines.get(i) {
            Some(Line::Event(e)) => Some(&e.text),
            _ => None,
        }
    }

    pub fn set_text_at(&mut self, i: usize, t: String) {
        if let Some(Line::Event(e)) = self.lines.get_mut(i) {
            e.text = t;
        }
    }

    /// ¿El estilo parece de canción (opening/ending/karaoke)? Se desmarca por defecto.
    /// Compara palabras completas: "Top Text" o "Red Sign" no son un OP ni un ED.
    pub fn is_song_style(name: &str) -> bool {
        let lower = name.to_lowercase();
        if ["romaji", "karaoke", "lyric", "opening"].iter().any(|k| lower.contains(k)) {
            return true;
        }
        // Separa también "OPRomaji"/"SongEN" por el cambio de minúscula a mayúscula.
        let mut words = vec![String::new()];
        let mut prev_lower = false;
        for c in name.chars() {
            if !c.is_alphanumeric() || (c.is_uppercase() && prev_lower) {
                words.push(String::new());
            }
            if c.is_alphanumeric() {
                words.last_mut().unwrap().extend(c.to_lowercase());
            }
            prev_lower = c.is_lowercase();
        }
        words.iter().any(|w| {
            let stem = w.trim_end_matches(|c: char| c.is_ascii_digit());
            matches!(
                stem,
                "op" | "ed" | "ncop" | "nced" | "kara" | "song" | "songs" | "ending" | "insert"
            )
        })
    }

    /// Estilos sugeridos para traducir por defecto: diálogo y carteles, sin canciones.
    pub fn suggested_dialogue_styles(&self) -> Vec<String> {
        self.style_names()
            .into_iter()
            .filter(|s| !Self::is_song_style(s))
            .collect()
    }

    /// Estilos que usan las líneas `Dialogue:` con texto, con cuántas tiene cada uno.
    /// Incluye los que se usan sin estar definidos en [V4+ Styles].
    pub fn style_usage(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for i in self.translatable(&crate::translate::TranslateScope::AllDialogue) {
            if let Line::Event(e) = &self.lines[i] {
                match out.iter_mut().find(|(n, _)| n == e.style()) {
                    Some((_, n)) => *n += 1,
                    None => out.push((e.style().to_string(), 1)),
                }
            }
        }
        out
    }

    /// Posición de (Fontname, Fontsize, PrimaryColour) según la línea `Format:` de estilos.
    fn style_columns(&self) -> (usize, usize, usize) {
        let mut in_styles = false;
        for l in &self.lines {
            let Line::Raw(s) = l else { continue };
            let t = s.trim();
            if t.starts_with('[') {
                in_styles = t.to_ascii_lowercase().contains("styles]");
            } else if in_styles && t.starts_with("Format:") {
                let cols: Vec<String> =
                    t[7..].split(',').map(|c| c.trim().to_ascii_lowercase()).collect();
                let at = |name: &str, def| cols.iter().position(|c| c == name).unwrap_or(def);
                return (at("fontname", 1), at("fontsize", 2), at("primarycolour", 3));
            }
        }
        (1, 2, 3)
    }

    /// Fuente, tamaño y color actuales de un estilo.
    pub fn style_look(&self, name: &str) -> Option<StyleLook> {
        let (cf, cs, cc) = self.style_columns();
        self.lines.iter().find_map(|l| {
            let Line::Raw(s) = l else { return None };
            let f: Vec<&str> = s.trim_start().strip_prefix("Style:")?.split(',').collect();
            if f.first()?.trim() != name {
                return None;
            }
            Some(StyleLook {
                font: f.get(cf)?.trim().to_string(),
                size: f.get(cs)?.trim().parse().ok()?,
                color: parse_color(f.get(cc)?)?,
            })
        })
    }

    /// Cambia fuente, tamaño y/o color de un estilo sin tocar ningún otro campo.
    /// Devuelve false si el estilo no existe.
    pub fn set_style(&mut self, name: &str, edit: &StyleEdit) -> bool {
        let (cf, cs, cc) = self.style_columns();
        let mut found = false;
        for l in &mut self.lines {
            let Line::Raw(s) = l else { continue };
            let Some(at) = s.find("Style:").filter(|p| s[..*p].trim().is_empty()) else { continue };
            let (head, rest) = s.split_at(at + "Style:".len());
            let mut f: Vec<String> = rest.split(',').map(str::to_string).collect();
            if f[0].trim() != name {
                continue;
            }
            found = true;
            if let (Some(v), Some(slot)) = (&edit.font, f.get_mut(cf)) {
                *slot = v.replace(',', " ");
            }
            if let (Some(v), Some(slot)) = (edit.size, f.get_mut(cs)) {
                *slot = format!("{v}");
            }
            if let (Some(v), Some(slot)) = (edit.color, f.get_mut(cc)) {
                *slot = format_color(v, color_alpha(slot));
            }
            let line = format!("{head}{}", f.join(","));
            *s = line;
        }
        found
    }

    /// Alto del lienzo (PlayResY); 288 es el valor por defecto del formato.
    pub fn play_res_y(&self) -> u32 {
        self.lines
            .iter()
            .find_map(|l| match l {
                Line::Raw(s) => s.trim().strip_prefix("PlayResY:")?.trim().parse().ok(),
                _ => None,
            })
            .unwrap_or(288)
    }

    /// Lista de estilos presentes en [V4+ Styles] (para poblar la UI).
    pub fn style_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for l in &self.lines {
            if let Line::Raw(s) = l {
                let t = s.trim_start();
                if let Some(rest) = t.strip_prefix("Style:") {
                    if let Some(name) = rest.split(',').next() {
                        out.push(name.trim().to_string());
                    }
                }
            }
        }
        out
    }
}
