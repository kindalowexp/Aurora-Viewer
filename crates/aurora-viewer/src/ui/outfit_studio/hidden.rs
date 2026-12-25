//! What the user hid from the Studio (`world::outfit_studio::hidden`),
//! Aurora's own, two ways a card's menu offers side by side: the card alone
//! ("Hide this card"), with every item it stands for, for one thing never
//! worn; or the whole folder it is in, named, with all its subfolders, for
//! a folder full of them (furniture, a store's boxes). The inventory's
//! folder menu does the second for any folder of the user's own. The
//! Studio's settings menu opens the list of both, where each comes back
//! with one click.

use super::product::{self, Slot};
use super::*;
use crate::world::outfit_studio::hidden as rule;
use crate::world::outfit_studio::variants::{Group, Groups, items_of};

/// A line of the list: a folder's name over its parents, a card's over its
/// folder.
const ROW_H: f32 = 40.0;
/// The button at the end of a line.
const ROW_BUTTON: Vec2 = Vec2::new(132.0, 26.0);
/// The list scrolls past this height.
const LIST_MAX: f32 = 320.0;
/// A folder's name longer than this is cut in a menu row.
const MENU_NAME_CHARS: usize = 28;
/// A whole folder hidden, beside the eye of a card hidden alone.
const FOLDER_ICON: &str = "archive-filled";
const CARD_ICON: &str = "layout-cards-filled";

/// The Studio settings menu's row (`settings::menu`): how many folders and
/// cards are hidden; it opens their list (`dialog`), which says how to hide
/// one while there is none.
pub(super) fn settings(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, _out: &mut Out) {
    let count = view.data.hidden_folders.len() + view.data.hidden_cards.len();
    if menu::item(ui, p, "eye-off", &aurora_i18n::tr!("outfit-studio-hidden-list", count = count)) {
        st.hidden_list = true;
    }
}

/// The rows of an item's menu (`menus::item`): its card alone
/// (`card_row`), then its whole folder (`folder_row`).
pub(super) fn item_row(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid) {
    card_row(ui, p, view, out, id);
    folder_row(ui, p, view, out, id);
}

/// "Hide this card": the card leaves the wardrobe with its versions and
/// what goes on with them (`card_items`), the rest of its folder staying. A
/// hidden card's pieces still show on the look while worn: there the row
/// shows the card again.
fn card_row(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid) {
    if view.data.card_hidden(id) {
        if menu::item(ui, p, "eye-filled", aurora_i18n::tr!("outfit-studio-hidden-card-show")) {
            let name = super::variants::card_name(view, id);
            out.edits.push(Edit::ShowCard(id));
            out.message = Some((aurora_i18n::tr!("outfit-studio-hidden-card-msg-shown", name = name), false));
        }
        return;
    }
    if menu::item_tip(
        ui,
        p,
        "eye-off",
        aurora_i18n::tr!("outfit-studio-hidden-card-hide"),
        true,
        aurora_i18n::tr!("outfit-studio-hidden-card-hide-tip"),
    ) {
        let name = super::variants::card_name(view, id);
        let items = if view.data.view.separate_variants {
            vec![id]
        } else {
            card_items(&view.world.outfit_studio.variants_ready(view.inv()), id)
        };
        out.edits.push(Edit::HideCard(items));
        out.message = Some((aurora_i18n::tr!("outfit-studio-hidden-card-msg-hidden", name = name), false));
    }
}

/// The items the card that shows `id` stands for, `id` first: every one of
/// a product's, or those of an extra on the extra's own card (a hat); a HUD
/// or an alpha listed alone goes alone.
fn card_items(groups: &Groups, id: Uuid) -> Vec<Uuid> {
    match groups.card_of(id) {
        Some(group) => items_on(groups.all(), group, id),
        None => vec![id],
    }
}

/// `card_items` on the card `group` of `all`. A HUD or an alpha another
/// product's card has too stays with that one.
fn items_on(all: &[Group], group: &Group, id: Uuid) -> Vec<Uuid> {
    let items = match product::role(group, id).map(|role| product::slot(group, role)) {
        Some(Slot::Card) => items_of(group),
        Some(Slot::Alone(at)) => group
            .extras
            .get(at)
            .map(|extra| items_of(&product::extra_card(group, extra)))
            .unwrap_or_default(),
        Some(Slot::Piece) | None => Vec::new(),
    };
    let shared = |piece: &Uuid| {
        all.iter()
            .filter(|other| !other.alone && !std::ptr::eq(*other, group))
            .any(|other| other.huds.contains(piece) || other.alphas.contains(piece))
    };
    let mut out = vec![id];
    for item in items {
        let goes_along = group.huds.contains(&item) || group.alphas.contains(&item);
        if !out.contains(&item) && !(goes_along && shared(&item)) {
            out.push(item);
        }
    }
    out
}

/// "Hide the whole folder “Furniture”" for the folder the item is in. An
/// item a hidden folder holds still shows on the look while it is worn: for
/// it, the row shows that folder again. Greyed, with why, for an item loose
/// in one of the inventory's own folders (Objects, Clothing), which cannot
/// be hidden (`rule::can_hide`).
fn folder_row(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid) {
    let inv = view.inv();
    if let Some(folder) = rule::hidden_by(inv, id, &view.data.hidden_folders) {
        let name = view.name(folder);
        let label = aurora_i18n::tr!("outfit-studio-hidden-show-folder", folder = short(&name));
        if menu::item(ui, p, "eye-filled", &label) {
            out.edits.push(Edit::HiddenFolder(folder, false));
            out.message = Some((aurora_i18n::tr!("outfit-studio-hidden-msg-shown", folder = name), false));
        }
        return;
    }
    let Some(folder) = inv.items.get(&id).map(|it| it.parent) else {
        return;
    };
    if rule::can_hide(inv, folder) {
        let name = view.name(folder);
        let label = aurora_i18n::tr!("outfit-studio-hidden-whole-folder", folder = short(&name));
        let tip = aurora_i18n::tr!("outfit-studio-hidden-whole-folder-tip");
        if menu::item_tip(ui, p, FOLDER_ICON, &label, true, tip) {
            out.edits.push(Edit::HiddenFolder(folder, true));
            out.message = Some((aurora_i18n::tr!("outfit-studio-hidden-msg-hidden", folder = name), false));
        }
    } else {
        menu::item_tip(
            ui,
            p,
            FOLDER_ICON,
            aurora_i18n::tr!("outfit-studio-hidden-hide-own-folder"),
            false,
            aurora_i18n::tr!("outfit-studio-hidden-system-tip"),
        );
    }
}

/// A folder's name cut for a menu row, which would otherwise grow as wide
/// as the name.
fn short(name: &str) -> String {
    if name.chars().count() <= MENU_NAME_CHARS {
        return name.to_owned();
    }
    let cut: String = name.chars().take(MENU_NAME_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// What the button of a line brings back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Back {
    Folder(Uuid),
    /// A hidden card, by its first item.
    Card(Uuid),
}

impl Back {
    fn edit(self) -> Edit {
        match self {
            Back::Folder(folder) => Edit::HiddenFolder(folder, false),
            Back::Card(item) => Edit::ShowCard(item),
        }
    }

    fn message(self, name: &str) -> String {
        match self {
            Back::Folder(_) => aurora_i18n::tr!("outfit-studio-hidden-msg-shown", folder = name),
            Back::Card(_) => aurora_i18n::tr!("outfit-studio-hidden-card-msg-shown", name = name),
        }
    }
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    back: Back,
    /// None for what the inventory does not hold (deleted, or not loaded
    /// yet).
    name: Option<String>,
    /// Under the name: the folders it is in.
    path: Vec<String>,
    /// How many items a card stands for, when more than one.
    pieces: Option<usize>,
}

/// The hidden cards as the list shows them, by name, the missing ones
/// last; each named as its card is, over the folder of the first item the
/// inventory holds.
fn card_lines(inv: &Inventory, groups: Option<&Groups>, cards: &[Vec<Uuid>]) -> Vec<Line> {
    let mut lines: Vec<Line> = cards
        .iter()
        .filter_map(|card| {
            let back = Back::Card(*card.first()?);
            let held = card.iter().find_map(|id| inv.items.get(id));
            Some(Line {
                back,
                name: held.map(|it| {
                    groups
                        .and_then(|groups| title(groups, it.id))
                        .unwrap_or_else(|| it.name.trim().to_owned())
                }),
                path: held
                    .and_then(|it| inv.folders.get(&it.parent))
                    .map(|f| f.info.name.clone())
                    .into_iter()
                    .collect(),
                pieces: (card.len() > 1).then_some(card.len()),
            })
        })
        .collect();
    lines.sort_by(|a, b| match (&a.name, &b.name) {
        (Some(x), Some(y)) => crate::natural_order::cmp_folded(x, y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    lines
}

/// The name of the card that shows `id`, as `variants::card_name` gives it;
/// none for an item named by itself.
fn title(groups: &Groups, id: Uuid) -> Option<String> {
    let group = groups.card_of(id)?;
    match product::slot(group, product::role(group, id)?) {
        Slot::Card => group.title.clone(),
        Slot::Alone(_) => groups.of(id).filter(|own| own.alone).and_then(|own| own.title.clone()),
        Slot::Piece => None,
    }
}

/// The hidden folders as the list shows them (`rule::listed`).
fn folder_lines(inv: &Inventory, data: &Data) -> Vec<Line> {
    rule::listed(inv, &data.hidden_folders)
        .into_iter()
        .map(|folder| Line {
            back: Back::Folder(folder.folder),
            name: folder.name,
            path: folder.path,
            pieces: None,
        })
        .collect()
}

/// The list of what is hidden, over the window, opened from the settings
/// menu (`State::hidden_list`): the cards, then the folders over their
/// parents, each with Show again; one the inventory no longer holds (or has
/// not loaded yet) as missing, which Remove takes off the list. With
/// nothing hidden, it says how to hide something. Waits while the Studio's
/// file is read.
pub(super) fn dialog(ctx: &egui::Context, p: &Palette, world: &World, data: Option<&Data>, st: &mut State, out: &mut Out) {
    if !st.hidden_list {
        return;
    }
    let Some(data) = data else {
        return;
    };
    let inv = &world.inventory;
    let groups = (!data.view.separate_variants && !data.hidden_cards.is_empty()).then(|| world.outfit_studio.variants(inv));
    let cards = card_lines(inv, groups.as_deref(), &data.hidden_cards);
    let folders = folder_lines(inv, data);
    let size = Vec2::new(0.0, 26.0);
    let mut close = false;
    let response = widgets::Modal::new(egui::Id::unique("outfit_studio_hidden_folders")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-hidden-list-title"))
                .size(17.0)
                .color(p.ink),
        );
        ui.add_space(4.0);
        ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-hidden-list-intro")).color(p.muted));
        ui.add_space(10.0);
        if cards.is_empty() && folders.is_empty() {
            widgets::notice(ui, p, widgets::NoticeKind::Question, |ui| {
                ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-hidden-list-empty")).color(p.ink));
            });
        } else {
            crate::ui::scroll_area::ScrollArea::vertical()
                .id_salt("outfit_studio_hidden_list")
                .max_height(LIST_MAX)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (label, lines) in [
                        (aurora_i18n::tr!("outfit-studio-hidden-list-cards"), &cards),
                        (aurora_i18n::tr!("outfit-studio-hidden-list-folders"), &folders),
                    ] {
                        if lines.is_empty() {
                            continue;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("{label} · {}", lines.len())).size(12.0).color(p.muted));
                        for line in lines {
                            row(ui, p, line, out);
                        }
                    }
                });
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if widgets::action_button(ui, p, "check", aurora_i18n::tr!("common-close"), widgets::ActionKind::Primary, size).clicked() {
                close = true;
            }
            if cards.len() + folders.len() > 1
                && widgets::action_button(
                    ui,
                    p,
                    "eye-filled",
                    aurora_i18n::tr!("outfit-studio-hidden-show-all"),
                    widgets::ActionKind::Flat,
                    size,
                )
                .clicked()
            {
                out.edits.extend(cards.iter().chain(&folders).map(|line| line.back.edit()));
                out.message = Some((aurora_i18n::tr!("outfit-studio-hidden-list-msg-all-shown").to_string(), false));
            }
        });
    });
    if close || response.should_close() {
        st.hidden_list = false;
    }
}

/// One hidden folder or card: its icon, its name over the names of the
/// folders it is in (the whole way on hover), and Show again; for a missing
/// one, a muted line that says so, and Remove.
fn row(ui: &mut egui::Ui, p: &Palette, line: &Line, out: &mut Out) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::hover());
    let missing = line.name.is_none();
    let folder = matches!(line.back, Back::Folder(_));
    let name = line.name.clone().unwrap_or_else(|| {
        if folder {
            aurora_i18n::tr!("outfit-studio-hidden-missing").to_string()
        } else {
            aurora_i18n::tr!("outfit-studio-hidden-card-missing").to_string()
        }
    });
    let mut detail = if missing {
        aurora_i18n::tr!("outfit-studio-hidden-missing-detail").to_string()
    } else {
        line.path.join(" › ")
    };
    if let Some(count) = line.pieces.filter(|_| !missing) {
        let pieces = aurora_i18n::tr!("outfit-studio-hidden-card-pieces", count = count);
        detail = if detail.is_empty() {
            pieces
        } else {
            format!("{pieces} · {detail}")
        };
    }
    let button = Rect::from_min_size(
        pos2(rect.right() - 6.0 - ROW_BUTTON.x, rect.center().y - ROW_BUTTON.y / 2.0),
        ROW_BUTTON,
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if resp.hovered() {
            painter.rect_filled(rect, ui.visuals().window_corner_radius, p.raised);
        }
        let (icon, tint) = match (missing, folder) {
            (true, _) => ("help-circle-filled", p.muted),
            (false, true) => ("folder-filled", p.violet_light),
            (false, false) => (CARD_ICON, p.violet_light),
        };
        widgets::paint_glyph(painter, icon, pos2(rect.left() + 16.0, rect.center().y), 18.0, tint);
        let left = rect.left() + 34.0;
        let width = (button.left() - 10.0 - left).max(0.0);
        let named = widgets::elided_galley(ui, RichText::new(&name).font(egui::FontId::proportional(13.5)).color(p.ink), width);
        if detail.is_empty() {
            widgets::paint_row_text(painter, named, left, rect.center().y, if missing { p.muted } else { p.ink });
        } else {
            let under = widgets::elided_galley(
                ui,
                RichText::new(&detail).font(egui::FontId::proportional(11.5)).color(p.muted),
                width,
            );
            widgets::paint_row_text(painter, named, left, rect.center().y - 8.0, if missing { p.muted } else { p.ink });
            widgets::paint_row_text(painter, under, left, rect.center().y + 9.0, p.muted);
        }
    }
    // the whole way to it, which the line may cut
    if !missing && resp.hover_pos().is_some_and(|at| at.x < button.left()) {
        let way = line
            .path
            .iter()
            .chain(std::iter::once(&name))
            .cloned()
            .collect::<Vec<_>>()
            .join(" › ");
        resp.on_hover_text(way);
    }
    let (icon, label) = if missing {
        ("x", aurora_i18n::tr!("outfit-studio-hidden-remove"))
    } else {
        ("eye-filled", aurora_i18n::tr!("outfit-studio-hidden-show"))
    };
    let clicked = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(button)
                .id_salt(("outfit_studio_hidden_row", line.back)),
            |ui| widgets::action_button(ui, p, icon, label, widgets::ActionKind::Flat, button.size()),
        )
        .inner
        .clicked();
    if clicked {
        out.edits.push(line.back.edit());
        if !missing {
            out.message = Some((line.back.message(&name), false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use crate::world::outfit_studio::variants::Extra;
    use aurora_net::inventory::{InvFolder, InvItem};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32, name: &str) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: name.into(),
                    type_default: kind,
                    ..Default::default()
                },
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library: false,
            },
        );
        if let Some(p) = inv.folders.get_mut(&id(parent)) {
            p.children.push(id(n));
        }
    }

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, flags: u32) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type,
                flags,
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    #[test]
    fn the_wardrobe_leaves_out_hidden_folders_and_still_the_library_and_the_trash() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, 6, "Objects");
        folder(&mut inv, 3, 1, FT_TRASH, "Trash");
        folder(&mut inv, 10, 2, -1, "Furniture");
        folder(&mut inv, 11, 10, -1, "Chairs");
        folder(&mut inv, 20, 2, -1, "Kira Outfit");
        folder(&mut inv, 30, 3, -1, "Thrown away");
        folder(&mut inv, 50, 0, -1, "Library Clothing");
        if let Some(f) = inv.folders.get_mut(&id(50)) {
            f.library = true;
        }
        item(&mut inv, 100, 10, "Sofa", model::AT_OBJECT, 0);
        item(&mut inv, 110, 11, "Armchair", model::AT_OBJECT, 0);
        item(&mut inv, 200, 20, "Kira Top", model::AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 300, 3, "Old Hat", model::AT_OBJECT, 2);
        item(&mut inv, 310, 30, "Old Boots", model::AT_OBJECT, 7);
        item(&mut inv, 500, 50, "Library Shirt", model::AT_CLOTHING, u32::from(wt::SHIRT));
        let st = State::default();
        let worn: HashSet<Uuid> = HashSet::new();
        let points: HashMap<Uuid, u8> = HashMap::new();
        let list = |data: &Data| wardrobe_items(&inv, data, &st, &worn, &points);
        let mut data = Data::default();
        // the sofa and the armchair would also be skipped as furniture
        // (`furniture`): this test is about the folders alone
        data.view.show_furniture = true;
        assert_eq!(list(&data), ids(&[110, 200, 100]), "nothing hidden: the Library and the Trash only");
        data.set_folder_hidden(id(10), true);
        assert_eq!(list(&data), ids(&[200]), "the furniture and its chairs are gone");
        data.set_folder_hidden(id(10), false);
        assert_eq!(list(&data), ids(&[110, 200, 100]), "shown again");
        // hiding a folder of the Trash or the Library shows nothing of them
        data.set_folder_hidden(id(30), true);
        data.set_folder_hidden(id(50), true);
        assert_eq!(list(&data), ids(&[110, 200, 100]));
        data.set_folder_hidden(id(30), false);
        data.set_folder_hidden(id(50), false);
        assert_eq!(list(&data), ids(&[110, 200, 100]), "the Trash rule is unchanged");
    }

    #[test]
    fn a_hidden_card_leaves_the_wardrobe_and_its_folder_stays() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, 6, "Objects");
        folder(&mut inv, 20, 2, -1, "Kira Outfit");
        item(&mut inv, 200, 20, "Kira Top", model::AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 201, 20, "Kira Top V2", model::AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 202, 20, "Kira Vest", model::AT_CLOTHING, u32::from(wt::SHIRT));
        let st = State::default();
        let worn: HashSet<Uuid> = [id(200)].into_iter().collect();
        let points: HashMap<Uuid, u8> = HashMap::new();
        let list = |data: &Data| wardrobe_items(&inv, data, &st, &worn, &points);
        let mut data = Data::default();
        assert_eq!(list(&data), ids(&[200, 201, 202]));
        data.hide_card(&ids(&[200, 201]));
        assert_eq!(list(&data), ids(&[202]), "both versions are gone, worn or not");
        let lines = card_lines(&inv, None, &data.hidden_cards);
        assert_eq!(
            lines,
            vec![Line {
                back: Back::Card(id(200)),
                name: Some("Kira Top".into()),
                path: vec!["Kira Outfit".into()],
                pieces: Some(2),
            }]
        );
        data.show_card(id(200));
        assert_eq!(list(&data), ids(&[200, 201, 202]), "shown again");
        // a card the inventory lost is listed last, to be taken off
        data.hide_card(&ids(&[999]));
        data.hide_card(&ids(&[202]));
        let lines = card_lines(&inv, None, &data.hidden_cards);
        assert_eq!(lines[0].name.as_deref(), Some("Kira Vest"));
        assert_eq!((lines[1].back, lines[1].name.clone()), (Back::Card(id(999)), None));
    }

    #[test]
    fn hiding_a_card_takes_every_item_it_stands_for() {
        let hair = Group {
            members: ids(&[1, 2]),
            extras: vec![
                Extra {
                    members: ids(&[3]),
                    ..Default::default()
                },
                Extra {
                    alone: true,
                    members: ids(&[4, 5]),
                    huds: ids(&[6]),
                    ..Default::default()
                },
            ],
            huds: ids(&[7, 8]),
            copies: vec![(id(1), ids(&[9]))],
            ..Default::default()
        };
        // another product's card with one of its HUDs
        let top = Group {
            members: ids(&[20]),
            huds: ids(&[8]),
            ..Default::default()
        };
        let all = [hair, top];
        let sorted = |of: usize, n: u128| {
            let mut items = items_on(&all, &all[of], id(n));
            assert_eq!(items.first(), Some(&id(n)), "the piece the card shows first");
            items.sort();
            items
        };
        assert_eq!(sorted(0, 2), ids(&[1, 2, 3, 4, 5, 6, 7, 9]), "all but the other card's HUD");
        assert_eq!(sorted(0, 5), ids(&[4, 5, 6]), "the hat's own card leaves the hair");
        assert_eq!(sorted(0, 7), ids(&[7]), "a HUD listed alone goes alone");
        assert_eq!(sorted(1, 20), ids(&[20]));
    }

    #[test]
    fn a_long_folder_name_is_cut_for_the_menu() {
        assert_eq!(short("Furniture"), "Furniture");
        let long = "My very long furniture folder from a store";
        let cut = short(long);
        assert!(cut.ends_with('…'), "{cut}");
        assert!(cut.chars().count() <= MENU_NAME_CHARS, "{cut}");
        assert!(long.starts_with(cut.trim_end_matches('…')));
    }

    #[test]
    fn every_icon_of_the_menus_and_the_list_is_embedded() {
        for icon in [
            "eye-off",
            "eye-filled",
            FOLDER_ICON,
            CARD_ICON,
            "folder-filled",
            "help-circle-filled",
            "check",
            "x",
        ] {
            assert!(crate::ui::icons::embedded(icon), "{icon}");
        }
    }
}
