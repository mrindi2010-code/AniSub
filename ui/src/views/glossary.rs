//! Glosario: quién es quién y qué palabras no se tocan.

use anisub_core::glossary::{Character, Term};
use anisub_core::Voice;
use eframe::egui::{self, vec2, Align2, ComboBox, Layout, RichText, Role, ScrollArea, Sense, TextEdit, Ui, WidgetInfo};

use super::*;

pub fn show(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    let locked = app.run.is_some();
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        ui.horizontal(|ui| {
            ui.say(RichText::new(tr("Glosario")).font(display(30.0)));
        });
        ui.para(muted(tr("Le cuenta al traductor quién es cada personaje, si es mujer u hombre, cómo habla y qué palabras tienen que salir siempre igual. Se guarda solo.")));
        ui.add_space(8.0);
        ui.add_enabled_ui(!locked, |ui| {
            choose(app, ui, frame);
            if app.gloss.path.is_none() {
                ui.add_space(26.0);
                nothing(app, ui);
                return;
            }
            ui.add_space(12.0);
            if people(app, ui) | terms(app, ui) {
                app.glossary_changed();
            }
        });
    });
}

fn choose(app: &mut App, ui: &mut Ui, frame: &eframe::Frame) {
    ui.horizontal(|ui| {
        let now = match &app.gloss.path {
            Some(_) => app.gloss.g.title.clone().filter(|t| !t.is_empty()).unwrap_or(tr("Sin título").into()),
            None => tr("Sin glosario").into(),
        };
        let mut pick = None;
        ComboBox::from_id_salt("gloss").height(LIST).width(330.0).truncate().selected_text(plain(ui, RichText::new(now).font(bold(BODY)))).show_ui(ui, |ui| {
            if ui.selectable_label(app.gloss.path.is_none(), plain(ui, tr("Sin glosario"))).clicked() {
                pick = Some(None);
            }
            for (p, t) in &app.gloss.list {
                if ui.selectable_label(app.gloss.path.as_ref() == Some(p), plain(ui, t)).clicked() {
                    pick = Some(Some(p.clone()));
                }
            }
        });
        if let Some(p) = pick {
            app.choose_glossary(p);
        }
        if btn(Kind::Secondary, tr("Nuevo")).icon(Icon::Plus).show(ui).clicked() {
            app.new_glossary();
        }
        if btn(Kind::Ghost, tr("Abrir archivo")).icon(Icon::Folder).show(ui).clicked() {
            app.bus.pick_glossary(dialog(frame));
        }
    });
}

fn nothing(app: &mut App, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(320.0, 270.0), Sense::hover());
        sigil(ui.painter(), r.center(), 128.0, 0.3, 0.0, pal().ember.gamma_multiply(0.5));
        hero(ui.painter(), app, Pose::Listen, r.center_bottom(), 262.0, 320.0);
        ui.say(RichText::new(tr("¿De qué anime hablamos?")).font(bold(TITLE)));
        ui.say(muted(tr("Crea un glosario con sus personajes y los nombres y el género saldrán bien.")));
        ui.add_space(6.0);
        if btn(Kind::Primary, tr("Crear glosario")).icon(Icon::Plus).tall().show(ui).clicked() {
            app.new_glossary();
        }
    });
}

fn field(ui: &mut Ui, s: &mut String, w: f32, hint: &str) -> bool {
    ui.add_sized(vec2(w, 34.0), TextEdit::singleline(s).hint_text(plain(ui, hint)).align(Align2::LEFT_CENTER)).changed()
}

/// Igual, para un campo que puede no existir.
fn maybe(ui: &mut Ui, v: &mut Option<String>, w: f32, hint: &str) -> bool {
    let mut s = v.clone().unwrap_or_default();
    let changed = field(ui, &mut s, w, hint);
    if changed {
        *v = (!s.is_empty()).then_some(s);
    }
    changed
}

fn heads(ui: &mut Ui, cols: &[(&str, f32)]) {
    ui.horizontal(|ui| {
        for (t, w) in cols {
            let (r, _) = ui.allocate_exact_size(vec2(*w, 16.0), Sense::hover());
            clipped(ui, r.translate(vec2(2.0, 0.0)), t, font(SMALL), MUTED, 1);
        }
    });
}

fn people(app: &mut App, ui: &mut Ui) -> bool {
    let mut changed = false;
    let g = &mut app.gloss.g;
    panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let full = ui.available_width();
        ui.horizontal(|ui| {
            section(ui, tr("Personajes"));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let mut t = g.title.clone().unwrap_or_default();
                if field(ui, &mut t, 300.0, tr("Nombre del anime")) {
                    g.title = Some(t);
                    changed = true;
                }
                ui.say(small(tr("Anime")));
            });
        });
        ui.add_space(4.0);
        let gender = 84.0;
        let rest = full - gender - 34.0 - 8.0 * 5.0;
        let (name, alias, ja, note) = (rest * 0.21, rest * 0.22, rest * 0.16, rest * 0.41);
        if !g.characters.is_empty() {
            heads(ui, &[(tr("Nombre"), name), (tr("Apodos, con comas"), alias), (tr("Género"), gender), (tr("En japonés (opcional)"), ja), (tr("Cómo habla"), note)]);
        }
        let mut gone = None;
        for (k, c) in g.characters.iter_mut().enumerate() {
            ui.push_id(("char", k), |ui| {
                ui.horizontal(|ui| {
                    changed |= field(ui, &mut c.name, name, "Rika Furude");
                    // El texto se guarda tal cual mientras se escribe; si no, la coma desaparecería.
                    let id = ui.scope_id().with("alias");
                    let joined = c.aliases.join(", ");
                    let mut buf = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| joined.clone());
                    let split = |s: &str| s.split(',').map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).collect::<Vec<_>>();
                    if split(&buf) != c.aliases {
                        buf = joined;
                    }
                    if field(ui, &mut buf, alias, "Rika, Rika-chan") {
                        c.aliases = split(&buf);
                        changed = true;
                    }
                    ui.data_mut(|d| d.insert_temp(id, buf));
                    changed |= sex(ui, &mut c.gender, gender);
                    changed |= maybe(ui, &mut c.ja, ja, "古手梨花");
                    changed |= maybe(ui, &mut c.note, note, tr("formal, dulce, tutea a todos…"));
                    if icon_btn(ui, Icon::Close, tr("Quitar personaje")).clicked() {
                        gone = Some(k);
                    }
                });
            });
        }
        if let Some(k) = gone {
            g.characters.remove(k);
            changed = true;
        }
        if btn(Kind::Ghost, tr("Agregar personaje")).icon(Icon::Plus).show(ui).clicked() {
            g.characters.push(Character { name: String::new(), aliases: Vec::new(), gender: None, note: None, ja: None });
            changed = true;
        }
    });
    ui.add_space(12.0);
    changed
}

/// ♀ y ♂ a un clic. El género puede traer una nota ("mujer (niña)"): se respeta.
fn sex(ui: &mut Ui, g: &mut Option<String>, w: f32) -> bool {
    let now = g.as_deref().and_then(Voice::from_gender);
    let mut changed = false;
    let (r, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
    for (k, v, t, tip) in [(0.0, Voice::Female, "♀", tr("Mujer")), (1.0, Voice::Male, "♂", tr("Hombre"))] {
        let b = Rect::from_min_size(r.min + vec2(k * (w / 2.0), 0.0), vec2(w / 2.0 - 3.0, 34.0));
        let resp = ui.interact(b, ui.scope_id().with(("sex", tip)), Sense::click());
        let on = now == Some(v);
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, tip));
        let hot = resp.hovered() || resp.has_focus();
        if on {
            gloss(ui.painter(), b, 8.0, false);
        } else {
            ui.painter().rect(b, RADIUS, if hot { pal().hover } else { pal().raised }, Stroke::new(1.0, pal().line), StrokeKind::Inside);
        }
        ui.painter().text(b.center(), Align2::CENTER_CENTER, t, font(16.0), if on { pal().on_accent } else { MUTED });
        if resp.tip(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *g = (!on).then(|| v.word().to_string());
            changed = true;
        }
    }
    changed
}

fn terms(app: &mut App, ui: &mut Ui) -> bool {
    let mut changed = false;
    let lang = app.lang();
    let g = &mut app.gloss.g;
    panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section(ui, tr("Palabras fijas"));
        // Al inglés, la columna del idioma sería la misma que la del inglés.
        let english = lang.is_english();
        ui.para(small(if english {
            tr("Lugares, técnicas, organizaciones. Escribe cómo quieres verlas en inglés y cómo se escriben en japonés.")
        } else {
            tr("Lugares, técnicas, organizaciones. Si una palabra debe quedarse igual en todos los idiomas, escribe lo mismo en las dos primeras columnas.")
        }));
        ui.add_space(4.0);
        let n = if english { 2.0 } else { 3.0 };
        let w = (ui.available_width() - 34.0 - 8.0 * n) / n;
        let to = tf!("En {}", lang.label);
        if !g.terms.is_empty() {
            let cols = [(tr("En inglés"), w), (to.as_str(), w), (tr("En japonés (opcional)"), w)];
            if english { heads(ui, &[cols[0], (tr("En japonés"), w)]) } else { heads(ui, &cols) }
        }
        let mut gone = None;
        for (k, t) in g.terms.iter_mut().enumerate() {
            ui.push_id(("term", k), |ui| {
                ui.horizontal(|ui| {
                    changed |= field(ui, &mut t.en, w, "curse");
                    if english {
                    } else if lang.is_spanish() {
                        changed |= field(ui, &mut t.es, w, "maldición");
                    } else {
                        // Vacío = que lo traduzca el modelo. Si es un nombre propio, se ve cuál.
                        let hint = t.in_lang(lang).unwrap_or(tr("lo decide el modelo")).to_string();
                        changed |= extra(ui, t, lang.code, w, &hint);
                    }
                    changed |= extra(ui, t, "ja", w, "祟り");
                    if icon_btn(ui, Icon::Close, tr("Quitar palabra")).clicked() {
                        gone = Some(k);
                    }
                });
            });
        }
        if let Some(k) = gone {
            g.terms.remove(k);
            changed = true;
        }
        if btn(Kind::Ghost, tr("Agregar palabra")).icon(Icon::Plus).show(ui).clicked() {
            g.terms.push(Term { en: String::new(), es: String::new(), more: Default::default() });
            changed = true;
        }
    });
    changed
}

fn extra(ui: &mut Ui, t: &mut Term, code: &str, w: f32, hint: &str) -> bool {
    let mut s = t.more.get(code).cloned().unwrap_or_default();
    let changed = field(ui, &mut s, w, hint);
    if changed {
        if s.is_empty() {
            t.more.remove(code);
        } else {
            t.more.insert(code.to_string(), s);
        }
    }
    changed
}
