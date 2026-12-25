//! The Categories tab of the Outfit Studio: the categories on the left, the
//! user's own first (each with how many items it holds and whether it has a
//! place of its own on the look), then the built-in ones; the chosen one on
//! the right: its name, typed over to rename it, its own place, the rules
//! that sort items into it written as sentences ("Name contains lipstick,
//! gloss", "Worn on Mouth"), the rule builder, the items a rule proposes,
//! and the pictures of what it holds, as many rows as the window has room
//! for. With no category of the user's yet, one line says what categories
//! are for and offers to make one. An empty section (no rule, no item)
//! says what to do in a dashed box, with the button that does it. The
//! built-in categories go two to a row when the list would not fit the
//! window's height in one column. Under them, "Extra icons" opens the icons
//! items without a picture show (`extra_icons`).
//!
//! Every change is to the Studio's own file (`world::outfit_studio::categories`):
//! nothing reaches the inventory (AGENTS.md, "No data of our own in shared
//! places").

use super::*;
use crate::world::outfit_studio::categories::{self as cat_model, Members};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// The least and most width of the list of categories.
const LIST_MIN: f32 = 236.0;
const LIST_MAX: f32 = 320.0;
const LIST_ROW: f32 = 30.0;
/// Between two rows of the list, and two built-in categories side by side:
/// close, as a rail's rows.
const LIST_GAP: f32 = 2.0;
/// Between the built-in categories and the row of the extra icons.
const ICONS_GAP: f32 = 8.0;
/// The room of a section's title (`heading`), with the space under it.
const HEADING: f32 = 26.0;
/// Inside the dashed box of an empty section (`empty_box`).
const EMPTY_PAD_X: i8 = 14;
const EMPTY_PAD_Y: i8 = 12;
/// Between two pictures.
const GAP: f32 = 8.0;
/// Room for the name under a picture.
const NAME: f32 = 20.0;
/// The least and most side a picture of the category aims at.
const PICTURE_MIN: f32 = 110.0;
const PICTURE_MAX: f32 = 160.0;
/// The side a picture of the rules' proposals aims at: they are one row,
/// below the rules.
const PROPOSAL: f32 = 88.0;
/// The rows of pictures shown at most: past them, a last tile opens the
/// rest in the wardrobe.
const MAX_ROWS: usize = 6;
/// The side of the buttons over a picture.
const BUTTON: f32 = 24.0;
/// The width of the labels of the rule builder.
const LABEL: f32 = 112.0;

/// The tab's own state, kept for the session.
#[derive(Default)]
pub(super) struct Tab {
    /// The category whose details show on the right; none shows the
    /// invitation to make one.
    selected: Option<CategoryId>,
    /// The name typed for a new category, while its field shows.
    new_name: Option<String>,
    /// The new name's field takes the keyboard on its first frame.
    focus_new: bool,
    /// The chosen category's name field: the category and the text typed.
    name: (CategoryId, String),
    /// The rule being written or changed.
    draft: Option<Draft>,
    /// The category whose deletion waits for a confirmation.
    delete: Option<CategoryId>,
    /// The items of every category, sorted on a thread of their own.
    members: cat_model::Background,
    /// "Extra icons", shown instead of a category while it is open.
    pub(super) icons: extra_icons::Pane,
    /// The built-in categories that hold nothing are unfolded
    /// (`empty_ones`).
    show_empty: bool,
}

/// A rule in the builder.
struct Draft {
    /// The rule's id: the one changed, or the one a new rule gets.
    id: String,
    /// A rule changed in place, not a new one.
    editing: bool,
    enabled: bool,
    category: CategoryId,
    /// Words of the name, separated by commas.
    words: String,
    points: BTreeSet<u8>,
    types: BTreeSet<u8>,
}

impl Draft {
    fn new(category: &str) -> Self {
        Self {
            id: format!("r{}", Uuid::new_v4().simple()),
            editing: false,
            enabled: true,
            category: category.to_string(),
            words: String::new(),
            points: BTreeSet::new(),
            types: BTreeSet::new(),
        }
    }

    fn of(rule: &model::Rule) -> Self {
        Self {
            id: rule.id.clone(),
            editing: true,
            enabled: rule.enabled,
            category: rule.category.clone(),
            words: rule.when.name_words.join(", "),
            points: rule.when.points.iter().copied().collect(),
            types: rule.when.wearable_types.iter().copied().collect(),
        }
    }

    fn rule(&self) -> model::Rule {
        model::Rule {
            id: self.id.clone(),
            enabled: self.enabled,
            category: self.category.clone(),
            when: tagging::Condition {
                points: self.points.iter().copied().collect(),
                wearable_types: self.types.iter().copied().collect(),
                name_words: cat_model::words(&self.words),
            },
        }
    }
}

/// A change of the data asked for in a frame, made once the frame is done.
pub(super) enum Change {
    Add(String),
    Rename(CategoryId, String),
    Remove(CategoryId),
    Place(CategoryId, bool),
    /// A rule added, or changed in place.
    Rule(model::Rule),
    RuleOn(String, bool),
    RemoveRule(String),
    /// An item put in a category by hand, or taken out of it (which also
    /// turns the rules' suggestion down).
    Member(Uuid, CategoryId, bool),
    /// An icon for words of the names (`extra_icons`).
    Icons(model::extra_icons::Change),
}

/// How a picture of the tab stands in its category.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tile {
    Chosen,
    ByRule,
    Proposed,
}

impl Tab {
    /// The items of every category, sorted on a thread of their own
    /// (`cat_model::Background`): again at once when the data changes, at
    /// most once a `cat_model::RESORT` while only the inventory does, the
    /// lists last sorted shown meanwhile. The sorting thread asks for the
    /// frame that shows its lists.
    fn members(&mut self, ctx: &egui::Context, world: &World, data: &Data) -> cat_model::Sorted {
        let inv = &world.inventory;
        let wake = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        self.members.lists(
            inv.generation,
            world.outfit_studio.revision(),
            data,
            || cat_model::wardrobe(inv, &world.outfit_attachment_points()),
            wake,
            Instant::now(),
        )
    }
}

/// The whole tab, under the window's tabs.
pub(super) fn tab(ui: &mut egui::Ui, p: &Palette, world: &mut World, st: &mut State, data: &Data, pics: &Pics) {
    let mut changes = Vec::new();
    {
        // what the pictures need (`item_picture`) and, for their icons, the
        // places found so far (`View::placed`)
        let outfit = Arc::clone(&st.outfit);
        let view = View::kept(world, data, pics, &outfit, false);
        let sorted = st.categories.members(ui.ctx(), view.world, data);
        if let Some(wait) = sorted.again {
            ui.ctx().request_repaint_after(wait);
        }
        panes(ui, p, &view, st, &sorted.lists, &mut changes);
    }
    apply(world, &mut st.categories, changes);
}

/// Makes the frame's changes in one edit of the data; a category just
/// made is chosen.
fn apply(world: &mut World, tab: &mut Tab, changes: Vec<Change>) {
    if changes.is_empty() {
        return;
    }
    let changes = for_cards(world, changes);
    let added = world
        .outfit_studio
        .edit(|d| {
            let mut added = None;
            for change in changes {
                match change {
                    Change::Add(name) => added = d.add_category(&name, None).or(added),
                    Change::Rename(id, name) => {
                        d.rename_category(&id, &name);
                    }
                    Change::Remove(id) => d.remove_category(&id),
                    Change::Place(id, on) => d.set_category_place(&id, on),
                    Change::Rule(rule) => {
                        d.put_rule(rule);
                    }
                    Change::RuleOn(id, on) => d.set_rule_enabled(&id, on),
                    Change::RemoveRule(id) => d.remove_rule(&id),
                    Change::Member(item, category, on) => d.set_category(item, &category, on),
                    Change::Icons(change) => d.extra_icons.apply(change),
                }
            }
            added
        })
        .flatten();
    if let Some(id) = added {
        select(tab, &id);
    }
}

/// An item put in a category or taken out of it, for every version of its
/// card (`model::shared`); the other changes as they are.
fn for_cards(world: &World, changes: Vec<Change>) -> Vec<Change> {
    if world.outfit_studio.data().is_none_or(|d| d.view.separate_variants) {
        return changes;
    }
    let groups = world.outfit_studio.variants_ready(&world.inventory);
    let name = |id: Uuid| world.inventory.items.get(&id).map_or("", |it| it.name.as_str());
    let mut out = Vec::with_capacity(changes.len());
    for change in changes {
        match change {
            Change::Member(item, category, on) => {
                let piece = model::shared::one_piece(&groups, item, name);
                out.extend(piece.into_iter().map(|v| Change::Member(v, category.clone(), on)));
            }
            other => out.push(other),
        }
    }
    out
}

fn select(tab: &mut Tab, id: &str) {
    tab.icons.open = false;
    if tab.selected.as_deref() != Some(id) {
        tab.selected = Some(id.to_string());
        tab.draft = None;
        tab.delete = None;
    }
}

/// The list on the left, the chosen category (or the invitation) on the right.
fn panes(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, members: &BTreeMap<CategoryId, Members>, changes: &mut Vec<Change>) {
    let data = view.data;
    let known = data.category_ids();
    if st.categories.selected.as_ref().is_some_and(|s| !known.contains(s)) {
        st.categories.selected = None;
    }
    if st.categories.selected.is_none() {
        st.categories.selected = data.categories.first().map(|c| c.id.clone());
    }
    let height = ui.available_height();
    let list_width = (ui.available_width() * 0.26).clamp(LIST_MIN, LIST_MAX);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(list_width);
            ui.set_height(height);
            list(ui, p, view, st, members, changes);
        });
        widgets::divider(ui, p);
        // the spacing before the column and a few points spare, so that it
        // never asks for more than the window has (`show`'s columns)
        let spacing = ui.spacing().item_spacing.x;
        let rest = (ui.available_width() - spacing - 4.0).max(240.0);
        ui.vertical(|ui| {
            ui.set_width(rest);
            ui.set_height(height);
            if st.categories.icons.open {
                let mut icons = Vec::new();
                extra_icons::pane(ui, p, &mut st.categories.icons, &data.extra_icons, &mut icons);
                changes.extend(icons.into_iter().map(Change::Icons));
                return;
            }
            match st.categories.selected.clone() {
                Some(id) => details(ui, p, view, st, members, changes, &id),
                None => invitation(ui, p, &mut st.categories, changes, data),
            }
        });
    });
}

/// The user's categories, the button that makes one, the built-in ones.
fn list(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, members: &BTreeMap<CategoryId, Members>, changes: &mut Vec<Change>) {
    let data = view.data;
    // the invitation on the right holds the button then
    let icons = st.categories.icons.open;
    let inviting = st.categories.selected.is_none() && !icons;
    let unfolded = st.categories.show_empty;
    let (mut builtin, folded) = held_and_empty(data.builtin_categories(), members, st.categories.selected.as_deref(), unfolded);
    if unfolded {
        builtin.extend(&folded);
    }
    let rows = builtin.len() + usize::from(!folded.is_empty());
    let two = list_height(data.categories.len(), rows, !inviting) > ui.available_height();
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_category_list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = LIST_GAP;
            heading(ui, p, "tag-filled", aurora_i18n::tr!("outfit-studio-category-yours"), None);
            for c in &data.categories {
                let count = members.get(&c.id).map_or(0, Members::count);
                let on = !icons && st.categories.selected.as_deref() == Some(c.id.as_str());
                if row(ui, p, "tag-filled", &category_label(data, &c.id), count, c.place, on, true).clicked() {
                    select(&mut st.categories, &c.id);
                }
            }
            if data.categories.is_empty() {
                ui.label(
                    RichText::new(aurora_i18n::tr!("outfit-studio-category-none"))
                        .size(12.0)
                        .color(p.muted),
                );
            }
            if !inviting {
                ui.add_space(4.0);
                new_category(ui, p, &mut st.categories, changes, data, false);
            }
            ui.add_space(14.0);
            heading(ui, p, "tags-filled", aurora_i18n::tr!("outfit-studio-category-built-in"), None);
            let mut builtin_row = |ui: &mut egui::Ui, id: &str| {
                let count = members.get(id).map_or(0, Members::count);
                let on = !icons && st.categories.selected.as_deref() == Some(id);
                if row(ui, p, builtin_icon(id), &category_label(data, id), count, false, on, false).clicked() {
                    select(&mut st.categories, id);
                }
            };
            if !two {
                for id in builtin.iter().copied() {
                    builtin_row(ui, id);
                }
                empty_ones(ui, p, &mut st.categories, folded.len());
                icons_row(ui, p, &mut st.categories, data);
                return;
            }
            let cell = ((ui.available_width() - LIST_GAP) / 2.0).floor().max(1.0);
            for pair in builtin.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = LIST_GAP;
                    for id in pair.iter().copied() {
                        ui.allocate_ui(Vec2::new(cell, LIST_ROW), |ui| builtin_row(ui, id));
                    }
                });
            }
            empty_ones(ui, p, &mut st.categories, folded.len());
            icons_row(ui, p, &mut st.categories, data);
        });
}

/// "Extra icons" at the end of the list, with how many icons there are.
fn icons_row(ui: &mut egui::Ui, p: &Palette, tab: &mut Tab, data: &Data) {
    ui.add_space(ICONS_GAP);
    let title = aurora_i18n::tr!("outfit-studio-icons");
    let (count, on) = (tab.icons.entries(&data.extra_icons).len(), tab.icons.open);
    if row(ui, p, extra_icons::ICON, title, count, false, on, true).clicked() {
        tab.icons.show();
    }
}

/// The built-in categories that hold something, or that a rule proposes
/// something for, and the empty ones, which fold behind "Show empty"
/// (`empty_ones`). The `chosen` one stays in sight while they are folded;
/// `unfolded`, it keeps its row among them. Nothing is empty before the
/// first lists are sorted.
fn held_and_empty(
    builtin: Vec<&'static str>,
    members: &BTreeMap<CategoryId, Members>,
    chosen: Option<&str>,
    unfolded: bool,
) -> (Vec<&'static str>, Vec<&'static str>) {
    builtin.into_iter().partition(|id| {
        members.is_empty() || members.get(*id).is_some_and(|m| m.count() + m.proposed.len() > 0) || (!unfolded && chosen == Some(*id))
    })
}

/// The last row of the built-in categories: "Show empty" with how many of
/// them hold nothing and stay folded, or "Hide empty" under them once they
/// show. None while all of them hold something.
fn empty_ones(ui: &mut egui::Ui, p: &Palette, tab: &mut Tab, count: usize) {
    if count == 0 {
        return;
    }
    let (icon, label) = if tab.show_empty {
        ("chevron-up", aurora_i18n::tr!("outfit-studio-category-hide-empty").to_string())
    } else {
        ("chevron-down", aurora_i18n::tr!("outfit-studio-category-show-empty", count = count))
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LIST_ROW), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, p.raised);
        }
        paint_glyph(
            ui,
            icon,
            Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(14.0)),
            p.muted,
        );
        let left = rect.left() + 34.0;
        let font = egui::FontId::proportional(12.0);
        widgets::paint_elided(ui, &label, pos2(left, rect.center().y), rect.right() - 10.0 - left, font, p.muted);
    }
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        tab.show_empty = !tab.show_empty;
    }
}

/// About how tall the list stands in one column: its two titles, the
/// user's `mine` categories (or the line saying there is none), the "New
/// category" button when `button`, the gap before the built-in ones, their
/// `builtin` rows, the empty ones folded into one (`empty_ones`), and the
/// row of the extra icons. Past the list's height, the built-in categories
/// go two to a row.
fn list_height(mine: usize, builtin: usize, button: bool) -> f32 {
    let row = LIST_ROW + LIST_GAP;
    let yours = if mine == 0 { 18.0 } else { mine as f32 * row };
    let button = if button { 4.0 + 28.0 + LIST_GAP } else { 0.0 };
    2.0 * HEADING + yours + button + 14.0 + builtin as f32 * row + ICONS_GAP + LIST_GAP + row
}

/// A category of the list: its icon, its name, the own-place badge and the
/// number of items it holds; the chosen one takes the accent's wash, as a
/// window's rail (`widgets::rail_row`).
#[allow(clippy::too_many_arguments)]
fn row(ui: &mut egui::Ui, p: &Palette, icon: &str, label: &str, count: usize, own: bool, on: bool, mine: bool) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, LIST_ROW), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, label));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let radius = ui.visuals().window_corner_radius;
    if on {
        ui.painter().rect_filled(rect, radius, p.violet.gamma_multiply(0.28));
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, radius, p.raised);
    }
    let tint = if on {
        p.violet_pale
    } else if mine {
        p.violet_light
    } else {
        p.muted
    };
    paint_glyph(
        ui,
        icon,
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0)),
        tint,
    );
    let number = ui
        .painter()
        .layout_no_wrap(count.to_string(), egui::FontId::proportional(11.5), p.muted);
    let mut right = rect.right() - 10.0 - number.size().x;
    widgets::paint_row_text(ui.painter(), number, right, rect.center().y, p.muted);
    if own {
        let badge = aurora_i18n::tr!("outfit-studio-category-own-badge");
        right -= 8.0 + widgets::row_tag_width(ui, badge);
        widgets::paint_row_tag(ui, p, badge, true, right, rect.center().y);
    }
    let left = rect.left() + 34.0;
    let font = egui::FontId::proportional(13.0);
    if widgets::paint_elided(ui, label, pos2(left, rect.center().y), right - 4.0 - left, font, p.ink) {
        resp.on_hover_text(label)
    } else {
        resp
    }
}

/// The icon of a built-in category: the one of the place of the look that
/// holds such items, or one of its own where the place holds other things
/// too.
pub(super) fn builtin_icon(id: &str) -> &'static str {
    match id {
        "tops" => place_icon(Place::Top),
        "bottoms" => place_icon(Place::Bottom),
        "dresses" => place_icon(Place::Dress),
        "underwear" => place_icon(Place::Underwear),
        "stockings" => place_icon(Place::Stockings),
        "hats" => "studio-hat",
        "gloves" => "studio-glove",
        "ears" => "studio-ears",
        "held" => "hand-grab",
        "weapons" => "sword",
        "makeup" => "studio-lipstick",
        "tattoos" => "Inv_Tattoo",
        "aos" => "Inv_Animation",
        "shoes" => place_icon(Place::Shoes),
        "hair" => place_icon(Place::Hair),
        "jewelry" => place_icon(Place::Jewelry),
        "huds" => place_icon(Place::Hud),
        "body" => place_icon(Place::Body),
        "head" => "mood-smile-filled",
        "skin" => "Inv_Skin",
        "alphas" => place_icon(Place::Alpha),
        "other" => place_icon(Place::Accessories),
        _ => "tag-filled",
    }
}

fn icon(data: &Data, id: &str) -> &'static str {
    if data.categories.iter().any(|c| c.id == id) {
        "tag-filled"
    } else {
        builtin_icon(id)
    }
}

/// "New category", or the field its name is typed in: Enter or the check
/// makes it, Escape (or leaving the field empty) gives up. `primary`: the
/// invitation's accent button, else a flat one under the list.
fn new_category(ui: &mut egui::Ui, p: &Palette, tab: &mut Tab, changes: &mut Vec<Change>, data: &Data, primary: bool) {
    if tab.new_name.is_none() {
        let label = aurora_i18n::tr!("outfit-studio-category-new");
        let room = data.categories.len() < model::MAX_CATEGORIES;
        let clicked = if primary {
            widgets::primary_button_sized(ui, p, label, Vec2::new(200.0, 32.0)).clicked()
        } else {
            let width = ui.available_width();
            widgets::action_button_if(ui, p, "plus", label, widgets::ActionKind::Flat, Vec2::new(width, 28.0), room).clicked()
        };
        if clicked && room {
            tab.new_name = Some(String::new());
            tab.focus_new = true;
        }
        return;
    }
    let focus = std::mem::take(&mut tab.focus_new);
    let Some(name) = tab.new_name.as_mut() else {
        return;
    };
    let mut outcome = None;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 28.0).max(80.0);
        let resp = widgets::search_field(ui, p, name, aurora_i18n::tr!("outfit-studio-new-category"), width);
        if focus {
            resp.request_focus();
        }
        let typed = !name.trim().is_empty();
        let left = resp.lost_focus();
        let enter = left && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let escape = left && ui.input(|i| i.key_pressed(egui::Key::Escape));
        if widgets::icon_button(ui, p, "check", aurora_i18n::tr!("outfit-studio-add-category"), typed) || (enter && typed) {
            outcome = Some(true);
        } else if escape || (left && !typed) {
            outcome = Some(false);
        }
    });
    match outcome {
        Some(true) => {
            changes.push(Change::Add(name.trim().to_string()));
            tab.new_name = None;
        }
        Some(false) => tab.new_name = None,
        None => {}
    }
}

/// No category of the user's yet: what categories are for, and the button
/// that makes the first one.
fn invitation(ui: &mut egui::Ui, p: &Palette, tab: &mut Tab, changes: &mut Vec<Change>, data: &Data) {
    let pane = ui.available_rect_before_wrap();
    let width = pane.width().min(440.0);
    let top = pane.top() + (pane.height() * 0.22).clamp(16.0, 220.0);
    let column = Rect::from_min_max(
        pos2(pane.center().x - width / 2.0, top),
        pos2(pane.center().x + width / 2.0, pane.bottom().max(top)),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(column)
            .layout(egui::Layout::top_down(egui::Align::Center)),
        |ui| {
            widgets::glyph(ui, "tags-filled", p.violet_light, 48.0);
            ui.add_space(10.0);
            ui.label(
                RichText::new(aurora_i18n::tr!("outfit-studio-category-empty"))
                    .size(14.0)
                    .color(p.ink),
            );
            ui.add_space(14.0);
            new_category(ui, p, tab, changes, data, true);
        },
    );
}

/// The chosen category: its name and count, its own place, its rules, the
/// items the rules propose, and the pictures of what it holds.
fn details(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    members: &BTreeMap<CategoryId, Members>,
    changes: &mut Vec<Change>,
    id: &str,
) {
    let data = view.data;
    let mine = data.categories.iter().find(|c| c.id == id);
    let none = Members::default();
    let m = members.get(id).unwrap_or(&none);
    let pane = ui.available_rect_before_wrap();
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_category_details")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            header(ui, p, view, st, changes, id, mine, m);
            if st.categories.delete.as_deref() == Some(id) {
                ui.add_space(4.0);
                confirm_delete(ui, p, &mut st.categories, changes, &category_label(data, id), id);
            }
            if let Some(c) = mine {
                ui.add_space(6.0);
                own_place(ui, p, c, changes);
            }
            ui.add_space(12.0);
            super::rules(ui, p, view, st, changes, id);
            proposals(ui, p, view, st, changes, id, m);
            ui.add_space(12.0);
            item_grid(ui, p, view, st, changes, id, m, pane);
        });
}

/// The category's icon and name (a field to rename a category of the
/// user's), "Show in the wardrobe" and the delete button; under them how
/// many items it holds, by hand and by the rules.
#[allow(clippy::too_many_arguments)]
fn header(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    changes: &mut Vec<Change>,
    id: &str,
    mine: Option<&model::Category>,
    m: &Members,
) {
    let data = view.data;
    ui.horizontal(|ui| {
        widgets::glyph(ui, icon(data, id), p.violet_light, 22.0);
        let room = (ui.available_width() - 250.0).clamp(140.0, 420.0);
        match mine {
            Some(c) => name_field(ui, &mut st.categories, changes, c, room),
            None => {
                ui.label(RichText::new(category_label(data, id)).size(17.0).strong().color(p.ink));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if mine.is_some() && widgets::icon_button(ui, p, "trash-filled", aurora_i18n::tr!("outfit-studio-delete-category"), true) {
                st.categories.delete = Some(id.to_string());
            }
            if widgets::action_button_if(
                ui,
                p,
                "hanger-2-filled",
                aurora_i18n::tr!("outfit-studio-category-wardrobe"),
                widgets::ActionKind::Flat,
                Vec2::new(0.0, 28.0),
                m.count() > 0,
            )
            .on_hover_text(aurora_i18n::tr!("outfit-studio-category-wardrobe-tip"))
            .clicked()
            {
                show_in_wardrobe(st, id);
            }
        });
    });
    let mut parts = vec![aurora_i18n::tr!("outfit-studio-category-count", count = m.count())];
    if !m.chosen.is_empty() {
        parts.push(aurora_i18n::tr!("outfit-studio-category-by-you", count = m.chosen.len()));
    }
    if !m.by_rule.is_empty() {
        parts.push(aurora_i18n::tr!("outfit-studio-category-by-rules", count = m.by_rule.len()));
    }
    ui.label(RichText::new(parts.join(" · ")).size(12.0).color(p.muted));
    if mine.is_none() {
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-category-built-in-tip"))
                .size(11.5)
                .color(p.muted),
        );
    }
}

/// The name of a category of the user's, typed over to rename it: kept on
/// Enter or when the field is left, given up on Escape or when emptied.
fn name_field(ui: &mut egui::Ui, tab: &mut Tab, changes: &mut Vec<Change>, c: &model::Category, width: f32) {
    let current = c.name.clone().unwrap_or_else(|| c.id.clone());
    let field = egui::Id::unique(("outfit_studio_category_name", c.id.as_str()));
    // the text follows the data until the user types in it
    if !ui.memory(|m| m.has_focus(field)) || tab.name.0 != c.id {
        tab.name = (c.id.clone(), current.clone());
    }
    let resp = ui
        .add(
            egui::TextEdit::singleline(&mut tab.name.1)
                .id(field)
                .font(egui::FontId::proportional(17.0))
                .char_limit(model::MAX_NAME_CHARS)
                .desired_width(width)
                .hint_text(aurora_i18n::tr!("outfit-studio-new-category")),
        )
        .on_hover_text(aurora_i18n::tr!("outfit-studio-category-name-tip"));
    if resp.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        let typed = tab.name.1.trim().to_string();
        if !typed.is_empty() && typed != current {
            changes.push(Change::Rename(c.id.clone(), typed));
        }
    }
}

/// "Delete the category?", with the rules that go with it.
fn confirm_delete(ui: &mut egui::Ui, p: &Palette, tab: &mut Tab, changes: &mut Vec<Change>, name: &str, id: &str) {
    let mut answer = None;
    widgets::notice(ui, p, widgets::NoticeKind::Question, |ui| {
        ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-category-delete-ask", name = name.to_string())).color(p.ink));
        ui.horizontal(|ui| {
            if widgets::action_button(
                ui,
                p,
                "trash-filled",
                aurora_i18n::tr!("outfit-studio-category-delete-do"),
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
    match answer {
        Some(true) => {
            changes.push(Change::Remove(id.to_string()));
            tab.delete = None;
        }
        Some(false) => tab.delete = None,
        None => {}
    }
}

/// The own-place switch of a category of the user's, with what it does.
fn own_place(ui: &mut egui::Ui, p: &Palette, c: &model::Category, changes: &mut Vec<Change>) {
    widgets::surface(ui, p, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let mut on = c.place;
            if widgets::switch(ui, p, &mut on).changed() {
                changes.push(Change::Place(c.id.clone(), on));
            }
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-own-place")).strong().color(p.ink));
                ui.add(
                    egui::Label::new(
                        RichText::new(aurora_i18n::tr!("outfit-studio-own-place-tip"))
                            .size(11.5)
                            .color(p.muted),
                    )
                    .wrap(),
                );
            });
        });
    });
}

/// The rules of `category` as sentences, each with its switch, change and
/// delete buttons, and the builder of a new rule or of the one changed.
pub(super) fn rule_list(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, changes: &mut Vec<Change>, category: &str) {
    let data = view.data;
    let gone = st
        .categories
        .draft
        .as_ref()
        .is_some_and(|d| d.category != category || (d.editing && !data.rules.iter().any(|r| r.id == d.id)));
    if gone {
        st.categories.draft = None;
    }
    let count = data.rules.iter().filter(|r| r.category == category).count();
    heading(ui, p, "filter-filled", aurora_i18n::tr!("outfit-studio-rules"), Some(count));
    if count == 0 && st.categories.draft.is_none() {
        // what a rule is, and the button that writes the first one
        let room = data.rules.len() < model::MAX_RULES;
        let open = empty_box(
            ui,
            p,
            "filter-filled",
            aurora_i18n::tr!("outfit-studio-category-no-rules"),
            Some(aurora_i18n::tr!("outfit-studio-category-rules-hint")),
            room.then(|| ("plus", aurora_i18n::tr!("outfit-studio-rule-open"))),
        );
        if open {
            st.categories.draft = Some(Draft::new(category));
        }
        return;
    }
    for rule in data.rules.iter().filter(|r| r.category == category) {
        let editing = st.categories.draft.as_ref().is_some_and(|d| d.editing && d.id == rule.id);
        if editing {
            builder(ui, p, view, &mut st.categories, changes);
        } else {
            rule_card(ui, p, view, &mut st.categories, changes, rule);
        }
        ui.add_space(4.0);
    }
    // a new rule's builder under the rules; none while one is changed
    match st.categories.draft.as_ref().map(|d| d.editing) {
        Some(false) => builder(ui, p, view, &mut st.categories, changes),
        Some(true) => {}
        None => {
            let room = data.rules.len() < model::MAX_RULES;
            if widgets::action_button_if(
                ui,
                p,
                "plus",
                aurora_i18n::tr!("outfit-studio-rule-open"),
                widgets::ActionKind::Flat,
                Vec2::new(0.0, 28.0),
                room,
            )
            .clicked()
            {
                st.categories.draft = Some(Draft::new(category));
            }
        }
    }
}

/// A rule's conditions in words, one line each: an item matches when every
/// line does, and a line when any of its entries does (`tagging::Condition`).
fn sentences(world: &World, when: &tagging::Condition) -> Vec<String> {
    let mut out = Vec::new();
    if !when.name_words.is_empty() {
        out.push(aurora_i18n::tr!("outfit-studio-rule-name", words = when.name_words.join(", ")));
    }
    if !when.points.is_empty() {
        let points: Vec<String> = when.points.iter().map(|n| point_label(world, *n)).collect();
        out.push(aurora_i18n::tr!("outfit-studio-rule-point", points = points.join(", ")));
    }
    if !when.wearable_types.is_empty() {
        let types: Vec<String> = when.wearable_types.iter().map(|t| type_label(*t)).collect();
        out.push(aurora_i18n::tr!("outfit-studio-rule-type", types = types.join(", ")));
    }
    out
}

/// The name of a wearable type, as the Appearance window writes it.
fn type_label(kind: u8) -> String {
    appearance::wearables()
        .get(usize::from(kind))
        .map_or_else(|| kind.to_string(), |name| (*name).to_string())
}

fn rule_card(ui: &mut egui::Ui, p: &Palette, view: &View, tab: &mut Tab, changes: &mut Vec<Change>, rule: &model::Rule) {
    let lines = sentences(view.world, &rule.when);
    widgets::surface(ui, p, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let mut on = rule.enabled;
            if widgets::switch(ui, p, &mut on)
                .on_hover_text(aurora_i18n::tr!("outfit-studio-rule-switch-tip"))
                .changed()
            {
                changes.push(Change::RuleOn(rule.id.clone(), on));
            }
            ui.add_space(6.0);
            let ink = if rule.enabled { p.ink } else { p.muted };
            let width = (ui.available_width() - 60.0).max(80.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                for (n, line) in lines.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        if n > 0 {
                            ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-rule-and")).color(p.muted));
                        }
                        ui.label(RichText::new(line).color(ink));
                    });
                }
            })
            .response
            .on_hover_text(aurora_i18n::tr!("outfit-studio-rule-tip"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if widgets::icon_button(ui, p, "trash-filled", aurora_i18n::tr!("outfit-studio-delete-rule"), true) {
                    changes.push(Change::RemoveRule(rule.id.clone()));
                }
                if widgets::icon_button(ui, p, "pencil-filled", aurora_i18n::tr!("outfit-studio-edit-rule"), true) {
                    tab.draft = Some(Draft::of(rule));
                }
            });
        });
    });
}

/// The rule builder, written as the rule reads: "Name contains" and the
/// words, "Worn on" and the attachment points, "Type is" and the wearable
/// types, each picked from a menu by name.
fn builder(ui: &mut egui::Ui, p: &Palette, view: &View, tab: &mut Tab, changes: &mut Vec<Change>) {
    let data = view.data;
    let world = view.world;
    let Some(draft) = tab.draft.as_mut() else {
        return;
    };
    let mut save = None;
    let mut close = false;
    widgets::surface(ui, p, |ui| {
        ui.set_width(ui.available_width());
        let title = if draft.editing {
            aurora_i18n::tr!("outfit-studio-edit-rule")
        } else {
            aurora_i18n::tr!("outfit-studio-new-rule")
        };
        ui.label(RichText::new(title).strong().color(p.ink));
        ui.add_space(2.0);
        field_row(ui, p, aurora_i18n::tr!("outfit-studio-rule-name-label"), |ui| {
            let width = ui.available_width();
            widgets::search_field(ui, p, &mut draft.words, aurora_i18n::tr!("outfit-studio-rule-words"), width);
        });
        field_row(ui, p, aurora_i18n::tr!("outfit-studio-rule-point-label"), |ui| {
            chips(
                ui,
                p,
                &mut draft.points,
                |n| point_label(world, n),
                "map-pin-filled",
                aurora_i18n::tr!("outfit-studio-rule-add-point"),
                || point_choices(world),
            );
        });
        field_row(ui, p, aurora_i18n::tr!("outfit-studio-rule-type-label"), |ui| {
            chips(
                ui,
                p,
                &mut draft.types,
                type_label,
                "shirt-filled",
                aurora_i18n::tr!("outfit-studio-rule-add-type"),
                || (0..=model::wt::UNIVERSAL).map(|t| (t, type_label(t))).collect(),
            );
        });
        let rule = draft.rule();
        if rule.when.name_words.is_empty() && rule.when.points.is_empty() && rule.when.wearable_types.is_empty() {
            ui.label(
                RichText::new(aurora_i18n::tr!("outfit-studio-rule-empty"))
                    .size(11.5)
                    .color(p.muted),
            );
        }
        let ok = (draft.editing || data.rules.len() < model::MAX_RULES) && tagging::valid(data, &rule);
        ui.add_space(4.0);
        let mut add = false;
        ui.horizontal(|ui| {
            let label = if draft.editing {
                aurora_i18n::tr!("outfit-studio-rule-save")
            } else {
                aurora_i18n::tr!("outfit-studio-add-rule")
            };
            add = widgets::action_button_if(ui, p, "check", label, widgets::ActionKind::Primary, Vec2::new(0.0, 28.0), ok).clicked();
            close = widgets::action_button(
                ui,
                p,
                "x",
                aurora_i18n::tr!("outfit-studio-category-cancel"),
                widgets::ActionKind::Flat,
                Vec2::new(0.0, 28.0),
            )
            .clicked();
        });
        if add && ok {
            save = Some(rule);
        }
    });
    if let Some(rule) = save {
        changes.push(Change::Rule(rule));
        close = true;
    }
    if close {
        tab.draft = None;
    }
}

/// A line of the builder: its label in a column of its own, then `body`.
pub(super) fn field_row(ui: &mut egui::Ui, p: &Palette, label: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(LABEL, 26.0), Sense::hover());
        ui.painter().text(
            pos2(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.5),
            p.muted,
        );
        body(ui);
    });
}

/// The entries picked for a rule as pills, a click on one taking it away,
/// and the button whose menu picks more (`choices`, read only while the
/// menu is open).
fn chips(
    ui: &mut egui::Ui,
    p: &Palette,
    chosen: &mut BTreeSet<u8>,
    label: impl Fn(u8) -> String,
    icon: &str,
    add: &str,
    choices: impl FnOnce() -> Vec<(u8, String)>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        let mut gone = None;
        for n in chosen.iter().copied() {
            if widgets::filter_pill(ui, p, "x", &label(n), true)
                .on_hover_text(aurora_i18n::tr!("outfit-studio-rule-remove"))
                .clicked()
            {
                gone = Some(n);
            }
        }
        if let Some(n) = gone {
            chosen.remove(&n);
        }
        let resp = widgets::action_button(ui, p, "plus", add, widgets::ActionKind::Flat, Vec2::new(0.0, 26.0));
        menu::dropdown(&resp, p, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            crate::ui::scroll_area::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (n, name) in choices() {
                    let mut on = chosen.contains(&n);
                    if menu::toggle(ui, p, icon, &name, &mut on) {
                        if on {
                            chosen.insert(n);
                        } else {
                            chosen.remove(&n);
                        }
                    }
                }
            });
        });
    });
}

/// The attachment points by name, the HUD points last; their numbers when
/// the avatar's definitions are not read yet.
fn point_choices(world: &World) -> Vec<(u8, String)> {
    let names = &world.avatar_lib.attach_names;
    let mut out: Vec<(u8, String)> = if names.is_empty() {
        (1..=55).map(|n| (n, n.to_string())).collect()
    } else {
        names.keys().map(|n| (*n, point_label(world, *n))).collect()
    };
    out.sort_by_cached_key(|(n, name)| (model::is_hud_point(*n), crate::natural_order::key(name), *n));
    out
}

/// The items a rule would also put in the category, kept out by the
/// categories chosen for them by hand: one row, each to confirm or to turn
/// down.
fn proposals(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, changes: &mut Vec<Change>, category: &str, m: &Members) {
    if m.proposed.is_empty() {
        return;
    }
    ui.add_space(10.0);
    heading(
        ui,
        p,
        "sparkles-filled",
        aurora_i18n::tr!("outfit-studio-category-proposed"),
        Some(m.proposed.len()),
    );
    ui.label(
        RichText::new(aurora_i18n::tr!("outfit-studio-category-proposed-tip"))
            .size(11.5)
            .color(p.muted),
    );
    ui.add_space(4.0);
    let (cols, side) = columns(ui.available_width(), PROPOSAL);
    let shown = m.proposed.len().min(cols);
    let items = m.proposed.iter().take(shown).map(|id| (*id, Tile::Proposed));
    tiles(ui, p, view, st, changes, category, items, cols, side, 1, 0);
    if m.proposed.len() > shown {
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-category-more", count = m.proposed.len() - shown))
                .size(11.5)
                .color(p.muted),
        );
    }
}

/// The pictures of what the category holds, those put there by hand first,
/// in as many rows as the pane has room for under the rest (one at least,
/// `MAX_ROWS` at most); past them, a last tile counts the others and opens
/// them in the wardrobe.
#[allow(clippy::too_many_arguments)]
fn item_grid(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    changes: &mut Vec<Change>,
    category: &str,
    m: &Members,
    pane: Rect,
) {
    heading(
        ui,
        p,
        "layout-grid-filled",
        aurora_i18n::tr!("outfit-studio-category-items"),
        Some(m.count()),
    );
    let width = ui.available_width();
    let total = m.count();
    if total == 0 {
        nothing_here(ui, p, st, view.data, category);
        return;
    }
    let (cols, side) = columns(width, (width / 7.0).clamp(PICTURE_MIN, PICTURE_MAX));
    let cell = side + NAME + GAP;
    // what the pane has left under the content above, scrolled or not
    let used = ui.cursor().top() - ui.min_rect().top();
    let fit = ((pane.height() - used - 8.0 + GAP) / cell).floor().max(1.0) as usize;
    let rows = fit.min(MAX_ROWS).min(total.div_ceil(cols));
    let room = rows * cols;
    let shown = if total > room { room - 1 } else { total };
    let items = m
        .chosen
        .iter()
        .map(|id| (*id, Tile::Chosen))
        .chain(m.by_rule.iter().map(|id| (*id, Tile::ByRule)))
        .take(shown);
    if tiles(ui, p, view, st, changes, category, items, cols, side, rows, total - shown) {
        show_in_wardrobe(st, category);
    }
}

/// The dashed box of a category that holds nothing yet. A category of the
/// user's offers to pick its items: the wardrobe shows every item, and the
/// footer says where its menu puts one here. A built-in one is filled by
/// its rules alone, so it says so.
fn nothing_here(ui: &mut egui::Ui, p: &Palette, st: &mut State, data: &Data, category: &str) {
    if !data.categories.iter().any(|c| c.id == category) {
        empty_box(
            ui,
            p,
            "layout-grid-filled",
            aurora_i18n::tr!("outfit-studio-category-no-items-built-in"),
            None,
            None,
        );
        return;
    }
    let pick = empty_box(
        ui,
        p,
        "layout-grid-filled",
        aurora_i18n::tr!("outfit-studio-category-no-items"),
        None,
        Some(("hanger-2-filled", aurora_i18n::tr!("outfit-studio-category-pick"))),
    );
    if pick {
        st.tab = 0;
        st.filter = Filter::default();
        st.search.clear();
        let text = aurora_i18n::tr!(
            "outfit-studio-category-pick-msg",
            menu = aurora_i18n::tr!("outfit-studio-categories"),
            name = category_label(data, category)
        );
        st.say(text, false);
    }
}

/// The dashed box of an empty section: its glyph, what is missing, a hint
/// under it, and the button (`action`: its icon and label) that fills it.
/// True when the button is clicked.
fn empty_box(ui: &mut egui::Ui, p: &Palette, icon: &str, text: &str, hint: Option<&str>, action: Option<(&str, &str)>) -> bool {
    let width = ui.available_width();
    let mut clicked = false;
    let frame = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(EMPTY_PAD_X, EMPTY_PAD_Y))
        .show(ui, |ui| {
            ui.set_width((width - 2.0 * f32::from(EMPTY_PAD_X)).max(1.0));
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                widgets::glyph(ui, icon, p.muted, 20.0);
                ui.label(RichText::new(text).size(12.5).color(p.ink));
                if let Some(hint) = hint {
                    ui.label(RichText::new(hint).size(11.5).color(p.muted));
                }
                if let Some((icon, label)) = action {
                    ui.add_space(4.0);
                    clicked = widgets::action_button(ui, p, icon, label, widgets::ActionKind::SoftAccent, Vec2::new(0.0, 28.0)).clicked();
                }
            });
        });
    widgets::dashed_outline(ui.painter(), frame.response.rect, p.muted_dim);
    clicked
}

/// The columns of a row `width` wide whose pictures come nearest to
/// `target`, and the side of each.
fn columns(width: f32, target: f32) -> (usize, f32) {
    let cols = (((width + GAP) / (target + GAP)).floor() as usize).max(1);
    let side = ((width - GAP * (cols as f32 - 1.0)) / cols as f32).floor().max(1.0);
    (cols, side)
}

/// Lays `items` out in `rows` rows of `cols` pictures `side` wide, then,
/// with `more` left, the tile that counts them; true when it is clicked.
#[allow(clippy::too_many_arguments)]
fn tiles(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    changes: &mut Vec<Change>,
    category: &str,
    items: impl Iterator<Item = (Uuid, Tile)>,
    cols: usize,
    side: f32,
    rows: usize,
    more: usize,
) -> bool {
    let width = ui.available_width();
    let height = rows as f32 * (side + NAME) + rows.saturating_sub(1) as f32 * GAP;
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let at = |n: usize| {
        Rect::from_min_size(
            area.min + Vec2::new((n % cols) as f32 * (side + GAP), (n / cols) as f32 * (side + NAME + GAP)),
            Vec2::new(side, side + NAME),
        )
    };
    let mut count = 0;
    for (n, (item, kind)) in items.enumerate() {
        if let Some(change) = tile(ui, p, view, st, at(n), category, item, kind) {
            changes.push(change);
        }
        count = n + 1;
    }
    more > 0 && more_tile(ui, p, at(count), category, more)
}

/// One item: its picture (the placeholder without one), its name under it,
/// a sparkle when a rule put it there; under the pointer (always, for a
/// proposal), the buttons that keep it in the category or take it out.
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, category: &str, item: Uuid, kind: Tile) -> Option<Change> {
    let pic = Rect::from_min_size(rect.min, Vec2::splat(rect.width()));
    let resp = ui.interact(
        rect,
        egui::Id::unique(("outfit_studio_category_tile", category, item)),
        Sense::hover(),
    );
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let name = view.name(item);
    match item_picture(st, view, item) {
        Some(t) => {
            paint_cover(ui, pic, t);
            extra_icons::corner(ui, p, view, item, pic, false);
        }
        None => placeholder::paint(ui, p, pic, &name, view.glyph(item, p)),
    }
    widgets::paint_elided(
        ui,
        &name,
        pos2(pic.left() + 2.0, pic.bottom() + NAME / 2.0 + 1.0),
        pic.width() - 4.0,
        egui::FontId::proportional(11.5),
        p.ink,
    );
    let pointer = ui.rect_contains_pointer(rect);
    if pointer {
        ui.painter().rect_stroke(
            pic,
            ui.visuals().widgets.inactive.corner_radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
    }
    if kind != Tile::Chosen {
        let center = pos2(pic.left() + 13.0, pic.top() + 13.0);
        ui.painter().circle_filled(center, 10.0, p.panel.gamma_multiply(0.9));
        paint_glyph(
            ui,
            "sparkles-filled",
            Rect::from_center_size(center, Vec2::splat(13.0)),
            p.violet_light,
        );
    }
    let note = match kind {
        Tile::Chosen => aurora_i18n::tr!("outfit-studio-category-by-hand"),
        Tile::ByRule => aurora_i18n::tr!("outfit-studio-category-by-rule"),
        Tile::Proposed => aurora_i18n::tr!("outfit-studio-category-proposed"),
    };
    resp.on_hover_text(format!("{name}\n{note}"));
    if kind != Tile::Proposed && !pointer {
        return None;
    }
    let out = Rect::from_min_size(pos2(pic.right() - 4.0 - BUTTON, pic.top() + 4.0), Vec2::splat(BUTTON));
    let keep = out.translate(Vec2::new(-(BUTTON + 4.0), 0.0));
    let (out_tip, keep_tip) = match kind {
        Tile::Chosen => (aurora_i18n::tr!("outfit-studio-category-take-out"), ""),
        Tile::ByRule => (
            aurora_i18n::tr!("outfit-studio-category-decline"),
            aurora_i18n::tr!("outfit-studio-category-keep"),
        ),
        Tile::Proposed => (
            aurora_i18n::tr!("outfit-studio-category-decline"),
            aurora_i18n::tr!("outfit-studio-category-add-too"),
        ),
    };
    let mut change = None;
    if kind != Tile::Chosen
        && mini_button(
            ui,
            p,
            keep,
            egui::Id::unique(("outfit_studio_category_keep", category, item)),
            "check",
            keep_tip,
        )
    {
        change = Some(Change::Member(item, category.to_string(), true));
    }
    if mini_button(
        ui,
        p,
        out,
        egui::Id::unique(("outfit_studio_category_out", category, item)),
        "x",
        out_tip,
    ) {
        change = Some(Change::Member(item, category.to_string(), false));
    }
    change
}

/// A small square button laid over a picture, readable on any picture: the
/// panel's face, the accent's under the pointer.
fn mini_button(ui: &mut egui::Ui, p: &Palette, rect: Rect, id: egui::Id, icon: &str, tip: &str) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = resp.hovered();
    let face = if hovered { p.violet } else { p.panel.gamma_multiply(0.92) };
    ui.painter().rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, face);
    paint_glyph(ui, icon, rect.shrink(5.0), if hovered { p.on_accent } else { p.ink });
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The last tile of the pictures: how many more the category holds; a click
/// shows them all in the wardrobe.
fn more_tile(ui: &mut egui::Ui, p: &Palette, rect: Rect, category: &str, count: usize) -> bool {
    let pic = Rect::from_min_size(rect.min, Vec2::splat(rect.width()));
    let resp = ui.interact(pic, egui::Id::unique(("outfit_studio_category_more", category)), Sense::click());
    let face = if resp.hovered() { p.raised } else { p.field };
    let painter = ui.painter_at(pic);
    painter.rect_filled(pic, ui.visuals().widgets.inactive.corner_radius, face);
    painter.text(
        pic.center() - Vec2::new(0.0, 8.0),
        egui::Align2::CENTER_CENTER,
        format!("+{count}"),
        egui::FontId::proportional(22.0),
        p.ink,
    );
    painter.text(
        pic.center() + Vec2::new(0.0, 16.0),
        egui::Align2::CENTER_CENTER,
        aurora_i18n::tr!("outfit-studio-category-show-all"),
        egui::FontId::proportional(11.5),
        p.muted,
    );
    resp.on_hover_text(aurora_i18n::tr!("outfit-studio-category-wardrobe-tip"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// The Items tab, filtered on the category, the search cleared.
fn show_in_wardrobe(st: &mut State, category: &str) {
    st.filter = Filter::category(category.to_string());
    st.search.clear();
    st.tab = 0;
}

/// A section's title: its icon, its name and, when given, how many it holds.
fn heading(ui: &mut egui::Ui, p: &Palette, icon: &str, title: &str, count: Option<usize>) {
    ui.horizontal(|ui| {
        widgets::glyph(ui, icon, p.violet_light, 17.0);
        ui.label(RichText::new(title).size(13.0).strong().color(p.ink));
        if let Some(n) = count {
            ui.label(RichText::new(n.to_string()).size(12.0).color(p.muted));
        }
    });
    ui.add_space(2.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_built_in_categories_fold_but_never_the_chosen_one() {
        let held = |n: u128| Members {
            by_rule: vec![Uuid::from_u128(n)],
            ..Default::default()
        };
        let proposed = Members {
            proposed: vec![Uuid::from_u128(9)],
            ..Default::default()
        };
        let mut members: BTreeMap<CategoryId, Members> = BTreeMap::new();
        let all = vec!["tops", "bottoms", "gloves", "shoes"];
        let split = |members: &BTreeMap<CategoryId, Members>, chosen, unfolded| held_and_empty(all.clone(), members, chosen, unfolded);
        assert_eq!(split(&members, None, false).1, Vec::<&str>::new(), "not sorted yet: nothing folds");
        members.insert("tops".to_string(), held(1));
        members.insert("shoes".to_string(), proposed);
        assert_eq!(split(&members, None, false), (vec!["tops", "shoes"], vec!["bottoms", "gloves"]));
        assert_eq!(
            split(&members, Some("gloves"), false),
            (vec!["tops", "gloves", "shoes"], vec!["bottoms"])
        );
        assert_eq!(
            split(&members, Some("gloves"), true),
            (vec!["tops", "shoes"], vec!["bottoms", "gloves"]),
            "a click among the unfolded ones moves no row"
        );
    }

    #[test]
    fn the_built_in_categories_take_two_columns_only_when_one_is_too_low() {
        // about the tab's height in the least window and in a small one
        let every = model::BUILTIN_CATEGORIES.len();
        assert!(list_height(3, every, true) > 420.0);
        assert!(list_height(3, 8, true) < 560.0, "the ones that hold something fit in one");
    }
}
