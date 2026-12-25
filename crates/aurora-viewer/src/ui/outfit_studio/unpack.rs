//! Unpack boxes in the Studio's window (Aurora's own,
//! `world::outfit_studio::unpack`): the wardrobe shows the boxes and
//! unpackers still to unpack like any item and leaves out the ones whose
//! product is unpacked. The quick filter "Unpackers" shows only those left
//! out, "This is wearable" in an item's menu brings one back for good, and
//! "Show unpackers" in the Studio's settings menu shows them all again
//! among the clothes. Whatever the switch says, a box, unpacked or not, is
//! never a piece to sort in Unsorted (`inbox`), nor a piece of a product's
//! card, nor put on by a shuffle.

use super::filter::{LeftOut, Quick};
use super::*;

/// The quick filter "Unpackers".
const QUICK: Quick = Quick::LeftOut(LeftOut::Unpackers);
/// The icon of the quick filter and of the setting: a parcel. The
/// embedded set has no filled one.
const ICON: &str = "package";
/// The icon of "This is wearable", the furniture's (`furniture`).
const WEARABLE_ICON: &str = "hanger-2-filled";

/// The boxes the wardrobe leaves out, for its list (`wardrobe_items`): as
/// last read for the window (`State::reading`), read here without one.
pub(super) fn skipped(inv: &Inventory, data: &Data, st: &State) -> Arc<HashSet<Uuid>> {
    match &st.reading {
        Some(reading) => Arc::clone(&reading.hidden_boxes),
        None => Arc::new(model::unpack::hidden(inv, data)),
    }
}

/// Whether the wardrobe shows an item under `filter`: under "Unpackers"
/// the boxes alone; under any other filter a box only while the user shows
/// them (`show`, "Show unpackers").
pub(super) fn shows(boxes: &HashSet<Uuid>, filter: &Filter, show: bool, id: Uuid) -> bool {
    if filter.on(QUICK) {
        boxes.contains(&id)
    } else {
        show || !boxes.contains(&id)
    }
}

/// The tooltip of the quick filter "Unpackers" (`filters`), or `None`
/// while it stays out of the row: it shows while the wardrobe's last list
/// left at least one box out, and while it is lit, so that it can be
/// turned off again.
pub(super) fn pill_tip(st: &State, data: &Data) -> Option<String> {
    let count = st.reading.as_ref().map_or(0, |r| r.hidden_boxes.len());
    let left_out = count > 0 && !data.view.show_unpackers;
    (left_out || st.filter.on(QUICK)).then(|| aurora_i18n::tr!("outfit-studio-unpack-filter-tip", count = count))
}

/// The quick filter's icon (`filters`).
pub(super) fn pill_icon() -> &'static str {
    ICON
}

/// "This is wearable" in an item's menu, on an object the wardrobe leaves
/// out as a box or takes for one still to unpack (`furniture::menu_row` asks
/// here first): keeps it with the clothes for good. Once chosen the row
/// stays, checked, and a click leaves the object to the box rule again. True
/// when the row was drawn, so that the furniture's own row does not come
/// twice. Read only while the menu is open.
pub(super) fn menu_row(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid) -> bool {
    let inv = view.inv();
    let Some(it) = inv.items.get(&id) else {
        return false;
    };
    let boxes = view.boxes();
    let left_out = boxes.boxed(view.data, it);
    if !left_out && !boxes.says_unpack(it) {
        return false;
    }
    let label = aurora_i18n::tr!("outfit-studio-wearable");
    if view.data.items.get(&id).is_some_and(|m| m.wearable) {
        if menu::check(ui, p, WEARABLE_ICON, label, true, true) {
            out.edits.push(Edit::Wearable(id, false));
        }
    } else if menu::item_tip(
        ui,
        p,
        WEARABLE_ICON,
        label,
        true,
        if left_out {
            aurora_i18n::tr!("outfit-studio-unpack-wearable-tip")
        } else {
            aurora_i18n::tr!("outfit-studio-unpack-wearable-tip-unopened")
        },
    ) {
        out.edits.push(Edit::Wearable(id, true));
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-wearable", name = view.name(id)), false));
    }
    true
}

/// The row of the Studio's settings menu (`settings::menu`): "Show
/// unpackers", off by default. Turned on, the wardrobe shows the unpacked
/// boxes among the clothes again and "Unpackers" leaves the filters; the
/// menu stays open, like its other rows.
pub(super) fn settings(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let mut show = view.data.view.show_unpackers;
    if menu::toggle_tip(
        ui,
        p,
        ICON,
        aurora_i18n::tr!("outfit-studio-unpack-show"),
        &mut show,
        aurora_i18n::tr!("outfit-studio-unpack-show-tip-unpacked"),
    ) {
        out.edits.push(Edit::ShowUnpackers(show));
        if show && st.filter.on(QUICK) {
            st.filter = Filter::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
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

    #[test]
    fn boxes_show_only_under_their_own_filter_or_while_shown() {
        let unpacker = id(1);
        let dress = id(2);
        let boxes: HashSet<Uuid> = [unpacker].into_iter().collect();
        assert!(!shows(&boxes, &Filter::default(), false, unpacker));
        assert!(shows(&boxes, &Filter::default(), false, dress));
        assert!(!shows(&boxes, &Filter::left_out(LeftOut::Furniture), false, unpacker));
        assert!(shows(&boxes, &Filter::default(), true, unpacker), "Show unpackers");
        assert!(shows(&boxes, &Filter::left_out(LeftOut::Unpackers), false, unpacker));
        assert!(!shows(&boxes, &Filter::left_out(LeftOut::Unpackers), false, dress));
        assert!(
            !shows(&boxes, &Filter::left_out(LeftOut::Unpackers), true, dress),
            "the filter still shows boxes alone"
        );
    }

    #[test]
    fn the_quick_filter_shows_while_boxes_are_left_out_or_while_lit() {
        let mut st = State::default();
        let data = Data::default();
        assert!(pill_tip(&st, &data).is_none(), "nothing built yet");
        st.filter = Filter::left_out(LeftOut::Unpackers);
        assert!(pill_tip(&st, &data).is_some(), "lit: it stays to be turned off");
    }

    #[test]
    fn the_wardrobe_leaves_boxes_out_until_asked() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, 6, "Objects");
        folder(&mut inv, 3, 1, FT_TRASH, "Trash");
        folder(&mut inv, 10, 1, -1, "Juno - Bella Hair");
        item(&mut inv, 100, 10, "Juno - Hair - Bella (Size 1)", model::AT_OBJECT, 2);
        item(
            &mut inv,
            101,
            10,
            "Juno - Bella Alpha",
            model::AT_CLOTHING,
            u32::from(model::wt::ALPHA),
        );
        item(&mut inv, 200, 2, "Juno - Bella Hair", model::AT_OBJECT, 0);
        item(&mut inv, 201, 2, "Juno - Bella Hair (Unpacker)", model::AT_OBJECT, 0);
        item(&mut inv, 202, 2, "LUMEN: Soft Liners - UNPACK ME", model::AT_OBJECT, 33);
        item(&mut inv, 203, 2, "Velvet Gown - Unpacker HUD", model::AT_OBJECT, 0);
        let worn: HashSet<Uuid> = HashSet::new();
        let points: HashMap<Uuid, u8> = HashMap::new();
        let ids = |list: &[u128]| -> Vec<Uuid> { list.iter().map(|n| id(*n)).collect() };
        let mut data = Data::default();
        // a fresh window state each time: its caches are keyed by the data's
        // revision, which a test does not move
        let list = |data: &Data, filter: Filter| {
            let st = State {
                filter,
                ..Default::default()
            };
            wardrobe_items(&inv, data, &st, &worn, &points)
        };
        assert_eq!(
            list(&data, Filter::default()),
            ids(&[101, 100, 202, 203]),
            "the box and the unpacker of the hair are gone; what is still to unpack stays"
        );
        assert_eq!(list(&data, Filter::left_out(LeftOut::Unpackers)), ids(&[200, 201]));
        data.view.show_unpackers = true;
        assert_eq!(list(&data, Filter::default()), ids(&[101, 200, 201, 100, 202, 203]));
        data.view.show_unpackers = false;
        data.set_wearable(id(200), true);
        assert_eq!(list(&data, Filter::default()), ids(&[101, 200, 100, 202, 203]), "This is wearable");
    }
}
