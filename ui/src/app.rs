//! Estado de la aplicación y lo que pasa cuando llegan mensajes de los otros hilos.

use std::collections::{BTreeSet, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anisub_core::ass::AssFile;
use anisub_core::i18n::{self, tr};
use anisub_core::listen::Listener;
use anisub_core::media::{data_dir, AudioTrack, InstallStep, SubTrack, Tools};
use anisub_core::{
    engine, export, store, tf, Document, Glossary, Item, Lang, Look, ModelInfo, Source, TranslateScope, Translator, Voice,
};
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::art::{is_image, Art};
use crate::jobs::{companion, is_video, Bus, Exported, Id, Intake, Job, Msg, Part, Phase, Pick, Thumbs, Turn, THUMB};
use crate::single;
use crate::skins::{self, Wardrobe};

pub const OLLAMA: &str = "http://localhost:11434";
pub const SUGGESTED_MODEL: &str = engine::CHOICES[0].name;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Episodes,
    Translate,
    Review,
    Export,
    Glossary,
    Style,
    Engine,
}

#[derive(Clone, PartialEq)]
pub enum Stage {
    Reading,
    NeedsFfmpeg,
    Ready,
    /// No trae subtítulos: se escuchará al traducir.
    Silent(AudioTrack),
    Unusable(String),
}

pub struct StyleUse {
    pub name: String,
    pub lines: usize,
    /// Se traduce.
    pub translate: bool,
    /// Recibe la fuente, tamaño y color elegidos.
    pub look: bool,
}

pub struct Episode {
    pub id: Id,
    pub path: PathBuf,
    pub name: String,
    pub video: bool,
    pub stage: Stage,
    pub tracks: Vec<SubTrack>,
    pub track: Option<usize>,
    pub audio: Option<AudioTrack>,
    /// Qué se pidió leer de él: lo que decida la app, o lo que eligió el usuario.
    pick: Pick,
    /// Idioma del texto que se traduce.
    pub source: Source,
    /// El video del que salen voces y fotogramas: él mismo o el que acompaña a un .srt.
    pub film: Option<PathBuf>,
    pub doc: Option<Arc<Document>>,
    pub styles: Vec<StyleUse>,
    pub items: Vec<Item>,
    /// Marcado para traducir y exportar.
    pub on: bool,
    pub restored: usize,
    pub thumb: Option<egui::TextureHandle>,
    dirty: Option<Instant>,
}

impl Episode {
    pub fn done(&self) -> usize {
        self.items.iter().filter(|i| i.target.is_some()).count()
    }
    pub fn issues(&self) -> usize {
        self.items.iter().filter(|i| i.issue.is_some()).count()
    }
    pub fn ready(&self) -> bool {
        self.stage == Stage::Ready
    }
    pub fn silent(&self) -> bool {
        matches!(self.stage, Stage::Silent(_))
    }
    /// Se puede traducir, con subtítulos o de oído.
    pub fn usable(&self) -> bool {
        self.ready() || self.silent()
    }
    pub fn touch(&mut self) {
        self.dirty.get_or_insert_with(Instant::now);
    }
    pub fn look_styles(&self) -> Vec<String> {
        self.styles.iter().filter(|s| s.look).map(|s| s.name.clone()).collect()
    }

    /// Recalcula las líneas según los estilos marcados, sin perder lo ya traducido.
    fn rebuild(&mut self) {
        let Some(doc) = &self.doc else { return };
        let scope = if self.styles.is_empty() {
            TranslateScope::AllDialogue
        } else {
            TranslateScope::OnlyStyles(self.styles.iter().filter(|s| s.translate).map(|s| s.name.clone()).collect())
        };
        let old = std::mem::take(&mut self.items);
        self.items = doc.items(&scope);
        for it in &mut self.items {
            if let Some(o) = old.iter().find(|o| o.line == it.line) {
                *it = o.clone();
            }
        }
    }
}

pub enum Ollama {
    Checking,
    Off,
    On(Vec<ModelInfo>),
}

/// Instalación en marcha: lo que falta y por dónde va.
pub struct Setup {
    pub cancel: Arc<AtomicBool>,
    pub queue: Vec<Part>,
    pub done: u64,
    pub total: u64,
    pub unpacking: bool,
}

/// Usar un modelo propio en .gguf.
#[derive(Default)]
pub struct Import {
    pub gguf: Option<PathBuf>,
    pub modelfile: Option<PathBuf>,
    pub name: String,
    pub says: String,
    pub busy: Option<Arc<AtomicBool>>,
    pub result: Option<Result<String, String>>,
}

pub struct Run {
    pub cancel: Arc<AtomicBool>,
    pub queue: Vec<Id>,
    pub current: Option<Id>,
    pub phase: Phase,
    /// Avance de la fase, de 0 a 1.
    part: f32,
    /// El episodio actual hubo que escucharlo, y eso ya se llevó parte del trabajo.
    heard: bool,
    started: Instant,
    finished: usize,
    count: usize,
    pub last: Option<(String, String)>,
}

impl Run {
    /// Cuánto va del episodio actual.
    pub fn here(&self) -> f32 {
        let base = if self.heard { 0.22 } else { 0.0 };
        match self.phase {
            Phase::Starting => 0.0,
            Phase::Listening => 0.2 * self.part,
            Phase::Voices => base,
            Phase::Translating => base + (1.0 - base) * self.part,
        }
    }
    pub fn fraction(&self) -> f32 {
        ((self.finished as f32 + self.here()) / self.count.max(1) as f32).min(1.0)
    }
    /// Lo que falta según la velocidad medida en esta misma tanda.
    pub fn remaining(&self) -> Option<Duration> {
        let f = self.fraction();
        let t = self.started.elapsed();
        (t.as_secs() > 12 && f > 0.01).then(|| t.mul_f32((1.0 - f) / f))
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub model: String,
    pub glossary: Option<PathBuf>,
    pub out_dir: Option<PathBuf>,
    pub pack: bool,
    pub custom_look: bool,
    pub look: Look,
    /// Código del idioma al que se traduce.
    pub lang: String,
    /// Código del idioma de la app. Vacío hasta que se sabe cuál toca.
    pub speech: String,
    /// Oír cada línea para saber si habla una mujer o un hombre.
    pub voices: bool,
    /// La plantilla puesta.
    pub skin: String,
    /// Imágenes del personaje, de antes de que hubiera plantillas.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            model: String::new(),
            glossary: None,
            out_dir: None,
            pack: true,
            custom_look: false,
            look: Look::default(),
            lang: i18n::of_system().subs.into(),
            speech: String::new(),
            voices: true,
            skin: skins::FIRST.into(),
            pictures: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct Glossaries {
    /// (ruta, título)
    pub list: Vec<(PathBuf, String)>,
    pub path: Option<PathBuf>,
    pub g: Glossary,
    dirty: Option<Instant>,
}

#[derive(Default)]
pub struct Review {
    pub pos: usize,
    pub only_issues: bool,
    /// Otro extremo de la selección, con Mayús + clic.
    pub to: Option<usize>,
    pub search: String,
    pub busy: HashSet<(Id, usize)>,
    pub buf: String,
    pub buf_for: Option<(Id, usize)>,
    pub scroll: bool,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Preview {
    pub tex: Option<egui::TextureHandle>,
    pub shown: u64,
    wanted: u64,
    since: Option<Instant>,
    flying: Option<(u64, (u32, u32))>,
    pub error: Option<String>,
    /// Línea que se muestra en el paso Exportar.
    pub pos: usize,
}

/// Episodio que se enseña en la portada, y el que había antes.
pub struct Cover {
    pub before: Option<Id>,
    pub now: Option<Id>,
    pub since: Instant,
}

#[derive(Default)]
pub struct Exporting {
    pub busy: bool,
    pub confirm: Vec<PathBuf>,
    pub result: Option<Result<Exported, String>>,
}

pub struct App {
    pub bus: Bus,
    rx: Receiver<Msg>,
    intake: Intake,
    /// Cuántas veces se ha vuelto a decidir de qué idioma se parte.
    turn: u32,
    thumbs: Thumbs,
    pub step: Step,
    pub eps: Vec<Episode>,
    next_id: Id,
    pub current: Option<Id>,
    pub ollama: Ollama,
    last_ping: Instant,
    pub ffmpeg: bool,
    /// El reconocedor de voz está instalado.
    pub listener: bool,
    pub ollama_there: bool,
    pub opening: bool,
    pub setup: Option<Setup>,
    pub setup_errors: Vec<(Part, String)>,
    pub import: Import,
    pub other_model: String,
    pub art: Art,
    pub art_error: Option<String>,
    pub skins: Wardrobe,
    pub run: Option<Run>,
    pub run_error: Option<String>,
    /// Pide confirmar antes de borrar lo traducido.
    pub confirm_redo: bool,
    pub gloss: Glossaries,
    pub set: Settings,
    saved: Settings,
    pub review: Review,
    pub preview: Preview,
    pub fonts: Vec<String>,
    pub font_filter: String,
    pub font_open: bool,
    pub export: Exporting,
    pub cover: Cover,
    title: String,
}

fn user_glossaries() -> PathBuf {
    data_dir().join("glosarios")
}

fn progress_dir() -> PathBuf {
    data_dir().join("progreso")
}

fn settings_file() -> PathBuf {
    data_dir().join("ajustes.json")
}

/// Carpetas `data` donde puede haber glosarios de fábrica: junto al .exe instalado o,
/// al compilar, en la raíz del proyecto.
fn bundled_glossaries() -> Vec<PathBuf> {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.ancestors().skip(1).take(3).map(|d| d.join("data")).filter(|d| d.is_dir()).collect()
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        crate::theme::install(&cc.egui_ctx);
        let (bus, rx) = Bus::new(cc.egui_ctx.clone());
        let mut set: Settings = std::fs::read_to_string(settings_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let saved = set.clone();
        // La primera vez, el idioma de Windows; después, el que se haya elegido.
        if i18n::find(&set.speech).is_none() {
            set.speech = i18n::of_system().code.into();
        }
        i18n::set(&set.speech);
        if !set.pictures.is_empty() {
            if let Some(id) = skins::adopt(&set.pictures) {
                set.skin = id;
            }
            set.pictures.clear();
        }
        bus.list_models(OLLAMA.into());
        bus.list_fonts();
        let mut app = App {
            intake: Intake::new(bus.clone()),
            turn: 0,
            thumbs: Thumbs::new(bus.clone()),
            bus,
            rx,
            step: Step::Episodes,
            eps: Vec::new(),
            next_id: 1,
            current: None,
            ollama: Ollama::Checking,
            last_ping: Instant::now(),
            ffmpeg: Tools::find().is_some(),
            listener: Listener::find().is_some(),
            ollama_there: engine::ollama_exe().is_some(),
            opening: false,
            setup: None,
            setup_errors: Vec::new(),
            import: Import::default(),
            other_model: String::new(),
            art: Art::new(&cc.egui_ctx),
            art_error: None,
            skins: Wardrobe::new(&set.skin),
            run: None,
            run_error: None,
            confirm_redo: false,
            gloss: Glossaries::default(),
            saved,
            set,
            review: Review::default(),
            preview: Preview::default(),
            fonts: Vec::new(),
            font_filter: String::new(),
            font_open: false,
            export: Exporting::default(),
            cover: Cover { before: None, now: None, since: Instant::now() },
            title: String::new(),
        };
        app.reload_glossaries();
        let id = app.skins.id.clone();
        app.wear(&cc.egui_ctx, &id);
        if let Some(p) = app.set.glossary.clone() {
            app.choose_glossary(Some(p));
        }
        // "Abrir con AniSub" y soltar archivos sobre el .exe.
        app.dropped(std::env::args_os().skip(1).map(PathBuf::from).collect());
        app
    }

    // --- Episodios -------------------------------------------------------------

    pub fn ep(&self, id: Id) -> Option<&Episode> {
        self.eps.iter().find(|e| e.id == id)
    }
    pub fn ep_mut(&mut self, id: Id) -> Option<&mut Episode> {
        self.eps.iter_mut().find(|e| e.id == id)
    }
    pub fn cur(&self) -> Option<&Episode> {
        self.ep(self.current?)
    }

    pub fn add_files(&mut self, paths: Vec<PathBuf>) {
        let mut files = Vec::new();
        for p in paths {
            if p.is_dir() {
                let inside = std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path());
                files.extend(inside.filter(|f| f.is_file() && supported(f)));
            } else if supported(&p) {
                files.push(p);
            }
        }
        files.sort_by_cached_key(|p| natural_key(&p.to_string_lossy()));
        for path in files {
            if self.eps.iter().any(|e| e.path == path) {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            self.intake.add(id, path.clone(), Pick::Auto, self.turn());
            self.eps.push(Episode {
                id,
                pick: Pick::Auto,
                name: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                video: is_video(&path),
                film: if is_video(&path) { Some(path.clone()) } else { companion(&path) },
                path,
                stage: Stage::Reading,
                tracks: Vec::new(),
                track: None,
                audio: None,
                source: Source::English,
                doc: None,
                styles: Vec::new(),
                items: Vec::new(),
                on: true,
                restored: 0,
                thumb: None,
                dirty: None,
            });
        }
        self.current = self.current.or(self.eps.first().map(|e| e.id));
        self.suggest_glossary();
        self.export = Exporting::default();
    }

    pub fn remove(&mut self, id: Id) {
        self.save_progress(id);
        self.bus.forget(id);
        self.eps.retain(|e| e.id != id);
        if self.current == Some(id) {
            self.select(self.eps.first().map(|e| e.id));
        }
        if self.eps.is_empty() {
            self.step = Step::Episodes;
        }
        self.export = Exporting::default();
    }

    pub fn select(&mut self, id: Option<Id>) {
        if self.current != id {
            self.current = id;
            self.review.pos = 0;
            self.review.scroll = true;
            self.preview.pos = usize::MAX;
        }
    }

    pub fn use_track(&mut self, id: Id, k: usize) {
        let Some(e) = self.ep_mut(id) else { return };
        e.track = Some(k);
        e.stage = Stage::Reading;
        e.pick = Pick::Track(e.tracks[k].clone());
        let (path, pick) = (e.path.clone(), e.pick.clone());
        self.save_progress(id);
        self.intake.add(id, path, pick, self.turn());
    }

    /// Deja de lado los subtítulos del video y usa lo que se oye.
    pub fn use_audio(&mut self, id: Id) {
        self.save_progress(id);
        let Some(e) = self.ep_mut(id) else { return };
        let Some(a) = e.audio.clone() else { return };
        e.track = None;
        e.stage = Stage::Reading;
        e.items.clear();
        e.doc = None;
        e.pick = Pick::Audio(a);
        let (path, pick) = (e.path.clone(), e.pick.clone());
        self.intake.add(id, path, pick, self.turn());
    }

    pub fn lang(&self) -> &'static Lang {
        Lang::get(&self.set.lang)
    }

    /// Cambia el idioma de destino. Lo traducido a cada idioma se guarda por separado.
    pub fn set_lang(&mut self, code: &str) {
        if self.run.is_some() || code == self.set.lang {
            return;
        }
        for id in self.eps.iter().map(|e| e.id).collect::<Vec<_>>() {
            self.save_progress(id);
        }
        let before = self.lang();
        self.set.lang = code.to_string();
        let lang = self.lang();
        if before.is_english() != lang.is_english() {
            self.read_again();
        }
        for e in &mut self.eps {
            for i in &mut e.items {
                (i.target, i.issue, i.edited) = (None, None, false);
            }
            e.restored = store::restore(&progress_dir(), &e.name, lang, &mut e.items);
        }
        self.review.buf_for = None;
        self.preview.pos = usize::MAX;
        self.export = Exporting::default();
    }

    fn turn(&self) -> Turn {
        Turn { number: self.turn, to: self.lang() }
    }

    /// Al inglés no se llega desde los subtítulos en inglés: al entrar o salir de él hay que volver
    /// a decidir de qué se parte, salvo donde ya eligió el usuario.
    fn read_again(&mut self) {
        self.turn += 1;
        let turn = self.turn();
        for e in self.eps.iter_mut().filter(|e| matches!(e.pick, Pick::Auto) || e.stage == Stage::Reading) {
            (e.stage, e.doc, e.restored) = (Stage::Reading, None, 0);
            e.items.clear();
            e.styles.clear();
            self.intake.add(e.id, e.path.clone(), e.pick.clone(), turn);
        }
    }

    pub fn toggle_style(&mut self, name: &str, translate: Option<bool>, look: Option<bool>) {
        // El mismo estilo se repite en toda la temporada: se cambia en todos.
        for e in &mut self.eps {
            let mut hit = false;
            for s in e.styles.iter_mut().filter(|s| s.name == name) {
                s.translate = translate.unwrap_or(s.translate);
                s.look = look.unwrap_or(s.look);
                hit = translate.is_some();
            }
            if hit {
                e.rebuild();
            }
        }
    }

    fn save_progress(&mut self, id: Id) {
        let lang = self.lang();
        let Some(e) = self.ep_mut(id) else { return };
        if e.dirty.take().is_some() {
            let _ = store::save(&progress_dir(), &e.name, lang, &e.items);
        }
    }

    // --- Glosarios -------------------------------------------------------------

    pub fn reload_glossaries(&mut self) {
        let mut seen = BTreeSet::new();
        let mut list = Vec::new();
        // Los del usuario van primero: tapan a los de fábrica con el mismo nombre.
        for dir in std::iter::once(user_glossaries()).chain(bundled_glossaries()) {
            for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
                if !p.extension().is_some_and(|e| e == "json") || !seen.insert(p.file_name().map(|n| n.to_owned())) {
                    continue;
                }
                if let Some(g) = read_glossary(&p) {
                    list.push((p.clone(), g.title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| stem(&p))));
                }
            }
        }
        list.sort_by_key(|(_, t)| t.to_lowercase());
        self.gloss.list = list;
    }

    pub fn choose_glossary(&mut self, path: Option<PathBuf>) {
        self.save_glossary();
        // Si el usuario ya tiene su propia copia, se abre esa.
        let path = path.map(|p| {
            let own = user_glossaries().join(p.file_name().unwrap_or_default());
            if own.is_file() { own } else { p }
        });
        self.gloss.g = path.as_deref().and_then(read_glossary).unwrap_or_default();
        self.gloss.path = path.filter(|p| p.is_file());
        self.set.glossary = self.gloss.path.clone();
    }

    pub fn new_glossary(&mut self) {
        self.save_glossary();
        let title = self.series_name();
        let title = if title.is_empty() { tr("Glosario nuevo").to_string() } else { title };
        let clean: String = title.chars().map(|c| if "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
        let dir = user_glossaries();
        let path = (1..)
            .map(|n| dir.join(if n == 1 { format!("{}.json", clean.trim()) } else { format!("{} {n}.json", clean.trim()) }))
            .find(|p| !p.exists())
            .unwrap();
        self.gloss.g = Glossary { title: Some(title), ..Default::default() };
        self.gloss.path = Some(path.clone());
        self.set.glossary = Some(path);
        self.gloss.dirty = Some(Instant::now());
        self.save_glossary();
    }

    pub fn import_glossary(&mut self, p: PathBuf) -> Result<(), String> {
        read_glossary(&p).ok_or(tr("Ese archivo no es un glosario de AniSub."))?;
        let own = user_glossaries().join(p.file_name().unwrap_or_default());
        if own != p {
            let _ = std::fs::create_dir_all(user_glossaries());
            std::fs::copy(&p, &own).map_err(|e| tf!("No pude copiar el glosario: {}", e))?;
        }
        self.reload_glossaries();
        self.choose_glossary(Some(own));
        Ok(())
    }

    pub fn glossary_changed(&mut self) {
        self.gloss.dirty.get_or_insert_with(Instant::now);
    }

    /// Los de fábrica no se tocan: el primer cambio crea la copia del usuario.
    fn save_glossary(&mut self) {
        if self.gloss.dirty.take().is_none() {
            return;
        }
        let Some(p) = &self.gloss.path else { return };
        let own = user_glossaries().join(p.file_name().unwrap_or_default());
        if export::write(&own, &self.gloss.g.to_json()).is_ok() {
            self.set.glossary = Some(own.clone());
            self.gloss.path = Some(own);
            self.reload_glossaries();
        }
    }

    /// Con "Higurashi … - 01.mkv" en la lista, propone el glosario de Higurashi.
    fn suggest_glossary(&mut self) {
        if self.gloss.path.is_some() {
            return;
        }
        let names: Vec<String> = self.eps.iter().map(|e| e.name.to_lowercase()).collect();
        let hit = self.gloss.list.iter().find(|(p, _)| {
            let key = stem(p).to_lowercase();
            key.chars().count() >= 4 && names.iter().any(|n| n.contains(&key))
        });
        if let Some((p, _)) = hit.cloned() {
            self.choose_glossary(Some(p));
        }
    }

    pub fn series_name(&self) -> String {
        let names: Vec<&str> = self.eps.iter().map(|e| e.name.as_str()).collect();
        let (a, _) = common_affixes(&names);
        let s = match names.first() {
            Some(n) if a > 0 => n[..a].to_string(),
            _ => self.eps.first().and_then(|e| e.path.parent()).map(stem_dir).unwrap_or_default(),
        };
        // Windows no deja usar ":" en un archivo y muchos lo cambian por "_".
        let s = s.replace("_ ", ": ").replace('_', " ");
        s.trim_matches(|c: char| c.is_whitespace() || "-:[(".contains(c)).to_string()
    }

    /// Nombres sin lo que se repite en toda la serie: "01", "02"…
    pub fn short_names(&self) -> Vec<String> {
        let names: Vec<&str> = self.eps.iter().map(|e| e.name.as_str()).collect();
        let (a, z) = common_affixes(&names);
        names
            .iter()
            .map(|n| {
                let s = n.get(a..n.len() - z).unwrap_or("").trim();
                if s.is_empty() { n.to_string() } else { s.to_string() }
            })
            .collect()
    }

    // --- Traducir ----------------------------------------------------------------

    pub fn translator(&self, source: Source) -> Translator {
        let mut t = Translator::new(OLLAMA, self.set.model.clone(), self.gloss.g.clone()).to(self.lang(), source);
        t.gpu_layers = engine::gpu_layers(self.model().map_or(0, |m| m.size));
        t
    }

    /// El modelo elegido, si está instalado.
    pub fn model(&self) -> Option<&ModelInfo> {
        match &self.ollama {
            Ollama::On(v) => v.iter().find(|m| m.name == self.set.model),
            _ => None,
        }
    }

    pub fn has_model(&self) -> bool {
        self.model().is_some()
    }

    /// Lo que falta para poder traducir los episodios de la lista.
    pub fn missing(&self) -> Vec<Part> {
        let mut v = Vec::new();
        if !self.ffmpeg {
            v.push(Part::Ffmpeg);
        }
        if !self.ollama_there && !matches!(self.ollama, Ollama::On(_)) {
            v.push(Part::Ollama);
        }
        if !matches!(&self.ollama, Ollama::On(m) if !m.is_empty()) && (matches!(self.ollama, Ollama::On(_)) || !self.ollama_there) {
            v.push(Part::Model(SUGGESTED_MODEL.into()));
        }
        if !self.listener && self.eps.iter().any(|e| e.on && e.silent()) {
            v.push(Part::Listener);
        }
        v
    }

    pub fn install(&mut self, parts: Vec<Part>) {
        if self.setup.is_some() || parts.is_empty() {
            return;
        }
        self.setup_errors.retain(|(p, _)| !parts.contains(p));
        let cancel = Arc::new(AtomicBool::new(false));
        self.bus.setup(parts.clone(), OLLAMA.into(), cancel.clone());
        self.setup = Some(Setup { cancel, queue: parts, done: 0, total: 0, unpacking: false });
    }

    pub fn open_ollama(&mut self) {
        if !self.opening {
            self.opening = true;
            self.setup_errors.retain(|(p, _)| *p != Part::Ollama);
            self.bus.open_ollama(OLLAMA.into());
        }
    }

    pub fn import_model(&mut self) {
        let Some(gguf) = self.import.gguf.clone() else { return };
        let cancel = Arc::new(AtomicBool::new(false));
        self.import.busy = Some(cancel.clone());
        self.import.result = None;
        self.import.says.clear();
        self.bus.import_model(gguf, self.import.modelfile.clone(), self.import.name.clone(), cancel);
    }

    /// Episodios marcados a los que les falta algo.
    pub fn pending(&self) -> impl Iterator<Item = &Episode> {
        self.eps.iter().filter(|e| e.on && (e.silent() || (e.ready() && e.done() < e.items.len())))
    }

    pub fn start(&mut self) {
        self.save_glossary();
        let jobs: Vec<Job> = self
            .pending()
            .map(|e| Job {
                id: e.id,
                name: e.name.clone(),
                video: e.film.clone(),
                audio: match &e.stage {
                    Stage::Silent(a) => Some(a.clone()),
                    _ => e.audio.clone(),
                },
                text: e.doc.as_ref().filter(|_| e.ready()).map(|d| (d.format(), e.items.clone())),
                source: e.source,
                // En inglés nada cambia según quién hable: escuchar las voces sería perder el tiempo.
                voices: self.set.voices && self.lang().marks_speaker(),
            })
            .collect();
        if jobs.is_empty() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.run_error = None;
        self.confirm_redo = false;
        self.export = Exporting::default();
        self.run = Some(Run {
            cancel: cancel.clone(),
            queue: jobs.iter().map(|j| j.id).collect(),
            current: None,
            phase: Phase::Starting,
            part: 0.0,
            heard: false,
            started: Instant::now(),
            finished: 0,
            count: jobs.len(),
            last: None,
        });
        self.bus.translate(self.translator(Source::English), jobs, cancel);
    }

    /// Borra la traducción de lo marcado, salvo lo corregido a mano, y empieza de nuevo.
    pub fn redo(&mut self) {
        for e in self.eps.iter_mut().filter(|e| e.on && e.ready()) {
            for i in e.items.iter_mut().filter(|i| !i.edited) {
                (i.target, i.issue) = (None, None);
            }
            e.touch();
        }
        self.review.buf_for = None;
        self.start();
    }

    pub fn retranslate(&mut self, id: Id, pos: usize) {
        let Some(e) = self.ep(id) else { return };
        let (fmt, items, source) = (e.doc.as_ref().unwrap().format(), e.items.clone(), e.source);
        self.review.busy.insert((id, pos));
        self.review.error = None;
        self.bus.retranslate(self.translator(source), id, fmt, items, pos);
    }

    /// Dice si las líneas elegidas las habla una mujer o un hombre, y las corrige al momento.
    pub fn set_voice(&mut self, id: Id, lines: &[usize], v: Voice) {
        let lang = self.lang();
        let Some(e) = self.ep_mut(id) else { return };
        for k in lines {
            if let Some(it) = e.items.get_mut(*k) {
                it.speaker = None;
                anisub_core::pipeline::set_voice(it, lang, v);
            }
        }
        e.touch();
        self.review.buf_for = None;
    }

    pub fn set_speaker(&mut self, id: Id, lines: &[usize], who: Option<String>) {
        let lang = self.lang();
        let voice = who.as_deref().and_then(|w| self.gloss.g.find(w)).and_then(|c| c.voice());
        let Some(e) = self.ep_mut(id) else { return };
        for k in lines {
            if let Some(it) = e.items.get_mut(*k) {
                it.speaker = who.clone();
                if let Some(v) = voice {
                    anisub_core::pipeline::set_voice(it, lang, v);
                }
            }
        }
        e.touch();
        self.review.buf_for = None;
    }

    // --- Exportar ----------------------------------------------------------------

    pub fn exportable(&self) -> impl Iterator<Item = &Episode> {
        self.eps.iter().filter(|e| e.on && e.ready() && e.done() > 0)
    }

    pub fn out_dir(&self, e: &Episode) -> PathBuf {
        self.set.out_dir.clone().unwrap_or_else(|| export::default_dir(&e.path))
    }

    pub fn out_path(&self, e: &Episode) -> PathBuf {
        let srt = e.doc.as_ref().is_some_and(|d| d.ass().is_none());
        let ext = if srt && !self.set.custom_look { "srt" } else { "ass" };
        export::output_path(&e.path, &self.out_dir(e), self.lang(), ext)
    }

    /// Exporta, o pide confirmación si se iban a reemplazar archivos.
    pub fn start_export(&mut self, replace: bool) {
        self.export.result = None;
        let outs: Vec<PathBuf> = self.exportable().map(|e| self.out_path(e)).collect();
        let exist: Vec<PathBuf> = outs.iter().filter(|p| p.exists()).cloned().collect();
        if !replace && !exist.is_empty() {
            self.export.confirm = exist;
            return;
        }
        self.export.confirm.clear();
        let jobs: Vec<_> = self
            .exportable()
            .map(|e| crate::jobs::ExportJob {
                doc: e.doc.clone().unwrap(),
                items: e.items.clone(),
                out: self.out_path(e),
                look: self.set.custom_look.then(|| (self.set.look.clone(), e.look_styles())),
            })
            .collect();
        let pack = (self.set.pack && !jobs.is_empty()).then(|| {
            let series = self.series_name();
            let name = if series.is_empty() { "AniSub".into() } else { series.replace(':', " -") };
            jobs[0].out.with_file_name(format!("{name} - {}", self.lang().label))
        });
        self.export.busy = true;
        self.bus.export(jobs, pack);
    }

    // --- Vista previa --------------------------------------------------------------

    /// Pide el fotograma de una línea; espera a que el usuario deje de mover cosas.
    pub fn want_preview(&mut self, id: Id, pos: usize, look: bool, size: (u32, u32)) {
        if !self.ffmpeg {
            return;
        }
        let look = (look && self.set.custom_look).then(|| self.set.look.clone());
        let Some(e) = self.eps.iter().find(|e| e.id == id) else { return };
        let Some(it) = e.items.get(pos) else { return };
        let mut h = std::hash::DefaultHasher::new();
        (id, it.line, &it.target, size, e.track, &self.set.lang).hash(&mut h);
        if let Some(l) = &look {
            (&l.font, l.size_1080.to_bits(), l.color, e.look_styles()).hash(&mut h);
        }
        let key = h.finish();
        let p = &mut self.preview;
        if p.wanted != key {
            p.wanted = key;
            p.since = Some(Instant::now());
        }
        let wait = Duration::from_millis(if p.tex.is_none() { 0 } else { 180 });
        if p.shown == key || p.flying.is_some() {
            return;
        }
        if let Some(left) = p.since.and_then(|t| wait.checked_sub(t.elapsed())).filter(|d| !d.is_zero()) {
            self.bus.send_later(left);
            return;
        }
        p.flying = Some((key, size));
        let at = (it.start_ms + it.end_ms) / 2;
        let doc = e.doc.clone().unwrap();
        let styles = e.look_styles();
        let ass = doc.preview_ass(&e.items, at, look.as_ref().map(|l| (l, styles.as_slice())));
        let video = e.film.clone().map(|p| (p, at as f64 / 1000.0));
        self.bus.preview(key, video, ass, size);
    }

    // --- Mensajes --------------------------------------------------------------------

    pub fn tick(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            self.handle(ctx, m);
        }
        let sent = single::pending();
        if !sent.is_empty() {
            self.dropped(sent);
        }
        // Con Ollama apagado se vuelve a mirar solo, sin que haya que pulsar nada.
        if matches!(self.ollama, Ollama::Off) {
            if self.last_ping.elapsed() > Duration::from_secs(4) {
                self.last_ping = Instant::now();
                self.bus.list_models(OLLAMA.into());
            }
            ctx.request_repaint_after(Duration::from_secs(4));
        }
        let due = |d: &Option<Instant>, s: u64| d.is_some_and(|t| t.elapsed() > Duration::from_secs(s));
        if due(&self.gloss.dirty, 1) {
            self.save_glossary();
        }
        for e in self.eps.iter_mut().filter(|e| due(&e.dirty, 5)) {
            e.dirty = None;
            let (name, items, lang) = (e.name.clone(), e.items.clone(), Lang::get(&self.set.lang));
            self.bus.spawn(move |_| {
                let _ = store::save(&progress_dir(), &name, lang, &items);
            });
        }
        if self.gloss.dirty.is_some() || self.eps.iter().any(|e| e.dirty.is_some()) {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        self.tend_skins(ctx);
        if self.skins_unsaved() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        self.save_settings();
        let title = match &self.run {
            Some(r) => format!("{:.0} % · {}", r.fraction() * 100.0, self.name()),
            None => self.name().to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// El nombre que el usuario le ha puesto a la app.
    fn name(&self) -> &str {
        Some(self.skins.now.title.trim()).filter(|t| !t.is_empty()).unwrap_or("AniSub")
    }

    fn save_settings(&mut self) {
        if self.set != self.saved {
            self.saved = self.set.clone();
            if let Ok(s) = serde_json::to_string_pretty(&self.set) {
                let _ = export::write(&settings_file(), &s);
            }
        }
    }

    pub fn close(&mut self) {
        if let Some(r) = &self.run {
            r.cancel.store(true, Ordering::Relaxed);
        }
        self.save_glossary();
        self.save_skin();
        self.save_settings();
        for id in self.eps.iter().map(|e| e.id).collect::<Vec<_>>() {
            self.save_progress(id);
        }
    }

    fn handle(&mut self, ctx: &egui::Context, m: Msg) {
        match m {
            Msg::Models(Ok(v)) => {
                if !v.iter().any(|m| m.name == self.set.model) {
                    let best = v.iter().find(|m| m.name == SUGGESTED_MODEL).or(v.first());
                    self.set.model = best.map(|m| m.name.clone()).unwrap_or_default();
                }
                self.ollama = Ollama::On(v);
            }
            Msg::Models(Err(_)) => {
                self.ollama = Ollama::Off;
                self.last_ping = Instant::now();
            }
            Msg::Files(v) => self.dropped(v),
            Msg::GlossaryFile(p) => self.run_error = self.import_glossary(p).err(),
            Msg::OutDir(p) => {
                self.set.out_dir = Some(p);
                self.export = Exporting::default();
            }
            Msg::Read(turn, m) => {
                if turn == self.turn {
                    self.handle(ctx, *m);
                }
            }
            Msg::Tracks(id, info, pick) => {
                let Some(e) = self.eps.iter_mut().find(|e| e.id == id) else { return };
                e.tracks = info.tracks;
                e.track = pick;
                e.audio = anisub_core::media::choose_audio(&info.audio).cloned();
                if let Some(film) = e.film.clone() {
                    self.thumbs.add(id, film, info.duration_secs);
                }
            }
            Msg::Loaded(id, doc, source) => {
                let lang = self.lang();
                if let Some(e) = self.ep_mut(id) {
                    e.source = source;
                    loaded(e, *doc, lang);
                }
            }
            Msg::Silent(id, audio) => {
                if let Some(e) = self.ep_mut(id) {
                    e.stage = Stage::Silent(audio);
                }
            }
            Msg::Unusable(id, why) => {
                if let Some(e) = self.ep_mut(id) {
                    e.stage = Stage::Unusable(why);
                }
            }
            Msg::NeedsFfmpeg(id) => {
                self.ffmpeg = false;
                if let Some(e) = self.ep_mut(id) {
                    e.stage = Stage::NeedsFfmpeg;
                }
            }
            Msg::Setup(step) => {
                if let Some(d) = &mut self.setup {
                    match step {
                        InstallStep::Download { done, total } => (d.done, d.total, d.unpacking) = (done, total, false),
                        InstallStep::Unpack => d.unpacking = true,
                    }
                }
            }
            Msg::SetupDone(part, r) => {
                self.opening &= part != Part::Ollama;
                if let Some(d) = &mut self.setup {
                    d.queue.retain(|p| *p != part);
                    (d.done, d.total, d.unpacking) = (0, 0, false);
                }
                match r {
                    Ok(()) => {
                        if let Part::Model(name) = &part {
                            self.set.model = name.clone();
                        }
                    }
                    Err(e) if !e.is_empty() => self.setup_errors.push((part, e)),
                    Err(_) => {}
                }
                self.look_around();
            }
            Msg::SetupEnded => {
                self.setup = None;
                self.look_around();
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
            }
            Msg::Gguf(p) => {
                self.import.name = engine::model_name(&stem(&p));
                self.import.gguf = Some(p);
                self.import.result = None;
            }
            Msg::Modelfile(p) => self.import.modelfile = Some(p),
            Msg::ImportSays(t) => self.import.says = t,
            Msg::Imported(r) => {
                self.import.busy = None;
                match r {
                    Ok(name) => {
                        // Ollama lo lista con su etiqueta: "mi-modelo:latest".
                        self.set.model = format!("{name}:latest");
                        self.import = Import { result: Some(Ok(name)), ..Default::default() };
                        self.bus.list_models(OLLAMA.into());
                    }
                    Err(e) => self.import.result = (!e.is_empty()).then_some(Err(e)),
                }
            }
            Msg::Art(path, img) => self.got_picture(ctx, path, *img),
            Msg::ArtFailed(e) => self.art_error = Some(e),
            Msg::Dress(d) => self.dressed(ctx, *d),
            Msg::Font(k, name, data) => self.got_font(ctx, k, &name, data),
            Msg::Look(id, path, p) => {
                if let Some(l) = self.skins.looks.get_mut(&id).filter(|l| l.0 == path) {
                    l.1 = Some(skins::Look { tex: crate::art::Shown::new(ctx, "look", p.img), cut: p.cut });
                }
            }
            Msg::Sky(p) => self.set_sky(ctx, &p),
            Msg::Packed(r) => self.skins.note = Some(r),
            Msg::Unpacked(r) => self.unpacked(ctx, r),
            Msg::Phase(id, phase, f) => {
                if let Some(r) = self.run.as_mut().filter(|r| r.current == Some(id)) {
                    r.heard |= phase == Phase::Listening;
                    (r.phase, r.part) = (phase, f);
                }
            }
            Msg::Voices(id, v) => {
                if let Some(e) = self.ep_mut(id) {
                    e.items.iter_mut().zip(v).for_each(|(i, v)| i.voice = v);
                    e.touch();
                }
            }
            Msg::Started(id) => {
                if let Some(r) = &mut self.run {
                    r.current = Some(id);
                    r.queue.retain(|q| *q != id);
                    (r.phase, r.part, r.heard) = (Phase::Starting, 0.0, false);
                }
            }
            Msg::Line(id, pos, d) => {
                let Some(it) = self.ep_mut(id).and_then(|e| {
                    e.touch();
                    e.items.get_mut(pos)
                }) else {
                    return;
                };
                // Lo que se corrigió a mano mientras tanto no se pisa.
                if !it.edited {
                    it.target = d.target;
                    it.issue = d.issue;
                }
                let pair = (it.plain_source(), it.target.clone().unwrap_or_default());
                if self.review.buf_for == Some((id, pos)) {
                    self.review.buf_for = None;
                }
                let part = self.ep(id).map_or(0.0, |e| e.done() as f32 / e.items.len().max(1) as f32);
                if let Some(r) = &mut self.run {
                    r.part = part;
                    r.last = Some(pair);
                }
            }
            Msg::Finished(id) => {
                self.save_progress(id);
                if let Some(r) = &mut self.run {
                    r.finished += 1;
                    (r.phase, r.part, r.heard) = (Phase::Starting, 0.0, false);
                }
            }
            Msg::RunEnded(r) => {
                self.run = None;
                self.run_error = r.err();
                // Parpadea en la barra de tareas si la ventana no está a la vista.
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                    egui::UserAttentionType::Informational,
                ));
            }
            Msg::Retranslated(id, pos, r) => {
                self.review.busy.remove(&(id, pos));
                match r {
                    Ok(d) => {
                        if let Some(e) = self.ep_mut(id) {
                            if let Some(it) = e.items.get_mut(pos).filter(|_| d.target.is_some()) {
                                (it.target, it.issue, it.edited) = (d.target, d.issue, false);
                            }
                            e.touch();
                        }
                        self.review.buf_for = None;
                    }
                    Err(e) => self.review.error = Some(e),
                }
            }
            Msg::Preview(key, r) => {
                let size = self.preview.flying.take().map_or((0, 0), |f| f.1);
                self.preview.shown = key;
                match r {
                    Ok(px) => {
                        let img = egui::ColorImage::from_rgba_unmultiplied([size.0 as usize, size.1 as usize], &px);
                        self.preview.tex = Some(ctx.load_texture("preview", img, egui::TextureOptions::LINEAR));
                        self.preview.error = None;
                    }
                    Err(e) => self.preview.error = Some(e),
                }
            }
            Msg::Thumb(id, px) => {
                let size = [THUMB.0 as usize, THUMB.1 as usize];
                let img = egui::ColorImage::from_rgba_unmultiplied(size, &px);
                if let Some(e) = self.ep_mut(id) {
                    e.thumb = Some(ctx.load_texture("thumb", img, egui::TextureOptions::LINEAR));
                }
            }
            Msg::Fonts(v) => self.fonts = v,
            Msg::Exported(r) => {
                self.export.busy = false;
                self.export.result = Some(r);
            }
        }
    }
}

impl App {
    /// Vuelve a mirar qué hay instalado y despierta a los episodios que esperaban.
    fn look_around(&mut self) {
        self.ffmpeg = Tools::find().is_some();
        self.listener = Listener::find().is_some();
        self.ollama_there = engine::ollama_exe().is_some();
        self.bus.list_models(OLLAMA.into());
        if self.ffmpeg {
            let turn = self.turn();
            for e in self.eps.iter_mut().filter(|e| e.stage == Stage::NeedsFfmpeg) {
                e.stage = Stage::Reading;
                self.intake.add(e.id, e.path.clone(), e.pick.clone(), turn);
            }
        }
    }

    /// Lo que se suelta en la ventana: imágenes del personaje, plantillas o episodios.
    pub fn dropped(&mut self, paths: Vec<PathBuf>) {
        let mut pictures = Vec::new();
        let mut files = Vec::new();
        for p in paths {
            if is_image(&p) {
                pictures.push(p);
                continue;
            }
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(skins::EXT)) {
                self.bus.open_skin(p);
                continue;
            }
            if p.is_dir() {
                let inside: Vec<PathBuf> = std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()).collect();
                if !inside.iter().any(|f| supported(f)) {
                    pictures.extend(inside.into_iter().filter(|f| is_image(f)));
                    continue;
                }
            }
            files.push(p);
        }
        if !pictures.is_empty() {
            pictures.sort_by_cached_key(|p| natural_key(&p.to_string_lossy()));
            self.add_pictures(pictures);
        }
        if !files.is_empty() {
            self.add_files(files);
            self.step = Step::Episodes;
        }
    }
}

fn loaded(e: &mut Episode, doc: Document, lang: &Lang) {
    let usage = doc.ass().map(AssFile::style_usage).unwrap_or_default();
    let spoken: usize = usage.iter().filter(|(n, _)| !AssFile::is_song_style(n)).map(|(_, c)| c).sum();
    e.styles = usage
        .into_iter()
        .map(|(name, lines)| {
            let song = AssFile::is_song_style(&name);
            // El aspecto se aplica al diálogo principal, no a carteles sueltos.
            StyleUse { look: !song && lines * 4 >= spoken, translate: !song, name, lines }
        })
        .collect();
    e.items.clear();
    e.doc = Some(Arc::new(doc));
    e.rebuild();
    e.restored = store::restore(&progress_dir(), &e.name, lang, &mut e.items);
    e.stage = if e.items.is_empty() {
        Stage::Unusable(tr("No encontré diálogo que traducir en este archivo.").into())
    } else {
        Stage::Ready
    };
}

fn supported(p: &Path) -> bool {
    p.extension().is_some_and(|e| {
        ["mkv", "mp4", "ass", "ssa", "srt", "vtt"].iter().any(|x| e.eq_ignore_ascii_case(x))
    })
}

fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn stem_dir(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn read_glossary(p: &Path) -> Option<Glossary> {
    Glossary::from_json(std::fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}')).ok()
}

/// "2x2" antes que "2x10".
fn natural_key(s: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let text = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        let (word, tail) = rest.split_at(text);
        let digits = tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len());
        let (num, tail) = tail.split_at(digits);
        if !word.is_empty() {
            out.push((0, word.to_lowercase()));
        }
        if !num.is_empty() {
            out.push((num.parse().unwrap_or(u64::MAX), String::new()));
        }
        rest = tail;
    }
    out
}

/// Largo en bytes del principio y del final comunes, cortados en un espacio para no
/// partir "2x1" y "2x10" por la mitad.
fn common_affixes(names: &[&str]) -> (usize, usize) {
    let [first, rest @ ..] = names else { return (0, 0) };
    if rest.is_empty() {
        return (0, 0);
    }
    let (mut a, mut z) = (first.len(), first.len());
    for n in rest {
        a = a.min(first.bytes().zip(n.bytes()).take_while(|(x, y)| x == y).count());
        z = z.min(first.bytes().rev().zip(n.bytes().rev()).take_while(|(x, y)| x == y).count());
    }
    let shortest = names.iter().map(|n| n.len()).min().unwrap_or(0);
    let cut_a = first.as_bytes()[..a].iter().rposition(|b| *b == b' ').map_or(0, |p| p + 1);
    let tail = first.len() - z.min(shortest - cut_a);
    let cut_z = first.as_bytes()[tail..].iter().position(|b| *b == b' ').map_or(0, |p| first.len() - tail - p);
    (cut_a, cut_z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orden_natural() {
        let mut v = vec!["Ep 2x10", "Ep 2x2", "ep 2x1", "Ep 1x9"];
        v.sort_by_cached_key(|s| natural_key(s));
        assert_eq!(v, ["Ep 1x9", "ep 2x1", "Ep 2x2", "Ep 2x10"]);
    }

    #[test]
    fn nombres_cortos() {
        let cut = |v: &[&str]| {
            let (a, z) = common_affixes(v);
            v.iter().map(|n| n[a..n.len() - z].trim().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(cut(&["Higurashi - 01 [1080p]", "Higurashi - 02 [1080p]"]), ["01", "02"]);
        assert_eq!(cut(&["Cry 2x1 - Web", "Cry 2x10 - Web"]), ["2x1", "2x10"]);
        assert_eq!(cut(&["Solo uno"]), ["Solo uno"]);
        assert_eq!(cut(&["igual", "igual"]), ["igual", "igual"]);
        assert_eq!(cut(&["ñandú 1", "ñoño 2"]), ["ñandú 1", "ñoño 2"]);
    }
}
