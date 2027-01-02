//! El segundo hilo. Todo lo pesado (ffmpeg, Ollama, disco, diálogos de Windows) corre
//! fuera de la interfaz y le cuenta lo que pasa con mensajes, así nunca se congela.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use anisub_core::i18n::tr;
use anisub_core::listen::{self, Listener};
use anisub_core::media::{self, AudioTrack, Cancelled, InstallStep, MediaInfo, SubTrack, Tools};
use anisub_core::pipeline::{self, Done, Options};
use anisub_core::{engine, export, tf, voice, Document, Format, Glossary, Item, Lang, Look, ModelInfo, Source, Translator, Voice};
use anyhow::{Context as _, Result};
use eframe::egui;

use crate::{art, skins};

pub type Id = u64;

/// Algo que la app necesita y sabe instalar sola.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Part {
    Ffmpeg,
    Ollama,
    Model(String),
    Listener,
}

/// Descarga e instala una pieza.
pub fn install(part: &Part, url: &str, cancel: &AtomicBool, on: &mut dyn FnMut(InstallStep)) -> anyhow::Result<()> {
    match part {
        Part::Ffmpeg => media::install_ffmpeg(&media::data_dir().join("ffmpeg"), cancel, on).map(|_| ()),
        Part::Listener => Listener::install(cancel, on).map(|_| ()),
        Part::Ollama => engine::install_ollama(url, cancel, on),
        Part::Model(name) => Translator::new(url, name.clone(), Glossary::default())
            .pull(cancel, &mut |done, total| on(InstallStep::Download { done, total })),
    }
}

/// En qué está el episodio que se traduce.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    #[default]
    Starting,
    Listening,
    Voices,
    Translating,
}

pub enum Msg {
    Models(Result<Vec<ModelInfo>, String>),
    Files(Vec<PathBuf>),
    GlossaryFile(PathBuf),
    OutDir(PathBuf),
    /// Lo que se va leyendo de un archivo, con el turno en que se pidió: si entretanto cambió el
    /// idioma y se volvió a pedir, lo de antes ya no vale.
    Read(u32, Box<Msg>),
    /// Pistas de un video. Se manda antes de extraer.
    Tracks(Id, MediaInfo, Option<usize>),
    Loaded(Id, Box<Document>, Source),
    /// Sin subtítulos que leer, pero con una pista de audio que escuchar.
    Silent(Id, AudioTrack),
    /// El archivo no se puede usar; el texto explica por qué y qué hacer.
    Unusable(Id, String),
    NeedsFfmpeg(Id),
    Setup(InstallStep),
    SetupDone(Part, Result<(), String>),
    /// Se acabó la lista de cosas por instalar.
    SetupEnded,
    Gguf(PathBuf),
    Modelfile(PathBuf),
    ImportSays(String),
    Imported(Result<String, String>),
    /// Una imagen del personaje, ya copiada a la carpeta de datos.
    Art(PathBuf, Box<art::Picture>),
    ArtFailed(String),
    /// El sombrero y el fondo, repintados.
    Dress(Box<art::Dress>),
    /// Letra para el título (0) o la frase (1): su nombre, y el archivo con la cara que toca.
    Font(usize, String, Option<(Vec<u8>, u32)>),
    /// Miniatura de una plantilla.
    Look(String, PathBuf, Box<art::Picture>),
    Sky(PathBuf),
    /// Una plantilla recién guardada en un archivo, o recién abierta.
    Packed(Result<String, String>),
    Unpacked(Result<String, String>),
    Started(Id),
    Phase(Id, Phase, f32),
    Voices(Id, Vec<Option<Voice>>),
    Line(Id, usize, Done),
    Finished(Id),
    RunEnded(Result<(), String>),
    Retranslated(Id, usize, Result<Done, String>),
    Preview(u64, Result<Vec<u8>, String>),
    Thumb(Id, Vec<u8>),
    Fonts(Vec<String>),
    Exported(Result<Exported, String>),
}

pub struct Exported {
    pub files: Vec<PathBuf>,
    pub pack: Option<PathBuf>,
    pub dir: PathBuf,
}

#[derive(Clone)]
pub struct Bus {
    tx: Sender<Msg>,
    ctx: egui::Context,
    /// Episodios quitados de la lista: las colas se los saltan.
    gone: Arc<Mutex<HashSet<Id>>>,
}

/// `{:#}` junta las causas; los errores internos ya vienen en el idioma de la app.
pub fn say(e: anyhow::Error) -> String {
    let s = format!("{e:#}");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

impl Bus {
    pub fn new(ctx: egui::Context) -> (Bus, Receiver<Msg>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (Bus { tx, ctx, gone: Default::default() }, rx)
    }

    pub fn forget(&self, id: Id) {
        self.gone.lock().unwrap().insert(id);
    }

    fn forgotten(&self, id: Id) -> bool {
        self.gone.lock().unwrap().contains(&id)
    }

    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.ctx.request_repaint();
    }

    /// Vuelve a dibujar dentro de un rato, para revisar algo que estaba en espera.
    pub fn send_later(&self, d: std::time::Duration) {
        self.ctx.request_repaint_after(d);
    }

    pub fn spawn(&self, f: impl FnOnce(&Bus) + Send + 'static) {
        let b = self.clone();
        std::thread::spawn(move || f(&b));
    }

    pub fn list_models(&self, url: String) {
        self.spawn(move |b| {
            let r = Translator::new(url, "", Glossary::default()).chat_models();
            b.send(Msg::Models(r.map_err(say)));
        });
    }

    pub fn list_fonts(&self) {
        self.spawn(|b| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            let mut v: Vec<String> = db
                .faces()
                .filter_map(|f| f.families.first().map(|(n, _)| n.clone()))
                .filter(|n| !n.starts_with(['@', '.']))
                .collect();
            v.sort_by_key(|n| n.to_lowercase());
            v.dedup();
            b.send(Msg::Fonts(v));
        });
    }

    /// Lee una letra instalada en Windows; de sus caras, la más gruesa.
    pub fn load_font(&self, k: usize, name: String) {
        self.spawn(move |b| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            let query = fontdb::Query { families: &[fontdb::Family::Name(&name)], weight: fontdb::Weight::EXTRA_BOLD, ..Default::default() };
            let data = db.query(&query).and_then(|id| db.with_face_data(id, |d, i| (d.to_vec(), i)));
            b.send(Msg::Font(k, name, data));
        });
    }

    pub fn pick_files(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            let d = d
                .set_title(tr("Elige episodios o subtítulos"))
                .add_filter(tr("Video y subtítulos"), &["mkv", "mp4", "ass", "ssa", "srt", "vtt"]);
            if let Some(v) = d.pick_files() {
                b.send(Msg::Files(v));
            }
        });
    }

    pub fn pick_folder_of_episodes(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            if let Some(p) = d.set_title(tr("Elige la carpeta de la serie")).pick_folder() {
                b.send(Msg::Files(vec![p]));
            }
        });
    }

    pub fn pick_glossary(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            if let Some(p) = d.set_title(tr("Elige un glosario")).add_filter(tr("Glosario"), &["json"]).pick_file() {
                b.send(Msg::GlossaryFile(p));
            }
        });
    }

    pub fn pick_out_dir(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            if let Some(p) = d.set_title(tr("¿Dónde guardo los subtítulos?")).pick_folder() {
                b.send(Msg::OutDir(p));
            }
        });
    }

    /// Instala en orden lo que se le pida. Si algo falla, sigue con lo demás que no dependa de ello.
    pub fn setup(&self, parts: Vec<Part>, url: String, cancel: Arc<AtomicBool>) {
        self.spawn(move |b| {
            keep_awake(true);
            let mut no_ollama = false;
            for part in parts {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let mut last = std::time::Instant::now();
                let mut on = |s: InstallStep| {
                    // Diez avisos por segundo bastan para que la barra se vea fluida.
                    if s == InstallStep::Unpack || last.elapsed().as_millis() > 100 {
                        last = std::time::Instant::now();
                        b.send(Msg::Setup(s));
                    }
                };
                let r = if no_ollama && matches!(part, Part::Model(_)) {
                    Err(anyhow::anyhow!(tr("primero hace falta Ollama")))
                } else {
                    install(&part, &url, &cancel, &mut on)
                };
                no_ollama |= part == Part::Ollama && r.is_err();
                let r = match r {
                    Err(e) if e.is::<Cancelled>() => Err(String::new()),
                    r => r.map_err(say),
                };
                b.send(Msg::SetupDone(part, r));
            }
            keep_awake(false);
            b.send(Msg::SetupEnded);
        });
    }

    pub fn open_ollama(&self, url: String) {
        self.spawn(move |b| {
            let r = engine::open(&url);
            b.send(Msg::SetupDone(Part::Ollama, r.map_err(say)));
        });
    }

    pub fn pick_gguf(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            if let Some(p) = d.set_title(tr("Elige tu modelo")).add_filter(tr("Modelo .gguf"), &["gguf"]).pick_file() {
                b.send(Msg::Gguf(p));
            }
        });
    }

    pub fn pick_modelfile(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            // Un Modelfile no suele llevar extensión.
            if let Some(p) = d.set_title(tr("Elige su Modelfile")).add_filter(tr("Todos los archivos"), &["*"]).pick_file() {
                b.send(Msg::Modelfile(p));
            }
        });
    }

    pub fn import_model(&self, gguf: PathBuf, modelfile: Option<PathBuf>, name: String, cancel: Arc<AtomicBool>) {
        self.spawn(move |b| {
            let r = engine::import(&gguf, modelfile.as_deref(), &name, &cancel, &mut |s| b.send(Msg::ImportSays(s.to_string())));
            b.send(Msg::Imported(match r {
                Err(e) if e.is::<Cancelled>() => Err(String::new()),
                r => r.map_err(say),
            }));
        });
    }

    /// Para el personaje. Quien la recibe decide en qué plantilla va.
    pub fn pick_art(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            if let Some(v) = d.set_title(tr("Elige imágenes de tu personaje")).add_filter(tr("Imágenes"), &IMAGES).pick_files() {
                b.send(Msg::Files(v));
            }
        });
    }

    pub fn pick_sky(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            if let Some(p) = d.set_title(tr("Elige una imagen de fondo")).add_filter(tr("Imágenes"), &IMAGES).pick_file() {
                b.send(Msg::Sky(p));
            }
        });
    }

    pub fn dress(&self, colors: [crate::theme::Rgb; 3], sky: skins::Sky, own: Option<PathBuf>) {
        self.spawn(move |b| b.send(Msg::Dress(Box::new(art::dress(colors, &sky, own.as_deref())))));
    }

    pub fn load_look(&self, id: String, p: PathBuf, clear: bool) {
        self.spawn(move |b| {
            if let Ok(img) = art::open(&p, clear) {
                b.send(Msg::Look(id, p, Box::new(img)));
            }
        });
    }

    pub fn pack_skin(&self, d: rfd::FileDialog, id: String, s: skins::Skin) {
        self.spawn(move |b| {
            let name: String = s.name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
            let d = d.set_title(tr("Guardar la plantilla")).add_filter(tr("Plantilla de AniSub"), &[skins::EXT]).set_file_name(format!("{}.{}", name.trim(), skins::EXT));
            if let Some(p) = d.save_file() {
                b.send(Msg::Packed(skins::pack(&id, &s, &p).map(|_| tf!("Guardada en {}", p.display()))));
            }
        });
    }

    pub fn pick_skin(&self, d: rfd::FileDialog) {
        self.spawn(move |b| {
            if let Some(p) = d.set_title(tr("Abrir una plantilla")).add_filter(tr("Plantilla de AniSub"), &[skins::EXT]).pick_file() {
                b.send(Msg::Unpacked(skins::unpack(&p)));
            }
        });
    }

    pub fn open_skin(&self, p: PathBuf) {
        self.spawn(move |b| b.send(Msg::Unpacked(skins::unpack(&p))));
    }

    /// Copia las imágenes a la plantilla: así no faltan si se mueve el original.
    pub fn add_pictures(&self, v: Vec<PathBuf>, skin: String) {
        self.spawn(move |b| {
            for p in v.into_iter().take(art::MOST) {
                let made = art::open(&p, false).and_then(|img| Ok((skins::dir(&skin).join(skins::keep(&skin, &p)?), img)));
                b.send(match made {
                    Ok((to, img)) => Msg::Art(to, Box::new(img)),
                    Err(e) => Msg::ArtFailed(e),
                });
            }
        });
    }

    pub fn load_pictures(&self, v: Vec<(PathBuf, bool)>) {
        self.spawn(move |b| {
            for (p, clear) in v {
                b.send(match art::open(&p, clear) {
                    Ok(img) => Msg::Art(p, Box::new(img)),
                    Err(e) => Msg::ArtFailed(e),
                });
            }
        });
    }

    pub fn retranslate(&self, tr: Translator, id: Id, fmt: Format, items: Vec<Item>, pos: usize) {
        self.spawn(move |b| {
            let r = pipeline::translate_one(&tr, fmt, &items, pos).map_err(say);
            b.send(Msg::Retranslated(id, pos, r));
        });
    }

    pub fn preview(&self, key: u64, video: Option<(PathBuf, f64)>, ass: String, size: (u32, u32)) {
        self.spawn(move |b| {
            let r = Tools::find().context(tr("falta ffmpeg")).and_then(|t| {
                media::render_frame(&t, video.as_ref().map(|(p, s)| (p.as_path(), *s)), &ass, size)
            });
            b.send(Msg::Preview(key, r.map_err(say)));
        });
    }

    pub fn translate(&self, tr: Translator, queue: Vec<Job>, cancel: Arc<AtomicBool>) {
        self.spawn(move |b| {
            keep_awake(true);
            let r = (|| -> Result<()> {
                let mut tr = tr;
                for job in queue {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Cancelled.into());
                    }
                    b.send(Msg::Started(job.id));
                    work(b, &mut tr, job, &cancel)?;
                }
                Ok(())
            })();
            keep_awake(false);
            b.send(Msg::RunEnded(match r {
                Err(e) if e.is::<Cancelled>() => Ok(()),
                r => r.map_err(say),
            }));
        });
    }

    pub fn export(&self, jobs: Vec<ExportJob>, pack: Option<PathBuf>) {
        self.spawn(move |b| {
            let r = (|| {
                let mut files = Vec::new();
                for j in &jobs {
                    let mut doc = (*j.doc).clone();
                    doc.apply(&j.items);
                    let (_, text) = doc.render(j.look.as_ref().map(|(l, s)| (l, s.as_slice())));
                    export::write(&j.out, &text)?;
                    files.push(j.out.clone());
                }
                let pack = pack.map(|base| export::pack(&files, &base)).transpose()?;
                let dir = files.first().and_then(|f| f.parent()).unwrap_or(Path::new("")).to_path_buf();
                Ok(Exported { files, pack, dir })
            })();
            b.send(Msg::Exported(r.map_err(say)));
        });
    }
}

/// Un episodio por traducir.
pub struct Job {
    pub id: Id,
    pub name: String,
    /// El video (o el que acompaña a un subtítulo suelto), para oír las voces.
    pub video: Option<PathBuf>,
    pub audio: Option<AudioTrack>,
    /// `None` = no trae subtítulos: hay que escucharlo.
    pub text: Option<(Format, Vec<Item>)>,
    pub source: Source,
    pub voices: bool,
}

/// Escuchar si hace falta, reconocer las voces y traducir.
fn work(b: &Bus, to: &mut Translator, mut job: Job, cancel: &AtomicBool) -> Result<()> {
    let id = job.id;
    let tools = Tools::find();
    if job.text.is_none() {
        let (Some(tools), Some(video), Some(audio)) = (&tools, &job.video, &job.audio) else {
            anyhow::bail!(tf!("{}: no tiene audio que escuchar", job.name));
        };
        let ear = Listener::find().context(tr("falta instalar el reconocedor de voz"))?;
        b.send(Msg::Phase(id, Phase::Listening, 0.0));
        // Los dos modelos no caben a la vez en una gráfica pequeña.
        engine::unload(&to.base_url, &to.model);
        let (doc, source) = ear
            .transcribe(tools, video, audio, &to.glossary, cancel, &mut |f| b.send(Msg::Phase(id, Phase::Listening, f)))
            .with_context(|| job.name.clone())?;
        let _ = export::write(&heard_file(video, source), &doc.render_raw());
        job.source = source;
        job.text = Some((doc.format(), doc.items(&doc.default_scope())));
        b.send(Msg::Loaded(id, Box::new(doc), source));
    }
    let Some((fmt, mut items)) = job.text else { return Ok(()) };
    if job.voices && items.iter().all(|i| i.voice.is_none()) {
        if let (Some(tools), Some(video), Some(audio)) = (&tools, &job.video, &job.audio) {
            b.send(Msg::Phase(id, Phase::Voices, 0.0));
            // Es una ayuda: si el audio no se puede leer, se traduce igual.
            match voice::decode(tools, video, audio.index, cancel) {
                Ok(pcm) => {
                    let voices = voice::listen(&pcm, &items, cancel);
                    items.iter_mut().zip(&voices).for_each(|(i, v)| i.voice = *v);
                    b.send(Msg::Voices(id, voices));
                }
                Err(e) if e.is::<Cancelled>() => return Err(e),
                Err(_) => {}
            }
        }
    }
    b.send(Msg::Phase(id, Phase::Translating, 0.0));
    to.source = job.source;
    pipeline::translate_items(to, fmt, &items, Options::default(), cancel, &mut |i, d| {
        b.send(Msg::Line(id, i, d));
    })?;
    b.send(Msg::Finished(id));
    Ok(())
}

/// Lo que ya se escuchó de un video se guarda, para no escucharlo dos veces.
fn heard_file(video: &Path, source: Source) -> PathBuf {
    let stem = video.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let size = std::fs::metadata(video).map_or(0, |m| m.len());
    media::data_dir().join("escuchado").join(format!("{stem}.{size:x}.{}.srt", source.english()))
}

fn already_heard(video: &Path) -> Option<(Document, Source)> {
    [Source::Japanese, Source::English, Source::Chinese, Source::Korean, Source::Other]
        .into_iter()
        .find_map(|s| Some((Document::load(&heard_file(video, s)).ok()?.spoken(), s)))
}

/// "Ep 01.srt" junto a "Ep 01.mkv": de ese video salen las voces y los fotogramas.
pub fn companion(sub: &Path) -> Option<PathBuf> {
    let dir = sub.parent()?;
    let stem = sub.file_stem()?.to_string_lossy().into_owned();
    // "Ep 01.en.srt" también es de "Ep 01.mkv".
    let short = stem.rsplit_once('.').map(|(a, _)| a.to_string());
    [Some(stem), short].into_iter().flatten().flat_map(|s| ["mkv", "mp4"].map(|e| dir.join(format!("{s}.{e}")))).find(|p| p.is_file())
}

pub struct ExportJob {
    pub doc: Arc<Document>,
    pub items: Vec<Item>,
    pub out: PathBuf,
    pub look: Option<(Look, Vec<String>)>,
}

pub const THUMB: (u32, u32) = (640, 360);

/// Cola de miniaturas, aparte de la de entrada: los episodios se pueden usar sin esperarlas.
pub struct Thumbs {
    tx: Sender<(Id, PathBuf, f64)>,
}

impl Thumbs {
    pub fn new(bus: Bus) -> Thumbs {
        let (tx, rx) = std::sync::mpsc::channel::<(Id, PathBuf, f64)>();
        std::thread::spawn(move || {
            for (id, path, secs) in rx {
                let Some(tools) = Tools::find().filter(|_| !bus.forgotten(id)) else { continue };
                // Pasado el opening; si la escena es oscura o gris se prueba en otro momento.
                let mut best: Option<(u64, Vec<u8>)> = None;
                for at in [0.35, 0.52, 0.22, 0.68, 0.45] {
                    // Es un adorno: si falla, el episodio se queda con su dibujo.
                    let Ok(px) = media::thumbnail(&tools, &path, secs * at, THUMB) else { break };
                    let (light, vivid) = px.chunks(4).fold((0u64, 0u64), |(l, v), p| {
                        let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
                        (l + hi as u64, v + (hi - lo) as u64)
                    });
                    let n = px.len() as u64 / 4;
                    let (light, vivid) = (light / n, vivid / n);
                    let score = light.min(140) + vivid * 3;
                    if best.as_ref().is_none_or(|b| score > b.0) {
                        best = Some((score, px));
                    }
                    if light > 75 && vivid > 30 {
                        break;
                    }
                }
                if let Some((_, px)) = best {
                    bus.send(Msg::Thumb(id, px));
                }
            }
        });
        Thumbs { tx }
    }

    pub fn add(&self, id: Id, path: PathBuf, secs: f64) {
        let _ = self.tx.send((id, path, secs));
    }
}

/// Cola de entrada: lee pistas y extrae de uno en uno, para no ahogar el disco cuando
/// se suelta una temporada entera.
pub struct Intake {
    tx: Sender<(Id, PathBuf, Pick, Turn)>,
}

/// Cuándo se pidió leer un archivo, y para traducirlo a qué idioma.
#[derive(Clone, Copy)]
pub struct Turn {
    pub number: u32,
    pub to: &'static Lang,
}

/// Qué leer de un video.
#[derive(Clone)]
pub enum Pick {
    /// Que decida la app.
    Auto,
    Track(SubTrack),
    /// Aunque traiga subtítulos, usar el audio.
    Audio(AudioTrack),
}

impl Intake {
    pub fn new(bus: Bus) -> Intake {
        let (tx, rx) = std::sync::mpsc::channel::<(Id, PathBuf, Pick, Turn)>();
        std::thread::spawn(move || {
            for (id, path, track, turn) in rx {
                if bus.forgotten(id) {
                    continue;
                }
                let tell = |m: Msg| bus.send(Msg::Read(turn.number, Box::new(m)));
                if let Err(e) = intake(&tell, id, &path, track, turn.to) {
                    tell(Msg::Unusable(id, say(e)));
                }
            }
        });
        Intake { tx }
    }

    pub fn add(&self, id: Id, path: PathBuf, track: Pick, turn: Turn) {
        let _ = self.tx.send((id, path, track, turn));
    }
}

const IMAGES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

pub fn is_video(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mkv") || e.eq_ignore_ascii_case("mp4"))
}

/// Lee un archivo y decide de qué se parte para traducirlo a `to`. Lo normal son los subtítulos en
/// inglés; para traducir al inglés, los japoneses. Si no los hay, se escucha.
fn intake(tell: &dyn Fn(Msg), id: Id, path: &Path, pick: Pick, to: &'static Lang) -> Result<()> {
    let load = |d: Document, s: Source| tell(Msg::Loaded(id, Box::new(d), s));
    let no = |why: &str| tell(Msg::Unusable(id, why.into()));
    if !is_video(path) {
        if let (Some(v), Some(tools)) = (companion(path), Tools::find()) {
            if let Ok(info) = media::probe(&tools, &v) {
                tell(Msg::Tracks(id, MediaInfo { tracks: Vec::new(), ..info }, None));
            }
        }
        let doc = Document::load(path)?;
        let source = doc.source_for(to);
        if to.is_same(source) {
            no(tr("Este subtítulo ya está en inglés."));
        } else {
            load(doc, source);
        }
        return Ok(());
    }
    let Some(tools) = Tools::find() else {
        tell(Msg::NeedsFfmpeg(id));
        return Ok(());
    };
    match pick {
        Pick::Track(t) => {
            let doc = read_track(&tools, path, &t, id)?;
            let source = Source::from_code(&t.language).unwrap_or_else(|| doc.source_for(to));
            load(doc, source);
            return Ok(());
        }
        Pick::Audio(a) => {
            silent(tell, id, path, a);
            return Ok(());
        }
        Pick::Auto => {}
    }
    let mut info = media::probe(&tools, path)?;
    let (wanted, code) = if to.is_english() { (Source::Japanese, "jpn") } else { (Source::English, "eng") };
    let best = if to.is_english() { media::choose_japanese(&info.tracks) } else { media::choose_english(&info.tracks, false) };
    let mut pick = best.and_then(|t| info.tracks.iter().position(|x| x == t));
    let mut there = to.is_english() && media::full_english(&info.tracks).is_some();
    let mut doc = None;
    if pick.is_none() && !there {
        // Hay videos que no dicen el idioma de sus pistas: se leen y se mira el texto.
        for (k, t) in info.tracks.iter_mut().enumerate().filter(|(_, t)| !t.is_image() && t.language.is_empty()) {
            let Ok(d) = read_track(&tools, path, t, id) else { continue };
            let source = d.language();
            if source == wanted {
                t.language = code.into();
                (pick, doc) = (Some(k), Some(d));
                break;
            } else if to.is_same(source) {
                t.language = "eng".into();
                there = true;
                break;
            }
        }
    }
    let chosen = pick.map(|k| info.tracks[k].clone()).filter(|_| !there);
    let audio = media::choose_audio(&info.audio).cloned();
    let none = info.tracks.is_empty();
    tell(Msg::Tracks(id, info, pick.filter(|_| !there)));
    match (doc, chosen, audio) {
        // Con los suyos en inglés no hace falta traducir; quien quiera puede elegir otra pista.
        _ if there => no(tr("Ya trae subtítulos en inglés. Elige otra pista si quieres rehacerlos.")),
        (Some(d), ..) => load(d, wanted),
        (_, Some(t), _) => load(read_track(&tools, path, &t, id)?, wanted),
        // Sin subtítulos de los que partir: se escucha.
        (_, _, Some(a)) => silent(tell, id, path, a),
        _ if none => no(tr("Este video no trae subtítulos ni sonido.")),
        _ => no(tr("No encontré subtítulos de los que partir. Elige una pista si quieres usarla.")),
    }
    Ok(())
}

fn silent(tell: &dyn Fn(Msg), id: Id, path: &Path, audio: AudioTrack) {
    match already_heard(path) {
        Some((d, s)) => tell(Msg::Loaded(id, Box::new(d), s)),
        None => tell(Msg::Silent(id, audio)),
    }
}

fn read_track(tools: &Tools, path: &Path, track: &SubTrack, id: Id) -> Result<Document> {
    let stem = std::env::temp_dir().join("AniSub").join(format!("{}_{id}", std::process::id()));
    let out = media::extract(tools, path, track, &stem, &AtomicBool::new(false))?;
    let doc = Document::load(&out);
    let _ = std::fs::remove_file(&out);
    doc
}

/// Una temporada tarda horas: evita que Windows suspenda el equipo a mitad.
pub fn keep_awake(on: bool) {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetThreadExecutionState(flags: u32) -> u32;
        }
        const CONTINUOUS: u32 = 0x8000_0000;
        const SYSTEM_REQUIRED: u32 = 0x0000_0001;
        // SAFETY: función de Win32 sin punteros; solo cambia el estado de este hilo.
        unsafe { SetThreadExecutionState(if on { CONTINUOUS | SYSTEM_REQUIRED } else { CONTINUOUS }) };
    }
    #[cfg(not(windows))]
    let _ = on;
}

/// Lo que ocupa instalar el reconocedor de voz.
pub fn listener_size() -> u64 {
    listen::install_size()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    const JA: &str = "1\n00:00:00,100 --> 00:00:00,900\n今の音、聞こえた？何か動いたよ。\n";
    const EN: &str = "1\n00:00:00,100 --> 00:00:00,900\nDid you hear that? I think it was the door.\n";

    /// Qué se decide para ese archivo: de qué idioma se parte, si se escucha, o por qué no sirve.
    fn decide(path: &Path, to: &str) -> String {
        let said = std::sync::Mutex::new(Vec::new());
        let tell = |m: Msg| {
            said.lock().unwrap().push(match m {
                Msg::Loaded(_, _, s) => format!("{s:?}"),
                Msg::Silent(..) => "escuchar".into(),
                Msg::Unusable(_, why) => why,
                Msg::Tracks(..) => return,
                _ => "otra cosa".into(),
            })
        };
        intake(&tell, 1, path, Pick::Auto, Lang::get(to)).unwrap();
        said.into_inner().unwrap().join(" + ")
    }

    #[test]
    fn un_subtitulo_suelto_segun_el_destino() {
        let _turn = crate::in_spanish();
        let dir = std::env::temp_dir().join(format!("anisub_suelto_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (ja, en) = (dir.join("a.srt"), dir.join("b.srt"));
        std::fs::write(&ja, JA).unwrap();
        std::fs::write(&en, EN).unwrap();
        assert_eq!((decide(&ja, "en").as_str(), decide(&ja, "fr").as_str()), ("Japanese", "Japanese"));
        assert_eq!((decide(&en, "en").as_str(), decide(&en, "es-419").as_str()), ("Este subtítulo ya está en inglés.", "English"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Videos de un segundo con distintas pistas. Hace falta ffmpeg; donde no lo hay, no se prueba.
    #[test]
    fn de_que_se_parte_en_un_video() {
        let _turn = crate::in_spanish();
        let Some(tools) = Tools::find() else { return };
        let dir = std::env::temp_dir().join(format!("anisub_pistas_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Cada pista: su texto, su idioma y su título.
        let make = |name: &str, subs: &[(&str, &str, &str)]| {
            let out = dir.join(format!("{name}.mkv"));
            let mut c = Command::new(&tools.ffmpeg);
            c.args(["-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=s=64x36:d=1", "-f", "lavfi", "-i", "sine=d=1"]);
            for (k, s) in subs.iter().enumerate() {
                let f = dir.join(format!("{name}{k}.srt"));
                std::fs::write(&f, s.0).unwrap();
                c.arg("-i").arg(f);
            }
            c.args(["-map", "0:v", "-map", "1:a", "-metadata:s:a:0", "language=jpn"]);
            for (k, s) in subs.iter().enumerate() {
                c.args(["-map", &format!("{}:s", k + 2), &format!("-metadata:s:s:{k}"), &format!("language={}", s.1), &format!("-metadata:s:s:{k}"), &format!("title={}", s.2)]);
            }
            assert!(c.args(["-c:s", "srt"]).arg(&out).status().unwrap().success());
            out
        };
        let already = "Ya trae subtítulos en inglés. Elige otra pista si quieres rehacerlos.";
        for (name, subs, to_en, to_es) in [
            ("japones", vec![(JA, "jpn", "")], "Japanese", "escuchar"),
            ("los dos", vec![(EN, "eng", ""), (JA, "jpn", "")], already, "English"),
            ("japones y carteles", vec![(EN, "eng", "Signs"), (JA, "jpn", "")], "Japanese", "English"),
            ("ingles", vec![(EN, "eng", "Full")], already, "English"),
            ("carteles", vec![(EN, "eng", "Signs & Songs")], "escuchar", "English"),
            ("nada", vec![], "escuchar", "escuchar"),
            ("sin decirlo", vec![(JA, "und", "")], "Japanese", "escuchar"),
            ("ingles sin decirlo", vec![(EN, "und", "")], already, "English"),
            ("otro", vec![(EN, "spa", "")], "escuchar", "escuchar"),
        ] {
            let v = make(name, &subs);
            assert_eq!((decide(&v, "en").as_str(), decide(&v, "es-419").as_str()), (to_en, to_es), "{name}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
