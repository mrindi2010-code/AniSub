//! Un subtítulo abierto (.srt o .ass) visto como una lista de líneas traducibles.
//! Es el puente entre los parsers, el traductor y la interfaz.

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::ass::{format_color, AssFile, Line, StyleEdit};
use crate::i18n::tr;
use crate::lang::{Lang, Source, Voice};
use crate::srt::{self, Cue};
use crate::translate::TranslateScope;
use crate::{detect_format, tags, vtt, Format};

/// Caracteres por línea que se leen cómodos en pantalla.
const LINE_CHARS: usize = 42;

/// Motivo por el que conviene que una persona mire la línea.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Issue {
    Failed,
    Untranslated,
    Foreign,
    Omission,
    Addition,
    Gender,
    Name,
    Format,
}

impl Issue {
    pub fn label(self) -> &'static str {
        match self {
            Issue::Failed => tr("El modelo no la pudo traducir"),
            Issue::Untranslated => tr("Sigue sin traducir"),
            Issue::Foreign => tr("Tiene letras de otro idioma"),
            Issue::Omission => tr("Puede faltar una frase"),
            Issue::Addition => tr("Dice más que el original"),
            Issue::Gender => tr("¿Habla una mujer o un hombre?"),
            Issue::Name => tr("Cambió un nombre"),
            Issue::Format => tr("Formato recolocado"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    /// Posición en el documento: cue del .srt o línea del .ass.
    pub line: usize,
    pub start_ms: u64,
    pub end_ms: u64,
    pub style: String,
    /// Quién habla, si se sabe (campo Name del .ass o elegido a mano).
    pub speaker: Option<String>,
    /// Si suena a mujer o a hombre, según el audio.
    pub voice: Option<Voice>,
    pub prefix: String,
    /// Texto original sin los tags de los extremos.
    pub source: String,
    pub suffix: String,
    pub target: Option<String>,
    pub issue: Option<Issue>,
    pub edited: bool,
}

impl Item {
    pub fn plain_source(&self) -> String {
        tags::visible(&self.source)
    }
}

#[derive(Clone)]
pub enum Body {
    Srt(Vec<Cue>),
    Ass(AssFile),
}

#[derive(Clone)]
pub struct Document {
    pub body: Body,
    bom: bool,
    crlf: bool,
    /// Escrito de oído: una línea es una frase entera y hay que repartirla al guardar.
    spoken: bool,
}

/// Aspecto elegido por el usuario. El tamaño se expresa sobre un lienzo de 1080
/// líneas para que se vea igual en episodios con distinto PlayResY.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub font: String,
    pub size_1080: f32,
    pub color: [u8; 3],
}

impl Default for Look {
    fn default() -> Self {
        Look { font: "Arial".into(), size_1080: 66.0, color: [255, 255, 255] }
    }
}

/// Lee texto en UTF-8, UTF-16 (con BOM) o, si no es Unicode, Windows-1252.
pub fn decode(bytes: &[u8]) -> String {
    if let Some((enc, n)) = encoding_rs::Encoding::for_bom(bytes) {
        let text = enc.decode_without_bom_handling(&bytes[n..]).0;
        return if enc == encoding_rs::UTF_8 { format!("\u{feff}{text}") } else { text.into_owned() };
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}

impl Document {
    pub fn load(path: &Path) -> Result<Document> {
        let bytes = std::fs::read(path).with_context(|| crate::tf!("no pude leer {}", path.display()))?;
        Ok(Document::parse(&path.to_string_lossy(), &decode(&bytes)))
    }

    pub fn parse(name: &str, content: &str) -> Document {
        // Por su contenido y no por su nombre: hay .srt descargados que son .vtt por dentro.
        if vtt::is_vtt(content) {
            return Document { body: Body::Srt(srt::parse(&vtt::to_srt(content))), bom: false, crlf: true, spoken: false };
        }
        let body = match detect_format(name, content) {
            Format::Srt => Body::Srt(srt::parse(content)),
            Format::Ass => Body::Ass(AssFile::parse(content)),
        };
        Document { body, bom: content.starts_with('\u{feff}'), crlf: content.contains("\r\n"), spoken: false }
    }

    /// Subtítulos escuchados del audio: (inicio, fin, texto) en milisegundos.
    pub fn from_speech(lines: &[(u64, u64, String)]) -> Document {
        let cues = lines
            .iter()
            .enumerate()
            .map(|(i, (a, b, t))| Cue { index: (i + 1).to_string(), time: Some(srt_span(*a, *b)), text: vec![t.clone()] })
            .collect();
        Document { body: Body::Srt(cues), bom: false, crlf: true, spoken: true }
    }

    /// El texto tal cual, sin repartir las frases largas: para guardar lo escuchado.
    pub fn render_raw(&self) -> String {
        Document { spoken: false, ..self.clone() }.render(None).1
    }

    pub fn is_spoken(&self) -> bool {
        self.spoken
    }

    /// Vuelve a marcar como escuchado un .srt que se guardó de `from_speech`.
    pub fn spoken(mut self) -> Document {
        self.spoken = true;
        self
    }

    pub fn format(&self) -> Format {
        match self.body {
            Body::Srt(_) => Format::Srt,
            Body::Ass(_) => Format::Ass,
        }
    }

    pub fn ass(&self) -> Option<&AssFile> {
        match &self.body {
            Body::Ass(f) => Some(f),
            Body::Srt(_) => None,
        }
    }

    /// Alcance por defecto: todo el diálogo y los carteles, sin canciones.
    pub fn default_scope(&self) -> TranslateScope {
        match &self.body {
            Body::Srt(_) => TranslateScope::AllDialogue,
            Body::Ass(f) => TranslateScope::OnlyStyles(
                f.style_usage().into_iter().map(|(n, _)| n).filter(|n| !AssFile::is_song_style(n)).collect(),
            ),
        }
    }

    /// En qué idioma está el texto, por sus letras o sus palabras.
    pub fn language(&self) -> Source {
        let (mut kana, mut hangul, mut han, mut all) = (0, 0, 0, 0);
        for c in self.items(&self.default_scope()).iter().flat_map(|i| i.plain_source().chars().collect::<Vec<_>>()).filter(|c| c.is_alphabetic()) {
            all += 1;
            match c as u32 {
                0x3040..=0x30FF => kana += 1,
                0x1100..=0x11FF | 0xAC00..=0xD7AF => hangul += 1,
                0x3400..=0x9FFF => han += 1,
                _ => {}
            }
        }
        // Basta con una parte: suele haber nombres, títulos o créditos en letra latina.
        match () {
            _ if (kana + han) * 4 > all && kana * 10 > han => Source::Japanese,
            _ if hangul * 4 > all => Source::Korean,
            _ if han * 4 > all => Source::Chinese,
            _ if self.is_english() => Source::English,
            _ => Source::Other,
        }
    }

    /// El idioma del que se parte para traducir a `to`. Lo normal es que sea inglés, y un texto
    /// corto puede no parecerlo: solo se duda de él al traducir al inglés.
    pub fn source_for(&self, to: &Lang) -> Source {
        match self.language() {
            Source::Other if !to.is_english() => Source::English,
            s => s,
        }
    }

    /// ¿El texto está en inglés? Muchos videos no dicen el idioma de sus subtítulos.
    pub fn is_english(&self) -> bool {
        const EN: [&str; 16] =
            ["the", "you", "and", "is", "that", "what", "of", "it", "this", "was", "are", "have", "with", "i'm", "it's", "don't"];
        // Las más comunes de otros idiomas que usan nuestras letras.
        const OTHER: [&str; 18] = [
            "que", "de", "la", "el", "los", "un", "una", "por", "para", "não", "você", "les", "des", "est", "und", "der",
            "das", "ich",
        ];
        let (mut en, mut other, mut all) = (0, 0, 0);
        for i in self.items(&self.default_scope()) {
            for w in i.plain_source().to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'') {
                all += !w.is_empty() as usize;
                en += EN.contains(&w) as usize;
                other += OTHER.contains(&w) as usize;
            }
        }
        en * 20 > all && en > other * 3
    }

    /// Líneas traducibles en orden de aparición en pantalla.
    pub fn items(&self, scope: &TranslateScope) -> Vec<Item> {
        let mut out: Vec<Item> = match &self.body {
            Body::Srt(cues) => {
                let mut span = (0, 0);
                let mut v = Vec::new();
                for (line, c) in cues.iter().enumerate() {
                    if let Some(t) = &c.time {
                        span = parse_span(t).unwrap_or(span);
                    } else if line == 0 {
                        continue; // texto suelto antes del primer tiempo: no es un cue
                    }
                    let raw = join_cue(&c.text);
                    if tags::has_words(&raw) {
                        v.push(new_item(line, span, "", None, &raw));
                    }
                }
                v
            }
            Body::Ass(f) => f
                .translatable(scope)
                .into_iter()
                .filter_map(|line| match &f.lines[line] {
                    Line::Event(e) => {
                        let t = |k: usize| e.fields.get(k).and_then(|s| parse_time(s)).unwrap_or(0);
                        let who = e.fields.get(4).map(|s| s.trim()).filter(|s| !s.is_empty());
                        Some(new_item(line, (t(1), t(2)), e.style(), who, &e.text))
                    }
                    _ => None,
                })
                .collect(),
        };
        out.sort_by_key(|i| i.start_ms);
        out
    }

    /// Pone las traducciones en el documento. Lo que no tenga traducción queda igual.
    pub fn apply(&mut self, items: &[Item]) {
        for it in items {
            let Some(target) = &it.target else { continue };
            let text = format!("{}{}{}", it.prefix, target, it.suffix);
            match &mut self.body {
                Body::Srt(cues) => {
                    if let Some(c) = cues.get_mut(it.line) {
                        // Una línea vacía partiría el cue en dos.
                        c.text = text.replace("\\N", "\n").split('\n').map(str::trim)
                            .filter(|l| !l.is_empty()).map(str::to_string).collect();
                    }
                }
                Body::Ass(f) => f.set_text_at(it.line, text.replace(['\r', '\n'], "\\N")),
            }
        }
    }

    /// Texto final y su extensión. Con `look`, un .srt sale como .ass, porque el
    /// formato .srt no puede guardar fuente ni tamaño.
    pub fn render(&self, look: Option<(&Look, &[String])>) -> (&'static str, String) {
        if let (true, Body::Srt(cues)) = (self.spoken, &self.body) {
            return Document { body: Body::Srt(share_out(cues)), spoken: false, ..self.clone() }.render(look);
        }
        let woken = self.wake();
        match (woken.as_ref().unwrap_or(&self.body), look) {
            (Body::Srt(cues), None) => {
                let mut s = srt::build(cues);
                if self.crlf {
                    s = s.replace('\n', "\r\n");
                }
                if self.bom {
                    s.insert(0, '\u{feff}');
                }
                ("srt", s)
            }
            (Body::Srt(cues), Some((look, _))) => ("ass", srt_to_ass(cues, look)),
            (Body::Ass(f), None) => ("ass", f.build()),
            (Body::Ass(f), Some((look, styles))) => {
                let mut f = f.clone();
                let edit = StyleEdit {
                    font: Some(look.font.clone()),
                    size: Some(round1(look.size_1080 * f.play_res_y() as f32 / 1080.0)),
                    color: Some(look.color),
                };
                for s in styles {
                    f.set_style(s, &edit);
                }
                ("ass", f.build())
            }
        }
    }
}

impl Document {
    /// Al meter un subtítulo en un .mp4, las frases que salen a la vez pierden su duración
    /// menos la última: están en el archivo pero ningún reproductor las enseña. Se suman a la
    /// que sí se ve, encima y en su orden. `None` = no hay nada que arreglar.
    fn wake(&self) -> Option<Body> {
        // Más de tres textos a la vez son los créditos encima de una canción: taparían la imagen.
        const MOST: usize = 3;
        let Body::Srt(cues) = &self.body else { return None };
        let span: Vec<Option<(u64, u64)>> = cues.iter().map(|c| c.time.as_deref().and_then(parse_span)).collect();
        let shown = |k: usize| span[k].is_some_and(|(a, b)| b > a);
        let mut out = cues.clone();
        let (mut from, mut any) = (0, false);
        while from < cues.len() {
            let Some((start, _)) = span[from] else {
                from += 1;
                continue;
            };
            let to = (from..cues.len()).find(|&k| span[k].is_none_or(|s| s.0 != start)).unwrap_or(cues.len());
            let mut texts: Vec<&Vec<String>> = Vec::new();
            for k in from..to {
                if !texts.contains(&&cues[k].text) {
                    texts.push(&cues[k].text);
                }
            }
            if texts.len() <= MOST {
                // Muchos sitios repiten cada frase dos veces: con una basta.
                let mut seen: Vec<&Vec<String>> = (from..to).filter(|&k| shown(k)).map(|k| &cues[k].text).collect();
                let mut waiting: Vec<String> = Vec::new();
                for k in from..to {
                    if shown(k) {
                        any |= !waiting.is_empty();
                        waiting.extend(cues[k].text.iter().cloned());
                        out[k].text = std::mem::take(&mut waiting);
                    } else if !seen.contains(&&cues[k].text) {
                        seen.push(&cues[k].text);
                        waiting.extend(cues[k].text.iter().cloned());
                    }
                }
            }
            from = to;
        }
        any.then_some(Body::Srt(out))
    }
}

fn round1(v: f32) -> f32 {
    ((v * 10.0).round() / 10.0).max(1.0)
}

fn new_item(line: usize, (start_ms, end_ms): (u64, u64), style: &str, who: Option<&str>, raw: &str) -> Item {
    let (a, b, c) = tags::split_affixes(raw);
    Item {
        line,
        start_ms,
        end_ms,
        style: style.to_string(),
        speaker: who.map(str::to_string),
        voice: None,
        prefix: a.to_string(),
        source: b.trim().to_string(),
        suffix: c.to_string(),
        target: None,
        issue: None,
        edited: false,
    }
}

/// Une las líneas de un cue. Conserva el salto solo si separa a dos personas ("- Hola").
fn join_cue(lines: &[String]) -> String {
    let joined = lines.join("\n");
    // <i>uno</i>\n<i>dos</i> es una sola cursiva partida por el salto.
    let joined = joined.replace("</i>\n<i>", "\n");
    flatten_breaks(&joined, "\n")
}

fn is_dash(s: &str) -> bool {
    tags::visible(s).starts_with(['-', '–', '—'])
}

/// Quita los saltos que solo reparten una frase en dos renglones; los que separan
/// a dos personas quedan como `\N`.
pub(crate) fn flatten_breaks(text: &str, br: &str) -> String {
    let mut out = String::new();
    for (i, part) in text.split(br).enumerate() {
        if i > 0 {
            if is_dash(part) {
                out.push_str("\\N");
            } else if !out.ends_with(' ') {
                out.push(' ');
            }
        }
        out.push_str(part.trim());
    }
    out
}

/// Reparte una frase larga en renglones parecidos, sin partir palabras ni tags.
pub(crate) fn rewrap(text: &str) -> String {
    if text.contains("\\N") {
        return text.to_string();
    }
    let len = tags::visible(text).chars().count();
    if len <= LINE_CHARS {
        return text.to_string();
    }
    let rows = len.div_ceil(LINE_CHARS + 6).max(2);
    // Espacios fuera de los tags, con cuántos caracteres visibles llevan delante.
    let mut spaces: Vec<(usize, usize, char)> = Vec::new();
    let (mut seen, mut depth, mut prev) = (0usize, 0usize, ' ');
    for (p, c) in text.char_indices() {
        match c {
            '{' | '<' => depth += 1,
            '}' | '>' if depth > 0 => {
                depth -= 1;
                continue;
            }
            _ => {}
        }
        if depth > 0 {
            continue;
        }
        if c == ' ' {
            spaces.push((p, seen, prev));
        }
        seen += 1;
        prev = c;
    }
    let mut cuts: Vec<usize> = Vec::new();
    for r in 1..rows {
        let want = len * r / rows;
        let best = spaces.iter().filter(|s| !cuts.contains(&s.0)).min_by_key(|(_, at, prev)| {
            // Cortar tras un signo de puntuación se lee mejor que a mitad de frase.
            at.abs_diff(want) + if ",.;:!?…".contains(*prev) { 0 } else { 5 }
        });
        cuts.extend(best.map(|s| s.0));
    }
    cuts.sort_unstable();
    let mut out = text.to_string();
    for p in cuts.into_iter().rev() {
        out.replace_range(p..p + 1, "\\N");
    }
    out
}

/// "0:01:02.34" o "00:01:02,340" -> milisegundos.
pub fn parse_time(s: &str) -> Option<u64> {
    let s = s.trim();
    let (hms, frac) = s.split_once(['.', ','])?;
    let mut p = hms.split(':').map(|x| x.trim().parse::<u64>().ok());
    let (h, m, sec) = (p.next()??, p.next()??, p.next()??);
    let digits: String = frac.chars().take_while(|c| c.is_ascii_digit()).take(3).collect();
    let ms = digits.parse::<u64>().ok()? * 10u64.pow(3 - digits.len() as u32);
    Some(((h * 60 + m) * 60 + sec) * 1000 + ms)
}

pub(crate) fn parse_span(t: &str) -> Option<(u64, u64)> {
    let (a, b) = t.split_once("-->")?;
    Some((parse_time(a)?, parse_time(b)?))
}

fn srt_span(a: u64, b: u64) -> String {
    let t = |ms: u64| format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
    format!("{} --> {}", t(a), t(b))
}

/// Reparte cada frase larga en trozos de dos renglones, con el tiempo que le toca a cada uno
/// según su largo. Corta donde se respira: tras un punto, una coma o, si no hay, un espacio.
fn share_out(cues: &[Cue]) -> Vec<Cue> {
    const MOST: usize = LINE_CHARS * 2;
    /// Más tiempo con lo mismo en pantalla se hace raro.
    const LONG_MS: u64 = 7000;
    let mut out: Vec<Cue> = Vec::new();
    for c in cues {
        let text = c.text.join(" ");
        let total = text.chars().count();
        let Some((a, b)) = c.time.as_deref().and_then(parse_span) else {
            out.push(c.clone());
            continue;
        };
        let slow = if total > LINE_CHARS { (b - a).div_ceil(LONG_MS) as usize } else { 1 };
        let pieces = total.div_ceil(MOST).max(slow).max(1);
        let want = total.div_ceil(pieces).max(1);
        let most = if slow > 1 { (want * 4 / 3).min(MOST) } else { MOST };
        let mut parts: Vec<String> = Vec::new();
        let mut rest: Vec<char> = text.chars().collect();
        while rest.len() > most {
            let cut = |ends: &str| (want / 2..most.min(rest.len() - 1)).filter(|&i| ends.contains(rest[i])).min_by_key(|i| i.abs_diff(want));
            let at = cut(".!?…。！？؟").or_else(|| cut(",;:—、،")).or_else(|| cut(" ")).unwrap_or(most - 1) + 1;
            parts.push(rest.drain(..at).collect::<String>().trim().to_string());
        }
        parts.push(rest.into_iter().collect::<String>().trim().to_string());
        parts.retain(|p| !p.is_empty());
        let all = parts.iter().map(|p| p.chars().count()).sum::<usize>().max(1) as u64;
        let mut seen = 0;
        for p in parts {
            let from = a + (b - a) * seen / all;
            seen += p.chars().count() as u64;
            let lines = rewrap(&p).split("\\N").map(str::to_string).collect();
            out.push(Cue { index: String::new(), time: Some(srt_span(from, a + (b - a) * seen / all)), text: lines });
        }
    }
    out.iter_mut().enumerate().for_each(|(i, c)| c.index = (i + 1).to_string());
    out
}

fn ass_time(ms: u64) -> String {
    let cs = (ms + 5) / 10;
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, cs / 6000 % 60, cs / 100 % 60, cs % 100)
}

/// Cabecera de un .ass de 1920×1080 con un solo estilo "Dialogo".
pub fn ass_header(look: &Look) -> String {
    format!(
        "[Script Info]\nTitle: AniSub\nScriptType: v4.00+\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\
         PlayResX: 1920\nPlayResY: 1080\n\n[V4+ Styles]\n\
         Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, \
         Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, \
         Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Dialogo,{},{},{},&H000000FF,&H00101010,&H80000000,0,0,0,0,100,100,0,0,1,3.5,1.5,2,120,120,60,1\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        look.font.replace(',', " "),
        round1(look.size_1080),
        format_color(look.color, 0),
    )
}

fn srt_to_ass(cues: &[Cue], look: &Look) -> String {
    let mut out = ass_header(look);
    let mut span = None;
    for c in cues {
        span = c.time.as_deref().and_then(parse_span).or(span);
        let Some((a, b)) = span else { continue };
        if c.text.iter().all(|l| l.trim().is_empty()) {
            continue;
        }
        let text = html_to_ass(&c.text.join("\\N"));
        out.push_str(&format!("Dialogue: 0,{},{},Dialogo,,0,0,0,,{text}\n", ass_time(a), ass_time(b)));
    }
    out
}

/// `<i>`, `<b>`, `<u>`, `<s>` y `<font color>` a sus equivalentes de .ass.
fn html_to_ass(s: &str) -> String {
    use std::sync::OnceLock;
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    static COLOR: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?i)<(/?)(i|b|u|s|font)(\s[^>]*)?>").unwrap());
    let color =
        COLOR.get_or_init(|| regex::Regex::new(r##"(?i)color\s*=\s*["']?#?([0-9a-f]{6})"##).unwrap());
    re.replace_all(s, |c: &regex::Captures| {
        let open = c[1].is_empty();
        let tag = c[2].to_ascii_lowercase();
        if tag != "font" {
            return format!("{{\\{tag}{}}}", open as u8);
        }
        match c.get(3).and_then(|a| color.captures(a.as_str())) {
            Some(h) => format!("{{\\c&H{}{}{}&}}", &h[1][4..6], &h[1][2..4], &h[1][0..2]),
            None if !open => "{\\c}".into(),
            None => String::new(),
        }
    })
    .into_owned()
}

impl Document {
    /// .ass para la vista previa: solo lo que está en pantalla en `at_ms`, fijo desde el
    /// segundo cero para que ffmpeg lo dibuje sobre un único fotograma.
    pub fn preview_ass(&self, items: &[Item], at_ms: u64, look: Option<(&Look, &[String])>) -> String {
        let mut d = self.clone();
        d.apply(items);
        let default = Look::default();
        let look = look.or(matches!(d.body, Body::Srt(_)).then_some((&default, &[][..])));
        let mut f = AssFile::parse(&d.render(look).1);
        f.lines.retain_mut(|l| {
            let Line::Event(e) = l else { return true };
            let t = |k: usize| e.fields.get(k).and_then(|s| parse_time(s)).unwrap_or(0);
            let on = e.kind == "Dialogue" && t(1) <= at_ms && at_ms < t(2);
            if on {
                e.fields[1] = "0:00:00.00".into();
                e.fields[2] = "9:59:59.00".into();
            }
            on
        });
        f.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_que_sale_a_la_vez_no_se_queda_sin_tiempo() {
        let cue = |n: usize, a: &str, b: &str, t: &str| format!("{n}\n00:00:{a},000 --> 00:00:{b},000\n{t}\n\n");
        let times = |s: &str| Document::parse("a.srt", s).render(None).1.matches(" --> ").count();
        // Dos personas a la vez, y la primera repetida.
        let s = [cue(1, "05", "05", "Hola."), cue(2, "05", "05", "Hola."), cue(3, "05", "08", "Adiós."), cue(4, "09", "09", "Sola."), cue(5, "10", "12", "Fin.")].concat();
        let out = Document::parse("a.srt", &s).render(None).1;
        assert!(out.contains("3\n00:00:05,000 --> 00:00:08,000\nHola.\nAdiós.\n"), "{out}");
        assert_eq!(out.matches("Hola.\nAdiós.").count(), 1);
        assert!(out.contains("4\n00:00:09,000 --> 00:00:09,000\nSola."), "{out}");
        assert_eq!(times(&s), 5);
        // Un montón de créditos a la vez se queda como estaba, y lo normal no cambia.
        let many: String = (1..=5).map(|k| cue(k, "05", if k == 5 { "08" } else { "05" }, &format!("Nombre {k}"))).collect();
        assert_eq!(Document::parse("a.srt", &many).render(None).1.trim(), many.trim());
        let plain = [cue(1, "05", "07", "Hola."), cue(2, "05", "08", "Adiós.")].concat();
        assert_eq!(Document::parse("a.srt", &plain).render(None).1.trim(), plain.trim());
    }
}
