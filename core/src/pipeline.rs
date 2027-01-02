//! Traduce un documento entero: arma los lotes con contexto, reintenta lo que sale
//! mal, y marca lo dudoso para que lo revise una persona. Un lote malo nunca tira
//! abajo el episodio.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::Result;
use regex::Regex;

use crate::document::{flatten_breaks, rewrap, Issue, Item};
use crate::media::Cancelled;
use crate::agree::{agree, depends_on_speaker};
use crate::lang::{Lang, Source, Voice};
use crate::translate::{Batch, TranslateError, Translator};
use crate::{tags, tone, Format, Glossary};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub batch: usize,
    /// Líneas previas ya traducidas que acompañan a cada lote.
    pub before: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options { batch: 20, before: 4 }
    }
}

/// Resultado de una línea.
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub target: Option<String>,
    pub issue: Option<Issue>,
}

struct Prepared {
    masked: String,
    tags: Vec<String>,
    wrap: bool,
}

fn prepare(it: &Item, fmt: Format) -> Prepared {
    // Un cartel colocado a mano (\pos) conserva sus saltos; en el diálogo solo reparten
    // la frase en renglones, así que se quitan y se vuelven a calcular en español.
    let placed = [&it.prefix, &it.source].iter().any(|s| s.contains("\\pos(") || s.contains("\\move("));
    let has_break = it.source.contains("\\N");
    let (text, wrap) = match fmt {
        Format::Srt => (it.source.clone(), true),
        Format::Ass if placed || !has_break => (it.source.clone(), false),
        Format::Ass => (flatten_breaks(&it.source, "\\N"), true),
    };
    let (masked, tags) = tags::protect(&text);
    Prepared { masked, tags, wrap }
}

/// Con qué se juzga y se pule cada línea.
#[derive(Clone, Copy)]
struct Judge<'a> {
    glossary: &'a Glossary,
    lang: &'static Lang,
    source: Source,
}

/// El original tal como lo miran las comprobaciones: sin tags y con puntuación occidental.
fn reading(masked: &str) -> String {
    let s = tags::strip_sentinels(masked);
    if s.is_ascii() {
        return s;
    }
    let s = s.replace("……", "…").replace('…', "...");
    s.chars()
        .map(|c| match c {
            '。' | '．' => '.',
            '、' | '，' => ',',
            '？' => '?',
            '！' => '!',
            '「' | '」' | '『' | '』' => '"',
            c => c,
        })
        .collect()
}

/// Quién habla según el glosario o, si no, según su voz.
pub fn voice_of(it: &Item, g: &Glossary) -> Option<Voice> {
    match it.speaker.as_deref().and_then(|s| g.find(s)) {
        Some(c) => c.voice(),
        None => it.voice,
    }
}

/// "Hi" o "Y-Yes." sueltos a veces vuelven sin traducir: no hay frase de la que tirar.
fn greeting(src: &str, line: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^([^\p{L}]*)(?:(\p{L})-)?(\p{L}+)([^\p{L}]*)$").unwrap());
    let same = |a: &str, b: &str| a.trim_matches(|c: char| !c.is_alphabetic()).eq_ignore_ascii_case(b.trim_matches(|c: char| !c.is_alphabetic()));
    let Some(c) = re.captures(line).filter(|_| same(src, line)) else { return line.to_string() };
    let new = match c[3].to_lowercase().as_str() {
        "hi" | "hello" | "hey" => "Hola",
        "yes" | "yeah" | "yep" => "Sí",
        "bye" | "goodbye" => "Adiós",
        "thanks" => "Gracias",
        "sorry" => "Perdón",
        "what" => "Qué",
        "wait" => "Espera",
        "okay" | "ok" => "Está bien",
        _ => return line.to_string(),
    };
    let first = new.chars().next().unwrap_or_default();
    let stammer = if c.get(2).is_some() { format!("{first}-") } else { String::new() };
    format!("{}{stammer}{new}{}", &c[1], &c[4])
}

/// Quita lo que el modelo añade de su cosecha: la etiqueta de quién habla ("[mujer]", "Rika:"),
/// esté donde esté, comillas sin pareja, puntos de más y signos en mitad de un tartamudeo.
pub fn tidy(src: &str, line: &str) -> String {
    static WHO: OnceLock<Regex> = OnceLock::new();
    static NAME: OnceLock<Regex> = OnceLock::new();
    static TWICE: OnceLock<Regex> = OnceLock::new();
    static DOTS: OnceLock<Regex> = OnceLock::new();
    static STAMMER: OnceLock<Regex> = OnceLock::new();
    static GOES_ON: OnceLock<Regex> = OnceLock::new();
    static CAPITAL: OnceLock<Regex> = OnceLock::new();
    static STUTTER: OnceLock<Regex> = OnceLock::new();
    static INITIAL: OnceLock<Regex> = OnceLock::new();
    let re = |c: &'static OnceLock<Regex>, p: &str| c.get_or_init(|| Regex::new(p).unwrap());
    let who = re(&WHO, r"(?i)\[(?:[^\[\]]{1,40}, )?(?:mujer|hombre)\]\s*");
    let mut t = line.to_string();
    if !who.is_match(src) {
        t = who.replace_all(&t, "").into_owned();
    }
    if !src.contains(':') {
        t = re(&NAME, r"^((?:⟦[^⟧]*⟧|<[^>]*>|\{[^}]*\})*[^\p{L}\[]*)\p{Lu}[\p{L}-]+(?: \p{Lu}[\p{L}-]+)?: ").replace(&t, "$1").into_owned();
    }
    if t != line {
        t = re(&TWICE, r"^((?:⟦[^⟧]*⟧|<[^>]*>|\{[^}]*\})*(?:\.{3}|…))\s*(?:\.{3}|…)").replace(&t, "$1").into_owned();
    }
    if !src.contains("....") {
        t = re(&DOTS, r"\.{4,}").replace_all(&t, "...").into_owned();
    }
    // Los puntos suspensivos, como en el original; y lo que sigue a "...", en minúscula.
    if src.contains("...") && !src.contains('…') {
        t = t.replace('…', "...");
    }
    if re(&GOES_ON, r"^(?:⟦[^⟧]*⟧|<[^>]*>|\{[^}]*\})*\.{3}\s*(?:\p{Ll}|I\b)").is_match(src) {
        t = re(&CAPITAL, r"^((?:⟦[^⟧]*⟧|<[^>]*>|\{[^}]*\})*\.{3}[¡¿]*)(\p{Lu})(\p{Ll}*)\b([-]?)")
            .replace(&t, |c: &regex::Captures| {
                let word = format!("{}{}", &c[2], &c[3]);
                let name = src.contains(word.as_str()) || word == "Dios" || !c[4].is_empty();
                if name { c[0].to_string() } else { format!("{}{}{}", &c[1], c[2].to_lowercase(), &c[3]) }
            })
            .into_owned();
    }
    // Las comillas, como en el original.
    if src.contains('"') && !src.contains(['“', '«']) {
        t = t.replace(['“', '”', '„', '«', '»'], "\"");
    }
    if !src.contains('"') && t.matches('"').count() == 1 {
        t = t.replace('"', "");
    }
    // Algunos sitios pegan los subtítulos a trozos y dejan la cabecera del siguiente en la última línea.
    if let Some(cut) = t.trim_end().strip_suffix("WEBVTT").filter(|c| !c.is_empty()) {
        t = cut.trim_end().to_string();
    }
    // "N-Mucho gusto": al tartamudear se repite la letra de la palabra que sigue.
    if re(&STUTTER, r"\b\p{L}-\p{L}").is_match(src) {
        t = re(&INITIAL, r"\b(\p{Lu})-(\p{Lu})(\p{Ll}*)").replace_all(&t, |c: &regex::Captures| format!("{0}-{0}{1}", &c[2], &c[3])).into_owned();
    }
    // "H-H-¡Qué calor!" -> "¡Q-Q-Qué calor!"
    re(&STAMMER, r"([¡¿]?)((?:\p{L}-)+)([¡¿])(\p{L})")
        .replace_all(&t, |c: &regex::Captures| format!("{}{}{}", &c[3], format!("{}-", c[4].to_uppercase()).repeat(c[2].matches('-').count()), &c[4]))
        .into_owned()
}

fn finish(it: &Item, p: &Prepared, raw: &str, j: Judge) -> Done {
    let src = reading(&p.masked);
    let mut line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    line = tidy(&src, &line);
    if !src.starts_with('[') && line.starts_with('[') {
        if let Some(end) = line.find(']').filter(|e| *e < 60) {
            line = line[end + 1..].trim_start().to_string();
        }
    }
    if j.lang.rtl {
        line = line.replace('؟', "?");
    }
    line = calm_marks(&src, &same_ending(&src, &fix_honorifics(&src, &line)));
    if j.lang.is_spanish() {
        line = open_marks(&line);
    } else {
        // Los signos de apertura son solo del español.
        line = line.replace(['¿', '¡'], "");
    }
    if j.lang.is_spanish() {
        line = greeting(&src, &line);
    }
    if j.lang.code == "es-419" && line != src {
        line = crate::latino::neutral(&line);
    }
    let voice = voice_of(it, j.glossary);
    if let Some(v) = voice {
        line = agree(j.lang, v, &src, &line);
    }
    let mut issue = check(&src, &tags::strip_sentinels(&line), j);
    // No se sabe quién habla y se nota en la frase: que lo diga una persona.
    if issue.is_none() && voice.is_none() && depends_on_speaker(j.lang, &src, &line) {
        issue = Some(Issue::Gender);
    }
    if j.lang.rtl {
        line = line.replace('?', "؟");
    }
    let r = tags::restore_checked(&line, &p.tags, &p.masked);
    let issue = issue.or((r.repaired && !it.source.is_empty()).then_some(Issue::Format));
    if issue == Some(Issue::Failed) {
        return Done { target: None, issue };
    }
    let text = if p.wrap { rewrap(&r.text) } else { r.text };
    Done { target: Some(text), issue }
}

/// Traduce las líneas que aún no tienen `target`. `on` recibe cada resultado con su
/// posición en `items` según va saliendo, así que cancelar no pierde lo hecho.
pub fn translate_items(
    tr: &Translator,
    fmt: Format,
    items: &[Item],
    opts: Options,
    cancel: &AtomicBool,
    on: &mut dyn FnMut(usize, Done),
) -> Result<()> {
    // Un video en inglés escuchado para tener subtítulos en inglés: ya están escritos.
    if tr.lang.is_same(tr.source) {
        for (i, it) in items.iter().enumerate().filter(|(_, it)| it.target.is_none()) {
            on(i, Done { target: Some(it.source.clone()), issue: None });
        }
        return Ok(());
    }
    let prep: Vec<Prepared> = items.iter().map(|i| prepare(i, fmt)).collect();
    let j = tr.judge();
    let mut done: Vec<Option<String>> = items.iter().map(|i| i.target.clone()).collect();

    // Los carteles animados repiten el mismo texto en decenas de líneas seguidas:
    // se traduce la primera y las demás copian el resultado.
    let mut copy_of: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut todo: Vec<usize> = Vec::new();
    let mut recent: HashMap<(&str, Option<&str>, &str), (usize, u64)> = HashMap::new();
    for (i, it) in items.iter().enumerate() {
        if done[i].is_some() {
            continue;
        }
        // La letra en japonés de las canciones ya va acompañada de su traducción.
        if tr.source == Source::English && stays(items, i) {
            done[i] = Some(it.source.clone());
            on(i, Done { target: done[i].clone(), issue: None });
            continue;
        }
        let key = (it.style.as_str(), it.speaker.as_deref(), prep[i].masked.as_str());
        match recent.get_mut(&key) {
            Some((first, end)) if it.start_ms <= *end + 200 => {
                *end = it.end_ms.max(*end);
                copy_of.entry(*first).or_default().push(i);
            }
            _ => {
                recent.insert(key, (i, it.end_ms));
                todo.push(i);
            }
        }
    }

    let mut from = 0;
    while from < todo.len() {
        let size = batch_size(todo[from..].iter().map(|&i| prep[i].masked.chars().count()), opts.batch, tr.source);
        let chunk = &todo[from..from + size];
        from += size;
        let raw = run_chunk(tr, items, &prep, &done, chunk, opts, cancel)?;
        for (&i, raw) in chunk.iter().zip(raw) {
            let judge = |r: &str| {
                let mut d = finish(&items[i], &prep[i], r, j);
                if severity(d.issue) < severity(Some(Issue::Untranslated)) && echoes(&prep, i, r) {
                    d.issue = Some(Issue::Untranslated);
                }
                d
            };
            let mut out = match &raw {
                Some(r) => judge(r),
                None => Done { target: None, issue: Some(Issue::Failed) },
            };
            // Primero con las líneas de alrededor; si sigue sin traducirse, sola, por si son
            // ellas las que confunden al modelo.
            let last = if tr.source.is_dense() { Issue::Addition } else { Issue::Foreign };
            for (alone, worth) in [(false, Issue::Name), (true, last)] {
                if severity(out.issue) < severity(Some(worth)) {
                    break;
                }
                if let Some(again) = retry_one(tr, items, &prep, &done, i, opts, alone, cancel)? {
                    let again = judge(&again);
                    if severity(again.issue) < severity(out.issue) {
                        out = again;
                    }
                }
            }
            // Una grosería que ha salido limpia: se pide otra vez, suelta y avisando.
            for heat in [0.2, 0.6, 0.9] {
                let soft = |d: &Done| d.target.as_deref().is_some_and(|t| tone::softened(&items[i].source, t, tr.lang, tr.source));
                if !soft(&out) || cancel.load(Ordering::Relaxed) {
                    break;
                }
                if let Some(again) = retry_rough(tr, items, &prep, i, heat)? {
                    let again = judge(&again);
                    if !soft(&again) && severity(again.issue) <= severity(out.issue) {
                        out = again;
                    }
                }
            }
            if let Some(t) = out.target.as_deref().filter(|t| tone::softened(&items[i].source, t, tr.lang, tr.source)) {
                if let Some(t) = tone::strengthen(&items[i].source, t, tr.lang) {
                    out.target = Some(t);
                }
            }
            done[i] = out.target.clone();
            for &c in copy_of.get(&i).into_iter().flatten() {
                on(c, out.clone());
            }
            on(i, out);
        }
    }
    Ok(())
}

/// Cuántas líneas caben en el próximo lote: `most` como mucho, y sin pasarse de texto, que si
/// no la respuesta no cabe en la memoria del modelo y hay que repetirla por partes.
fn batch_size(lengths: impl Iterator<Item = usize>, most: usize, from: Source) -> usize {
    if from.is_dense() {
        return 1;
    }
    let room = 1100;
    let mut sum = 0;
    let n = lengths
        .take(most.max(1))
        .take_while(|l| {
            sum += l;
            sum <= room
        })
        .count();
    n.max(1)
}

/// Vuelve a traducir una sola línea, con las de alrededor como contexto.
pub fn translate_one(tr: &Translator, fmt: Format, items: &[Item], pos: usize) -> Result<Done> {
    // Solo hace falta el vecindario de la línea.
    let from = pos.saturating_sub(12);
    let near = &items[from..(pos + 3).min(items.len())];
    let prep: Vec<Prepared> = near.iter().map(|i| prepare(i, fmt)).collect();
    let done: Vec<Option<String>> = near.iter().map(|i| i.target.clone()).collect();
    let no = AtomicBool::new(false);
    let p = pos - from;
    let raw = retry_one(tr, near, &prep, &done, p, Options::default(), false, &no)?
        .ok_or_else(|| TranslateError::BadOutput(crate::i18n::tr("el modelo no dio una respuesta válida").into()))?;
    Ok(finish(&near[p], &prep[p], &raw, tr.judge()))
}

impl Translator {
    fn judge(&self) -> Judge<'_> {
        Judge { glossary: &self.glossary, lang: self.lang, source: self.source }
    }
}

fn severity(i: Option<Issue>) -> u8 {
    match i {
        None => 0,
        // Volver a preguntar no aclara quién habla.
        Some(Issue::Format | Issue::Gender) => 1,
        Some(Issue::Name) => 2,
        Some(Issue::Omission | Issue::Addition) => 3,
        Some(Issue::Foreign) => 4,
        Some(Issue::Untranslated) => 5,
        Some(Issue::Failed) => 6,
    }
}

fn context(done: &[Option<String>], first: usize, n: usize) -> Vec<String> {
    let mut v: Vec<String> =
        done[..first].iter().rev().flatten().take(n).map(|s| tags::visible(s)).collect();
    v.reverse();
    v
}

fn ask(
    tr: &Translator,
    items: &[Item],
    prep: &[Prepared],
    done: &[Option<String>],
    chunk: &[usize],
    opts: Options,
    temperature: Option<f32>,
) -> Result<Vec<String>, TranslateError> {
    // Suelta y en texto corrido: desde el japonés va mejor así, y si lleva comillas no hay
    // formato que se corte al llegar a ellas.
    if let Some(&i) = chunk.first().filter(|i| chunk.len() == 1 && (tr.source.is_dense() || prep[**i].masked.contains('"'))) {
        let heard: Vec<String> = prep[i.saturating_sub(4)..i].iter().map(|p| tags::strip_sentinels(&p.masked)).collect();
        let voice = voice_of(&items[i], &tr.glossary);
        let name = items[i].speaker.as_deref().and_then(|s| tr.glossary.find(s)).map(|c| c.name.clone());
        let who = (name.is_some() || voice.is_some()).then(|| (name.unwrap_or_default(), voice));
        return tr.translate_line(&prep[i].masked, &heard, who, tone::is_rough(&prep[i].masked, tr.source), temperature).map(|t| vec![t]);
    }
    let lines: Vec<String> = chunk.iter().map(|&i| prep[i].masked.clone()).collect();
    let before = context(done, chunk[0], opts.before);
    let last = chunk[chunk.len() - 1];
    let after: Vec<String> = items[last + 1..].iter().take(2).map(Item::plain_source).collect();
    let speakers: Vec<Option<String>> = chunk.iter().map(|&i| items[i].speaker.clone()).collect();
    let voices: Vec<Option<Voice>> = chunk.iter().map(|&i| items[i].voice).collect();
    let b = Batch { lines: &lines, before: &before, after: &after, speakers: &speakers, voices: &voices, temperature };
    match tr.translate(b) {
        // Un tropiezo de conexión no debe costar un episodio: se da una segunda oportunidad.
        Err(TranslateError::Unreachable(_)) => {
            std::thread::sleep(Duration::from_secs(2));
            tr.translate(b)
        }
        r => r,
    }
}

/// Pide un lote; si la respuesta no sirve, lo parte en dos hasta aislar la línea mala.
fn run_chunk(
    tr: &Translator,
    items: &[Item],
    prep: &[Prepared],
    done: &[Option<String>],
    chunk: &[usize],
    opts: Options,
    cancel: &AtomicBool,
) -> Result<Vec<Option<String>>> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }
    match ask(tr, items, prep, done, chunk, opts, None) {
        Ok(v) if chunk.len() == 1 || (aligned(&chunk.iter().map(|&i| prep[i].masked.as_str()).collect::<Vec<_>>(), &v, tr.source) && !repeats_last(prep, done, chunk[0], &v[0])) => {
            Ok(v.into_iter().map(Some).collect())
        }
        Ok(_) | Err(TranslateError::BadOutput(_)) if chunk.len() > 1 => {
            let (a, b) = chunk.split_at(chunk.len() / 2);
            let mut v = run_chunk(tr, items, prep, done, a, opts, cancel)?;
            v.extend(run_chunk(tr, items, prep, done, b, opts, cancel)?);
            Ok(v)
        }
        Ok(v) => Ok(v.into_iter().map(Some).collect()),
        Err(TranslateError::BadOutput(_)) => Ok(vec![None]),
        Err(e) => Err(e.into()),
    }
}

/// ¿El lote empieza repitiendo la última línea del anterior, que iba de contexto?
fn repeats_last(prep: &[Prepared], done: &[Option<String>], first: usize, out: &str) -> bool {
    let Some((before, last)) = first.checked_sub(1).and_then(|b| Some((b, done[b].as_ref()?))) else { return false };
    let src = |i: usize| words(&reading(&prep[i].masked));
    twins((&src(before), &words(&tags::visible(last))), (&src(first), &words(&tags::strip_sentinels(out))))
}

fn retry_rough(tr: &Translator, items: &[Item], prep: &[Prepared], i: usize, heat: f32) -> Result<Option<String>> {
    let heard: Vec<String> = prep[i.saturating_sub(3)..i].iter().map(|p| tags::strip_sentinels(&p.masked)).collect();
    let voice = voice_of(&items[i], &tr.glossary);
    match tr.translate_line(&prep[i].masked, &heard, voice.map(|v| (String::new(), Some(v))), true, Some(heat)) {
        Ok(t) => Ok(Some(t)),
        Err(TranslateError::BadOutput(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[allow(clippy::too_many_arguments)]
fn retry_one(
    tr: &Translator,
    items: &[Item],
    prep: &[Prepared],
    done: &[Option<String>],
    i: usize,
    opts: Options,
    alone: bool,
    cancel: &AtomicBool,
) -> Result<Option<String>> {
    // Al detener se conserva lo traducido del lote y solo se dejan de hacer reintentos.
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    // Sola: sin nada antes ni después.
    let r = if alone {
        ask(tr, &items[i..=i], &prep[i..=i], &[None], &[0], opts, Some(0.3))
    } else {
        ask(tr, items, prep, done, &[i], opts, Some(0.5))
    };
    match r {
        Ok(v) => Ok(v.into_iter().next()),
        Err(TranslateError::BadOutput(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// ¿Cada traducción cae en su línea? Si el modelo une dos frases, todo lo siguiente se
/// corre un puesto y los tiempos mienten. Lo delatan las preguntas y los nombres que
/// cambian de sitio, y las líneas que salen iguales al original de una vecina.
fn aligned(src: &[&str], out: &[String], from: Source) -> bool {
    let src: Vec<String> = src.iter().map(|s| reading(s)).collect();
    let out: Vec<String> = out.iter().map(|s| tags::strip_sentinels(s).replace('؟', "?")).collect();
    let (ws, wt): (Vec<_>, Vec<_>) = (src.iter().map(|s| words(s)).collect(), out.iter().map(|s| words(s)).collect());
    if drifted(&src, &out) {
        return false;
    }
    let (mut asked, mut named, mut leaked) = (0, 0, 0);
    for i in 0..src.len().min(out.len()) {
        if i > 0 && twins((&ws[i - 1], &wt[i - 1]), (&ws[i], &wt[i])) {
            return false;
        }
        // O la frase entera de otra línea más lejana del lote.
        if wt[i].len() >= 4 && (0..i).any(|k| wt[k] == wt[i] && twins((&ws[k], &wt[k]), (&ws[i], &wt[i]))) {
            return false;
        }
        // Un nombre que nadie dice en esta línea, sino en la de al lado.
        let near = [i.wrapping_sub(1), i + 1];
        leaked += near.iter().filter(|j| **j < src.len()).any(|&j| {
            anchors(&src[j]).iter().any(|w| !ws[i].contains(w) && wt[i].contains(w) && out[i].split(|c: char| !c.is_alphanumeric()).any(|o| o.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit()) && o.to_lowercase() == *w))
        }) as usize;
        if (tags::has_words(&src[i]) && out[i].trim().is_empty()) || copied(&ws, i, &wt[i]) || inflated(&src[i], &out[i], from) {
            return false;
        }
        asked += (src[i].contains('?') != out[i].contains('?')) as usize;
        let moved = |w: &String| {
            !wt[i].contains(w)
                && [i.wrapping_sub(1), i + 1].iter().any(|&j| j < out.len() && wt[j].contains(w) && !ws[j].contains(w))
        };
        named += anchors(&src[i]).iter().any(moved) as usize;
    }
    asked < if src.len() > 10 { 3 } else { 2 } && named < 2 && leaked < 2
}

/// Dos líneas seguidas con casi la misma traducción y originales distintos: una de las dos
/// lleva la de la otra, y lo más seguro es que las de antes también estén corridas.
fn twins((src_a, out_a): (&[String], &[String]), (src_b, out_b): (&[String], &[String])) -> bool {
    let alike = |a: &[String], b: &[String]| {
        let both = a.iter().filter(|w| b.contains(w)).count() as f32;
        both / ((a.len() + b.len()) as f32 - both).max(1.0)
    };
    // Lo que se queda como estaba (la letra en japonés, los nombres) no es una traducción.
    src_a != out_a
        && src_b != out_b
        && out_a.len().min(out_b.len()) >= 2
        && (out_a == out_b || (out_a.len().min(out_b.len()) >= 3 && alike(out_a, out_b) >= 0.6))
        && alike(src_a, src_b) < 0.34
}

/// Una frase larga tiene una traducción larga. Si en cinco líneas seguidas las longitudes
/// encajan bastante mejor con la línea de antes o la de después, es que se han corrido.
/// Umbral medido con ocho episodios de Kai: encontró los desfases sin nombres ni preguntas.
fn drifted(src: &[String], out: &[String]) -> bool {
    const RUN: usize = 5;
    const MUCH: f32 = 3.3;
    let n = src.len().min(out.len());
    let len = |s: &String| s.chars().count() as f32;
    let (a, b): (Vec<f32>, Vec<f32>) = (src.iter().map(len).collect(), out.iter().map(len).collect());
    let rate = (b.iter().sum::<f32>() / a.iter().sum::<f32>().max(1.0)).clamp(0.6, 1.6);
    let miss = |s: usize, t: usize| ((b[t] - rate * a[s]).abs() / (a[s] + 6.0).sqrt()).min(4.0);
    (0..n.saturating_sub(RUN)).any(|k| {
        let sum = |r: std::ops::Range<usize>, f: &dyn Fn(usize) -> f32| r.map(f).sum::<f32>();
        let late = sum(k + 1..k + RUN, &|i| miss(i, i) - miss(i - 1, i));
        let early = sum(k..k + RUN - 1, &|i| miss(i, i) - miss(i + 1, i));
        late.max(early) > MUCH
    })
}

/// "Really!?" no puede dar una frase entera: esa traducción es de otra línea.
fn inflated(src: &str, out: &str, from: Source) -> bool {
    if from.is_dense() {
        // Medido con episodios: lo correcto no pasa de 5 letras por carácter japonés. Más, y es
        // que ha vuelto a traducir las frases anteriores.
        let (times, extra) = if from == Source::Chinese { (7, 25) } else { (5, 20) };
        return out.chars().count() > src.chars().count() * times + extra;
    }
    words(out).len() > words(src).len() * 3 + 3
}

/// Palabras que deberían llegar intactas al español: nombres propios y números.
fn anchors(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().all(|c| c.is_ascii_digit()) || (w.starts_with(char::is_uppercase) && w.chars().count() > 2))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// ¿La salida de la línea `i` es el original de otra cercana?
fn copied(src: &[Vec<String>], i: usize, out: &[String]) -> bool {
    out.len() >= 2
        && src[i] != out
        && (i.saturating_sub(3)..(i + 4).min(src.len())).any(|j| j != i && src[j] == out)
}

fn echoes(prep: &[Prepared], i: usize, raw: &str) -> bool {
    let from = i.saturating_sub(3);
    let near: Vec<Vec<String>> =
        prep[from..(i + 4).min(prep.len())].iter().map(|p| words(&tags::strip_sentinels(&p.masked))).collect();
    copied(&near, i - from, &words(&tags::strip_sentinels(raw)))
}

/// Lo que no se traduce aunque esté entre subtítulos en inglés: la letra en japonés de una
/// canción y los títulos que aparecen sílaba a sílaba ("Hi", "gu", "ra", "shi").
fn stays(items: &[Item], i: usize) -> bool {
    let text = |k: usize| items[k].plain_source();
    let s = text(i);
    if is_romaji(&s) {
        return true;
    }
    let bare = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphabetic() && c.is_ascii());
    let bit = |k: usize| {
        let s = text(k);
        bare(&s) && s.len() <= 4
    };
    if bit(i) {
        let before = (0..i).rev().take_while(|k| bit(*k)).count();
        let after = (i + 1..items.len()).take_while(|k| bit(*k)).count();
        // Cuatro seguidas y sin un punto: nadie habla así.
        if before + after >= 3 {
            return true;
        }
    }
    // Un verso corto ("sakanaide") solo se reconoce por los de al lado.
    let near = (i.saturating_sub(4)..(i + 5).min(items.len())).any(|k| k != i && is_romaji(&text(k)));
    near && s.split(' ').all(|w| bare(w) && w.len() >= 6 && romaji_word(w))
}

fn romaji_word(w: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^(?:(?:kk|ss|tt|pp|gg|dd|ssh|tch|cch|tts|kky|ppy|sh|ch|ts|[kgnhbpmrj]y|[kgsztdnhbpmyrwjf])?[aiueo]|n)+$").unwrap()
    });
    w.starts_with(char::is_lowercase) && re.is_match(w)
}

/// Japonés escrito con letras latinas ("anata wa naraku no hana"): todas las palabras se
/// parten en sílabas japonesas y alguna, en minúscula, es larga o una partícula. Ante la duda
/// dice que no, y la línea se traduce como las demás.
pub fn is_romaji(s: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^(?:(?:kk|ss|tt|pp|gg|dd|ssh|tch|cch|tts|kky|ppy|sh|ch|ts|[kgnhbpmrj]y|[kgsztdnhbpmyrwjf])?[aiueo]|n)+$").unwrap()
    });
    // Palabras inglesas que también se dejan partir así.
    const EN: [&str; 41] = [
        "a", "i", "an", "are", "be", "bite", "come", "do", "done", "gone", "go", "he", "here", "home", "in", "into",
        "made", "make", "me", "mine", "more", "name", "one", "on", "same", "she", "so", "some", "sure", "take", "time",
        "use", "we", "you", "wine", "zone", "tone", "nine", "gave", "none", "reason",
    ];
    let vowels = |w: &str| w.chars().filter(|c| "aiueo".contains(*c)).count();
    let raw: Vec<&str> = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    raw.len() >= 3
        && raw.iter().any(|w| vowels(&w.to_lowercase()) >= 2)
        && raw.iter().any(|w| (w.starts_with(char::is_lowercase) && vowels(w) >= 3) || ["no", "ni", "wa", "ga", "wo"].contains(w))
        && raw.iter().map(|w| w.to_lowercase()).all(|w| re.is_match(&w) && !EN.contains(&w.as_str()))
}

fn sentence_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[^.!?…]*[.!?…]+|[^.!?…]+$").unwrap())
}

fn sentences(s: &str) -> usize {
    sentence_re().find_iter(s).filter(|m| m.as_str().chars().any(char::is_alphabetic)).count()
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// "Esta enfermedad se llama": lo que iba entre comillas se ha perdido.
fn lost_quote(src: &str, tgt: &str) -> bool {
    src.contains('"') && !tgt.contains(['"', '«', '“', '\'']) && words(tgt).len() * 5 <= words(src).len() * 4
}

fn check(src: &str, tgt: &str, j: Judge) -> Option<Issue> {
    let g = j.glossary;
    if !tgt.contains(char::is_alphanumeric) && src.contains(char::is_alphanumeric) {
        return Some(Issue::Failed);
    }
    if lost_quote(src, tgt) {
        return Some(Issue::Omission);
    }
    let english = j.source == Source::English;
    if tgt.chars().any(|c| j.lang.is_foreign(c) && !(english && src.contains(c))) {
        return Some(Issue::Foreign);
    }
    let (ws, wt) = (words(src), words(tgt));
    const EN: [&str; 24] = [
        "the", "you", "and", "what", "with", "this", "that", "have", "are", "is", "was", "it's", "don't",
        "of", "to", "for", "i'm", "your", "my", "we", "they", "she", "not", "will",
    ];
    // Palabras sueltas que delatan una línea corta sin traducir ("Yes.", "No way...").
    const SHORT: [&str; 43] = [
        "yes", "yeah", "hello", "hi", "way", "why", "who", "where", "when", "how", "come", "please", "thanks", "thank",
        "sorry", "right", "well", "wait", "stop", "good", "really", "but", "see", "here", "there", "over", "next",
        "time", "music", "vocals", "production", "producer", "producers", "animation", "planning", "editing",
        "supervisor", "supervision", "design", "theme", "help", "it", "i",
    ];
    // Palabras inglesas que también existen en el idioma de destino.
    let shared: &[&str] = match j.lang.base() {
        "pt" => &["time", "come", "design"],
        "fr" => &["production", "animation", "supervision", "design", "but"],
        "it" => &["i", "come", "design"],
        "de" => &["was", "will", "not", "hi", "animation", "design", "supervision", "over"],
        _ => &[],
    };
    // Al inglés, una palabra inglesa no delata nada.
    let odd = |w: &str| !j.lang.is_english() && !shared.contains(&w) && (EN.contains(&w) || SHORT.contains(&w));
    let left = wt.iter().filter(|w| *w != "i" && odd(w)).count();
    // Una lista de nombres (los créditos) sale igual, y está bien.
    let names = src.split_whitespace().all(|w| !w.starts_with(char::is_lowercase));
    let common = ws.iter().any(|w| odd(w));
    // "Oh no, oh no!" se dice igual.
    if ws.iter().all(|w| ["oh", "no", "ah", "eh", "uh", "ha", "ja", "hm", "hmm", "mm", "mii", "nipah", "au", "hau"].contains(&w.as_str())) && ws == wt {
        return None;
    }
    if (ws == wt && !ws.is_empty() && (common || (ws.len() >= 3 && !names))) || (left >= 2 && left * 6 >= wt.len()) {
        return Some(Issue::Untranslated);
    }
    let (ls, lt) = (src.chars().count() as f32, tgt.chars().count() as f32);
    let (short, tiny) = if j.source.is_dense() { (1.1, 0.7) } else if j.lang.rtl { (0.55, 0.3) } else { (0.8, 0.4) };
    if (sentences(tgt) < sentences(src) && lt < ls * short) || (ls > 25.0 && lt < ls * tiny) {
        return Some(Issue::Omission);
    }
    if inflated(src, tgt, j.source) {
        return Some(Issue::Addition);
    }
    // En árabe los nombres suelen escribirse con sus letras: no se pueden comparar.
    let lost = !j.lang.rtl && g.characters.iter().any(|c| {
        // Cualquiera de sus nombres vale: "Rika-chan" puede quedar como "Rika".
        let names: Vec<Vec<String>> =
            std::iter::once(&c.name).chain(&c.aliases).map(|n| words(n)).collect();
        let has = |w: &[String]| names.iter().any(|n| !n.is_empty() && w.windows(n.len()).any(|x| x == n));
        let any_part = names.iter().flatten().any(|n| wt.contains(n));
        let heard = j.source != Source::English && c.ja.as_deref().is_some_and(|n| !n.is_empty() && src.contains(n));
        (has(&ws) || heard) && !any_part
    });
    lost.then_some(Issue::Name)
}

fn honorific_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(\p{Lu}[\w']*)-(chan|kun|san|sama|sensei|senpai|dono)\b").unwrap())
}

/// Si el modelo deforma un apodo ("Kei-chan" -> "Ke-chan"), devuelve el original.
fn fix_honorifics(src: &str, tgt: &str) -> String {
    let names = |s: &str| -> Vec<String> {
        let mut v: Vec<String> = honorific_re().find_iter(s).map(|m| m.as_str().to_string()).collect();
        v.sort();
        v.dedup();
        v
    };
    let (a, b) = (names(src), names(tgt));
    let missing: Vec<&String> = a.iter().filter(|n| !b.contains(n)).collect();
    let invented: Vec<&String> = b.iter().filter(|n| !a.contains(n)).collect();
    match (missing.as_slice(), invented.as_slice()) {
        ([m], [i]) if m.split('-').nth(1) == i.split('-').nth(1) => tgt.replace(i.as_str(), m),
        _ => tgt.to_string(),
    }
}

/// Dónde está la sílaba repetida de un tartamudeo ("E-Estos"): la primera letra y su guion.
fn stutter(s: &str) -> Option<std::ops::Range<usize>> {
    let c: Vec<(usize, char)> = s.char_indices().collect();
    (0..c.len().saturating_sub(3)).find_map(|i| {
        let same = c[i].1.to_lowercase().eq(c[i + 2].1.to_lowercase());
        let edge = i == 0 || !(c[i - 1].1.is_alphanumeric() || c[i - 1].1 == '-');
        (edge && same && c[i].1.is_alphabetic() && c[i + 1].1 == '-' && c[i + 3].1.is_alphabetic()).then(|| c[i].0..c[i + 2].0)
    })
}

fn stutters(s: &str) -> bool {
    stutter(s).is_some()
}

/// Iguala el arranque y el cierre con los del original: puntos suspensivos que el modelo
/// contagia de una línea a otra, un punto de más en un cartel, "¡Peligro!!".
fn same_ending(src: &str, tgt: &str) -> String {
    let mut t = tgt.trim().to_string();
    if !stutters(src) {
        while let Some(at) = stutter(&t) {
            t.replace_range(at, "");
        }
    }
    for (twice, once) in [("!!", "!"), ("??", "?"), ("¡¡", "¡"), ("¿¿", "¿"), ("....", "...")] {
        while t.contains(twice) {
            t = t.replace(twice, once);
        }
    }
    if !src.contains('?') && !t.contains('?') {
        t = t.replace('¿', "");
    }
    // Con un tag en la punta no se sabe qué hay al borde del texto.
    if t.starts_with('⟦') || t.ends_with('⟧') || !t.contains(char::is_alphanumeric) {
        return t;
    }
    let src = src.trim();
    let opens = |s: &str| {
        let s = s.trim_start_matches(['¿', '¡', '«', '"', '\'', '-', ' ']);
        s.starts_with("...") || s.starts_with('…')
    };
    if opens(src) && !opens(&t) {
        t.insert_str(0, "...");
    } else if !opens(src) && (t.starts_with("...") || t.starts_with('…')) {
        let mut c = t.trim_start_matches(['.', '…', ' ']).chars();
        let upper = src.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_uppercase);
        t = c.next().map(|f| if upper { f.to_uppercase().collect() } else { f.to_string() }).unwrap_or_default() + c.as_str();
    }
    let trails = |s: &str| s.ends_with("...") || s.ends_with('…');
    if trails(src) && !trails(&t) && t.ends_with(|c: char| c.is_alphanumeric() || ".,".contains(c)) {
        t = t.trim_end_matches(['.', ',']).to_string() + "...";
    } else if !trails(src) && trails(&t) {
        t.truncate(t.trim_end_matches(['.', '…', ' ']).len());
        t.extend(src.chars().last().filter(|c| ".,".contains(*c)));
    }
    // Una pregunta sigue siendo pregunta; el signo de apertura se pone después.
    if src.ends_with('?') && sentences(src) == 1 && !t.contains('?') && !t.contains('!') {
        t = t.trim_end_matches(['.', '…']).to_string() + "?";
    }
    if src.ends_with(char::is_alphanumeric) && t.ends_with('.') && !trails(&t) {
        t.pop();
    }
    // Mayúscula inicial si el original la lleva.
    if src.starts_with(char::is_uppercase) {
        if let Some((at, c)) = t.char_indices().find(|(_, c)| c.is_alphabetic()).filter(|(_, c)| c.is_lowercase()) {
            t.replace_range(at..at + c.len_utf8(), &c.to_uppercase().to_string());
        }
    }
    t
}

/// Quita las exclamaciones que el modelo añade por su cuenta: "Hello." -> "Hola.".
fn calm_marks(src: &str, tgt: &str) -> String {
    if src.contains('!') || !tgt.contains(['!', '¡']) {
        return tgt.to_string();
    }
    let t = tgt.replace('¡', "").replace("!?", "?").replace("?!", "?");
    // "¡Ahí estás!" cierra con lo que cerraba el original.
    let end = if src.trim_end().ends_with(|c: char| c.is_alphanumeric()) { "" } else { "." };
    let t = match t.trim_end().strip_suffix('!') {
        Some(x) => format!("{x}{end}"),
        None => t,
    };
    t.replace('!', ".")
}

/// Completa los signos de apertura que falten: "Lo siento!" -> "¡Lo siento!".
fn open_marks(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for m in sentence_re().find_iter(s) {
        let part = m.as_str();
        let ends = |c| part.trim_end_matches(|x: char| !"!?.…".contains(x)).ends_with(c) || part.contains(c);
        let mut marks = String::new();
        // El signo pudo abrirse en la frase anterior: "¡No... no puede ser!".
        let opened = |o: char, c: char| {
            let t = format!("{out}{part}");
            t.matches(o).count() >= t.matches(c).count().min(1) && t.rfind(o).is_some_and(|p| !t[p..].trim_end_matches(['!', '?']).contains(c))
        };
        if ends('?') && !opened('¿', '?') {
            marks.push('¿');
        }
        if ends('!') && !opened('¡', '!') {
            marks.push('¡');
        }
        if marks.is_empty() {
            out.push_str(part);
            continue;
        }
        // Va delante de la primera letra, después de guiones, comillas o centinelas.
        let mut at = 0;
        let mut inside = false;
        for (p, c) in part.char_indices() {
            inside = (inside || c == '\u{27e6}') && c != '\u{27e7}';
            if !inside && (c.is_alphanumeric() || "¿¡".contains(c)) {
                at = p;
                break;
            }
        }
        out.push_str(&part[..at]);
        out.push_str(&marks);
        out.push_str(&part[at..]);
    }
    out
}

/// Pone una línea ya traducida en el género de quien habla, sin volver a pedirla al modelo.
pub fn set_voice(it: &mut Item, lang: &Lang, v: Voice) {
    it.voice = Some(v);
    let source = it.plain_source();
    if let Some(t) = &mut it.target {
        // Los saltos que solo reparten la frase estorban: "muy\\Ncansado" es una sola idea.
        *t = if t.contains("\\N-") || t.contains("\\N–") {
            t.split("\\N").map(|p| agree(lang, v, &source, p)).collect::<Vec<_>>().join("\\N")
        } else if t.contains("\\N") {
            rewrap(&agree(lang, v, &source, &t.replace("\\N", " ")))
        } else {
            agree(lang, v, &source, t)
        };
    }
    if it.issue == Some(Issue::Gender) {
        it.issue = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::LANGS;

    fn item(source: &str, voice: Option<Voice>) -> Item {
        let d = crate::Document::parse("a.srt", &format!("1\n00:00:01,000 --> 00:00:02,000\n{source}\n"));
        Item { voice, ..d.items(&d.default_scope()).remove(0) }
    }

    #[test]
    fn pule_segun_idioma_y_voz() {
        let g = Glossary::default();
        let f = |src: &str, out: &str, l: &str, from: Source, v: Option<Voice>| {
            let it = item(src, v);
            finish(&it, &prepare(&it, Format::Srt), out, Judge { glossary: &g, lang: Lang::get(l), source: from })
        };
        let ok = |t: &str| Done { target: Some(t.into()), issue: None };
        let (en, ja, she, he) = (Source::English, Source::Japanese, Some(Voice::Female), Some(Voice::Male));
        assert_eq!(f("I'm tired!", "[mujer] Estoy cansado!", "es-419", en, she), ok("¡Estoy cansada!"));
        assert_eq!(f("I'm tired!", "¡Je suis fatiguée !", "fr", en, he), ok("Je suis fatigué !"));
        assert_eq!(f("Are you okay?", "هل أنت بخير؟", "ar", en, None), ok("هل أنت بخير؟"));
        assert_eq!(f("もう疲れちゃったよ、圭一くん。", "Ya estoy cansado, Keiichi-kun.", "es-419", ja, she), ok("Ya estoy cansada, Keiichi-kun."));
        assert_eq!(f("怖かった？", "¿Tenías miedo?", "es-419", ja, None), ok("¿Tenías miedo?"));
        assert_eq!(f("I'm tired.", "Estoy cansado.", "es-419", en, None).issue, Some(Issue::Gender));
        assert_eq!(f("I'm tired.", "Ich bin müde.", "de", en, None), ok("Ich bin müde."));
        // Al inglés: sus palabras no son restos sin traducir, y nadie pregunta quién habla.
        assert_eq!(f("もう疲れちゃったよ、圭一くん。", "I'm so tired already, Keiichi-kun.", "en", ja, None), ok("I'm so tired already, Keiichi-kun."));
        assert_eq!(f("うん。", "Yes.", "en", ja, she), ok("Yes."));
        assert_eq!(f("これは何？", "¿What is this?", "en", ja, he), ok("What is this?"));
        assert_eq!(f("雛見沢です。", "This is 雛見沢.", "en", ja, None).issue, Some(Issue::Foreign));
        assert_eq!(f("No quiero volver a verte nunca.", "No quiero volver a verte nunca.", "en", Source::Other, None).issue, Some(Issue::Untranslated));
        // Una frase corta que arrastra las anteriores.
        let long = "Aunque lo entiendo, de verdad me gustaría poder hacer algo para cambiar las cosas. Pero, como su cuerpo es perfecto para esa investigación, no queda más remedio que aceptarlo. La vida es injusta.";
        assert_eq!(f("それでも我慢してちゃんと毎日頑張ってるのは偉いのです。", long, "es-419", ja, None).issue, Some(Issue::Addition));
        // Kanji sueltos en la traducción: mal aunque el original los tenga.
        assert_eq!(f("雛見沢です。", "Es 雛見沢.", "es-419", ja, None).issue, Some(Issue::Foreign));
        assert_eq!(f("Hinamizawa", "Hinamizawa.", "de", en, None), ok("Hinamizawa"));
        // Español de América, y lo que vuelve sin traducir.
        assert_eq!(f("You two are so cute!", "¡Sois tan adorables!", "es-419", en, she), ok("¡Son tan adorables!"));
        assert_eq!(f("You two are so cute!", "¡Sois tan adorables!", "es-ES", en, she), ok("¡Sois tan adorables!"));
        assert_eq!(f("[Saturday, June 11th]", "[mujer] [sábado, 11 de junio]", "es-419", en, she), ok("[sábado, 11 de junio]"));
        assert_eq!(f("Hi", "Hi", "es-419", en, None), ok("Hola"));
        assert_eq!(f("Y-Yes.", "Y-Yes.", "es-419", en, None), ok("S-Sí."));
        assert_eq!(f("Oh no, oh no!", "¡Oh no, oh no!", "es-419", en, None), ok("¡Oh no, oh no!"));
    }

    #[test]
    fn quita_lo_que_anade_el_modelo() {
        for (src, bad, good) in [
            ("It's nothing!", "¡[Mujer] No es nada!", "¡No es nada!"),
            ("...it's a bit hard...", "...[mujer] ...es un poco difícil...", "...es un poco difícil..."),
            ("What's up?", "⟦0⟧[Rika, mujer] ¿Qué pasa?", "⟦0⟧¿Qué pasa?"),
            ("...that you?", "<i>...Rika: ...¿que tú?</i>", "<i>...¿que tú?</i>"),
            ("I'm not...", "Rika: Yo...", "Yo..."),
            ("...that you have been?", "...Rika: ...¿que tú?", "...¿que tú?"),
            ("Note: closed.", "Nota: cerrado.", "Nota: cerrado."),
            ("[Man] Hi.", "[Hombre] Hola.", "Hola."),
            ("Ready...", "Listo....", "Listo..."),
            ("...ending up stained.", "\"...terminando manchado.", "...terminando manchado."),
            ("H-H-H-H-Hot!", "¡H-H-H-¡Qué calor!", "¡Q-Q-Q-Qué calor!"),
            ("M-Me?", "M-¿Yo?", "¿Y-Yo?"),
            ("N-Nice to meet you.", "N-Mucho gusto.", "M-Mucho gusto."),
            ("T-That's...", "T-Sí...", "S-Sí..."),
            ("...she passed away.", "…Ella falleció.", "...ella falleció."),
            ("...Satoko will win!", "...¡Satoko ganará!", "...¡Satoko ganará!"),
            ("...I can do it!", "...¡Puedo hacerlo!", "...¡puedo hacerlo!"),
            ("...the SDF.", "...SDF.", "...SDF."),
            ("...Granny's here.", "...Aquí está la abuela.", "...Aquí está la abuela."),
            ("Just call me \"K.\"", "Llámame «K».", "Llámame \"K\"."),
            ("\"Fluctuation.\"", "“Fluctuación”.", "\"Fluctuación\"."),
            ("<b>Trap</b>WEBVTT", "<b>Trampa</b>WEBVTT", "<b>Trampa</b>"),
            ("The \"Shi\"...", "El \"Shi\"...", "El \"Shi\"..."),
        ] {
            assert_eq!(tidy(src, bad), good, "{bad}");
        }
    }

    #[test]
    fn nota_si_se_pierde_lo_que_iba_entre_comillas() {
        for (s, t) in [("This disease is called \"Hinamizawa Syndrome.\"", "Esta enfermedad se llama"), ("Just call me \"K.\"", "Solo llámame"), ("Erasing their stigma of \"traitors\"...", "Eliminando su estigma de...")] {
            assert!(lost_quote(s, t), "{t}");
        }
        for (s, t) in [("\"Powerless.\"", "Sin poder."), ("\"Rules of the Labyrinth.\"", "Las reglas del Laberinto."), ("Just call me \"K.\"", "Llámame \"K\"."), ("Come here.", "Ven.")] {
            assert!(!lost_quote(s, t), "{t}");
        }
    }

    #[test]
    fn deja_los_titulos_por_silabas_y_los_versos_cortos() {
        let v: Vec<Item> = ["Hello.", "Hi", "gu", "ra", "shi", "no", "Na", "ku", "Koro", "ni", "Yes.", "No", "Okay.", "sonna basho de sakanaide", "Don't bloom there.", "sakanaide", "karametorarete ikanaide", "Producers", "Animation Producer"]
            .iter()
            .map(|s| item(s, None))
            .collect();
        let kept: Vec<usize> = (0..v.len()).filter(|i| stays(&v, *i)).collect();
        assert_eq!(kept, [1, 2, 3, 4, 5, 6, 7, 8, 9, 13, 15, 16]);
    }

    #[test]
    fn el_ingles_escuchado_ya_es_ingles() {
        // Sin Ollama: si lo llamara, esto fallaría.
        let tr = Translator::new("http://127.0.0.1:1", "x", Glossary::default()).to(Lang::get("en"), Source::English);
        let (items, mut out) = (vec![item("I told you so.", None), item("Run!", None)], Vec::new());
        translate_items(&tr, Format::Srt, &items, Options::default(), &AtomicBool::new(false), &mut |i, d| out.push((i, d.target.unwrap(), d.issue))).unwrap();
        assert_eq!(out, [(0, "I told you so.".to_string(), None), (1, "Run!".to_string(), None)]);
    }

    #[test]
    fn los_lotes_caben() {
        let n = |v: &[usize], s| batch_size(v.iter().copied(), 20, s);
        assert_eq!(n(&[30; 50], Source::English), 20);
        assert_eq!(n(&[100; 50], Source::English), 11);
        assert_eq!(n(&[40; 50], Source::Japanese), 1);
        assert_eq!(n(&[5000, 10], Source::English), 1);
    }

    #[test]
    fn elegir_la_voz_corrige_al_momento() {
        let mut it = item("I'm so tired of all of this, you know, I can't go on.", None);
        it.target = Some("Estoy muy\\Ncansado de todo esto, ¿sabes?, no puedo seguir.".into());
        it.issue = Some(Issue::Gender);
        set_voice(&mut it, &LANGS[0], Voice::Female);
        assert_eq!(it.target.unwrap().replace("\\N", " "), "Estoy muy cansada de todo esto, ¿sabes?, no puedo seguir.");
        assert_eq!((it.issue, it.voice), (None, Some(Voice::Female)));
    }

    #[test]
    fn signos_de_apertura() {
        for (a, b) in [
            ("Lo siento, lo siento!", "¡Lo siento, lo siento!"),
            ("¡Lo siento! Qué haces?", "¡Lo siento! ¿Qué haces?"),
            ("Mion, ¡vienes tarde!", "Mion, ¡vienes tarde!"),
            ("¡¿Por qué yo?!", "¡¿Por qué yo?!"),
            ("Por qué yo?!", "¿¡Por qué yo?!"),
            ("¡No... no puede ser!", "¡No... no puede ser!"),
            ("- Hola!⟦0⟧- Qué?", "- ¡Hola!⟦0⟧- ¿Qué?"),
            ("Hola. Todo bien.", "Hola. Todo bien."),
            ("¿Sí? ¿No?", "¿Sí? ¿No?"),
            ("...", "..."),
        ] {
            assert_eq!(open_marks(a), b);
        }
    }

    #[test]
    fn el_final_se_parece_al_original() {
        assert_eq!(same_ending("Hinamizawa", "Hinamizawa."), "Hinamizawa");
        assert_eq!(same_ending("It ends.", "Se acaba."), "Se acaba.");
        assert_eq!(same_ending("I thought", "Pensé..."), "Pensé");
        assert_eq!(same_ending("Failure?", "Fracaso"), "Fracaso?");
        assert_eq!(same_ending("Maybe it is...", "¿Quizás lo sea..."), "Quizás lo sea...");
        assert_eq!(same_ending("Really? Yes?", "Sí."), "Sí.");
        assert_eq!(same_ending("Danger!!", "¡Peligro!!"), "¡Peligro!");
        assert_eq!(same_ending("Hence, it was over.", "...por lo que acabó..."), "Por lo que acabó.");
        assert_eq!(same_ending("...that is a sign.", "que es un signo."), "...que es un signo.");
        assert_eq!(same_ending("...Ooishi-san?", "¿...Ooishi-san?"), "¿...Ooishi-san?");
        assert_eq!(same_ending("You know...", "Sabes."), "Sabes...");
        assert_eq!(same_ending("What?", "¿Qué?"), "¿Qué?");
        assert_eq!(same_ending("Pretending won't work.", "¿éxito? no."), "¿Éxito? no.");
        assert_eq!(same_ending("⟦0⟧Hi.", "⟦0⟧...Hola."), "⟦0⟧...Hola.");
        assert_eq!(same_ending("Well", "..."), "...");
        assert_eq!(same_ending("Hello...", "Hola...."), "Hola...");
        assert_eq!(same_ending("Those are the remains.", "E-Estos son los restos."), "Estos son los restos.");
        assert_eq!(same_ending("Yes?", "¿S-Sí?"), "¿Sí?");
        assert_eq!(same_ending("Y-Yes!", "¡S-Sí!"), "¡S-Sí!");
        assert_eq!(same_ending("A tic-tac.", "Un tic-tac."), "Un tic-tac.");
    }

    #[test]
    fn exclamaciones_inventadas() {
        assert_eq!(calm_marks("Hello.", "¡Hola!"), "Hola.");
        assert_eq!(calm_marks("Hello", "¡Hola!"), "Hola");
        assert_eq!(calm_marks("Hi. You okay?", "¡Hola! ¿Estás bien?"), "Hola. ¿Estás bien?");
        assert_eq!(calm_marks("Hello!", "¡Hola!"), "¡Hola!");
    }

    #[test]
    fn honorificos_deformados() {
        assert_eq!(fix_honorifics("Life isn't fair, Kei-chan.", "La vida no es justa, Ke-chan."), "La vida no es justa, Kei-chan.");
        assert_eq!(fix_honorifics("Hi, Rika-chan.", "Hola, Rika."), "Hola, Rika.");
    }

    #[test]
    fn detecta_problemas() {
        let g = Glossary::from_json(r#"{"characters":[{"name":"Rika Furude","aliases":["Rika"]}]}"#).unwrap();
        let c = |a: &str, b: &str| check(a, b, Judge { glossary: &g, lang: &LANGS[0], source: Source::English });
        assert_eq!(c("Sorry, sorry! I got distracted.", "¡Lo siento, lo siento!"), Some(Issue::Omission));
        assert_eq!(c("Sorry, sorry! I got distracted.", "¡Perdón, perdón! Me distraje."), None);
        assert_eq!(c("I am here now", "I am here now"), Some(Issue::Untranslated));
        assert_eq!(c("Keiichi", "Keiichi"), None);
        assert_eq!(c("Yes.", "Yes."), Some(Issue::Untranslated));
        assert_eq!(c("No way...", "No way..."), Some(Issue::Untranslated));
        assert_eq!(c("No...", "No..."), None);
        assert_eq!(c("Next time, the Awakening Chapter.", "Next time, el Capítulo del Despertar."), Some(Issue::Untranslated));
        assert_eq!(c("Really!?", "¿Quizás debería moverse algo de pelo de abajo?"), Some(Issue::Addition));
        assert_eq!(c("Good morning", "Buenos días 早上好"), Some(Issue::Foreign));
        assert_eq!(c("Where is Rika?", "¿Dónde está ella?"), Some(Issue::Name));
        assert_eq!(c("Where is Rika-chan?", "¿Dónde está Rika?"), None);
        assert_eq!(c("They called \"Rika\"", "La llamaban 'Rika'"), None);
        assert_eq!(c("Hello", " "), Some(Issue::Failed));
        assert_eq!(c("Planning", "["), Some(Issue::Failed));
        assert_eq!(c("Director", "Director"), None);
    }

    #[test]
    fn detecta_desfase() {
        let ok = |s: &[&str], t: &[&str]| aligned(s, &t.iter().map(|x| x.to_string()).collect::<Vec<_>>(), Source::English);
        let s = ["Who?", "Me.", "Why?", "No.", "Where?", "There."];
        assert!(ok(&s, &["¿Quién?", "Yo.", "¿Por qué?", "No.", "¿Dónde?", "Ahí."]));
        assert!(!ok(&s, &["¿Quién? Yo.", "¿Por qué?", "No.", "¿Dónde?", "Ahí.", "Ahí."]));
        assert!(!ok(&s, &["¿Quién?", "", "¿Por qué?", "No.", "¿Dónde?", "Ahí."]));
        // Sin preguntas: pasó de verdad en el opening de Kai.
        let s = ["Break free.", "Opening Theme \"Karaku no Hana\"", "Vocals", "Eiko Shimamiya"];
        assert!(!ok(&s, &["rompe el encanto", "Break free.", "Opening Theme «Karaku no Hana»", "Vocals"]));
        assert!(ok(&s, &["Libérate.", "Tema de apertura «Karaku no Hana»", "Voz", "Eiko Shimamiya"]));
        // Una palabra que recibe la frase de otra línea.
        let s = ["He should move some hair.", "Really!?", "I lied."];
        assert!(!ok(&s, &["Debería moverse el pelo.", "¿Quizás debería moverse algo de pelo de abajo?", "¿De verdad?"]));
        // Los nombres delatan un corrimiento aunque todo esté traducido.
        let s = ["I saw Satoko today.", "Keiichi was late.", "Nice weather."];
        assert!(!ok(&s, &["Hoy la vi.", "Satoko.", "Keiichi llegó tarde."]));
        assert!(ok(&s, &["Hoy vi a Satoko.", "Keiichi llegó tarde.", "Buen tiempo."]));
        // Dos vecinas con la misma traducción.
        let s = ["See you tomorrow!", "Let's go home too!", "Guess so."];
        assert!(!ok(&s, &["¡Hasta mañana!", "¡Hasta mañana!", "Supongo."]));
        assert!(ok(&s, &["¡Hasta mañana!", "¡Vamos a casa también!", "Supongo."]));
        assert!(ok(&["Come on!", "Come on, hurry!"], &["¡Vamos!", "¡Vamos, rápido!"]));
        assert!(ok(&["Forever...", "And ever..."], &["Para siempre...", "Y siempre..."]));
        // La de otra línea que está lejos.
        let s = ["The enemy is near.", "Fire!", "Go now.", "Good things come to those who wait."];
        assert!(!ok(&s, &["Las cosas buenas llegan a quienes esperan.", "¡Fuego!", "Vete ya.", "Las cosas buenas llegan a quienes esperan."]));
        assert!(ok(&["Don't you ever give up!", "Yes.", "Don't you ever give up!"], &["¡No te rindas nunca jamás!", "Sí.", "¡No te rindas nunca jamás!"]));
        // Un nombre que se cuela en las líneas de al lado.
        let s = ["I'm not bothered by it at all.", "Satoko...", "Come on.", "Start cheering, you two."];
        assert!(!ok(&s, &["Satoko... No, no estoy preocupada.", "Satoko...", "Satoko-chan.", "Vamos, ánimo."]));
        // Sin nombres ni preguntas: solo se nota en lo que mide cada línea.
        let s = ["It is recalling.", "The whole village is using all the memories it has...", "...to get away.", "By picking the best possible course of action every single time...", "...they win.", "It could be now...", "...that I will finally be able to escape from this terrible fate."];
        assert!(ok(&s, &["Está recordando.", "Todo el pueblo usa todos los recuerdos que tiene...", "...para escapar.", "Al elegir cada vez la mejor opción de todas las posibles...", "...ganan.", "Podría ser ahora...", "...cuando por fin logre escapar de este terrible destino."]));
        assert!(!ok(&s, &["Todo el pueblo usa todos los recuerdos que tiene...", "...para escapar.", "Al elegir cada vez la mejor opción de todas las posibles...", "...ganan.", "Podría ser ahora...", "...cuando por fin logre escapar de este terrible destino.", "Eso espero."]));
    }

    #[test]
    fn reconoce_el_romaji() {
        for s in ["anata wa naraku no hana ja nai", "saa, wasuremashou sono mirai ga", "sore ga tabun aizu", "sonna basho de sakanaide", "Higurashi no Naku Koro ni Kai"] {
            assert!(is_romaji(s), "{s}");
        }
        for s in ["You are not a flower in hell.", "Go to Hinamizawa", "No, Satoko", "So we go here", "I ate a banana", "Rena no", "Satoko again?", "N...No reason.", "No... no... no...", "no"] {
            assert!(!is_romaji(s), "{s}");
        }
    }

    #[test]
    fn los_nombres_de_los_creditos_no_son_un_error() {
        let g = Glossary::default();
        let c = |a: &str, b: &str, l: &str| check(a, b, Judge { glossary: &g, lang: Lang::get(l), source: Source::English });
        assert_eq!(c("Mika Nomura Hiroyuki Oomori", "Mika Nomura Hiroyuki Oomori", "es-419"), None);
        assert_eq!(c("Come over here now", "Come over here now", "es-419"), Some(Issue::Untranslated));
        // "Production" es francés de pleno derecho; en español, no.
        assert_eq!(c("Production", "Production", "fr"), None);
        assert_eq!(c("Production", "Production", "es-419"), Some(Issue::Untranslated));
        assert_eq!(c("Good morning", "صباح الخير", "ar"), None);
        assert_eq!(c("Good morning", "صباح الخير", "fr"), Some(Issue::Foreign));
    }
}
