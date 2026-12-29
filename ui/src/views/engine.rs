//! Motor: lo que la app necesita para trabajar, el modelo que traduce y tus imágenes.

use std::sync::atomic::Ordering;

use anisub_core::engine::CHOICES;
use eframe::egui::{self, pos2, vec2, Align, Color32, CornerRadius, Layout, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo};

use super::*;

pub fn show(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        ui.say(RichText::new(tr("Motor")).font(display(30.0)));
        ui.say(muted(tr("Todo corre en tu PC y es gratis. Lo que falte se instala desde aquí.")));
        ui.add_space(8.0);
        parts(app, ui);
        ui.add_space(16.0);
        models(app, ui);
        ui.add_space(16.0);
        own_model(app, ui, frame);
        ui.add_space(16.0);
        ui.add_space(8.0);
    });
}

fn parts(app: &mut App, ui: &mut Ui) {
    section(ui, tr("Lo necesario"));
    if app.setup.is_some() {
        setup_progress(app, ui);
    }
    for (_, e) in &app.setup_errors {
        ui.para(RichText::new(tf!("No se pudo instalar. {}", e)).color(RED));
    }
    let free = app.setup.is_none();
    let on = matches!(app.ollama, Ollama::On(_));
    let rows = [
        (Part::Ffmpeg, Icon::Film, "ffmpeg", tr("Lee los videos y dibuja la vista previa"), app.ffmpeg, app.ffmpeg),
        (Part::Ollama, Icon::Spark, "Ollama", tr("Hace funcionar el modelo que traduce"), app.ollama_there || on, on),
        (Part::Listener, Icon::Ear, tr("Reconocedor de voz"), tr("Escribe lo que se dice cuando un video no trae subtítulos"), app.listener, app.listener),
    ];
    const GAP: f32 = 12.0;
    let w = (ui.available_width() - GAP * 2.0) / 3.0;
    let mut todo = None;
    let mut wake = false;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
    {
        for (k, (part, i, name, what, there, works)) in rows.into_iter().enumerate() {
            let r = Rect::from_min_size(all.min + vec2(k as f32 * (w + GAP), 0.0), vec2(w, 132.0));
            let p = ui.painter();
            card_bg(p, r);
            let c = r.min + vec2(32.0, 32.0);
            p.circle_filled(c, 17.0, pal().raised);
            icon(p, Rect::from_center_size(c, Vec2::splat(18.0)), i, if works { GREEN } else { pal().gold });
            clipped(ui, Rect::from_min_max(r.min + vec2(60.0, 20.0), pos2(r.right() - 12.0, r.top() + 44.0)), name, bold(BODY + 0.5), TEXT, 1);
            clipped(ui, Rect::from_min_max(r.min + vec2(16.0, 54.0), pos2(r.right() - 14.0, r.top() + 92.0)), what, font(SMALL + 0.5), MUTED, 2);
            let foot = Rect::from_min_max(pos2(r.left() + 16.0, r.bottom() - 40.0), r.max - vec2(12.0, 6.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(foot).layout(Layout::left_to_right(Align::Center)), |ui| {
                if works {
                    let (d, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icon(ui.painter(), d, Icon::Check, GREEN);
                    ui.say(RichText::new(tr("Instalado")).color(GREEN));
                } else if there {
                    if btn(Kind::Secondary, if app.opening { tr("Abriendo…") } else { tr("Encender") }).enabled(!app.opening).show(ui).clicked() {
                        wake = true;
                    }
                } else if btn(Kind::Secondary, &tf!("Instalar · {}", size(part_size(&part)))).icon(Icon::Download).enabled(free).show(ui).clicked() {
                    todo = Some(part);
                }
            });
        }
    }
    if wake {
        app.open_ollama();
    }
    if let Some(p) = todo {
        app.install(vec![p]);
    }
}

fn models(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        section(ui, tr("Modelo que traduce"));
        if icon_btn(ui, Icon::Refresh, tr("Volver a buscar modelos")).clicked() {
            app.bus.list_models(crate::app::OLLAMA.into());
        }
    });
    let mut have = if let Ollama::On(v) = &app.ollama { v.clone() } else { Vec::new() };
    have.sort_by_key(|m| CHOICES.iter().position(|c| c.name == m.name).unwrap_or(CHOICES.len()));
    let ready = matches!(app.ollama, Ollama::On(_));
    let free = app.setup.is_none() && app.run.is_none();
    let vram = anisub_core::media::nvidia_memory();
    let (mut pick, mut get) = (None, None);
    ui.spacing_mut().item_spacing.y = 8.0;
    // Primero los instalados; después, los recomendados que faltan.
    for m in &have {
        let c = CHOICES.iter().find(|c| c.name == m.name);
        let on = app.set.model == m.name;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), if free { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, free, on, &m.name));
        let hot = free && (resp.hovered() || resp.has_focus());
        let p = ui.painter();
        p.rect(r, CornerRadius::same(14), if on { pal().accent_dim } else if hot { pal().raised } else { pal().surface }, Stroke::new(1.0, if on { pal().accent_hot } else { pal().line }), StrokeKind::Inside);
        let dot = pos2(r.left() + 26.0, r.center().y);
        p.circle_stroke(dot, 9.0, Stroke::new(1.6, if on { pal().accent_hot } else { MUTED }));
        if on {
            p.circle_filled(dot, 5.0, pal().accent_hot);
        }
        let fits = anisub_core::engine::gpu_layers(m.size).is_some();
        let speed = match vram {
            Some(_) if fits => (tr("Cabe entero en tu gráfica"), GREEN),
            Some(_) => (tr("Más grande que tu gráfica: irá lento"), pal().ember),
            None => (tr("Sin gráfica NVIDIA: irá lento"), pal().ember),
        };
        let tag = line(p, speed.0, font(SMALL), speed.1);
        let tw = tag.size().x;
        p.galley(pos2(r.right() - 18.0 - tw, r.center().y - tag.size().y / 2.0), tag, speed.1);
        let text = |y: f32, h: f32| Rect::from_min_max(pos2(r.left() + 48.0, r.top() + y), pos2(r.right() - 36.0 - tw, r.top() + y + h));
        clipped(ui, text(11.0, 20.0), &format!("{}   {} · {}", c.map_or(m.name.as_str(), |c| c.title), m.params, size(m.size)), bold(BODY), TEXT, 1);
        clipped(ui, text(32.0, 18.0), c.map_or(tr("Instalado en tu Ollama"), |c| tr(c.why)), font(SMALL + 0.5), MUTED, 1);
        if free && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            pick = Some(m.name.clone());
        }
    }
    if ready && have.is_empty() {
        ui.say(muted(tr("Aún no tienes ninguno. El primero de la lista es el que mejor va en la mayoría de los PC.")));
    }
    for c in CHOICES.iter().filter(|c| !have.iter().any(|m| m.name == c.name)) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let p = ui.painter();
        p.rect(r, CornerRadius::same(14), Color32::TRANSPARENT, Stroke::new(1.0, pal().line), StrokeKind::Inside);
        let i = Rect::from_center_size(pos2(r.left() + 26.0, r.center().y), Vec2::splat(18.0));
        icon(p, i, Icon::Download, MUTED);
        let text = |y: f32, h: f32| Rect::from_min_max(pos2(r.left() + 48.0, r.top() + y), pos2(r.right() - 170.0, r.top() + y + h));
        clipped(ui, text(11.0, 20.0), &format!("{}   {}", c.title, size(c.bytes)), bold(BODY), TEXT, 1);
        clipped(ui, text(32.0, 18.0), tr(c.why), font(SMALL + 0.5), MUTED, 1);
        let b = Rect::from_min_max(pos2(r.right() - 164.0, r.top()), r.max - vec2(14.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(b).layout(Layout::right_to_left(Align::Center)), |ui| {
            if btn(Kind::Secondary, tr("Descargar")).enabled(free && ready).show(ui).clicked() {
                get = Some(c.name.to_string());
            }
        });
    }
    ui.horizontal(|ui| {
        ui.add_sized(vec2(330.0, 34.0), TextEdit::singleline(&mut app.other_model).hint_text(plain(ui, tr("Otro de ollama.com, p. ej. gemma3:4b"))).align(egui::Align2::LEFT_CENTER));
        let name = app.other_model.trim().to_string();
        if btn(Kind::Ghost, tr("Descargar ese")).enabled(free && ready && !name.is_empty()).show(ui).clicked() {
            get = Some(name);
            app.other_model.clear();
        }
    });
    if let Some(m) = pick {
        app.set.model = m;
    }
    if let Some(m) = get {
        app.install(vec![Part::Model(m)]);
    }
}

fn own_model(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    section(ui, tr("Tu propio modelo"));
    let ready = matches!(app.ollama, Ollama::On(_));
    panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.para(muted(tr("¿Tienes un modelo en un archivo .gguf? Elígelo y, si viene con uno, su Modelfile. La app lo registra en Ollama y queda en la lista de arriba.")));
        ui.add_space(4.0);
        let busy = app.import.busy.is_some();
        let short = |p: &Option<std::path::PathBuf>, none: &str| p.as_ref().and_then(|p| p.file_name()).map_or(none.to_string(), |n| n.to_string_lossy().into_owned());
        ui.add_enabled_ui(!busy && ready, |ui| {
            ui.horizontal(|ui| {
                if btn(Kind::Secondary, tr("Elegir .gguf")).icon(Icon::Folder).enabled(!busy && ready).show(ui).clicked() {
                    app.bus.pick_gguf(dialog(frame));
                }
                ui.brief(RichText::new(short(&app.import.gguf, tr("Ningún archivo"))).color(if app.import.gguf.is_some() { TEXT } else { MUTED }));
            });
            ui.horizontal(|ui| {
                if btn(Kind::Secondary, tr("Elegir Modelfile")).icon(Icon::Text).enabled(!busy && ready).show(ui).clicked() {
                    app.bus.pick_modelfile(dialog(frame));
                }
                ui.brief(RichText::new(short(&app.import.modelfile, tr("Opcional"))).color(if app.import.modelfile.is_some() { TEXT } else { MUTED }));
                if app.import.modelfile.is_some() && icon_btn(ui, Icon::Close, tr("Quitar el Modelfile")).clicked() {
                    app.import.modelfile = None;
                }
            });
            ui.horizontal(|ui| {
                ui.say(small(tr("Nombre")));
                ui.add_sized(vec2(260.0, 34.0), TextEdit::singleline(&mut app.import.name).hint_text(tr("mi-modelo")).align(egui::Align2::LEFT_CENTER));
                if btn(Kind::Primary, tr("Usar este modelo")).enabled(!busy && ready && app.import.gguf.is_some()).show(ui).clicked() {
                    app.import_model();
                }
            });
        });
        if let Some(c) = &app.import.busy {
            ui.horizontal(|ui| {
                ui.say(RichText::new(if app.import.says.is_empty() { tr("Copiando el modelo…") } else { &app.import.says }).color(pal().gold));
                if btn(Kind::Ghost, tr("Cancelar")).show(ui).clicked() {
                    c.store(true, Ordering::Relaxed);
                }
            });
            bar(ui, ui.available_width(), None);
        }
        match &app.import.result {
            Some(Ok(n)) => {
                ui.say(RichText::new(tf!("Listo: «{}» ya está en la lista y elegido.", n)).color(GREEN));
            }
            Some(Err(e)) => {
                ui.para(RichText::new(e).color(RED));
            }
            None if !ready => {
                ui.say(small(tr("Primero instala o enciende Ollama.")));
            }
            None => {}
        }
    });
}
