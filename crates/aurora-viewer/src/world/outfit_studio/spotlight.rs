//! What the middle of the Studio's look shows (`ui/outfit_studio/spotlight.rs`):
//! the piece that just came on, the saved look the worn outfit is, and the
//! order the worn pieces' pictures take in its mosaic. Aurora's own: none of
//! the reference viewers has a Studio.
//!
//! A saved look is recognised from its wearables alone
//! (`inventory::outfit_contents`, what the Looks tab reads to mark a look
//! as worn), with the body, the alphas and the HUDs left out: wearing a
//! look in the Studio keeps the body, and the side panel turns alphas and
//! HUDs off, so neither makes the outfit another look.

use std::collections::HashSet;
use uuid::Uuid;

/// More items than this coming on at once are a look or a set, not a piece:
/// the middle shows the whole look again.
pub const PUT_ON_MAX: usize = 3;
/// The share of the worn pieces a saved look holds at least to be the look
/// worn, two in three: a look of only the hair is not the outfit.
const LOOK_SHARE: (usize, usize) = (2, 3);

/// The items of `now` that are not in `before`, in the order of `now`.
pub fn came_on(before: &HashSet<Uuid>, now: impl IntoIterator<Item = Uuid>) -> Vec<Uuid> {
    let mut out: Vec<Uuid> = Vec::new();
    for id in now {
        if !before.contains(&id) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// What came on since the outfit was last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// Nothing the middle shows.
    Nothing,
    /// One piece, or a few (a top with its alpha): the first that can be shown.
    Piece(Uuid),
    /// A whole look, or a set.
    Look,
}

/// What `came` (`came_on`) means for the middle: `shown` tells the items it
/// may show (not the bridge, nor an alpha or a HUD the side panel turned on).
pub fn arrival(came: &[Uuid], shown: impl Fn(Uuid) -> bool) -> Arrival {
    if came.len() > PUT_ON_MAX {
        return Arrival::Look;
    }
    came.iter().copied().find(|id| shown(*id)).map_or(Arrival::Nothing, Arrival::Piece)
}

/// The saved look the worn outfit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookMatch {
    pub look: Uuid,
    /// The worn pieces that are not in the look.
    pub extra: usize,
}

/// The saved look of `looks` (each with its `outfit_contents`) that the worn
/// `pieces` are: every wearable of it worn, but those `ignored` says do not
/// count (the body, alphas, HUDs, the bridge), and two in three of the worn
/// pieces in it at least. The look holding the most of them wins, the first
/// one listed on a tie (the caller lists the base outfit first).
pub fn matching_look(looks: &[(Uuid, Vec<Uuid>)], pieces: &HashSet<Uuid>, ignored: impl Fn(Uuid) -> bool) -> Option<LookMatch> {
    if pieces.is_empty() {
        return None;
    }
    let needed = (pieces.len() * LOOK_SHARE.0).div_ceil(LOOK_SHARE.1).max(1);
    let mut best: Option<(usize, LookMatch)> = None;
    for (look, items) in looks {
        // counted first: most looks stop here, before `ignored` reads an item
        let hits = items.iter().filter(|id| pieces.contains(*id)).count();
        if hits < needed || best.is_some_and(|(most, _)| hits <= most) {
            continue;
        }
        if items.iter().any(|id| !pieces.contains(id) && !ignored(*id)) {
            continue;
        }
        best = Some((
            hits,
            LookMatch {
                look: *look,
                extra: pieces.len().saturating_sub(hits),
            },
        ));
    }
    best.map(|(_, found)| found)
}

/// The worn pieces in the order of the mosaic: the first of each group (one
/// group per place, the most telling place first), then the second of each,
/// and so on, so that four pictures show four places rather than four rings.
pub fn mosaic(groups: &[Vec<Uuid>]) -> Vec<Uuid> {
    let longest = groups.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..longest {
        out.extend(groups.iter().filter_map(|g| g.get(i)).copied());
    }
    out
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

    #[test]
    fn what_came_on_keeps_the_outfits_order() {
        let before = set(&[1, 2, 3]);
        assert_eq!(came_on(&before, [id(1), id(5), id(2), id(4)]), vec![id(5), id(4)]);
        assert!(came_on(&before, [id(3), id(1)]).is_empty(), "something taken off brings nothing");
        assert_eq!(came_on(&before, [id(6), id(6)]), vec![id(6)], "each item once");
    }

    #[test]
    fn a_piece_or_two_is_shown_and_a_look_is_not() {
        let any = |_: Uuid| true;
        assert_eq!(arrival(&[], any), Arrival::Nothing);
        assert_eq!(arrival(&[id(7)], any), Arrival::Piece(id(7)));
        assert_eq!(
            arrival(&[id(8), id(7)], |i| i == id(7)),
            Arrival::Piece(id(7)),
            "the first one that can be shown: an alpha that came with a top is passed over"
        );
        assert_eq!(arrival(&[id(8)], |_| false), Arrival::Nothing, "only an alpha or a HUD");
        let look: Vec<Uuid> = (1..=PUT_ON_MAX as u128 + 1).map(id).collect();
        assert_eq!(arrival(&look, any), Arrival::Look);
    }

    #[test]
    fn the_look_worn_holds_every_piece_but_the_body() {
        let pieces = set(&[1, 2, 3]);
        let body = |i: Uuid| i == id(50) || i == id(51);
        let looks = [(id(100), vec![id(1), id(2), id(3), id(50)])];
        assert_eq!(
            matching_look(&looks, &pieces, body),
            Some(LookMatch { look: id(100), extra: 0 }),
            "a body of its own that is not worn does not count"
        );
        let looks = [(id(100), vec![id(1), id(2), id(3), id(4)])];
        assert_eq!(matching_look(&looks, &pieces, body), None, "a piece of it is not worn");
        assert_eq!(matching_look(&looks, &HashSet::new(), body), None, "nothing worn");
    }

    #[test]
    fn a_look_with_a_piece_added_is_still_the_look() {
        let pieces = set(&[1, 2, 3, 4]);
        let looks = [(id(100), vec![id(1), id(2), id(3)])];
        assert_eq!(
            matching_look(&looks, &pieces, |_| false),
            Some(LookMatch { look: id(100), extra: 1 })
        );
        let hair_only = [(id(101), vec![id(1)])];
        assert_eq!(
            matching_look(&hair_only, &pieces, |_| false),
            None,
            "a look of one piece out of four is not the outfit"
        );
    }

    #[test]
    fn the_look_holding_the_most_wins_and_the_first_on_a_tie() {
        let pieces = set(&[1, 2, 3, 4, 5, 6]);
        let looks = [
            (id(100), vec![id(1), id(2), id(3), id(4)]),
            (id(101), vec![id(1), id(2), id(3), id(4), id(5)]),
            (id(102), vec![id(2), id(3), id(4), id(5), id(6)]),
        ];
        assert_eq!(matching_look(&looks, &pieces, |_| false).map(|m| m.look), Some(id(101)));
        let none = |_: Uuid| false;
        assert_eq!(matching_look(&looks[..1], &pieces, none).map(|m| m.extra), Some(2));
    }

    #[test]
    fn the_mosaic_shows_one_of_each_place_first() {
        let groups = [vec![id(1)], vec![], vec![id(2), id(3), id(4)], vec![id(5), id(6)]];
        assert_eq!(mosaic(&groups), vec![id(1), id(2), id(5), id(3), id(6), id(4)]);
        assert!(mosaic(&[]).is_empty());
    }
}
