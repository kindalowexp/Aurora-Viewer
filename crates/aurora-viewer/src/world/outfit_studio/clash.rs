//! What a change of the board takes off that the user may not see coming
//! (Outfit Studio, Aurora's own), so that the drop says it before the card
//! is let go: a piece worn on the attachment point a new piece goes to (the
//! body's and the HUDs' rule of `board::Worn::drop_item`: a new head takes
//! the old head off the skull, and so would a head add-on sorted on the
//! body), a piece of another place the new one empties (a dress takes the
//! top and the bottom off, a top the dress), and a body part or the physics
//! layer, of which one of each type is worn at a time: the outfit swaps it
//! by itself (`appearance::wear_link`), so it is in no change's `remove`.
//! A swap on the place a piece is dropped on (the hair for the hair) is
//! what the drop already says it does ("Replaces …"), not a clash; nor are
//! the alpha and the HUD that go along with a piece that comes off
//! (`Change::along`), which the drop says in words of its own.
//! A swap on the place a piece is dropped on (the hair for the hair, a bra
//! for the bra) is what the drop already says it does ("Replaces …"), not a
//! clash.
//!
//! A Studio wear never asks the grid to replace what an attachment point
//! holds: every object goes on beside what is there (`inventory::board_action`
//! wears with `replace: false`, which the attachment request sends with the
//! add flag). So what comes off is exactly what the planner takes off, plus
//! the body parts and the physics layer the outfit swaps.

use super::board::{Change, Place, place_of};
use super::{Data, ItemInfo, WornItem, under, wt};
use std::collections::{BTreeSet, HashSet};
use uuid::Uuid;

/// Why a worn piece comes off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It is worn on the attachment point a new piece goes to.
    Point(u8),
    /// It shows on another place, which the new piece empties.
    Place(Place),
    /// A body part or the physics layer: one of its type is worn at a time.
    Kind,
}

/// A worn piece a change takes off without being the swap of the place it
/// lands on, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clash {
    pub item: Uuid,
    pub why: Why,
}

/// The pieces `change` takes off besides the swap of the place it lands on,
/// in the change's order, then the body parts and physics layer the outfit
/// swaps by itself. `landing`: the place a single dropped piece goes on
/// (where it was let go of, which may be a place it is learning); none for
/// a look or a selection, whose pieces land on their own places. A change
/// that puts nothing on (a piece taken off, or only moved to another place)
/// knocks nothing off.
pub fn clashes(
    data: &Data,
    worn: &[WornItem],
    info: impl Fn(Uuid) -> Option<ItemInfo>,
    change: &Change,
    landing: Option<Place>,
) -> Vec<Clash> {
    if change.wear.is_empty() {
        return Vec::new();
    }
    let worn_point = |id: Uuid| worn.iter().find(|w| w.item == id).map(|w| w.point).filter(|p| *p != 0);
    // the point an object is worn on, else the one it goes to (its saved one)
    let point_of = |it: &ItemInfo| worn_point(it.id).or(it.saved_point().filter(|p| *p != 0));
    let coming: Vec<ItemInfo> = change.wear.iter().filter_map(|id| info(*id)).collect();
    let points: HashSet<u8> = coming.iter().filter(|it| it.is_attachment()).filter_map(point_of).collect();
    let places: BTreeSet<Place> = match landing {
        Some(place) => [place].into_iter().collect(),
        None => coming.iter().map(|it| place_of(data, it, worn_point(it.id)).0).collect(),
    };
    let mut out: Vec<Clash> = Vec::new();
    for id in change
        .remove
        .iter()
        .filter(|id| !change.wear.contains(id) && !change.along.contains(id))
    {
        let Some(it) = info(*id) else {
            continue;
        };
        let point = point_of(&it);
        let place = place_of(data, &it, worn_point(it.id)).0;
        let why = if !places.contains(&place) {
            Why::Place(place)
        } else if place.exclusive() || under::by_kind(place) {
            // the place it lands on swaps whole, or the piece's own kind
            // there, whatever the points
            continue;
        } else if let Some(point) = point.filter(|p| it.is_attachment() && points.contains(p)) {
            Why::Point(point)
        } else {
            continue;
        };
        if !out.iter().any(|c| c.item == *id) {
            out.push(Clash { item: *id, why });
        }
    }
    for it in coming.iter().filter(|it| swaps_its_kind(it)) {
        for w in worn {
            if change.remove.contains(&w.item) || change.wear.contains(&w.item) || out.iter().any(|c| c.item == w.item) {
                continue;
            }
            if info(w.item).is_some_and(|old| old.asset_type == it.asset_type && old.flags_type == it.flags_type) {
                out.push(Clash {
                    item: w.item,
                    why: Why::Kind,
                });
            }
        }
    }
    out
}

/// A body part, or the physics layer: the outfit wears one of its type at a
/// time and swaps the worn one for it, add or not (`appearance::wear_link`,
/// `can_add_clothing`).
pub fn swaps_its_kind(it: &ItemInfo) -> bool {
    it.is_bodypart() || (it.is_clothing() && it.flags_type == wt::PHYSICS)
}

/// Whether adding a single piece on `place` differs from swapping: a place
/// that holds one thing at a time, a piece of underwear or stockings of a
/// known kind (`under`), and an object on the body or the HUDs, which takes
/// what holds its point off unless it adds (`Worn::drop_item`). Never for a
/// body part or the physics layer, which always swap their type.
pub fn add_differs(place: Place, it: &ItemInfo) -> bool {
    !swaps_its_kind(it)
        && (place.exclusive() || under::swaps(place, it) || (it.is_attachment() && matches!(place, Place::Body | Place::Hud)))
}

#[cfg(test)]
mod tests {
    use super::super::board::{Refusal, Worn};
    use super::super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT};
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn item(n: u128, name: &str, asset_type: i32, flags_type: u8) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type,
            flags_type,
            copy: true,
            folders: Vec::new(),
        }
    }

    /// A worn body, head, hair, blouse, jeans, ring, HUD, shape and physics;
    /// in the wardrobe a dress, a second head, a head's add-on sorted on the
    /// body by a head word, a second hair, a top, a second HUD on the same
    /// point, a second shape and a second physics layer.
    fn closet() -> Vec<ItemInfo> {
        vec![
            item(1, "Shape", AT_BODYPART, wt::SHAPE),
            item(2, "Maitreya Body", AT_OBJECT, 1),
            item(3, "Lelutka Head", AT_OBJECT, 2),
            item(4, "Long Hair", AT_OBJECT, 2),
            item(5, "Silk Blouse", AT_OBJECT, 6),
            item(6, "Skinny Jeans", AT_OBJECT, 1),
            item(7, "Gold Ring", AT_OBJECT, 41),
            item(8, "Gadget HUD", AT_OBJECT, 32),
            item(9, "Bouncy Physics", AT_CLOTHING, wt::PHYSICS),
            item(20, "Summer Dress", AT_OBJECT, 1),
            item(21, "Genus Head", AT_OBJECT, 2),
            item(22, "Lelutka Elf Add-On", AT_OBJECT, 2),
            item(23, "Short Hair", AT_OBJECT, 2),
            item(24, "Linen Top", AT_OBJECT, 6),
            item(25, "Radio HUD", AT_OBJECT, 32),
            item(26, "Other Shape", AT_BODYPART, wt::SHAPE),
            item(27, "Soft Physics", AT_CLOTHING, wt::PHYSICS),
        ]
    }

    fn worn(items: &[(u128, u8)]) -> Vec<WornItem> {
        items
            .iter()
            .map(|(n, point)| WornItem {
                item: id(*n),
                point: *point,
                layer: 0,
            })
            .collect()
    }

    fn worn_closet() -> Vec<WornItem> {
        worn(&[(1, 0), (2, 1), (3, 2), (4, 2), (5, 6), (6, 1), (7, 41), (8, 32), (9, 0)])
    }

    /// What dropping `item` on `target` takes off, and its clashes.
    fn dropped(item: u128, target: Place, add: bool) -> Result<(Change, Vec<Clash>), Refusal> {
        let data = Data::default();
        let items = closet();
        let worn = worn_closet();
        let pinned = HashSet::new();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info,
        };
        let change = board.drop_item(id(item), target, add)?;
        let found = clashes(&data, &worn, info, &change, Some(target));
        Ok((change, found))
    }

    #[test]
    fn a_dress_warns_that_the_top_and_the_bottom_come_off_too() {
        let (change, found) = dropped(20, Place::Dress, false).expect("dress");
        assert_eq!(change.remove, vec![id(5), id(6)]);
        assert_eq!(
            found,
            vec![
                Clash {
                    item: id(5),
                    why: Why::Place(Place::Top)
                },
                Clash {
                    item: id(6),
                    why: Why::Place(Place::Bottom)
                },
            ]
        );
    }

    #[test]
    fn a_swap_of_the_place_it_lands_on_is_no_clash_even_on_the_same_point() {
        let (change, found) = dropped(23, Place::Hair, false).expect("hair");
        assert_eq!(change.remove, vec![id(4)], "the old hair goes");
        assert!(found.is_empty(), "the drop already says it replaces the hair");
        let (change, found) = dropped(24, Place::Top, false).expect("top");
        assert_eq!(change.remove, vec![id(5)]);
        assert!(found.is_empty());
    }

    #[test]
    fn a_body_piece_warns_what_it_takes_off_its_point_but_never_the_hair_there() {
        let (change, found) = dropped(21, Place::Body, false).expect("head");
        assert_eq!(change.remove, vec![id(3)]);
        assert_eq!(
            found,
            vec![Clash {
                item: id(3),
                why: Why::Point(2)
            }]
        );
        // a head add-on sorted on the body by its brand's word
        let (_, found) = dropped(22, Place::Body, false).expect("add-on");
        assert_eq!(
            found,
            vec![Clash {
                item: id(3),
                why: Why::Point(2)
            }],
            "the add-on would take the head off the skull"
        );
    }

    #[test]
    fn adding_keeps_what_holds_the_point_and_what_the_place_holds() {
        let (change, found) = dropped(22, Place::Body, true).expect("add-on added");
        assert!(change.remove.is_empty(), "the head stays beside the add-on");
        assert!(found.is_empty());
        let (change, _) = dropped(23, Place::Hair, true).expect("hair added");
        assert!(change.remove.is_empty());
        let (change, _) = dropped(25, Place::Hud, true).expect("HUD added");
        assert!(change.remove.is_empty());
        let (change, found) = dropped(25, Place::Hud, false).expect("HUD swapped");
        assert_eq!(change.remove, vec![id(8)]);
        assert_eq!(
            found,
            vec![Clash {
                item: id(8),
                why: Why::Point(32)
            }]
        );
    }

    #[test]
    fn a_body_part_or_physics_layer_still_replaces_its_type_when_adding() {
        for add in [false, true] {
            let (change, found) = dropped(26, Place::Body, add).expect("shape");
            assert!(change.remove.is_empty(), "the outfit swaps it by itself");
            assert_eq!(
                found,
                vec![Clash {
                    item: id(1),
                    why: Why::Kind
                }]
            );
            let (_, found) = dropped(27, Place::Body, add).expect("physics");
            assert_eq!(
                found,
                vec![Clash {
                    item: id(9),
                    why: Why::Kind
                }]
            );
        }
    }

    #[test]
    fn nothing_put_on_knocks_nothing_off() {
        let data = Data::default();
        let items = closet();
        let worn = worn_closet();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let taken_off = Change {
            remove: vec![id(4)],
            ..Default::default()
        };
        assert!(clashes(&data, &worn, info, &taken_off, None).is_empty());
        let moved = Change {
            learn: Some((id(7), Place::Accessories)),
            ..Default::default()
        };
        assert!(clashes(&data, &worn, info, &moved, Some(Place::Accessories)).is_empty());
    }

    #[test]
    fn a_look_warns_of_the_places_it_does_not_fill() {
        let data = Data::default();
        let items = closet();
        let worn = worn_closet();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        // a dress and a hair: the hair swaps, the top and bottom are cleared
        let change = Change {
            remove: vec![id(4), id(5), id(6)],
            wear: vec![id(20), id(23)],
            ..Default::default()
        };
        let found = clashes(&data, &worn, info, &change, None);
        assert_eq!(found.iter().map(|c| c.item).collect::<Vec<_>>(), vec![id(5), id(6)]);
    }

    #[test]
    fn adding_differs_only_where_a_drop_would_swap() {
        let items = closet();
        let get = |n: u128| items.iter().find(|i| i.id == id(n)).cloned().expect("item");
        assert!(add_differs(Place::Hair, &get(23)));
        assert!(add_differs(Place::Body, &get(22)));
        assert!(add_differs(Place::Hud, &get(25)));
        assert!(!add_differs(Place::Jewelry, &get(7)), "jewellery only adds");
        assert!(!add_differs(Place::Body, &get(26)), "a shape always swaps");
        assert!(!add_differs(Place::Body, &get(27)), "so does the physics layer");
    }

    #[test]
    fn underwear_of_the_same_kind_is_the_swap_the_drop_says_never_a_clash() {
        let mut data = Data::default();
        data.set_place(id(1), Some(Place::Underwear));
        data.set_place(id(2), Some(Place::Underwear));
        data.set_place(id(3), Some(Place::Underwear));
        let items = [
            item(1, "Mira Lace Bra", AT_OBJECT, 1),
            item(2, "Kana Bralette", AT_OBJECT, 1),
            item(3, "Kana Harness", AT_OBJECT, 1),
        ];
        let worn = worn(&[(1, 1)]);
        let pinned = HashSet::new();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info,
        };
        let change = board.drop_item(id(2), Place::Underwear, false).expect("bralette");
        assert_eq!(change.remove, vec![id(1)]);
        assert!(
            clashes(&data, &worn, info, &change, Some(Place::Underwear)).is_empty(),
            "on one point"
        );
        assert!(add_differs(Place::Underwear, &items[1]), "Shift keeps the old bra");
        assert!(!add_differs(Place::Underwear, &items[2]), "no kind known: it only adds");
    }
}
