//! The menu of an item in the Outfit Studio (Aurora's own), on a wardrobe
//! card, a picture of the look, an opened place or a piece of "Goes with
//! it", its rows in the order a choice is made: first what the item can do
//! now (wear it, wear it beside what its place holds, take it off); then
//! where it goes (every place of the look and the user's own places, each
//! with its icon, the one it shows on checked) and its categories; whether
//! it is a favourite; its picture; last the inventory. A row that cannot be
//! used now stays where it is, greyed, its tooltip saying why, so that the
//! menu keeps its shape from one item to the next.

use super::*;

/// The menu of the item `id` on `resp`. What its rows read (the item's
/// place, its own place, its rules) is worked out only while it is open:
/// every card and picture in sight asks for its menu each frame. Only what
/// the Studio can wear has one (`studio_inv::item_info`'s kinds).
pub(super) fn item(resp: &egui::Response, p: &Palette, view: &View, out: &mut Out, id: Uuid) {
    let wearable = view
        .inv()
        .items
        .get(&id)
        .is_some_and(|it| matches!(it.asset_type, model::AT_CLOTHING | model::AT_OBJECT | model::AT_BODYPART));
    if !wearable {
        return;
    }
    menu::context_menu(resp, p, |ui| rows(ui, p, view, out, id, resp.rect));
}

/// The rows of the menu of the item `id`, shown at `anchor`.
pub(super) fn rows(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid, anchor: Rect) {
    let Some(info) = view.info(id) else {
        return;
    };
    let point = view.points.get(&id).copied();
    let (place, _) = board::place_of(view.data, &info, point);
    let own = board::own_place(view.data, &info, point);
    if wear_rows(ui, p, view, out, &info, place, own.as_ref()) {
        menu::separator(ui, p);
    }
    super::variants::menu_rows(ui, p, view, out, id, anchor);
    super::my_versions::menu_rows(ui, p, view, out, id, place, anchor);
    place_menu(ui, p, view, out, &info, place, own.as_ref());
    categories_menu(ui, p, view.data, out, id);
    super::look_edit::add_menu(ui, p, view, out, id);
    super::furniture::menu_row(ui, p, view, out, id);
    let favorite = view.data.items.get(&id).is_some_and(|m| m.favorite);
    if menu::check(ui, p, "star-filled", aurora_i18n::tr!("outfit-studio-favorite"), favorite, true) {
        out.edits.push(Edit::Favorite(id, !favorite));
    }
    menu::separator(ui, p);
    photo_rows(ui, p, view, out, id, place);
    super::tools::menu_row(ui, p, view, out, id, place);
    menu::separator(ui, p);
    super::hidden::item_row(ui, p, view, out, id);
    copy_name_row(ui, p, view, out, id);
    if menu::item(ui, p, "folder-filled", aurora_i18n::tr!("outfit-studio-show-original")) {
        out.requests.push(Request::Plain(Action::ShowOriginal(id)));
    }
}

/// "Copy name": the item's name on the clipboard, to look it up in the
/// inventory or a store, the line under the board saying so. A name is no
/// asset id: every item may give it, whatever its rights. The one row
/// serves every item's menu (a wardrobe card, a picture of the look, an
/// opened place, an opened look's piece), all of them `item`.
fn copy_name_row(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid) {
    let name = view.name_ref(id).trim();
    if menu::item_if(ui, p, "copy-filled", aurora_i18n::tr!("outfit-studio-copy-name"), !name.is_empty()) {
        ui.ctx().copy_text(name.to_owned());
        out.message = Some((aurora_i18n::tr!("outfit-studio-copy-name-done", name = name), false));
    }
}

/// Wear, or Take off: what a click on the card or a drop on its place
/// would do; then the other way, as Shift on a drop, only where adding and
/// swapping differ (`model::clash::add_differs`): Wear and keep what the
/// place holds, with the icon of the looks' own Add, or under Always add
/// Wear and replace (`clash::other_way`). True when a row was drawn, for
/// the line under them: a worn body part is swapped, never taken off, and
/// the viewer's bridge stays on.
fn wear_rows(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, info: &ItemInfo, place: Place, own: Option<&CategoryId>) -> bool {
    let id = info.id;
    if view.worn_set.contains(&id) {
        if info.is_bodypart() || view.pinned.contains(&id) {
            return false;
        }
        if menu::item(ui, p, "circle-x-filled", aurora_i18n::tr!("outfit-studio-take-off")) {
            act(view, out, Carried::Item(id), None, false);
        }
        return true;
    }
    let spot = own.cloned().map_or(Spot::Place(place), Spot::Own);
    // a product's card goes on whole, as a click wears it (`variants::wear_row`)
    if menu::item(ui, p, "shirt-filled", aurora_i18n::tr!("outfit-studio-wear"))
        && !super::variants::wear_row(ui.ctx(), view, out, id, false)
    {
        act(view, out, Carried::Item(id), Some(spot.clone()), false);
    }
    if own.is_none() && model::clash::add_differs(place, info) {
        let (icon, label) = clash::other_way(view, place);
        if menu::item(ui, p, icon, label) && !super::variants::wear_row(ui.ctx(), view, out, id, true) {
            act(view, out, Carried::Item(id), Some(spot), true);
        }
    }
    true
}

/// "Move to place": Automatic (its kind and the rules choose), every place
/// of the look in the wardrobe's order, then the user's categories shown
/// as places of their own, the one the item shows on now checked; the line
/// under the board says where it went. Greyed for a body part, an alpha
/// layer or a HUD, whose kind fixes the place (`board::place_of` reads no
/// choice for them).
fn place_menu(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, info: &ItemInfo, place: Place, own: Option<&CategoryId>) {
    let id = info.id;
    let data = view.data;
    let label = aurora_i18n::tr!("outfit-studio-move-to-place");
    // a HUD guessed from its name can still be moved by hand
    let sure = || board::place_of(data, info, view.points.get(&id).copied()).1;
    if info.is_bodypart() || (!place.on_board() && sure() == board::Sure::Fixed) {
        menu::submenu_heading(ui, p, "layout-grid-filled", label, false, |_| {})
            .on_hover_text(aurora_i18n::tr!("outfit-studio-move-fixed-tip"));
        return;
    }
    // the user's own places the item was put in by hand: `board::own_place`
    // shows it on the first of them, so a move leaves all the others
    let own_by_hand: Vec<CategoryId> = data
        .items
        .get(&id)
        .map(|m| {
            data.categories
                .iter()
                .filter(|c| c.place && m.categories.contains(&c.id))
                .map(|c| c.id.clone())
                .collect()
        })
        .unwrap_or_default();
    let moved = |out: &mut Out, to: String| {
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-moved", name = view.name(id), place = to), false));
    };
    menu::submenu(ui, p, "layout-grid-filled", label, true, |ui| {
        let chosen = data.items.get(&id).and_then(|m| m.place);
        if menu::check(
            ui,
            p,
            "sparkles-filled",
            aurora_i18n::tr!("outfit-studio-belongs-auto"),
            chosen.is_none() && own.is_none(),
            true,
        ) {
            out.edits.push(Edit::Place(id, None));
            // out of the own place a rule gave it too: turned down, the
            // rule no longer proposes it (`Data::set_category`)
            let ruled = own.filter(|c| !own_by_hand.contains(*c));
            for c in own_by_hand.iter().chain(ruled) {
                out.edits.push(Edit::Category(id, c.clone(), false));
            }
        }
        menu::separator(ui, p);
        for target in Place::ALL.into_iter().filter(|t| t.on_board()) {
            if menu::check(
                ui,
                p,
                place_icon(target),
                &place_label(target),
                own.is_none() && place == target,
                true,
            ) {
                out.edits.push(Edit::Place(id, Some(target)));
                moved(out, place_label(target));
            }
        }
        let mut own_places = data.categories.iter().filter(|c| c.place).peekable();
        if own_places.peek().is_some() {
            menu::separator(ui, p);
        }
        for c in own_places {
            let name = category_label(data, &c.id);
            if menu::check(ui, p, spot_icon(&Spot::Own(c.id.clone())), &name, own == Some(&c.id), true) {
                out.edits.push(Edit::Place(id, None));
                for old in own_by_hand.iter().filter(|old| **old != c.id) {
                    out.edits.push(Edit::Category(id, old.clone(), false));
                }
                out.edits.push(Edit::Category(id, c.id.clone(), true));
                moved(out, name);
            }
        }
    });
}

/// The user's categories, those the item was put in checked; greyed, with
/// where to make one, while there is none.
fn categories_menu(ui: &mut egui::Ui, p: &Palette, data: &Data, out: &mut Out, id: Uuid) {
    let label = aurora_i18n::tr!("outfit-studio-categories");
    if data.categories.is_empty() {
        menu::submenu_heading(ui, p, "tag-filled", label, false, |_| {})
            .on_hover_text(aurora_i18n::tr!("outfit-studio-menu-no-categories-tip"));
        return;
    }
    menu::submenu(ui, p, "tag-filled", label, true, |ui| {
        let meta = data.items.get(&id);
        for c in &data.categories {
            let on = meta.is_some_and(|m| m.categories.contains(&c.id));
            if menu::check(ui, p, "tag-filled", &category_label(data, &c.id), on, true) {
                out.edits.push(Edit::Category(id, c.id.clone(), !on));
            }
        }
    });
}

/// Take a picture of it on me, greyed with why while the item is not worn
/// or a picture is being taken; Remove my picture once it has one.
pub(super) fn photo_rows(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid, place: Place) {
    let worn = view.worn_set.contains(&id);
    let why = if view.pics.photo_busy {
        aurora_i18n::tr!("outfit-studio-photo-taking")
    } else if !worn {
        aurora_i18n::tr!("outfit-studio-photo-wear-first")
    } else {
        ""
    };
    if menu::item_tip(
        ui,
        p,
        "camera-filled",
        aurora_i18n::tr!("outfit-studio-photo"),
        worn && !view.pics.photo_busy,
        why,
    ) {
        out.requests.push(Request::Photo { item: id, place });
    }
    if (view.pics.on_disk.contains(&id) || view.pics.photos.contains_key(&id))
        && menu::item(ui, p, "trash-filled", aurora_i18n::tr!("outfit-studio-photo-forget"))
    {
        out.requests.push(Request::ForgetPhoto(id));
    }
}
