//! What a moment of the Studio's history stands for in its list: the pieces
//! the change that led to it put on, and those it took off. A moment keeps
//! the whole outfit; the one before it says what was new. The row shows
//! that, the pieces that tell the moments apart, instead of the hair and the
//! body every moment shares. Aurora's own.

use super::WornItem;
use super::board::Place;
use std::collections::HashSet;
use uuid::Uuid;

/// What the change that led to a moment did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recall {
    /// The pieces the moment wears that the one before it did not, in the
    /// moment's order. For the oldest moment, which nothing came before,
    /// everything it wore.
    pub on: Vec<Uuid>,
    /// The pieces of the moment before it that it no longer wears, in that
    /// moment's order.
    pub off: Vec<Uuid>,
}

/// What came with `moment`, after `before`; `None` for the oldest one. An
/// item worn on another point in both counts as unchanged: the row is about
/// pieces, not points.
pub fn recall(moment: &[WornItem], before: Option<&[WornItem]>) -> Recall {
    let before = before.unwrap_or_default();
    let then: HashSet<Uuid> = before.iter().map(|w| w.item).collect();
    let now: HashSet<Uuid> = moment.iter().map(|w| w.item).collect();
    let mut seen = HashSet::new();
    let on = moment
        .iter()
        .map(|w| w.item)
        .filter(|id| !then.contains(id) && seen.insert(*id))
        .collect();
    let off = before
        .iter()
        .map(|w| w.item)
        .filter(|id| !now.contains(id) && seen.insert(*id))
        .collect();
    Recall { on, off }
}

/// How telling a piece of a place is in a row of pictures: what the look
/// shows first (hair, clothes, shoes, jewellery), then the body, then the
/// alphas and HUDs, which nobody tells a look by.
pub fn rank(place: Place) -> u8 {
    match place {
        Place::Hair
        | Place::Top
        | Place::Bottom
        | Place::Dress
        | Place::Underwear
        | Place::Stockings
        | Place::Shoes
        | Place::Jewelry
        | Place::Accessories => 0,
        Place::Body => 1,
        Place::Alpha => 2,
        Place::Hud => 3,
    }
}

/// The `n` pieces of `items` a row shows, the most telling first (`rank`,
/// lower first; `None` leaves a piece out: one the viewer keeps on, or no
/// longer in the inventory), in their order within a rank.
pub fn faces(items: &[Uuid], rank: impl Fn(Uuid) -> Option<u8>, n: usize) -> Vec<Uuid> {
    let mut ranked: Vec<(u8, Uuid)> = items.iter().filter_map(|id| rank(*id).map(|r| (r, *id))).collect();
    // stable: the order within a rank stays the moment's
    ranked.sort_by_key(|(r, _)| *r);
    ranked.into_iter().take(n).map(|(_, id)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn worn(list: &[u128]) -> Vec<WornItem> {
        list.iter()
            .map(|n| WornItem {
                item: id(*n),
                ..WornItem::default()
            })
            .collect()
    }

    #[test]
    fn a_swap_shows_the_new_piece_and_the_one_it_replaced() {
        // shoes 4 replaced by shoes 5; hair 1 and top 2 stayed
        let r = recall(&worn(&[1, 2, 5]), Some(&worn(&[1, 2, 4])));
        assert_eq!(r.on, vec![id(5)]);
        assert_eq!(r.off, vec![id(4)]);
    }

    #[test]
    fn a_piece_only_added_takes_nothing_off() {
        let r = recall(&worn(&[1, 2, 7]), Some(&worn(&[1, 2])));
        assert_eq!(r.on, vec![id(7)]);
        assert!(r.off.is_empty());
    }

    #[test]
    fn the_oldest_moment_stands_for_all_it_wore() {
        let r = recall(&worn(&[1, 2]), None);
        assert_eq!(r.on, vec![id(1), id(2)]);
        assert!(r.off.is_empty());
    }

    #[test]
    fn the_same_state_changes_nothing_and_a_new_point_is_no_change() {
        assert_eq!(recall(&worn(&[1, 2]), Some(&worn(&[2, 1]))), Recall::default());
        let mut moved = worn(&[1, 2]);
        moved[1].point = 9;
        assert_eq!(recall(&moved, Some(&worn(&[1, 2]))), Recall::default());
    }

    #[test]
    fn a_piece_worn_twice_shows_once() {
        let r = recall(&worn(&[3, 3, 1]), Some(&worn(&[1])));
        assert_eq!(r.on, vec![id(3)]);
    }

    #[test]
    fn the_most_telling_pieces_come_first_in_their_order() {
        let items: Vec<Uuid> = [1, 2, 3, 4, 5].iter().map(|n| id(*n)).collect();
        // 1 a HUD, 2 a top, 3 the body, 4 kept on by the viewer, 5 shoes
        let by_place = |item: Uuid| match item.as_u128() {
            1 => Some(rank(Place::Hud)),
            2 => Some(rank(Place::Top)),
            3 => Some(rank(Place::Body)),
            5 => Some(rank(Place::Shoes)),
            _ => None,
        };
        assert_eq!(faces(&items, by_place, 3), vec![id(2), id(5), id(3)]);
        assert_eq!(faces(&items, by_place, 2), vec![id(2), id(5)]);
        assert_eq!(
            faces(&items, by_place, 9),
            vec![id(2), id(5), id(3), id(1)],
            "the one kept on is left out"
        );
        assert!(faces(&items, by_place, 0).is_empty());
    }

    #[test]
    fn alphas_and_huds_come_after_the_body() {
        assert!(rank(Place::Hair) < rank(Place::Body));
        assert!(rank(Place::Accessories) < rank(Place::Body));
        assert!(rank(Place::Body) < rank(Place::Alpha));
        assert!(rank(Place::Alpha) < rank(Place::Hud));
    }
}
