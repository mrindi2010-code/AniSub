//! La ventana: fondo, navegación, lista de episodios y lo que comparten las secciones.

mod canvas;
mod cast;
mod engine;
mod export;
mod glossary;
mod home;
mod review;
mod style;

use eframe::egui::{
    self, pos2, vec2, Align, CentralPanel, Color32, ComboBox, CornerRadius, Frame, Layout, Margin, Panel, Rect,
    RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use anisub_core::i18n::{decimal, thousands, tr, SPEECHES};
use anisub_core::{tf, tn, LANGS};

use crate::art::{portrait, emblem, stand, Pose};
use crate::app::{App, Episode, Ollama, Stage, Step};
use crate::jobs::{Id, Part, Phase};
use crate::theme::*;
use crate::widgets::*;

/// Alto máximo de una lista desplegada: caben los siete idiomas sin girar la rueda.
pub const LIST: f32 = 340.0;

pub use canvas::Grab;

pub fn draw(app: &mut App, root: &mut Ui, frame: &eframe::Frame) {
    let dropped: Vec<_> = root.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
    if !dropped.is_empty() {
        app.dropped(dropped);
    }
    let hovering = root.input(|i| !i.raw.hovered_files.is_empty());
    let full = root.max_rect();
    let p = root.painter().clone();
    p.rect_filled(full, 0, pal().bg);
    // Dos resplandores: uno tras la navegación y otro al pie, como brasas.
    glow(&p, pos2(full.right() - 160.0, full.top() - 60.0), 620.0, pal().accent_low.gamma_multiply(0.30));
    glow(&p, pos2(full.left() + 60.0, full.bottom() + 120.0), 560.0, pal().accent_low.gamma_multiply(0.20));

    let empty = app.eps.is_empty();
    Panel::top("top")
        .exact_size(top_height(app))
        .show_separator_line(false)
        .frame(Frame::new().inner_margin(Margin::symmetric(22, 14)))
        .show(root, |ui| top_bar(app, ui));

    let actions = match app.step {
        Step::Episodes => !empty,
        Step::Glossary | Step::Style | Step::Engine => false,
        _ => true,
    };
    if actions {
        Panel::bottom("actions")
            .exact_size(70.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(pal().surface).inner_margin(Margin::symmetric(22, 14)))
            .show(root, |ui| {
                let r = ui.max_rect().expand2(vec2(22.0, 14.0));
                ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, pal().line));
                ui.horizontal_centered(|ui| match app.step {
                    Step::Episodes => home::actions(app, ui),
                    Step::Translate => cast::actions(app, ui),
                    Step::Review => review::actions(app, ui),
                    _ => export::actions(app, ui),
                });
            });
    }
    if matches!(app.step, Step::Review | Step::Export) {
        Panel::left("eps")
            // En ventanas estrechas cede sitio a la tabla y a la vista previa.
            .exact_size((root.available_width() * 0.235).clamp(228.0, 280.0))
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 22, right: 6, top: 4, bottom: 10 }))
            .show(root, |ui| side_list(app, ui));
    }
    CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin { left: 22, right: 22, top: 4, bottom: 14 }))
        .show(root, |ui| match app.step {
            Step::Episodes => home::show(app, ui, frame, hovering),
            Step::Translate => cast::show(app, ui),
            Step::Review => review::show(app, ui),
            Step::Export => export::show(app, ui, frame),
            Step::Glossary => glossary::show(app, ui, frame),
            Step::Style => style::show(app, ui, frame),
            Step::Engine => engine::show(app, ui, frame),
        });

    if hovering && !(app.step == Step::Episodes && empty) {
        let r = root.ctx().content_rect();
        let p = root.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
        p.rect_filled(r, 0, pal().bg.gamma_multiply(0.9));
        let c = r.center() - vec2(0.0, 40.0);
        sigil(&p, c, 150.0, root.input(|i| i.time) as f32 * 0.25, 1.0, pal().accent_hot);
        hero(&p, app, Pose::Happy, c + vec2(0.0, 120.0), 250.0, 380.0);
        write(&p, c + vec2(0.0, 176.0), egui::Align2::CENTER_CENTER, tr("Suelta para agregarlos"), display(26.0), TEXT);
        root.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

fn dialog(frame: &eframe::Frame) -> rfd::FileDialog {
    rfd::FileDialog::new().set_parent(frame)
}

fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 { format!("{} GB", decimal(bytes as f64 / 1e9, 1)) } else { format!("{} MB", bytes / 1_000_000) }
}

/// 00:12:34 o 12:34.
fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

fn roughly(d: std::time::Duration) -> String {
    let m = (d.as_secs_f64() / 60.0).round() as u64;
    match m {
        0 => tr("Queda menos de un minuto").into(),
        1..=59 => tn!("Queda {} minuto|Quedan unos {} minutos", m as usize),
        _ => tf!("Quedan unas {} h {} min", m / 60, format!("{:02}", m % 60)),
    }
}

// --- Barra superior ----------------------------------------------------------------

/// El personaje del usuario, recortado si se puede; si no hay, el sombrero.
pub fn hero(p: &egui::Painter, app: &App, pose: Pose, foot: egui::Pos2, h: f32, w: f32) {
    match app.art.figure(pose) {
        Some(q) => stand(p, &q.tex, foot, h, w),
        None => match app.art.pic(pose) {
            Some(q) => portrait(p, &q.tex, foot - vec2(0.0, h * 0.5), h * 0.36),
            None => emblem(p, &app.art, foot - vec2(0.0, h * 0.24), h * 0.5, w),
        },
    }
}

/// Alto de la barra de arriba: crece con el icono.
pub fn top_height(app: &App) -> f32 {
    (app.skins.now.icon_size + 30.0).max(app.skins.now.title_size * 1.4 + 28.0).max(72.0)
}

/// La cara del personaje, o el sombrero. Un clic lleva a cambiarlo.
fn logo(app: &mut App, ui: &mut Ui, r: Rect) {
    let resp = ui.allocate_rect(r, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, tr("Plantillas")));
    let p = ui.painter();
    let layers = app.layers(crate::layers::Scene::Icon, r.size(), Pose::Home);
    crate::layers::icon(p, r, &layers, &app.art);
    if resp.hovered() || resp.has_focus() {
        p.rect_stroke(r, CornerRadius::same((r.width() * crate::layers::ROUND) as u8), Stroke::new(1.5, pal().gold), StrokeKind::Outside);
    }
    if resp.tip(tr("Tu personaje y tus plantillas")).clicked() {
        app.step = Step::Style;
    }
}

fn top_bar(app: &mut App, ui: &mut Ui) {
    // El nombre que le haya puesto el usuario; si es largo, se corta antes de estorbar.
    let now = &app.skins.now;
    let name = if now.title.trim().is_empty() { "AniSub" } else { now.title.trim() };
    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), crate::theme::title(now.title_size), TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width(260.0);
    let (title, side) = (ui.painter().layout_job(job), now.icon_size);
    ui.horizontal_centered(|ui| {
        let r = Rect::from_center_size(pos2(ui.cursor().left() + side / 2.0, ui.max_rect().center().y), Vec2::splat(side));
        logo(app, ui, r);
        ui.add_space(2.0);
        let (at, _) = ui.allocate_exact_size(vec2(title.size().x, 42.0), Sense::hover());
        ui.painter().galley(pos2(at.left(), at.center().y - title.size().y / 2.0), title.clone(), TEXT);
        ui.add_space(8.0);

        let ready = app.eps.iter().any(Episode::usable);
        let translated = app.eps.iter().any(|e| e.done() > 0);
        let bad: usize = app.eps.iter().map(Episode::issues).sum();
        let some = |n: usize| if n > 0 { thousands(n) } else { String::new() };
        let pct = app.run.as_ref().map(|r| format!("{:.0} %", r.fraction() * 100.0)).unwrap_or_default();
        let alert = if app.missing().is_empty() || app.setup.is_some() { String::new() } else { "!".into() };
        let steps = [Step::Episodes, Step::Translate, Step::Review, Step::Export, Step::Glossary, Step::Style, Step::Engine];
        let tab = |k: usize, icon, text, badge, enabled, why| Tab { icon, text, badge, on: app.step == steps[k], enabled, why };
        let tabs = [
            tab(0, Icon::Film, tr("Episodios"), some(app.eps.len()), true, ""),
            tab(1, Icon::Spark, tr("Traducir"), pct, ready, tr("Primero agrega un episodio")),
            tab(2, Icon::Text, tr("Revisar"), some(bad), translated, tr("Primero traduce un episodio")),
            tab(3, Icon::Save, tr("Exportar"), String::new(), translated, tr("Primero traduce un episodio")),
            tab(4, Icon::Book, tr("Glosario"), String::new(), true, ""),
            tab(5, Icon::Brush, tr("Plantillas"), String::new(), true, ""),
            tab(6, Icon::Gear, tr("Motor"), alert, true, ""),
        ];
        // A la derecha quedan el idioma de la app y el de los subtítulos.
        if let Some(k) = nav(ui, &tabs, ui.available_width() - LANG_WIDTH - 54.0) {
            app.step = steps[k];
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            speech_menu(app, ui);
            lang_combo(app, ui);
            if ui.available_width() > 90.0 {
                ui.say(small(tr("Traducir a")));
            }
        });
    });
}

const LANG_WIDTH: f32 = 168.0;

/// El idioma de la propia app. Los nombres van cada uno en el suyo: quien no entienda lo que ve
/// tiene que poder encontrar el que habla.
fn speech_menu(app: &mut App, ui: &mut Ui) {
    let now = anisub_core::i18n::now();
    let button = icon_btn(ui, Icon::Globe, &tf!("Idioma de la app: {}", now.label));
    egui::Popup::menu(&button).show(|ui| {
        ui.set_min_width(130.0);
        for s in &SPEECHES {
            if ui.selectable_label(s == now, plain(ui, s.label)).clicked() {
                app.speak(s.code);
                ui.close();
            }
        }
    });
}

/// El idioma de destino está siempre a la vista: decide todo lo demás.
fn lang_combo(app: &mut App, ui: &mut Ui) {
    let mut code = app.set.lang.clone();
    ui.add_enabled_ui(app.run.is_none(), |ui| {
        ComboBox::from_id_salt("lang").height(LIST).width(LANG_WIDTH).selected_text(plain(ui, RichText::new(app.lang().label).font(bold(BODY)))).show_ui(ui, |ui| {
            for l in &LANGS {
                let name = plain(ui, l.label);
                ui.selectable_value(&mut code, l.code.to_string(), name);
            }
        });
    });
    app.set_lang(&code);
}

/// Aviso de lo que falta, con el botón que lo arregla.
fn needs(app: &mut App, ui: &mut Ui) {
    if app.setup.is_some() {
        setup_progress(app, ui);
        ui.add_space(8.0);
        return;
    }
    if matches!(app.ollama, Ollama::Off) && app.ollama_there {
        let text = if app.opening { tr("Abriendo Ollama…") } else { tr("Ollama, el motor que traduce en tu PC, está apagado.") };
        if notice(ui, WARN, Icon::Spark, text, Some((tr("Encender"), !app.opening))) {
            app.open_ollama();
        }
        ui.add_space(8.0);
        return;
    }
    let parts = app.missing();
    if parts.is_empty() || matches!(app.ollama, Ollama::Checking) {
        return;
    }
    let names: Vec<String> = parts.iter().map(part_name).collect();
    let text = tf!("Falta instalar {}. Lo hago yo: {} de descarga, una sola vez.", join(&names), size(parts.iter().map(part_size).sum()));
    if notice(ui, WARN, Icon::Download, &text, Some((tr("Instalar todo"), true))) {
        app.install(parts);
    }
    ui.add_space(8.0);
}

fn join(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => tf!("{} y {}", rest.join(", "), last),
    }
}

fn part_name(p: &Part) -> String {
    match p {
        Part::Ffmpeg => tr("ffmpeg (lee los videos)").into(),
        Part::Ollama => tr("Ollama (el motor)").into(),
        Part::Model(m) => anisub_core::engine::CHOICES.iter().find(|c| c.name == m).map_or(m.clone(), |c| c.title.to_string()),
        Part::Listener => tr("el reconocedor de voz").into(),
    }
}

pub fn part_size(p: &Part) -> u64 {
    match p {
        Part::Ffmpeg => 206_000_000,
        Part::Ollama => 2_110_000_000,
        Part::Model(m) => anisub_core::engine::CHOICES.iter().find(|c| c.name == m).map_or(0, |c| c.bytes),
        Part::Listener => crate::jobs::listener_size(),
    }
}

fn setup_progress(app: &mut App, ui: &mut Ui) {
    let Some(d) = &app.setup else { return };
    let mut stop = false;
    panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let stopping = d.cancel.load(std::sync::atomic::Ordering::Relaxed);
        ui.horizontal(|ui| {
            let what = d.queue.first().map(part_name).unwrap_or(tr("los últimos detalles").into());
            ui.say(RichText::new(tf!("Instalando {}", what)).font(bold(BODY)));
            let more = d.queue.len().saturating_sub(1);
            ui.say(muted(if stopping {
                tr("Parando…").to_string()
            } else if d.unpacking {
                tr("Colocando los archivos…").into()
            } else if d.total == 0 {
                tr("Conectando…").into()
            } else {
                let now = tf!("{} de {}", size(d.done), size(d.total));
                if more > 0 { tf!("{}, y luego {} más", now, more) } else { now }
            }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                stop = btn(Kind::Ghost, tr("Cancelar")).enabled(!stopping).show(ui).clicked();
            });
        });
        bar(ui, ui.available_width(), (d.total > 0 && !d.unpacking).then(|| d.done as f32 / d.total as f32));
    });
    if stop {
        d.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

// --- Episodios: piezas comunes ---------------------------------------------------------

/// Fotograma del episodio, o un dibujo si no tiene video.
fn poster(p: &egui::Painter, r: Rect, e: &Episode, round: CornerRadius) {
    p.rect_filled(r, round, pal().raised);
    match &e.thumb {
        Some(t) => cover(p, r, t, round, Color32::WHITE),
        None => {
            let s = (r.height() * 0.42).min(30.0);
            icon(p, Rect::from_center_size(r.center(), Vec2::splat(s)), if e.video { Icon::Film } else { Icon::Text }, MUTED.gamma_multiply(0.7));
        }
    }
    // Avance al pie de la imagen, como en las apps para ver series.
    let (done, total) = (e.done(), e.items.len());
    if done > 0 && total > 0 {
        let h = (r.height() * 0.035).clamp(3.0, 5.0);
        let b = Rect::from_min_max(pos2(r.left() + 7.0, r.bottom() - h - 6.0), pos2(r.right() - 7.0, r.bottom() - 6.0));
        mana(p, b, Some(done as f32 / total as f32), 0.0);
    }
}

/// Estado de un episodio en pocas palabras. En la lista lateral, `short`, hay menos sitio.
fn state(app: &App, e: &Episode, short: bool) -> (String, Color32) {
    let (done, total) = (e.done(), e.items.len());
    if let Some(r) = app.run.as_ref().filter(|r| r.current == Some(e.id)) {
        return match r.phase {
            Phase::Starting => (tr("Preparando…").into(), pal().gold),
            Phase::Listening => (tr("Escuchando el audio").into(), pal().gold),
            Phase::Voices => (tr("Reconociendo las voces").into(), pal().gold),
            Phase::Translating => (tf!("{} % traducido", done * 100 / total.max(1)), pal().gold),
        };
    }
    if app.run.as_ref().is_some_and(|r| r.queue.contains(&e.id)) {
        return (tr("En espera").into(), MUTED);
    }
    match &e.stage {
        Stage::Reading => (tr("Leyendo…").into(), MUTED),
        Stage::NeedsFfmpeg => (tr("Falta ffmpeg").into(), WARN),
        Stage::Unusable(w) => (w.clone(), pal().ember),
        Stage::Silent(_) if short => (tr("De oído").into(), pal().ember),
        Stage::Silent(_) => (tr("Sin subtítulos: lo escucharé").into(), pal().ember),
        Stage::Ready if done == 0 => (tn!("{} línea|{} líneas", total), MUTED),
        Stage::Ready if done < total && short => (tf!("{} de {}", thousands(done), thousands(total)), pal().gold),
        Stage::Ready if done < total => (tf!("{} de {} líneas", thousands(done), thousands(total)), pal().gold),
        Stage::Ready => match e.issues() {
            0 => (tr("Traducido").into(), GREEN),
            n if short => (tf!("{} por revisar", n), pal().ember),
            n => (tf!("Traducido, {} por revisar", n), pal().ember),
        },
    }
}

fn side_list(app: &mut App, ui: &mut Ui) {
    let series = app.series_name();
    ui.brief(RichText::new(if series.is_empty() { tr("Episodios") } else { &series }).font(bold(BODY)));
    ui.add_space(2.0);
    let names = app.short_names();
    let (mut pick, mut toggle): (Option<Id>, Option<Id>) = (None, None);
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (e, name) in app.eps.iter().zip(&names) {
            let selected = app.current == Some(e.id);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 56.0), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(Role::ListItem, true, selected, name));
            if resp.clicked() {
                pick = Some(e.id);
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let p = ui.painter();
            if selected {
                p.rect(rect, CornerRadius::same(12), pal().accent_dim, Stroke::new(1.0, pal().accent.gamma_multiply(0.6)), StrokeKind::Inside);
            } else if resp.hovered() || resp.has_focus() {
                p.rect_filled(rect, CornerRadius::same(12), pal().raised);
            }
            if e.usable() {
                let c = Rect::from_center_size(pos2(rect.left() + 19.0, rect.center().y), Vec2::splat(18.0));
                let cr = ui.interact(c.expand(6.0), ui.scope_id().with(("on", e.id)), Sense::click());
                cr.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, e.on, tf!("Incluir {}", name)));
                if cr.clicked() {
                    toggle = Some(e.id);
                }
                check_box(p, c, e.on, cr.hovered() || cr.has_focus());
                cr.tip(tr("Incluir al traducir y exportar"));
            }
            let pic = Rect::from_min_size(pos2(rect.left() + 37.0, rect.center().y - 19.0), vec2(68.0, 38.0));
            poster(p, pic, e, CornerRadius::same(6));
            let x = pic.right() + 10.0;
            let col = |y: f32, h: f32| Rect::from_min_max(pos2(x, rect.top() + y), pos2(rect.right() - 8.0, rect.top() + y + h));
            let (sub, color) = state(app, e, true);
            clipped(ui, col(9.0, 20.0), name, bold(BODY), TEXT, 1);
            clipped(ui, col(28.0, 17.0), &sub, font(SMALL), color, 1);
            resp.tip(&e.name);
        }
    });
    if let Some(e) = toggle.and_then(|id| app.ep_mut(id)) {
        e.on = !e.on;
        app.export = Default::default();
    } else if pick.is_some() {
        app.select(pick);
    }
}

/// El fotograma con los subtítulos dibujados, tal como se verá.
fn frame_box(app: &App, ui: &mut Ui, w: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(w, w * 9.0 / 16.0), Sense::hover());
    let p = ui.painter();
    let round = CornerRadius::same(12);
    p.rect_filled(rect, round, Color32::BLACK);
    if let (None, Some(t)) = (&app.preview.tex, app.cur().and_then(|e| e.thumb.as_ref())) {
        cover(p, rect, t, round, Color32::from_gray(70));
    }
    let note = |t: &str| {
        let g = block(p, t, font(SMALL), MUTED, rect.width() - 40.0);
        p.galley(rect.center() - g.size() / 2.0, g, MUTED);
    };
    match (&app.preview.tex, &app.preview.error) {
        _ if !app.ffmpeg => note(tr("Instala ffmpeg en Motor para ver el fotograma.")),
        (_, Some(e)) => note(&tf!("No pude dibujar este fotograma. {}", e)),
        (Some(t), _) => cover(p, rect, t, round, Color32::WHITE),
        _ => note(tr("Cargando el fotograma…")),
    }
    p.rect_stroke(rect, round, Stroke::new(1.0, pal().line), StrokeKind::Inside);
}
