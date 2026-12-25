//! The Studio's "Unsorted" inbox (Aurora's own): the pieces of the
//! wardrobe the Studio could not place. Nothing names their place, not
//! their kind, the user, a rule, their folder nor their point, so the look
//! shows them with the accessories until the user says where they go
//! (`board::place_of`'s last answer, `Sure::Unknown`). The window shows them
//! one at a time with a large picture, and a number key gives each its
//! place (`ui/outfit_studio/inbox.rs`). Only an object can be unplaced: a
//! body part, an alpha layer, a HUD and a clothing layer have the place
//! their kind gives them.

use super::board::{self, Place, Sure};
use super::{AT_OBJECT, Data, ItemInfo, is_hud_point, settle};
use uuid::Uuid;

/// Whether the Studio could not place the item: its place is the
/// accessories' only because nothing else matched, and no category of the
/// user's shows it on a place of its own (`board::own_place`). `point` is
/// the one it is worn on now, if it is worn.
pub fn unplaced(data: &Data, item: &ItemInfo, point: Option<u8>) -> bool {
    item.is_attachment()
        && board::place_of(data, item, point) == (Place::Accessories, Sure::Unknown)
        && board::own_place(data, item, point).is_none()
}

/// Whether an inventory item may be unplaced, read from what costs nothing
/// before `unplaced` runs the rules on its name and folders: an object, on
/// no HUD point, not put on a place by hand. `saved_point` is the point
/// kept in its flags, `worn_point` the one it is worn on now.
pub fn may_be_unplaced(data: &Data, id: Uuid, asset_type: i32, saved_point: u8, worn_point: Option<u8>) -> bool {
    if asset_type != AT_OBJECT {
        return false;
    }
    // the point `board::place_of` reads: the worn one, else the saved one
    let point = worn_point.filter(|p| *p != 0).unwrap_or(saved_point);
    if is_hud_point(point) {
        return false;
    }
    !data.items.get(&id).is_some_and(|m| m.place.is_some_and(|p| p.on_board()))
}

/// The places the names of an unplaced piece's folders speak of, the
/// nearest folder that names any: a folder that names more than one ("Top
/// and Skirt") leaves the choice to the user, since `board::place_of` takes
/// a folder's word only when it names one place, and the inbox lights
/// those places up as likely. Empty when no folder names a place.
pub fn hints(data: &Data, item: &ItemInfo, point: Option<u8>) -> Vec<Place> {
    for name in &item.folders {
        let mut places = settle::places_named(data, item, name, point);
        places.retain(|p| p.on_board());
        if !places.is_empty() {
            return places.into_iter().collect();
        }
    }
    Vec::new()
}

/// The first piece at `start` or after it that is still there
/// (`present`), among `len`; `len` once there is none: everything was
/// seen.
pub fn first_from(start: usize, len: usize, present: impl Fn(usize) -> bool) -> usize {
    (start..len).find(|i| present(*i)).unwrap_or(len)
}

/// The piece after `at`: Skip, or a place just given.
pub fn forward(at: usize, len: usize, present: impl Fn(usize) -> bool) -> usize {
    first_from(at.saturating_add(1), len, present)
}

/// The piece before `at` that is still there, from the end too (`at` is
/// `len` once everything was seen); `at` itself when there is none.
pub fn backward(at: usize, len: usize, present: impl Fn(usize) -> bool) -> usize {
    (0..at.min(len)).rev().find(|i| present(*i)).unwrap_or(at.min(len))
}

#[cfg(test)]
mod tests {
    use super::super::{AT_BODYPART, AT_CLOTHING, ItemMeta, wt};
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn object(n: u128, name: &str, point: u8, folders: &[&str]) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type: AT_OBJECT,
            flags_type: point,
            copy: true,
            folders: folders.iter().map(|f| (*f).to_string()).collect(),
        }
    }

    #[test]
    fn an_object_nothing_names_is_unplaced() {
        let data = Data::default();
        // no word of a rule, no folder, no point: the accessories, unknown
        assert!(unplaced(&data, &object(1, "Zorblax 3000", 0, &[]), None));
        assert!(
            unplaced(&data, &object(2, "Zorblax 3000", 5, &["Zorblax"]), None),
            "a hand point names nothing"
        );
    }

    #[test]
    fn what_the_studio_can_place_is_not_in_the_inbox() {
        let data = Data::default();
        // a rule's word, a point the board reads, a folder naming one place
        assert!(!unplaced(&data, &object(1, "Gold Ring", 0, &[]), None));
        assert!(!unplaced(&data, &object(2, "Zorblax", 7, &[]), None), "worn on a foot: shoes");
        assert!(!unplaced(&data, &object(3, "Zorblax", 0, &["Summer Dress"]), None));
        // a HUD, by its saved point or the one it is worn on
        assert!(!unplaced(&data, &object(4, "Zorblax", 33, &[]), None));
        assert!(!unplaced(&data, &object(5, "Zorblax", 0, &[]), Some(35)));
        // body parts and clothing have the place of their kind
        let skin = ItemInfo {
            asset_type: AT_BODYPART,
            flags_type: wt::SKIN,
            ..object(6, "Zorblax", 0, &[])
        };
        assert!(!unplaced(&data, &skin, None));
        let unknown_layer = ItemInfo {
            asset_type: AT_CLOTHING,
            flags_type: wt::GLOVES,
            ..object(7, "Zorblax", 0, &[])
        };
        assert!(!unplaced(&data, &unknown_layer, None), "clothing is never in the inbox");
    }

    #[test]
    fn a_place_given_by_hand_takes_the_piece_out() {
        let mut data = Data::default();
        let piece = object(1, "Zorblax", 0, &[]);
        data.set_place(id(1), Some(Place::Accessories));
        assert!(!unplaced(&data, &piece, None), "the accessories chosen are a place given");
        data.set_place(id(1), None);
        assert!(unplaced(&data, &piece, None), "Automatic again: back in the inbox");
        // a category of the user's shown as a place of its own
        let party = data.add_category("Party", None).expect("a category");
        data.set_category_place(&party, true);
        data.set_category(id(1), &party, true);
        assert!(!unplaced(&data, &piece, None));
        // a category that is no place of its own places nothing
        data.set_category_place(&party, false);
        assert!(unplaced(&data, &piece, None));
        // but one named like a built-in one says what the piece is
        let makeup = data.add_category("Makeup", None).expect("a category");
        data.set_category(id(1), &makeup, true);
        assert!(!unplaced(&data, &piece, None));
    }

    #[test]
    fn the_cheap_check_never_leaves_an_unplaced_piece_out() {
        let mut data = Data::default();
        assert!(may_be_unplaced(&data, id(1), AT_OBJECT, 0, None));
        assert!(may_be_unplaced(&data, id(1), AT_OBJECT, 5, Some(0)), "not worn: the saved point");
        assert!(!may_be_unplaced(&data, id(1), AT_OBJECT, 31, None), "a HUD");
        assert!(!may_be_unplaced(&data, id(1), AT_OBJECT, 5, Some(38)), "worn as a HUD");
        assert!(!may_be_unplaced(&data, id(1), AT_CLOTHING, 0, None));
        assert!(!may_be_unplaced(&data, id(1), AT_BODYPART, 0, None));
        data.set_place(id(1), Some(Place::Hair));
        assert!(!may_be_unplaced(&data, id(1), AT_OBJECT, 0, None), "put on a place by hand");
        // a place of the side panel is never kept by `set_place`, and an
        // entry from an older file holding one places nothing
        data.items.insert(
            id(2),
            ItemMeta {
                place: Some(Place::Alpha),
                favorite: true,
                ..Default::default()
            },
        );
        assert!(may_be_unplaced(&data, id(2), AT_OBJECT, 0, None));
        // whatever the cheap check lets through, `unplaced` decides
        for (n, name, point) in [(10, "Zorblax", 0), (11, "Gold Ring", 0), (12, "Zorblax", 8)] {
            let piece = object(n, name, point, &[]);
            if unplaced(&data, &piece, None) {
                assert!(may_be_unplaced(&data, piece.id, AT_OBJECT, point, None), "{name}");
            }
        }
    }

    #[test]
    fn a_folder_naming_several_places_gives_them_as_hints() {
        let data = Data::default();
        let piece = object(1, "Zorblax", 0, &["Top and Skirt Set", "Store"]);
        assert!(unplaced(&data, &piece, None), "two places: the Studio does not choose");
        assert_eq!(hints(&data, &piece, None), vec![Place::Top, Place::Bottom]);
        // the nearest folder that names any
        let deeper = object(2, "Zorblax", 0, &["Zorblax box", "Hair and Shoes"]);
        assert_eq!(hints(&data, &deeper, None), vec![Place::Hair, Place::Shoes]);
        assert!(hints(&data, &object(3, "Zorblax", 0, &["Zorblax box"]), None).is_empty());
        assert!(hints(&data, &object(4, "Zorblax", 0, &[]), None).is_empty());
    }

    #[test]
    fn the_inbox_goes_on_and_back_over_the_pieces_still_there() {
        let gone = [false, true, false, false, true];
        let present = |i: usize| !gone[i];
        assert_eq!(first_from(0, 5, present), 0);
        assert_eq!(first_from(1, 5, present), 2);
        assert_eq!(first_from(4, 5, present), 5, "nothing left: all seen");
        assert_eq!(forward(0, 5, present), 2, "a piece taken out of the inventory is passed over");
        assert_eq!(forward(3, 5, present), 5);
        assert_eq!(forward(5, 5, present), 5, "past the end stays there");
        assert_eq!(backward(3, 5, present), 2);
        assert_eq!(backward(2, 5, present), 0);
        assert_eq!(backward(0, 5, present), 0, "the first has none before it");
        assert_eq!(backward(5, 5, present), 3, "from the end: the last one still there");
        assert_eq!(backward(9, 5, present), 3);
        // an empty inbox
        assert_eq!(first_from(0, 0, |_| true), 0);
        assert_eq!(forward(0, 0, |_| true), 0);
        assert_eq!(backward(0, 0, |_| true), 0);
    }
}
