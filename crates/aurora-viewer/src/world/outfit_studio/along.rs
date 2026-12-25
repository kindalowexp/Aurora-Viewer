//! What comes off along with a worn piece (Outfit Studio, Aurora's own): a
//! product's card puts its alpha and its HUD on with the piece
//! (`variants::wear_items`), so they leave with it, whether the user takes
//! the piece off (`take_off_list`), picks another version in the card's
//! panel (`left_out`) or puts another piece in its place (`Along`). An
//! alpha left behind would cut holes in the body under the next outfit.
//!
//! One rule says what stays (`uses`): an alpha or a HUD that a card uses
//! which is still worn after the change, the pieces coming on included. So
//! a HUD shared by a top and a skirt goes with the last of them, and a
//! body's or a head's own alpha and HUD stay while the body does, whatever
//! the clothes do. When a piece is replaced, three more stay: what the
//! change itself asks for, what is pinned (the viewer's bridge), and what
//! the user put on by hand (`Data::by_hand`): on its own, not with a piece
//! it goes with (`apart`). What came on in a way the Studio did not see
//! counts as the card's own and comes off.
//!
//! The extras of a replaced card (its bangs, its belt) are not touched
//! here: they follow the rules of their places (`board`), and one that
//! comes off takes its own HUDs along. A change that only adds takes
//! nothing off, so nothing goes along with it.

use super::board::Change;
use super::variants::{Extra, Group, Groups, items_of};
use super::{Data, dedup_by_id};
use std::collections::HashSet;
use uuid::Uuid;

/// The alphas and HUDs put on by hand kept in the file, the oldest
/// forgotten first.
pub const MAX_BY_HAND: usize = 200;

impl Data {
    /// Keeps how the pieces of `wear` came on: those of `apart` by hand
    /// (`along::apart`), the others with what they go with, by hand no longer.
    pub fn note_by_hand(&mut self, wear: &[Uuid], apart: &[Uuid]) {
        self.by_hand.retain(|id| !wear.contains(id) && !apart.contains(id));
        self.by_hand.extend(apart.iter().copied());
        self.sanitize_by_hand();
    }

    /// The pieces put on by hand within the limits: no nil id, each once.
    pub(super) fn sanitize_by_hand(&mut self) {
        self.by_hand.retain(|id| !id.is_nil());
        dedup_by_id(&mut self.by_hand, |id| *id);
        let excess = self.by_hand.len().saturating_sub(MAX_BY_HAND);
        self.by_hand.drain(..excess);
    }
}

/// `ids` of `card`, each followed by its further copies (the product
/// unpacked twice).
fn with_copies<'a>(card: &'a Group, ids: &'a [Uuid]) -> impl Iterator<Item = &'a Uuid> {
    ids.iter().flat_map(move |id| {
        let copies = card.copies.iter().filter(move |(of, _)| of == id).flat_map(|(_, copies)| copies);
        std::iter::once(id).chain(copies)
    })
}

/// The card's main piece in every form: its versions with their copies and
/// their other sides, and the user's own copies.
fn main_pieces(card: &Group) -> impl Iterator<Item = &Uuid> {
    with_copies(card, &card.members)
        .chain(card.together.iter().flat_map(|(_, with)| with))
        .chain(card.variations.iter().flat_map(|v| &v.items))
}

/// An extra of the card in every form.
fn extra_pieces<'a>(card: &'a Group, extra: &'a Extra) -> impl Iterator<Item = &'a Uuid> {
    with_copies(card, &extra.members).chain(extra.together.iter().flat_map(|(_, with)| with))
}

fn is_main(card: &Group, id: Uuid) -> bool {
    main_pieces(card).any(|m| *m == id)
}

/// The extra of the card `id` is a piece of.
fn extra_of(card: &Group, id: Uuid) -> Option<&Extra> {
    card.extras.iter().find(|e| extra_pieces(card, e).any(|m| *m == id))
}

/// Whether `id` is an alpha of the card.
fn alpha_of(card: &Group, id: Uuid) -> bool {
    with_copies(card, &card.alphas).any(|a| *a == id)
}

/// The alphas and HUDs that go with the piece `id` of `card`: the card's
/// for its main piece, an extra's own HUDs and what was drawn for it for the
/// extra, none for a HUD or an alpha itself.
fn of_piece(card: &Group, id: Uuid) -> Vec<Uuid> {
    if let Some(extra) = extra_of(card, id) {
        with_copies(card, &extra.huds)
            .copied()
            .chain(extra.drawn.iter().map(|drawn| drawn.item))
            .collect()
    } else if is_main(card, id) {
        with_copies(card, &card.alphas)
            .chain(with_copies(card, &card.huds))
            .copied()
            .collect()
    } else {
        Vec::new()
    }
}

/// Whether `id` is an alpha or a HUD that goes with the card's main piece.
fn with_main(card: &Group, id: Uuid) -> bool {
    alpha_of(card, id) || with_copies(card, &card.huds).any(|h| *h == id)
}

/// Whether `id` is one of the extra's own HUDs or was drawn for it.
fn with_extra(card: &Group, extra: &Extra, id: Uuid) -> bool {
    with_copies(card, &extra.huds).any(|h| *h == id) || extra.drawn.iter().any(|drawn| drawn.item == id)
}

/// Whether `card` uses the alpha or the HUD `id` while `worn` is worn: one
/// of the card's with its main piece on, an extra's own with the extra on.
fn uses(card: &Group, id: Uuid, worn: &HashSet<Uuid>) -> bool {
    (with_main(card, id) && main_pieces(card).any(|m| worn.contains(m)))
        || card
            .extras
            .iter()
            .any(|e| with_extra(card, e, id) && extra_pieces(card, e).any(|m| worn.contains(m)))
}

/// Whether `id` is an alpha of a card, rather than a HUD: how the window
/// says what went along.
pub fn is_alpha(cards: &Groups, id: Uuid) -> bool {
    cards.all().iter().any(|card| alpha_of(card, id))
}

/// What taking `id` off takes off with it: the whole card for its main
/// piece (versions, extras, HUDs, alpha, all at once), an extra's HUDs
/// with the extra, only itself for a HUD or an alpha. A HUD or an alpha a
/// card that stays worn uses stays too. `cards`: every card, `card` the one
/// of `id`.
pub fn take_off_list(cards: &[Group], card: &Group, id: Uuid, worn: &HashSet<Uuid>) -> Vec<Uuid> {
    let along = if extra_of(card, id).is_none() && is_main(card, id) {
        items_of(card)
    } else {
        of_piece(card, id)
    };
    let stays: HashSet<Uuid> = worn.iter().copied().filter(|w| *w != id && !along.contains(w)).collect();
    let mut out = vec![id];
    for other in along {
        if worn.contains(&other) && !out.contains(&other) && !cards.iter().any(|c| uses(c, other, &stays)) {
            out.push(other);
        }
    }
    out
}

/// What the card wears that `items`, the new picks of its panel, leave out:
/// the other size, the bangs turned off, a HUD let go. A HUD or an alpha
/// another card that stays worn uses stays, and an alpha put on by hand
/// (`by_hand`, `Data::by_hand`), which the panel has no switch for. `card`:
/// the product's card among `cards`; `shown`: the one the panel shows (the
/// card, or an extra's own).
pub fn left_out(cards: &[Group], card: &Group, shown: &Group, items: &[Uuid], worn: &HashSet<Uuid>, by_hand: &[Uuid]) -> Vec<Uuid> {
    let own = items_of(shown);
    let stays: HashSet<Uuid> = worn
        .iter()
        .copied()
        .filter(|w| !own.contains(w))
        .chain(items.iter().copied())
        .collect();
    // the panel decides for its own card, and for the one an extra of it
    // also has alone
    let other = |c: &&Group| !std::ptr::eq(*c, card) && !c.members.iter().any(|m| own.contains(m));
    let mut out: Vec<Uuid> = Vec::new();
    let kept = |id: &Uuid| by_hand.contains(id) && alpha_of(shown, *id);
    for id in &own {
        if worn.contains(id)
            && !items.contains(id)
            && !out.contains(id)
            && !kept(id)
            && !cards.iter().filter(other).any(|c| uses(c, *id, &stays))
        {
            out.push(*id);
        }
    }
    out
}

/// Of the pieces of `wear` that come on, the alphas and HUDs the user puts
/// on by hand: none of the pieces they go with is asked for with them.
/// `asked`: all the change was asked to put on, what is worn already
/// included (a HUD turned on in the panel of a worn card is the card's).
pub fn apart(cards: &Groups, wear: &[Uuid], asked: &[Uuid]) -> Vec<Uuid> {
    let with: HashSet<Uuid> = wear.iter().chain(asked).copied().collect();
    wear.iter()
        .copied()
        .filter(|id| {
            let goes_with = |card: &Group| with_main(card, *id) || card.extras.iter().any(|e| with_extra(card, e, *id));
            cards.all().iter().any(goes_with) && !cards.all().iter().any(|card| uses(card, *id, &with))
        })
        .collect()
}

/// The worn outfit as a replacement reads it: what a planned change takes
/// off along with the pieces it replaces.
pub struct Along<'a> {
    pub cards: &'a Groups,
    pub worn: &'a HashSet<Uuid>,
    pub pinned: &'a HashSet<Uuid>,
    /// `Data::by_hand`.
    pub by_hand: &'a [Uuid],
}

impl Along<'_> {
    /// The alphas and HUDs that come off with the pieces `change` takes
    /// off, in its order; `asked`: the pieces the change is for, which stay.
    fn off(&self, change: &Change, asked: &[Uuid]) -> Vec<Uuid> {
        let after: HashSet<Uuid> = self
            .worn
            .iter()
            .copied()
            .filter(|id| !change.remove.contains(id))
            .chain(change.wear.iter().copied())
            .collect();
        let mut out: Vec<Uuid> = Vec::new();
        for gone in &change.remove {
            let Some(card) = self.cards.card_of(*gone) else {
                continue;
            };
            for id in of_piece(card, *gone) {
                // what the change takes off already is not in `after`
                let goes = after.contains(&id)
                    && !out.contains(&id)
                    && !change.wear.contains(&id)
                    && !asked.contains(&id)
                    && !self.pinned.contains(&id)
                    && !self.by_hand.contains(&id);
                if goes && !self.cards.all().iter().any(|card| uses(card, id, &after)) {
                    out.push(id);
                }
            }
        }
        out
    }

    /// Adds to `change` what comes off along with the pieces it replaces
    /// (`Change::along`), so that it is one step and one Undo. Done again
    /// on a change made longer since, it only adds what that brings.
    pub fn complete(&self, change: &mut Change, asked: &[Uuid]) {
        let off = self.off(change, asked);
        change.along.retain(|id| change.remove.contains(id));
        change.along.extend(off.iter().copied());
        change.remove.extend(off);
    }
}

#[cfg(test)]
mod tests {
    use super::super::board::{Place, Worn};
    use super::super::clash::clashes;
    use super::super::{AT_CLOTHING, AT_OBJECT, ItemInfo, WornItem, wt};
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    fn set(list: &[u128]) -> HashSet<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    fn card(members: &[u128], alphas: &[u128], huds: &[u128]) -> Group {
        Group {
            members: ids(members),
            alphas: ids(alphas),
            huds: ids(huds),
            ..Default::default()
        }
    }

    fn object(n: u128, name: &str, point: u8) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type: AT_OBJECT,
            flags_type: point,
            copy: true,
            folders: Vec::new(),
        }
    }

    fn alpha(n: u128, name: &str) -> ItemInfo {
        ItemInfo {
            asset_type: AT_CLOTHING,
            flags_type: wt::ALPHA,
            ..object(n, name, 0)
        }
    }

    /// A mesh body, two dresses and boots, each with an alpha and a HUD of
    /// its own on a HUD point of its own. The places are set by hand, so the
    /// default rules do not matter here.
    fn closet() -> (Data, Vec<ItemInfo>, Groups) {
        let items = vec![
            object(1, "Mesh Body", 1),
            alpha(2, "Mesh Body Alpha"),
            object(3, "Mesh Body HUD", 31),
            object(10, "Lila Dress", 1),
            alpha(11, "Lila Dress Alpha"),
            object(12, "Lila Dress HUD", 32),
            object(20, "Nova Dress", 1),
            alpha(21, "Nova Dress Alpha"),
            object(22, "Nova Dress HUD", 33),
            object(30, "Wren Boots", 7),
            alpha(31, "Wren Boots Alpha"),
            object(32, "Wren Boots HUD", 34),
        ];
        let mut data = Data::default();
        for (n, place) in [(1, Place::Body), (10, Place::Dress), (20, Place::Dress), (30, Place::Shoes)] {
            data.set_place(id(n), Some(place));
        }
        let cards = Groups::new(vec![
            card(&[1], &[2], &[3]),
            card(&[10], &[11], &[12]),
            card(&[20], &[21], &[22]),
            card(&[30], &[31], &[32]),
        ]);
        (data, items, cards)
    }

    /// The body and the first dress worn with all that goes with them.
    const DRESSED: &[(u128, u8)] = &[(1, 1), (2, 0), (3, 31), (10, 1), (11, 0), (12, 32)];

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

    /// `change` completed for the outfit `on`, the pieces `by_hand` put on
    /// by hand.
    fn completed(cards: &Groups, on: &[u128], by_hand: &[u128], mut change: Change, asked: &[u128]) -> Change {
        let (worn, pinned, by_hand) = (set(on), HashSet::new(), ids(by_hand));
        let along = Along {
            cards,
            worn: &worn,
            pinned: &pinned,
            by_hand: &by_hand,
        };
        along.complete(&mut change, &ids(asked));
        let once = change.clone();
        along.complete(&mut change, &ids(asked));
        assert_eq!(change, once, "done again, it adds nothing");
        change
    }

    fn swap(remove: &[u128], wear: &[u128]) -> Change {
        Change {
            remove: ids(remove),
            wear: ids(wear),
            ..Default::default()
        }
    }

    #[test]
    fn a_replaced_dress_takes_its_alpha_and_its_hud_along_whatever_replaces_it() {
        let (data, items, cards) = closet();
        let on = worn(DRESSED);
        let on_ids: Vec<u128> = DRESSED.iter().map(|(n, _)| *n).collect();
        let pinned = HashSet::new();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let board = Worn {
            data: &data,
            worn: &on,
            pinned: &pinned,
            info,
        };
        let plans = [
            ("a drop", board.drop_item(id(20), Place::Dress, false)),
            ("a card", board.wear_pieces(&ids(&[20, 21, 22]), false)),
            ("a selection", board.wear_items(&ids(&[20, 30]))),
            ("a shuffle", board.swap_places(&[(Place::Dress, id(20))])),
            ("a look", board.wear_look(&ids(&[20]), false)),
            ("a set", board.wear_set(&ids(&[20, 21, 22]), Some(&cards))),
        ];
        for (what, plan) in plans {
            let plan = plan.expect(what);
            assert_eq!(plan.remove, ids(&[10]), "{what}: the plan alone takes the dress off");
            let wear: Vec<Uuid> = plan.wear.clone();
            let change = completed(&cards, &on_ids, &[], plan, &[20]);
            assert_eq!(change.remove, ids(&[10, 11, 12]), "{what}");
            assert_eq!(change.along, ids(&[11, 12]), "{what}");
            assert_eq!(change.wear, wear, "{what}");
            // the drop's warning is about pieces the user may not expect
            assert!(clashes(&data, &on, info, &change, None).is_empty(), "{what}");
        }
    }

    #[test]
    fn an_add_takes_nothing_along() {
        let (mut data, items, cards) = closet();
        let on = worn(DRESSED);
        let on_ids: Vec<u128> = DRESSED.iter().map(|(n, _)| *n).collect();
        let pinned = HashSet::new();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let board = Worn {
            data: &data,
            worn: &on,
            pinned: &pinned,
            info,
        };
        let shift = board.drop_item(id(20), Place::Dress, true).expect("Shift");
        assert!(completed(&cards, &on_ids, &[], shift, &[20]).remove.is_empty());
        data.view.add_places.insert(Place::Dress);
        let board = Worn {
            data: &data,
            worn: &on,
            pinned: &pinned,
            info,
        };
        let locked = board.wear_pieces(&ids(&[20, 21, 22]), false).expect("a place locked to add");
        let locked = completed(&cards, &on_ids, &[], locked, &[20, 21, 22]);
        assert!(locked.remove.is_empty() && locked.along.is_empty());
    }

    #[test]
    fn what_another_worn_piece_or_a_new_one_uses_stays() {
        // the boots use the dress's alpha, the new dress its HUD
        let cards = Groups::new(vec![
            card(&[10], &[11], &[12]),
            card(&[30], &[11], &[32]),
            card(&[20], &[21], &[12]),
        ]);
        let boots = completed(&cards, &[10, 11, 12, 30], &[], swap(&[10], &[50]), &[50]);
        assert_eq!(boots.remove, ids(&[10, 12]), "the boots keep the alpha");
        let new = completed(&cards, &[10, 11, 12], &[], swap(&[10], &[20, 21]), &[20, 21, 12]);
        assert_eq!(new.remove, ids(&[10, 11]), "the new dress keeps the HUD");
        // both gone in one change: nothing keeps the alpha they share
        let both = completed(&cards, &[10, 11, 12, 30, 32], &[], swap(&[10, 30], &[50]), &[50]);
        assert_eq!(both.remove, ids(&[10, 30, 11, 12, 32]));
        // a look that holds the HUD without its dress asks for it
        let look = completed(&cards, &[10, 11, 12], &[], swap(&[10], &[50]), &[50, 12]);
        assert_eq!(look.remove, ids(&[10, 11]));
    }

    #[test]
    fn the_bodys_own_alpha_and_hud_stay_whatever_the_clothes_do() {
        // the dress's folder also holds the body's alpha
        let cards = Groups::new(vec![card(&[1], &[2], &[3]), card(&[10], &[11, 2], &[3])]);
        let change = completed(&cards, &[1, 2, 3, 10, 11], &[], swap(&[10], &[20]), &[20]);
        assert_eq!(change.remove, ids(&[10, 11]));
        // another body takes the old one's along
        let body = completed(&cards, &[1, 2, 3], &[], swap(&[1], &[5]), &[5]);
        assert_eq!(body.remove, ids(&[1, 2, 3]));
    }

    #[test]
    fn what_is_pinned_or_put_on_by_hand_stays() {
        let cards = Groups::new(vec![card(&[10], &[11], &[12])]);
        let by_hand = completed(&cards, &[10, 11, 12], &[11], swap(&[10], &[20]), &[20]);
        assert_eq!(by_hand.along, ids(&[12]));
        let (on, pinned) = (set(&[10, 11, 12]), set(&[12]));
        let mut change = swap(&[10], &[20]);
        Along {
            cards: &cards,
            worn: &on,
            pinned: &pinned,
            by_hand: &[],
        }
        .complete(&mut change, &ids(&[20]));
        assert_eq!(change.remove, ids(&[10, 11]));
    }

    #[test]
    fn another_version_of_the_card_keeps_what_goes_with_it() {
        let mut dress = card(&[10, 13], &[11], &[12]);
        dress.copies = vec![(id(12), ids(&[15]))];
        let cards = Groups::new(vec![dress]);
        let size = completed(&cards, &[10, 11, 12], &[], swap(&[10], &[13]), &[13]);
        assert_eq!(size.remove, ids(&[10]));
        // the HUD worn is the second one unpacked
        let other = completed(&cards, &[10, 11, 15], &[], swap(&[10], &[20]), &[20]);
        assert_eq!(other.remove, ids(&[10, 11, 15]));
    }

    /// A made-up hair in two sizes with bangs, a crown that also has a card
    /// alone and a HUD of its own, two HUDs and an alpha.
    fn hair() -> Vec<Group> {
        let mut hair = card(&[1, 2], &[40], &[30, 31]);
        hair.extras = vec![
            Extra {
                label: "Bangs".to_owned(),
                on: true,
                members: ids(&[10]),
                ..Default::default()
            },
            Extra {
                label: "Crown".to_owned(),
                alone: true,
                members: ids(&[20, 21]),
                huds: ids(&[22]),
                ..Default::default()
            },
        ];
        let crown = Group {
            alone: true,
            ..card(&[20, 21], &[], &[22])
        };
        vec![hair, crown]
    }

    #[test]
    fn a_replaced_extra_takes_only_its_own_huds_along() {
        let cards = Groups::new(hair());
        let crown = completed(&cards, &[2, 10, 21, 22, 30, 40], &[], swap(&[21], &[60]), &[60]);
        assert_eq!(crown.remove, ids(&[21, 22]), "the hair keeps its HUD and its alpha");
        // the hair replaced, the crown left on by its place keeps its HUD
        let hair = completed(&cards, &[2, 10, 21, 22, 30, 40], &[], swap(&[2, 10], &[60]), &[60]);
        assert_eq!(hair.remove, ids(&[2, 10, 40, 30]));
    }

    #[test]
    fn taking_the_card_off_takes_everything_but_a_shared_hud() {
        let mut all = hair();
        all.push(card(&[70], &[], &[30]));
        // the other card is not worn: the HUD comes off with the hair
        assert_eq!(take_off_list(&all, &all[0], id(2), &set(&[2, 10, 30, 40])), ids(&[2, 10, 30, 40]));
        // worn, it keeps the HUD they share
        assert_eq!(take_off_list(&all, &all[0], id(2), &set(&[2, 10, 30, 40, 70])), ids(&[2, 10, 40]));
        // a HUD alone; an extra with its own HUD, its card alone or not
        let worn = set(&[2, 21, 22, 30]);
        assert_eq!(take_off_list(&all, &all[0], id(30), &worn), ids(&[30]));
        assert_eq!(take_off_list(&all, &all[0], id(21), &worn), ids(&[21, 22]));
        assert_eq!(take_off_list(&all, &all[0], id(2), &worn), ids(&[2, 21, 22, 30]));
    }

    #[test]
    fn new_picks_leave_out_the_rest_of_the_card() {
        let mut all = hair();
        all.push(card(&[70], &[], &[30]));
        let worn = set(&[1, 10, 20, 22, 30, 31, 40, 70]);
        // the other size, no bangs, no crown, no HUD: the shared HUD stays
        let off = left_out(&all, &all[0], &all[0], &ids(&[2, 40]), &worn, &[]);
        assert_eq!(off, ids(&[1, 10, 20, 22, 31]));
        // an alpha the new picks do not bring goes, unless put on by hand
        let off = |by_hand: &[u128]| left_out(&all, &all[0], &all[0], &ids(&[2]), &worn, &ids(by_hand));
        assert_eq!(off(&[]), ids(&[1, 10, 20, 22, 31, 40]));
        assert_eq!(off(&[31, 40]), ids(&[1, 10, 20, 22, 31]));
        // the crown's own panel, its HUD let go
        let crown = all[1].clone();
        assert_eq!(left_out(&all, &all[0], &crown, &ids(&[21]), &worn, &[]), ids(&[20, 22]));
    }

    #[test]
    fn an_alpha_put_on_without_its_piece_is_by_hand() {
        let (_, _, cards) = closet();
        assert_eq!(apart(&cards, &ids(&[11]), &ids(&[11])), ids(&[11]));
        assert!(apart(&cards, &ids(&[10, 11, 12]), &ids(&[10, 11, 12])).is_empty());
        // turned on in the panel of the worn card
        assert!(apart(&cards, &ids(&[12]), &ids(&[10, 12])).is_empty());
        // picked with a piece it does not go with, and pieces of no card
        assert_eq!(apart(&cards, &ids(&[11, 30, 99]), &ids(&[11, 30, 99])), ids(&[11]));
        let extras = Groups::new(hair());
        assert_eq!(
            apart(&extras, &ids(&[22]), &ids(&[22, 2])),
            ids(&[22]),
            "the crown's, not the hair's"
        );
        assert!(apart(&extras, &ids(&[21, 22]), &ids(&[21, 22])).is_empty());
    }

    #[test]
    fn what_was_put_on_by_hand_is_kept_until_it_comes_on_with_its_piece() {
        let mut data = Data::default();
        let text = serde_json::to_string(&data).expect("json");
        assert!(!text.contains("by_hand"), "left out of the file while empty");
        data.note_by_hand(&ids(&[11, 30]), &ids(&[11]));
        assert_eq!(data.by_hand, ids(&[11]));
        let back: Data = serde_json::from_str(&serde_json::to_string(&data).expect("json")).expect("parse");
        assert_eq!(back.by_hand, ids(&[11]));
        data.note_by_hand(&ids(&[20]), &[]);
        assert_eq!(data.by_hand, ids(&[11]), "another change leaves it");
        data.note_by_hand(&ids(&[10, 11]), &[]);
        assert!(data.by_hand.is_empty());
        let many: Vec<Uuid> = (1..=MAX_BY_HAND as u128 + 5).map(id).collect();
        data.note_by_hand(&many, &many);
        assert_eq!(data.by_hand.len(), MAX_BY_HAND);
        assert_eq!(data.by_hand.first(), Some(&id(6)), "the oldest go first");
        data.by_hand = vec![Uuid::nil(), id(1), id(1)];
        data.sanitize();
        assert_eq!(data.by_hand, ids(&[1]));
    }
}
