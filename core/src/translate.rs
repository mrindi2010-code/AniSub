//! Traducción con Ollama (local), con contexto de glosario + líneas previas.
//! Usa el modo `format` de Ollama para forzar una salida JSON estable.

use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::glossary::Glossary;
use crate::i18n::tr;
use crate::lang::{Lang, Source, Voice, LANGS};

/// Qué líneas de un .ass se traducen.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TranslateScope {
    /// Todos los `Dialogue:` (menos karaoke). Por defecto.
    #[default]
    AllDialogue,
    /// Solo estos estilos (p. ej. ["Dialogos"]).
    OnlyStyles(Vec<String>),
}

impl TranslateScope {
    pub fn includes(&self, style: &str) -> bool {
        match self {
            TranslateScope::AllDialogue => true,
            TranslateScope::OnlyStyles(v) => v.iter().any(|s| s == style),
        }
    }
}

/// Fallos de traducción, separados por lo que se puede hacer con cada uno.
#[derive(Debug)]
pub enum TranslateError {
    /// Ollama no responde: no tiene sentido seguir con más lotes.
    Unreachable(String),
    /// Ollama responde pero rechaza la petición (modelo borrado, sin memoria…).
    Rejected(String),
    /// El modelo contestó algo inservible; reintentar o partir el lote suele arreglarlo.
    BadOutput(String),
}

impl std::fmt::Display for TranslateError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            TranslateError::Unreachable(e) => f.write_str(&crate::tf!("Ollama no responde: {}", e)),
            TranslateError::Rejected(e) => f.write_str(&crate::tf!("Ollama rechazó la petición: {}", e)),
            TranslateError::BadOutput(e) => f.write_str(e),
        }
    }
}
impl std::error::Error for TranslateError {}

/// Un modelo instalado en Ollama.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelInfo {
    pub name: String,
    pub size: u64,
    pub params: String,
}

/// Un lote con todo lo que ayuda a traducirlo bien.
#[derive(Clone, Copy, Debug, Default)]
pub struct Batch<'a> {
    /// Líneas enmascaradas con `tags::protect`.
    pub lines: &'a [String],
    /// Últimas líneas ya traducidas.
    pub before: &'a [String],
    /// Líneas siguientes en inglés, solo para entender la escena.
    pub after: &'a [String],
    /// Quién dice cada línea, si se sabe (mismo largo que `lines`, o vacío).
    pub speakers: &'a [Option<String>],
    /// Voz de cada línea; cuenta cuando no se sabe quién habla.
    pub voices: &'a [Option<Voice>],
    /// Más alto = más variado. 0.2 por defecto; los reintentos lo suben.
    pub temperature: Option<f32>,
}

pub struct Translator {
    pub base_url: String,
    pub model: String,
    pub glossary: Glossary,
    pub lang: &'static Lang,
    pub source: Source,
    /// Capas en la gráfica (ver `engine::gpu_layers`). Se olvida si Ollama dice que no caben.
    pub gpu_layers: Option<u32>,
    no_room: std::sync::atomic::AtomicBool,
    client: reqwest::blocking::Client,
}

#[derive(Serialize)]
struct GenReq<'a> {
    model: &'a str,
    prompt: String,
    system: String,
    stream: bool,
    /// Los modelos que "piensan" antes de contestar aquí solo perderían tiempo.
    think: bool,
    #[serde(skip_serializing_if = "Value::is_null")]
    format: Value,
    options: GenOpts,
}

#[derive(Serialize)]
struct GenOpts {
    temperature: f32,
    num_ctx: u32,
    num_predict: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_gpu: Option<u32>,
}

#[derive(Deserialize)]
struct GenResp {
    response: String,
}

#[derive(Deserialize)]
struct LinesOut {
    lines: Vec<String>,
}

impl Translator {
    pub fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        glossary: Glossary,
    ) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            model: model.into(),
            glossary,
            lang: &LANGS[0],
            source: Source::English,
            gpu_layers: None,
            no_room: Default::default(),
            client: reqwest::blocking::Client::builder()
                .connect_timeout(Duration::from_secs(5))
                // La primera petición incluye cargar varios GB de modelo en memoria.
                .timeout(Duration::from_secs(300))
                .build()
                .unwrap_or_default(),
        }
    }

    pub fn to(mut self, lang: &'static Lang, source: Source) -> Self {
        (self.lang, self.source) = (lang, source);
        self
    }

    pub fn system_prompt(&self) -> String {
        let to = self.lang.target;
        let mut s = format!("Eres un traductor profesional de subtítulos de anime. Traduces del {} al {to}.\n", self.source.name());
        s.push_str(
            "Reglas:\n\
             1) Traduce de forma natural y fiel al registro de cada personaje.\n\
             2) Conserva EXACTAMENTE los centinelas con forma ⟦número⟧ (son tags/estilos): no los traduzcas, muévelos solo si el orden de la frase lo exige.\n\
             3) No agregues ni quites líneas. Devuelves el MISMO número de líneas que recibes, en el mismo orden. Cada línea se traduce por separado, aunque la frase siga en la siguiente.\n",
        );
        // El inglés no dice si quien habla es mujer u hombre, pero sí de quién habla.
        let gender = if self.lang.marks_speaker() {
            let (she, he) = self.tired();
            format!(
                "4) Respeta el género gramatical del {to} según el personaje que habla (usa el glosario). Algunas líneas empiezan con una etiqueta que dice quién habla: lo que esa persona cuenta de sí misma va en su género ([mujer] \"{she}\", [hombre] \"{he}\"). La etiqueta NO se traduce ni se copia."
            )
        } else {
            "4) Usa \"he\" o \"she\" según el género de la persona de la que se habla (usa el glosario). Algunas líneas empiezan con una etiqueta que dice quién habla: NO se traduce ni se copia.".into()
        };
        s.push_str(&format!(
            "{gender}\n\
             5) Traduce TODAS las frases de cada línea: si trae dos oraciones, devuelve dos.\n\
             6) Los nombres propios y sus honoríficos (-chan, -kun, -san, -sama) se copian letra por letra{}. Los cargos de los créditos sí se traducen.\n",
            if self.source == Source::English { "" } else { ", con letras latinas" },
        ));
        s.push_str(&format!(
            "7) Escribe solo en {to}{}. No agregues exclamaciones que no estén en el original.\n\
             8) No expliques nada. Responde SOLO con JSON: {{\"lines\": [\"...\", \"...\"]}}.\n",
            if self.lang.is_spanish() { ", con ¿ y ¡ de apertura" } else { "" },
        ));
        // Sin esta regla los modelos suavizan: de 30 frases con groserías de Kai, 25 salían limpias.
        let (shut, care) = crate::tone::examples(self.lang);
        let like = if self.lang.is_english() {
            format!("\"{shut}\", \"{care}\"")
        } else {
            format!("\"Shut the fuck up!\" es \"{shut}\"; \"I don't give a shit\" es \"{care}\"")
        };
        s.push_str(&format!(
            "9) Mantén el tono del original sin censurarlo: los insultos, las groserías y las amenazas llevan la misma fuerza ({like}). No los suavices ni los quites. Donde el original no tiene groserías, tú tampoco.\n"
        ));
        if self.lang.code == "es-419" {
            s.push_str("10) A varias personas se les habla de «ustedes» (son, están, saben, quieren), y a una, de «tú». Nada de formas de España.\n");
        }
        let gloss = self.glossary.prompt_block(self.lang, self.source);
        if !gloss.is_empty() {
            s.push_str("\nContexto del anime:\n");
            s.push_str(&gloss);
        }
        s
    }

    /// "Estoy cansada" y "Estoy cansado": un ejemplo vale más que la regla, y se da en el idioma al
    /// que se traduce.
    fn tired(&self) -> (&'static str, &'static str) {
        match self.lang.base() {
            "es" => ("Estoy cansada", "Estoy cansado"),
            "pt" => ("Estou cansada", "Estou cansado"),
            "fr" => ("Je suis fatiguée", "Je suis fatigué"),
            "it" => ("Sono stanca", "Sono stanco"),
            "ar" => ("أنا متعبة", "أنا متعب"),
            _ => ("Ich bin Lehrerin", "Ich bin Lehrer"),
        }
    }

    /// "[Rika Furude, mujer]" o "[mujer]", si se sabe.
    fn tag(&self, b: &Batch, i: usize) -> Option<String> {
        let who = b.speakers.get(i).and_then(|s| self.glossary.describe(s.as_ref()?));
        who.or_else(|| b.voices.get(i).copied().flatten().map(|v| v.word().to_string())).map(|t| format!("[{t}] "))
    }

    /// Traduce un lote de líneas (ya enmascaradas con tags::protect).
    /// `context_before` = últimas líneas ya traducidas, para coherencia.
    pub fn translate_batch(
        &self,
        lines: &[String],
        context_before: &[String],
    ) -> Result<Vec<String>> {
        Ok(self.translate(Batch { lines, before: context_before, ..Default::default() })?)
    }

    fn prompt(&self, b: &Batch) -> String {
        let mut p = String::new();
        if !b.before.is_empty() {
            p.push_str("Contexto previo (ya traducido, solo para coherencia, NO lo repitas):\n");
            p.push_str(&curly(&b.before.join("\n")));
            p.push_str("\n\n");
        }
        if !b.after.is_empty() {
            p.push_str("Lo que se dice después (solo para entender la escena, NO lo traduzcas):\n");
            p.push_str(&curly(&b.after.join("\n")));
            p.push_str("\n\n");
        }
        let lines: Vec<String> =
            b.lines.iter().enumerate().map(|(i, l)| self.tag(b, i).unwrap_or_default() + &curly(l)).collect();
        let n = lines.len();
        p.push_str(&format!(
            "Traduce estas {n} líneas (array JSON) y devuelve {{\"lines\": [...]}} con EXACTAMENTE {n} elementos en el mismo orden:\n{}",
            serde_json::to_string(&lines).unwrap_or_default()
        ));
        p
    }

    /// Una frase sola, en texto corrido. Desde el japonés los modelos pequeños pierden el hilo
    /// si se les dan varias a la vez: juntan, saltan y repiten.
    /// `heard` son las frases originales de antes, para seguir la conversación.
    /// `rough`: el personaje está soltando una grosería y hay que mantenerla.
    pub fn translate_line(&self, line: &str, heard: &[String], who: Option<(String, Option<Voice>)>, rough: bool, temperature: Option<f32>) -> Result<String, TranslateError> {
        let (from, to) = (self.source.english(), self.lang.english);
        // Lo que no cambia va delante: el modelo solo lo lee la primera vez.
        let mut p = format!(
            "You are a professional {from} to {to} translator of anime subtitles. Convey the meaning and tone of the original faithfully, \
             in natural spoken {to}. Do not add, omit or explain anything.\n"
        );
        if self.source == Source::Japanese && self.lang.is_english() {
            // El japonés no dice el sujeto y el inglés lo exige: sin esto pone "you" a cualquiera.
            p.push_str("Japanese usually leaves the subject out. Work out from the previous dialogue who each sentence is about. \
                        When people state something about themselves or how they feel, the subject is \"I\".\n");
        }
        if let Some(t) = &self.glossary.title {
            p.push_str(&format!("Anime: {t}.\n"));
        }
        let names: Vec<String> = self
            .glossary
            .characters
            .iter()
            .filter_map(|c| {
                let sex = c.voice().map_or("", |v| if v == Voice::Female { ", female" } else { ", male" });
                Some(format!("{} = {}{sex}", c.ja.as_deref().filter(|j| !j.is_empty())?, c.name))
            })
            .chain(self.glossary.terms.iter().filter_map(|t| Some(format!("{} = {}", t.japanese()?, t.in_lang(self.lang)?))))
            .collect();
        if !names.is_empty() {
            p.push_str(&format!("Names and terms, always written this way: {}.\n", names.join("; ")));
        }
        p.push_str(&format!("Keep honorifics such as -san or -chan in Latin letters. Write only in {to}.\n\n"));
        if !heard.is_empty() {
            p.push_str(&format!("Previous dialogue, for context only (do not translate it):\n{}\n\n", heard.join("\n")));
        }
        if let Some((name, voice)) = &who {
            let sex = match voice {
                Some(Voice::Female) if !self.lang.marks_speaker() => "a woman",
                Some(Voice::Male) if !self.lang.marks_speaker() => "a man",
                Some(Voice::Female) => "a woman, so anything the speaker says about herself must be feminine",
                Some(Voice::Male) => "a man, so anything the speaker says about himself must be masculine",
                None => "speaking",
            };
            p.push_str(&format!("The speaker is {name}{}{sex}.\n", if name.is_empty() { "" } else { ", " }));
        }
        if rough {
            let words = crate::tone::words_for(line, self.lang);
            p.push_str(&format!(
                "The speaker is swearing, and the subtitle must be uncensored. A polite version is a wrong translation. \
                 Your translation must contain a real {to} swear word, as strong as the original: {words}.\n"
            ));
        }
        p.push_str(&format!("Produce only the {to} translation, without any additional explanations or commentary. Please translate the following {from} text into {to}:\n\n\n{line}"));

        let layers = self.gpu_layers.filter(|_| !self.no_room.load(std::sync::atomic::Ordering::Relaxed));
        let tokens = 120 + line.chars().count() as u32 * 4;
        let text = match self.generate(String::new(), p.clone(), Value::Null, temperature.unwrap_or(0.1), 4096, tokens, layers) {
            Err(TranslateError::Rejected(_)) if layers.is_some() => {
                self.no_room.store(true, std::sync::atomic::Ordering::Relaxed);
                self.generate(String::new(), p, Value::Null, temperature.unwrap_or(0.1), 4096, tokens, None)?
            }
            r => r?,
        };
        // Solo la frase: ni comillas añadidas ni un segundo párrafo con notas.
        let mut t = text.split("\n\n").next().unwrap_or("").replace('\n', " ").trim().to_string();
        for (a, b) in [('"', '"'), ('«', '»'), ('“', '”')] {
            if t.starts_with(a) && t.ends_with(b) && t.chars().count() > 2 && !line.starts_with(['「', '『', '"']) {
                t = t[a.len_utf8()..t.len() - b.len_utf8()].trim().to_string();
            }
        }
        if t.is_empty() { Err(TranslateError::BadOutput(tr("el modelo no contestó nada").into())) } else { Ok(t) }
    }

    /// Como `translate_batch`, con todo el contexto disponible y errores clasificados.
    pub fn translate(&self, b: Batch) -> Result<Vec<String>, TranslateError> {
        let n = b.lines.len();
        if n == 0 {
            return Ok(Vec::new());
        }
        let chars: usize = b.lines.iter().map(|l| l.chars().count()).sum();
        // El esquema obliga a devolver justo n líneas, y el patrón impide que se escapen
        // letras chinas, cirílicas… (a menos que el original ya las traiga).
        let mut item = json!({"type": "string"});
        let free = self.source == Source::English && b.lines.iter().any(|l| l.chars().any(|c| self.lang.is_foreign(c)));
        if !free {
            item["pattern"] = json!(if self.lang.rtl { ARABIC_TOO } else { LATIN_ONLY });
        }
        let schema = json!({
            "type": "object",
            "properties": {"lines": {"type": "array", "items": item, "minItems": n, "maxItems": n}},
            "required": ["lines"]
        });
        match self.request(&b, n, chars, schema) {
            // Un Ollama antiguo no entiende esquemas: se usa el modo JSON simple.
            Err(TranslateError::Rejected(e)) if e.contains("format") || e.contains("grammar") => {
                self.request(&b, n, chars, json!("json"))
            }
            r => r,
        }
    }

    fn request(&self, b: &Batch, n: usize, chars: usize, format: Value) -> Result<Vec<String>, TranslateError> {
        let layers = self.gpu_layers.filter(|_| !self.no_room.load(std::sync::atomic::Ordering::Relaxed));
        match self.request_on(b, n, chars, &format, layers) {
            // No cabía: que Ollama reparta el modelo entre la gráfica y el procesador.
            Err(TranslateError::Rejected(_)) if layers.is_some() => {
                self.no_room.store(true, std::sync::atomic::Ordering::Relaxed);
                self.request_on(b, n, chars, &format, None)
            }
            r => r,
        }
    }

    fn request_on(&self, b: &Batch, n: usize, chars: usize, format: &Value, num_gpu: Option<u32>) -> Result<Vec<String>, TranslateError> {
        let system = self.system_prompt();
        // El japonés dice en 20 letras lo que otro idioma en 60.
        let chars = if self.source.is_dense() { chars * 3 } else { chars };
        // Cambiar este valor obliga a recargar el modelo, así que depende solo del glosario.
        let num_ctx = if system.chars().count() < 6500 { 4096 } else { 8192 };
        // Tope holgado: corta al modelo si se queda repitiendo sin fin.
        let text = self.generate(system, self.prompt(b), format.clone(), b.temperature.unwrap_or(0.2), num_ctx, (chars + n * 12 + 200) as u32, num_gpu)?;
        let bad = |e: String| TranslateError::BadOutput(e);
        let parsed: LinesOut = serde_json::from_str(text.trim())
            .map_err(|_| bad(tr("el modelo no devolvió el JSON esperado").into()))?;
        if parsed.lines.len() != n {
            return Err(bad(crate::tf!("el modelo devolvió {} líneas y esperaba {}", parsed.lines.len(), n)));
        }
        Ok(parsed.lines)
    }

    #[allow(clippy::too_many_arguments)]
    fn generate(&self, system: String, prompt: String, format: Value, temperature: f32, num_ctx: u32, num_predict: u32, num_gpu: Option<u32>) -> Result<String, TranslateError> {
        let req = GenReq {
            model: &self.model,
            prompt,
            system,
            stream: false,
            think: false,
            format,
            options: GenOpts { temperature, num_ctx, num_gpu, num_predict },
        };
        let resp = self
            .client
            .post(format!("{}/api/generate", self.base_url))
            .json(&req)
            .send()
            .map_err(|e| {
                if e.is_timeout() && !e.is_connect() {
                    TranslateError::BadOutput(tr("el modelo tardó demasiado").into())
                } else {
                    TranslateError::Unreachable(e.without_url().to_string())
                }
            })?;
        if !resp.status().is_success() {
            let status = resp.status();
            let msg = resp
                .json::<Value>()
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or_else(|| status.to_string());
            return Err(refused(msg));
        }
        let body: GenResp = resp.json().map_err(|_| TranslateError::BadOutput(tr("respuesta de Ollama ilegible").into()))?;
        Ok(body.response)
    }

    /// Descarga `self.model` en Ollama. `on(hecho, total)` en bytes.
    pub fn pull(&self, cancel: &std::sync::atomic::AtomicBool, on: &mut dyn FnMut(u64, u64)) -> Result<()> {
        use std::io::BufRead;
        let resp = self
            .client
            .post(format!("{}/api/pull", self.base_url))
            .timeout(Duration::from_secs(24 * 3600))
            .json(&json!({"model": self.model, "stream": true}))
            .send()
            .context(tr("Ollama no responde"))?
            .error_for_status()
            .context(tr("Ollama no pudo descargar el modelo"))?;
        let mut ok = false;
        for line in std::io::BufReader::new(resp).lines() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(crate::media::Cancelled.into());
            }
            let v: Value = serde_json::from_str(&line.context(tr("se cortó la descarga del modelo"))?)?;
            if let Some(e) = v["error"].as_str() {
                anyhow::bail!(crate::tf!("Ollama no pudo descargar el modelo: {}", e));
            }
            ok = v["status"] == "success";
            on(v["completed"].as_u64().unwrap_or(0), v["total"].as_u64().unwrap_or(0));
        }
        anyhow::ensure!(ok, tr("la descarga del modelo no terminó"));
        Ok(())
    }

    fn tags(&self) -> Result<Value> {
        self.client
            .get(format!("{}/api/tags", self.base_url))
            .timeout(Duration::from_secs(8))
            .send()
            .context(tr("Ollama no responde"))?
            .error_for_status()
            .context(tr("Ollama respondió con error"))?
            .json()
            .context(tr("No pude leer la lista de modelos de Ollama"))
    }

    /// Comprueba que Ollama responde y devuelve los nombres de sus modelos.
    pub fn ping(&self) -> Result<Vec<String>> {
        Ok(model_list(&self.tags()?, true).into_iter().map(|m| m.name).collect())
    }

    /// Modelos que sirven para traducir: deja fuera los de embeddings.
    pub fn chat_models(&self) -> Result<Vec<ModelInfo>> {
        Ok(model_list(&self.tags()?, false))
    }
}

/// Todo menos comillas, barras, controles y alfabetos que el español no usa.
const LATIN_ONLY: &str =
    r#"^[^"\\\u0001-\u001F\u0370-\u1DFF\u2E80-\uD7FF\uF900-\uFAFF\uFF00-\uFFEF]*$"#;

/// Lo mismo, pero dejando pasar el árabe.
const ARABIC_TOO: &str =
    r#"^[^"\\\u0001-\u001F\u0370-\u05FF\u0900-\u1DFF\u2E80-\uD7FF\uF900-\uFAFF\uFF00-\uFFEF]*$"#;

/// Ollama corta al modelo si se queda repitiendo lo mismo. Eso es un tropiezo con esas líneas,
/// no un fallo del motor: hay que pedirlas de otra manera y seguir con la temporada.
fn refused(msg: String) -> TranslateError {
    let m = msg.to_lowercase();
    if ["repeat limit", "prediction aborted", "repeating"].iter().any(|k| m.contains(k)) {
        TranslateError::BadOutput(tr("el modelo se quedó repitiendo lo mismo").into())
    } else {
        TranslateError::Rejected(msg)
    }
}

/// "Hola" -> “Hola”. La respuesta es JSON, donde una comilla recta cierra la frase: el modelo
/// escribía la de `Llámame "K"` y la traducción se quedaba en "Llámame".
fn curly(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev = '\n';
    for c in s.chars() {
        out.push(match c {
            '"' if prev.is_whitespace() || "([{¡¿-—⟧…".contains(prev) => '“',
            '"' => '”',
            c => c,
        });
        prev = c;
    }
    out
}

fn model_list(tags: &Value, all: bool) -> Vec<ModelInfo> {
    tags["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let name = m["name"].as_str()?.to_string();
            let family = m["details"]["family"].as_str().unwrap_or("");
            let embeds = name.contains("embed") || family.contains("bert");
            (all || !embeds).then(|| ModelInfo {
                name,
                size: m["size"].as_u64().unwrap_or(0),
                params: m["details"]["parameter_size"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_bucle_del_modelo_no_para_la_temporada() {
        assert!(matches!(refused("prediction aborted, token repeat limit reached".into()), TranslateError::BadOutput(_)));
        assert!(matches!(refused("model 'x' not found".into()), TranslateError::Rejected(_)));
        assert!(matches!(refused("model requires more system memory".into()), TranslateError::Rejected(_)));
    }

    /// Lo mismo, de principio a fin: un Ollama de mentira que se atasca con una línea.
    #[test]
    fn si_se_atasca_parte_el_lote_y_sigue() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for c in server.incoming() {
                let mut c = c.unwrap();
                let (mut buf, mut got) = ([0u8; 65536], Vec::new());
                let body = loop {
                    let n = c.read(&mut buf).unwrap_or(0);
                    got.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    let Some(cut) = text.find("\r\n\r\n") else { continue };
                    let len: usize = text.to_lowercase().split("content-length: ").nth(1).and_then(|t| t.split("\r\n").next()?.parse().ok()).unwrap_or(0);
                    if got.len() >= cut + 4 + len || n == 0 {
                        break text[cut + 4..].to_string();
                    }
                };
                let ask: Value = serde_json::from_str(&body).unwrap();
                let n = ask["format"]["properties"]["lines"]["minItems"].as_u64().unwrap();
                let (code, out) = if ask["prompt"].as_str().unwrap().split("Traduce estas").nth(1).unwrap().contains("Aaah") {
                    ("500 Internal Server Error", json!({"error": "prediction aborted, token repeat limit reached"}))
                } else {
                    ("200 OK", json!({"response": json!({"lines": (0..n).map(|_| "Vale la pena.").collect::<Vec<_>>()}).to_string()}))
                };
                let out = out.to_string();
                write!(c, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).unwrap();
            }
        });
        let tr = Translator::new(&url, "x", Glossary::default());
        let items: Vec<crate::document::Item> = crate::document::Document::parse("a.srt", "1\n00:00:01,000 --> 00:00:02,000\nIt is worth it.\n\n2\n00:00:03,000 --> 00:00:04,000\nAaah\n\n3\n00:00:05,000 --> 00:00:06,000\nIt was worth it.\n")
            .items(&TranslateScope::AllDialogue);
        let mut seen = Vec::new();
        let no = std::sync::atomic::AtomicBool::new(false);
        crate::pipeline::translate_items(&tr, crate::Format::Srt, &items, Default::default(), &no, &mut |i, d| seen.push((i, d.target.is_some()))).unwrap();
        seen.sort();
        assert_eq!(seen, [(0, true), (1, false), (2, true)]);
    }

    #[test]
    fn las_comillas_no_cortan_la_respuesta() {
        assert_eq!(curly(r#"Just call me "K.""#), "Just call me “K.”");
        assert_eq!(curly(r#""A Strong Will.""#), "“A Strong Will.”");
        assert_eq!(curly(r#""Maybe it's because..."#), "“Maybe it's because...");
        assert_eq!(curly(r#"What should I do?", he asks."#), "What should I do?”, he asks.");
        assert_eq!(curly(r#"⟦0⟧"Shi"⟦1⟧"#), "⟦0⟧“Shi”⟦1⟧");
    }

    #[test]
    fn los_modelos_de_embeddings_no_se_ofrecen() {
        let v = json!({"models": [
            {"name": "qwen2.5:7b-instruct", "size": 5, "details": {"family": "qwen2", "parameter_size": "7.6B"}},
            {"name": "nomic-embed-text:latest", "size": 1, "details": {"family": "nomic-bert"}}]});
        assert_eq!(model_list(&v, true).len(), 2);
        let chat = model_list(&v, false);
        assert_eq!(chat.len(), 1);
        assert_eq!(chat[0].params, "7.6B");
        assert!(model_list(&json!({}), false).is_empty());
    }
}
