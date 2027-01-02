//! Revisar: todas las líneas, con su fotograma, y lo dudoso a un clic.

use anisub_core::document::Issue;
use anisub_core::Voice;
use eframe::egui::{pos2, vec2, Align, ComboBox, CornerRadius, Key, Layout, Margin, Modifiers, Rect, RichText, Role, ScrollArea, Sense, TextEdit, Ui, Vec2, WidgetInfo};

use super::*;

/// Líneas visibles según el filtro.
fn filtered(e: &Episode, only: bool, search: &str) -> Vec<usize> {
    let q = search.trim().to_lowercase();
    (0..e.items.len())
        .filter(|&k| {
            let i = &e.items[k];
            (!only || i.issue.is_some())
                && (q.is_empty()
                    || i.source.to_lowercase().contains(&q)
                    || i.target.as_ref().is_some_and(|t| t.to_lowercase().contains(&q)))
        })
        .collect()
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let Some(id) = app.current.filter(|id| app.ep(*id).is_some_and(|e| e.ready())) else {
        ui.centered_and_justified(|ui| ui.say(muted(tr("Este episodio no tiene líneas que revisar. Elige otro de la lista."))));
        return;
    };
    let e = app.ep(id).unwrap();
    let issues = e.issues();
    if issues == 0 {
        app.review.only_issues = false;
    }
    ui.horizontal(|ui| {
        let (all, some) = (plain(ui, tr("Todas")), plain(ui, tf!("Por revisar ({})", issues)));
        ui.selectable_value(&mut app.review.only_issues, false, all);
        ui.add_enabled_ui(issues > 0, |ui| {
            ui.selectable_value(&mut app.review.only_issues, true, some);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let hint = plain(ui, tr("Buscar"));
            ui.add(TextEdit::singleline(&mut app.review.search).hint_text(hint).desired_width(200.0));
        });
    });
    let e = app.ep(id).unwrap();
    let shown = filtered(e, app.review.only_issues, &app.review.search);
    if !shown.contains(&app.review.pos) {
        if let Some(&k) = shown.iter().find(|&&k| k >= app.review.pos).or(shown.last()) {
            app.review.pos = k;
        }
    }
    // Flechas para moverse, salvo mientras se escribe.
    // Alt + flechas salta a la siguiente sin traducir, incluso mientras se escribe.
    let jump = ui.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowDown) as i32 - i.consume_key(Modifiers::ALT, Key::ArrowUp) as i32);
    if jump != 0 {
        let e = app.ep(id).unwrap();
        let blank: Vec<usize> = shown.iter().copied().filter(|&k| e.items[k].target.is_none() || e.items[k].issue.is_some()).collect();
        let now = app.review.pos;
        let to = if jump > 0 { blank.iter().find(|k| **k > now) } else { blank.iter().rev().find(|k| **k < now) };
        if let Some(&k) = to {
            select(app, k);
            app.review.scroll = true;
        }
    }
    if ui.memory(|m| m.focused().is_none()) {
        let step = ui.input_mut(|i| {
            i.consume_key(Default::default(), Key::ArrowDown) as i32 - i.consume_key(Default::default(), Key::ArrowUp) as i32
        });
        go(app, &shown, step);
    }

    let full = ui.available_rect_before_wrap();
    let side = (full.width() * 0.42).clamp(296.0, 400.0);
    let left = Rect::from_min_max(full.min, pos2(full.right() - side - 16.0, full.bottom()));
    let right = Rect::from_min_max(pos2(full.right() - side, full.top()), full.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| table(app, ui, id, &shown));
    ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
        ScrollArea::vertical().id_salt("detail").auto_shrink([false, false]).show(ui, |ui| detail(app, ui, id, &shown));
    });
    ui.advance_cursor_after_rect(full);
}

fn go(app: &mut App, shown: &[usize], step: i32) {
    if step == 0 {
        return;
    }
    let at = shown.iter().position(|k| *k == app.review.pos).unwrap_or(0) as i32;
    if let Some(&k) = shown.get((at + step).max(0) as usize) {
        select(app, k);
        app.review.scroll = true;
    }
}

/// ¿El clic fue con Mayús? Se mira en el propio clic: al final del fotograma puede estar ya suelta.
fn with_shift(i: &egui::InputState) -> bool {
    i.modifiers.shift || i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { modifiers, .. } if modifiers.shift))
}

fn select(app: &mut App, k: usize) {
    app.review.pos = k;
    app.review.to = None;
}

/// Las líneas elegidas: una, o varias seguidas con Mayús + clic.
fn chosen(app: &App, shown: &[usize]) -> Vec<usize> {
    let (a, b) = (app.review.pos, app.review.to.unwrap_or(app.review.pos));
    shown.iter().copied().filter(|k| (a.min(b)..=a.max(b)).contains(k)).collect()
}

fn table(app: &mut App, ui: &mut Ui, id: Id, shown: &[usize]) {
    const H: f32 = 48.0;
    let Some(e) = app.ep(id) else { return };
    if shown.is_empty() {
        ui.centered_and_justified(|ui| ui.say(muted(tr("Ninguna línea coincide con la búsqueda."))));
        return;
    }
    let mut area = ScrollArea::vertical().id_salt("lines").auto_shrink([false, false]);
    if app.review.scroll {
        let at = shown.iter().position(|k| *k == app.review.pos).unwrap_or(0) as f32;
        area = area.vertical_scroll_offset((at * (H + 2.0) - ui.available_height() * 0.4).max(0.0));
    }
    let mut pick = None;
    let many = chosen(app, shown);
    let rtl = app.lang().rtl;
    ui.spacing_mut().item_spacing.y = 2.0;
    area.show_rows(ui, H, shown.len(), |ui, range| {
        for &k in &shown[range] {
            let it = &e.items[k];
            let sel = many.contains(&k);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, H), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(Role::ListItem, true, sel, it.target.as_deref().unwrap_or(&it.source)));
            if resp.clicked() {
                pick = Some((k, ui.input(with_shift)));
            }
            let round = CornerRadius::same(10);
            if sel {
                ui.painter().rect(rect, round, pal().accent_dim, Stroke::new(1.0, pal().accent.gamma_multiply(if k == app.review.pos { 0.9 } else { 0.35 })), StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, round, pal().raised);
            }
            let from = rect.left() + 88.0;
            let mid = from + (rect.right() - 30.0 - from) * 0.48;
            let col = |a: f32, b: f32| Rect::from_min_max(pos2(a, rect.top() + 3.0), pos2(b, rect.bottom() - 3.0));
            clipped(ui, col(rect.left() + 10.0, rect.left() + 64.0), &clock(it.start_ms), mono(SMALL), pal().gold, 1);
            voice_mark(ui, pos2(rect.left() + 72.0, rect.center().y), it.voice);
            clipped(ui, col(from, mid - 10.0), &it.plain_source(), font(13.5), MUTED, 2);
            match &it.target {
                Some(t) => {
                    let color = if *t == it.source { MUTED } else { TEXT };
                    side(ui, col(mid, rect.right() - 30.0), &anisub_core::tags::visible(t), font(13.5), color, 2, rtl);
                }
                None => clipped(ui, col(mid, rect.right() - 30.0), tr("Sin traducir"), font(13.5), MUTED.gamma_multiply(0.75), 1),
            }
            if let Some(i) = it.issue {
                let r = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), Vec2::splat(15.0));
                icon(ui.painter(), r, Icon::Warn, pal().ember);
                resp.tip(i.label());
            }
        }
    });
    app.review.scroll = false;
    match pick {
        Some((k, true)) => app.review.to = Some(k),
        Some((k, false)) => select(app, k),
        None => {}
    }
}

/// Texto alineado al lado del que se lee ese idioma.
fn side(ui: &Ui, rect: Rect, text: &str, f: egui::FontId, color: Color32, rows: usize, rtl: bool) {
    if !rtl {
        return clipped(ui, rect, text, f, color, rows);
    }
    clipped_rtl(ui, rect, text, f, color, rows, Align::Max);
}

/// Punto con el signo de la voz reconocida.
fn voice_mark(ui: &Ui, c: egui::Pos2, v: Option<Voice>) {
    let Some(v) = v else { return };
    let (t, color) = match v {
        Voice::Female => ("♀", pal().ember),
        Voice::Male => ("♂", pal().gold),
    };
    ui.painter().text(c, egui::Align2::CENTER_CENTER, t, font(13.0), color);
}

/// Caracteres por segundo: por encima de unos 20 no da tiempo a leer.
fn speed(text: &str, ms: u64) -> f32 {
    anisub_core::tags::visible(text).chars().filter(|c| !c.is_whitespace()).count() as f32 / (ms.max(1) as f32 / 1000.0)
}

fn detail(app: &mut App, ui: &mut Ui, id: Id, shown: &[usize]) {
    let pos = app.review.pos;
    app.want_preview(id, pos, true, (640, 360));
    let w = ui.available_width() - 8.0;
    ui.set_max_width(w);
    frame_box(app, ui, w);
    ui.add_space(4.0);

    if app.review.buf_for != Some((id, pos)) {
        let Some(it) = app.ep(id).and_then(|e| e.items.get(pos)) else { return };
        app.review.buf = it.target.clone().unwrap_or_default().replace("\\N", "\n");
        app.review.buf_for = Some((id, pos));
        app.review.error = None;
    }
    let characters: Vec<String> = app.gloss.g.characters.iter().map(|c| c.name.clone()).filter(|n| !n.is_empty()).collect();
    let (busy, model) = (app.review.busy.contains(&(id, pos)), app.has_model());
    let Some(it) = app.ep(id).and_then(|e| e.items.get(pos)) else { return };
    let (source, issue, mut speaker) = (it.plain_source(), it.issue, it.speaker.clone());

    let many = chosen(app, shown);
    let Some(it) = app.ep(id).and_then(|e| e.items.get(pos)) else { return };
    ui.horizontal(|ui| {
        ui.say(RichText::new(format!("{} – {}", clock(it.start_ms), clock(it.end_ms))).color(pal().gold).font(mono(SMALL)));
        if let Some(t) = &it.target {
            let v = speed(t, it.end_ms.saturating_sub(it.start_ms));
            let fast = v > 21.0;
            ui.say(RichText::new(tf!("{} letras/s", format!("{v:.0}"))).size(SMALL).color(if fast { pal().ember } else { MUTED }))
                .tip(if fast { tr("Muy rápido de leer: si puedes, acorta la frase") } else { tr("Cómodo de leer") });
        }
        if it.edited {
            ui.say(small(tr("corregida por ti")));
        }
    });
    ui.para(muted(&source));
    if anisub_core::pipeline::is_romaji(&source) {
        ui.say(small(tr("Letra de canción en japonés: se deja igual.")));
    }
    ui.add_space(2.0);

    let mut buf = std::mem::take(&mut app.review.buf);
    // Ctrl+Enter pasa a la siguiente; hay que leerlo antes de que lo consuma el editor.
    let next = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::Enter));
    let edit = ui.add(TextEdit::multiline(&mut buf)
            .align(if app.lang().rtl { egui::Align2::RIGHT_TOP } else { egui::Align2::LEFT_TOP }).font(font(HEAD)).desired_width(w).desired_rows(3).margin(Margin::symmetric(10, 8)));
    let changed = edit.changed();
    app.review.buf = buf;
    if changed {
        let text = app.review.buf.replace('\n', "\\N");
        if let Some(e) = app.ep_mut(id) {
            let it = &mut e.items[pos];
            it.target = (!text.trim().is_empty()).then_some(text);
            it.issue = None;
            it.edited = true;
            e.touch();
        }
    }
    if next {
        go(app, shown, 1);
    }

    if let Some(i) = issue.filter(|_| !changed) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            icon(ui.painter(), r, Icon::Warn, pal().ember);
            ui.say(RichText::new(i.label()).color(pal().ember));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if btn(Kind::Ghost, tr("Está bien así")).show(ui).clicked() {
                    if let Some(e) = app.ep_mut(id) {
                        e.items[pos].issue = None;
                        e.touch();
                    }
                }
            });
        });
    }
    if let Some(e) = &app.review.error {
        ui.para(RichText::new(e).color(RED));
    }

    ui.add_space(8.0);
    let n = many.len();
    // En inglés la frase no cambia según quién la diga.
    if app.lang().marks_speaker() {
        let asks = issue == Some(Issue::Gender);
        ui.say(if asks {
            RichText::new(tr("¿Quién lo dice?")).font(bold(BODY)).color(pal().ember)
        } else {
            RichText::new(if n > 1 { tn!("¿Quién habla en esta {} línea?|¿Quién habla en estas {} líneas?", n) } else { tr("¿Quién habla?").into() }).font(bold(BODY))
        });
        let voice = app.ep(id).and_then(|e| e.items.get(pos)).and_then(|i| i.voice);
        ui.horizontal(|ui| {
            for (v, t) in [(Voice::Female, tr("♀ Mujer")), (Voice::Male, tr("♂ Hombre"))] {
                let on = voice == Some(v);
                if btn(if on { Kind::Primary } else { Kind::Secondary }, t).show(ui).tip(tr("Corrige el género al momento")).clicked() {
                    app.set_voice(id, &many, v);
                }
            }
            let now = speaker.clone().unwrap_or(tr("Personaje…").into());
            let before = speaker.clone();
            ComboBox::from_id_salt("who").height(LIST).width((ui.available_width() - 4.0).max(90.0)).truncate().selected_text(plain(ui, now)).show_ui(ui, |ui| {
                let none = plain(ui, tr("Ninguno"));
                ui.selectable_value(&mut speaker, None, none);
                for c in &characters {
                    let name = plain(ui, c);
                    ui.selectable_value(&mut speaker, Some(c.clone()), name);
                }
                if characters.is_empty() {
                    ui.say(small(tr("Agrega personajes en Glosario")));
                }
            });
            if speaker != before {
                app.set_speaker(id, &many, speaker.clone());
            }
        });
    }
    ui.add_space(4.0);
    let label = if busy { tr("Traduciendo…") } else if n > 1 { tr("Volver a traducirlas") } else { tr("Volver a traducir") };
    if btn(Kind::Ghost, label).icon(Icon::Refresh).enabled(!busy && model && app.run.is_none()).show(ui).clicked() {
        for &k in &many {
            app.retranslate(id, k);
        }
    }
}

pub fn actions(app: &mut App, ui: &mut Ui) {
    ui.say(muted(tr("Mayús + clic elige varias. Ctrl + Enter pasa a la siguiente y Alt + flecha a la próxima dudosa.")));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if btn(Kind::Primary, tr("Exportar")).icon(Icon::Right).tall().show(ui).clicked() {
            app.step = Step::Export;
        }
    });
}
