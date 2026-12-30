// The look of the app: theme, small building blocks (buttons, fields, cards) and every screen.
// main.rs holds the data, Keychain, connections and logs.
use super::*;
use egui::{pos2, vec2, Align, Align2, Id, Key, Layout, Margin, Modifiers, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};

#[allow(dead_code)]
mod ic { // Lucide icons, assets/lucide-subset.ttf
    pub const MONITOR: &str = "\u{e11d}";
    pub const STAR: &str = "\u{e176}";
    pub const SERVER: &str = "\u{e153}";
    pub const KEY_ROUND: &str = "\u{e4a3}";
    pub const SHIELD_CHECK: &str = "\u{e1ff}";
    pub const SETTINGS: &str = "\u{e154}";
    pub const SUN: &str = "\u{e178}";
    pub const MOON: &str = "\u{e11e}";
    pub const SEARCH: &str = "\u{e151}";
    pub const PLUS: &str = "\u{e13d}";
    pub const COPY: &str = "\u{e09e}";
    pub const TRASH_2: &str = "\u{e18e}";
    pub const PEN_LINE: &str = "\u{e130}";
    pub const X: &str = "\u{e1b2}";
    pub const CHECK: &str = "\u{e06c}";
    pub const CHEVRON_RIGHT: &str = "\u{e06f}";
    pub const CHEVRON_DOWN: &str = "\u{e06d}";
    pub const VOLUME_2: &str = "\u{e1ab}";
    pub const KEYBOARD: &str = "\u{e284}";
    pub const PRINTER: &str = "\u{e141}";
    pub const CLIPBOARD: &str = "\u{e085}";
    pub const HARD_DRIVE: &str = "\u{e0ed}";
    pub const CREDIT_CARD: &str = "\u{e0aa}";
    pub const ZAP: &str = "\u{e1b4}";
    pub const GLOBE: &str = "\u{e0e8}";
    pub const CLOCK: &str = "\u{e087}";
    pub const EXTERNAL_LINK: &str = "\u{e0b9}";
    pub const CIRCLE_ALERT: &str = "\u{e077}";
    pub const CIRCLE_CHECK: &str = "\u{e226}";
    pub const LAYERS: &str = "\u{e529}";
    pub const SLIDERS_HORIZONTAL: &str = "\u{e29a}";
    pub const ELLIPSIS: &str = "\u{e0b6}";
    pub const ARROW_UP_NARROW_WIDE: &str = "\u{e04c}";
    pub const ARROW_DOWN_WIDE_NARROW: &str = "\u{e047}";
    pub const FILE_TEXT: &str = "\u{e0cc}";
    pub const INFO: &str = "\u{e0f9}";
    pub const CPU: &str = "\u{e0a9}";
    pub const WIFI: &str = "\u{e1ae}";
    pub const DOWNLOAD: &str = "\u{e0b2}";
    pub const ARROW_UP: &str = "\u{e04a}";
    pub const ARROW_DOWN: &str = "\u{e042}";
    pub const UNPLUG: &str = "\u{e45d}";
}

// ---------- theme ----------
static DARK: AtomicBool = AtomicBool::new(true);
#[derive(Clone, Copy)]
struct Pal {
    bg: Color32, surface: Color32, hover: Color32, input: Color32, input_edge: Color32, edge: Color32,
    text: Color32, muted: Color32, subtle: Color32,
    ghost: Color32, ghost_hover: Color32, ghost_edge: Color32, ghost_text: Color32,
    primary: Color32, primary_hover: Color32, red: Color32, red_text: Color32, tint: Color32, tint_edge: Color32,
    off: Color32, count: Color32,
}
const fn rgb(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
const GREEN: Color32 = rgb(0x10b981);
const AMBER: Color32 = rgb(0xfbbf24);
fn pal() -> Pal {
    if DARK.load(Ordering::Relaxed) {
        Pal {
            bg: rgb(0x0f0f11), surface: rgb(0x18181b), hover: rgb(0x232326), input: rgb(0x0f0f11), input_edge: rgb(0x3f3f46), edge: rgb(0x27272a),
            text: rgb(0xf4f4f5), muted: rgb(0xa1a1aa), subtle: rgb(0x7c7c85),
            ghost: rgb(0x232326), ghost_hover: rgb(0x37373d), ghost_edge: rgb(0x3f3f46), ghost_text: rgb(0xf4f4f5),
            primary: rgb(0xdc2626), primary_hover: rgb(0xef4444), red: rgb(0xef4444), red_text: rgb(0xf87171), tint: rgb(0x38191c), tint_edge: rgb(0x7f2a2d),
            off: rgb(0x3f3f46), count: rgb(0x2a2a2e),
        }
    } else {
        Pal {
            bg: rgb(0xfafafa), surface: rgb(0xffffff), hover: rgb(0xfff7f7), input: rgb(0xffffff), input_edge: rgb(0xd4d4d8), edge: rgb(0xe4e4e7),
            text: rgb(0x18181b), muted: rgb(0x52525b), subtle: rgb(0x85858f),
            ghost: rgb(0xffffff), ghost_hover: rgb(0xf4f4f5), ghost_edge: rgb(0xdcdce0), ghost_text: rgb(0x3f3f46),
            primary: rgb(0xdc2626), primary_hover: rgb(0xb91c1c), red: rgb(0xdc2626), red_text: rgb(0xb91c1c), tint: rgb(0xfef2f2), tint_edge: rgb(0xfca5a5),
            off: rgb(0xd4d4d8), count: rgb(0xe9e9ec),
        }
    }
}
fn reg(size: f32) -> FontId { FontId::proportional(size) }
fn semi(size: f32) -> FontId { FontId::new(size, egui::FontFamily::Name("semi".into())) }
fn ico(size: f32) -> FontId { FontId::new(size, egui::FontFamily::Name("icon".into())) }
fn mono(size: f32) -> FontId { FontId::monospace(size) }

pub fn setup(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (n, b) in [
        ("inter", &include_bytes!("../assets/Inter-Regular.ttf")[..]),
        ("inter-semi", &include_bytes!("../assets/Inter-SemiBold.ttf")[..]),
        ("lucide", &include_bytes!("../assets/lucide-subset.ttf")[..]),
    ] { f.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b))); }
    let prop = f.families.entry(egui::FontFamily::Proportional).or_default();
    prop.insert(0, "inter".into());
    let mut bold = prop.clone(); // keeps egui's own fonts as a fallback for characters Inter lacks
    bold[0] = "inter-semi".into();
    f.families.insert(egui::FontFamily::Name("semi".into()), bold);
    f.families.insert(egui::FontFamily::Name("icon".into()), vec!["lucide".into()]);
    ctx.set_fonts(f);
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
    let c = pal();
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = c.bg;
    v.window_fill = c.surface;
    v.window_stroke = Stroke::new(1.0_f32, c.ghost_edge);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.extreme_bg_color = c.input;
    v.override_text_color = Some(c.text);
    v.hyperlink_color = c.red;
    v.slider_trailing_fill = true;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(220, 38, 38, 90);
    v.selection.stroke = Stroke::new(1.0_f32, c.red);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(8);
        w.expansion = 0.0;
        w.weak_bg_fill = c.input;
        w.bg_fill = c.input;
        w.bg_stroke = Stroke::new(1.0_f32, c.input_edge);
        w.fg_stroke = Stroke::new(1.0_f32, c.text);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c.edge);
    v.widgets.hovered.weak_bg_fill = c.ghost_hover;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, c.red);
    let mut style = (*ctx.style_of(theme)).clone();
    style.visuals = v;
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(10.0, 6.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    use egui::TextStyle;
    style.text_styles.insert(TextStyle::Heading, semi(20.0));
    style.text_styles.insert(TextStyle::Body, reg(13.0));
    style.text_styles.insert(TextStyle::Button, reg(12.5));
    style.text_styles.insert(TextStyle::Small, reg(11.0));
    style.text_styles.insert(TextStyle::Monospace, mono(12.0));
    ctx.set_style_of(theme, style);
    ctx.set_theme(theme); // the app's own switch decides, not the macOS setting
}

// ---------- building blocks ----------
#[derive(Clone, Copy, PartialEq)]
enum Kind { Primary, Ghost, Danger, Chosen }
// text cut with "…" at a maximum width; returns its size
fn put(p: &egui::Painter, pos: egui::Pos2, al: Align2, s: &str, f: FontId, col: Color32, max: f32) -> Vec2 {
    let mut job = egui::text::LayoutJob::simple_singleline(s.into(), f, col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max.max(8.0));
    let g = p.layout_job(job);
    let r = al.anchor_size(pos, g.size());
    p.galley(r.min, g, col);
    r.size()
}
fn wide(ui: &Ui, s: &str, f: FontId) -> f32 { ui.painter().layout_no_wrap(s.into(), f, Color32::WHITE).size().x }

fn button(ui: &mut Ui, kind: Kind, icon: &str, label: &str, min_w: f32, h: f32) -> Response {
    let c = pal();
    let font = semi(12.0);
    let (tw, iw) = (if label.is_empty() { 0.0 } else { wide(ui, label, font.clone()) }, if icon.is_empty() { 0.0 } else { 14.0 });
    let gap = if tw > 0.0 && iw > 0.0 { 6.0 } else { 0.0 };
    let w = if label.is_empty() { h } else { (tw + iw + gap + 28.0).max(min_w) };
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let hot = resp.hovered() || resp.has_focus();
    let (fill, edge, col) = match kind {
        Kind::Primary => (if hot { c.primary_hover } else { c.primary }, Color32::TRANSPARENT, Color32::WHITE),
        Kind::Ghost => (if hot { c.ghost_hover } else { c.ghost }, c.ghost_edge, c.ghost_text),
        Kind::Danger => (if hot { c.tint } else { c.ghost }, if hot { c.tint_edge } else { c.ghost_edge }, if hot { c.red_text } else { c.ghost_text }),
        Kind::Chosen => (c.tint, c.red, c.red_text),
    };
    let dim = |x: Color32| if ui.is_enabled() { x } else { x.gamma_multiply(0.45) };
    let p = ui.painter();
    p.rect(r, 8.0, dim(fill), Stroke::new(1.0_f32, dim(edge)), StrokeKind::Inside);
    let mut x = r.center().x - (tw + iw + gap) / 2.0;
    if icon == "play" {
        let o = pos2(x + 2.5, r.center().y);
        p.add(egui::Shape::convex_polygon(vec![o + vec2(0.0, -5.0), o + vec2(9.0, 0.0), o + vec2(0.0, 5.0)], dim(col), Stroke::NONE));
    } else if !icon.is_empty() {
        p.text(pos2(x + 7.0, r.center().y), Align2::CENTER_CENTER, icon, ico(14.0), dim(col));
    }
    x += iw + gap;
    if tw > 0.0 { p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, label, font, dim(col)); }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn btn(ui: &mut Ui, kind: Kind, icon: &str, label: &str) -> Response { button(ui, kind, icon, label, 0.0, 32.0) }
fn icon_btn(ui: &mut Ui, kind: Kind, icon: &str, tip: &str) -> Response { button(ui, kind, icon, "", 0.0, 26.0).on_hover_text(tip) }

fn lab(ui: &mut Ui, s: &str) { ui.label(RichText::new(s).size(12.0).color(pal().muted)); }
fn note(ui: &mut Ui, s: &str) { ui.label(RichText::new(s).size(11.5).color(pal().subtle)); }
fn head(ui: &mut Ui, s: &str) { ui.label(RichText::new(s).font(semi(13.0))); }
fn field(ui: &mut Ui, s: &mut String, hint: &str, secret: bool) -> Response {
    let w = ui.available_width();
    ui.add(egui::TextEdit::singleline(s).password(secret).hint_text(RichText::new(hint).color(pal().subtle))
        .margin(Margin::symmetric(12, 9)).desired_width(w).font(reg(13.0)))
}
fn labeled(ui: &mut Ui, l: &str, s: &mut String, hint: &str, secret: bool) -> Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        lab(ui, l);
        field(ui, s, hint, secret)
    }).inner
}
// a drop-down as wide as `w`
fn select(ui: &mut Ui, id: impl std::hash::Hash, w: f32, text: &str, items: impl FnOnce(&mut Ui)) { select_h(ui, id, w, 34.0, text, items) }
fn select_h(ui: &mut Ui, id: impl std::hash::Hash, w: f32, h: f32, text: &str, items: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = vec2(12.0, 6.0);
        ui.spacing_mut().interact_size.y = h;
        egui::ComboBox::from_id_salt(id).width(w).truncate().height(280.0).selected_text(RichText::new(text).size(12.5))
            .icon(|ui, r, v, _, _| { ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::CHEVRON_DOWN, ico(14.0), v.fg_stroke.color); })
            .show_ui(ui, |ui| {
                ui.spacing_mut().interact_size.y = 28.0;
                for w in [&mut ui.visuals_mut().widgets.inactive, ] { w.bg_stroke = Stroke::NONE; }
                items(ui)
            });
    });
}
fn pick(ui: &mut Ui, id: &str, w: f32, v: &mut usize, names: &[&str]) {
    let t = names[(*v).min(names.len() - 1)];
    select(ui, id, w, t, |ui| for (i, n) in names.iter().enumerate() { ui.selectable_value(v, i, *n); });
}
fn card<R>(ui: &mut Ui, pad: i8, f: impl FnOnce(&mut Ui) -> R) -> R {
    let c = pal();
    egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0_f32, c.edge)).corner_radius(12).inner_margin(Margin::same(pad)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        f(ui)
    }).inner
}
fn line(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, pal().edge);
}
// a row whose items are centred on one line; `right` items go in with ui.with_layout(rtl(), ...)
fn row<R>(ui: &mut Ui, h: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), h), Layout::left_to_right(Align::Center), |ui| { ui.set_min_height(h); f(ui) }).inner
}
fn rtl() -> Layout { Layout::right_to_left(Align::Center) }

fn toggle(ui: &mut Ui, on: &mut bool, label: &str, desc: &str) {
    let c = pal();
    let h = if desc.is_empty() { 42.0 } else { 60.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if resp.clicked() { *on = !*on; }
    let p = ui.painter();
    p.rect(r, 8.0, if resp.hovered() { c.hover } else { c.surface }, Stroke::new(1.0_f32, c.edge), StrokeKind::Inside);
    let (x, mx) = (r.left() + 13.0, r.width() - 82.0);
    if desc.is_empty() { put(p, pos2(x, r.center().y), Align2::LEFT_CENTER, label, reg(13.0), c.text, mx); }
    else {
        put(p, pos2(x, r.center().y - 9.0), Align2::LEFT_CENTER, label, semi(13.0), c.text, mx);
        put(p, pos2(x, r.center().y + 10.0), Align2::LEFT_CENTER, desc, reg(11.5), c.muted, mx);
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let s = Rect::from_center_size(pos2(r.right() - 33.0, r.center().y), vec2(38.0, 20.0));
    p.rect_filled(s, 10.0, if *on { c.primary } else { c.off });
    p.circle_filled(pos2(egui::lerp(s.left() + 10.0..=s.right() - 10.0, t), s.center().y), 8.0, Color32::WHITE);
}
// full screen always follows the display, so there the switch only shows that it is on
fn resize_switch(ui: &mut Ui, h: &mut Host, narrow: bool) {
    let full = h.res >= 8 || h.multimon;
    let desc = if narrow { "" } else if full { "Always on in full screen" } else { "Needs Windows 8.1 / Server 2012 R2 or later" };
    ui.add_enabled_ui(!full, |ui| {
        let mut on = full || h.dynres;
        toggle(ui, &mut on, "Resize the remote desktop with the window", desc);
        if !full { h.dynres = on; }
    });
}
fn tick(ui: &mut Ui, on: &mut bool, label: &str) {
    let c = pal();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if resp.clicked() { *on = !*on; }
    let p = ui.painter();
    let (fill, edge) = if *on { (c.tint, c.tint_edge) } else { (if resp.hovered() { c.hover } else { c.surface }, c.edge) };
    p.rect(r, 8.0, fill, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
    let b = Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), vec2(15.0, 15.0));
    if *on {
        p.rect_filled(b, 4.0, c.primary);
        p.text(b.center(), Align2::CENTER_CENTER, ic::CHECK, ico(12.0), Color32::WHITE);
    } else { p.rect(b, 4.0, c.input, Stroke::new(1.0_f32, c.input_edge), StrokeKind::Inside); }
    put(p, pos2(b.right() + 9.0, r.center().y), Align2::LEFT_CENTER, label, reg(12.0), if *on { c.text } else { c.muted }, r.right() - b.right() - 16.0);
}
fn device_tile(ui: &mut Ui, on: &mut bool, icon: &str, label: &str, desc: &str) {
    let c = pal();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::click());
    if resp.clicked() { *on = !*on; }
    let p = ui.painter();
    let (fill, edge) = if *on { (c.tint, c.tint_edge) } else { (if resp.hovered() { c.hover } else { c.surface }, c.edge) };
    p.rect(r, 12.0, fill, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
    let b = Rect::from_min_size(r.min + vec2(14.0, 17.0), vec2(32.0, 32.0));
    p.rect_filled(b, 8.0, if *on { c.primary } else { c.count });
    p.text(b.center(), Align2::CENTER_CENTER, icon, ico(16.0), if *on { Color32::WHITE } else { c.muted });
    let (x, mx) = (b.right() + 12.0, r.right() - b.right() - 22.0);
    put(p, pos2(x, r.center().y - 9.0), Align2::LEFT_CENTER, label, semi(12.0), c.text, mx);
    put(p, pos2(x, r.center().y + 9.0), Align2::LEFT_CENTER, desc, reg(11.0), c.muted, mx);
}
// text in a rounded outline, e.g. the credential on a device card; returns its width
fn badge(p: &egui::Painter, at: egui::Pos2, icon: &str, icol: Color32, s: &str, max: f32) -> f32 {
    let c = pal();
    let mut job = egui::text::LayoutJob::simple_singleline(s.into(), reg(11.0), c.muted);
    job.wrap = egui::text::TextWrapping::truncate_at_width((max - 32.0).max(10.0));
    let g = p.layout_job(job);
    let r = Rect::from_min_size(at, vec2(g.size().x + 32.0, 23.0));
    p.rect_stroke(r, 6.0, Stroke::new(1.0_f32, c.edge), StrokeKind::Inside);
    p.text(pos2(at.x + 14.5, r.center().y), Align2::CENTER_CENTER, icon, ico(12.0), icol);
    p.galley(pos2(at.x + 24.0, r.center().y - g.size().y / 2.0), g, c.muted);
    r.width()
}
fn star(p: &egui::Painter, o: egui::Pos2, full: bool) {
    if !full { p.text(o, Align2::CENTER_CENTER, ic::STAR, ico(16.0), pal().subtle); return; }
    let mut m = egui::Mesh::default(); // a fan from the centre: the outline is not convex
    m.colored_vertex(o, AMBER);
    for k in 0..10 {
        let (a, r) = (std::f32::consts::PI * (k as f32 / 5.0 - 0.5), if k % 2 == 0 { 8.0 } else { 4.1 });
        m.colored_vertex(o + vec2(a.cos() * r, a.sin() * r), AMBER);
        m.add_triangle(0, k + 1, (k + 1) % 10 + 1);
    }
    p.add(egui::Shape::mesh(m));
}
fn ago(ts: i64) -> String {
    if ts <= 0 { return "Never".into(); }
    match now_ts() - ts {
        d if d < 60 => "Just now".into(),
        d if d < 3600 => format!("{}m ago", d / 60),
        d if d < 86400 => format!("{}h ago", d / 3600),
        d => format!("{}d ago", d / 86400),
    }
}
// centred column of at most `max` points, as in the web design
fn page<R>(ui: &mut Ui, max: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    let a = ui.available_rect_before_wrap();
    let w = a.width().min(max);
    let r = Rect::from_min_size(pos2(a.center().x - w / 2.0, a.top()), vec2(w, a.height()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| { ui.set_width(w); f(ui) }).inner
}
fn title(ui: &mut Ui, t: &str, sub: &str, right: impl FnOnce(&mut Ui)) {
    row(ui, 44.0, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(t).font(semi(20.0)));
            ui.add(egui::Label::new(RichText::new(sub).size(12.0).color(pal().muted)).truncate());
        });
        ui.with_layout(rtl(), right);
    });
    ui.add_space(12.0);
}
fn modal<R>(ctx: &egui::Context, id: &str, w: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
    let c = pal();
    let id = Id::new(id);
    egui::Modal::new(id).backdrop_color(Color32::from_black_alpha(140))
        .frame(egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0_f32, c.ghost_edge)).corner_radius(16).inner_margin(Margin::same(20)))
        .show(ctx, |ui| { ui.set_width(w); f(ui) }).inner
}
fn buttons(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), rtl(), f);
}

// ---------- session settings, shared by Quick Connect, Settings and the device editor ----------
fn session_panel(ui: &mut Ui, id: &str, h: &mut Host, tab: &mut Tab, narrow: bool) {
    let c = pal();
    let tabs = [(Tab::Display, ic::MONITOR, "Display"), (Tab::Resources, ic::LAYERS, if narrow { "Resources" } else { "Local Resources" }),
        (Tab::Experience, ic::SLIDERS_HORIZONTAL, "Experience"), (Tab::Advanced, ic::SHIELD_CHECK, "Advanced")];
    if narrow {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (t, _, n) in tabs { if button(ui, if *tab == t { Kind::Primary } else { Kind::Ghost }, "", n, 0.0, 27.0).clicked() { *tab = t; } }
        });
    } else {
        egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0_f32, c.edge)).corner_radius(8).inner_margin(Margin::same(4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (t, i, n) in tabs {
                    let on = *tab == t;
                    let w = wide(ui, n, semi(12.0)) + 50.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 29.0), Sense::click());
                    if on { ui.painter().rect_filled(r, 6.0, c.primary); }
                    let col = if on { Color32::WHITE } else if resp.hovered() { c.red } else { c.muted };
                    ui.painter().text(pos2(r.left() + 21.0, r.center().y), Align2::CENTER_CENTER, i, ico(14.0), col);
                    ui.painter().text(pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, n, semi(12.0), col);
                    if resp.clicked() { *tab = t; }
                }
            });
        });
    }
    ui.add_space(4.0);
    let size = if h.res >= 8 { "Full screen".to_string() } else { format!("{} × {}", RES[h.res as usize].0, RES[h.res as usize].1) };
    match *tab {
        Tab::Display => {
            let size_and_colour = |ui: &mut Ui, h: &mut Host| {
                row(ui, if narrow { 20.0 } else { 38.0 }, |ui| {
                    if narrow { lab(ui, "Resolution"); } else {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            head(ui, "Display Configuration");
                            note(ui, "All the way right is full screen");
                        });
                    }
                    ui.with_layout(rtl(), |ui| {
                        if narrow { ui.label(RichText::new(&size).font(mono(11.5)).color(c.red)); return; }
                        let w = wide(ui, &size, mono(12.0)) + 20.0;
                        let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
                        ui.painter().rect(r, 6.0, c.tint, Stroke::new(1.0_f32, c.tint_edge), StrokeKind::Inside);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, &size, mono(12.0), c.red_text);
                    });
                });
                // the slider
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click_and_drag());
                let (a, b) = (r.left() + 8.0, r.right() - 8.0);
                if let Some(p) = resp.interact_pointer_pos() { h.res = (((p.x - a) / (b - a)).clamp(0.0, 1.0) * 8.0).round() as u32; }
                if resp.has_focus() {
                    let (l, g) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
                    if l { h.res = h.res.saturating_sub(1); }
                    if g { h.res = (h.res + 1).min(8); }
                }
                let x = a + (b - a) * h.res.min(8) as f32 / 8.0;
                let p = ui.painter();
                let rail = Rect::from_min_max(pos2(r.left(), r.center().y - 4.0), pos2(r.right(), r.center().y + 4.0));
                p.rect_filled(rail, 4.0, c.off);
                p.rect_filled(Rect::from_min_max(rail.min, pos2(x, rail.bottom())), 4.0, c.primary);
                p.circle(pos2(x, r.center().y), 8.0, if resp.hovered() || resp.dragged() { c.primary_hover } else { c.primary }, Stroke::new(2.0_f32, c.surface));
                if !narrow {
                    let (t, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
                    ui.painter().text(t.left_center(), Align2::LEFT_CENTER, "640×480", mono(10.0), c.subtle);
                    ui.painter().text(t.center(), Align2::CENTER_CENTER, "1280×1024", mono(10.0), c.subtle);
                    ui.painter().text(t.right_center(), Align2::RIGHT_CENTER, "Full screen", mono(10.0), c.subtle);
                }
                ui.add_space(4.0);
                lab(ui, "Color Depth");
                let w = (ui.available_width() - 24.0) / 4.0;
                ui.horizontal(|ui| for (i, b) in BPP.iter().enumerate() {
                    if button(ui, if h.color == i { Kind::Chosen } else { Kind::Ghost }, "", &format!("{}-bit", b), w, 30.0).clicked() { h.color = i; }
                });
            };
            if narrow {
                size_and_colour(ui, h);
                resize_switch(ui, h, true);
                toggle(ui, &mut h.multimon, "Use all monitors", "");
                toggle(ui, &mut h.bar, "Connection bar", "");
            } else {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.columns(2, |cs| {
                    for u in cs.iter_mut() { u.spacing_mut().item_spacing = vec2(8.0, 8.0); }
                    card(&mut cs[0], 16, |ui| size_and_colour(ui, h));
                    resize_switch(&mut cs[1], h, false);
                    toggle(&mut cs[1], &mut h.multimon, "Use all my monitors", "Spread the session over every display");
                    toggle(&mut cs[1], &mut h.bar, "Display the connection bar", "Show the top control bar when in full screen");
                });
            }
        }
        Tab::Resources => {
            let n = if narrow { 1 } else { 2 };
            ui.columns(n, |cs| {
                let w = cs[0].available_width();
                lab(&mut cs[0], "Remote audio");
                pick(&mut cs[0], &format!("{id}audio"), w, &mut h.audio, &AUDIO);
                lab(&mut cs[n - 1], "Apply Windows key combinations");
                pick(&mut cs[n - 1], &format!("{id}keyb"), w, &mut h.keyb, &KEYB);
            });
            if narrow {
                ui.columns(2, |cs| {
                    tick(&mut cs[0], &mut h.printers, "Printers"); tick(&mut cs[1], &mut h.clipboard, "Clipboard");
                    tick(&mut cs[0], &mut h.drives, "Drives"); tick(&mut cs[1], &mut h.smart, "Smart cards");
                });
            } else {
                let n = if ui.available_width() > 760.0 { 4 } else { 2 };
                ui.columns(n, |cs| {
                    device_tile(&mut cs[0], &mut h.printers, ic::PRINTER, "Printers", "Redirect local printers");
                    device_tile(&mut cs[1], &mut h.clipboard, ic::CLIPBOARD, "Clipboard", "Copy and paste");
                    device_tile(&mut cs[2 % n], &mut h.drives, ic::HARD_DRIVE, "Drives", "Redirect local storage");
                    device_tile(&mut cs[3 % n], &mut h.smart, ic::CREDIT_CARD, "Smart Cards", "Pass through readers");
                });
            }
        }
        Tab::Experience => {
            let feats = |ui: &mut Ui, h: &mut Host| {
                lab(ui, "Connection speed preset (sets the visual features)");
                let (old, w) = (h.perf, ui.available_width().min(448.0));
                pick(ui, &format!("{id}perf"), w, &mut h.perf, &PERF);
                if h.perf != old { h.feats = PRESETS[h.perf.min(6)]; }
                let n = if narrow { 1 } else { 3 };
                ui.columns(n, |cs| for i in 0..6 { tick(&mut cs[i % n], &mut h.feats[i], FEATS[i]); });
            };
            if narrow { feats(ui, h); } else { card(ui, 16, |ui| feats(ui, h)); }
            let n = if narrow { 1 } else { 2 };
            ui.columns(n, |cs| {
                let d = |s: &'static str| if narrow { "" } else { s };
                toggle(&mut cs[0], &mut h.bmp, "Persistent bitmap caching", d("Uses less bandwidth for repeated images"));
                toggle(&mut cs[n - 1], &mut h.recon, "Reconnect if dropped", d("Tries again after a network loss"));
            });
        }
        Tab::Advanced => {
            let auth = |ui: &mut Ui, h: &mut Host| {
                lab(ui, "If server authentication fails");
                let w = ui.available_width().min(448.0);
                pick(ui, &format!("{id}auth"), w, &mut h.auth, &AUTH);
            };
            if narrow { auth(ui, h); } else { card(ui, 16, |ui| auth(ui, h)); }
            toggle(ui, &mut h.admin, "Connect to an admin session", if narrow { "" } else { "Use the server's administrative session" });
        }
    }
}

// the fields of a gateway: server, logon method and what that method needs
fn gateway_fields(ui: &mut Ui, id: &str, g: &mut Gateway, creds: &[Cred]) {
    labeled(ui, "Gateway server", &mut g.host, "rdg.example.com", false);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        lab(ui, "Logon method");
        let w = ui.available_width();
        pick(ui, &format!("{id}logon"), w, &mut g.logon, &LOGON);
    });
    match g.logon {
        1 => {
            labeled(ui, "Gateway user name", &mut g.user, "DOMAIN\\user", false);
            labeled(ui, "Gateway password", &mut g.pass, "Password", true);
        }
        2 => { labeled(ui, "Gateway Access Token", &mut g.token, "Stored in the macOS Keychain", true); }
        3 => {
            lab(ui, "Saved credential");
            let t = creds.iter().find(|c| Some(c.id) == g.cred).map_or("Select a saved credential...".into(), |c| format!("{} ({})", c.name, c.user));
            let w = ui.available_width();
            select(ui, format!("{id}cred"), w, &t, |ui| for c in creds { ui.selectable_value(&mut g.cred, Some(c.id), format!("{} ({})", c.name, c.user)); });
        }
        _ => {}
    }
    tick(ui, &mut g.bypass, "Bypass the gateway for local addresses");
}

// ---------- release notes ----------
// one line of Markdown as text: **bold**, `code` and [links](url) (shown as their text)
fn inline(s: &str, size: f32, col: Color32) -> egui::text::LayoutJob {
    let c = pal();
    let mut job = egui::text::LayoutJob::default();
    let (mut bold, mut code, mut rest) = (false, false, s);
    let mut add = |t: &str, bold: bool, code: bool| if !t.is_empty() {
        let mut f = egui::TextFormat::simple(if code { mono(size - 0.5) } else if bold { semi(size) } else { reg(size) }, if bold || code { c.text } else { col });
        if code { f.background = c.count; }
        job.append(t, 0.0, f);
    };
    while !rest.is_empty() {
        let i = rest.find(|ch| ch == '*' || ch == '`' || ch == '[').unwrap_or(rest.len());
        add(&rest[..i], bold, code);
        rest = &rest[i..];
        if rest.starts_with('`') { code = !code; rest = &rest[1..]; }
        else if !code && rest.starts_with("**") { bold = !bold; rest = &rest[2..]; }
        else if let (false, true, Some((t, r))) = (code, rest.starts_with('['), rest[..].strip_prefix('[').and_then(|r| r.split_once("]("))) {
            if let Some((_, after)) = r.split_once(')') { add(t, bold, false); rest = after; } else { add("[", bold, code); rest = &rest[1..]; }
        } else if let Some(ch) = rest.chars().next() { add(&rest[..ch.len_utf8()], bold, code); rest = &rest[ch.len_utf8()..]; }
    }
    job
}
fn release_notes(ui: &mut Ui, md: &str) {
    let c = pal();
    ui.spacing_mut().item_spacing.y = 5.0;
    let (mut any, mut comment) = (false, false);
    for l in md.lines() {
        let t = l.trim();
        // not shown: HTML (images, comments, folding), images, code fences and rules
        if comment || t.starts_with("<!--") { comment = !t.contains("-->"); continue; }
        if t.is_empty() || t.starts_with('<') || t.starts_with("![") || t.starts_with("```") || t.chars().all(|c| c == '-') { continue; }
        any = true;
        if t.starts_with('#') {
            ui.add_space(3.0);
            ui.label(inline(&format!("**{}**", t.trim_start_matches('#').trim().replace("**", "")), 12.5, c.text));
        } else if let Some(x) = t.strip_prefix("- ").or(t.strip_prefix("* ")) {
            let deep = if l.starts_with("  ") || l.starts_with('\t') { 14.0 } else { 0.0 };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().interact_size.y = 0.0;
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(4.0 + deep);
                let (r, _) = ui.allocate_exact_size(vec2(13.0, 16.0), Sense::hover());
                ui.painter().circle_filled(pos2(r.left() + 2.5, r.top() + 8.0), 2.0, c.red);
                ui.add(egui::Label::new(inline(x, 12.5, c.muted)).wrap());
            });
        } else { ui.add(egui::Label::new(inline(t, 12.5, c.muted)).wrap()); }
    }
    if !any { ui.label(RichText::new("No release notes for this version.").size(12.5).color(c.subtle)); }
}
fn release_list(ui: &mut Ui, v: &[Release], max_h: f32) {
    let c = pal();
    egui::Frame::new().fill(c.bg).stroke(Stroke::new(1.0_f32, c.edge)).corner_radius(10).show(ui, |ui| {
        ui.visuals_mut().clip_rect_margin = 0.0; // cut the text at the border, not just past it
        egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                for (i, r) in v.iter().enumerate() {
                    if i > 0 { ui.add_space(8.0); line(ui); ui.add_space(4.0); }
                    row(ui, 24.0, |ui| {
                        ui.label(RichText::new(&r.ver).font(semi(14.0)));
                        if i == 0 && v.len() > 1 {
                            let (b, _) = ui.allocate_exact_size(vec2(wide(ui, "Latest", semi(10.5)) + 16.0, 19.0), Sense::hover());
                            ui.painter().rect(b, 9.5, c.tint, Stroke::new(1.0_f32, c.tint_edge), StrokeKind::Inside);
                            ui.painter().text(b.center(), Align2::CENTER_CENTER, "Latest", semi(10.5), c.red_text);
                        }
                        ui.with_layout(rtl(), |ui| ui.label(RichText::new(&r.date).size(11.5).color(c.subtle)));
                    });
                    release_notes(ui, &r.notes);
                }
            });
        });
    });
}

// ---------- screens ----------
#[derive(Clone, Copy, PartialEq)]
enum Top { None, Host, Cred, Gw, Confirm, Prompt, Sessions, Update, Problem } // the dialog in front gets Enter and Escape

impl App {
    fn top(&self) -> Top {
        if !self.problems.is_empty() { Top::Problem }
        else if self.upd_prompt.is_some() { Top::Update }
        else if self.cred_prompt.is_some() { Top::Prompt }
        else if self.confirm_del.is_some() || self.confirm_batch.is_some() { Top::Confirm }
        else if self.show_sessions || self.connecting() { Top::Sessions }
        else if self.edit_cred.is_some() { Top::Cred }
        else if self.edit_gw.is_some() { Top::Gw }
        else if self.edit_host.is_some() { Top::Host }
        else { Top::None }
    }
    // sessions whose desktop has not appeared yet (or appeared a moment ago) are shown in the Connecting dialog
    fn connecting(&self) -> bool { self.sessions.iter().any(|s| s.in_overlay()) }

    pub fn open_host_edit(&mut self, idx: Option<usize>) {
        let h = idx.and_then(|i| self.hosts.get(i).cloned()).unwrap_or_else(|| self.fresh_host());
        self.edit_host = Some(HostEdit::new(idx, h));
    }
    pub fn select_only(&mut self, i: usize) {
        self.multi.clear();
        self.multi.insert(i);
        self.selected = Some(i);
    }
    fn delete_batch(&mut self, idx: Vec<usize>) {
        let mut idx = idx;
        idx.sort_unstable();
        idx.dedup();
        for i in idx.into_iter().rev() { if i < self.hosts.len() { self.hosts.remove(i); } }
        self.multi.clear();
        self.selected = None;
        self.save_say("Devices deleted");
    }
    fn swap_hosts(&mut self, a: usize, b: usize) {
        self.hosts.swap(a, b);
        let (a_in, b_in) = (self.multi.remove(&a), self.multi.remove(&b));
        if a_in { self.multi.insert(b); }
        if b_in { self.multi.insert(a); }
        if self.selected == Some(a) { self.selected = Some(b); } else if self.selected == Some(b) { self.selected = Some(a); }
        self.save_quiet();
    }
    fn start(&mut self, v: Vec<usize>) {
        if v.len() == 1 { self.connect(v[0]); } else if v.len() > 1 { self.connect_many(v); }
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        let c = pal();
        egui::TopBottomPanel::top("top").exact_height(44.0).frame(egui::Frame::new().fill(c.surface).inner_margin(Margin::symmetric(16, 0))).show(ctx, |ui| {
            // this strip replaces the window's title bar: drag it to move the window
            let drag = ui.interact(ui.max_rect().expand2(vec2(16.0, 0.0)), Id::new("titlebar"), Sense::click_and_drag());
            if drag.double_clicked() {
                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
            } else if drag.drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
            row(ui, 44.0, |ui| {
                if cfg!(target_os = "macos") && !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) { ui.add_space(64.0); } // close/minimise/zoom buttons
                if let Some(l) = &self.logo { ui.add(egui::Image::new((l.id(), vec2(24.0, 24.0)))); }
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new("rusty-mstsc").font(semi(14.0))).selectable(false));
                let w = wide(ui, "GitHub", semi(11.0)) + 38.0;
                let (r, g) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
                ui.painter().rect(r, 11.0, if g.hovered() { c.ghost_hover } else { c.ghost }, Stroke::new(1.0_f32, c.ghost_edge), StrokeKind::Inside);
                ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, "GitHub", semi(11.0), c.ghost_text);
                ui.painter().text(pos2(r.right() - 15.0, r.center().y), Align2::CENTER_CENTER, ic::EXTERNAL_LINK, ico(11.0), c.muted);
                if g.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { open_url(GITHUB_URL); }
                ui.with_layout(rtl(), |ui| {
                    if icon_btn(ui, Kind::Ghost, if self.dark { ic::SUN } else { ic::MOON }, "Switch light/dark").clicked() { self.switch_theme(ctx); }
                    if !self.sessions.is_empty() {
                        let t = format!("{} live", self.sessions.len());
                        let w = wide(ui, &t, semi(11.5)) + 34.0;
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
                        ui.painter().rect(r, 13.0, if resp.hovered() { c.ghost_hover } else { c.ghost }, Stroke::new(1.0_f32, c.ghost_edge), StrokeKind::Inside);
                        ui.painter().circle_filled(pos2(r.left() + 14.0, r.center().y), 4.0, GREEN);
                        ui.painter().text(pos2(r.left() + 24.0, r.center().y), Align2::LEFT_CENTER, t, semi(11.5), c.text);
                        if resp.on_hover_text("See live sessions and disconnect them").clicked() { self.show_sessions = true; }
                    }
                });
            });
        });
    }
    pub fn switch_theme(&mut self, ctx: &egui::Context) {
        self.theme = Some(!self.dark); // from now on the user's choice, not the macOS setting
        self.sync_theme(ctx);
        self.save_quiet();
    }
    // show the chosen theme, or the current macOS one (also when it changes while the app is open)
    pub fn sync_theme(&mut self, ctx: &egui::Context) {
        let dark = self.theme.or(ctx.system_theme().map(|t| t == egui::Theme::Dark)).unwrap_or(self.dark);
        if dark != self.dark { self.dark = dark; apply_theme(ctx, dark); }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let c = pal();
        egui::SidePanel::left("nav").exact_width(220.0).resizable(false).frame(egui::Frame::new().fill(c.surface).inner_margin(Margin::same(10))).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let nav = |ui: &mut Ui, icon: &str, label: &str, n: Option<usize>, on: bool| -> bool {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                let p = ui.painter();
                let round = egui::CornerRadius { nw: 0, sw: 0, ne: 8, se: 8 };
                if on {
                    p.rect_filled(r, round, c.tint);
                    p.rect_filled(Rect::from_min_size(r.min, vec2(2.0, r.height())), 0.0, c.red);
                } else if resp.hovered() { p.rect_filled(r, round, c.ghost_hover); }
                let col = if on { c.red_text } else if resp.hovered() { c.text } else { c.muted };
                p.text(pos2(r.left() + 22.0, r.center().y), Align2::CENTER_CENTER, icon, ico(16.0), col);
                p.text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, label, reg(13.5), col);
                if let Some(n) = n {
                    let t = n.to_string();
                    let w = wide(ui, &t, reg(11.0)) + 13.0;
                    let b = Rect::from_center_size(pos2(r.right() - 12.0 - w / 2.0, r.center().y), vec2(w, 20.0));
                    p.rect_filled(b, 10.0, if on { c.tint_edge.gamma_multiply(0.45) } else { c.count });
                    p.text(b.center(), Align2::CENTER_CENTER, t, reg(11.0), col);
                }
                resp.clicked()
            };
            ui.add_space(8.0);
            ui.horizontal(|ui| { ui.add_space(12.0); ui.label(RichText::new("WORKSPACE").font(semi(10.0)).color(c.subtle)); });
            let fav = self.hosts.iter().filter(|h| h.fav).count();
            for (s, i, l, n) in [
                (Section::Quick, ic::ZAP, "Quick Connect", None), (Section::Favorites, ic::STAR, "Favorites", Some(fav)),
                (Section::Devices, ic::SERVER, "Devices", Some(self.hosts.len())), (Section::Credentials, ic::KEY_ROUND, "Credentials", Some(self.creds.len())),
                (Section::Gateways, ic::SHIELD_CHECK, "Gateways", Some(self.gws.len())),
            ] {
                if nav(ui, i, l, n, self.section == s) { self.section = s; self.multi.clear(); self.selected = None; }
            }
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if nav(ui, if self.dark { ic::SUN } else { ic::MOON }, if self.dark { "Switch to Light Mode" } else { "Switch to Dark Mode" }, None, false) { self.switch_theme(ctx); }
                if nav(ui, ic::SETTINGS, "Settings", None, self.section == Section::Settings) { self.section = Section::Settings; }
                ui.add_space(4.0);
                line(ui);
            });
        });
    }

    // ----- Quick Connect -----
    fn quick_view(&mut self, ui: &mut Ui) {
        let c = pal();
        let (mut go, mut save) = (false, false);
        egui::ScrollArea::vertical().show(ui, |ui| page(ui, 896.0, |ui| {
            title(ui, "Quick Connect", "Start a session now without saving it, or change the display and redirection options below.", |_| {});
            card(ui, 20, |ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let q = &mut self.quick;
                ui.columns(3, |cs| {
                    let a = labeled(&mut cs[0], "Computer / Server", &mut q.server, "10.0.12.45 or pc.example.com", false);
                    let b = labeled(&mut cs[1], "User name", &mut q.user, "DOMAIN\\username", false);
                    let d = labeled(&mut cs[2], "Password", &mut q.pass, "Password", true);
                    go = [a, b, d].iter().any(|r| r.lost_focus()) && cs[0].input(|i| i.key_pressed(Key::Enter));
                });
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(4.0);
                line(ui);
                row(ui, 34.0, |ui| {
                    ui.label(RichText::new(ic::SHIELD_CHECK).font(ico(16.0)).color(c.red));
                    ui.label(RichText::new("RD Gateway").font(semi(12.5)));
                    ui.with_layout(rtl(), |ui| {
                        let t = match q.gw { QuickGw::None => "Do not use".into(), QuickGw::Manual => "Use these settings".into(),
                            QuickGw::Saved(id) => self.gws.iter().find(|g| g.id == id).map_or("Do not use".to_string(), |g| format!("Saved: {}", g.name)) };
                        select(ui, "q_gw", 220.0, &t, |ui| {
                            ui.selectable_value(&mut q.gw, QuickGw::None, "Do not use");
                            for g in &self.gws { ui.selectable_value(&mut q.gw, QuickGw::Saved(g.id), format!("Saved: {}", g.name)); }
                            ui.selectable_value(&mut q.gw, QuickGw::Manual, "Use these settings");
                        });
                    });
                });
                if q.gw == QuickGw::Manual { gateway_fields(ui, "q_", &mut q.manual, &self.creds); }
                row(ui, 34.0, |ui| {
                    let d = &q.session;
                    ui.label(RichText::new(ic::CPU).font(ico(14.0)).color(c.red));
                    let size = if d.res >= 8 { "Full screen".to_string() } else { format!("{}×{}", RES[d.res as usize].0, RES[d.res as usize].1) };
                    ui.label(RichText::new(format!("{} · {}-bit · {}", size, BPP[d.color.min(3)], PERF[d.perf.min(6)].split(" (").next().unwrap_or(""))).size(12.0).color(c.muted));
                    ui.with_layout(rtl(), |ui| {
                        if btn(ui, Kind::Primary, "play", "Connect").clicked() { go = true; }
                        if btn(ui, Kind::Ghost, "", "Save as Device").clicked() { save = true; }
                    });
                });
            });
            ui.add_space(14.0);
            head(ui, "Session Settings");
            note(ui, "Used only by Quick Connect. Defaults for new devices are under Settings.");
            let before = self.quick.session.to_line();
            session_panel(ui, "quick", &mut self.quick.session, &mut self.quick.tab, false);
            self.save_when_done(ui, before != self.quick.session.to_line());
            ui.add_space(24.0);
        }));
        if save {
            let mut h = self.quick.session.clone();
            h.name = self.quick.server.trim().into();
            let mut e = HostEdit::new(None, h);
            if !self.quick.user.trim().is_empty() { e.new_cred = true; e.user = self.quick.user.clone(); e.pass = self.quick.pass.clone(); }
            match self.quick.gw { QuickGw::Saved(id) => e.h.gw = Some(id), QuickGw::Manual => { e.new_gw = true; e.gw = self.quick.manual.clone(); } _ => {} }
            self.edit_host = Some(e);
        } else if go { self.connect_quick(); }
    }
    fn defaults_panel(&mut self, ui: &mut Ui) {
        let before = self.defaults.to_line();
        session_panel(ui, "def", &mut self.defaults, &mut self.tab, false);
        self.save_when_done(ui, before != self.defaults.to_line());
    }
    // save changed session settings, but not on every step of a slider drag
    fn save_when_done(&mut self, ui: &Ui, changed: bool) {
        self.defaults_dirty |= changed;
        if self.defaults_dirty && !ui.input(|i| i.pointer.any_down()) { self.defaults_dirty = false; self.save_quiet(); }
    }

    // ----- Settings -----
    fn settings_view(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| page(ui, 896.0, |ui| {
            title(ui, "Settings", "Defaults for new devices. Saved devices and Quick Connect keep their own settings.", |_| {});
            self.defaults_panel(ui);
            ui.add_space(14.0);
            head(ui, "Appearance");
            card(ui, 16, |ui| row(ui, 34.0, |ui| {
                ui.label("Theme");
                ui.with_layout(rtl(), |ui| {
                    let mut k = match self.theme { None => 0, Some(false) => 1, Some(true) => 2 };
                    let old = k;
                    pick(ui, "theme", 200.0, &mut k, &["Same as macOS", "Light", "Dark"]);
                    if k != old { self.theme = [None, Some(false), Some(true)][k]; self.save_quiet(); }
                });
            }));
            ui.add_space(14.0);
            head(ui, "About");
            card(ui, 16, |ui| row(ui, 34.0, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(format!("rusty-mstsc {}", VERSION)).font(semi(13.0)));
                    note(ui, &format!("Logs are kept for {} days.", LOG_DAYS));
                });
                ui.with_layout(rtl(), |ui| {
                    if btn(ui, Kind::Ghost, ic::FILE_TEXT, "Open logs folder").clicked() { let _ = Command::new("open").arg(log_dir()).spawn(); }
                    if self.last_log.exists() && btn(ui, Kind::Ghost, "", "Open last log").clicked() { let _ = Command::new("open").arg(&self.last_log).spawn(); }
                });
            }));
            ui.add_space(24.0);
        }));
    }

    // ----- Devices and Favorites -----
    fn host_menu(&mut self, ui: &mut Ui, i: usize) {
        let Some(h) = self.hosts.get(i).cloned() else { return };
        ui.set_min_width(170.0);
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
        let mut close = true;
        let live = self.sessions.iter().position(|s| !s.killed && s.server.eq_ignore_ascii_case(h.name.trim()));
        let pos = self.shown_order.iter().position(|&x| x == i);
        let up = pos.and_then(|p| p.checked_sub(1)).map(|p| self.shown_order[p]);
        let down = pos.and_then(|p| self.shown_order.get(p + 1).copied());
        if live.is_some() && ui.button("Disconnect").clicked() { if let Some(k) = live { self.disconnect(k); } }
        else if ui.button("Connect").clicked() { self.connect(i); }
        else if ui.button("Configure...").clicked() { self.open_host_edit(Some(i)); }
        else if ui.button("Duplicate").clicked() { self.duplicate(i); }
        else if ui.button("Export...").clicked() { self.export_host(i); }
        else if ui.button(if h.fav { "Remove from Favorites" } else { "Add to Favorites" }).clicked() { self.hosts[i].fav = !h.fav; self.save_quiet(); }
        else if self.sort_by == SortBy::Manual && ui.add_enabled(up.is_some(), egui::Button::new("Move up")).clicked() { if let Some(n) = up { self.swap_hosts(i, n); } }
        else if self.sort_by == SortBy::Manual && ui.add_enabled(down.is_some(), egui::Button::new("Move down")).clicked() { if let Some(n) = down { self.swap_hosts(i, n); } }
        else if ui.button(RichText::new("Delete...").color(pal().red_text)).clicked() { self.confirm_del = Some(Del::Host(i)); }
        else { close = false; }
        if close { ui.close_menu(); }
    }

    fn device_card(&mut self, ui: &mut Ui, i: usize) -> Rect {
        let c = pal();
        let h = self.hosts[i].clone();
        let name = if h.friendly.is_empty() { &h.name } else { &h.friendly };
        let cred = self.cred_by(h.cred).map_or("Ask when required".to_string(), |c| c.name.clone());
        let gw = self.gw_by(h.gw).map(|g| g.name.clone());
        let live = self.sessions.iter().any(|s| s.server.eq_ignore_ascii_case(h.name.trim()));
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::click());
        let (sel, hot) = (self.multi.contains(&i), ui.rect_contains_pointer(r));
        let p = ui.painter().clone();
        p.rect(r, 12.0, if sel { c.tint } else if hot { c.hover } else { c.surface },
            Stroke::new(if sel { 1.5_f32 } else { 1.0 }, if sel { c.red } else if hot { c.tint_edge } else { c.edge }), StrokeKind::Inside);
        let b = Rect::from_min_size(r.min + vec2(16.0, 16.0), vec2(40.0, 40.0));
        p.rect_filled(b, 8.0, if sel { c.primary } else { c.tint });
        p.text(b.center(), Align2::CENTER_CENTER, if sel { ic::CHECK } else { ic::MONITOR }, ico(20.0), if sel { Color32::WHITE } else { c.red_text });
        if live { p.circle(b.right_top() + vec2(-2.0, 2.0), 5.0, GREEN, Stroke::new(2.0_f32, c.surface)); }
        let (x, w) = (b.right() + 12.0, r.right() - b.right() - 56.0);
        put(&p, pos2(x, b.top() + 11.0), Align2::LEFT_CENTER, name, semi(14.0), c.text, w);
        put(&p, pos2(x, b.top() + 30.0), Align2::LEFT_CENTER, &h.name, mono(12.0), c.muted, w);
        // badges: credential and gateway
        let (l, full) = (r.left() + 16.0, r.width() - 32.0);
        let half = if gw.is_some() { full * 0.5 - 3.0 } else { full };
        let bw = badge(&p, pos2(l, r.top() + 70.0), ic::KEY_ROUND, c.red, &cred, half);
        if let Some(g) = gw { badge(&p, pos2(l + bw + 6.0, r.top() + 70.0), ic::SHIELD_CHECK, GREEN, &g, full - bw - 6.0); }
        p.hline(l..=l + full, r.top() + 109.0, Stroke::new(1.0_f32, c.edge));
        let fy = r.top() + 134.0;
        p.text(pos2(l + 6.0, fy), Align2::CENTER_CENTER, ic::CLOCK, ico(12.0), c.subtle);
        p.text(pos2(l + 17.0, fy), Align2::LEFT_CENTER, if live { "Connected".into() } else { ago(h.last_connected) }, reg(11.0), if live { GREEN } else { c.subtle });
        // star
        let sr = Rect::from_center_size(pos2(r.right() - 28.0, r.top() + 28.0), vec2(26.0, 26.0));
        let s = ui.interact(sr, ui.id().with(("fav", i)), Sense::click()).on_hover_text("Favorite");
        star(&p, sr.center(), h.fav);
        if s.clicked() { self.hosts[i].fav = !h.fav; self.save_quiet(); }
        // actions: always laid out (an open menu must survive the pointer leaving the card), visible on hover or when selected
        let ar = Rect::from_min_size(pos2(r.right() - 16.0 - 156.0, fy - 14.0), vec2(156.0, 28.0));
        ui.scope_builder(egui::UiBuilder::new().id_salt(("act", i)).max_rect(ar).layout(rtl()), |ui| {
            let menu_id = Id::new(("menu_open", i));
            let open = ui.data(|d| d.get_temp::<bool>(menu_id)).unwrap_or(false);
            if !(hot || sel || open) { ui.set_opacity(0.0); }
            ui.spacing_mut().item_spacing.x = 5.0;
            let more = ui.scope(|ui| {
                ui.spacing_mut().button_padding = vec2(6.0, 4.0);
                ui.spacing_mut().interact_size.y = 26.0;
                let v = &mut ui.visuals_mut().widgets;
                for w in [&mut v.inactive, &mut v.hovered, &mut v.active, &mut v.open] { w.weak_bg_fill = c.ghost; w.bg_stroke = Stroke::new(1.0_f32, c.ghost_edge); }
                ui.menu_button(RichText::new(ic::ELLIPSIS).font(ico(14.0)), |ui| self.host_menu(ui, i)).inner.is_some()
            }).inner;
            ui.data_mut(|d| d.insert_temp(menu_id, more));
            if icon_btn(ui, Kind::Danger, ic::TRASH_2, "Delete").clicked() { self.confirm_del = Some(Del::Host(i)); }
            if icon_btn(ui, Kind::Ghost, ic::COPY, "Duplicate").clicked() { self.duplicate(i); }
            if icon_btn(ui, Kind::Ghost, ic::PEN_LINE, "Configure").clicked() { self.open_host_edit(Some(i)); }
            if icon_btn(ui, Kind::Primary, "play", "Connect").clicked() { self.connect(i); }
        });
        resp.context_menu(|ui| self.host_menu(ui, i));
        // a click adds or removes this device; Shift-click selects a range
        if resp.clicked() {
            let at = |x: usize| self.shown_order.iter().position(|&y| y == x);
            match (ui.input(|n| n.modifiers.shift), at(i), self.selected.and_then(at)) {
                (true, Some(p), Some(a)) => self.multi = self.shown_order[a.min(p)..=a.max(p)].iter().copied().collect(),
                _ => { if !self.multi.remove(&i) { self.multi.insert(i); } self.selected = Some(i); }
            }
        }
        if resp.double_clicked() { self.connect(i); }
        r
    }

    // drag across the list to select every device the rectangle touches; a click on empty space clears the selection
    fn rubber_band(&mut self, ui: &mut Ui, area: Rect, rects: &[(usize, Rect)]) {
        let (pressed, down, released, pos, origin) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(),
            i.pointer.interact_pos(), i.pointer.press_origin()));
        if pressed {
            // (a tap can start and end within one frame: then there is no press origin any more)
            // only presses on the list itself, not on a menu, dialog or the selection bar above it
            self.band_origin = origin.or(pos).filter(|o| area.contains(*o) && ui.ctx().layer_id_at(*o) == Some(ui.layer_id()));
            self.band_active = false;
            self.band_empty = self.band_origin.is_some_and(|o| !rects.iter().any(|(_, r)| r.contains(o)));
        }
        let Some(o) = self.band_origin else { return };
        if released || !down {
            if released && !self.band_active && self.band_empty { self.multi.clear(); self.selected = None; }
            self.band_origin = None;
            self.band_active = false;
            return;
        }
        let Some(p) = pos else { return };
        if !self.band_active && (p - o).length() < 6.0 { return; }
        self.band_active = true;
        let band = Rect::from_two_pos(o, p);
        self.multi = rects.iter().filter(|(_, r)| r.intersects(band)).map(|(i, _)| *i).collect();
        self.selected = self.multi.first().copied();
        ui.painter().with_clip_rect(area).rect(band, 6.0, Color32::from_rgba_unmultiplied(220, 38, 38, 26), Stroke::new(1.0_f32, pal().red), StrokeKind::Inside);
        ui.ctx().request_repaint();
    }

    fn devices_view(&mut self, ui: &mut Ui) {
        page(ui, 1152.0, |ui| {
            let c = pal();
            let fav_only = self.section == Section::Favorites;
            let q = self.search.trim().to_lowercase();
            let mut shown: Vec<usize> = (0..self.hosts.len()).filter(|&i| {
                let h = &self.hosts[i];
                let user = self.cred_by(h.cred).map(|c| c.user.to_lowercase()).unwrap_or_default();
                (!fav_only || h.fav) && (q.is_empty() || h.name.to_lowercase().contains(&q) || h.friendly.to_lowercase().contains(&q) || user.contains(&q))
            }).collect();
            match self.sort_by {
                SortBy::Name => shown.sort_by_key(|&i| { let h = &self.hosts[i]; if h.friendly.is_empty() { h.name.to_lowercase() } else { h.friendly.to_lowercase() } }),
                SortBy::Time => shown.sort_by_key(|&i| self.hosts[i].last_connected),
                SortBy::Manual => {}
            }
            if self.sort_desc && self.sort_by != SortBy::Manual { shown.reverse(); }
            self.shown_order = shown.clone();

            // search, sort and Add keep their full size; what gives way is the hint in the subtitle, then the single row
            let mut add = false;
            let tools_w = 192.0 + 165.0 + 30.0 + wide(ui, "Add Device", semi(12.0)) + 48.0 + 24.0;
            let mut tools = |ui: &mut Ui, app: &mut App| {
                ui.allocate_ui_with_layout(vec2(tools_w, 30.0), Layout::left_to_right(Align::Center), |ui| {
                    let (r, box_) = ui.allocate_exact_size(vec2(192.0, 30.0), Sense::click());
                    let focus = ui.memory(|m| m.has_focus(Id::new("search_box")));
                    ui.painter().rect(r, 8.0, c.input, Stroke::new(1.0_f32, if focus { c.red } else { c.input_edge }), StrokeKind::Inside);
                    ui.painter().text(pos2(r.left() + 19.0, r.center().y), Align2::CENTER_CENTER, ic::SEARCH, ico(14.0), c.subtle);
                    let inner = Rect::from_min_max(pos2(r.left() + 32.0, r.top() + 1.0), pos2(r.right() - 12.0, r.bottom() - 1.0));
                    ui.new_child(egui::UiBuilder::new().max_rect(inner)).add_sized(inner.size(), egui::TextEdit::singleline(&mut app.search).id(Id::new("search_box"))
                        .frame(false).margin(Margin::ZERO).vertical_align(Align::Center).hint_text(RichText::new("Search devices...").color(c.subtle)).font(reg(12.0)));
                    // after the text field, which drops the focus when the click was next to it
                    if box_.on_hover_cursor(egui::CursorIcon::Text).clicked() { ui.memory_mut(|m| m.request_focus(Id::new("search_box"))); }
                    let mut k = app.sort_by;
                    select_h(ui, "sort", 165.0, 30.0, &format!("Sort: {}", k.label()), |ui| for s in [SortBy::Time, SortBy::Name, SortBy::Manual] { ui.selectable_value(&mut k, s, s.label()); });
                    if k != app.sort_by { app.sort_by = k; app.sort_desc = k == SortBy::Time; app.save_quiet(); }
                    ui.add_enabled_ui(app.sort_by != SortBy::Manual, |ui| {
                        let (i, t) = if app.sort_desc { (ic::ARROW_DOWN_WIDE_NARROW, "Descending") } else { (ic::ARROW_UP_NARROW_WIDE, "Ascending") };
                        if button(ui, Kind::Ghost, i, "", 0.0, 30.0).on_hover_text(t).clicked() { app.sort_desc = !app.sort_desc; app.save_quiet(); }
                    });
                    if button(ui, Kind::Primary, ic::PLUS, "Add Device", 0.0, 30.0).clicked() { add = true; }
                });
            };
            let t = if fav_only { "Favorite Devices" } else { "Saved Devices" };
            let count = format!("{} connection{}", shown.len(), if shown.len() == 1 { "" } else { "s" });
            let full = format!("{} · Click cards to select, double-click to connect", count);
            let left = ui.available_width() - tools_w - 24.0;
            if left < wide(ui, t, semi(20.0)) {
                title(ui, t, &full, |_| {});
                tools(ui, self);
                ui.add_space(12.0);
            } else {
                let sub = if left >= wide(ui, &full, reg(12.0)) { &full } else { &count };
                title(ui, t, sub, |ui| tools(ui, self));
            }
            if add { self.open_host_edit(None); }

            // Cmd+A selects all, Delete deletes, Escape clears, Enter connects; not while typing or in a dialog
            if self.top() == Top::None && ui.ctx().memory(|m| m.focused().is_none()) {
                let (all, del, clear, enter) = ui.input_mut(|i| (i.consume_key(Modifiers::COMMAND, Key::A),
                    i.consume_key(Modifiers::NONE, Key::Delete) | i.consume_key(Modifiers::NONE, Key::Backspace),
                    i.consume_key(Modifiers::NONE, Key::Escape), i.consume_key(Modifiers::NONE, Key::Enter)));
                if all { self.multi = shown.iter().copied().collect(); self.selected = shown.first().copied(); }
                if clear { self.multi.clear(); }
                if del && !self.multi.is_empty() { self.confirm_batch = Some(self.multi.iter().copied().collect()); }
                if enter { self.start(self.multi.iter().copied().collect()); }
            }
            if shown.is_empty() {
                let mut add = false;
                card(ui, 40, |ui| ui.vertical_centered(|ui| {
                    ui.label(RichText::new(ic::SERVER).font(ico(38.0)).color(c.off));
                    let (a, b) = if fav_only && q.is_empty() { ("No favorites yet", "Click the star on a device to add it here.") }
                        else if self.hosts.is_empty() { ("No devices yet", "Add a PC to connect to it.") } else { ("No devices found", "Try another search.") };
                    ui.label(RichText::new(a).font(semi(14.0)));
                    ui.label(RichText::new(b).size(12.0).color(c.muted));
                    if self.hosts.is_empty() { ui.add_space(6.0); add = btn(ui, Kind::Primary, ic::PLUS, "Add Device").clicked(); }
                }));
                if add { self.open_host_edit(None); }
                return;
            }
            let mut rects = vec![];
            let area = egui::ScrollArea::vertical().auto_shrink([false, false]).drag_to_scroll(false).show(ui, |ui| {
                let n = match ui.available_width() { w if w >= 1000.0 => 3, w if w >= 520.0 => 2, _ => 1 };
                ui.spacing_mut().item_spacing = vec2(16.0, 16.0);
                for r in shown.chunks(n) {
                    ui.columns(n, |cs| for (k, &i) in r.iter().enumerate() { if i < self.hosts.len() { rects.push((i, self.device_card(&mut cs[k], i))); } });
                }
                ui.add_space(if self.multi.len() > 1 { 64.0 } else { 8.0 }); // room for the selection bar
            }).inner_rect;
            self.rubber_band(ui, area, &rects);
        });
    }
    // floating bar when several devices are selected
    fn batch_bar(&mut self, ctx: &egui::Context) {
        if self.multi.len() < 2 || !matches!(self.section, Section::Devices | Section::Favorites) { return; }
        let c = pal();
        egui::Area::new(Id::new("batch")).anchor(Align2::CENTER_BOTTOM, vec2(110.0, -22.0)).order(egui::Order::Middle).show(ctx, |ui| {
            egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0_f32, c.red)).corner_radius(16).inner_margin(Margin::symmetric(14, 9))
                .shadow(egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(90) }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} selected", self.multi.len())).font(semi(12.0)).color(c.red_text));
                    let v: Vec<usize> = self.multi.iter().copied().collect();
                    if btn(ui, Kind::Primary, "play", "Connect Selected").clicked() { self.start(v.clone()); }
                    if btn(ui, Kind::Danger, ic::TRASH_2, "Delete Selected").clicked() { self.confirm_batch = Some(v); }
                    if btn(ui, Kind::Ghost, "", "Clear").clicked() { self.multi.clear(); }
                });
            });
        });
    }

    // ----- Credentials -----
    fn credentials_view(&mut self, ui: &mut Ui) {
        let c = pal();
        let (mut edit, mut del, mut add) = (None, None, false);
        egui::ScrollArea::vertical().show(ui, |ui| page(ui, 896.0, |ui| {
            title(ui, "Saved Credentials", "Passwords are stored in the macOS Keychain", |ui| add = btn(ui, Kind::Primary, ic::PLUS, "Add Credential").clicked());
            card(ui, 0, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let full = ui.available_width();
                let col = |k: usize| full * [0.0, 0.25, 0.53, 0.69][k] + 16.0;
                let (hr, _) = ui.allocate_exact_size(vec2(full, 40.0), Sense::hover());
                for (k, t) in ["Friendly Name", "User Account", "Password", "Modified"].iter().enumerate() {
                    put(ui.painter(), pos2(hr.left() + col(k), hr.center().y), Align2::LEFT_CENTER, t, semi(12.0), c.text, 150.0);
                }
                ui.painter().text(pos2(hr.right() - 16.0, hr.center().y), Align2::RIGHT_CENTER, "Actions", semi(12.0), c.text);
                if self.creds.is_empty() {
                    line(ui);
                    let (r, _) = ui.allocate_exact_size(vec2(full, 60.0), Sense::hover());
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "No saved credentials yet", reg(12.5), c.muted);
                }
                for x in &self.creds {
                    line(ui);
                    let (r, _) = ui.allocate_exact_size(vec2(full, 46.0), Sense::hover());
                    let cell = |k: usize, s: &str, f: FontId, cl: Color32| {
                        let end = if k < 3 { col(k + 1) } else { full - 84.0 };
                        put(ui.painter(), pos2(r.left() + col(k), r.center().y), Align2::LEFT_CENTER, s, f, cl, end - col(k) - 10.0);
                    };
                    cell(0, &x.name, semi(12.5), c.text);
                    cell(1, &x.user, mono(12.0), c.muted);
                    cell(2, if x.pass.is_empty() { "Not saved" } else { "••••••••" }, reg(12.0), c.subtle);
                    cell(3, &fmt_ts(x.modified), reg(12.0), c.subtle);
                    ui.scope_builder(egui::UiBuilder::new().id_salt(x.id).max_rect(Rect::from_min_max(pos2(r.right() - 84.0, r.top()), pos2(r.right() - 16.0, r.bottom()))).layout(rtl()), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if icon_btn(ui, Kind::Danger, ic::TRASH_2, "Delete").clicked() { del = Some(x.id); }
                        if icon_btn(ui, Kind::Ghost, ic::PEN_LINE, "Edit").clicked() { edit = Some(x.id); }
                    });
                }
            });
        }));
        if add { self.open_cred_edit(None); }
        if edit.is_some() { self.open_cred_edit(edit); }
        if let Some(id) = del { self.confirm_del = Some(Del::Cred(id)); }
    }

    // ----- Gateways -----
    fn gateways_view(&mut self, ui: &mut Ui) {
        let c = pal();
        let (mut edit, mut del, mut add) = (None, None, false);
        egui::ScrollArea::vertical().show(ui, |ui| page(ui, 896.0, |ui| {
            title(ui, "RD Gateways", "Gateway servers and logon methods your devices can share", |ui| add = btn(ui, Kind::Primary, ic::PLUS, "Add Gateway").clicked());
            if self.gws.is_empty() {
                card(ui, 32, |ui| ui.vertical_centered(|ui| { ui.label(RichText::new("No gateways yet").color(c.muted)); }));
            }
            let n = if ui.available_width() >= 520.0 { 2 } else { 1 };
            ui.spacing_mut().item_spacing = vec2(16.0, 16.0);
            for r in self.gws.chunks(n) {
                ui.columns(n, |cs| for (k, g) in r.iter().enumerate() {
                    let ui = &mut cs[k];
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 106.0), Sense::hover());
                    let p = ui.painter().clone();
                    p.rect(r, 12.0, c.surface, Stroke::new(1.0_f32, c.edge), StrokeKind::Inside);
                    let b = Rect::from_min_size(r.min + vec2(16.0, 16.0), vec2(36.0, 36.0));
                    p.rect_filled(b, 8.0, c.tint);
                    p.text(b.center(), Align2::CENTER_CENTER, ic::GLOBE, ico(17.0), c.red);
                    let w = r.right() - b.right() - 98.0;
                    put(&p, pos2(b.right() + 12.0, b.top() + 9.0), Align2::LEFT_CENTER, &g.name, semi(13.5), c.text, w);
                    put(&p, pos2(b.right() + 12.0, b.top() + 27.0), Align2::LEFT_CENTER, &g.host, mono(12.0), c.muted, w);
                    p.hline(r.left() + 16.0..=r.right() - 16.0, r.top() + 65.0, Stroke::new(1.0_f32, c.edge));
                    let y = r.top() + 84.0;
                    let used = put(&p, pos2(r.right() - 16.0, y), Align2::RIGHT_CENTER, &format!("{}   ·   {}", if g.bypass { "Bypass local" } else { "Always use" }, fmt_ts(g.modified)), reg(11.0), c.subtle, r.width() * 0.6).x;
                    put(&p, pos2(r.left() + 16.0, y), Align2::LEFT_CENTER, LOGON[g.logon.min(3)], reg(12.0), c.muted, r.width() - used - 44.0);
                    ui.scope_builder(egui::UiBuilder::new().id_salt(g.id).max_rect(Rect::from_min_size(pos2(r.right() - 86.0, r.top() + 14.0), vec2(70.0, 28.0))).layout(rtl()), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if icon_btn(ui, Kind::Danger, ic::TRASH_2, "Delete").clicked() { del = Some(g.id); }
                        if icon_btn(ui, Kind::Ghost, ic::PEN_LINE, "Edit").clicked() { edit = Some(g.id); }
                    });
                });
            }
        }));
        if add { self.open_gw_edit(None); }
        if edit.is_some() { self.open_gw_edit(edit); }
        if let Some(id) = del { self.confirm_del = Some(Del::Gw(id)); }
    }

    // ----- device editor: a drawer on the right -----
    fn host_drawer(&mut self, ctx: &egui::Context, enter: bool, esc: bool) {
        let Some(mut e) = self.edit_host.take() else { return };
        let c = pal();
        let (mut save, mut cancel, mut connect) = (enter, esc, false);
        let screen = ctx.screen_rect();
        let id = Id::new("drawer");
        egui::Modal::new(id).area(egui::Modal::default_area(id).anchor(Align2::RIGHT_TOP, vec2(0.0, 0.0))).backdrop_color(Color32::from_black_alpha(140))
            .frame(egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0_f32, c.edge))).show(ctx, |ui| {
            ui.set_width(448.0);
            ui.set_height(screen.height());
            ui.spacing_mut().item_spacing.y = 0.0;
            let pad = |ui: &mut Ui, h: f32, f: &mut dyn FnMut(&mut Ui)| {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 0)).show(ui, |ui| row(ui, h, |ui| f(ui)));
            };
            pad(ui, 62.0, &mut |ui| {
                ui.label(RichText::new(if e.idx.is_some() { "Edit Device" } else { "Add Device" }).font(semi(16.0)));
                ui.with_layout(rtl(), |ui| if button(ui, Kind::Ghost, ic::X, "", 0.0, 30.0).clicked() { cancel = true; });
            });
            line(ui);
            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(screen.height() - 62.0 - 65.0 - 2.0).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin::same(20)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                    labeled(ui, "Friendly Name", &mut e.h.friendly, "e.g. Production Web 01", false);
                    labeled(ui, "Computer / Server *", &mut e.h.name, "hostname, IP, or host:port", false);
                    card(ui, 14, |ui| {
                        head(ui, "Credentials");
                        let t = if e.new_cred { "New user name and password".into() } else { self.cred_by(e.h.cred).map_or("Ask when required".to_string(), |c| format!("Saved: {} ({})", c.name, c.user)) };
                        let w = ui.available_width();
                        select(ui, "d_cred", w, &t, |ui| {
                            if ui.selectable_label(!e.new_cred && e.h.cred.is_none(), "Ask when required").clicked() { e.new_cred = false; e.h.cred = None; }
                            for x in &self.creds {
                                if ui.selectable_label(!e.new_cred && e.h.cred == Some(x.id), format!("Saved: {} ({})", x.name, x.user)).clicked() { e.new_cred = false; e.h.cred = Some(x.id); }
                            }
                            if ui.selectable_label(e.new_cred, "+ Add credential...").clicked() { e.new_cred = true; }
                        });
                        if e.new_cred {
                            field(ui, &mut e.user, "User name (e.g. DOMAIN\\user)", false);
                            field(ui, &mut e.pass, "Password (leave empty to be asked)", true);
                            note(ui, "It is added to Credentials when you save.");
                        }
                    });
                    card(ui, 14, |ui| {
                        head(ui, "RD Gateway");
                        let t = if e.new_gw { "New gateway".into() } else { self.gw_by(e.h.gw).map_or("No gateway".to_string(), |g| format!("Saved: {} ({})", g.name, g.host)) };
                        let w = ui.available_width();
                        select(ui, "d_gw", w, &t, |ui| {
                            if ui.selectable_label(!e.new_gw && e.h.gw.is_none(), "No gateway").clicked() { e.new_gw = false; e.h.gw = None; }
                            for x in &self.gws {
                                if ui.selectable_label(!e.new_gw && e.h.gw == Some(x.id), format!("Saved: {} ({})", x.name, x.host)).clicked() { e.new_gw = false; e.h.gw = Some(x.id); }
                            }
                            if ui.selectable_label(e.new_gw, "+ Add gateway...").clicked() { e.new_gw = true; }
                        });
                        if e.new_gw {
                            gateway_fields(ui, "d_", &mut e.gw, &self.creds);
                            note(ui, "It is added to Gateways when you save.");
                        }
                    });
                    card(ui, 14, |ui| {
                        row(ui, 18.0, |ui| { head(ui, "Device Settings"); ui.with_layout(rtl(), |ui| note(ui, "For this device only")); });
                        session_panel(ui, "dev", &mut e.h, &mut e.tab, true);
                    });
                });
            });
            line(ui);
            pad(ui, 64.0, &mut |ui| {
                if btn(ui, Kind::Ghost, "play", "Save & Connect").clicked() { save = true; connect = true; }
                ui.with_layout(rtl(), |ui| {
                    if btn(ui, Kind::Primary, "", "Save").clicked() { save = true; }
                    if btn(ui, Kind::Ghost, "", "Cancel").clicked() { cancel = true; }
                });
            });
        });
        if save {
            match self.commit_edit(&mut e) {
                Ok(i) => if connect { self.connect(i); },
                Err(m) => { self.tell("Not saved", m, ""); self.edit_host = Some(e); }
            }
        } else if !cancel { self.edit_host = Some(e); }
    }

    // ----- dialogs -----
    fn dialogs(&mut self, ctx: &egui::Context) {
        let c = pal();
        let top = self.top();
        let popup = ctx.memory(|m| m.any_popup_open()); // with a drop-down open, Escape and Enter belong to it
        let (enter, esc) = if popup || top == Top::None { (false, false) } else {
            ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Enter), i.consume_key(Modifiers::NONE, Key::Escape)))
        };
        let key = |t: Top| (enter && top == t, esc && top == t);

        let (n, x) = key(Top::Host);
        self.host_drawer(ctx, n, x);

        if let Some(mut e) = self.edit_cred.take() {
            let (mut save, mut cancel) = key(Top::Cred);
            modal(ctx, "cred", 360.0, |ui| {
                ui.label(RichText::new(if e.id.is_some() { "Edit Credential" } else { "Add Credential" }).font(semi(15.0)));
                labeled(ui, "Friendly Name", &mut e.c.name, "e.g. Work admin", false);
                labeled(ui, "User name", &mut e.c.user, "DOMAIN\\admin", false);
                labeled(ui, "Password", &mut e.c.pass, "Leave empty to be asked when connecting", true);
                note(ui, "Stored in the macOS Keychain.");
                buttons(ui, |ui| { save |= btn(ui, Kind::Primary, "", "Save").clicked(); cancel |= btn(ui, Kind::Ghost, "", "Cancel").clicked(); });
            });
            if save && (e.c.name.trim().is_empty() || e.c.user.trim().is_empty()) {
                self.tell("Not saved", "Enter a name and a user name for the credential.", "");
                self.edit_cred = Some(e);
            } else if save { self.commit_cred(e.id, e.c); } else if !cancel { self.edit_cred = Some(e); }
        }
        if let Some(mut e) = self.edit_gw.take() {
            let (mut save, mut cancel) = key(Top::Gw);
            modal(ctx, "gw", 380.0, |ui| {
                ui.label(RichText::new(if e.id.is_some() { "Edit Gateway" } else { "Add Gateway" }).font(semi(15.0)));
                labeled(ui, "Friendly Name", &mut e.g.name, "e.g. Primary gateway", false);
                gateway_fields(ui, "g_", &mut e.g, &self.creds);
                buttons(ui, |ui| { save |= btn(ui, Kind::Primary, "", "Save").clicked(); cancel |= btn(ui, Kind::Ghost, "", "Cancel").clicked(); });
            });
            if save {
                match check_gw(&e.g) { Ok(()) => self.commit_gw(e.id, e.g), Err(m) => { self.tell("Not saved", m, ""); self.edit_gw = Some(e); } }
            } else if !cancel { self.edit_gw = Some(e); }
        }

        // live sessions, and the progress of new connections
        let show = self.show_sessions;
        if show || self.connecting() {
            let (_, mut hide) = key(Top::Sessions);
            let (mut kill, mut kill_all) = (None, false);
            modal(ctx, "live", 420.0, |ui| {
                if !show {
                    let v: Vec<&Session> = self.sessions.iter().filter(|s| s.in_overlay()).collect();
                    let done = v.iter().all(|s| s.shown_at.is_some());
                    row(ui, 48.0, |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                        ui.painter().rect_filled(r, 12.0, c.tint);
                        if done { ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::CIRCLE_CHECK, ico(24.0), GREEN); }
                        else { egui::Spinner::new().color(c.red).paint_at(ui, Rect::from_center_size(r.center(), vec2(24.0, 24.0))); }
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.add_space(4.0);
                            let t = if v.len() == 1 { v[0].title.clone() } else { format!("{} Remote Sessions", v.len()) };
                            ui.add(egui::Label::new(RichText::new(t).font(semi(16.0))).truncate());
                            ui.label(RichText::new(if done { "Session active" } else { "Connecting and signing in..." }).size(12.0).color(c.muted));
                        });
                    });
                    buttons(ui, |ui| {
                        kill_all = !done && btn(ui, Kind::Danger, "", "Cancel").clicked();
                        hide |= btn(ui, Kind::Ghost, "", "Hide").clicked();
                    });
                    return;
                }
                ui.label(RichText::new("Live Sessions").font(semi(15.0)));
                if self.sessions.is_empty() { ui.label(RichText::new("No live sessions.").color(c.muted)); }
                for (k, s) in self.sessions.iter().enumerate() {
                    row(ui, 40.0, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.set_max_width(270.0);
                            ui.add(egui::Label::new(RichText::new(&s.title).font(semi(13.0))).truncate());
                            ui.add(egui::Label::new(RichText::new(format!("{} · {}", if s.user.is_empty() { "-" } else { &s.user }, fmt_duration(s.started.elapsed()))).size(11.5).color(c.muted)).truncate());
                        });
                        ui.with_layout(rtl(), |ui| ui.add_enabled_ui(!s.killed, |ui| if btn(ui, Kind::Danger, "", "Disconnect").clicked() { kill = Some(k); }));
                    });
                }
                buttons(ui, |ui| {
                    hide |= btn(ui, Kind::Primary, "", "Close").clicked();
                    if self.sessions.len() > 1 { kill_all = btn(ui, Kind::Danger, "", "Disconnect all").clicked(); }
                });
            });
            for k in 0..self.sessions.len() {
                let mine = show || self.sessions[k].in_overlay();
                if kill == Some(k) || (kill_all && mine) { self.disconnect(k); }
                if hide && mine { self.sessions[k].hidden = true; }
            }
            if hide { self.show_sessions = false; }
        }

        // delete one entry, or several devices
        let ask = match (&self.confirm_del, &self.confirm_batch) {
            (Some(Del::Host(i)), _) => Some((format!("Delete the device \"{}\"?", self.hosts.get(*i).map(|h| if h.friendly.is_empty() { h.name.clone() } else { h.friendly.clone() }).unwrap_or_default()), "Credentials and gateways are kept.")),
            (Some(Del::Cred(id)), _) => Some((format!("Delete the credential \"{}\"?", self.cred_by(Some(*id)).map(|c| c.name.clone()).unwrap_or_default()), "Devices that use it will ask for a password.")),
            (Some(Del::Gw(id)), _) => Some((format!("Delete the gateway \"{}\"?", self.gw_by(Some(*id)).map(|g| g.name.clone()).unwrap_or_default()), "Devices that use it will connect without a gateway.")),
            (None, Some(v)) => Some((format!("Delete {} device{}?", v.len(), if v.len() == 1 { "" } else { "s" }), "Credentials and gateways are kept.")),
            _ => None,
        };
        if let Some((q, sub)) = ask {
            let (_, mut no) = key(Top::Confirm);
            let mut yes = false;
            modal(ctx, "confirm", 360.0, |ui| {
                ui.label(RichText::new(q).font(semi(15.0)));
                ui.label(RichText::new(sub).color(c.muted));
                buttons(ui, |ui| { yes = btn(ui, Kind::Primary, ic::TRASH_2, "Delete").clicked(); no |= btn(ui, Kind::Ghost, "", "Cancel").clicked(); });
            });
            if yes || no {
                let (d, b) = (self.confirm_del.take(), self.confirm_batch.take());
                if yes { if let Some(d) = d { self.do_delete(d); } else if let Some(b) = b { self.delete_batch(b); } }
            }
        }

        // user name and password for a connection that is missing them
        if let Some(mut p) = self.cred_prompt.take() {
            let (mut go, mut no) = key(Top::Prompt);
            modal(ctx, "prompt", 380.0, |ui| {
                ui.label(RichText::new("Enter your credentials").font(semi(15.0)));
                ui.label(RichText::new(&p.host.name).font(mono(12.0)).color(c.muted));
                labeled(ui, "User name", &mut p.user, "DOMAIN\\username", false);
                labeled(ui, "Password", &mut p.pass, "Password", true);
                if p.need_gw {
                    line(ui);
                    labeled(ui, "Gateway user name", &mut p.gw_user, "DOMAIN\\username", false);
                    labeled(ui, "Gateway password", &mut p.gw_pass, "Password", true);
                }
                if p.idx.is_some() { tick(ui, &mut p.save, "Save the user name and password for this device"); }
                let ok = p.ready();
                go &= ok;
                buttons(ui, |ui| {
                    ui.add_enabled_ui(ok, |ui| go |= btn(ui, Kind::Primary, "play", "Connect").clicked());
                    no |= btn(ui, Kind::Ghost, "", "Cancel").clicked();
                });
            });
            if go { self.submit_prompt(p); } else if !no { self.cred_prompt = Some(p); }
        }

        self.update_dialog(ctx, key(Top::Update).1);

        // errors
        if let Some(p) = self.problems.first().cloned() {
            let (a, b) = key(Top::Problem);
            let (mut close, mut retry) = (a || b, false);
            modal(ctx, "problem", 400.0, |ui| {
                row(ui, 24.0, |ui| {
                    ui.label(RichText::new(ic::CIRCLE_ALERT).font(ico(18.0)).color(c.red));
                    ui.add(egui::Label::new(RichText::new(&p.title).font(semi(15.0))).truncate());
                });
                ui.label(RichText::new(&p.text).size(13.5));
                if !p.hint.is_empty() { ui.label(RichText::new(&p.hint).size(12.5).color(c.muted)); }
                if self.problems.len() > 1 { note(ui, &format!("Message 1 of {}", self.problems.len())); }
                buttons(ui, |ui| {
                    close |= btn(ui, Kind::Primary, "", "Close").clicked();
                    retry = p.retry.is_some() && btn(ui, Kind::Ghost, "", "Try again").clicked();
                    if let Some(l) = &p.log { if btn(ui, Kind::Ghost, ic::FILE_TEXT, "Open log").clicked() { let _ = Command::new("open").arg(l).spawn(); } }
                });
            });
            if close || retry { self.problems.remove(0); }
            if retry { if let Some(i) = self.hosts.iter().position(|h| Some(host_key(h)) == p.retry) { self.connect(i); } }
        }
    }

    fn update_dialog(&mut self, ctx: &egui::Context, esc: bool) {
        if let Some(Update { link, releases }) = self.upd_prompt.clone() {
            let ver = releases[0].ver.clone();
            let (mut go, mut later) = (false, esc && !self.upd_busy);
            let max_h = (ctx.screen_rect().height() - if self.upd_manual { 320.0 } else { 260.0 }).clamp(120.0, 340.0);
            modal(ctx, "update", 520.0, |ui| {
                ui.label(RichText::new(format!("rusty-mstsc {} is available", ver)).font(semi(15.0)));
                let have = if releases.len() > 1 { format!("You have {}. These are the changes in the {} versions since then.", VERSION, releases.len()) } else { format!("You have {}.", VERSION) };
                ui.label(RichText::new(have).color(pal().muted));
                release_list(ui, &releases, max_h);
                if self.upd_busy { row(ui, 32.0, |ui| { ui.add(egui::Spinner::new().color(pal().red)); ui.label("Downloading and installing..."); }); return; }
                if self.upd_manual { ui.label("Install it from the release page, then run this in Terminal:"); ui.monospace(XATTR_CMD); }
                buttons(ui, |ui| {
                    if self.upd_manual {
                        if btn(ui, Kind::Primary, "", "Open release page").clicked() { open_url(&link); }
                        if btn(ui, Kind::Ghost, ic::COPY, "Copy command").clicked() { ui.ctx().copy_text(XATTR_CMD.into()); }
                    } else if btn(ui, Kind::Primary, ic::DOWNLOAD, "Update and restart").clicked() { go = true; }
                    later |= btn(ui, Kind::Ghost, "", "Later").clicked();
                    if !self.upd_manual {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| if btn(ui, Kind::Ghost, ic::EXTERNAL_LINK, "View on GitHub").clicked() { open_url(&link); });
                    }
                });
            });
            if go && !self.sessions.is_empty() { self.tell("Update", "Close all sessions before updating.", ""); }
            else if go {
                self.upd_busy = true;
                let (slot, c) = (self.upd_result.clone(), ctx.clone());
                std::thread::spawn(move || { let r = install_update(&link, &ver); *slot.lock().unwrap() = Some(r); c.request_repaint(); });
            }
            if later { self.upd_prompt = None; }
        }
        let done = self.upd_result.lock().unwrap().take();
        match done {
            Some(Ok(app)) => { let _ = Command::new("open").arg("-n").arg(app).spawn(); std::process::exit(0); }
            Some(Err(e)) => { self.upd_busy = false; self.upd_manual = true; self.tell("Update failed", e, ""); }
            None => {}
        }
    }

    // short confirmations such as "Saved", bottom right
    fn toast(&mut self, ctx: &egui::Context) {
        if self.checking > 0 { self.toast = Some(("Checking the connection...".into(), Instant::now())); }
        else if !self.status.is_empty() { self.toast = Some((std::mem::take(&mut self.status), Instant::now())); }
        let Some((t, at)) = self.toast.clone() else { return };
        let left = Duration::from_millis(if self.checking > 0 { 60_000 } else { 2800 }).saturating_sub(at.elapsed());
        if left.is_zero() || (self.checking == 0 && t.starts_with("Checking")) { self.toast = None; return; }
        ctx.request_repaint_after(left);
        let c = pal();
        egui::Area::new(Id::new("toast")).anchor(Align2::RIGHT_BOTTOM, vec2(-22.0, -22.0)).order(egui::Order::Tooltip).interactable(false).show(ctx, |ui| {
            egui::Frame::new().fill(c.surface).stroke(Stroke::new(1.0_f32, c.tint_edge)).corner_radius(12).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 16.0;
                    ui.label(RichText::new(ic::INFO).font(ico(14.0)).color(c.red));
                    ui.add(egui::Label::new(RichText::new(t).size(12.0)).extend());
                });
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_theme(ctx);
        self.poll_sessions(ctx);
        if self.upd_prompt.is_none() { self.upd_prompt = self.upd.lock().unwrap().take(); }
        if self.logo.is_none() {
            self.logo = Some(ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([256, 256], ICON_RGBA), egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR }));
        }
        // Cmd+N new entry, Cmd+F search, Cmd+, settings
        if self.top() == Top::None {
            let (new, find, prefs) = ctx.input_mut(|i| (i.consume_key(Modifiers::COMMAND, Key::N), i.consume_key(Modifiers::COMMAND, Key::F), i.consume_key(Modifiers::COMMAND, Key::Comma)));
            if new { match self.section { Section::Credentials => self.open_cred_edit(None), Section::Gateways => self.open_gw_edit(None), _ => self.open_host_edit(None) } }
            if find {
                if self.section != Section::Favorites { self.section = Section::Devices; }
                ctx.memory_mut(|m| m.request_focus(Id::new("search_box")));
            }
            if prefs { self.section = Section::Settings; }
        }
        self.top_bar(ctx);
        self.sidebar(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg).inner_margin(Margin { left: 24, right: 24, top: 24, bottom: 0 })).show(ctx, |ui| match self.section {
            Section::Quick => self.quick_view(ui),
            Section::Devices | Section::Favorites => self.devices_view(ui),
            Section::Credentials => self.credentials_view(ui),
            Section::Gateways => self.gateways_view(ui),
            Section::Settings => self.settings_view(ui),
        });
        self.batch_bar(ctx);
        self.dialogs(ctx);
        self.toast(ctx);
    }
}