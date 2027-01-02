//! Episodios: la bienvenida y la colección.

use eframe::egui::{
    self, pos2, vec2, Align, Color32, ComboBox, CornerRadius, Layout, Rect, RichText, Role, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
};

use super::*;
use crate::app::{Cover, Stage};
use crate::art::{emblem, ground, Pose};
use crate::layers::{self, Env, Scene, What};
use crate::theme::motto as theme_motto;

pub fn show(app: &mut App, ui: &mut Ui, frame: &eframe::Frame, hovering: bool) {
    needs(app, ui);
    if app.eps.is_empty() {
        welcome(app, ui, frame, hovering);
        return;
    }
    let locked = app.run.is_some();
    let (mut remove, mut track, mut audio, mut toggle, mut point) = (None, None, None, None, None);
    let names = app.short_names();
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let full = ui.available_width() - 8.0;
        hero(app, ui, frame, locked, full);
        ui.add_space(20.0);
        section(ui, tr("Episodios"));
        ui.add_space(2.0);
        const GAP: f32 = 14.0;
        let cols = (((full + GAP) / (214.0 + GAP)) as usize).max(1);
        let w = (full - GAP * (cols - 1) as f32) / cols as f32;
        // Solo hace falta elegir pista cuando hay más de una.
        let tracks = app.eps.iter().any(pick_track);
        let size = vec2(w, w * 9.0 / 16.0 + if tracks { 104.0 } else { 62.0 });
        for (row, names) in app.eps.chunks(cols).zip(names.chunks(cols)) {
            let (line, _) = ui.allocate_exact_size(vec2(full, size.y), Sense::hover());
            if !ui.is_rect_visible(line) {
                continue;
            }
            for (k, (e, name)) in row.iter().zip(names).enumerate() {
                let rect = Rect::from_min_size(line.min + vec2(k as f32 * (w + GAP), 0.0), size);
                match card(app, ui, rect, e, name, locked) {
                    Some(Hit::Remove) => remove = Some(e.id),
                    Some(Hit::Toggle) => toggle = Some(e.id),
                    Some(Hit::Track(k)) => track = Some((e.id, k)),
                    Some(Hit::Audio) => audio = Some(e.id),
                    Some(Hit::Point) if e.thumb.is_some() => point = Some(e.id),
                    _ => {}
                }
            }
        }
    });
    if point.is_some() && point != app.cover.now {
        app.cover = Cover { before: app.cover.now, now: point, since: std::time::Instant::now() };
    }
    if let Some(id) = remove {
        app.remove(id);
    }
    if let Some((id, k)) = track {
        app.use_track(id, k);
    }
    if let Some(id) = audio {
        app.use_audio(id);
    }
    if let Some(e) = toggle.and_then(|id| app.ep_mut(id)) {
        e.on = !e.on;
        app.export = Default::default();
    }
}

/// El hueco del personaje, en el centro del círculo.
fn vacancy(app: &App, ui: &mut Ui, p: &egui::Painter, c: egui::Pos2, h: f32, frame: &eframe::Frame) {
    glow(p, c + vec2(0.0, h * 0.10), h * 0.34, pal().bg.gamma_multiply(0.95));
    emblem(p, &app.art, c - vec2(0.0, h * 0.03), h * 0.24, h * 0.4);
    let hint = crate::skins::suits(&app.skins.id).map_or(tr("Suelta una imagen suya").to_string(), |who| tf!("Va bien con {}", who));
    write(p, c + vec2(0.0, h * 0.03), egui::Align2::CENTER_CENTER, tr("Aquí va tu personaje"), bold(HEAD), TEXT);
    write(p, c + vec2(0.0, h * 0.03 + 24.0), egui::Align2::CENTER_CENTER, &hint, font(BODY), MUTED);
    // El botón mide lo que pida su texto: se centra solo.
    let b = Rect::from_center_size(c + vec2(0.0, h * 0.03 + 64.0), vec2(260.0, 40.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(b).layout(Layout::top_down(Align::Center)), |ui| {
        if btn(Kind::Secondary, tr("Elegir imagen")).icon(Icon::Image).show(ui).clicked() {
            app.bus.pick_art(dialog(frame));
        }
    });
}

/// La portada: el fondo y sus capas. Sin personaje devuelve el centro y el alto de su hueco.
pub fn stage(app: &App, p: &egui::Painter, rect: Rect, open: f32, turn: f32, radius: f32) -> Option<(egui::Pos2, f32)> {
    ground(p, rect, &app.art, CornerRadius::same(radius as u8));
    let layers = app.layers(Scene::Cover, rect.size(), Pose::Home);
    let env = Env { turn, charge: open, color: pal().ember.gamma_multiply(0.45 + 0.4 * open), ..Env::still(&app.art, Scene::Cover) };
    layers::show(p, rect, radius, Scene::Cover, &layers, &env);
    if !app.art.pics.is_empty() {
        return None;
    }
    let ring = layers.iter().find(|l| l.what == What::Circle && !l.hidden)?.place(rect, &app.art)?;
    Some((ring.center(), ring.height() / 0.94))
}

/// La frase de la bienvenida. Devuelve por dónde sigue el texto.
pub fn motto(p: &egui::Painter, rect: Rect, k: f32, [a, b]: &[String; 2], size: f32) -> f32 {
    let base = k * (rect.width() / k / 1130.0).clamp(0.72, 1.0);
    let (left, y, tall) = (rect.left() + 44.0 * base, rect.center().y - 128.0 * base, 58.0 * base * size);
    // Que no se meta debajo del personaje: si no cabe, se encoge.
    let most = rect.width() * 0.60;
    let line = |text: &str, color| {
        let g = line(p, text, theme_motto(tall), color);
        if g.size().x > most { line(p, text, theme_motto(tall * most / g.size().x), color) } else { g }
    };
    let (first, second) = (line(a, TEXT), line(b, pal().accent_hot));
    let top = y - 33.0 * base * size;
    p.galley(pos2(left, top + (tall * 1.1 - first.size().y) / 2.0), first, TEXT);
    p.galley(pos2(left, top + tall * 1.07 + (tall * 1.1 - second.size().y) / 2.0), second, TEXT);
    top + tall * 2.3 + 12.0 * base
}

fn welcome(app: &mut App, ui: &mut Ui, frame: &eframe::Frame, hovering: bool) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let open = ui.ctx().animate_bool_with_time(ui.scope_id().with("drop"), hovering, 0.35);
    let p = ui.painter().with_clip_rect(rect);
    let round = CornerRadius::same(22);
    let turn = if open > 0.0 { ui.input(|i| i.time) as f32 * 0.4 } else { 0.0 };
    if let Some((c, h)) = stage(app, &p, rect, open, 0.2 + turn % (std::f32::consts::TAU * 5.0), 22.0) {
        vacancy(app, ui, &p, c, h, frame);
    }
    if open > 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    p.rect_stroke(rect, round, Stroke::new(1.0 + open, pal().line.lerp_to_gamma(pal().accent_hot, open)), StrokeKind::Inside);

    let k = (rect.width() / 1130.0).clamp(0.72, 1.0);
    let left = rect.left() + 44.0 * k;
    let now = &app.skins.now;
    let words = if hovering { [tr("Suéltalo").into(), tr("aquí mismo").into()] } else { now.motto.clone() };
    let y = motto(&p, rect, 1.0, &words, now.motto_size);
    let about = tr("Suelta aquí tus episodios o tus subtítulos. AniSub los traduce en tu PC, sin internet, y los deja listos para VLC. Si un video no trae subtítulos, lo escucha en japonés.");
    let g = block(&p, about, font(16.0), TEXT, (rect.width() * 0.42).max(330.0));
    let h = g.size().y;
    p.galley(pos2(left, y), g, TEXT);
    let row = Rect::from_min_size(pos2(left, y + 20.0 * k + h), vec2(520.0, 44.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)), |ui| {
        if btn(Kind::Primary, tr("Elegir archivos")).icon(Icon::Plus).tall().show(ui).clicked() {
            app.bus.pick_files(dialog(frame));
        }
        if btn(Kind::Secondary, tr("Elegir una carpeta")).icon(Icon::Folder).tall().show(ui).clicked() {
            app.bus.pick_folder_of_episodes(dialog(frame));
        }
    });
    p.text(pos2(left, row.bottom() + 26.0), egui::Align2::LEFT_CENTER, ".mkv   .mp4   .srt   .vtt   .ass", mono(SMALL), MUTED);
}

/// Portada de la serie: el fotograma del episodio señalado y las acciones de siempre.
fn hero(app: &mut App, ui: &mut Ui, frame: &eframe::Frame, locked: bool, w: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(w, 236.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let round = CornerRadius::same(22);
    let t = (app.cover.since.elapsed().as_secs_f32() / 0.35).min(1.0);
    let pic = |id: Option<Id>| id.and_then(|id| app.ep(id)).and_then(|e| e.thumb.as_ref());
    let now = pic(app.cover.now).or_else(|| app.eps.iter().find_map(|e| e.thumb.as_ref()));
    let layers = app.layers(Scene::Header, rect.size(), Pose::Home);
    let frame_on = now.filter(|_| layers.iter().any(|l| l.what == What::Frame && !l.hidden));
    if frame_on.is_some() {
        p.rect_filled(rect, round, pal().surface);
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
    } else {
        ground(&p, rect, &app.art, round);
    }
    let env = Env { frame: now.map(|new| (pic(app.cover.before), new, t)), ..Env::still(&app.art, Scene::Header) };
    layers::show(&p, rect, 22.0, Scene::Header, &layers, &env);
    p.rect_stroke(rect, round, Stroke::new(1.0, pal().line), StrokeKind::Inside);

    let (lines, done) = app.eps.iter().fold((0, 0), |(a, b), e| (a + e.items.len(), b + e.done()));
    let deaf = app.eps.iter().filter(|e| e.silent()).count();
    let mut facts = vec![tn!("{} episodio|{} episodios", app.eps.len())];
    if lines > 0 {
        facts.push(tn!("{} línea|{} líneas", lines));
    }
    if deaf > 0 {
        facts.push(tf!("{} sin subtítulos", deaf));
    }
    if done > 0 {
        facts.push(tf!("{} % en {}", (done * 100 / lines.max(1)).max(1), app.lang().label));
    }
    let series = app.series_name();
    let at = |y: f32, h: f32| Rect::from_min_size(rect.min + vec2(28.0, y), vec2(w * 0.56, h));
    let name = if series.is_empty() { tr("Tus episodios") } else { &series };
    let long = name.chars().count() > 24;
    clipped(ui, at(30.0, if long { 84.0 } else { 52.0 }), name, display(if long { 31.0 } else { HERO }), TEXT, if long { 2 } else { 1 });
    clipped(ui, at(if long { 120.0 } else { 88.0 }, 22.0), &facts.join("  ·  "), font(BODY), MUTED, 1);
    let any = app.eps.iter().any(|e| e.on);
    ui.scope_builder(egui::UiBuilder::new().max_rect(at(172.0, 40.0)).layout(Layout::left_to_right(Align::Center)), |ui| {
        if btn(Kind::Secondary, tr("Agregar")).icon(Icon::Plus).show(ui).clicked() {
            app.bus.pick_files(dialog(frame));
        }
        if btn(Kind::Secondary, tr("Carpeta")).icon(Icon::Folder).show(ui).clicked() {
            app.bus.pick_folder_of_episodes(dialog(frame));
        }
        if btn(Kind::Ghost, if any { tr("Desmarcar todos") } else { tr("Marcar todos") }).show(ui).clicked() {
            app.eps.iter_mut().for_each(|e| e.on = !any);
            app.export = Default::default();
        }
        if btn(Kind::Ghost, tr("Quitar todos")).enabled(!locked).show(ui).clicked() {
            for id in app.eps.iter().map(|e| e.id).collect::<Vec<_>>() {
                app.remove(id);
            }
        }
    });
}

/// Hay algo que elegir: varias pistas, o la app no supo cuál usar.
fn pick_track(e: &Episode) -> bool {
    e.tracks.len() > 1 || ((e.silent() || matches!(e.stage, Stage::Unusable(_))) && e.tracks.iter().any(|t| !t.is_image()))
}

enum Hit {
    Remove,
    Toggle,
    Track(usize),
    Audio,
    Point,
}

fn card(app: &App, ui: &mut Ui, rect: Rect, e: &Episode, name: &str, locked: bool) -> Option<Hit> {
    let pic = Rect::from_min_size(rect.min, vec2(rect.width(), rect.width() * 9.0 / 16.0));
    let text = Rect::from_min_max(pic.left_bottom(), pos2(rect.right(), pic.bottom() + 52.0));
    let hit = ui.interact(pic.union(text), ui.scope_id().with(("card", e.id)), Sense::click());
    hit.widget_info(|| WidgetInfo::selected(Role::CheckBox, e.usable(), e.on, tf!("Incluir {}", name)));
    let mut out = (hit.clicked() && e.usable()).then_some(Hit::Toggle);
    let hot = hit.hovered() || hit.has_focus();
    let round = CornerRadius::same(14);
    // La tarjeta crece un poco al señalarla.
    let lift = ui.ctx().animate_bool_with_time(hit.id.with("lift"), hot, 0.12);
    let shown = pic.expand(3.0 * lift);
    let p = ui.painter();
    if lift > 0.0 {
        p.add(egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha((150.0 * lift) as u8) }.as_shape(shown, round));
    }
    poster(p, shown, e, round);
    let on = e.on && e.usable();
    if !on {
        p.rect_filled(shown, round, pal().bg.gamma_multiply(0.64));
    }
    p.rect_stroke(shown, round, Stroke::new(1.0 + lift, pal().line.lerp_to_gamma(pal().accent_hot, if e.usable() { lift } else { 0.0 })), StrokeKind::Inside);
    if e.usable() {
        check_box(p, Rect::from_min_size(pic.min + vec2(9.0, 9.0), Vec2::splat(20.0)), e.on, hot);
    }
    if e.silent() {
        let r = Rect::from_min_size(pic.left_bottom() + vec2(9.0, -35.0), Vec2::splat(26.0));
        p.circle_filled(r.center(), 13.0, Color32::from_black_alpha(190));
        icon(p, r.shrink(5.0), Icon::Ear, pal().ember);
    }

    let (sub, color) = state(app, e, false);
    let row = |y: f32, h: f32| Rect::from_min_size(pic.left_bottom() + vec2(3.0, y), vec2(rect.width() - 6.0, h));
    clipped(ui, row(9.0, 20.0), name, bold(BODY), if on || !e.usable() { TEXT } else { MUTED }, 1);
    clipped(ui, row(29.0, 18.0), &sub, font(SMALL), color, 1);
    hit.on_hover_ui(|ui| {
        ui.say(&e.name);
        if let Stage::Unusable(w) = &e.stage {
            ui.say(RichText::new(w).color(pal().ember));
        } else if e.silent() {
            ui.say(small(tr("No trae subtítulos de los que partir. Al traducirlo escucharé el audio y los escribiré yo.")));
        } else if e.restored > 0 {
            ui.say(small(tn!("Recuperé {} línea ya traducida|Recuperé {} líneas ya traducidas", e.restored)));
        }
    });

    // Va después de la tarjeta para quedar por encima al recibir el clic.
    if !locked {
        let r = Rect::from_min_size(pic.right_top() + vec2(-36.0, 7.0), Vec2::splat(28.0));
        let x = ui.interact(r, ui.scope_id().with(("quit", e.id)), Sense::click());
        x.widget_info(|| WidgetInfo::labeled(Role::Button, true, tf!("Quitar {}", name)));
        let over = x.hovered() || x.has_focus();
        if hot || over {
            ui.painter().circle_filled(r.center(), 13.0, if over { pal().accent } else { Color32::from_black_alpha(190) });
            icon(ui.painter(), r.shrink(8.0), Icon::Close, pal().on_accent);
        }
        if x.tip(tr("Quitar de la lista")).clicked() {
            out = Some(Hit::Remove);
        }
    }
    if pick_track(e) {
        ui.scope_builder(egui::UiBuilder::new().max_rect(row(52.0, 34.0)), |ui| {
            ui.add_enabled_ui(!locked, |ui| {
                let hearing = e.track.is_none() && (e.silent() || e.doc.as_ref().is_some_and(|d| d.is_spoken()));
                let now = match e.track.and_then(|k| e.tracks.get(k)) {
                    Some(t) => t.label(),
                    None if hearing => tr("De oído").into(),
                    None => tr("Elegir pista").into(),
                };
                ComboBox::from_id_salt(("track", e.id)).height(LIST).width(rect.width() - 8.0).truncate().selected_text(plain(ui, now)).show_ui(ui, |ui| {
                    for (k, t) in e.tracks.iter().enumerate() {
                        ui.add_enabled_ui(!t.is_image(), |ui| {
                            if ui.selectable_label(e.track == Some(k), plain(ui, t.label())).clicked() && e.track != Some(k) {
                                out = Some(Hit::Track(k));
                            }
                        });
                    }
                    if e.audio.is_some() && ui.selectable_label(hearing, plain(ui, tr("De oído, desde el audio"))).clicked() && !hearing {
                        out = Some(Hit::Audio);
                    }
                });
            });
        });
    }
    out.or(hot.then_some(Hit::Point))
}

pub fn actions(app: &mut App, ui: &mut Ui) {
    let reading = app.eps.iter().filter(|e| e.stage == Stage::Reading).count();
    let ready = app.eps.iter().filter(|e| e.usable()).count();
    let on = app.eps.iter().filter(|e| e.usable() && e.on).count();
    ui.say(muted(if reading > 0 {
        tn!("Leyendo {} archivo…|Leyendo {} archivos…", reading)
    } else {
        tf!("{} de {} para traducir. Haz clic en una tarjeta para incluirla o dejarla fuera.", on, ready)
    }));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if btn(Kind::Primary, tr("Continuar")).icon(Icon::Right).tall().enabled(on > 0).show(ui).clicked() {
            app.step = Step::Translate;
        }
    });
}
