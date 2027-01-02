//! La app entera, sin ventana, con un ratón y un teclado simulados.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anisub_core::document::Issue;
use anisub_core::{Character, Voice};
use eframe::egui::{self, pos2, vec2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

use crate::app::{App, Stage, Step};

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

struct Hands {
    app: App,
    ctx: egui::Context,
    frame: eframe::Frame,
    seen: Vec<(String, Pos2)>,
    tall: f32,
}

impl Hands {
    /// Con sus datos en una carpeta propia: nunca toca los del usuario.
    fn new(dir: &std::path::Path) -> Hands {
        // SAFETY: es la única prueba que usa variables de entorno, y lo hace antes de crear hilos.
        unsafe { std::env::set_var("LOCALAPPDATA", dir) };
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        Hands { app, ctx, frame: eframe::Frame::_new_kittest(), seen: Vec::new(), tall: 710.0 }
    }

    fn pass(&mut self, modifiers: Modifiers, mut events: Vec<Event>, dropped: Vec<PathBuf>) {
        events.insert(0, Event::ModifiersChanged(modifiers));
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1180.0, self.tall))),
            // Lo que admite cualquier gráfica; sin decirlo, egui supone 2048 y el cielo mide 2200.
            max_texture_side: Some(8192),
            events,
            dropped_files: dropped.into_iter().map(|p| std::sync::Arc::new(Dropped(p)) as egui::DroppedFileHandle).collect(),
            ..Default::default()
        };
        let Hands { app, ctx, frame, .. } = self;
        app.tick(ctx);
        let mut out = ctx.run_ui(input, |ui| crate::views::draw(app, ui, frame));
        // Aquí no hay gráfica que las reciba, y egui avisa si se tiran sin más.
        out.textures_delta.clear();
        if let Some(t) = out.platform_output.accesskit_update {
            self.seen = t
                .nodes
                .iter()
                .filter_map(|(_, n)| {
                    let (name, b) = (n.label().or(n.value())?, n.bounds()?);
                    Some((name.to_string(), pos2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0)))
                })
                .collect();
        }
    }

    fn rest(&mut self) {
        for _ in 0..3 {
            self.pass(Modifiers::NONE, vec![], vec![]);
        }
    }

    fn at(&self, name: &str) -> Pos2 {
        self.seen.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no veo «{name}» en {:?}", self.seen)).1
    }

    fn click(&mut self, name: &str, modifiers: Modifiers) {
        let pos = self.at(name);
        self.pass(modifiers, vec![Event::PointerMoved(pos)], vec![]);
        for pressed in [true, false] {
            self.pass(modifiers, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }], vec![]);
        }
        self.rest();
    }

    /// Llegar, pulsar y soltar, todo en el mismo fotograma.
    fn tap(&mut self, name: &str) {
        let pos = self.at(name);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.pass(Modifiers::NONE, vec![Event::PointerMoved(pos2(5.0, 5.0))], vec![]);
        self.pass(Modifiers::NONE, vec![Event::PointerMoved(pos), button(true), button(false)], vec![]);
        self.rest();
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.pass(Modifiers::NONE, vec![Event::PointerMoved(from)], vec![]);
        self.pass(Modifiers::NONE, vec![button(from, true)], vec![]);
        for k in 1..=5 {
            self.pass(Modifiers::NONE, vec![Event::PointerMoved(from + (to - from) * k as f32 / 5.0)], vec![]);
        }
        self.pass(Modifiers::NONE, vec![button(to, false)], vec![]);
        self.rest();
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.pass(modifiers, vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }], vec![]);
        }
        self.rest();
    }
}

fn wait(h: &mut Hands, what: &str, done: impl Fn(&Hands) -> bool) {
    let t = Instant::now();
    while !done(h) {
        assert!(t.elapsed() < Duration::from_secs(20), "no llegó {what}: {:?} {:?}", h.app.skins.note, h.app.art_error);
        std::thread::sleep(Duration::from_millis(20));
        h.rest();
    }
}

/// El lienzo: agregar, arrastrar, agrandar, ordenar, recortar y deshacer.
fn editar_capas(h: &mut Hands) {
    use crate::layers::{Scene, What};
    let cover = |h: &Hands| h.app.skins.now.scenes.get(&Scene::Cover).cloned().unwrap_or_default();
    let names = |h: &Hands| cover(h).iter().map(|l| l.picture().map_or(format!("{:?}", l.what), String::from)).collect::<Vec<_>>();
    assert!(h.app.skins.now.scenes.is_empty(), "sin tocarla, la coloca la app");

    h.click("Agregar imagen", Modifiers::NONE);
    h.click("a figura", Modifiers::NONE);
    let before = names(h);
    assert_eq!(before.last().map(String::as_str), Some("a figura.png"));
    let top = before.len() - 1;
    assert_eq!(h.app.skins.pick, Some(top));

    // Arrastrarla: se mueve lo mismo que el ratón, y el resto no.
    let c = h.at("Lienzo");
    let old = cover(h);
    h.drag(c, c + vec2(60.0, 31.0));
    let new = cover(h);
    assert!(new[top].y > old[top].y && new[..top] == old[..top], "{:?}", new[top]);

    // Bajarla una capa y ocultarla.
    h.click("Bajar «a figura»", Modifiers::NONE);
    assert_eq!((names(h)[top - 1].as_str(), h.app.skins.pick), ("a figura.png", Some(top - 1)));

    // La de más abajo sube, y vuelve.
    let order = names(h);
    let low = h.app.skins.now.scenes[&Scene::Cover][0].what.clone();
    assert_eq!(low, What::Circle);
    h.click("Subir «Círculo»", Modifiers::NONE);
    assert_eq!((names(h)[1].as_str(), h.app.skins.pick), ("Circle", Some(1)));
    h.click("Bajar «Círculo»", Modifiers::NONE);
    assert_eq!(names(h), order);
    // Igual con un clic tan rápido que cabe en un fotograma.
    h.tap("Subir «Círculo»");
    assert_eq!(names(h)[1].as_str(), "Circle");
    h.tap("Bajar «Círculo»");
    assert_eq!(names(h), order);
    h.click("Capa a figura", Modifiers::NONE);

    // Recortar desde el borde izquierdo: lo que queda no cambia de tamaño.
    let size = cover(h)[top - 1].size;
    h.click("Recortar", Modifiers::NONE);
    assert!(h.app.skins.cropping);
    let c = h.at("Lienzo");
    let mut left = None;
    for x in 0..60 {
        let from = c - vec2(x as f32 * 10.0, 0.0);
        h.drag(from, from + vec2(40.0, 0.0));
        let l = &cover(h)[top - 1];
        if l.crop[0] > 0.0 && l.crop[2] == 1.0 {
            left = Some(l.clone());
            break;
        }
    }
    let l = left.expect("no encontró el borde del recorte");
    assert!((l.size - size).abs() < 1e-3 && l.crop[1] == 0.0 && l.crop[3] == 1.0, "{l:?}");
    h.click("Listo", Modifiers::NONE);

    // Otra imagen para el icono, sin tocar la portada.
    let kept = cover(h);
    h.click("Icono", Modifiers::NONE);
    h.click("Agregar imagen", Modifiers::NONE);
    h.click("a figura", Modifiers::NONE);
    assert_eq!((h.app.skins.now.scenes[&Scene::Icon].last().unwrap().picture(), cover(h)), (Some("a figura.png"), kept));
    assert!(crate::layers::raster(&h.app.skins.now.scenes[&Scene::Icon], &h.app.art, 32).is_some_and(|v| v.dimensions() == (32, 32)));

    // Deshacer vuelve por donde se vino.
    std::thread::sleep(Duration::from_millis(650));
    h.click("Portada •", Modifiers::NONE);
    h.click("Quitar «a figura»", Modifiers::NONE);
    let less = names(h);
    h.click("Deshacer", Modifiers::NONE);
    assert_eq!(names(h).len(), less.len() + 1);
    assert!(cover(h).iter().any(|l| l.what == What::Circle));
    h.click("Colocar sola", Modifiers::NONE);
    assert!(cover(h).is_empty());
}

/// Con el destino en inglés, los subtítulos en inglés ya no sirven y los japoneses sí. Al volver,
/// todo está como estaba.
fn al_ingles_y_vuelta(h: &mut Hands, dir: &std::path::Path) {
    let read = |h: &mut Hands, lang: &str| {
        h.app.set_lang(lang);
        wait(h, "la lectura", |h| h.app.eps.iter().all(|e| e.stage != Stage::Reading));
    };
    read(h, "es-419");
    let says = |h: &Hands| h.app.eps[0].items.iter().map(|i| (i.target.clone(), i.voice, i.speaker.clone())).collect::<Vec<_>>();
    let before = says(h);
    assert!(before.iter().all(|i| i.0.is_some()));
    let ja = dir.join("Otra 01.srt");
    std::fs::write(&ja, "1\n00:00:01,000 --> 00:00:02,000\n今の音、聞こえた？\n").unwrap();
    h.pass(Modifiers::NONE, vec![], vec![ja]);
    read(h, "en");
    assert!(matches!(&h.app.eps[0].stage, Stage::Unusable(w) if w.contains("inglés")) && h.app.eps[0].items.is_empty());
    assert_eq!((h.app.eps[1].stage == Stage::Ready, h.app.eps[1].source), (true, anisub_core::Source::Japanese));
    // Cambiar de idea tres veces seguidas: solo vale la última.
    for l in ["es-419", "en", "es-419"] {
        h.app.set_lang(l);
    }
    read(h, "es-419");
    std::thread::sleep(Duration::from_millis(120));
    h.rest();
    assert_eq!((says(h), h.app.eps[0].source), (before, anisub_core::Source::English));
    let id = h.app.eps[1].id;
    h.app.remove(id);
    h.app.select(Some(h.app.eps[0].id));
}

/// El globo cambia toda la interfaz al momento, sin tocar el idioma de los subtítulos.
fn cambiar_de_idioma(h: &mut Hands) {
    use anisub_core::i18n::SPEECHES;
    h.app.set_lang("es-419");
    let screens = [Step::Episodes, Step::Translate, Step::Review, Step::Export, Step::Glossary, Step::Style, Step::Engine];
    let labels = |h: &mut Hands| {
        let mut all = std::collections::BTreeSet::new();
        for s in screens {
            h.app.step = s;
            h.rest();
            all.extend(h.seen.iter().map(|(n, _)| n.clone()));
        }
        all
    };
    let spanish = labels(h);
    let mut globe = "Idioma de la app: Español".to_string();
    for s in SPEECHES.iter().filter(|s| s.code != "es") {
        h.click(&globe, Modifiers::NONE);
        h.click(s.label, Modifiers::NONE);
        assert_eq!((h.app.set.speech.as_str(), h.app.set.lang.as_str()), (s.code, "es-419"));
        let now = labels(h);
        // Portugués, francés e italiano comparten palabras con el español; en los demás solo pueden
        // quedarse igual los nombres de los idiomas y el texto de los subtítulos.
        if ["en", "de", "ar"].contains(&s.code) {
            let odd = |t: &&String| t.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ', '¿', '¡']) || t.split(' ').count() > 3;
            let known = |t: &&String| ["Español", "Português", "Français", "Estaba cansad", "I was tired"].iter().any(|k| t.starts_with(k));
            let left: Vec<_> = now.intersection(&spanish).filter(odd).filter(|t| !known(t)).collect();
            assert!(left.is_empty(), "{}: sin traducir {left:?}", s.code);
        }
        assert!(now.intersection(&spanish).count() * 2 < spanish.len(), "{}: casi todo sigue igual", s.code);
        globe = h.seen.iter().find(|(n, _)| n.ends_with(&format!(": {}", s.label))).unwrap().0.clone();
    }
    h.app.speak("es");
    assert_eq!(labels(h), spanish);
}

#[test]
fn soltar_revisar_y_corregir() {
    let _turn = crate::in_spanish();
    let dir = std::env::temp_dir().join(format!("anisub_manos_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let srt = dir.join("Prueba 01.srt");
    let text: String = (0..6).map(|k| format!("{}\n00:00:{:02},000 --> 00:00:{:02},000\nI was tired of line {k}.\n\n", k + 1, k * 3, k * 3 + 2)).collect();
    std::fs::write(&srt, text).unwrap();
    let mut h = Hands::new(&dir);
    // La primera vez se abre en el idioma del sistema, y queda apuntado.
    assert_eq!(h.app.set.speech, anisub_core::i18n::of_system().code);
    h.app.speak("es");
    h.app.set_lang("es-419");
    h.rest();

    // Soltar un archivo en la ventana lo agrega.
    h.pass(Modifiers::NONE, vec![], vec![srt]);
    let t = Instant::now();
    while !h.app.eps.first().is_some_and(|e| e.stage == Stage::Ready) {
        assert!(t.elapsed() < Duration::from_secs(20), "no se cargó");
        std::thread::sleep(Duration::from_millis(20));
        h.rest();
    }
    let id = h.app.eps[0].id;
    for (k, it) in h.app.eps[0].items.iter_mut().enumerate() {
        it.target = Some(format!("Estaba cansado {k}."));
    }
    h.app.eps[0].items[5].issue = Some(Issue::Gender);
    h.app.gloss.g.characters = vec![Character { name: "Aiko".into(), aliases: vec![], gender: Some("mujer".into()), note: None, ja: None }];
    h.app.select(Some(id));
    h.app.step = Step::Review;
    h.rest();

    // Mayús + clic elige del 1 al 3, y el botón corrige los tres.
    h.click("Estaba cansado 1.", Modifiers::NONE);
    assert_eq!(h.app.review.pos, 1);
    h.click("Estaba cansado 3.", Modifiers::SHIFT);
    assert_eq!((h.app.review.pos, h.app.review.to), (1, Some(3)));
    // Igual si la tecla se suelta en el mismo instante que el botón.
    h.click("Estaba cansado 1.", Modifiers::NONE);
    let pos = h.at("Estaba cansado 3.");
    let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::SHIFT };
    h.pass(Modifiers::SHIFT, vec![Event::PointerMoved(pos), press(true), press(false), Event::ModifiersChanged(Modifiers::NONE)], vec![]);
    h.rest();
    assert_eq!((h.app.review.pos, h.app.review.to), (1, Some(3)));
    h.click("♀ Mujer", Modifiers::NONE);
    let says = |h: &Hands| h.app.eps[0].items.iter().map(|i| i.target.clone().unwrap()).collect::<Vec<_>>();
    assert_eq!(says(&h), ["Estaba cansado 0.", "Estaba cansada 1.", "Estaba cansada 2.", "Estaba cansada 3.", "Estaba cansado 4.", "Estaba cansado 5."]);
    assert!(h.app.eps[0].items[1..4].iter().all(|i| i.voice == Some(Voice::Female)));

    // Alt + flecha va a la dudosa; elegir un personaje la resuelve.
    h.key(Key::ArrowDown, Modifiers::ALT);
    assert_eq!((h.app.review.pos, h.app.review.to), (5, None));
    h.click("Personaje…", Modifiers::NONE);
    h.click("Aiko", Modifiers::NONE);
    let last = &h.app.eps[0].items[5];
    assert_eq!((last.target.as_deref(), last.speaker.as_deref(), last.issue), (Some("Estaba cansada 5."), Some("Aiko"), None));

    // Ctrl + Enter avanza sin escribir un salto de línea.
    h.click("Estaba cansado 0.", Modifiers::NONE);
    h.key(Key::Enter, Modifiers::CTRL);
    assert_eq!((h.app.review.pos, h.app.review.buf.as_str()), (1, "Estaba cansada 1."));
    h.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(h.app.review.pos, 2);

    // Soltar imágenes pone al personaje; la app guarda su copia y se pueden ordenar y quitar.
    let draw = |h: &mut Hands| {
        for l in anisub_core::LANGS {
            h.app.set_lang(l.code);
            // Al entrar y salir del inglés se vuelve a leer todo.
            wait(h, "la lectura", |h| h.app.eps.iter().all(|e| e.stage != Stage::Reading));
            for s in [Step::Episodes, Step::Translate, Step::Review, Step::Export, Step::Glossary, Step::Style, Step::Engine] {
                h.app.step = s;
                h.rest();
            }
        }
    };
    draw(&mut h);
    al_ingles_y_vuelta(&mut h, &dir);
    cambiar_de_idioma(&mut h);
    let photo = dir.join("b foto.png");
    let figure = dir.join("a figura.png");
    image::RgbaImage::from_pixel(60, 90, image::Rgba([200, 30, 40, 255])).save(&photo).unwrap();
    image::RgbaImage::from_fn(90, 90, |x, _| image::Rgba([200, 30, 40, if x > 40 { 255 } else { 0 }])).save(&figure).unwrap();
    h.pass(Modifiers::NONE, vec![], vec![photo.clone(), figure.clone(), dir.join("rota.png")]);
    let t = Instant::now();
    while h.app.art.pics.len() < 2 || h.app.art_error.is_none() {
        assert!(t.elapsed() < Duration::from_secs(20), "no puso las imágenes: {:?}", h.app.art_error);
        std::thread::sleep(Duration::from_millis(20));
        h.rest();
    }
    assert_eq!(h.app.eps.len(), 1);
    assert_eq!(h.app.art.pics.iter().map(|q| q.cut).collect::<Vec<_>>(), [true, false]);
    // La de fábrica no se toca: empieza una plantilla con el nombre de la imagen.
    assert_eq!((h.app.skins.now.name.as_str(), h.app.skins.is_own()), ("A figura", true));
    let kept = h.app.skins.order();
    assert!(kept.iter().all(|p| p.exists() && *p != photo && *p != figure));
    draw(&mut h);
    let ctx = h.ctx.clone();
    h.app.lead_picture(&kept[1]);
    assert!(!h.app.art.pics[0].cut);
    draw(&mut h);

    // Retocarla con el ratón: colores de fábrica, otro círculo y vuelta a dibujar.
    h.app.step = Step::Style;
    h.tall = 1700.0; // que quepa todo, sin girar la rueda
    h.rest();
    h.click("Editar", Modifiers::NONE);
    h.click("Colores Grimorio", Modifiers::NONE);
    h.click("Espiral de viento", Modifiers::NONE);
    h.click("Liso", Modifiers::NONE);
    assert_eq!(crate::theme::pal(), h.app.skins.now.palette());
    editar_capas(&mut h);
    wait(&mut h, "el fondo liso", |h| h.app.art.sky.is_none());
    draw(&mut h);

    // Compartirla: el archivo lleva las imágenes y al soltarlo aparece otra igual.
    let mine = h.app.skins.id.clone();
    let file = dir.join("mía.anisub");
    h.app.save_skin();
    crate::skins::pack(&mine, &h.app.skins.now, &file).unwrap();
    let before = h.app.skins.now.clone();
    h.pass(Modifiers::NONE, vec![], vec![file.clone()]);
    wait(&mut h, "la plantilla del archivo", |h| h.app.skins.id != mine && h.app.art.pics.len() == 2);
    assert_eq!((h.app.skins.now.clone(), h.app.step == Step::Style), (before, true));
    // Un archivo cualquiera con esa extensión no rompe nada.
    std::fs::write(dir.join("rara.anisub"), b"hola").unwrap();
    h.pass(Modifiers::NONE, vec![], vec![dir.join("rara.anisub")]);
    wait(&mut h, "el aviso", |h| matches!(h.app.skins.note, Some(Err(_))));

    // Borrarla pide confirmar y se lleva solo la suya.
    let copy = h.app.skins.id.clone();
    h.app.step = Step::Style;
    h.app.skins.editing = false;
    h.rest();
    h.click("Borrar", Modifiers::NONE);
    assert!(crate::skins::dir(&copy).exists());
    h.click("Borrar", Modifiers::NONE);
    assert!(!crate::skins::dir(&copy).exists() && crate::skins::dir(&mine).exists() && photo.exists());

    // Ponerse una de fábrica, y volver.
    h.app.wear(&ctx, "fabrica/sakura");
    draw(&mut h);
    assert!(h.app.art.pics.is_empty() && h.app.skins.now.name == "Sakura");
    h.app.wear(&ctx, &mine);
    wait(&mut h, "sus imágenes", |h| h.app.art.pics.len() == 2);
    let order = h.app.skins.order();
    h.app.drop_picture(&order[1]);
    assert_eq!((h.app.art.pics.len(), order[1].exists(), figure.exists()), (1, false, true));

    // Sin episodios, la portada, con el personaje y sin él.
    h.app.eps.clear();
    draw(&mut h);
    h.app.drop_picture(&order[0]);
    draw(&mut h);
    let _ = std::fs::remove_dir_all(&dir);
}
