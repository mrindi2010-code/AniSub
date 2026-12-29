//! Plantillas: elegir, crear, retocar y compartir el aspecto de la app. Todo cambia al momento.

use eframe::egui::TextEdit;

use super::*;
use crate::art::{beside, ground};
use crate::circle;
use crate::skins::{self, Skin, Sky};
use crate::theme::{with, Palette};

pub fn show(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    // Cada página con su propio desplazamiento.
    ScrollArea::vertical().id_salt(("plantillas", app.skins.editing)).auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(ui.available_width() - 10.0);
        if app.skins.editing {
            editor(app, ui, frame);
        } else {
            gallery(app, ui, frame);
        }
        ui.add_space(12.0);
    });
}

fn note(app: &App, ui: &mut Ui) {
    if let Some(n) = &app.skins.note {
        let (text, color) = match n {
            Ok(t) => (t, GREEN),
            Err(t) => (t, RED),
        };
        ui.para(RichText::new(text).color(color));
    }
}

fn gallery(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    ui.horizontal(|ui| {
        ui.say(RichText::new(tr("Plantillas")).font(display(26.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if btn(Kind::Primary, tr("Nueva")).icon(Icon::Plus).show(ui).tip(tr("Empieza una plantilla desde cero")).clicked() {
                app.new_skin(ui.ctx(), &Skin::default(), None);
            }
            if btn(Kind::Secondary, tr("Abrir .anisub")).icon(Icon::Folder).show(ui).tip(tr("Una plantilla que te hayan pasado. También puedes soltarla en la ventana")).clicked() {
                app.bus.pick_skin(dialog(frame));
            }
        });
    });
    ui.para(muted(tr("El aspecto de la app: tu personaje, sus colores, el fondo y el círculo. Haz las que quieras y cambia con un clic.")));
    note(app, ui);
    ui.add_space(6.0);

    let mut wear = None;
    let mine: Vec<(String, Skin)> = app.skins.all.clone();
    if !mine.is_empty() {
        section(ui, tr("Tuyas"));
        cards(app, ui, &mine, &mut wear);
        ui.add_space(2.0);
    }
    section(ui, tr("De fábrica"));
    cards(app, ui, &skins::factory(), &mut wear);
    if let Some(id) = wear {
        app.skins.note = None;
        app.wear(ui.ctx(), &id);
    }
    ui.add_space(8.0);
    panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.say(RichText::new(&app.skins.now.name).font(bold(TITLE)));
            ui.add_space(8.0);
            if btn(Kind::Primary, tr("Editar")).icon(Icon::Brush).show(ui).clicked() {
                app.skins.editing = true;
                app.skins.note = None;
            }
            actions(app, ui, frame);
        });
        let text = match skins::suits(&app.skins.id) {
            Some(who) if !app.skins.is_own() => tf!("Va bien con {}: suelta su imagen en la ventana y será tu plantilla.", who),
            _ if app.skins.is_own() => tr("Editar abre el lienzo: ahí colocas, recortas y ordenas cada imagen, y cambias colores, título y letra.").into(),
            _ => tr("Suelta la imagen de tu personaje en la ventana y será tu plantilla.").into(),
        };
        ui.para(muted(&text));
    });
}

/// Compartir, duplicar y borrar la que está puesta.
fn actions(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    if app.skins.confirm {
        ui.say(RichText::new(tr("¿Borrarla con sus imágenes? No se puede deshacer.")).color(WARN));
        if btn(Kind::Primary, tr("Borrar")).show(ui).clicked() {
            app.delete_skin(ui.ctx());
        }
        if btn(Kind::Ghost, tr("Cancelar")).show(ui).clicked() {
            app.skins.confirm = false;
        }
        return;
    }
    if btn(Kind::Secondary, tr("Compartir")).icon(Icon::Save).show(ui).tip(tr("La guarda en un archivo .anisub, con sus imágenes dentro")).clicked() {
        app.save_skin();
        app.bus.pack_skin(dialog(frame), app.skins.id.clone(), app.skins.now.clone());
    }
    if btn(Kind::Ghost, tr("Duplicar")).show(ui).clicked() {
        let s = Skin { name: tf!("{} (copia)", app.skins.now.name.chars().take(28).collect::<String>()), ..app.skins.now.clone() };
        let from = app.skins.id.clone();
        app.save_skin();
        app.new_skin(ui.ctx(), &s, Some(&from));
    }
    if app.skins.is_own() && btn(Kind::Ghost, tr("Borrar")).show(ui).clicked() {
        app.skins.confirm = true;
    }
}

fn cards(app: &App, ui: &mut Ui, list: &[(String, Skin)], wear: &mut Option<String>) {
    const GAP: f32 = 12.0;
    // Las ocho de fábrica, en una fila o en dos.
    let full = ui.available_width() - 1.0;
    let n = if full >= 8.0 * 118.0 + 7.0 * GAP { 8.0 } else { 4.0 };
    let w = ((full - GAP * (n - 1.0)) / n).min(190.0);
    let size = vec2(w, (w * 0.57).round());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, 6.0);
        for (id, s) in list {
            let (all, resp) = ui.allocate_exact_size(size + vec2(0.0, 26.0), Sense::click());
            let on = *id == app.skins.id;
            resp.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, true, on, &s.name));
            if resp.clicked() && !on {
                *wear = Some(id.clone());
            }
            if ui.is_rect_visible(all) {
                let r = Rect::from_min_size(all.min, size);
                card(app, &ui.painter().with_clip_rect(r.intersect(ui.clip_rect())), r, id, s, on, resp.hovered());
                let (f, color) = if on { (bold(BODY), TEXT) } else { (font(BODY), MUTED) };
                let g = if crate::bidi::needed(&s.name) {
                    crate::bidi::lay(ui.painter(), &s.name, &f, color, size.x - 8.0, 1, Align::Min)
                } else {
                    let mut job = egui::text::LayoutJob::simple_singleline(s.name.clone(), f, color);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(size.x - 8.0);
                    ui.painter().layout_job(job)
                };
                let left = size.x - 8.0 - g.size().x;
                ui.painter().galley(pos2(all.left() + 4.0, r.bottom() + 6.0), g, TEXT);
                if let Some(who) = skins::suits(id) {
                    let g = ui.painter().layout_no_wrap(who.into(), font(SMALL), MUTED.gamma_multiply(0.75));
                    if g.size().x + 8.0 < left {
                        ui.painter().galley(pos2(r.right() - 4.0 - g.size().x, r.bottom() + 8.0), g, MUTED);
                    }
                }
            }
        }
    });
}

/// Una plantilla en pequeño, pintada con sus propios colores.
fn card(app: &App, p: &egui::Painter, r: Rect, id: &str, s: &Skin, on: bool, hot: bool) {
    let round = CornerRadius::same(16);
    let edge = if on { pal().gold } else if hot { TEXT } else { pal().line };
    with(s.palette(), || {
        paint_rect(p, r, 16.0, |q| pal().surface.lerp_to_gamma(pal().accent_low, ((q.y - r.top()) / r.height()).powi(2) * 0.75));
        let c = pos2(r.right() - r.height() * 0.52, r.center().y);
        glow(p, c, r.height() * 0.8, pal().ember.gamma_multiply(0.30));
        sigil(p, c, r.height() * 0.41, 0.2, 0.0, pal().ember.gamma_multiply(0.8));
        match app.skins.looks.get(id).and_then(|l| l.1.as_ref()) {
            Some(l) if l.cut => stand(p, &l.tex, pos2(c.x, r.bottom() + 5.0), r.height() * 0.98, 110.0),
            Some(l) => beside(p, r, &l.tex, r.width() * 0.68, round),
            None => {}
        }
        // Los dos colores que mandan.
        for (k, color) in [pal().accent, pal().gold].into_iter().enumerate() {
            let at = pos2(r.left() + 20.0 + k as f32 * 17.0, r.bottom() - 19.0);
            p.circle(at, 9.0, color, Stroke::new(2.0, pal().bg));
        }
    });
    p.rect_stroke(r, round, Stroke::new(if on { 2.0 } else { 1.0 }, edge), StrokeKind::Inside);
}

fn editor(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    let mut new = app.skins.now.clone();
    ui.horizontal(|ui| {
        if btn(Kind::Secondary, tr("Plantillas")).icon(Icon::Left).show(ui).clicked() {
            app.save_skin();
            app.skins.editing = false;
        }
        ui.add_space(4.0);
        ui.add(TextEdit::singleline(&mut new.name).char_limit(40).hint_text(plain(ui, tr("Nombre de la plantilla"))).font(bold(HEAD)).desired_width(240.0));
        ui.say(small(if app.skins.is_own() { tr("Se guarda solo.") } else { tr("Es de fábrica y no se toca: en cuanto cambies algo, se guarda como plantilla tuya.") }));
    });
    ui.add_space(2.0);
    panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        canvas::show(app, ui, frame, &mut new);
    });
    ui.add_space(4.0);
    let full = ui.available_width();
    let two = full > 780.0;
    let half = if two { (full - 14.0) / 2.0 } else { full };
    let mut block = |ui: &mut Ui, part: usize| {
        panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            match part {
                0 => pictures(app, ui, frame),
                1 => colors(app, ui, &mut new),
                2 => lettering(app, ui, &mut new),
                _ => backdrop(app, ui, frame, &mut new),
            }
        });
        ui.add_space(4.0);
    };
    if two {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for parts in [&[2usize, 1][..], &[0, 3][..]] {
                ui.vertical(|ui| {
                    ui.set_width(half);
                    parts.iter().for_each(|k| block(ui, *k));
                });
            }
        });
    } else {
        (0..4).for_each(|k| block(ui, k));
    }
    // Las imágenes pueden haber cambiado mientras se dibujaba.
    new.pictures = app.skins.now.pictures.clone();
    app.alter(ui.ctx(), new);
}

fn title(ui: &mut Ui, text: &str) {
    ui.say(RichText::new(text).font(bold(HEAD)));
}

/// Las imágenes del personaje.
fn pictures(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    title(ui, tr("Imágenes"));
    ui.para(small(tr("Suéltalas en la ventana y ponlas en el lienzo con «Agregar imagen». La principal sale en las escenas que no hayas tocado.")));
    if let Some(e) = &app.art_error {
        ui.para(RichText::new(e).color(RED));
    }
    const S: egui::Vec2 = vec2(96.0, 122.0);
    let (mut drop, mut lead) = (None, None);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(10.0);
        let round = CornerRadius::same(14);
        for (k, q) in app.art.pics.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(S, Sense::click());
            resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, k == 0, tr("Hacer principal esta imagen")));
            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            if q.cut {
                ground(&p, r, &app.art, round);
                stand(&p, &q.tex, r.center_bottom() + vec2(0.0, 3.0), S.y - 6.0, S.x - 6.0);
            } else {
                cover(&p, r, &q.tex, round, Color32::WHITE);
            }
            p.rect_stroke(r, round, Stroke::new(if k == 0 { 2.0 } else { 1.0 }, if k == 0 { pal().gold } else if resp.hovered() { pal().accent_hot } else { pal().line }), StrokeKind::Inside);
            if k == 0 {
                let word = line(&p, tr("Principal"), bold(11.5), pal().gold);
                let tag = Rect::from_center_size(r.center_bottom() - vec2(0.0, 16.0), vec2(word.size().x + 18.0, 20.0));
                p.rect_filled(tag, 10, pal().bg.gamma_multiply(0.88));
                p.galley(tag.center() - word.size() / 2.0, word, pal().gold);
            }
            let x = Rect::from_min_size(r.right_top() + vec2(-32.0, 2.0), Vec2::splat(30.0));
            p.circle_filled(x.center(), 11.0, pal().bg.gamma_multiply(0.8));
            // Encima de la tarjeta, sin mover a la siguiente.
            let gone = icon_btn(&mut ui.new_child(egui::UiBuilder::new().max_rect(x)), Icon::Close, tr("Quitar esta imagen")).clicked();
            if gone {
                drop = Some(q.path.clone());
            } else if resp.tip(if k == 0 { tr("La principal") } else { tr("Clic para hacerla principal") }).clicked() {
                lead = Some(q.path.clone());
            }
        }
        if app.art.pics.len() < crate::art::MOST {
            let (r, resp) = ui.allocate_exact_size(S, Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, tr("Agregar imágenes")));
            let hot = if resp.hovered() { pal().gold } else { MUTED };
            ui.painter().rect(r, round, pal().bg, Stroke::new(1.0, hot.gamma_multiply(0.6)), StrokeKind::Inside);
            icon(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 10.0), Vec2::splat(22.0)), Icon::Plus, hot);
            write(ui.painter(), r.center() + vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, tr("Agregar"), font(SMALL), hot);
            if resp.clicked() {
                app.bus.pick_art(dialog(frame));
            }
        }
    });
    if let Some(p) = drop {
        app.drop_picture(&p);
    }
    if let Some(p) = lead {
        app.lead_picture(&p);
    }
}

fn colors(app: &App, ui: &mut Ui, new: &mut Skin) {
    title(ui, tr("Colores"));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (k, (name, tip)) in [(tr("Principal"), tr("Botones y lo elegido")), (tr("Detalles"), tr("Tiempos, idiomas y avance")), (tr("Fondo"), tr("Siempre oscuro, para que se lea"))].into_iter().enumerate() {
            ui.color_edit_button_srgb(&mut new.colors[k]).tip(tip);
            ui.say(name);
            ui.add_space(6.0);
        }
    });
    let from = app.art.pics.first().map(|q| q.colors.clone()).unwrap_or_default();
    let at = from.iter().position(|c| *c == new.colors);
    ui.horizontal_wrapped(|ui| {
        let text = if at.is_some() && from.len() > 1 { tr("Probar otros de la imagen") } else { tr("Sacarlos de la imagen") };
        let b = btn(Kind::Secondary, text).icon(Icon::Brush).enabled(!from.is_empty()).show(ui);
        if b.tip(tr("Los colores que más se ven en la imagen principal. Cada clic propone otros")).on_disabled_hover_text(tr("Primero pon una imagen con color")).clicked() {
            new.colors = from[at.map_or(0, |k| (k + 1) % from.len())];
        }
        ui.add_space(4.0);
        ui.say(small(tr("o una combinación:")));
        for (_, s) in skins::factory() {
            let (r, resp) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
            let on = new.colors == s.colors;
            resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, tf!("Colores {}", s.name)));
            let c = Palette::new(s.colors, circle::Circle::None);
            ui.painter().circle_filled(r.center() + vec2(6.0, 0.0), 9.0, c.gold);
            ui.painter().circle(r.center() - vec2(4.0, 0.0), 10.0, c.accent, Stroke::new(1.5, if on || resp.hovered() { TEXT } else { c.bg }));
            if resp.tip(&s.name).clicked() {
                new.colors = s.colors;
            }
        }
    });
}

fn backdrop(app: &App, ui: &mut Ui, frame: &eframe::Frame, new: &mut Skin) {
    title(ui, tr("Fondo y círculo"));
    ui.horizontal_wrapped(|ui| {
        for (sky, name) in [(Sky::Dusk, tr("Anochecer")), (Sky::Valley, tr("Valle")), (Sky::Clouds, tr("Nubes")), (Sky::Branches, tr("Cerezos")), (Sky::Forest, tr("Bosque")), (Sky::Plain, tr("Liso"))] {
            let name = plain(ui, name);
            ui.selectable_value(&mut new.sky, sky, name).tip(tr("Se tiñe con tus colores"));
        }
        let own = matches!(new.sky, Sky::Own(_));
        if ui.selectable_label(own, plain(ui, if own { tr("Tu imagen: cambiarla") } else { tr("Tu imagen…") })).clicked() {
            app.bus.pick_sky(dialog(frame));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (kind, name) in circle::ALL {
            let name = tr(name);
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::click());
            let on = new.circle == kind;
            resp.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
            let p = ui.painter();
            p.rect(r, CornerRadius::same(12), if on { pal().accent_dim } else { pal().bg }, Stroke::new(1.0, if on || resp.hovered() { pal().gold } else { pal().line }), StrokeKind::Inside);
            if kind == circle::Circle::None {
                icon(p, Rect::from_center_size(r.center(), Vec2::splat(16.0)), Icon::Close, MUTED);
            } else {
                with(Palette { circle: kind, ..pal() }, || sigil(p, r.center(), 26.0, 0.0, 0.0, if on { pal().gold } else { MUTED }));
            }
            if resp.tip(name).clicked() {
                new.circle = kind;
            }
        }
    });
}

/// El nombre de la app, la frase y sus letras.
fn lettering(app: &mut App, ui: &mut Ui, new: &mut Skin) {
    title(ui, tr("Título y frase"));
    let w = ui.available_width();
    let row = |ui: &mut Ui, name: &str, add: &mut dyn FnMut(&mut Ui, f32)| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(78.0, 30.0), Sense::hover());
            clipped(ui, r, name, font(13.5), MUTED, 1);
            let left = ui.available_width() - 4.0;
            add(ui, left);
        });
    };
    let size = |ui: &mut Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, scale: f32, unit: &str, left: f32| {
        ui.spacing_mut().slider_width = (left - 84.0).max(60.0);
        let mut n = *v * scale;
        if ui.add(egui::Slider::new(&mut n, range).max_decimals(0).suffix(unit)).changed() {
            *v = n / scale;
        }
    };
    row(ui, tr("Título"), &mut |ui, left| {
        ui.add(TextEdit::singleline(&mut new.title).char_limit(24).hint_text("AniSub").desired_width(left - 18.0));
    });
    row(ui, tr("Letra"), &mut |ui, left| letter(app, ui, 0, &mut new.title_font, left));
    row(ui, tr("Tamaño"), &mut |ui, left| size(ui, &mut new.title_size, 12.0..=60.0, 1.0, "", left));
    row(ui, tr("Icono"), &mut |ui, left| size(ui, &mut new.icon_size, 24.0..=120.0, 1.0, "", left));
    ui.horizontal_wrapped(|ui| {
        if btn(Kind::Ghost, tr("Poner en el escritorio")).icon(Icon::Plus).show(ui).tip(tr("Crea un acceso directo con este icono. Cambiará solo cuando cambies de plantilla")).clicked() {
            let (img, name) = (app.icon(512), new.title.clone());
            app.bus.spawn(move |b| b.send(crate::jobs::Msg::Packed(crate::shell::desktop_link(&img, &name))));
        }
    });
    note(app, ui);
    ui.say(small(tr("El icono también es el de la barra de tareas. Lo que lleva dentro se cambia en el lienzo, en «Icono».")));
    ui.add_space(4.0);
    let half = (w - 8.0) / 2.0 - 18.0;
    ui.horizontal(|ui| {
        for (m, hint) in new.motto.iter_mut().zip([tr("Primera línea"), tr("Segunda línea")]) {
            ui.add(TextEdit::singleline(m).char_limit(24).hint_text(plain(ui, hint)).desired_width(half));
        }
    });
    row(ui, tr("Letra"), &mut |ui, left| letter(app, ui, 1, &mut new.motto_font, left));
    row(ui, tr("Tamaño"), &mut |ui, left| size(ui, &mut new.motto_size, 50.0..=160.0, 100.0, " %", left));
    ui.say(small(tr("La frase sale en grande en la portada.")));
}

/// Lista de las letras instaladas, con buscador.
fn letter(app: &mut App, ui: &mut Ui, k: usize, font_name: &mut String, w: f32) {
    let now = if font_name.is_empty() { tr("La de la app").to_string() } else { font_name.clone() };
    let App { fonts, font_filter, .. } = app;
    let box_ = ComboBox::from_id_salt(("letra", k)).width(w - 8.0).height(300.0).truncate().selected_text(plain(ui, now)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let r = box_.show_ui(ui, |ui| {
        let search = ui.add(TextEdit::singleline(font_filter).hint_text(plain(ui, tr("Buscar letra"))).desired_width(ui.available_width() - 20.0));
        // Recién abierta: se puede escribir sin más.
        let (key, pass) = (search.id.with("visto"), ui.ctx().cumulative_pass_nr());
        if ui.data(|d| d.get_temp::<u64>(key)).is_none_or(|last| last + 1 < pass) {
            search.request_focus();
        }
        ui.data_mut(|d| d.insert_temp(key, pass));
        let q = font_filter.to_lowercase();
        let mut done = false;
        if q.is_empty() && ui.selectable_label(font_name.is_empty(), plain(ui, tr("La de la app"))).clicked() {
            font_name.clear();
            done = true;
        }
        for f in fonts.iter().filter(|f| f.to_lowercase().contains(&q)).take(400) {
            if ui.selectable_label(f == font_name, f).clicked() {
                *font_name = f.clone();
                done = true;
            }
        }
        if done {
            font_filter.clear();
            ui.close();
        }
    });
    r.response.tip(tr("Si compartes la plantilla, quien no tenga esta letra verá la de la app"));
}
