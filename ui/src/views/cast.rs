//! Traducir: elegir idioma y lanzar el conjuro.

use std::sync::atomic::Ordering;

use eframe::egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
};

use super::*;
use crate::art::{emblem, ground, Pose};
use crate::layers::{self, Env, Scene};

pub fn show(app: &mut App, ui: &mut Ui) {
    if app.run.is_some() {
        casting(app, ui);
        return;
    }
    needs(app, ui);
    if let Some(e) = app.run_error.clone() {
        if notice(ui, RED, Icon::Warn, &tf!("{} Lo ya traducido está guardado.", e), Some((tr("Entendido"), true))) {
            app.run_error = None;
        }
        ui.add_space(8.0);
    }
    let full = ui.available_rect_before_wrap();
    let side = if full.width() > 940.0 { (full.width() * 0.33).min(400.0) } else { 0.0 };
    let left = Rect::from_min_max(full.min, pos2(full.right() - if side > 0.0 { side + 18.0 } else { 0.0 }, full.bottom()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 8.0);
            languages(app, ui);
            ui.add_space(16.0);
            helpers(app, ui);
            styles(app, ui);
        });
    });
    if side > 0.0 {
        let r = Rect::from_min_max(pos2(full.right() - side, full.top()), full.max);
        let p = ui.painter().with_clip_rect(r);
        let round = CornerRadius::same(22);
        ground(&p, r, &app.art, round);
        let layers = app.layers(Scene::Side, r.size(), Pose::Cast);
        layers::show(&p, r, 22.0, Scene::Side, &layers, &Env::still(&app.art, Scene::Side));
        if app.art.pics.is_empty() {
            let h = (r.height() * 0.86).min(side * 1.32);
            emblem(&p, &app.art, pos2(r.center().x, r.bottom() - h * 0.36), h * 0.34, side * 0.7);
        }
        p.rect_stroke(r, round, Stroke::new(1.0, pal().line), StrokeKind::Inside);
    }
    ui.advance_cursor_after_rect(full);
}

/// Los ocho idiomas, cada uno con su nombre en su idioma.
fn languages(app: &mut App, ui: &mut Ui) {
    section(ui, tr("¿A qué idioma?"));
    ui.add_space(2.0);
    let hello = [
        ("es-419", "¡Hola a todos!"), ("es-ES", "¡Hola a todos!"), ("en", "Hi, everyone!"), ("pt-BR", "Olá, pessoal!"), ("fr", "Salut tout le monde !"),
        ("ar", "مرحبا بالجميع"), ("it", "Ciao a tutti!"), ("de", "Hallo zusammen!"),
    ];
    const GAP: f32 = 10.0;
    let full = ui.available_width();
    let cols = ((full + GAP) / (176.0 + GAP)).floor().max(2.0) as usize;
    let w = (full - GAP * (cols - 1) as f32) / cols as f32;
    let mut pick = None;
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    for row in LANGS.chunks(cols) {
        ui.horizontal(|ui| {
            for l in row {
                let on = app.set.lang == l.code;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 68.0), Sense::click());
                resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, l.label));
                let hot = resp.hovered() || resp.has_focus();
                let p = ui.painter();
                let round = CornerRadius::same(14);
                if on {
                    gloss(p, r, 14.0, false);
                } else {
                    p.rect(r, round, if hot { pal().raised } else { pal().surface }, Stroke::new(1.0, if hot { pal().accent_hot } else { pal().line }), StrokeKind::Inside);
                }
                let tag = line(p, l.tag.to_uppercase(), bold(SMALL - 1.5), if on { pal().on_accent } else { pal().gold });
                // Abajo, junto al saludo: arriba el nombre necesita todo el ancho.
                let tr = Rect::from_min_size(pos2(r.right() - tag.size().x - 22.0, r.bottom() - 28.0), vec2(tag.size().x + 12.0, 18.0));
                p.rect(tr, CornerRadius::same(9), Color32::from_black_alpha(if on { 60 } else { 0 }), Stroke::new(1.0, if on { Color32::from_white_alpha(90) } else { pal().gold.gamma_multiply(0.5) }), StrokeKind::Inside);
                p.galley(tr.center() - tag.size() / 2.0, tag, pal().gold);
                let room = |y: f32, h: f32, cut: f32| Rect::from_min_max(pos2(r.left() + 14.0, r.top() + y), pos2(r.right() - cut, r.top() + y + h));
                clipped(ui, room(9.0, 24.0, 10.0), l.label, bold(BODY + 0.5), if on { pal().on_accent } else { TEXT }, 1);
                let hi = hello.iter().find(|h| h.0 == l.code).map_or("", |h| h.1);
                clipped(ui, room(37.0, 20.0, tr.width() + 16.0), hi, font(SMALL + 0.5), if on { pal().on_accent.gamma_multiply(0.85) } else { MUTED }, 1);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pick = Some(l.code);
                }
            }
        });
    }
    if let Some(c) = pick {
        app.set_lang(c);
    }
}

/// Lo que ayuda a traducir bien: glosario, voces y modelo.
fn helpers(app: &mut App, ui: &mut Ui) {
    section(ui, tr("Para que salga bien"));
    ui.add_space(2.0);
    let mut go = None;
    panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 12.0;
        let row = |ui: &mut Ui, i: Icon, name: &str, what: String, color: Color32, action: &str| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
            let c = Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), Vec2::splat(36.0));
            ui.painter().circle_filled(c.center(), 18.0, pal().raised);
            icon(ui.painter(), c.shrink(9.0), i, pal().gold);
            let text = |y: f32, h: f32| Rect::from_min_max(pos2(r.left() + 50.0, r.top() + y), pos2(r.right() - 136.0, r.top() + y + h));
            clipped(ui, text(0.0, 19.0), name, bold(BODY), TEXT, 1);
            clipped(ui, text(19.0, 18.0), &what, font(SMALL + 0.5), color, 1);
            let b = Rect::from_min_max(pos2(r.right() - 130.0, r.top()), r.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(b).layout(Layout::right_to_left(Align::Center)), |ui| {
                btn(Kind::Secondary, action).show(ui).clicked()
            })
            .inner
        };
        let g = &app.gloss;
        let (what, color) = match &g.path {
            Some(_) => {
                let t = g.g.title.clone().filter(|t| !t.is_empty()).unwrap_or(tr("Sin título").into());
                (format!("{t} · {}", tn!("{} personaje|{} personajes", g.g.characters.len())), MUTED)
            }
            None => (tr("Sin glosario. Con uno, los nombres y el género salen mejor.").into(), pal().ember),
        };
        if row(ui, Icon::Book, tr("Glosario"), what, color, if g.path.is_some() { tr("Editar") } else { tr("Elegir") }) {
            go = Some(Step::Glossary);
        }
        let (what, color) = match app.model() {
            Some(m) => (format!("{} · {}", m.name, size(m.size)), MUTED),
            None => (tr("Todavía no hay modelo").into(), pal().ember),
        };
        if row(ui, Icon::Gear, tr("Modelo"), what, color, tr("Cambiar")) {
            go = Some(Step::Engine);
        }
        if !app.lang().marks_speaker() {
            return;
        }
        ui.separator();
        switch(
            ui,
            &mut app.set.voices,
            tr("Reconocer las voces"),
            tr("Oye cada línea para saber si habla una mujer o un hombre, y así escribir \"cansada\" o \"cansado\". Si no está claro, te lo pregunta en Revisar."),
        );
    });
    if let Some(s) = go {
        app.step = s;
    }
}

fn styles(app: &mut App, ui: &mut Ui) {
    let Some(e) = app.cur().filter(|e| !e.styles.is_empty()) else { return };
    let rows: Vec<_> = e.styles.iter().map(|s| (s.name.clone(), s.lines, s.translate)).collect();
    let mut change = None;
    ui.add_space(16.0);
    section(ui, tr("Qué se traduce"));
    ui.say(small(tr("Estilos del .ass. Las canciones quedan fuera salvo que las marques.")));
    ui.horizontal_wrapped(|ui| {
        for (name, n, mut on) in rows {
            if check(ui, &mut on, &format!("{name} ({n})")).changed() {
                change = Some((name, on));
            }
            ui.add_space(8.0);
        }
    });
    if let Some((n, on)) = change {
        app.toggle_style(&n, Some(on), None);
    }
}

/// Mientras trabaja: el círculo, lo que se está traduciendo y cuánto falta.
fn casting(app: &mut App, ui: &mut Ui) {
    if app.setup.is_some() {
        setup_progress(app, ui);
        ui.add_space(8.0);
    }
    let Some(r) = &app.run else { return };
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let p = ui.painter().with_clip_rect(rect);
    let round = CornerRadius::same(22);
    let time = ui.input(|i| i.time) as f32;
    let role = if r.phase == Phase::Listening || r.phase == Phase::Voices { Pose::Listen } else { Pose::Cast };
    // El círculo gira mientras el modelo trabaja y se llena con el avance.
    let foot = rect.bottom() - 156.0;
    ground(&p, rect, &app.art, round);
    let layers = app.layers(Scene::Run, rect.size(), role);
    let pulse = 0.5 + 0.5 * (time * 1.6).sin();
    let bob = (time * 1.3).sin() * 4.0;
    let env = Env {
        turn: (time * 0.25) % (std::f32::consts::TAU * 5.0),
        charge: r.fraction(),
        glow: 0.20 + 0.10 * pulse,
        bob,
        ..Env::still(&app.art, Scene::Run)
    };
    layers::show(&p, rect, 22.0, Scene::Run, &layers, &env);
    if app.art.pics.is_empty() {
        let h = (foot - rect.top() + 26.0).max(200.0);
        emblem(&p, &app.art, pos2(rect.center().x, rect.top() + h * 0.64 + bob), h * 0.30, h);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));

    // Porcentaje y tiempo, en la esquina.
    let name = r.current.and_then(|id| app.eps.iter().position(|e| e.id == id)).map(|k| app.short_names()[k].clone());
    let tl = rect.min + vec2(28.0, 24.0);
    p.text(tl, Align2::LEFT_TOP, format!("{:.0} %", r.fraction() * 100.0), display(52.0), TEXT);
    let doing = match (r.phase, &name) {
        (_, None) | (Phase::Starting, _) => tr("Preparando…").to_string(),
        (Phase::Listening, Some(n)) => tf!("Escuchando {}", n),
        (Phase::Voices, Some(n)) => tf!("Reconociendo las voces de {}", n),
        (Phase::Translating, Some(n)) => tf!("Traduciendo {}", n),
    };
    write(&p, tl + vec2(2.0, 66.0), Align2::LEFT_TOP, doing, bold(HEAD), TEXT);
    let left = match (r.phase, r.remaining()) {
        (Phase::Listening, _) => tr("Escribo lo que oigo; luego lo traduzco").to_string(),
        (_, None) if r.last.is_none() => tr("Cargando el modelo en memoria…").into(),
        (_, None) => tr("Midiendo la velocidad…").into(),
        (_, Some(d)) => roughly(d),
    };
    write(&p, tl + vec2(2.0, 92.0), Align2::LEFT_TOP, left, font(BODY), pal().gold);
    let corner = pos2(rect.right() - 28.0, rect.top() + 30.0);
    write(&p, corner, Align2::RIGHT_TOP, app.lang().label, bold(HEAD), TEXT);
    if !r.queue.is_empty() {
        write(&p, corner + vec2(0.0, 26.0), Align2::RIGHT_TOP, tn!("{} episodio en espera|{} episodios en espera", r.queue.len()), font(BODY), MUTED);
    }

    // Lo que se acaba de traducir, como un subtítulo.
    let w = (rect.width() - 80.0).min(860.0);
    let sub = Rect::from_min_size(pos2(rect.center().x - w / 2.0, foot + 6.0), vec2(w, 106.0));
    paint_rect(&p, sub, 16.0, |_| Color32::from_black_alpha(150));
    p.rect_stroke(sub, CornerRadius::same(16), Stroke::new(1.0, Color32::from_white_alpha(22)), StrokeKind::Inside);
    let middle = |y: f32, text: String, f: egui::FontId, color: Color32, rows: usize| {
        if crate::bidi::needed(&text) {
            let g = crate::bidi::lay(&p, &text, &f, color, w - 40.0, rows, Align::Center);
            p.galley(pos2(sub.left() + 20.0, sub.top() + y), g, color);
            return;
        }
        let mut job = egui::text::LayoutJob::simple(text, f, color, w - 40.0);
        job.wrap.max_rows = rows;
        job.halign = Align::Center;
        let g = p.layout_job(job);
        p.galley(pos2(sub.center().x, sub.top() + y), g, color);
    };
    match &r.last {
        Some((from, to)) => {
            middle(13.0, from.clone(), font(BODY), MUTED, 1);
            middle(38.0, to.replace("\\N", " "), bold(20.0), TEXT, 2);
        }
        None => middle(38.0, "…".into(), bold(20.0), MUTED, 1),
    }
    mana(&p, Rect::from_min_size(pos2(rect.left() + 28.0, rect.bottom() - 28.0), vec2(rect.width() - 56.0, 8.0)), Some(r.fraction()), time);
    p.rect_stroke(rect, round, Stroke::new(1.0, pal().line), StrokeKind::Inside);
}

pub fn actions(app: &mut App, ui: &mut Ui) {
    if let Some(r) = &app.run {
        let stopping = r.cancel.load(Ordering::Relaxed);
        ui.say(muted(if stopping {
            tr("Termino las líneas que están a medias y paro…").to_string()
        } else {
            tr("Puedes seguir usando la app. El avance se guarda solo.").into()
        }));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if btn(Kind::Secondary, tr("Detener")).icon(Icon::Stop).tall().enabled(!stopping).show(ui).clicked() {
                r.cancel.store(true, Ordering::Relaxed);
            }
        });
        return;
    }
    let (mut n, mut lines, mut deaf) = (0, 0, 0);
    for e in app.pending() {
        n += 1;
        lines += e.items.len() - e.done();
        deaf += e.silent() as usize;
    }
    let model = app.has_model();
    let ear = deaf == 0 || app.listener;
    let translated = app.eps.iter().any(|e| e.on && e.done() > 0);
    let redo = app.eps.iter().filter(|e| e.on && e.ready()).flat_map(|e| &e.items).filter(|i| i.target.is_some() && !i.edited).count();
    if app.confirm_redo && redo > 0 {
        ui.say(RichText::new(tn!("Se borra {} línea y se traduce otra vez. Lo que corregiste a mano se queda.|Se borran {} líneas y se traducen otra vez. Lo que corregiste a mano se queda.", redo)).color(pal().ember));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if btn(Kind::Primary, tr("Traducir de nuevo")).tall().enabled(model && ear).show(ui).clicked() {
                app.redo();
            }
            if btn(Kind::Secondary, tr("Cancelar")).tall().show(ui).clicked() {
                app.confirm_redo = false;
            }
        });
        return;
    }
    ui.say(muted(if n == 0 {
        if translated { tr("Todo lo marcado está traducido.").to_string() } else { tr("Marca al menos un episodio.").into() }
    } else if !model {
        tr("Falta un modelo para empezar.").into()
    } else if !ear {
        tr("Falta el reconocedor de voz para los que no traen subtítulos.").into()
    } else {
        let mut parts = Vec::new();
        if lines > 0 {
            parts.push(tn!("{} línea por traducir|{} líneas por traducir", lines));
        }
        if deaf > 0 {
            parts.push(tn!("{} episodio de oído|{} episodios de oído", deaf));
        }
        tf!("{}, al {}", join(&parts), tr(app.lang().target))
    }));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if n == 0 && translated {
            if btn(Kind::Primary, tr("Revisar")).icon(Icon::Right).tall().show(ui).clicked() {
                app.step = Step::Review;
            }
        } else {
            let t = if n <= 1 { tr("Traducir").to_string() } else { tn!("Traducir {} episodio|Traducir {} episodios", n) };
            if btn(Kind::Primary, &t).icon(Icon::Spark).tall().enabled(n > 0 && model && ear).show(ui).clicked() {
                app.start();
            }
        }
        if redo > 0 && btn(Kind::Ghost, tr("Traducir de nuevo")).tall().enabled(model).show(ui).clicked() {
            app.confirm_redo = true;
        }
    });
}
