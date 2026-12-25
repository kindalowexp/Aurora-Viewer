//! "Skip furniture by itself" in the Studio's window (Aurora's own): the
//! wardrobe leaves out the objects that look like furniture
//! (`world::outfit_studio::furniture`), the quick filter "Probably
//! furniture" shows only them, "This is wearable" in an item's menu brings
//! one back for good, and a row of the Studio's settings menu turns the
//! guess off. The hidden folders stay the sure way to leave out a whole
//! furniture folder; the two work side by side.

use super::filter::{LeftOut, Quick};
use super::*;
use crate::world::outfit_studio::furniture as guess;

/// The icon of the guess, its quick filter and its setting: Tabler has no
/// filled armchair.
const ICON: &str = "armchair";
/// The quick filter "Probably furniture".
const QUICK: Quick = Quick::LeftOut(LeftOut::Furniture);
/// The icon of "This is wearable": the wardrobe's hanger.
const WEARABLE_ICON: &str = "hanger-2-filled";

/// The objects the wardrobe leaves out, for its list (`wardrobe_items`): as
/// last read for the window (`State::reading`), read here without one.
pub(super) fn skipped(inv: &Inventory, data: &Data, st: &State, worn: &HashSet<Uuid>) -> Arc<HashSet<Uuid>> {
    match &st.reading {
        Some(reading) => Arc::clone(&reading.furniture),
        None => Arc::new(guess::hidden(inv, data, worn)),
    }
}

/// Whether the wardrobe shows an item under `filter`: an object left out
/// only under "Probably furniture", and nothing else there.
pub(super) fn shows(skipped: &HashSet<Uuid>, filter: &Filter, id: Uuid) -> bool {
    skipped.contains(&id) == filter.on(QUICK)
}

/// The tooltip of the quick filter "Probably furniture" (`filters`), or
/// `None` while it stays out of the row: it shows while the wardrobe's
/// last list left at least one object out, and while it is lit, so that it
/// can be turned off again.
pub(super) fn pill_tip(st: &State) -> Option<String> {
    let count = st.reading.as_ref().map_or(0, |r| r.furniture.len());
    (count > 0 || st.filter.on(QUICK)).then(|| aurora_i18n::tr!("outfit-studio-furniture-tip", count = count))
}

/// The quick filter's icon (`filters`).
pub(super) fn pill_icon() -> &'static str {
    ICON
}

/// "This is wearable" in an item's menu (`menus::item`), only on an object
/// the guess leaves out: keeps it with the clothes for good. Once chosen
/// the row stays, checked, and a click leaves the object to the guess
/// again. Clothing, body parts, worn objects and coalesced ones get no
/// row, so their menu keeps its shape. Read only while the menu is open:
/// one folder.
pub(super) fn menu_row(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid) {
    // a box has the row in words of its own (`unpack`)
    if super::unpack::menu_row(ui, p, view, out, id) {
        return;
    }
    if !guess::guessed(view.inv(), view.data, view.worn_set, &view.boxes(), id) {
        return;
    }
    let label = aurora_i18n::tr!("outfit-studio-wearable");
    if view.data.items.get(&id).is_some_and(|m| m.wearable) {
        if menu::check(ui, p, WEARABLE_ICON, label, true, true) {
            out.edits.push(Edit::Wearable(id, false));
        }
    } else if menu::item_tip(ui, p, WEARABLE_ICON, label, true, aurora_i18n::tr!("outfit-studio-wearable-tip")) {
        out.edits.push(Edit::Wearable(id, true));
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-wearable", name = view.name(id)), false));
    }
}

/// The furniture row of the Studio's settings menu (`settings::menu`):
/// "Skip furniture by itself", on by default. Turned off, the wardrobe
/// shows every object again and "Probably furniture" leaves the filters;
/// the menu stays open, like its other rows.
pub(super) fn settings(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let mut skip = !view.data.view.show_furniture;
    if menu::toggle_tip(
        ui,
        p,
        ICON,
        aurora_i18n::tr!("outfit-studio-skip-furniture"),
        &mut skip,
        aurora_i18n::tr!("outfit-studio-skip-furniture-tip"),
    ) {
        out.edits.push(Edit::SkipFurniture(skip));
        if !skip && st.filter.on(QUICK) {
            st.filter = Filter::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_left_out_show_only_under_their_own_filter() {
        let chair = Uuid::from_u128(1);
        let dress = Uuid::from_u128(2);
        let skipped: HashSet<Uuid> = [chair].into_iter().collect();
        let mut favorites = Filter::default();
        favorites.toggle(Quick::Favorites);
        assert!(!shows(&skipped, &Filter::default(), chair));
        assert!(shows(&skipped, &Filter::default(), dress));
        assert!(!shows(&skipped, &favorites, chair));
        assert!(shows(&skipped, &Filter::left_out(LeftOut::Furniture), chair));
        assert!(!shows(&skipped, &Filter::left_out(LeftOut::Furniture), dress));
    }

    #[test]
    fn the_quick_filter_shows_while_something_is_left_out_or_while_lit() {
        let mut st = State::default();
        assert!(pill_tip(&st).is_none(), "nothing built yet");
        st.filter = Filter::left_out(LeftOut::Furniture);
        assert!(pill_tip(&st).is_some(), "lit: it stays to be turned off");
    }
}
