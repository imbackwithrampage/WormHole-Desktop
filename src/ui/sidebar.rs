//! The tablet style navigation: a sidebar with collapsible groups, an edit mode and the
//! profile pinned at its foot, and the floating pill that stands in for it while it's
//! hidden. Used by themes with `nav_item.sections`.

use egui::{Align2, Color32, Pos2, Rect, Response, Sense, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

use super::widgets::{self, icon_at, named, paint_cover, text_at};
use super::{Action, App, LibTab, Page, row_drag};
use crate::model::Target;
use crate::theme::{self, icon};

const ROW: f32 = 38.0;
const GROUP_ROW: f32 = 34.0;
const PROFILE_ROW: f32 = 52.0;
const MARGIN: f32 = 12.0;
/// The room around the card the sidebar stands in.
pub const INSET: i8 = 8;
/// Narrower than this, the window starts with the sidebar hidden.
const NARROW: f32 = 940.0;
/// How narrow and wide the sidebar can be dragged.
pub const WIDTHS: (f32, f32) = (200.0, 360.0);

/// What the listener made of the sidebar.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// Groups folded away, by key.
    pub closed: Vec<String>,
    /// Items left out, by key.
    pub hidden: Vec<String>,
    /// The library items' order.
    pub order: Vec<String>,
    /// The sidebar's width, once its edge has been dragged.
    pub width: Option<f32>,
}

impl Default for Layout {
    fn default() -> Self {
        Self { closed: Vec::new(), hidden: vec!["podcasts".into(), "uploads".into()], order: Vec::new(), width: None }
    }
}

#[derive(Default)]
pub struct Side {
    pub layout: Layout,
    pub editing: bool,
    /// The window's too narrow to keep the sidebar open, and whether it's been opened
    /// there all the same.
    pub narrow: bool,
    pub narrow_open: bool,
}

impl Side {
    pub fn load(saved: Option<String>) -> Self {
        Self { layout: saved.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default(), ..Self::default() }
    }

    pub fn save(&self) -> String {
        serde_json::to_string(&self.layout).unwrap_or_default()
    }

    /// Told each frame how wide the window is: a narrow one hides the sidebar.
    pub fn fit(&mut self, window: f32) {
        let narrow = window < NARROW;
        if narrow != self.narrow {
            self.narrow = narrow;
            self.narrow_open = false;
        }
    }

    fn open(&self, group: &str) -> bool {
        !self.layout.closed.iter().any(|g| g == group)
    }

    fn shown(&self, key: &str) -> bool {
        !self.layout.hidden.iter().any(|k| k == key)
    }

    fn toggle(list: &mut Vec<String>, key: &str) {
        match list.iter().position(|k| k == key) {
            Some(i) => {
                list.remove(i);
            }
            None => list.push(key.to_owned()),
        }
    }
}

/// The library's items, in their first order.
const LIBRARY: [(&str, char, LibTab); 9] = [
    ("recent", icon::HISTORY, LibTab::Saved),
    ("artists", icon::MIC_VOCAL, LibTab::Artists),
    ("albums", icon::DISC_3, LibTab::Albums),
    ("liked", icon::HEART, LibTab::Songs),
    ("playlists", icon::LIST_MUSIC, LibTab::Playlists),
    ("podcasts", icon::RADIO, LibTab::Podcasts),
    ("downloads", icon::DOWNLOAD, LibTab::Downloads),
    ("uploads", icon::UPLOAD, LibTab::Uploads),
    ("history", icon::HEADPHONES, LibTab::History),];

fn library_label(key: &str, tab: LibTab) -> &'static str {
    match key {
        "recent" => crate::tr!("nav-recently-added"),
        "downloads" => crate::tr!("nav-downloaded"),
        "history" => crate::tr!("nav-history"),
        "liked" => crate::tr!("nav-favourite-songs"),
        _ => tab.label(),
    }
}

/// The library items in the listener's order, any it doesn't name after them.
fn ordered(order: &[String]) -> Vec<usize> {
    let named = order.iter().filter_map(|k| LIBRARY.iter().position(|(key, ..)| key == k));
    let mut out = Vec::with_capacity(LIBRARY.len());
    for i in named.chain(0..LIBRARY.len()) {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// A body that folds away under its heading.
fn fold(ui: &mut Ui, salt: &str, open: bool, add: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique(("side-fold", salt));
    let t = theme::ease_in_out(ui.ctx().animate_bool_with_time(id, open, 0.28 * theme::speed() * theme::motion()));
    if t <= 0.0 {
        return;
    }
    let full_id = id.with("h");
    let full: Option<f32> = ui.ctx().data(|d| d.get_temp(full_id));
    let top = ui.cursor().min;
    let width = ui.available_width();
    let room = Rect::from_min_size(top, vec2(width, 100_000.0));
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::top_down(egui::Align::Min)));
    if t < 1.0 {
        let clip = Rect::from_min_size(top, vec2(width, full.unwrap_or(0.0) * t));
        body.set_clip_rect(clip.intersect(body.clip_rect()));
        body.multiply_opacity(t);
    }
    add(&mut body);
    let h = body.min_rect().height();
    ui.ctx().data_mut(|d| d.insert_temp(full_id, h));
    ui.allocate_space(vec2(width, h * t));
}

/// A group's heading: its name and a chevron that turns as the group folds.
fn heading(app: &mut App, ui: &mut Ui, key: &str, label: &str, dim: bool, plus: bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), GROUP_ROW), Sense::click());
    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let color = if dim { theme::lerp_color(theme::text_faint(), theme::text_dim(), h) } else { theme::text() };
    // Small capitals, spaced a little, over the rows of its group.
    let mut job = egui::text::LayoutJob::default();
    job.append(&label.to_uppercase(), 0.0, egui::TextFormat { font_id: theme::semibold(11.0), color, extra_letter_spacing: 0.7, ..Default::default() });
    let name = ui.painter().layout_job(job);
    ui.painter().galley(pos2(rect.left() + 14.0, rect.center().y - name.size().y / 2.0), name, color);
    let open = app.side.open(key);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("turn"), open, 0.28 * theme::speed() * theme::motion());
    widgets::icon_turned(ui, pos2(rect.right() - 18.0, rect.center().y), icon::CHEVRON_DOWN, 15.0, theme::text_dim(), -90.0 * (1.0 - theme::ease_in_out(t)));
    widgets::focus_ring(ui, &resp, rect, 10.0);
    let mut new = false;
    if plus {
        let at = Rect::from_center_size(pos2(rect.right() - 46.0, rect.center().y), Vec2::splat(24.0));
        let name = crate::tr!("ui-new-playlist");
        let add = named(ui.interact(at, ui.scope_id().with(("side-plus", key)), Sense::click()), name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let c = if add.hovered() { theme::text() } else { theme::text_dim() };
        let stroke = egui::Stroke::new(1.6, c);
        ui.painter().line_segment([at.center() - vec2(6.0, 0.0), at.center() + vec2(6.0, 0.0)], stroke);
        ui.painter().line_segment([at.center() - vec2(0.0, 6.0), at.center() + vec2(0.0, 6.0)], stroke);
        if add.clicked() {
            app.actions.push(Action::NewPlaylist(Vec::new()));
            new = true;
        }
    }
    // Pointing at Library shows Edit; while editing, Reset and Done.
    if key == "library" && (resp.hovered() || app.side.editing || resp.contains_pointer()) {
        let label = if app.side.editing { crate::tr!("nav-done") } else { crate::tr!("nav-edit") };
        let g = ui.painter().layout_no_wrap(label.to_owned(), theme::semibold(13.0), theme::ink(app.accent_color()));
        let at = Rect::from_center_size(pos2(rect.right() - 54.0 - g.size().x / 2.0, rect.center().y), g.size() + vec2(14.0, 8.0));
        let edit = named(ui.interact(at, ui.scope_id().with("lib-edit"), Sense::click()), label).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(at, at.height() / 2.0, theme::glass(if edit.hovered() { 0.1 } else { 0.0 }));
        ui.painter().galley(at.center() - g.size() / 2.0, g, theme::ink(app.accent_color()));
        if edit.clicked() {
            app.side.editing = !app.side.editing;
            new = true;
        }
        if app.side.editing {
            let reset = crate::tr!("nav-reset");
            let g = ui.painter().layout_no_wrap(reset.to_owned(), theme::semibold(13.0), theme::text_dim());
            let at = Rect::from_center_size(pos2(at.left() - 8.0 - g.size().x / 2.0 - 7.0, rect.center().y), g.size() + vec2(14.0, 8.0));
            let r = named(ui.interact(at, ui.scope_id().with("lib-reset"), Sense::click()), reset).on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().rect_filled(at, at.height() / 2.0, theme::glass(if r.hovered() { 0.1 } else { 0.0 }));
            ui.painter().galley(at.center() - g.size() / 2.0, g, theme::text_dim());
            if r.clicked() {
                app.side.layout = Layout { width: app.side.layout.width, ..Layout::default() };
                new = true;
            }
        }
    }
    if resp.clicked() && !new {
        Side::toggle(&mut app.side.layout.closed, key);
    }
}

struct Item<'a> {
    glyph: char,
    label: &'a str,
    selected: bool,
    indent: f32,
}

/// A row's highlight, icon and label, in `rect`.
fn paint_item(ui: &Ui, rect: Rect, resp: &Response, item: &Item, accent: Color32, left: f32, end: f32) {
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let s = theme::anim_bool(ui.ctx(), resp.id.with("s"), item.selected, 0.25).clamp(0.0, 1.0);
    let down = theme::anim_bool(ui.ctx(), resp.id.with("down"), resp.is_pointer_button_down_on(), 0.1).clamp(0.0, 1.0);
    let fill = Rect::from_center_size(rect.center(), (rect.size() - vec2(0.0, 2.0)) * (1.0 - 0.02 * down));
    ui.painter().rect_filled(fill, fill.height() / 2.0, theme::glass(0.08 * h + 0.11 * s));
    if s > 0.0 {
        ui.painter().rect_stroke(fill, fill.height() / 2.0, egui::Stroke::new(1.0, theme::glass(0.12 * s)), egui::StrokeKind::Inside);
    }
    let x = rect.left() + left + item.indent;
    icon_at(ui, pos2(x + 20.0, rect.center().y), item.glyph, 18.0, accent);
    text_at(ui, pos2(x + 42.0, rect.center().y - 9.5), item.label, theme::regular(15.0), theme::text(), (rect.right() - x - 50.0 - end).max(0.0));
}

/// A plain navigation row. True when clicked.
fn nav_row(ui: &mut Ui, item: Item, accent: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let resp = named(resp, item.label).on_hover_cursor(egui::CursorIcon::PointingHand);
    paint_item(ui, rect, &resp, &item, accent, 0.0, 0.0);
    widgets::focus_ring(ui, &resp, rect, rect.height() / 2.0);
    resp.clicked()
}

/// The tick at the head of a row being edited.
fn tick(ui: &Ui, center: Pos2, t: f32, fade: f32, accent: Color32) {
    ui.painter().circle_stroke(center, 9.0, egui::Stroke::new(1.5, theme::with_alpha(theme::text_dim(), (1.0 - t) * fade)));
    if t > 0.01 {
        ui.painter().circle_filled(center, 9.5 * t, theme::with_alpha(accent, fade));
        icon_at(ui, center, icon::CHECK, 12.0 * t, theme::with_alpha(Color32::WHITE, fade));
    }
}

/// A row in edit mode: a tick for whether it shows (unless it must), and a handle to drag
/// it by when it can move. Returns the row's response and its resting place.
fn edit_row(ui: &mut Ui, key: &str, item: Item, on: Option<bool>, movable: bool, slot: f32, accent: Color32) -> (Response, Rect) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let id = ui.scope_id().with(("side-edit", key));
    let resp = ui.interact(rect, id, if movable { Sense::click_and_drag() } else { Sense::click() });
    let resp = named(resp, item.label).on_hover_cursor(if movable { egui::CursorIcon::Grab } else { egui::CursorIcon::PointingHand });
    // Rows glide to their new places as one is dragged past them.
    let at = ui.ctx().animate_value_with_time(egui::Id::unique(("side-slot", key)), slot, 0.22 * theme::speed() * theme::motion());
    let drawn = rect.translate(vec2(0.0, (at - slot) * (ROW + ui.spacing().item_spacing.y)));
    if on == Some(true) || resp.dragged() {
        ui.painter().rect_filled(drawn.shrink2(vec2(0.0, 1.0)), ROW / 2.0, theme::glass(if resp.dragged() { 0.16 } else { 0.07 }));
    }
    if let Some(on) = on {
        let t = theme::anim_bool(ui.ctx(), id.with("on"), on, 0.2).clamp(0.0, 1.0);
        tick(ui, pos2(drawn.left() + 20.0, drawn.center().y), t, 1.0, accent);
    }
    let plain = Item { selected: false, ..item };
    paint_item(ui, drawn, &resp, &plain, accent, 28.0, if movable { 28.0 } else { 0.0 });
    if movable {
        let c = pos2(drawn.right() - 20.0, drawn.center().y);
        for dy in [-4.5, 0.0, 4.5] {
            ui.painter().line_segment([c + vec2(-8.0, dy), c + vec2(8.0, dy)], egui::Stroke::new(1.4, theme::text_faint()));
        }
    }
    (resp, rect)
}

/// The sidebar, drawn in `panel`, which narrows from the right edge as it's hidden.
pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let panel = ui.max_rect();
    let inset = f32::from(INSET);
    let full = super::shell::sidebar_w(app) - inset;
    // Slides out to the left, whole, rather than being squeezed.
    let area = Rect::from_min_max(pos2(panel.right() - full, panel.top()), panel.max);
    // With traffic lights, the logo and the hide button share their row, beside them.
    let lights = super::titlebar::lights_rect(ui.ctx());
    let top = panel.top() + lights.map_or(super::titlebar::top_margin(12, 36.0) as f32 - inset, |_| 0.0);
    let inner = Rect::from_min_max(pos2(area.left() + MARGIN, top), pos2(area.right() - MARGIN, area.bottom() - 6.0));
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    side.set_clip_rect(panel.intersect(ui.clip_rect()));
    let ui = &mut side;
    ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
    let accent = app.accent_color();

    // With no floating toolbar to hold it, the button that hides the sidebar is here.
    let own_button = super::shell::floating_glass(app).is_none();
    let (head, _) = ui.allocate_exact_size(vec2(inner.width(), 32.0), Sense::hover());
    super::titlebar::drag_area(ui, head, "side-head");
    // The app's icon and name at the head, where Music has its own.
    {
        let v = crate::appicon::get(app.app_icon);
        let from = lights.map_or(head.left() + 6.0, |l| (area.left() - inset + l.width() + 40.0).max(head.left() + 6.0));
        let icon = Rect::from_min_size(pos2(from, head.center().y - 11.0), Vec2::splat(22.0));
        egui::Image::from_bytes(format!("bytes://appicon/{}.png", v.id), v.png(64)).corner_radius(egui::CornerRadius::same(6)).paint_at(ui, icon);
        let room = head.right() - if own_button { 40.0 } else { 4.0 } - (icon.right() + 8.0);
        if room >= 36.0 {
            text_at(ui, pos2(icon.right() + 8.0, head.center().y - 10.0), "WormHole", theme::bold(16.0), theme::text(), room);
        }
    }
    if own_button {
        // A round pill of glass, as the toolbar's are.
        let hide = Rect::from_center_size(pos2(head.right() - 17.0, head.center().y), Vec2::splat(34.0));
        let name = crate::tr!("settings-collapse-sidebar");
        let resp = named(ui.interact(hide, ui.scope_id().with("side-hide"), Sense::click()), name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15).clamp(0.0, 1.0);
        let glass = app.look().app.glass.top_bar.filter(|_| crate::shader::glass_ready());
        match glass {
            Some(g) => super::shell::glass_capsule(app.look(), ui, hide, g),
            None => {
                ui.painter().rect_filled(hide, 17.0, theme::glass(0.08));
            }
        }
        ui.painter().circle_filled(hide.center(), 17.0, theme::glass(0.1 * h));
        icon_at(ui, hide.center(), icon::SIDEBAR, 17.0, theme::lerp_color(theme::text_dim(), theme::text(), h));
        widgets::focus_ring(ui, &resp, hide, 17.0);
        if resp.clicked() {
            toggle(app);
        }
    }
    ui.add_space(8.0);
    search_field(app, ui);
    ui.add_space(10.0);

    let now = ui.input(|i| i.time);
    let transferring = super::transfer::sidebar_visible(app, now);
    let syncing = app.logged_in && app.library.is_none() && app.library_requested.elapsed() < std::time::Duration::from_secs(20);
    let update = match app.updater.as_ref().map(|u| u.state()) {
        Some(crate::update::State::Ready { version, .. }) => Some((version, false)),
        Some(crate::update::State::Available { version, .. }) => Some((version, true)),
        _ => None,
    };
    let foot = 10.0 + PROFILE_ROW + if syncing { 26.0 } else { 0.0 } + if transferring { 64.0 } else { 0.0 } + if update.is_some() { 42.0 } else { 0.0 };
    let list_h = (ui.available_height() - foot).max(0.0);

    let mut go = None;
    let out = ui
        .allocate_ui(vec2(inner.width(), list_h), |ui| {
            egui::ScrollArea::vertical().id_salt("side-all").auto_shrink(false).max_height(list_h).show(ui, |ui| {
                ui.set_width(inner.width());
                items(app, ui, accent, &mut go);
            })
        })
        .inner;
    // A line over the foot while there's more under it.
    if out.content_size.y - out.state.clamped_offset().y > out.inner_rect.height() + 1.0 {
        ui.painter().hline(area.x_range(), out.inner_rect.bottom() + 1.0, egui::Stroke::new(1.0, theme::glass(0.12)));
    }
    ui.add_space(8.0);
    if syncing {
        let (r, _) = ui.allocate_exact_size(vec2(inner.width(), 26.0), Sense::hover());
        let t = now as f32 * 6.0;
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::TAU / 8.0;
            let fade = ((a - t).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU).max(0.15);
            let c = pos2(r.left() + 20.0, r.center().y);
            let d = vec2(a.cos(), a.sin());
            ui.painter().line_segment([c + d * 3.5, c + d * 7.0], egui::Stroke::new(1.8, theme::with_alpha(accent, fade)));
        }
        text_at(ui, pos2(r.left() + 38.0, r.center().y - 8.0), crate::tr!("nav-syncing"), theme::regular(12.5), theme::text_dim(), r.width() - 44.0);
        super::pace::smooth(ui.ctx(), 66);
    }
    if transferring {
        super::transfer::sidebar_card(app, ui, false, 1.0, 24.0);
    }
    if let Some((version, available)) = update {
        let title = if available { crate::tr!("window-update-available") } else { crate::tr!("settings-restart-to-update") };
        if nav_row(ui, Item { glyph: icon::SPARKLES, label: title, selected: false, indent: 0.0 }, accent) {
            if available {
                app.notes_dialog = Some(super::notes::NotesDialog { version, ready: true });
            } else {
                app.restart_to_update(ui.ctx());
            }
        }
    }
    profile_row(app, ui);

    if let Some(page) = go {
        app.actions.push(Action::Go(page));
    }
}

/// The pill at the top that starts a search.
fn search_field(app: &mut App, ui: &mut Ui) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let name = crate::tr!("nav-search");
    let resp = named(resp, name).on_hover_cursor(egui::CursorIcon::Text);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15).clamp(0.0, 1.0);
    let on = matches!(app.page, Page::Search(_));
    ui.painter().rect_filled(r, 16.0, theme::glass(0.07 + 0.04 * h));
    let edge = if on { theme::with_alpha(app.accent_color(), 0.9) } else { theme::glass(0.12) };
    ui.painter().rect_stroke(r, 16.0, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    icon_at(ui, pos2(r.left() + 17.0, r.center().y), icon::SEARCH, 14.0, theme::text_dim());
    text_at(ui, pos2(r.left() + 32.0, r.center().y - 9.0), name, theme::regular(14.0), theme::text_dim(), r.width() - 40.0);
    widgets::focus_ring(ui, &resp, r, 16.0);
    if resp.clicked() {
        // Puts the caret in the box above the page.
        app.search_refocus = true;
    }
}

/// Everything that scrolls: the pages, the library and the playlists.
fn items(app: &mut App, ui: &mut Ui, accent: Color32, go: &mut Option<Page>) {
    let editing = app.side.editing;
    if editing {
        ui.add_space(2.0);
        widgets::note(ui, crate::tr!("nav-edit-hint"), theme::regular(12.5), theme::text_faint());
        ui.add_space(8.0);
    }
    let p = app.page.clone();
    let jam = match app.jam.member_count() {
        n if app.jam.active() && n > 0 => crate::tr!("jam-listening-count", count = n),
        _ => crate::tr!("nav-listen-together").to_owned(),
    };
    let pages: [(&str, char, &str, Page, bool, bool); 6] = [
        ("home", icon::HOUSE, crate::tr!("nav-listen-now"), Page::Home, p == Page::Home, false),
        ("new", icon::COMPASS, crate::tr!("nav-browse"), Page::Explore, matches!(p, Page::Explore | Page::Mood(_)), false),
        ("radio", icon::RADIO, crate::tr!("nav-radio"), Page::Radio, p == Page::Radio, true),
        ("stats", icon::LIST_CHECKS, crate::tr!("nav-stats"), Page::Stats, p == Page::Stats, true),
        ("server", icon::LIBRARY, crate::tr!("nav-server"), Page::Server, p == Page::Server, true),
        ("together", icon::USERS, &jam, Page::Jam, p == Page::Jam, true),
    ];
    for (key, glyph, label, page, selected, removable) in pages {
        let item = Item { glyph, label, selected, indent: 0.0 };
        if editing {
            let on = removable.then(|| app.side.shown(key));
            if edit_row(ui, key, item, on, false, 0.0, accent).0.clicked() && removable {
                Side::toggle(&mut app.side.layout.hidden, key);
            }
        } else if app.side.shown(key) && nav_row(ui, item, accent) {
            *go = Some(page);
        }
    }

    ui.add_space(14.0);
    heading(app, ui, "library", crate::tr!("nav-library"), true, false);
    let open = app.side.open("library");
    fold(ui, "library", open, |ui| {
        library_rows(app, ui, accent, go);
    });

    if app.logged_in {
        ui.add_space(10.0);
        heading(app, ui, "lists", crate::tr!("nav-playlists"), true, true);
        let open = app.side.open("lists");
        fold(ui, "lists", open, |ui| playlists(app, ui, accent));
    }
}

/// A library item in either mode, as one row: while editing, its tick and handle fade in
/// and the name moves over to make room; dragged, it lifts off with a shadow and follows
/// the pointer, and settles into its place when let go. Returns the row and its place.
fn library_row(ui: &mut Ui, key: &str, item: Item, shown: bool, editing: bool, slot: f32, accent: Color32) -> (Response, Rect) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let id = ui.scope_id().with(("side-edit", key));
    let resp = ui.interact(rect, id, if editing { Sense::click_and_drag() } else { Sense::click() });
    let resp = named(resp, item.label).on_hover_cursor(if editing { egui::CursorIcon::Grab } else { egui::CursorIcon::PointingHand });
    let ctx = ui.ctx().clone();
    let secs = theme::speed() * theme::motion();
    let e = theme::anim_bool(&ctx, id.with("edit"), editing, 0.25).clamp(0.0, 1.0);
    let dragging = resp.dragged();
    let pitch = ROW + ui.spacing().item_spacing.y;
    // Rows glide to their new places as one is dragged past them; the one held doesn't glide, it follows the pointer.
    let glide = ctx.animate_value_with_time(egui::Id::unique(("side-slot", key)), slot, if dragging { 0.0 } else { 0.22 * secs });
    let follow = if dragging { resp.interact_pointer_pos().map_or(0.0, |p| p.y - rect.center().y) } else { 0.0 };
    let lift = ctx.animate_value_with_time(egui::Id::unique(("side-lift", key)), follow, if dragging { 0.0 } else { 0.18 * secs });
    let up = theme::anim_bool(&ctx, id.with("up"), dragging, 0.15).clamp(0.0, 1.0);
    let drawn = rect.translate(vec2(0.0, (glide - slot) * pitch + lift));
    if up > 0.0 {
        widgets::soft_shadow(ui, drawn, ROW / 2.0, 16.0, 0.35 * up);
    }
    let on = theme::anim_bool(&ctx, id.with("on"), shown, 0.2).clamp(0.0, 1.0);
    let fill = 0.07 * e * on + 0.09 * up;
    if fill > 0.0 {
        ui.painter().rect_filled(drawn.shrink2(vec2(0.0, 1.0)).expand(2.0 * up), ROW / 2.0, theme::glass(fill));
    }
    if e > 0.0 {
        tick(ui, pos2(drawn.left() + 20.0, drawn.center().y), on, e, accent);
    }
    let plain = Item { selected: item.selected && !editing, ..item };
    paint_item(ui, drawn, &resp, &plain, accent, 28.0 * e, 28.0 * e);
    if e > 0.0 {
        let c = pos2(drawn.right() - 20.0, drawn.center().y);
        for dy in [-4.5, 0.0, 4.5] {
            ui.painter().line_segment([c + vec2(-8.0, dy), c + vec2(8.0, dy)], egui::Stroke::new(1.4, theme::with_alpha(theme::text_faint(), e)));
        }
    }
    if !editing {
        widgets::focus_ring(ui, &resp, rect, ROW / 2.0);
    }
    (resp, rect)
}

fn library_rows(app: &mut App, ui: &mut Ui, accent: Color32, go: &mut Option<Page>) {
    let mut order = ordered(&app.side.layout.order);
    let editing = app.side.editing;
    // Where the dragged row is over, to move it there.
    let mut held = None;
    let mut places: Vec<Option<Rect>> = Vec::with_capacity(order.len());
    for (slot, &i) in order.iter().enumerate() {
        let (key, glyph, tab) = LIBRARY[i];
        let label = library_label(key, tab);
        let item = Item { glyph, label, selected: app.page == Page::Library(tab), indent: 0.0 };
        let shown = app.side.shown(key);
        // A row that's hidden folds away when editing ends, and unfolds when it starts.
        let mut row = None;
        fold(ui, &format!("lib-{key}"), editing || shown, |ui| {
            row = Some(library_row(ui, key, item, shown, editing, slot as f32, accent));
        });
        let Some((resp, rect)) = row else {
            places.push(None);
            continue;
        };
        places.push(Some(rect));
        if editing {
            if resp.clicked() {
                Side::toggle(&mut app.side.layout.hidden, key);
            }
            if resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                held = resp.interact_pointer_pos().map(|p| (slot, p.y));
            }
        } else if shown && resp.clicked() {
            *go = Some(Page::Library(tab));
        }
    }
    if let Some((from, y)) = held
        && let Some(to) = places.iter().position(|r| r.is_some_and(|r| r.y_range().contains(y)))
        && to != from
    {
        let moved = order.remove(from);
        order.insert(to, moved);
        app.side.layout.order = order.iter().map(|&i| LIBRARY[i].0.to_owned()).collect();
        ui.ctx().request_repaint();
    }
}
/// The pinned playlists (`pins`), or all the others.
fn playlists(app: &mut App, ui: &mut Ui, accent: Color32) {
    // Last launch's list until the library arrives.
    let Some(all) = app.library.as_ref().map(|l| &l.playlists).or(app.sidebar_cache.as_ref()) else {
        if app.library_requested.elapsed() >= std::time::Duration::from_secs(20) {
            widgets::note(ui, crate::tr!("nav-playlists-failed"), theme::regular(12.5), theme::text_dim());
            if widgets::pill(ui, crate::tr!("ui-try-again"), None, false).clicked() {
                app.request_library();
            }
        }
        return;
    };
    row_drag::scroll_targets(ui, &app.row_drag);
    let mut dropped = None;
    let indent = 0.0;
    for i in super::collections::pinned_first(&app.pinned, all, 0..all.len()) {
        let c = &all[i];
        let id = match &c.target {
            Target::Playlist(id) => Some(id),
            _ => None,
        };
        let pinned = id.is_some_and(|id| app.pinned.contains(id));
        // Liked Music has its own row among the pins.
        if id.is_some_and(|id| id == "LM") {
            continue;
        }
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let takes = id.is_some_and(|id| id.starts_with("PL"));
        let over = if takes { row_drag::target(ui, &mut app.row_drag, rect) } else { None };
        if let (Some(row_drag::Over::Dropped(t)), Some(id)) = (&over, id) {
            dropped = Some((id.clone(), t.clone()));
        }
        let resp = named(resp, &c.title).on_hover_cursor(egui::CursorIcon::PointingHand);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let selected = id.is_some_and(|id| app.page == Page::Playlist(id.clone()));
        let fill = rect.shrink2(vec2(0.0, 1.0));
        ui.painter().rect_filled(fill, fill.height() / 2.0, theme::glass(0.05 * h + if selected { 0.10 } else { 0.0 }));
        if matches!(over, Some(row_drag::Over::Held)) {
            ui.painter().rect_filled(fill, fill.height() / 2.0, theme::with_alpha(accent, 0.18));
        }
        widgets::context_popup(&resp).show(|ui| widgets::card_menu_contents(ui, c, false, Some(pinned), &mut app.actions));
        let x = rect.left() + indent;
        let img = Rect::from_center_size(pos2(x + 22.0, rect.center().y), Vec2::splat(28.0));
        paint_cover(ui, img, &c.thumbs, theme::thumb_radius(), 1.0);
        if let Target::Album(id) | Target::Playlist(id) = &c.target {
            widgets::download_veil(ui, img, theme::thumb_radius(), id);
        }
        text_at(ui, pos2(x + 44.0, rect.center().y - 9.5), &c.title, theme::regular(14.5), theme::text(), (rect.right() - x - 52.0).max(0.0));
        if resp.clicked() {
            app.actions.push(Action::Open(c.target.clone()));
        }
    }
    if let Some((playlist_id, t)) = dropped {
        app.add_to_playlist(playlist_id, &[t], crate::ytm::Duplicates::Ask);
    }
}

fn account_name(app: &App) -> String {
    if app.logged_in { app.account_name.clone().unwrap_or_else(|| crate::tr!("settings-account").to_owned()) } else { crate::tr!("nav-sign-in").to_owned() }
}

/// The account's picture, or its initial, or a person when signed out.
fn avatar(app: &App, ui: &mut Ui, center: Pos2, radius: f32) {
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    if app.logged_in {
        ui.painter().circle_filled(center, radius, theme::lerp_color(app.accent_color(), Color32::BLACK, 0.35));
        if let Some(url) = &app.account_avatar {
            widgets::paint_remote(ui, url, rect, radius, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            let initial = app.account_name.as_deref().and_then(|n| n.chars().next()).unwrap_or('?');
            ui.painter().text(center, Align2::CENTER_CENTER, initial, theme::bold(radius), Color32::WHITE);
        }
    } else {
        ui.painter().circle_filled(center, radius, theme::glass(0.12));
        icon_at(ui, center, icon::USER, radius * 1.05, theme::text_dim());
    }
}

/// What opens from the profile, at the sidebar's foot or the window's top right.
fn profile_menu(app: &mut App, resp: &Response, align: egui::RectAlign) {
    let popup = widgets::menu_popup(resp).align(align).align_alternatives(&[egui::RectAlign::TOP_START, egui::RectAlign::BOTTOM_END]);
    popup.show(|ui| {
        widgets::menu_body(ui, 236.0);
        ui.add_space(6.0);
        if app.logged_in {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                ui.add(egui::Label::new(egui::RichText::new(account_name(app)).font(theme::regular(12.5)).color(theme::text_faint())).truncate());
            });
            ui.add_space(2.0);
            if widgets::menu_action(ui, Some(icon::CIRCLE_USER), crate::tr!("nav-my-account")) {
                app.settings_tab = super::pages::SettingsTab::Account;
                app.actions.push(Action::Go(Page::Settings));
            }
        } else if widgets::menu_action(ui, Some(icon::CIRCLE_USER), crate::tr!("nav-sign-in")) {
            app.start_sign_in(ui.ctx());
        }
        widgets::menu_divider(ui);
        if widgets::menu_action(ui, Some(icon::USERS), crate::tr!("nav-listen-together")) {
            app.actions.push(Action::Go(Page::Jam));
        }
        if widgets::menu_action(ui, Some(icon::HEADPHONES), crate::tr!("nav-history")) {
            app.actions.push(Action::Go(Page::Library(LibTab::History)));
        }
        if widgets::menu_action(ui, Some(icon::DOWNLOAD), crate::tr!("nav-downloaded")) {
            app.actions.push(Action::Go(Page::Library(LibTab::Downloads)));
        }
        widgets::menu_divider(ui);
        if widgets::menu_action(ui, Some(icon::SETTINGS), crate::tr!("settings-title")) {
            app.actions.push(Action::Go(Page::Settings));
        }        ui.add_space(4.0);
    });
}

/// Who's signed in, pinned at the foot.
fn profile_row(app: &mut App, ui: &mut Ui) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), PROFILE_ROW), Sense::click());
    let name = account_name(app);
    let resp = named(resp, &name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    let fill = rect.shrink2(vec2(0.0, 4.0));
    ui.painter().rect_filled(fill, fill.height() / 2.0, theme::glass(0.08 * h));
    widgets::focus_ring(ui, &resp, fill, fill.height() / 2.0);
    let center = pos2(rect.left() + 20.0, rect.center().y);
    avatar(app, ui, center, 16.0);
    text_at(ui, pos2(rect.left() + 44.0, rect.center().y - 10.0), &name, theme::semibold(14.5), theme::text(), rect.width() - 52.0);
    profile_menu(app, &resp, egui::RectAlign::TOP_START);
}

/// At the toolbar's start while the sidebar's hidden: bring it back.
pub(super) fn toggle_button(app: &mut App, ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::hover());
    let name = crate::tr!("nav-expand-sidebar");
    let resp = named(ui.interact(r, ui.scope_id().with("side-show"), Sense::click()), name).on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15).clamp(0.0, 1.0);
    ui.painter().rect_filled(r, 8.0, theme::glass(0.1 * h));
    icon_at(ui, r.center(), icon::SIDEBAR, 18.0, theme::lerp_color(theme::text_dim(), theme::text(), h));
    widgets::focus_ring(ui, &resp, r, 8.0);
    if resp.clicked() {
        toggle(app);
    }
    ui.add_space(4.0);
}
/// Hide or bring back the sidebar: in a narrow window only for as long as it's narrow.
pub(super) fn toggle(app: &mut App) {
    if app.side.narrow {
        app.side.narrow_open = !app.side.narrow_open;
    } else {
        app.sidebar_collapsed = !app.sidebar_collapsed;
    }
}

/// The sidebar's right edge, at `x`: drag it to size the sidebar, double-click to reset.
pub(super) fn resize_handle(app: &mut App, ctx: &egui::Context, x: f32) {
    if app.np_open || super::shell::is_rail(app) {
        return;
    }
    let screen = ctx.content_rect();
    let at = Rect::from_min_max(pos2(x - 4.0, screen.top() + super::titlebar::HEIGHT), pos2(x + 4.0, screen.bottom()));
    egui::Area::new(egui::Id::unique("side-resize")).order(egui::Order::Middle).fixed_pos(at.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(at.size(), Sense::click_and_drag());
        let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || resp.dragged(), 0.15).clamp(0.0, 1.0);
        ui.painter().vline(r.center().x - 1.0, r.y_range(), egui::Stroke::new(2.0, theme::glass(0.25 * h)));
        if resp.double_clicked() {
            app.side.layout.width = None;
        } else if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            app.side.layout.width = Some((p.x - screen.left()).clamp(WIDTHS.0, WIDTHS.1));
        }
    });
}

/// While the sidebar is being edited, the page behind it is dimmed; clicking there is done.
pub(super) fn edit_scrim(app: &mut App, ctx: &egui::Context, from_x: f32) {
    let visible = app.side.editing && !app.np_open && !super::shell::is_rail(app);
    if !visible {
        app.side.editing = false;
    }
    let t = ctx.animate_bool_with_time(egui::Id::unique("side-scrim"), visible, 0.25 * theme::speed() * theme::motion());
    if t <= 0.0 {
        return;
    }
    let screen = ctx.content_rect();
    // Under the title bar's height, so the window buttons stay in reach.
    let rect = Rect::from_min_max(pos2(from_x, screen.top() + super::titlebar::HEIGHT), screen.max);
    egui::Area::new(egui::Id::unique("side-scrim-area")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(rect.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha((140.0 * t) as u8));
        if resp.clicked() {
            app.side.editing = false;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_order_comes_first_and_new_items_follow() {
        let order = ordered(&["albums".into(), "gone".into(), "recent".into(), "albums".into()]);
        assert_eq!(order.len(), LIBRARY.len());
        assert_eq!(LIBRARY[order[0]].0, "albums");
        assert_eq!(LIBRARY[order[1]].0, "recent");
    }

    #[test]
    fn a_damaged_layout_starts_afresh() {
        let side = Side::load(Some("not json".into()));
        assert!(side.shown("albums") && !side.shown("podcasts") && side.open("library"));
        let mut side = Side::load(Some(r#"{"closed":["pins"]}"#.into()));
        assert!(!side.open("pins"));
        Side::toggle(&mut side.layout.closed, "pins");
        assert!(Side::load(Some(side.save())).open("pins"));
    }
}
