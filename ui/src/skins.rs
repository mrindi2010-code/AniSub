//! Plantillas: el aspecto de la app, con su personaje, sus colores, su fondo y su círculo. Cada una
//! es una carpeta con `plantilla.json` y sus imágenes. Para compartirla se guarda en un solo
//! archivo `.anisub`, que por dentro es un zip.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anisub_core::i18n::{everywhere, mark, tr};
use anisub_core::media::data_dir;
use anisub_core::tf;
use serde::{Deserialize, Serialize};

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use eframe::egui;

use crate::app::App;
use crate::circle::Circle;
use crate::layers::{self, Layer, Scene};
use crate::art::{is_image, Dress, Picture, MOST};
use crate::theme::{hsl, pal, Palette, Rgb, EXPLOSION};

pub const EXT: &str = "anisub";
const CARD: &str = "plantilla.json";
/// Lo que ocupa como mucho cada imagen de un archivo compartido.
const BIG: u64 = 40 << 20;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sky {
    /// Los de la app se tiñen con los colores de la plantilla.
    #[default]
    Dusk,
    Valley,
    Clouds,
    Branches,
    Forest,
    Plain,
    /// Una imagen de la carpeta de la plantilla.
    Own(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skin {
    pub name: String,
    /// Principal, detalles y fondo.
    pub colors: [Rgb; 3],
    #[serde(deserialize_with = "lenient")]
    pub sky: Sky,
    #[serde(deserialize_with = "lenient")]
    pub circle: Circle,
    /// Las dos líneas de la bienvenida.
    pub motto: [String; 2],
    /// Archivos de su carpeta. La primera es la principal.
    pub pictures: Vec<String>,
    /// Las que van sin su fondo liso.
    pub clear: Vec<String>,
    /// El nombre junto al icono, y su letra. Sin letra elegida, la de la app.
    pub title: String,
    pub title_font: String,
    pub title_size: f32,
    /// Lado del icono junto al título.
    pub icon_size: f32,
    pub motto_font: String,
    /// Tamaño de la frase, sobre el normal.
    pub motto_size: f32,
    /// Las escenas que ha colocado el usuario. Las demás las coloca la app.
    #[serde(deserialize_with = "lenient")]
    pub scenes: BTreeMap<Scene, Vec<Layer>>,
}

pub const TITLE_SIZE: f32 = 20.0;
pub const ICON_SIZE: f32 = 42.0;

impl Default for Skin {
    fn default() -> Self {
        Skin {
            name: tr("Mi plantilla").into(),
            colors: EXPLOSION,
            sky: Sky::Dusk,
            circle: Circle::Star,
            motto: FACTORY[0].motto.map(|m| tr(m).into()),
            pictures: Vec::new(),
            clear: Vec::new(),
            title: "AniSub".into(),
            title_font: String::new(),
            title_size: TITLE_SIZE,
            icon_size: ICON_SIZE,
            motto_font: String::new(),
            motto_size: 1.0,
            scenes: BTreeMap::new(),
        }
    }
}

impl Skin {
    /// Quita lo que nombre imágenes que ya no están.
    fn forget_missing(&mut self) {
        let Skin { pictures, clear, scenes, .. } = self;
        clear.retain(|p| pictures.contains(p));
        scenes.values_mut().for_each(|v| v.retain(|l| l.picture().is_none_or(|p| pictures.iter().any(|q| q == p))));
    }

    pub fn palette(&self) -> Palette {
        Palette::new(self.colors, self.circle)
    }
}

/// Un valor que esta versión no conozca no impide abrir la plantilla.
fn lenient<'d, D: serde::Deserializer<'d>, T: Default + serde::de::DeserializeOwned>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

struct Made {
    id: &'static str,
    name: &'static str,
    /// Con quién va bien. Solo es una idea: la imagen la pone el usuario.
    suits: &'static str,
    colors: [Rgb; 3],
    circle: Circle,
    sky: Sky,
    motto: [&'static str; 2],
}

/// No se tocan: al cambiar una se crea la copia del usuario.
const FACTORY: [Made; 8] = [
    Made { id: "fabrica/explosion", name: mark("Explosión"), suits: "Megumin", colors: EXPLOSION, circle: Circle::Star, sky: Sky::Dusk, motto: [mark("Tu anime,"), mark("en tu idioma")] },
    Made { id: "fabrica/grimorio", name: mark("Grimorio"), suits: "Frieren", colors: [[0x3A, 0x86, 0xDB], [0xBF, 0xE3, 0xF5], [0x0D, 0x12, 0x1B]], circle: Circle::Flower, sky: Sky::Valley, motto: [mark("Un hechizo"), mark("para entenderlo")] },
    Made { id: "fabrica/aura", name: mark("Aura"), suits: "Goku", colors: [[0xF2, 0x9B, 0x14], [0xFF, 0xE4, 0x7A], [0x16, 0x11, 0x0B]], circle: Circle::Aura, sky: Sky::Clouds, motto: [mark("Traduce"), mark("al máximo")] },
    Made { id: "fabrica/torbellino", name: mark("Torbellino"), suits: "Naruto", colors: [[0xEE, 0x62, 0x1F], [0x7C, 0xC0, 0xF5], [0x0F, 0x12, 0x1A]], circle: Circle::Swirl, sky: Sky::Clouds, motto: [mark("No me rindo"), mark("ni con el japonés")] },
    Made { id: "fabrica/llamarada", name: mark("Llamarada"), suits: "Flare", colors: [[0xE2, 0x3F, 0x86], [0xFF, 0xB2, 0x6B], [0x17, 0x0E, 0x14]], circle: Circle::Flame, sky: Sky::Dusk, motto: [mark("Tu anime,"), mark("con fuego")] },
    Made { id: "fabrica/sakura", name: mark("Sakura"), suits: "", colors: [[0xE5, 0x6F, 0x9E], [0xFF, 0xD3, 0xDF], [0x18, 0x11, 0x17]], circle: Circle::Petals, sky: Sky::Branches, motto: [mark("Tu anime,"), mark("en flor")] },
    Made { id: "fabrica/medianoche", name: mark("Medianoche"), suits: "", colors: [[0x86, 0x5C, 0xEB], [0xF0, 0xCF, 0x9A], [0x11, 0x0F, 0x1C]], circle: Circle::Moon, sky: Sky::Valley, motto: [mark("Un episodio más"), mark("y a dormir")] },
    Made { id: "fabrica/bosque", name: mark("Bosque"), suits: "", colors: [[0x35, 0x9A, 0x58], [0xE3, 0xDC, 0x7C], [0x0D, 0x14, 0x10]], circle: Circle::Vine, sky: Sky::Forest, motto: [mark("Tu anime,"), mark("en calma")] },
];

pub const FIRST: &str = FACTORY[0].id;

pub fn factory() -> Vec<(String, Skin)> {
    FACTORY
        .iter()
        .map(|m| {
            let s = Skin { name: tr(m.name).into(), colors: m.colors, circle: m.circle, sky: m.sky.clone(), motto: m.motto.map(|l| tr(l).into()), ..Default::default() };
            (m.id.to_string(), s)
        })
        .collect()
}

/// Si la frase es una de las de fábrica, esa misma en el idioma de la app. La que haya escrito el
/// usuario se queda como está.
fn motto_here(now: &[String; 2]) -> Option<[String; 2]> {
    let same = |m: &&Made| everywhere(m.motto[0]).zip(everywhere(m.motto[1])).any(|(a, b)| now[0] == a && now[1] == b);
    FACTORY.iter().find(same).map(|m| m.motto.map(|l| tr(l).into()))
}

/// Personaje con el que va bien una de fábrica.
pub fn suits(id: &str) -> Option<&'static str> {
    FACTORY.iter().find(|m| m.id == id).map(|m| m.suits).filter(|s| !s.is_empty())
}

pub fn is_factory(id: &str) -> bool {
    id.starts_with("fabrica/")
}

pub fn root() -> PathBuf {
    data_dir().join("plantillas")
}

pub fn dir(id: &str) -> PathBuf {
    root().join(id)
}

/// Las del usuario, por orden alfabético.
pub fn own() -> Vec<(String, Skin)> {
    let mut v: Vec<(String, Skin)> = std::fs::read_dir(root())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), read(&e.path().join(CARD))?)))
        .collect();
    v.sort_by_cached_key(|(id, s)| (s.name.to_lowercase(), id.clone()));
    v
}

fn read(card: &Path) -> Option<Skin> {
    parse(&std::fs::read_to_string(card).ok()?)
}

/// Solo nombres de archivo sueltos: una plantilla ajena no puede señalar fuera de su carpeta.
fn parse(text: &str) -> Option<Skin> {
    let mut s: Skin = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    s.pictures.retain(|p| loose(p));
    s.pictures.truncate(MOST);
    if matches!(&s.sky, Sky::Own(p) if !loose(p)) {
        s.sky = Sky::Dusk;
    }
    s.name = s.name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    if s.name.is_empty() {
        s.name = tr("Sin nombre").into();
    }
    let short = |m: &str, n: usize| -> String { m.chars().filter(|c| !c.is_control()).take(n).collect() };
    s.motto = s.motto.map(|m| short(&m, 24));
    (s.title, s.title_font, s.motto_font) = (short(&s.title, 24), short(&s.title_font, 80), short(&s.motto_font, 80));
    let size = |v: f32, a: f32, b: f32, or: f32| if v.is_finite() { v.clamp(a, b) } else { or };
    (s.title_size, s.motto_size) = (size(s.title_size, 12.0, 60.0, TITLE_SIZE), size(s.motto_size, 0.5, 1.6, 1.0));
    s.icon_size = size(s.icon_size, 24.0, 120.0, ICON_SIZE);
    s.forget_missing();
    for v in s.scenes.values_mut() {
        v.truncate(24);
        v.iter_mut().for_each(Layer::tame);
    }
    Some(s)
}

fn loose(name: &str) -> bool {
    Path::new(name).file_name().is_some_and(|f| f == name) && !name.contains(['/', '\\', ':']) && is_image(Path::new(name))
}

pub fn save(id: &str, s: &Skin) -> Result<(), String> {
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    anisub_core::export::write(&dir(id).join(CARD), &text).map_err(|e| tf!("No pude guardar la plantilla: {}", e))
}

/// Carpeta libre con ese nombre, sin letras que Windows no admite.
fn free(name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { ' ' }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = if clean.is_empty() || clean == "fabrica" { "plantilla".to_string() } else { clean };
    (1..).map(|n| if n == 1 { clean.clone() } else { format!("{clean} {n}") }).find(|id| !dir(id).exists()).unwrap()
}

/// Crea una plantilla con esos datos. Las imágenes se copian de la carpeta de `from`.
pub fn create(s: &Skin, from: Option<&str>) -> Result<String, String> {
    let id = free(&s.name);
    let to = dir(&id);
    std::fs::create_dir_all(&to).map_err(|e| tf!("No pude crear la plantilla: {}", e))?;
    if let Some(from) = from.filter(|f| !is_factory(f)) {
        for name in files(s) {
            let _ = std::fs::copy(dir(from).join(&name), to.join(&name));
        }
    }
    save(&id, s)?;
    Ok(id)
}

fn files(s: &Skin) -> Vec<String> {
    let mut v = s.pictures.clone();
    if let Sky::Own(p) = &s.sky {
        v.push(p.clone());
    }
    v
}

/// Borra una plantilla del usuario con todo lo suyo.
pub fn remove(id: &str) {
    if !is_factory(id) && !id.is_empty() && dir(id).join(CARD).is_file() {
        let _ = std::fs::remove_dir_all(dir(id));
    }
}

/// Copia una imagen a la carpeta de la plantilla y devuelve su nombre allí.
pub fn keep(id: &str, picture: &Path) -> Result<String, String> {
    let (to, name) = (dir(id), picture.file_name().unwrap_or_default().to_string_lossy().into_owned());
    let name = (1..).map(|n| if n == 1 { name.clone() } else { format!("{n} {name}") }).find(|n| !to.join(n).exists()).unwrap();
    std::fs::create_dir_all(&to).and_then(|_| std::fs::copy(picture, to.join(&name))).map_err(|e| tf!("No pude guardar la imagen: {}", e))?;
    Ok(name)
}

/// Guarda la plantilla en un `.anisub`, con sus imágenes dentro.
pub fn pack(id: &str, s: &Skin, to: &Path) -> Result<(), String> {
    let err = |e: &dyn std::fmt::Display| tf!("No pude guardar el archivo: {}", e);
    let tmp = to.with_extension("anisub.part");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&tmp).map_err(|e| err(&e))?);
    let small = zip::write::SimpleFileOptions::default();
    // Un .png o un .jpg ya viene comprimido.
    let raw = small.compression_method(zip::CompressionMethod::Stored);
    let r = (|| -> Result<(), Box<dyn std::error::Error>> {
        z.start_file(CARD, small)?;
        z.write_all(serde_json::to_string_pretty(s)?.as_bytes())?;
        for name in files(s) {
            z.start_file(name.as_str(), raw)?;
            z.write_all(&std::fs::read(dir(id).join(&name))?)?;
        }
        z.finish()?;
        std::fs::rename(&tmp, to)?;
        Ok(())
    })();
    r.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        err(&e)
    })
}

/// Abre un `.anisub` y lo añade a las plantillas del usuario. Viene de fuera: solo se sacan las
/// imágenes que nombra, cada una con un tamaño razonable y que de verdad sean imágenes.
pub fn unpack(from: &Path) -> Result<String, String> {
    let bad = || tr("Ese archivo no es una plantilla de AniSub, o está dañado.");
    let mut z = zip::ZipArchive::new(std::fs::File::open(from).map_err(|e| tf!("No pude abrir el archivo: {}", e))?).map_err(|_| bad())?;
    let mut text = String::new();
    z.by_name(CARD).map_err(|_| bad())?.take(64 << 10).read_to_string(&mut text).map_err(|_| bad())?;
    let mut s = parse(&text).ok_or_else(bad)?;
    let mut got = Vec::new();
    for name in files(&s) {
        let Ok(f) = z.by_name(&name) else { continue };
        let mut bytes = Vec::new();
        if f.take(BIG + 1).read_to_end(&mut bytes).is_ok() && bytes.len() as u64 <= BIG && crate::art::valid(&bytes) {
            got.push((name, bytes));
        }
    }
    let have = |n: &String| got.iter().any(|(g, _)| g == n);
    s.pictures.retain(have);
    s.forget_missing();
    if matches!(&s.sky, Sky::Own(n) if !have(n)) {
        s.sky = Sky::Dusk;
    }
    let id = create(&s, None)?;
    for (name, bytes) in got {
        std::fs::write(dir(&id).join(name), bytes).map_err(|e| tf!("No pude guardar la imagen: {}", e))?;
    }
    Ok(id)
}

/// Propuestas de principal, detalles y fondo sacadas de una imagen: hasta tres, de la que más se
/// ve a la que menos. Los tonos se agrupan como los nombra el ojo.
pub fn from_image(pixels: impl Iterator<Item = Rgb>) -> Vec<[Rgb; 3]> {
    // Dónde acaba cada grupo: rojo, naranja, amarillo, verde, celeste, azul, violeta, rosa.
    const ENDS: [f32; 8] = [14.0, 40.0, 65.0, 165.0, 200.0, 255.0, 290.0, 340.0];
    let mut heap = [(0.0f32, [0.0f32; 3]); 8];
    for c in pixels {
        let (h, s, l) = hsl(c);
        // Ni grises, ni casi negro, ni casi blanco.
        let vivid = s * (1.0 - (2.0 * l - 1.0).abs());
        if vivid < 0.18 {
            continue;
        }
        // La piel y el pelo castaño abundan en cualquier personaje y no lo distinguen.
        let common = match (14.0..62.0).contains(&h) {
            true if l > 0.55 => 0.12,
            true if s < 0.75 || l < 0.35 || h > 28.0 => 0.25,
            true => 0.8,
            false => 1.0,
        };
        let w = vivid * vivid * common;
        let k = ENDS.iter().position(|e| h < *e).unwrap_or(0);
        heap[k].0 += w;
        (0..3).for_each(|i| heap[k].1[i] += c[i] as f32 * w);
    }
    let total: f32 = heap.iter().map(|h| h.0).sum();
    if total < 1.0 {
        return Vec::new();
    }
    heap.sort_by(|a, b| b.0.total_cmp(&a.0));
    let tones: Vec<(f32, f32, f32)> = heap.iter().filter(|h| h.0 > total * 0.05).map(|h| hsl(h.1.map(|v| (v / h.0) as u8))).collect();
    let from = crate::theme::from_hsl;
    (0..tones.len().min(3))
        .map(|k| {
            let (h, s, l) = tones[k];
            // Con un solo tono, el detalle es un dorado si es cálido, o su vecino si no.
            let warm = !(75.0..315.0).contains(&h);
            let (h2, s2) = tones.iter().enumerate().find(|(i, _)| *i != k).map_or((if warm { 43.0 } else { h - 35.0 }, 0.74), |(_, t)| (t.0, t.1));
            [from(h, s.max(0.5), l.clamp(0.45, 0.62)), from(h2, s2.clamp(0.45, 0.85), 0.72), from(h, 0.16, 0.07)]
        })
        .collect()
}

/// Miniatura de una plantilla: su imagen principal.
pub struct Look {
    pub tex: crate::art::Shown,
    pub cut: bool,
}

/// Con qué está pintado el arte de la app. Si no coincide con la plantilla, hay que repintarlo.
type Paint = ([Rgb; 3], Sky, String);

/// Las plantillas y la que está puesta.
pub struct Wardrobe {
    pub all: Vec<(String, Skin)>,
    pub id: String,
    pub now: Skin,
    /// Miniaturas por plantilla; `None` mientras se cargan.
    pub looks: HashMap<String, (PathBuf, Option<Look>)>,
    pub note: Option<Result<String, String>>,
    /// Pide confirmar antes de borrar.
    pub confirm: bool,
    /// Está abierto el editor.
    pub editing: bool,
    /// La escena que se está editando, y la capa elegida.
    pub scene: Scene,
    pub pick: Option<usize>,
    pub cropping: bool,
    /// Lo agarrado con el ratón: qué tira, y de dónde.
    pub grab: Option<crate::views::Grab>,
    past: Vec<Skin>,
    last: Option<Instant>,
    /// Letras ya pedidas para el título y la frase.
    fonts: [String; 2],
    icon_due: bool,
    /// Los accesos directos se cambian cuando el icono lleva un rato quieto.
    links_due: Option<Instant>,
    dirty: Option<Instant>,
    painted: Paint,
    painting: bool,
}

impl Wardrobe {
    pub fn new(id: &str) -> Wardrobe {
        let all = own();
        let mut found = all.iter().cloned().chain(factory()).find(|(i, _)| i == id).unwrap_or_else(|| factory().remove(0));
        if let Some(m) = motto_here(&found.1.motto) {
            found.1.motto = m;
        }
        Wardrobe {
            all,
            id: found.0,
            now: found.1,
            looks: HashMap::new(),
            note: None,
            confirm: false,
            editing: false,
            scene: Scene::Cover,
            pick: None,
            cropping: false,
            grab: None,
            past: Vec::new(),
            last: None,
            fonts: Default::default(),
            icon_due: true,
            links_due: None,
            dirty: None,
            painted: (EXPLOSION, Sky::Dusk, String::new()),
            painting: false,
        }
    }

    pub fn is_own(&self) -> bool {
        !is_factory(&self.id)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Imágenes que hay que cargar, y si van sin fondo.
    fn load_list(&self) -> Vec<(PathBuf, bool)> {
        self.now.pictures.iter().map(|p| (dir(&self.id).join(p), self.now.clear.contains(p))).collect()
    }

    /// Rutas de las imágenes, en su orden.
    pub fn order(&self) -> Vec<PathBuf> {
        self.now.pictures.iter().map(|p| dir(&self.id).join(p)).collect()
    }

    fn touch(&mut self) {
        self.dirty.get_or_insert_with(Instant::now);
        if let Some(e) = self.all.iter_mut().find(|e| e.0 == self.id) {
            e.1 = self.now.clone();
        }
    }

    fn save(&mut self) {
        if self.dirty.take().is_some() && self.is_own() {
            if let Err(e) = save(&self.id, &self.now) {
                self.note = Some(Err(e));
            }
        }
    }
}

/// La imagen que se puso antes de que hubiera plantillas pasa a ser la primera del usuario.
pub fn adopt(pictures: &[PathBuf]) -> Option<String> {
    let first = pictures.iter().find(|p| p.is_file())?;
    let id = create(&Skin { name: name_from(first), ..Default::default() }, None).ok()?;
    let mut s = read(&dir(&id).join(CARD))?;
    for p in pictures {
        if let Ok(name) = keep(&id, p) {
            s.pictures.push(name);
        }
    }
    save(&id, &s).ok()?;
    // Las copias viejas eran de la app y ya están en su sitio nuevo.
    let old = data_dir().join("imagenes");
    pictures.iter().filter(|p| p.parent() == Some(old.as_path())).for_each(|p| drop(std::fs::remove_file(p)));
    let _ = std::fs::remove_dir(old);
    Some(id)
}

/// "megumin.png" da "Megumin"; "IMG_2041.jpg" no dice nada.
fn name_from(p: &Path) -> String {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().replace(['_', '-'], " ");
    let stem = stem.split_whitespace().collect::<Vec<_>>().join(" ");
    let letters = stem.chars().filter(|c| c.is_alphabetic()).count();
    if stem.chars().any(|c| c.is_ascii_digit()) || !(3..=24).contains(&letters) {
        return Skin::default().name;
    }
    let mut c = stem.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

impl App {
    /// Se pone una plantilla.
    pub fn wear(&mut self, ctx: &egui::Context, id: &str) {
        self.skins.save();
        let (looks, note) = (std::mem::take(&mut self.skins.looks), self.skins.note.take());
        let (painted, painting) = (self.skins.painted.clone(), self.skins.painting);
        let (scene, fonts) = (self.skins.scene, self.skins.fonts.clone());
        self.skins = Wardrobe { looks, note, painted, painting, scene, fonts, ..Wardrobe::new(id) };
        self.set.skin = self.skins.id.clone();
        self.art_error = None;
        let order = self.skins.order();
        if order.is_empty() {
            self.art.keep(&order);
        }
        self.bus.load_pictures(self.skins.load_list());
        self.recolor(ctx);
    }

    /// Cambia el idioma de la app. Lo que la plantilla puesta trae escrito de fábrica cambia con él.
    pub fn speak(&mut self, code: &str) {
        anisub_core::i18n::set(code);
        self.set.speech = code.into();
        if let Some((_, s)) = factory().into_iter().find(|(id, _)| *id == self.skins.id) {
            self.skins.now.name = s.name;
        }
        if let Some(m) = motto_here(&self.skins.now.motto) {
            self.skins.now.motto = m;
        }
        self.skins.note = None;
    }

    fn recolor(&mut self, ctx: &egui::Context) {
        let p = self.skins.now.palette();
        if p != pal() {
            crate::theme::wear(ctx, p);
            crate::tint_title();
            ctx.request_repaint();
        }
    }

    /// Guarda los cambios hechos a la plantilla puesta. Si es de fábrica, en una copia.
    pub fn alter(&mut self, ctx: &egui::Context, mut new: Skin) {
        if new == self.skins.now {
            return;
        }
        if !self.skins.is_own() {
            if new.name == self.skins.now.name {
                new.name = tf!("Mi {}", new.name);
            }
            if !self.begin(&new, None) {
                return;
            }
        }
        // Arrastrar algo son cien cambios seguidos y un solo paso atrás.
        if self.skins.last.is_none_or(|t| t.elapsed().as_millis() > 600) {
            let old = self.skins.now.clone();
            self.skins.past.push(old);
            if self.skins.past.len() > 60 {
                self.skins.past.remove(0);
            }
        }
        self.skins.last = Some(Instant::now());
        self.put_on(ctx, new);
    }

    fn put_on(&mut self, ctx: &egui::Context, new: Skin) {
        let clear = new.clear != self.skins.now.clear;
        self.skins.now = new;
        self.skins.touch();
        self.skins.icon_due = true;
        self.recolor(ctx);
        if clear {
            self.bus.load_pictures(self.skins.load_list());
        }
    }

    /// Un paso atrás. Las imágenes añadidas o quitadas se quedan como están.
    pub fn undo(&mut self, ctx: &egui::Context) {
        if let Some(mut old) = self.skins.past.pop() {
            old.pictures = self.skins.now.pictures.clone();
            old.forget_missing();
            self.skins.last = None;
            self.skins.pick = None;
            self.skins.cropping = false;
            self.put_on(ctx, old);
        }
    }

    /// Las capas de una escena, a ese tamaño: las del usuario o, si no, las de la app.
    pub fn layers(&self, scene: Scene, size: egui::Vec2, pose: crate::art::Pose) -> Vec<Layer> {
        match self.skins.now.scenes.get(&scene) {
            Some(v) => v.clone(),
            None => layers::auto(scene, &self.art, size, pose),
        }
    }

    /// Crea una plantilla y la deja puesta, sin volver a cargar nada.
    fn begin(&mut self, s: &Skin, from: Option<&str>) -> bool {
        self.skins.save();
        match create(s, from) {
            Ok(id) => {
                self.skins.all = own();
                self.skins.now = s.clone();
                self.skins.id = id.clone();
                self.set.skin = id;
                true
            }
            Err(e) => {
                self.skins.note = Some(Err(e));
                false
            }
        }
    }

    pub fn new_skin(&mut self, ctx: &egui::Context, s: &Skin, from: Option<&str>) {
        if self.begin(s, from) {
            let id = self.skins.id.clone();
            self.wear(ctx, &id);
            self.skins.editing = true;
        }
    }

    pub fn delete_skin(&mut self, ctx: &egui::Context) {
        let id = self.skins.id.clone();
        self.skins.dirty = None;
        remove(&id);
        self.skins.looks.remove(&id);
        let next = own().first().map_or(FIRST.to_string(), |e| e.0.clone());
        self.wear(ctx, &next);
    }

    /// Imágenes para el personaje. Una plantilla de fábrica no se toca: se empieza otra.
    pub fn add_pictures(&mut self, v: Vec<PathBuf>) {
        let Some(first) = v.first() else { return };
        if !self.skins.is_own() {
            let s = Skin { name: name_from(first), ..self.skins.now.clone() };
            if !self.begin(&s, None) {
                return;
            }
        }
        self.bus.add_pictures(v, self.skins.id.clone());
    }

    pub fn got_picture(&mut self, ctx: &egui::Context, path: PathBuf, img: Picture) {
        self.art_error = None;
        let here = path.parent() == Some(dir(&self.skins.id).as_path());
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !here {
            // Se cambió de plantilla mientras se copiaba: la imagen es de la otra.
            if let Some((id, s)) = self.skins.all.iter_mut().find(|e| path.parent() == Some(dir(&e.0).as_path())) {
                if !s.pictures.contains(&name) && s.pictures.len() < MOST {
                    s.pictures.push(name);
                    let _ = save(id, s);
                }
            }
            return;
        }
        if !self.skins.now.pictures.contains(&name) {
            if self.skins.now.pictures.len() >= MOST {
                self.art_error = Some(tf!("Caben {} imágenes. Quita alguna para poner otra.", MOST));
                let _ = std::fs::remove_file(&path);
                return;
            }
            self.skins.now.pictures.push(name);
            self.skins.touch();
        }
        self.art.put(ctx, path, img, &self.skins.order());
        self.skins.icon_due = true;
    }

    /// Quita una imagen del personaje, y la copia que la app guardó de ella.
    pub fn drop_picture(&mut self, path: &Path) {
        if self.skins.is_own() && path.parent() == Some(dir(&self.skins.id).as_path()) {
            self.skins.now.pictures.retain(|p| path.file_name().is_none_or(|f| f != p.as_str()));
            self.skins.now.forget_missing();
            self.skins.pick = None;
            self.skins.touch();
            let _ = std::fs::remove_file(path);
            self.art.keep(&self.skins.order());
            self.skins.icon_due = true;
        }
    }

    /// Hace principal una imagen: es la de la portada y el logo.
    pub fn lead_picture(&mut self, path: &Path) {
        if let Some(k) = self.skins.order().iter().position(|p| p == path) {
            self.skins.now.pictures[..=k].rotate_right(1);
            self.skins.touch();
            self.art.keep(&self.skins.order());
            self.skins.icon_due = true;
        }
    }

    pub fn set_sky(&mut self, ctx: &egui::Context, picture: &Path) {
        if !self.skins.is_own() {
            let s = Skin { name: tf!("Mi {}", self.skins.now.name), ..self.skins.now.clone() };
            if !self.begin(&s, None) {
                return;
            }
        }
        match std::fs::read(picture).map_err(|e| e.to_string()).and_then(|b| if crate::art::valid(&b) { keep(&self.skins.id, picture) } else { Err(tr("Esa imagen no se puede abrir.").into()) }) {
            Ok(name) => self.alter(ctx, Skin { sky: Sky::Own(name), ..self.skins.now.clone() }),
            Err(e) => self.skins.note = Some(Err(e)),
        }
    }

    /// Repinta el arte de la app cuando cambian los colores, y carga las miniaturas que falten.
    pub fn tend_skins(&mut self, ctx: &egui::Context) {
        let sky_dir = if matches!(self.skins.now.sky, Sky::Own(_)) { self.skins.id.clone() } else { String::new() };
        let want: Paint = (self.skins.now.colors, self.skins.now.sky.clone(), sky_dir);
        if !self.skins.painting && want != self.skins.painted {
            self.skins.painting = true;
            self.skins.painted = want.clone();
            let own = match &want.1 {
                Sky::Own(n) => Some(dir(&want.2).join(n)),
                _ => None,
            };
            self.bus.dress(want.0, want.1, own);
        }
        // Al volver a la ventana se pone otra vez: al arrancar, la librería pone el suyo después.
        if ctx.input(|i| i.events.contains(&egui::Event::WindowFocused(true))) {
            self.skins.icon_due = true;
        }
        if self.skins.icon_due && !ctx.input(|i| i.pointer.any_down()) {
            self.skins.icon_due = false;
            crate::shell::window_icon(crate::window(), &self.icon(256));
            self.skins.links_due = Some(Instant::now());
        }
        if self.skins.links_due.is_some_and(|t| t.elapsed().as_millis() > 1500) {
            self.skins.links_due = None;
            let img = self.icon(512);
            self.bus.spawn(move |_| crate::shell::update_links(&img));
        } else if self.skins.links_due.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(1600));
        }
        for (k, want) in [self.skins.now.title_font.clone(), self.skins.now.motto_font.clone()].into_iter().enumerate() {
            if self.skins.fonts[k] != want {
                self.skins.fonts[k] = want.clone();
                if want.is_empty() {
                    crate::theme::letter(ctx, k, None);
                } else {
                    self.bus.load_font(k, want);
                }
            }
        }
        let need: Vec<(String, PathBuf, bool)> = self
            .skins
            .all
            .iter()
            .filter_map(|(id, s)| Some((id.clone(), dir(id).join(s.pictures.first()?), s.clear.contains(s.pictures.first()?))))
            .filter(|(id, p, _)| self.skins.looks.get(id).is_none_or(|l| l.0 != *p))
            .collect();
        for (id, p, clear) in need {
            // La anterior se queda hasta que llegue la nueva.
            let old = self.skins.looks.remove(&id).and_then(|l| l.1);
            self.skins.looks.insert(id.clone(), (p.clone(), old));
            self.bus.load_look(id, p, clear);
        }
        if self.skins.dirty.is_some_and(|t| t.elapsed().as_secs() >= 1) {
            self.skins.save();
        }
    }

    pub fn skins_unsaved(&self) -> bool {
        self.skins.dirty.is_some()
    }

    pub fn save_skin(&mut self) {
        self.skins.save();
    }

    /// El icono de la plantilla puesta, en píxeles.
    pub fn icon(&self, side: usize) -> image::RgbaImage {
        let v = self.layers(Scene::Icon, egui::Vec2::splat(ICON_SIZE), crate::art::Pose::Home);
        layers::raster(&v, &self.art, side).unwrap_or_else(|| crate::art::icon(self.skins.now.colors))
    }

    /// Llegó una letra. Si entretanto se eligió otra, ya vendrá.
    pub fn got_font(&mut self, ctx: &egui::Context, k: usize, name: &str, data: Option<(Vec<u8>, u32)>) {
        if self.skins.fonts[k] == name {
            crate::theme::letter(ctx, k, data);
        }
    }

    pub fn dressed(&mut self, ctx: &egui::Context, d: Dress) {
        self.skins.painting = false;
        self.art.wear(ctx, d);
    }

    /// Llegó una plantilla de un archivo.
    pub fn unpacked(&mut self, ctx: &egui::Context, r: Result<String, String>) {
        match r {
            Ok(id) => {
                self.wear(ctx, &id);
                self.skins.note = Some(Ok(tf!("«{}» ya es una de tus plantillas.", self.skins.now.name)));
                self.step = crate::app::Step::Style;
            }
            Err(e) => self.skins.note = Some(Err(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_plantilla_ajena_no_sale_de_su_carpeta() {
        let _turn = crate::in_spanish();
        let s = parse(r#"{"name":"  ","pictures":["../../a.png","C:\\b.png","ok.png","c.exe","sub/d.png"],"sky":{"own":"..\\x.jpg"},"circle":"cuadrado","motto":["a","b"]}"#).unwrap();
        assert_eq!((s.pictures.as_slice(), &s.sky, s.name.as_str(), s.circle), (["ok.png".to_string()].as_slice(), &Sky::Dusk, "Sin nombre", Circle::Star));
        assert!(parse("hola").is_none());
        // Lo que falte toma su valor normal, para que las plantillas viejas sigan abriendo.
        assert_eq!(parse(r#"{"name":"A"}"#).unwrap(), Skin { name: "A".into(), ..Default::default() });
    }

    #[test]
    fn las_capas_viajan_con_la_plantilla() {
        let _turn = crate::in_spanish();
        let mut s = Skin { name: "A".into(), pictures: vec!["a.png".into(), "b.png".into()], clear: vec!["b.png".into()], title: "Mi app".into(), ..Default::default() };
        let pic = |n: &str| Layer { what: layers::What::Picture(n.into()), size: 0.7, crop: [0.1, 0.0, 0.9, 0.5], ..Default::default() };
        s.scenes.insert(Scene::Cover, vec![pic("a.png"), Layer::default(), pic("b.png")]);
        s.scenes.insert(Scene::Icon, vec![pic("b.png")]);
        let text = serde_json::to_string_pretty(&s).unwrap();
        assert_eq!(parse(&text).unwrap(), s);
        // Una capa de una imagen que no viene, o de otra versión, no estropea lo demás.
        let odd = parse(&text.replacen("\"a.png\",", "", 1)).unwrap();
        assert_eq!((odd.pictures.len(), odd.scenes[&Scene::Cover].len(), odd.scenes[&Scene::Icon].len()), (1, 2, 1));
        assert!(parse(r#"{"scenes":{"luna":[]},"title_size":900}"#).is_some_and(|s| s.scenes.is_empty() && s.title_size == 60.0));
    }

    #[test]
    fn las_de_fabrica_son_distintas() {
        let _turn = crate::in_spanish();
        // La frase tiene que caber en su casilla en todos los idiomas.
        assert!(FACTORY.iter().flat_map(|m| m.motto).flat_map(everywhere).all(|m| m.chars().count() <= 24));
        let v = factory();
        for (k, (id, s)) in v.iter().enumerate() {
            assert!(is_factory(id) && s.motto.iter().all(|m| m.chars().count() <= 24));
            assert!(v[..k].iter().all(|(_, o)| o.circle != s.circle && o.colors != s.colors), "{id}");
            let text = serde_json::to_string(s).unwrap();
            assert_eq!(parse(&text).as_ref(), Some(s));
        }
        assert_eq!((suits("fabrica/grimorio"), suits("fabrica/bosque")), (Some("Frieren"), None));
    }

    #[test]
    fn la_frase_de_fabrica_cambia_de_idioma_y_la_del_usuario_no() {
        let _turn = crate::in_spanish();
        let two = |a: &str, b: &str| [a.to_string(), b.to_string()];
        assert_eq!(motto_here(&two("Your anime,", "in bloom")), Some(two("Tu anime,", "en flor")));
        assert_eq!(motto_here(&two("Tu anime,", "en tu idioma")), Some(two("Tu anime,", "en tu idioma")));
        assert_eq!((motto_here(&two("Your anime,", "en flor")), motto_here(&two("Hola", "mundo"))), (None, None));
    }

    #[test]
    fn pone_nombre_por_la_imagen() {
        let _turn = crate::in_spanish();
        let n = |s: &str| name_from(Path::new(s));
        assert_eq!((n("megumin.png").as_str(), n("mi_waifu.jpg").as_str()), ("Megumin", "Mi waifu"));
        assert_eq!((n("IMG_2041.jpg").as_str(), n("a.png").as_str()), ("Mi plantilla", "Mi plantilla"));
    }

    #[test]
    fn saca_los_colores_que_se_ven() {
        let img = std::iter::repeat_n([200, 30, 40], 500).chain(std::iter::repeat_n([250, 210, 180], 900)).chain(std::iter::repeat_n([40, 90, 200], 200)).chain(std::iter::repeat_n([20, 20, 20], 4000));
        let all = from_image(img);
        let [a, b, n] = all[0];
        assert!(all.len() == 2 && all[1][0] != a);
        assert!(hsl(a).0 > 340.0 || hsl(a).0 < 15.0, "{a:?}");
        assert!((200.0..240.0).contains(&hsl(b).0), "{b:?}");
        assert!(hsl(n).2 < 0.1);
        assert!(from_image(std::iter::repeat_n([128, 128, 128], 100)).is_empty());
    }
}
