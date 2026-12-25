//! "Extra icons": the icon an item shows for a word of its name
//! (`world::outfit_studio::extra_icons`), wherever the Studio draws the
//! icon of an item's kind (`item_glyph`): the wardrobe's cards, the places
//! of the look, the pieces that go with one, the versions of a card. A
//! picture carries it small in its corner (`corner`): the pieces of one
//! outfit often share the picture of the whole outfit. The icon of each name is looked up once and kept (`Names`), so a
//! frame does no work on the names it shows.
//!
//! The icons are set in the Categories tab, under the built-in categories
//! (`pane`): a line for each icon with its words, which opens where it
//! stands to change the words, pick another icon or delete it. Every
//! change stays in the Studio's own file.

use super::*;
use crate::world::outfit_studio::extra_icons::{self as icon_model, Change, Entry, ExtraIcons, Matcher};
use aurora_net::inventory::InvItem;
use std::cell::RefCell;

/// The section's own icon.
pub(super) const ICON: &str = "icons";
/// The names whose icon is kept, at most: past it, the shown ones are
/// looked up again.
const MAX_NAMES: usize = 20_000;
/// The icon of a line whose icon this build does not have.
const UNKNOWN: &str = "tag-filled";
/// The icon a new line starts with.
const START: &str = "studio-dress";
/// A line of the list, and where its words start.
const LINE: f32 = 36.0;
const WORDS_AT: f32 = 168.0;
const PILL_GAP: f32 = 4.0;
/// A cell of the grid of icons, the icon in it, and the rows in sight.
const CELL: f32 = 38.0;
const CELL_ICON: f32 = 22.0;
const GRID_ROWS: f32 = 5.5;
/// The least side of a picture that shows its icon in the corner, and of
/// that icon's badge.
const CORNER_FROM: f32 = 34.0;
const CORNER_LEAST: f32 = 13.0;

/// What the grid shows first: clothes and what is worn with them, those
/// Aurora draws and the ones Tabler has, then the other icons by name.
const FIRST: &[&str] = &[
    "studio-top",
    "shirt",
    "studio-vest",
    "studio-bra",
    "studio-jacket",
    "studio-suit",
    "studio-dress",
    "studio-bodysuit",
    "studio-skirt",
    "studio-shorts",
    "studio-pants",
    "studio-panties",
    "studio-stockings",
    "sock",
    "shoe",
    "studio-boot",
    "studio-heel",
    "studio-glove",
    "studio-hat",
    "sunglasses",
    "eyeglass",
    "studio-bag",
    "backpack",
    "studio-belt",
    "tie",
    "studio-necklace",
    "studio-earring",
    "studio-ring",
    "studio-wings",
    "studio-tail",
    "studio-ears",
    "scissors",
    "studio-lipstick",
    "crown",
    "helmet",
    "masks-theater",
    "device-watch",
    "umbrella-filled",
    "sword",
    "wand",
    "diamond-filled",
    "heart-filled",
    "star-filled",
    "flower",
    "butterfly",
    "feather",
    "cat",
    "paw-filled",
    "hanger",
];

/// The icons of the names shown so far, for the icons as they are set.
#[derive(Default)]
struct Names {
    icons: Option<ExtraIcons>,
    matcher: Matcher,
    /// The icon of each name asked for, and whether a word of the user's
    /// own gave it.
    found: HashMap<String, Option<(&'static str, bool)>>,
}

thread_local! {
    /// Beside the window's state rather than in it: `item_glyph` is asked
    /// for from every part of the window, with the inventory alone.
    static NAMES: RefCell<Names> = RefCell::default();
}

impl Names {
    fn set(&mut self, icons: &ExtraIcons) {
        if self.icons.as_ref() != Some(icons) {
            self.matcher = Matcher::new(icons);
            self.found.clear();
            self.icons = Some(icons.clone());
        }
    }

    fn of(&mut self, name: &str) -> Option<(&'static str, bool)> {
        if let Some(found) = self.found.get(name) {
            return *found;
        }
        if self.found.len() >= MAX_NAMES {
            self.found.clear();
        }
        let found = self
            .matcher
            .find(name)
            .and_then(|found| Some((icons::embedded_name(found.icon)?, found.own)));
        self.found.insert(name.to_owned(), found);
        found
    }
}

/// Takes the icons as the data has them, before a frame shows any item.
pub(super) fn prepare(icons: &ExtraIcons) {
    NAMES.with_borrow_mut(|names| names.set(icons));
}

/// The icon a word of the item's name gives it; none when no word has one.
/// A HUD, an alpha or physics layer and a body part are what their kind
/// says ("Boots HUD" are no boots): only a word of the user's own changes
/// theirs.
pub(super) fn of(it: &InvItem) -> Option<&'static str> {
    of_worn(it, None)
}

/// `of` for an item worn on `point`: on the screen it is a HUD, whatever its
/// name says.
fn of_worn(it: &InvItem, point: Option<u8>) -> Option<&'static str> {
    let (icon, own) = NAMES.with_borrow_mut(|names| names.of(&it.name))?;
    (own || !sure(it, point)).then_some(icon)
}

/// Whether an item's kind alone, or the `point` it is worn on, says what it
/// is.
fn sure(it: &InvItem, point: Option<u8>) -> bool {
    let kind = (it.flags & 0xff) as u8;
    match it.asset_type {
        model::AT_BODYPART => true,
        model::AT_CLOTHING => matches!(kind, wt::ALPHA | wt::PHYSICS),
        _ => cards::hud(it, point),
    }
}

/// The icon of a piece in a small picture of a list, where the inventory's
/// box would say nothing: the one of a word of its name, else the icon of
/// the place of the look that shows it.
pub(super) fn piece(view: &View, id: Uuid) -> &'static str {
    view.inv()
        .items
        .get(&id)
        .and_then(of)
        .or_else(|| view.spot(id).as_ref().map(spot_icon))
        .unwrap_or("Inv_Object")
}

/// What an item shows in its picture's corner: the icon of a word of its
/// name, else of its kind as a layer or a body part, else of the place
/// `spot` names. None where that would say nothing: a HUD and an alpha have
/// their badge (`cards::badges`), the inventory's box and a category's tag
/// fit everything, and one picture of a body fits a mesh body and a head.
fn on_picture(it: &InvItem, point: Option<u8>, spot: impl FnOnce() -> Option<Spot>) -> Option<&'static str> {
    if let Some(icon) = of_worn(it, point) {
        return Some(icon);
    }
    let layer = it.asset_type == model::AT_CLOTHING;
    if cards::hud(it, point) || (layer && (it.flags & 0xff) as u8 == wt::ALPHA) {
        return None;
    }
    if layer || it.asset_type == model::AT_BODYPART {
        return Some(inventory::item_icon(it.asset_type, it.inv_type, it.flags));
    }
    match spot()? {
        Spot::Place(Place::Accessories | Place::Body | Place::Hud | Place::Alpha) | Spot::Own(_) => None,
        Spot::Place(place) => Some(place_icon(place)),
    }
}

/// The icon in the corner of an item's picture (`on_picture`), while "Also
/// on cards with a picture" is on.
pub(super) fn corner_icon(view: &View, id: Uuid) -> Option<&'static str> {
    if !view.data.extra_icons.on_pictures {
        return None;
    }
    let it = view.inv().items.get(&id)?;
    on_picture(it, view.points.get(&id).copied(), || view.spot(id))
}

/// `corner_icon` in the bottom-right corner of the picture `pic`; above the
/// accent of a `worn` card. Whoever shows something else at the picture's
/// foot (a name band, a picked card's check) leaves it out meanwhile.
pub(super) fn corner(ui: &egui::Ui, p: &Palette, view: &View, id: Uuid, pic: Rect, worn: bool) {
    if pic.width() < CORNER_FROM {
        return;
    }
    if let Some(icon) = corner_icon(view, id) {
        paint_corner(ui, p, icon, pic, worn);
    }
}

/// `icon` in the corner of `pic`, on the badges' dark glass.
pub(super) fn paint_corner(ui: &egui::Ui, p: &Palette, icon: &str, pic: Rect, worn: bool) {
    let side = corner_side(pic.width());
    let inset = cards::badge_inset(pic.width());
    let foot = if worn { cards::WORN_BAR } else { 0.0 };
    let at = Rect::from_min_size(
        pos2(pic.right() - inset - side, pic.bottom() - foot - inset - side),
        Vec2::splat(side),
    );
    ui.painter_at(pic)
        .rect_filled(at, widgets::inner_radius(ui.visuals()), p.panel.gamma_multiply(0.88));
    paint_glyph(ui, icon, at.shrink(1.5), p.ink);
}

/// The side of the corner's badge: a card's, less on a small picture.
fn corner_side(picture: f32) -> f32 {
    cards::badge_side(picture).min((picture * 0.3).max(CORNER_LEAST))
}

/// The section's state, kept for the session.
#[derive(Default)]
pub(super) struct Pane {
    /// The section shows instead of a category.
    pub open: bool,
    draft: Option<Draft>,
    /// "Reset" waits for its answer.
    reset: bool,
    /// The lines of the icons they were last made for.
    lines: Option<(ExtraIcons, Arc<[Entry]>)>,
}

/// The icon being made or changed.
struct Draft {
    /// The icon changed; none for a new one.
    id: Option<String>,
    icon: String,
    /// Its words, separated by commas.
    words: String,
    /// The words' field takes the keyboard on its first frame.
    focus: bool,
    search: String,
    /// The icons of the grid for the search they were last found for.
    found: Option<(String, Vec<&'static str>)>,
}

impl Draft {
    fn new() -> Self {
        Self {
            id: None,
            icon: START.to_string(),
            words: String::new(),
            focus: true,
            search: String::new(),
            found: None,
        }
    }

    fn of(entry: &Entry) -> Self {
        Self {
            id: Some(entry.id.clone()),
            icon: entry.icon.clone(),
            words: entry.words.join(", "),
            focus: false,
            search: String::new(),
            found: None,
        }
    }
}

impl Pane {
    /// Shows the section, as it opens each time: nothing being changed.
    pub fn show(&mut self) {
        if !self.open {
            self.open = true;
            self.draft = None;
            self.reset = false;
        }
    }

    pub fn entries(&mut self, icons: &ExtraIcons) -> Arc<[Entry]> {
        match &self.lines {
            Some((of, lines)) if of == icons => Arc::clone(lines),
            _ => {
                let lines: Arc<[Entry]> = icons.entries().into();
                self.lines = Some((icons.clone(), Arc::clone(&lines)));
                lines
            }
        }
    }
}

/// The section on the right of the Categories tab: what the icons are for,
/// the switch, and a line for each icon, the one being changed opened.
pub(super) fn pane(ui: &mut egui::Ui, p: &Palette, st: &mut Pane, icons: &ExtraIcons, changes: &mut Vec<Change>) {
    let entries = st.entries(icons);
    // deleted or reset meanwhile
    let gone = st
        .draft
        .as_ref()
        .and_then(|d| d.id.as_ref())
        .is_some_and(|id| !entries.iter().any(|e| e.id == *id));
    if gone {
        st.draft = None;
    }
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_extra_icons")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            header(ui, p, st, icons);
            if st.reset {
                ui.add_space(4.0);
                confirm_reset(ui, p, st, changes);
            }
            ui.add_space(6.0);
            on_pictures(ui, p, icons, changes);
            ui.add_space(10.0);
            if st.draft.as_ref().is_some_and(|d| d.id.is_none()) {
                editor(ui, p, st, None, changes);
                ui.add_space(6.0);
            }
            for entry in entries.iter() {
                let editing = st.draft.as_ref().is_some_and(|d| d.id.as_ref() == Some(&entry.id));
                if editing {
                    editor(ui, p, st, Some(entry), changes);
                } else if line(ui, p, entry) {
                    st.draft = Some(Draft::of(entry));
                }
            }
        });
}

/// The section's name, "Add icon" and "Reset"; under them what the icons do.
fn header(ui: &mut egui::Ui, p: &Palette, st: &mut Pane, icons: &ExtraIcons) {
    ui.horizontal(|ui| {
        widgets::glyph(ui, ICON, p.violet_light, 22.0);
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-icons"))
                .size(17.0)
                .strong()
                .color(p.ink),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let room = icons.own.len() < icon_model::MAX_ICONS;
            let add = widgets::action_button_if(
                ui,
                p,
                "plus",
                aurora_i18n::tr!("outfit-studio-icons-add"),
                widgets::ActionKind::SoftAccent,
                Vec2::new(0.0, 28.0),
                room,
            );
            if add.clicked() && room {
                st.draft = Some(Draft::new());
            }
            let changed = icons.changed();
            let reset = widgets::action_button_if(
                ui,
                p,
                "refresh",
                aurora_i18n::tr!("outfit-studio-icons-reset"),
                widgets::ActionKind::Flat,
                Vec2::new(0.0, 28.0),
                changed,
            )
            .on_hover_text(aurora_i18n::tr!("outfit-studio-icons-reset-tip"));
            if reset.clicked() && changed {
                st.reset = true;
            }
        });
    });
    ui.add(egui::Label::new(RichText::new(aurora_i18n::tr!("outfit-studio-icons-tip")).size(12.0).color(p.muted)).wrap());
}

/// "Also on cards with a picture".
fn on_pictures(ui: &mut egui::Ui, p: &Palette, icons: &ExtraIcons, changes: &mut Vec<Change>) {
    widgets::surface(ui, p, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let mut on = icons.on_pictures;
            if widgets::switch(ui, p, &mut on).changed() {
                changes.push(Change::OnPictures(on));
            }
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(aurora_i18n::tr!("outfit-studio-icons-on-pictures"))
                        .strong()
                        .color(p.ink),
                );
                ui.label(
                    RichText::new(aurora_i18n::tr!("outfit-studio-icons-on-pictures-tip"))
                        .size(11.5)
                        .color(p.muted),
                );
            });
        });
    });
}

/// "Reset" asks once: the user's own icons and words go.
fn confirm_reset(ui: &mut egui::Ui, p: &Palette, st: &mut Pane, changes: &mut Vec<Change>) {
    let mut answer = None;
    widgets::notice(ui, p, widgets::NoticeKind::Question, |ui| {
        ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-icons-reset-ask")).color(p.ink));
        ui.horizontal(|ui| {
            if widgets::action_button(
                ui,
                p,
                "refresh",
                aurora_i18n::tr!("outfit-studio-icons-reset-do"),
                widgets::ActionKind::Danger,
                Vec2::new(0.0, 28.0),
            )
            .clicked()
            {
                answer = Some(true);
            }
            if widgets::action_button(
                ui,
                p,
                "x",
                aurora_i18n::tr!("outfit-studio-category-cancel"),
                widgets::ActionKind::Flat,
                Vec2::new(0.0, 28.0),
            )
            .clicked()
            {
                answer = Some(false);
            }
        });
    });
    if let Some(yes) = answer {
        st.reset = false;
        if yes {
            st.draft = None;
            changes.push(Change::Reset);
        }
    }
}

/// How many of the pills `widths` wide fit in `room`, `PILL_GAP` apart,
/// with room left for a `more` wide mark when some do not.
fn fitting(widths: &[f32], more: f32, room: f32) -> usize {
    let all: f32 = widths.iter().map(|w| w + PILL_GAP).sum();
    if all - PILL_GAP <= room {
        return widths.len();
    }
    let mut used = more;
    widths
        .iter()
        .take_while(|w| {
            used += **w + PILL_GAP;
            used <= room
        })
        .count()
}

/// An icon's line: the icon, its name, its words as pills, as many as fit;
/// true when clicked.
fn line(ui: &mut egui::Ui, p: &Palette, entry: &Entry) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LINE), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }
    let name = label(entry);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &name));
    let radius = ui.visuals().window_corner_radius;
    let face = if resp.hovered() {
        p.violet.gamma_multiply(0.16)
    } else {
        p.field.gamma_multiply(0.8)
    };
    let row = rect.shrink2(Vec2::new(0.0, 1.0));
    ui.painter().rect_filled(row, radius, face);
    let middle = rect.center().y;
    let glyph = Rect::from_center_size(pos2(rect.left() + 24.0, middle), Vec2::splat(CELL_ICON));
    paint_glyph(ui, known(&entry.icon), glyph, p.violet_light);
    let left = rect.left() + 46.0;
    widgets::paint_elided(
        ui,
        &name,
        pos2(left, middle),
        WORDS_AT - 46.0 - 8.0,
        egui::FontId::proportional(13.0),
        p.ink,
    );
    let mut x = rect.left() + WORDS_AT;
    let widths: Vec<f32> = entry.words.iter().map(|w| widgets::row_tag_width(ui, w)).collect();
    let more = |left_out: usize| format!("+{left_out}");
    let count = fitting(
        &widths,
        widgets::row_tag_width(ui, &more(entry.words.len())),
        rect.right() - 12.0 - x,
    );
    for word in entry.words.iter().take(count) {
        x += widgets::paint_row_tag(ui, p, word, false, x, middle) + PILL_GAP;
    }
    let left_out = entry.words.len() - count;
    let mut tip = aurora_i18n::tr!("outfit-studio-icons-line-tip").to_string();
    if left_out > 0 {
        widgets::paint_row_tag(ui, p, &more(left_out), false, x, middle);
        tip = format!("{}\n{tip}", entry.words.join(", "));
    }
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The icon being made or changed (`entry`): its words, the grid its icon
/// is picked from, and Save, Cancel and Delete.
fn editor(ui: &mut egui::Ui, p: &Palette, st: &mut Pane, entry: Option<&Entry>, changes: &mut Vec<Change>) {
    let Some(draft) = st.draft.as_mut() else {
        return;
    };
    let mut close = false;
    widgets::surface(ui, p, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            widgets::glyph(ui, known(&draft.icon), p.violet_light, 32.0);
            ui.add_space(4.0);
            let title = entry.map_or_else(|| aurora_i18n::tr!("outfit-studio-icons-new").to_string(), label);
            ui.label(RichText::new(title).size(14.0).strong().color(p.ink));
        });
        ui.add_space(2.0);
        let mut enter = false;
        categories::field_row(ui, p, aurora_i18n::tr!("outfit-studio-icons-words"), |ui| {
            let width = ui.available_width();
            let hint = aurora_i18n::tr!("outfit-studio-icons-words-hint");
            let resp = widgets::search_field(ui, p, &mut draft.words, hint, width);
            if std::mem::take(&mut draft.focus) {
                resp.request_focus();
            }
            enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        });
        categories::field_row(ui, p, aurora_i18n::tr!("outfit-studio-icons-pick"), |ui| {
            ui.vertical(|ui| {
                let width = ui.available_width();
                let hint = aurora_i18n::tr!("outfit-studio-icons-search");
                widgets::search_field(ui, p, &mut draft.search, hint, width);
                grid(ui, p, draft);
            });
        });
        let words = icon_model::read_words(&draft.words);
        let ok = !words.is_empty();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let save = widgets::action_button_if(
                ui,
                p,
                "check",
                aurora_i18n::tr!("outfit-studio-icons-save"),
                widgets::ActionKind::Primary,
                Vec2::new(0.0, 28.0),
                ok,
            );
            if ok && (save.clicked() || enter) {
                changes.push(Change::Put {
                    id: draft.id.clone(),
                    icon: draft.icon.clone(),
                    words,
                });
                close = true;
            }
            if widgets::action_button(
                ui,
                p,
                "x",
                aurora_i18n::tr!("outfit-studio-category-cancel"),
                widgets::ActionKind::Flat,
                Vec2::new(0.0, 28.0),
            )
            .clicked()
            {
                close = true;
            }
            if !ok {
                ui.label(
                    RichText::new(aurora_i18n::tr!("outfit-studio-icons-words-empty"))
                        .size(11.5)
                        .color(p.muted),
                );
            }
            let Some(entry) = entry else {
                return;
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::action_button(
                    ui,
                    p,
                    "trash-filled",
                    aurora_i18n::tr!("outfit-studio-icons-delete"),
                    widgets::ActionKind::FlatDanger,
                    Vec2::new(0.0, 28.0),
                )
                .clicked()
                {
                    changes.push(Change::Remove(entry.id.clone()));
                    close = true;
                }
            });
        });
    });
    if close {
        st.draft = None;
    }
}

/// The icons to pick from, those the search finds; the picked one lit.
fn grid(ui: &mut egui::Ui, p: &Palette, draft: &mut Draft) {
    if draft.found.as_ref().is_none_or(|(search, _)| *search != draft.search) {
        draft.found = Some((draft.search.clone(), choices(&draft.search)));
    }
    let found: &[&'static str] = match &draft.found {
        Some((_, found)) => found,
        None => &[],
    };
    if found.is_empty() {
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-icons-none"))
                .size(12.0)
                .color(p.muted),
        );
        return;
    }
    let width = ui.available_width() - widgets::scroll_strip(ui);
    let columns = ((width / CELL).floor() as usize).max(1);
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt("outfit_studio_icon_grid")
            .max_height(GRID_ROWS * CELL)
            .auto_shrink([false, true])
            .show_rows(ui, CELL, found.len().div_ceil(columns), |ui, rows| {
                for row in rows {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(columns as f32 * CELL, CELL), Sense::hover());
                    for (column, name) in found.iter().skip(row * columns).take(columns).enumerate() {
                        let at = rect.min + Vec2::new(column as f32 * CELL, 0.0);
                        let cell = Rect::from_min_size(at, Vec2::splat(CELL)).shrink(1.0);
                        if choice(ui, p, cell, name, *name == draft.icon) {
                            picked = Some(*name);
                        }
                    }
                }
            });
    });
    if let Some(name) = picked {
        draft.icon = name.to_string();
    }
}

/// An icon of the grid; true when clicked.
fn choice(ui: &egui::Ui, p: &Palette, cell: Rect, name: &str, on: bool) -> bool {
    let resp = ui.interact(cell, egui::Id::unique(("outfit_studio_icon_choice", name)), Sense::click());
    let title = title(name);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, &title));
    let radius = ui.visuals().widgets.inactive.corner_radius;
    if on {
        ui.painter().rect_filled(cell, radius, p.violet.gamma_multiply(0.35));
    } else if resp.hovered() {
        ui.painter().rect_filled(cell, radius, p.raised);
    }
    let ink = if on || resp.hovered() { p.violet_pale } else { p.ink };
    paint_glyph(ui, name, Rect::from_center_size(cell.center(), Vec2::splat(CELL_ICON)), ink);
    resp.on_hover_text(title).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The icons whose name holds what is searched, the clothes first.
fn choices(search: &str) -> Vec<&'static str> {
    let words = super::search::Search::new(search);
    let rest = icons::embedded_names().into_iter().filter(|name| !FIRST.contains(name));
    FIRST.iter().copied().chain(rest).filter(|name| words.finds(&title(name))).collect()
}

/// An icon's name in the grid: "studio-tank-top" and "tank-top-filled" are
/// both a "tank top".
fn title(name: &str) -> String {
    let name = name.strip_prefix("studio-").unwrap_or(name);
    name.strip_suffix("-filled").unwrap_or(name).replace('-', " ")
}

/// The embedded icon to draw for a stored name.
fn known(icon: &str) -> &'static str {
    icons::embedded_name(icon).unwrap_or(UNKNOWN)
}

/// What a line calls its icon: a built-in one by its name, one of the
/// user's by its first word.
fn label(entry: &Entry) -> String {
    match entry.id.as_str() {
        "top" => aurora_i18n::tr!("outfit-studio-icon-top"),
        "shirt" => aurora_i18n::tr!("outfit-studio-icon-shirt"),
        "vest" => aurora_i18n::tr!("outfit-studio-icon-vest"),
        "bra" => aurora_i18n::tr!("outfit-studio-icon-bra"),
        "jacket" => aurora_i18n::tr!("outfit-studio-icon-jacket"),
        "shorts" => aurora_i18n::tr!("outfit-studio-icon-shorts"),
        "skirt" => aurora_i18n::tr!("outfit-studio-icon-skirt"),
        "pants" => aurora_i18n::tr!("outfit-studio-icon-pants"),
        "dress" => aurora_i18n::tr!("outfit-studio-icon-dress"),
        "suit" => aurora_i18n::tr!("outfit-studio-icon-suit"),
        "bodysuit" => aurora_i18n::tr!("outfit-studio-icon-bodysuit"),
        "panties" => aurora_i18n::tr!("outfit-studio-icon-panties"),
        "stockings" => aurora_i18n::tr!("outfit-studio-icon-stockings"),
        "socks" => aurora_i18n::tr!("outfit-studio-icon-socks"),
        "shoes" => aurora_i18n::tr!("outfit-studio-icon-shoes"),
        "boots" => aurora_i18n::tr!("outfit-studio-icon-boots"),
        "heels" => aurora_i18n::tr!("outfit-studio-icon-heels"),
        "gloves" => aurora_i18n::tr!("outfit-studio-icon-gloves"),
        "hat" => aurora_i18n::tr!("outfit-studio-icon-hat"),
        "glasses" => aurora_i18n::tr!("outfit-studio-icon-glasses"),
        "bag" => aurora_i18n::tr!("outfit-studio-icon-bag"),
        "belt" => aurora_i18n::tr!("outfit-studio-icon-belt"),
        "necklace" => aurora_i18n::tr!("outfit-studio-icon-necklace"),
        "hair" => aurora_i18n::tr!("outfit-studio-icon-hair"),
        "earrings" => aurora_i18n::tr!("outfit-studio-icon-earrings"),
        "ring" => aurora_i18n::tr!("outfit-studio-icon-ring"),
        "wings" => aurora_i18n::tr!("outfit-studio-icon-wings"),
        "tail" => aurora_i18n::tr!("outfit-studio-icon-tail"),
        "ears" => aurora_i18n::tr!("outfit-studio-icon-ears"),
        _ => {
            let word = entry.words.first().map_or("", String::as_str);
            let mut chars = word.chars();
            return chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
        }
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(asset_type: i32, flags: u32, name: &str) -> InvItem {
        InvItem {
            asset_type,
            flags,
            name: name.into(),
            ..InvItem::default()
        }
    }

    #[test]
    fn every_icon_offered_is_embedded() {
        for name in FIRST.iter().chain(&[ICON, UNKNOWN, START]) {
            assert_eq!(icons::embedded_name(name), Some(*name), "{name}");
        }
        for b in icon_model::BUILTIN {
            assert!(FIRST.contains(&b.icon), "{}: {} is not in the grid's first icons", b.id, b.icon);
        }
        for place in [Place::Dress, Place::Underwear, Place::Stockings] {
            assert!(icons::embedded(place_icon(place)), "{place:?}");
        }
        let all = choices("");
        assert_eq!(all[..FIRST.len()], *FIRST);
        let mut once = all.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), all.len(), "each icon once");
    }

    #[test]
    fn the_search_reads_the_names_as_they_are_shown() {
        assert_eq!(title("studio-boot"), "boot");
        assert_eq!(title("heart-filled"), "heart");
        assert_eq!(choices(" Boot ").first(), Some(&"studio-boot"));
        assert!(choices("no such icon").is_empty());
    }

    #[test]
    fn every_built_in_icon_has_a_name_of_its_own() {
        let mut names = HashSet::new();
        for entry in ExtraIcons::default().entries() {
            assert!(names.insert(label(&entry)), "{} shares its name", entry.id);
        }
        let mine = Entry {
            id: "i1".into(),
            icon: "flower".into(),
            words: vec!["kimono".into(), "obi".into()],
        };
        assert_eq!(label(&mine), "Kimono");
    }

    #[test]
    fn a_name_gives_its_icon_unless_the_kind_is_sure() {
        let mut icons = ExtraIcons::default();
        prepare(&icons);
        assert_eq!(of(&item(model::AT_OBJECT, 0, "Kira Boots")), Some("studio-boot"));
        assert_eq!(
            of(&item(model::AT_CLOTHING, u32::from(wt::TATTOO), "Kira Stockings")),
            Some("studio-stockings")
        );
        assert_eq!(of(&item(model::AT_OBJECT, 0, "Kira Boots HUD")), None);
        assert_eq!(of(&item(model::AT_CLOTHING, u32::from(wt::ALPHA), "Kira Boots Alpha")), None);
        assert_eq!(of(&item(model::AT_BODYPART, u32::from(wt::EYES), "Ring Eyes")), None);
        assert_eq!(of(&item(model::AT_OBJECT, 0, "Kira Thing")), None);
        icons.apply(Change::Put {
            id: None,
            icon: "star".into(),
            words: vec!["kira".into()],
        });
        prepare(&icons);
        assert_eq!(of(&item(model::AT_OBJECT, 0, "Kira Boots HUD")), Some("star"), "the user's word");
        assert_eq!(of(&item(model::AT_OBJECT, 0, "Kira Thing")), Some("star"), "looked up again");
        // an icon a later build drew: the item keeps the icon of its kind
        icons.own[0].icon = "drawn-by-a-later-build".into();
        prepare(&icons);
        assert_eq!(of(&item(model::AT_OBJECT, 0, "Kira Thing")), None);
    }

    #[test]
    fn a_picture_shows_the_word_else_the_kind_else_the_place() {
        prepare(&ExtraIcons::default());
        let object = |name: &str| item(model::AT_OBJECT, 0, name);
        let at = |place: Place| move || Some(Spot::Place(place));
        assert_eq!(
            on_picture(&object("Kira Boots"), None, at(Place::Top)),
            Some("studio-boot"),
            "the word first"
        );
        assert_eq!(on_picture(&object("Kira Thing"), None, at(Place::Dress)), Some("studio-dress"));
        assert_eq!(on_picture(&object("Kira Thing"), None, at(Place::Shoes)), Some("Inv_Shoe"));
        assert_eq!(on_picture(&object("Kira Thing"), None, || None), None);
        for place in [Place::Accessories, Place::Body] {
            assert_eq!(on_picture(&object("Kira Thing"), None, at(place)), None, "{place:?} tells nothing");
        }
        assert_eq!(on_picture(&object("Kira Thing"), None, || Some(Spot::Own("c1".into()))), None);
        assert_eq!(
            on_picture(&object("Kira Boots HUD"), None, at(Place::Hud)),
            None,
            "its badge says it"
        );
        let layer = |kind: u8| item(model::AT_CLOTHING, u32::from(kind), "Kira Thing");
        assert_eq!(on_picture(&layer(wt::ALPHA), None, at(Place::Alpha)), None, "its badge says it");
        assert_eq!(on_picture(&layer(wt::TATTOO), None, at(Place::Body)), Some("Inv_Tattoo"));
        assert_eq!(
            on_picture(&item(model::AT_BODYPART, u32::from(wt::EYES), "Kira"), None, at(Place::Body)),
            Some("Inv_Eye")
        );
        let tool = object("Kira Boots Colors");
        assert_eq!(on_picture(&tool, None, at(Place::Shoes)), Some("studio-boot"));
        assert_eq!(on_picture(&tool, Some(35), at(Place::Hud)), None, "worn on the screen");
    }

    #[test]
    fn the_corner_keeps_most_of_a_small_picture_free() {
        assert_eq!(corner_side(CORNER_FROM), CORNER_LEAST);
        for side in [CORNER_FROM, 44.0, 56.0, 72.0, 120.0, 220.0] {
            let badge = corner_side(side);
            assert!(badge <= side * 0.4, "{badge} of {side}");
            assert!(badge <= cards::badge_side(side));
        }
        assert_eq!(corner_side(72.0), cards::badge_side(72.0), "a card's own size");
    }

    #[test]
    fn the_pills_leave_room_for_the_count_of_the_others() {
        assert_eq!(fitting(&[30.0, 30.0], 20.0, 64.0), 2);
        assert_eq!(fitting(&[30.0, 30.0], 20.0, 63.0), 1);
        assert_eq!(fitting(&[30.0, 30.0, 30.0], 20.0, 88.0), 2);
        assert_eq!(fitting(&[30.0], 20.0, 10.0), 0);
        assert_eq!(fitting(&[], 20.0, 10.0), 0);
    }
}
