//! Exportar: el aspecto, dónde se guarda y el resultado.

use eframe::egui::{pos2, vec2, Align, Color32, Layout, Rect, RichText, Role, ScrollArea, Sense, Slider, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo};

use anisub_core::i18n::mark;

use super::*;

pub fn show(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    let side = (full_width(ui) * 0.33).clamp(280.0, 340.0);
    let full = ui.available_rect_before_wrap();
    let left = Rect::from_min_max(full.min, pos2(full.right() - side - 18.0, full.bottom()));
    let right = Rect::from_min_max(pos2(full.right() - side, full.top()), full.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| export_preview(app, ui));
    ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
        ScrollArea::vertical().id_salt("look").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(side - 8.0);
            look(app, ui);
            ui.add_space(16.0);
            destination(app, ui, frame);
        });
    });
    ui.advance_cursor_after_rect(full);
}

fn full_width(ui: &Ui) -> f32 {
    ui.available_width()
}

fn export_preview(app: &mut App, ui: &mut Ui) {
    let Some(e) = app.cur().filter(|e| e.done() > 0) else {
        ui.centered_and_justified(|ui| ui.say(muted(tr("Elige un episodio traducido para ver cómo queda."))));
        return;
    };
    let id = e.id;
    let lines: Vec<usize> = (0..e.items.len()).filter(|k| e.items[*k].target.is_some()).collect();
    // La primera vez, una línea larga del medio: es donde más se nota el tamaño.
    if app.preview.pos >= e.items.len() || e.items[app.preview.pos].target.is_none() {
        let mid = &lines[lines.len() / 4..(lines.len() * 3 / 4).max(1)];
        app.preview.pos =
            mid.iter().copied().max_by_key(|k| e.items[*k].target.as_ref().map_or(0, |t| t.chars().count().min(70))).unwrap_or(lines[0]);
    }
    let pos = app.preview.pos;
    app.want_preview(id, pos, true, (960, 540));
    let h = ui.available_height();
    let w = ui.available_width().min((h - 90.0).max(120.0) * 16.0 / 9.0);
    frame_box(app, ui, w);
    let at = lines.iter().position(|k| *k == pos).unwrap_or(0);
    let mut to = None;
    ui.horizontal(|ui| {
        if icon_btn(ui, Icon::Left, tr("Línea anterior")).clicked() {
            to = at.checked_sub(1);
        }
        if icon_btn(ui, Icon::Right, tr("Línea siguiente")).clicked() {
            to = Some(at + 1);
        }
        let e = app.ep(id).unwrap();
        ui.say(RichText::new(clock(e.items[pos].start_ms)).color(pal().gold).font(mono(SMALL)));
        ui.brief(small(tr("Así se verá en VLC, dibujado sobre tu video")));
    });
    if let Some(&k) = to.and_then(|t| lines.get(t)) {
        app.preview.pos = k;
    }
    let srt = app.ep(id).and_then(|e| e.doc.as_ref()).is_some_and(|d| d.ass().is_none());
    // Al terminar, el personaje lo celebra.
    if let (Some(Ok(_)), Some(q)) = (&app.export.result, app.art.figure(crate::art::Pose::Happy)) {
        let left = ui.available_rect_before_wrap();
        if left.height() > 60.0 {
            let h = (left.height() + 40.0).min(210.0);
            crate::art::stand(ui.painter(), &q.tex, pos2(left.left() + h * 0.4, left.bottom() + 24.0), h, h * 0.8);
        }
    }
    if srt && !app.set.custom_look {
        ui.para(small(tr("Un .srt no guarda letra ni color: VLC usa los de su configuración.")));
    }
}

const SWATCHES: [([u8; 3], &str); 6] = [
    ([255, 255, 255], mark("Blanco")),
    ([255, 230, 110], mark("Amarillo")),
    ([255, 158, 192], mark("Sakura")),
    ([140, 228, 236], mark("Cian")),
    ([176, 236, 160], mark("Verde")),
    ([206, 178, 255], mark("Lavanda")),
];

fn look(app: &mut App, ui: &mut Ui) {
    section(ui, tr("Estilo"));
    let before = (app.set.custom_look, app.set.look.clone());
    check(ui, &mut app.set.custom_look, tr("Cambiar letra, tamaño y color"));
    if !app.set.custom_look {
        ui.para(small(tr("Se conserva el estilo original del subtítulo.")));
    } else {
        let w = ui.available_width();
        ui.add_space(4.0);
        ui.say(small(tr("Letra")));
        font_combo(app, ui, w);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.say(small(tr("Tamaño")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.say(RichText::new(format!("{:.0}", app.set.look.size_1080)).size(SMALL));
            });
        });
        ui.spacing_mut().slider_width = w;
        ui.add(Slider::new(&mut app.set.look.size_1080, 30.0..=120.0).step_by(1.0).show_value(false))
            .tip(tr("Medido sobre un video de 1080 líneas; en otros se ajusta en proporción"));
        ui.add_space(4.0);
        ui.say(small(tr("Color")));
        ui.horizontal(|ui| {
            for (c, name) in SWATCHES {
                let name = tr(name);
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                let on = app.set.look.color == c;
                resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, name));
                if resp.clicked() {
                    app.set.look.color = c;
                }
                let p = ui.painter();
                p.circle_filled(r.center(), 10.0, Color32::from_rgb(c[0], c[1], c[2]));
                if on || resp.hovered() || resp.has_focus() {
                    p.circle_stroke(r.center(), 13.0, Stroke::new(1.8, if on { pal().gold } else { MUTED }));
                }
                resp.tip(name);
            }
            ui.color_edit_button_srgb(&mut app.set.look.color).tip(tr("Otro color"));
        });
        ass_look_styles(app, ui);
        if app.eps.iter().any(|e| e.on && e.doc.as_ref().is_some_and(|d| d.ass().is_none())) {
            ui.add_space(2.0);
            ui.para(small(tr("Los .srt se guardarán como .ass para que la letra y el color viajen con el archivo.")));
        }
    }
    if before != (app.set.custom_look, app.set.look.clone()) {
        app.export = Default::default();
    }
}

fn ass_look_styles(app: &mut App, ui: &mut Ui) {
    let Some(e) = app.cur().filter(|e| !e.styles.is_empty()) else { return };
    let rows: Vec<_> = e.styles.iter().map(|s| (s.name.clone(), s.look)).collect();
    ui.add_space(4.0);
    ui.say(small(tr("Aplicar a")));
    let mut change = None;
    for (n, mut on) in rows {
        if check(ui, &mut on, &n).changed() {
            change = Some((n, on));
        }
    }
    if let Some((n, on)) = change {
        app.toggle_style(&n, None, Some(on));
        app.export = Default::default();
    }
}

/// Lista de letras dentro del panel. No es un menú flotante: son cientos y lleva buscador.
fn font_combo(app: &mut App, ui: &mut Ui, w: f32) {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    let now = app.set.look.font.clone();
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tf!("Letra: {}", now)));
    let hot = resp.hovered() || resp.has_focus() || app.font_open;
    ui.painter().rect(r, RADIUS, if hot { pal().hover } else { pal().raised }, Stroke::new(1.0, if app.font_open { pal().accent } else { pal().line }), StrokeKind::Inside);
    clipped(ui, Rect::from_min_max(r.min + vec2(12.0, 0.0), r.max - vec2(34.0, 0.0)), &now, font(BODY), TEXT, 1);
    let tip = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), Vec2::splat(14.0));
    icon(ui.painter(), tip, if app.font_open { Icon::Up } else { Icon::Down }, MUTED);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        app.font_open = !app.font_open;
        app.font_filter.clear();
    }
    if !app.font_open {
        return;
    }
    let search = ui.add_sized(vec2(w, 32.0), TextEdit::singleline(&mut app.font_filter).hint_text(plain(ui, tr("Buscar letra"))).align(egui::Align2::LEFT_CENTER));
    let q = app.font_filter.to_lowercase();
    let found: Vec<&String> = app.fonts.iter().filter(|f| f.to_lowercase().contains(&q)).collect();
    if found.is_empty() {
        ui.say(small(tr("Ninguna letra instalada se llama así.")));
        return;
    }
    let mut pick = None;
    let mut list = ScrollArea::vertical().id_salt("fonts").max_height(190.0).auto_shrink([false, true]);
    if ui.memory(|m| m.focused().is_none()) && !search.has_focus() {
        // Recién abierta: a la vista la letra que está puesta, y listo para escribir.
        search.request_focus();
        let at = found.iter().position(|f| **f == now).unwrap_or(0) as f32;
        list = list.vertical_scroll_offset((at * 30.0 - 60.0).max(0.0));
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    list.show_rows(ui, 28.0, found.len(), |ui, rows| {
        for f in &found[rows] {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 28.0), Sense::click());
            let on = **f == now;
            resp.widget_info(|| WidgetInfo::selected(Role::ListItem, true, on, f.as_str()));
            if on || resp.hovered() {
                ui.painter().rect_filled(r, RADIUS, if on { pal().accent_dim } else { pal().raised });
            }
            clipped(ui, r.shrink2(vec2(10.0, 0.0)), f, font(BODY), TEXT, 1);
            if resp.clicked() {
                pick = Some(f.to_string());
            }
        }
    });
    if let Some(f) = pick {
        app.set.look.font = f;
        app.font_open = false;
    }
}

fn destination(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    section(ui, tr("Dónde se guarda"));
    let text = match (&app.set.out_dir, app.cur()) {
        (Some(d), _) => d.display().to_string(),
        (None, Some(e)) => app.out_dir(e).display().to_string(),
        _ => String::new(),
    };
    ui.para(RichText::new(text).size(SMALL + 0.5));
    if app.set.out_dir.is_none() {
        ui.para(small(tr("Llevan el nombre del video y el idioma: VLC los carga solos.")));
    }
    ui.horizontal(|ui| {
        if btn(Kind::Secondary, tr("Cambiar carpeta")).icon(Icon::Folder).show(ui).clicked() {
            app.bus.pick_out_dir(dialog(frame));
        }
        if app.set.out_dir.is_some() && btn(Kind::Ghost, tr("Junto al video")).show(ui).clicked() {
            app.set.out_dir = None;
            app.export = Default::default();
        }
    });
    ui.add_space(4.0);
    let rar = anisub_core::export::find_rar().is_some();
    check(ui, &mut app.set.pack, if rar { tr("Empaquetar también en un .rar") } else { tr("Empaquetar también en un .zip") });
    if !rar {
        ui.para(small(tr("Para crear .rar hace falta tener WinRAR instalado.")));
    }
}

pub fn actions(app: &mut App, ui: &mut Ui) {
    let n = app.exportable().count();
    let part = app.exportable().filter(|e| e.done() < e.items.len()).count();
    let mut text = match n {
        0 => tr("Marca al menos un episodio traducido.").to_string(),
        _ if part > 0 => tn!("{} episodio aún tiene líneas sin traducir|{} episodios aún tienen líneas sin traducir", part),
        _ => tn!("{} episodio listo para guardar|{} episodios listos para guardar", n),
    };
    let mut color = MUTED;
    let mut folder = None;
    if app.export.busy {
        text = tr("Guardando…").into();
    } else if !app.export.confirm.is_empty() {
        text = tn!("Ya existe {} subtítulo en esa carpeta.|Ya existen {} subtítulos en esa carpeta.", app.export.confirm.len());
        color = pal().ember;
    } else if let Some(r) = &app.export.result {
        match r {
            Ok(x) => {
                text = match x.pack.as_ref().and_then(|p| p.extension()) {
                    Some(e) => tn!("Guardé {} subtítulo y un .{}.|Guardé {} subtítulos y un .{}.", x.files.len(), e.to_string_lossy()),
                    None => tn!("Guardé {} subtítulo.|Guardé {} subtítulos.", x.files.len()),
                };
                color = GREEN;
                folder = Some(x.pack.clone().or(x.files.first().cloned()).unwrap_or(x.dir.clone()));
            }
            Err(e) => {
                text = e.clone();
                color = RED;
            }
        }
    }
    let room = 380.0;
    ui.allocate_ui_with_layout(vec2((ui.available_width() - room).max(100.0), 40.0), Layout::left_to_right(Align::Center), |ui| {
        ui.brief(RichText::new(&text).color(color)).tip(&text);
    });
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if !app.export.confirm.is_empty() {
            let k = app.export.confirm.len();
            if btn(Kind::Primary, &tf!("Reemplazar {}", k)).tall().show(ui).clicked() {
                app.start_export(true);
            }
            if btn(Kind::Secondary, tr("Cancelar")).tall().show(ui).clicked() {
                app.export.confirm.clear();
            }
            return;
        }
        let t = if n > 1 { tn!("Exportar {} episodio|Exportar {} episodios", n) } else { tr("Exportar").into() };
        let kind = if folder.is_some() { Kind::Secondary } else { Kind::Primary };
        if btn(kind, &t).icon(Icon::Save).tall().enabled(n > 0 && !app.export.busy).show(ui).clicked() {
            app.start_export(false);
        }
        if let Some(f) = folder {
            if btn(Kind::Primary, tr("Abrir carpeta")).icon(Icon::Folder).tall().show(ui).clicked() {
                open_folder(&f);
            }
        }
    });
}

/// Abre el Explorador con el archivo ya seleccionado.
fn open_folder(file: &std::path::Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // explorer.exe no sigue las reglas normales de comillas: se arma a mano.
        let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    }
    #[cfg(not(windows))]
    let _ = file;
}
