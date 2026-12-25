//! Which saved look the Studio's Looks tab marks as worn (Aurora's own:
//! none of the reference viewers has a Studio). Only the look the worn
//! outfit is shows "Worn": the look the middle of the Studio names
//! (`spotlight::matching_look`), so that two looks sharing pieces are never
//! both worn. A look whose every wearable is on (`looks::all_worn`) inside
//! a bigger outfit, or beside the look worn, says the weaker "All of it on".

use super::CategoryId;
use super::board::Place;
use super::looks::all_worn;
use super::spotlight::matching_look;
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

/// How a saved look stands against the worn outfit, as its card says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    /// Something of it is off.
    Off,
    /// Every wearable of it is on, but the outfit is more than this look.
    AllOn,
    /// The outfit is this look (`outfit_look`).
    Worn,
}

/// The worn pieces a look is recognised from, as the middle's summary
/// counts them: the worn items of every place on the board but the body
/// (alphas and HUDs are not on the board), the user's own places included.
pub fn pieces(places: &BTreeMap<Place, Vec<Uuid>>, own: &[(CategoryId, Vec<Uuid>)]) -> HashSet<Uuid> {
    places
        .iter()
        .filter(|(place, _)| place.on_board() && **place != Place::Body)
        .flat_map(|(_, items)| items.iter().copied())
        .chain(own.iter().flat_map(|(_, items)| items.iter().copied()))
        .collect()
}

/// The saved look the worn outfit is (`spotlight::matching_look`): `looks`
/// each with its wearables (`inventory::outfit_contents`), `pieces` as
/// `pieces` gives them, `loose` telling the items a look may hold without
/// their being worn (the body, alphas, HUDs, the bridge). The outfit the
/// Current Outfit links to (`base`, `appearance::base`) wins a tie with a
/// copy of itself, as the middle puts it first.
pub fn outfit_look(looks: &[(Uuid, Vec<Uuid>)], base: Option<Uuid>, pieces: &HashSet<Uuid>, loose: impl Fn(Uuid) -> bool) -> Option<Uuid> {
    let best = matching_look(looks, pieces, &loose)?;
    // fewer worn pieces outside a look is more of them in it
    let base = base
        .and_then(|base| looks.iter().find(|(look, _)| *look == base))
        .and_then(|look| matching_look(std::slice::from_ref(look), pieces, &loose));
    Some(match base {
        Some(base) if base.extra <= best.extra => base.look,
        _ => best.look,
    })
}

/// What the card of the look `look`, holding the wearables `contents`,
/// says: worn when the outfit is this look (`outfit`, from `outfit_look`),
/// all of it on when every wearable of it is worn, else nothing.
pub fn wear(look: Uuid, contents: &[Uuid], worn: &HashSet<Uuid>, outfit: Option<Uuid>) -> Wear {
    if outfit == Some(look) {
        Wear::Worn
    } else if all_worn(contents, worn) {
        Wear::AllOn
    } else {
        Wear::Off
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn set(ids: &[u128]) -> HashSet<Uuid> {
        ids.iter().map(|n| id(*n)).collect()
    }

    /// The body parts of these tests: 50 and up.
    fn body(i: Uuid) -> bool {
        i.as_u128() >= 50
    }

    #[test]
    fn two_looks_sharing_pieces_are_not_both_worn() {
        // a jacket, trousers, boots and a hat on, with the body
        let worn = set(&[1, 2, 3, 4, 50]);
        let pieces = set(&[1, 2, 3, 4]);
        let looks = [
            (id(100), vec![id(1), id(2)]),
            (id(101), vec![id(1), id(2), id(3), id(4), id(50)]),
            (id(102), vec![id(1), id(9)]),
        ];
        let outfit = outfit_look(&looks, None, &pieces, body);
        assert_eq!(outfit, Some(id(101)), "the look that is the whole outfit");
        assert_eq!(wear(id(101), &looks[1].1, &worn, outfit), Wear::Worn);
        assert_eq!(
            wear(id(100), &looks[0].1, &worn, outfit),
            Wear::AllOn,
            "worn whole inside the bigger outfit"
        );
        assert_eq!(wear(id(102), &looks[2].1, &worn, outfit), Wear::Off, "a piece of it is off");
    }

    #[test]
    fn two_looks_worn_whole_side_by_side_leave_the_outfit_unnamed() {
        // two halves of the outfit, neither two thirds of it
        let worn = set(&[1, 2, 3, 4]);
        let looks = [(id(100), vec![id(1), id(2)]), (id(101), vec![id(3), id(4)])];
        let outfit = outfit_look(&looks, None, &worn, body);
        assert_eq!(outfit, None);
        assert_eq!(wear(id(100), &looks[0].1, &worn, outfit), Wear::AllOn);
        assert_eq!(wear(id(101), &looks[1].1, &worn, outfit), Wear::AllOn);
    }

    #[test]
    fn a_look_worn_with_another_body_is_still_the_outfit() {
        // worn from the Studio, which keeps the body: the look's own shape is off
        let worn = set(&[1, 2, 3, 51]);
        let pieces = set(&[1, 2, 3]);
        let look = vec![id(1), id(2), id(3), id(50)];
        let looks = [(id(100), look.clone())];
        let outfit = outfit_look(&looks, None, &pieces, body);
        assert_eq!(outfit, Some(id(100)));
        assert_eq!(wear(id(100), &look, &worn, outfit), Wear::Worn);
    }

    #[test]
    fn the_base_outfit_wins_a_tie_with_a_copy_of_itself() {
        let pieces = set(&[1, 2, 3]);
        let looks = [(id(100), vec![id(1), id(2), id(3)]), (id(101), vec![id(1), id(2), id(3)])];
        assert_eq!(outfit_look(&looks, None, &pieces, body), Some(id(100)), "the first listed");
        assert_eq!(outfit_look(&looks, Some(id(101)), &pieces, body), Some(id(101)));
        // a base that holds fewer of the pieces does not win
        let looks = [(id(100), vec![id(1), id(2), id(3)]), (id(101), vec![id(1), id(2)])];
        assert_eq!(outfit_look(&looks, Some(id(101)), &pieces, body), Some(id(100)));
        assert_eq!(
            outfit_look(&looks, Some(id(999)), &pieces, body),
            Some(id(100)),
            "a base that is no saved look"
        );
    }

    #[test]
    fn a_body_alone_is_never_the_outfit_but_can_be_all_on() {
        let worn = set(&[1, 2, 50, 51]);
        let pieces = set(&[1, 2]);
        let looks = [(id(100), vec![id(50), id(51)])];
        let outfit = outfit_look(&looks, None, &pieces, body);
        assert_eq!(outfit, None, "none of the pieces is in it");
        assert_eq!(wear(id(100), &looks[0].1, &worn, outfit), Wear::AllOn);
        assert_eq!(outfit_look(&looks, None, &HashSet::new(), body), None, "nothing on");
    }

    #[test]
    fn the_pieces_leave_the_body_alphas_and_huds_out() {
        let places = BTreeMap::from([
            (Place::Body, vec![id(50)]),
            (Place::Top, vec![id(1)]),
            (Place::Shoes, vec![id(2)]),
            (Place::Alpha, vec![id(7)]),
            (Place::Hud, vec![id(8)]),
        ]);
        let own = [("evening".to_string(), vec![id(3)])];
        assert_eq!(pieces(&places, &own), set(&[1, 2, 3]));
        assert!(pieces(&BTreeMap::new(), &[]).is_empty());
    }
}
