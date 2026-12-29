//! El lienzo de una plantilla: cada escena con sus capas, que se mueven, se agrandan, se recortan
//! y se ordenan con el ratón. Lo que se ve es lo que sale luego en la app.

use eframe::egui::{Key, Slider};

use anisub_core::i18n::mark;

use super::*;
use crate::art::{ground, Sheet};
use crate::layers::{self, Env, Layer, Scene, What, SCENES};
use crate::skins::Skin;

/// Lo que se está arrastrando.
#[derive(Clone, Copy)]
pub enum Grab {
    /// Del puntero al centro de la capa.
    Move(Vec2),
    /// Una esquina: la contraria se queda quieta.
    Size { still: egui::Pos2, corner: egui::Pos2 },
    /// Bordes del recorte que se mueven (izquierda, arriba, derecha, abajo), y dónde estaba todo.
    Crop { edges: [bool; 4], from: egui::Pos2, was: [f32; 4] },
}

const CORNERS: [egui::Align2; 4] = [egui::Align2::LEFT_TOP, egui::Align2::RIGHT_TOP, egui::Align2::RIGHT_BOTTOM, egui::Align2::LEFT_BOTTOM];

pub fn show(app: &mut App, ui: &mut Ui, frame: &eframe::Frame, new: &mut Skin) {
    let scene = app.skins.scene;
    // Lo que medirá en esta ventana, aunque ahora no se esté viendo.
    let all = ui.ctx().content_rect().size() - vec2(44.0, top_height(app) + 18.0);
    let real = match scene {
        Scene::Cover => all,
        Scene::Header => vec2(all.x - 10.0, 236.0),
        Scene::Side => vec2((all.x * 0.33).min(400.0), all.y - 70.0),
        Scene::Run => all - vec2(0.0, 70.0),
        Scene::Icon => Vec2::splat(42.0),
    }
    .max(vec2(40.0, 40.0));
    let mut layers = new.scenes.get(&scene).cloned().unwrap_or_else(|| layers::auto(scene, &app.art, real, Pose::Home));
    let before = layers.clone();
    app.skins.pick = app.skins.pick.filter(|k| *k < layers.len());
    if app.skins.pick.is_none_or(|k| layers[k].picture().is_none()) {
        app.skins.cropping = false;
    }

    ui.horizontal_wrapped(|ui| {
        for (s, name) in SCENES {
            let name = tr(name);
            let label = if new.scenes.contains_key(&s) { format!("{name} •") } else { name.to_string() };
            if ui.selectable_label(scene == s, plain(ui, label)).tip(if new.scenes.contains_key(&s) { tr("Colocada por ti") } else { tr("La app la coloca sola hasta que la toques") }).clicked() {
                (app.skins.scene, app.skins.pick, app.skins.cropping) = (s, None, false);
            }
        }
    });
    if app.skins.scene != scene {
        return;
    }
    let full = ui.available_width();
    let side = if full > 800.0 { 318.0 } else { 0.0 };
    let mut reset = false;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            let w = full - if side > 0.0 { side + 18.0 } else { 0.0 };
            ui.set_width(w);
            board(app, ui, new, scene, real, &mut layers, w);
            ui.horizontal_wrapped(|ui| {
                add(app, ui, frame, scene, real, &mut layers);
                if btn(Kind::Ghost, tr("Deshacer")).icon(Icon::Refresh).enabled(app.skins.can_undo()).show(ui).clicked() {
                    app.undo(ui.ctx());
                    *new = app.skins.now.clone();
                    reset = true;
                }
                if new.scenes.contains_key(&scene) && btn(Kind::Ghost, tr("Colocar sola")).show(ui).tip(tr("Olvida lo que cambiaste en esta escena")).clicked() {
                    new.scenes.remove(&scene);
                    (app.skins.pick, app.skins.cropping) = (None, false);
                    reset = true;
                }
            });
            if side == 0.0 {
                panel(app, ui, new, scene, real, &mut layers);
            }
        });
        if side > 0.0 {
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(side);
                panel(app, ui, new, scene, real, &mut layers);
            });
        }
    });
    if layers != before && !reset {
        new.scenes.insert(scene, layers);
    }
}

/// Botones para añadir capas.
fn add(app: &mut App, ui: &mut Ui, frame: &eframe::Frame, scene: Scene, real: Vec2, layers: &mut Vec<Layer>) {
    let mut put = None;
    let label = plain(ui, tr("Agregar imagen"));
    ui.menu_button(label, |ui| {
        ui.set_min_width(190.0);
        for q in &app.art.pics {
            if ui.button(plain(ui, name_of(&q.name))).clicked() {
                let l = Layer::new(What::Picture(q.name.clone()));
                // A la derecha del centro: a la izquierda va el texto.
                put = Some(match scene {
                    Scene::Icon => Layer { size: 1.0, crop: q.head, ..l },
                    Scene::Cover | Scene::Header => Layer { size: 0.6, side: layers::Side::Center, x: real.x / real.y * 0.16, ..l },
                    _ => Layer { size: 0.6, ..l },
                });
                ui.close();
            }
        }
        if ui.button(plain(ui, tr("Otra, de un archivo…"))).clicked() {
            app.bus.pick_art(dialog(frame));
            ui.close();
        }
    });
    let has = |w: &What| layers.iter().any(|l| l.what == *w);
    let extra: &[(What, &'static str)] = match scene {
        Scene::Cover | Scene::Run => &[(What::Circle, mark("Círculo")), (What::Shade, mark("Penumbra"))],
        Scene::Header => &[(What::Circle, mark("Círculo")), (What::Shade, mark("Penumbra")), (What::Frame, mark("Fotograma"))],
        Scene::Side => &[(What::Circle, mark("Círculo"))],
        Scene::Icon => &[],
    };
    for (what, name) in extra {
        if !has(what) && btn(Kind::Ghost, tr(name)).icon(Icon::Plus).show(ui).clicked() {
            put = Some(Layer::new(what.clone()));
        }
    }
    if let Some(l) = put {
        layers.push(l);
        (app.skins.pick, app.skins.cropping) = (Some(layers.len() - 1), false);
    }
}

fn name_of(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(n, _)| n)
}

/// El lienzo en sí.
fn board(app: &mut App, ui: &mut Ui, new: &Skin, scene: Scene, real: Vec2, layers: &mut [Layer], w: f32) {
    let ratio = real.x / real.y;
    let h = (w / ratio).min(if scene == Scene::Icon { 260.0 } else { 390.0 });
    let (area, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let r = Rect::from_center_size(area.center(), vec2(h * ratio, h));
    let k = h / real.y;
    let resp = ui.interact(r, ui.scope_id().with("lienzo"), Sense::click_and_drag());
    resp.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, tr("Lienzo")));
    let p = ui.painter().with_clip_rect(r.expand(9.0).intersect(ui.clip_rect()));
    let radius = if scene == Scene::Icon { r.width() * layers::ROUND } else { 22.0 * k.min(1.0) };

    if app.skins.cropping {
        if let Some(l) = app.skins.pick.and_then(|k| layers.get_mut(k)) {
            crop(app, ui, &p, r, &resp, l);
        }
        return;
    }
    // Las capas no salen del panel; el marco y las esquinas de la elegida, sí.
    let art = p.with_clip_rect(r.intersect(p.clip_rect()));
    if scene == Scene::Icon {
        layers::icon(&art, r, layers, &app.art);
    } else {
        let mut env = Env::still(&app.art, scene);
        let thumb = app.eps.iter().find_map(|e| e.thumb.as_ref());
        env.frame = thumb.map(|t| (None, t, 1.0));
        env.charge = if scene == Scene::Run { 0.42 } else { 0.0 };
        if thumb.is_some() && layers.iter().any(|l| l.what == What::Frame && !l.hidden) {
            art.rect_filled(r, CornerRadius::same(radius as u8), pal().surface);
        } else {
            ground(&art, r, &app.art, CornerRadius::same(radius as u8));
        }
        layers::show(&art, r, radius, scene, layers, &env);
        sample(app, &art, r, k, scene, new);
    }
    if scene != Scene::Icon {
        p.rect_stroke(r, CornerRadius::same(radius as u8), Stroke::new(1.0, pal().line), StrokeKind::Inside);
    }

    let at = resp.interact_pointer_pos();
    let inside = |l: &Layer, q: egui::Pos2| {
        !l.hidden && l.movable() && l.place(r, &app.art).is_some_and(|b| if l.what == What::Circle || l.round { b.center().distance(q) <= b.width() / 2.0 } else { b.contains(q) })
    };
    let under = |layers: &[Layer], q| layers.iter().rposition(|l| inside(l, q));
    let mine = app.skins.pick.and_then(|k| layers.get(k)).filter(|l| l.movable() && !l.hidden).and_then(|l| l.place(r, &app.art));
    if resp.drag_started() {
        let q = ui.input(|i| i.pointer.press_origin()).or(at).unwrap_or(r.center());
        let corner = mine.and_then(|b| CORNERS.iter().find(|c| c.pos_in_rect(&b).distance(q) < 12.0).map(|c| {
            let a = c.pos_in_rect(&b);
            Grab::Size { still: b.center() + (b.center() - a), corner: a }
        }));
        app.skins.grab = corner.or_else(|| {
            // La elegida manda aunque otra la tape: así se puede mover lo que está detrás.
            let k = app.skins.pick.filter(|k| layers.get(*k).is_some_and(|l| inside(l, q))).or_else(|| under(layers, q))?;
            app.skins.pick = Some(k);
            Some(Grab::Move(layers[k].place(r, &app.art)?.center() - q))
        });
    } else if resp.clicked() {
        app.skins.pick = at.and_then(|q| under(layers, q));
    }
    if resp.drag_stopped() {
        app.skins.grab = None;
    }
    let mut guides = (None, None);
    if let (true, Some(g), Some(q), Some(l)) = (resp.dragged(), app.skins.grab, at, app.skins.pick.and_then(|k| layers.get_mut(k))) {
        match g {
            Grab::Move(off) => {
                let half = l.place(r, &app.art).map_or(Vec2::ZERO, |b| b.size() / 2.0);
                let mut c = q + off;
                // Se pega a los bordes y al centro.
                let snap = |v: &mut f32, half: f32, a: f32, z: f32| -> Option<f32> {
                    let (best, line) = [(a + half, a), ((a + z) / 2.0, (a + z) / 2.0), (z - half, z)].into_iter().min_by(|m, n| (m.0 - *v).abs().total_cmp(&(n.0 - *v).abs()))?;
                    ((best - *v).abs() < 7.0).then(|| {
                        *v = best;
                        line
                    })
                };
                if !ui.input(|i| i.modifiers.alt) {
                    guides = (snap(&mut c.x, half.x, r.left(), r.right()), snap(&mut c.y, half.y, r.top(), r.bottom()));
                }
                l.move_to(r, c);
            }
            Grab::Size { still, corner } => {
                let d = corner - still;
                let f = ((q - still).dot(d) / d.length_sq()).max(0.04);
                if let Some(b) = l.place(r, &app.art) {
                    // Desde la caja de ahora hasta la que pide el ratón.
                    let size = d.length() * f / b.size().length();
                    l.size = (l.size * size).clamp(0.03, 6.0);
                    l.move_to(r, still + d * f / 2.0);
                }
            }
            Grab::Crop { .. } => {}
        }
    }
    // Las flechas, para afinar.
    if resp.hovered() && ui.memory(|m| m.focused().is_none()) {
        if let Some(l) = app.skins.pick.and_then(|k| layers.get_mut(k)).filter(|l| l.movable()) {
            let step = ui.input_mut(|i| {
                let far = if i.modifiers.shift { 10.0 } else { 1.0 };
                let m = i.modifiers;
                let mut key = |k| i.consume_key(m, k) as i32 as f32 * far;
                vec2(key(Key::ArrowRight) - key(Key::ArrowLeft), key(Key::ArrowDown) - key(Key::ArrowUp))
            });
            if let (true, Some(b)) = (step != Vec2::ZERO, l.place(r, &app.art)) {
                l.move_to(r, b.center() + step);
            }
        }
    }

    // Marco de la elegida, o de la que señala el ratón.
    let hover = ui.input(|i| i.pointer.hover_pos()).filter(|q| r.contains(*q) && !resp.dragged());
    let over = hover.and_then(|q| under(layers, q)).filter(|k| Some(*k) != app.skins.pick);
    if let Some(b) = over.and_then(|k| layers[k].place(r, &app.art)) {
        p.rect_stroke(b.intersect(r.expand(3.0)), 4, Stroke::new(1.0, TEXT.gamma_multiply(0.45)), StrokeKind::Outside);
    }
    if let Some(x) = guides.0 {
        p.vline(x, r.y_range(), Stroke::new(1.0, pal().gold));
    }
    if let Some(y) = guides.1 {
        p.hline(r.x_range(), y, Stroke::new(1.0, pal().gold));
    }
    if let Some(b) = app.skins.pick.and_then(|k| layers.get(k)).filter(|l| l.movable() && !l.hidden).and_then(|l| l.place(r, &app.art)) {
        p.rect_stroke(b, 0, Stroke::new(1.5, pal().gold), StrokeKind::Middle);
        for c in CORNERS {
            p.circle(c.pos_in_rect(&b), 5.5, pal().bg, Stroke::new(2.0, pal().gold));
        }
        let near = hover.is_some_and(|q| CORNERS.iter().any(|c| c.pos_in_rect(&b).distance(q) < 12.0));
        ui.ctx().set_cursor_icon(match (near, hover) {
            (true, _) => egui::CursorIcon::ResizeNwSe,
            (_, Some(q)) if b.contains(q) => egui::CursorIcon::Grab,
            _ => egui::CursorIcon::Default,
        });
    }
}

/// Recortar: la imagen entera, y encima el trozo que se queda.
fn crop(app: &mut App, ui: &mut Ui, p: &egui::Painter, r: Rect, resp: &egui::Response, l: &mut Layer) {
    let Some(q) = l.picture().and_then(|n| app.art.named(n)) else { return };
    let a = q.tex.aspect_ratio();
    let room = r.shrink(16.0);
    let size = if room.aspect_ratio() > a { vec2(room.height() * a, room.height()) } else { vec2(room.width(), room.width() / a) };
    let b = Rect::from_center_size(r.center(), size);
    p.rect_filled(r, 14, pal().bg);
    let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let tex = q.tex.at(b.height() * p.pixels_per_point());
    p.image(tex, b, all, Color32::from_gray(70));
    let [cl, ct, cr, cb] = l.crop;
    let point = |x: f32, y: f32| b.min + vec2(x, y) * b.size();
    let keep = Rect::from_min_max(point(cl, ct), point(cr, cb));
    p.image(tex, keep, Rect::from_min_max(pos2(cl, ct), pos2(cr, cb)), Color32::WHITE);
    for k in 1..3 {
        let t = k as f32 / 3.0;
        p.vline(keep.left() + keep.width() * t, keep.y_range(), Stroke::new(1.0, Color32::from_white_alpha(46)));
        p.hline(keep.x_range(), keep.top() + keep.height() * t, Stroke::new(1.0, Color32::from_white_alpha(46)));
    }
    p.rect_stroke(keep, 0, Stroke::new(1.5, pal().gold), StrokeKind::Middle);
    for x in [0.0, 0.5, 1.0] {
        for y in [0.0, 0.5, 1.0] {
            if x != 0.5 || y != 0.5 {
                p.circle(keep.min + vec2(x, y) * keep.size(), 5.5, pal().bg, Stroke::new(2.0, pal().gold));
            }
        }
    }
    if resp.drag_started() {
        let q = ui.input(|i| i.pointer.press_origin()).unwrap_or(keep.center());
        let near = |v: f32, e: f32| (v - e).abs() < 14.0;
        let mut edges = [near(q.x, keep.left()), near(q.y, keep.top()), near(q.x, keep.right()), near(q.y, keep.bottom())];
        if edges == [false; 4] && keep.contains(q) {
            edges = [true; 4];
        }
        app.skins.grab = Some(Grab::Crop { edges, from: q, was: l.crop });
    }
    if let (true, Some(Grab::Crop { edges, from, was }), Some(q)) = (resp.dragged(), app.skins.grab, resp.interact_pointer_pos()) {
        let d = (q - from) / b.size();
        let mut c = was;
        if edges == [true; 4] {
            // Mover el trozo entero, sin salirse.
            let d = vec2(d.x.clamp(-was[0], 1.0 - was[2]), d.y.clamp(-was[1], 1.0 - was[3]));
            c = [was[0] + d.x, was[1] + d.y, was[2] + d.x, was[3] + d.y];
        } else {
            const LEAST: f32 = 0.04;
            if edges[0] { c[0] = (was[0] + d.x).clamp(0.0, was[2] - LEAST) }
            if edges[2] { c[2] = (was[2] + d.x).clamp(was[0] + LEAST, 1.0) }
            if edges[1] { c[1] = (was[1] + d.y).clamp(0.0, was[3] - LEAST) }
            if edges[3] { c[3] = (was[3] + d.y).clamp(was[1] + LEAST, 1.0) }
        }
        l.recrop(r, &app.art, c);
    }
    if resp.drag_stopped() {
        app.skins.grab = None;
    }
}

/// Lista de capas y ajustes de la elegida.
fn panel(app: &mut App, ui: &mut Ui, new: &mut Skin, scene: Scene, real: Vec2, layers: &mut Vec<Layer>) {
    ui.say(RichText::new(tr("Capas")).font(bold(BODY)));
    ui.say(small(tr("La de arriba tapa a las de abajo.")));
    ui.spacing_mut().item_spacing.y = 4.0;
    let n = layers.len();
    let (mut swap, mut gone) = (None, None);
    for k in (0..n).rev() {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
        let on = app.skins.pick == Some(k);
        let l = &mut layers[k];
        let name = match &l.what {
            What::Circle => tr("Círculo").to_string(),
            What::Shade => tr("Penumbra del texto").into(),
            What::Frame => tr("Fotograma").into(),
            What::Picture(n) => name_of(n).into(),
        };
        resp.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, true, on, tf!("Capa {}", name)));
        let p = ui.painter().clone();
        p.rect(r, CornerRadius::same(10), if on { pal().accent_dim } else if resp.hovered() { pal().hover } else { pal().bg }, Stroke::new(1.0, if on { pal().gold } else { pal().line }), StrokeKind::Inside);
        let mini = Rect::from_min_size(r.min + vec2(36.0, 5.0), Vec2::splat(28.0));
        match l.picture().and_then(|n| app.art.named(n)) {
            Some(q) => cover(&p, mini, &q.tex, CornerRadius::same(6), Color32::WHITE),
            None if l.what == What::Circle => sigil(&p, mini.center(), 13.0, 0.0, 0.0, pal().ember),
            None => icon(&p, mini.shrink(6.0), if l.what == What::Frame { Icon::Film } else { Icon::Text }, MUTED),
        }
        let color = if l.hidden { MUTED.gamma_multiply(0.6) } else { TEXT };
        clipped(ui, Rect::from_min_max(pos2(mini.right() + 10.0, r.top()), pos2(r.right() - 94.0, r.bottom())), &name, font(13.5), color, 1);
        let mut tools = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(r.min + vec2(3.0, 4.0), vec2(30.0, 30.0))));
        if icon_btn(&mut tools, if l.hidden { Icon::EyeOff } else { Icon::Eye }, &if l.hidden { tf!("Mostrar «{}»", name) } else { tf!("Ocultar «{}»", name) }).clicked() {
            l.hidden = !l.hidden;
        }
        let mut tools = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.right() - 92.0, r.top() + 4.0), r.max)).layout(Layout::left_to_right(Align::Min)));
        tools.spacing_mut().item_spacing.x = 0.0;
        if k + 1 < n && icon_btn(&mut tools, Icon::Up, &tf!("Subir «{}»", name)).clicked() {
            swap = Some((k, k + 1));
        } else if k + 1 == n {
            tools.add_space(30.0);
        }
        if k > 0 && icon_btn(&mut tools, Icon::Down, &tf!("Bajar «{}»", name)).clicked() {
            swap = Some((k, k - 1));
        } else if k == 0 {
            tools.add_space(30.0);
        }
        if icon_btn(&mut tools, Icon::Close, &tf!("Quitar «{}»", name)).clicked() {
            gone = Some(k);
        } else if resp.clicked() {
            (app.skins.pick, app.skins.cropping) = (Some(k), false);
        }
    }
    if n == 0 {
        ui.say(muted(if scene == Scene::Icon { tr("Sin imagen: se ve el emblema de la plantilla.") } else { tr("Sin capas: solo se ve el fondo.") }));
    }
    if let Some((a, b)) = swap {
        layers.swap(a, b);
        (app.skins.pick, app.skins.cropping) = (Some(b), false);
    }
    if let Some(k) = gone {
        layers.remove(k);
        (app.skins.pick, app.skins.cropping) = (None, false);
    }
    ui.add_space(6.0);
    let Some(k) = app.skins.pick.filter(|k| *k < layers.len()) else {
        ui.para(small(tr("Haz clic en algo del lienzo para moverlo. Tira de una esquina para cambiar su tamaño.")));
        return;
    };
    let board = Rect::from_min_size(pos2(0.0, 0.0), real);
    let l = &mut layers[k];
    let slide = |ui: &mut Ui, name: &str, v: &mut f32, most: f32, log: bool| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(104.0, 22.0), Sense::hover());
            clipped(ui, r, name, font(13.5), MUTED, 1);
            ui.spacing_mut().slider_width = (ui.available_width() - 66.0).max(60.0);
            let mut pct = *v * 100.0;
            if ui.add(Slider::new(&mut pct, if log { 5.0 } else { 0.0 }..=most).logarithmic(log).suffix(" %").max_decimals(0)).changed() {
                *v = pct / 100.0;
            }
        });
    };
    if l.movable() {
        slide(ui, tr("Tamaño"), &mut l.size, 400.0, true);
    }
    slide(ui, if l.what == What::Shade { tr("Fuerza") } else { tr("Opacidad") }, &mut l.alpha, 100.0, false);
    let Some(name) = l.picture().map(str::to_string) else { return };
    slide(ui, tr("Fundir bordes"), &mut l.soft, 100.0, false);
    ui.horizontal_wrapped(|ui| {
        let text = if app.skins.cropping { tr("Listo") } else { tr("Recortar") };
        if btn(if app.skins.cropping { Kind::Primary } else { Kind::Secondary }, text).show(ui).clicked() {
            app.skins.cropping = !app.skins.cropping;
        }
        if l.crop != [0.0, 0.0, 1.0, 1.0] && btn(Kind::Ghost, tr("Entera")).show(ui).tip(tr("Quita el recorte")).clicked() {
            l.recrop(board, &app.art, [0.0, 0.0, 1.0, 1.0]);
        }
        if btn(Kind::Ghost, tr("Llenar")).show(ui).tip(tr("Que ocupe toda la escena")).clicked() {
            if let Some(q) = app.art.named(&name) {
                *l = Layer { crop: layers::fill(q.tex.aspect_ratio(), real.x / real.y), size: 1.0, y: 0.5, x: 0.0, side: Default::default(), round: false, ..l.clone() };
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        check(ui, &mut l.round, tr("Redonda"));
        check(ui, &mut l.flip, tr("Voltear"));
        let mut clear = new.clear.contains(&name);
        if check(ui, &mut clear, tr("Sin fondo")).tip(tr("Quita un fondo liso, como el blanco de muchos dibujos")).changed() {
            if clear {
                new.clear.push(name.clone());
            } else {
                new.clear.retain(|n| *n != name);
            }
            // Al quitar el fondo la imagen se ajusta a la figura: el recorte de antes no vale.
            l.crop = [0.0, 0.0, 1.0, 1.0];
        }
    });
}

/// Lo que la app escribe encima de cada escena, para componer sabiendo dónde cae.
fn sample(app: &App, p: &egui::Painter, r: Rect, k: f32, scene: Scene, new: &Skin) {
    let at = |x: f32, y: f32| r.min + vec2(x, y) * k;
    let pill = |x: f32, y: f32, w: f32, text: &str, main: bool| {
        let b = Rect::from_min_size(at(x, y), vec2(w, 40.0) * k);
        if main {
            gloss(p, b, 20.0 * k, false);
        } else {
            p.rect(b, CornerRadius::same((20.0 * k) as u8), pal().raised.gamma_multiply(0.9), Stroke::new(1.0, pal().line), StrokeKind::Inside);
        }
        write(p, b.center(), egui::Align2::CENTER_CENTER, text, bold(14.0 * k), if main { pal().on_accent } else { TEXT });
    };
    let h = r.height() / k;
    match scene {
        Scene::Cover => {
            let q = home::motto(p, r, k, &new.motto, new.motto_size);
            let y = (q - r.top()) / k;
            for (i, w) in [0.38, 0.35, 0.22].into_iter().enumerate() {
                let b = Rect::from_min_size(at(44.0, y + 6.0 + i as f32 * 21.0), vec2(r.width() * w, 6.0 * k));
                p.rect_filled(b, 3, TEXT.gamma_multiply(0.32));
            }
            pill(44.0, y + 82.0, 144.0, tr("Elegir archivos"), true);
        }
        Scene::Header => {
            let name = app.series_name();
            write(p, at(28.0, 54.0), egui::Align2::LEFT_CENTER, if name.is_empty() { tr("Tu serie") } else { &name }, display(HERO * k), TEXT);
            write(p, at(28.0, 98.0), egui::Align2::LEFT_CENTER, tn!("{} episodio|{} episodios", 24), font(BODY * k), MUTED);
            pill(28.0, 172.0, 104.0, tr("Agregar"), false);
        }
        Scene::Run => {
            p.text(at(28.0, 24.0), egui::Align2::LEFT_TOP, "42 %", display(52.0 * k), TEXT);
            write(p, at(30.0, 90.0), egui::Align2::LEFT_TOP, tr("Traduciendo…"), bold(HEAD * k), TEXT);
            let w = (r.width() / k - 80.0).min(860.0);
            let b = Rect::from_min_size(pos2(r.center().x - w * k / 2.0, r.top() + (h - 150.0) * k), vec2(w, 106.0) * k);
            p.rect(b, CornerRadius::same((16.0 * k) as u8), Color32::from_black_alpha(150), Stroke::new(1.0, Color32::from_white_alpha(22)), StrokeKind::Inside);
            write(p, b.center(), egui::Align2::CENTER_CENTER, tr("Aquí sale lo que se va traduciendo"), bold(18.0 * k), TEXT);
            mana(p, Rect::from_min_max(at(28.0, h - 28.0), pos2(r.right() - 28.0 * k, r.top() + (h - 20.0) * k)), Some(0.42), 0.0);
        }
        _ => {}
    }
}
