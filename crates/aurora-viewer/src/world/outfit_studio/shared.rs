//! What the user says of a product's card holds for the whole card (Outfit
//! Studio, Aurora's own): the place it was moved to, its categories, its
//! star. A card stands for several items, its versions, and is shown by one
//! of them; a choice kept for that one alone would be lost as soon as the
//! card puts another version on: a dress moved to the dress place would go
//! on as if nobody had said where it belongs, and leave the top and the
//! bottom on.

use super::board::Place;
use super::variants::{Extra, Group, Groups};
use super::{CategoryId, Data};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use uuid::Uuid;

/// The items that are one piece with `id` on its card: every version of the
/// card's main piece, or of the extra `id` is a version of, with the other
/// sides of a pair, the further copies, and the user's own copies of the
/// same name (`name`). `id` alone for a HUD, an alpha, and an item on no
/// card.
pub fn one_piece<'a>(groups: &Groups, id: Uuid, name: impl Fn(Uuid) -> &'a str) -> Vec<Uuid> {
    let Some(group) = groups.card_of(id) else {
        return vec![id];
    };
    let folded = |id: Uuid| name(id).trim().to_lowercase();
    std::iter::once(main_piece(group))
        .chain(group.extras.iter().map(extra_piece))
        .map(|versions| {
            let mut all = versions.clone();
            for (one, more) in group.copies.iter().filter(|(one, _)| versions.contains(one)) {
                all.push(*one);
                all.extend(more.iter().copied());
            }
            let names: BTreeSet<String> = versions.iter().map(|v| folded(*v)).collect();
            let own = group.variations.iter().flat_map(|v| v.items.iter().copied());
            all.extend(own.filter(|item| names.contains(&folded(*item))));
            all
        })
        .find(|all| all.contains(&id))
        .map_or_else(|| vec![id], |all| all.into_iter().collect::<BTreeSet<Uuid>>().into_iter().collect())
}

fn main_piece(group: &Group) -> Vec<Uuid> {
    with_sides(&group.members, &group.together)
}

fn extra_piece(extra: &Extra) -> Vec<Uuid> {
    with_sides(&extra.members, &extra.together)
}

fn with_sides(members: &[Uuid], together: &[(Uuid, Vec<Uuid>)]) -> Vec<Uuid> {
    let sides = together.iter().flat_map(|(_, with)| with.iter().copied());
    members.iter().copied().chain(sides).collect()
}

/// The categories with a place of their own `id` was put in by hand.
pub fn own_places(data: &Data, id: Uuid) -> Vec<CategoryId> {
    let Some(meta) = data.items.get(&id) else {
        return Vec::new();
    };
    let own = data.categories.iter().filter(|c| c.place && meta.categories.contains(&c.id));
    own.map(|c| c.id.clone()).collect()
}

/// The places to give the versions of a card the user put on a place by
/// only some of them: before the choice held for the whole card, or before
/// a new version was unpacked. A card whose versions were put on different
/// places, or in a category that has a place of its own, stays as it is, and
/// so does one grouped by hand, which may hold different garments.
pub fn places_to_share<'a>(data: &Data, groups: &Groups, name: impl Fn(Uuid) -> &'a str + Copy) -> BTreeMap<Uuid, Place> {
    let place = |id: &Uuid| data.items.get(id).and_then(|m| m.place);
    // a fixed place goes before a category's own one (`board::own_place`)
    let elsewhere = |id: &Uuid| place(id).is_none() && !own_places(data, *id).is_empty();
    let by_hand: HashSet<Uuid> = data.variant_groups.iter().flatten().copied().collect();
    let mut out = BTreeMap::new();
    for (id, meta) in &data.items {
        let Some(chosen) = meta.place else {
            continue;
        };
        let piece = one_piece(groups, *id, name);
        if piece
            .iter()
            .any(|v| by_hand.contains(v) || elsewhere(v) || place(v).is_some_and(|p| p != chosen))
        {
            continue;
        }
        out.extend(piece.into_iter().filter(|v| place(v).is_none()).map(|v| (v, chosen)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::outfit_studio::variants::Variation;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    fn name(item: Uuid) -> &'static str {
        match item.as_u128() {
            1 | 30 => "Mira Outfit [Legacy]",
            2 | 20 => "Mira Outfit [Legacy] *PBR*",
            5 | 6 => "Mira Hat",
            _ => "something else",
        }
    }

    /// An outfit in two versions, the second unpacked twice, the first also
    /// as the user's own copy, with a hat in two versions, a HUD, an alpha.
    fn cards() -> Groups {
        Groups::new(vec![Group {
            members: ids(&[1, 2]),
            extras: vec![Extra {
                label: "Hat".into(),
                members: ids(&[5, 6]),
                ..Default::default()
            }],
            huds: ids(&[8]),
            alphas: ids(&[9]),
            copies: vec![(id(2), ids(&[20]))],
            variations: vec![Variation {
                folder: id(40),
                label: "mine".into(),
                items: ids(&[30, 31]),
            }],
            ..Default::default()
        }])
    }

    #[test]
    fn a_choice_for_a_card_holds_for_all_its_versions_and_copies() {
        let groups = cards();
        for one in [1, 2, 20, 30] {
            assert_eq!(one_piece(&groups, id(one), name), ids(&[1, 2, 20, 30]), "{one}");
        }
        assert_eq!(one_piece(&groups, id(6), name), ids(&[5, 6]), "the hat's own versions");
        for alone in [8, 9, 31, 77] {
            assert_eq!(one_piece(&groups, id(alone), name), ids(&[alone]), "{alone}");
        }
    }

    #[test]
    fn a_place_given_to_one_version_reaches_the_others() {
        let groups = cards();
        let mut data = Data::default();
        assert!(places_to_share(&data, &groups, name).is_empty());
        data.set_place(id(1), Some(Place::Dress));
        let share = places_to_share(&data, &groups, name);
        assert_eq!(share.keys().copied().collect::<Vec<_>>(), ids(&[2, 20, 30]));
        assert!(share.values().all(|p| *p == Place::Dress));
        for (item, place) in share {
            data.set_place(item, Some(place));
        }
        assert!(places_to_share(&data, &groups, name).is_empty(), "done once");
        // versions the user put on different places stay where they are
        data.set_place(id(2), Some(Place::Top));
        data.set_place(id(20), None);
        assert!(places_to_share(&data, &groups, name).is_empty());
    }

    #[test]
    fn a_fixed_place_counts_before_the_own_place_of_a_category() {
        let groups = cards();
        let mut data = Data::default();
        let party = data.add_category("Party", None).expect("a new category");
        data.set_category_place(&party, true);
        data.set_category(id(1), &party, true);
        assert_eq!(own_places(&data, id(1)), vec![party.clone()]);
        assert!(own_places(&data, id(2)).is_empty());
        data.set_place(id(1), Some(Place::Dress));
        assert_eq!(places_to_share(&data, &groups, name).len(), 3, "moved out of the own place");
        // a version still on the own place keeps the card as it is
        data.set_category(id(2), &party, true);
        assert!(places_to_share(&data, &groups, name).is_empty());
    }

    #[test]
    fn a_group_made_by_hand_shares_no_place_by_itself() {
        let groups = cards();
        let mut data = Data::default();
        data.set_place(id(1), Some(Place::Top));
        data.variant_groups.push(ids(&[1, 2]));
        assert!(places_to_share(&data, &groups, name).is_empty());
    }
}
