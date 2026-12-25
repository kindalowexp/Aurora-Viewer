//! The Studio's Shuffle: a new mix from the wardrobe on the places the user
//! has not locked, to find new combinations fast. Aurora's own. Only the
//! places that hold one thing at a time change (hair, top, bottom, dress,
//! shoes); the body, alphas, HUDs, jewellery, accessories and the user's own
//! places are never touched. A dress and a top with a bottom exclude each
//! other as on the board (`Place::clears`): a locked top or bottom keeps
//! the dress out, a locked dress keeps the top and the bottom as they are.
//! The change itself is planned by `board::Worn::swap_places`.

use super::board::Place;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// The places a shuffle may change, in the order it draws them.
pub const PLACES: [Place; 5] = [Place::Hair, Place::Top, Place::Bottom, Place::Dress, Place::Shoes];

/// A place the user may lock against the shuffle.
pub fn lockable(place: Place) -> bool {
    PLACES.contains(&place)
}

/// A small seeded generator, SplitMix64 (Steele, Lea and Flood, "Fast
/// splittable pseudorandom number generators", 2014): the same seed gives
/// the same mix, so the tests know what it picks; the window seeds it from
/// the clock.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n`; 0 when `n` is 0.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }
}

/// The new item of each place a shuffle changes, hair first, shoes last.
/// `candidates` are the items each place may take, `held` what each place
/// holds now: what a place holds is never its new item, and a place with
/// nothing new to take stays as it is. The top with the bottom on one side
/// and the dress on the other are one choice, made at random when both can
/// be worn, so that the outfit is a dress or a top with a bottom, never half
/// of one: the top and the bottom are chosen only when each of them is new
/// or stays on.
pub fn picks(
    candidates: &BTreeMap<Place, Vec<Uuid>>,
    locked: &BTreeSet<Place>,
    held: &BTreeMap<Place, Vec<Uuid>>,
    seed: u64,
) -> Vec<(Place, Uuid)> {
    let mut rng = Rng::new(seed);
    let holds = |place: Place| held.get(&place).is_some_and(|items| !items.is_empty());
    let fresh = |place: Place| -> Vec<Uuid> {
        if locked.contains(&place) {
            return Vec::new();
        }
        let now = held.get(&place);
        candidates
            .get(&place)
            .into_iter()
            .flatten()
            .copied()
            .filter(|id| !now.is_some_and(|items| items.contains(id)))
            .collect()
    };
    let mut out = Vec::new();
    draw(&mut rng, Place::Hair, &fresh(Place::Hair), &mut out);
    let (top, bottom, dress) = (fresh(Place::Top), fresh(Place::Bottom), fresh(Place::Dress));
    let separates = !locked.contains(&Place::Dress)
        && (!top.is_empty() || holds(Place::Top))
        && (!bottom.is_empty() || holds(Place::Bottom))
        && (!top.is_empty() || !bottom.is_empty());
    let one_piece = !dress.is_empty() && !locked.contains(&Place::Top) && !locked.contains(&Place::Bottom);
    let wear_dress = match (separates, one_piece) {
        (true, true) => rng.below(2) == 0,
        (false, true) => true,
        _ => false,
    };
    if wear_dress {
        draw(&mut rng, Place::Dress, &dress, &mut out);
    } else if separates {
        draw(&mut rng, Place::Top, &top, &mut out);
        draw(&mut rng, Place::Bottom, &bottom, &mut out);
    }
    draw(&mut rng, Place::Shoes, &fresh(Place::Shoes), &mut out);
    out
}

/// One item of `from` for `place`, none when `from` is empty.
fn draw(rng: &mut Rng, place: Place, from: &[Uuid], out: &mut Vec<(Place, Uuid)>) {
    if !from.is_empty() {
        out.push((place, from[rng.below(from.len())]));
    }
}

#[cfg(test)]
mod tests {
    use super::super::board::{Refusal, Worn, board};
    use super::super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, Data, ItemInfo, WornItem, wt};
    use super::*;
    use std::collections::HashSet;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    /// Two or three items for every place, and one of each worn: hair 1,
    /// top 2, bottom 3, shoes 4; no dress worn.
    fn wardrobe() -> (BTreeMap<Place, Vec<Uuid>>, BTreeMap<Place, Vec<Uuid>>) {
        let candidates: BTreeMap<Place, Vec<Uuid>> = [
            (Place::Hair, ids(&[10, 11, 12])),
            (Place::Top, ids(&[20, 21, 22])),
            (Place::Bottom, ids(&[30, 31])),
            (Place::Dress, ids(&[40, 41])),
            (Place::Shoes, ids(&[50, 51, 52])),
        ]
        .into_iter()
        .collect();
        let held: BTreeMap<Place, Vec<Uuid>> = [
            (Place::Hair, ids(&[1])),
            (Place::Top, ids(&[2])),
            (Place::Bottom, ids(&[3])),
            (Place::Shoes, ids(&[4])),
        ]
        .into_iter()
        .collect();
        (candidates, held)
    }

    fn set(places: &[Place]) -> BTreeSet<Place> {
        places.iter().copied().collect()
    }

    fn places_of(picks: &[(Place, Uuid)]) -> BTreeSet<Place> {
        picks.iter().map(|(p, _)| *p).collect()
    }

    #[test]
    fn locked_places_never_change() {
        let (candidates, held) = wardrobe();
        let locked = set(&[Place::Hair, Place::Shoes]);
        for seed in 0..64 {
            let picks = picks(&candidates, &locked, &held, seed);
            let places = places_of(&picks);
            assert!(
                !places.contains(&Place::Hair) && !places.contains(&Place::Shoes),
                "seed {seed}: {picks:?}"
            );
            assert!(!places.is_empty(), "seed {seed}: the clothes still change");
        }
        let all = set(&PLACES);
        assert!(picks(&candidates, &all, &held, 7).is_empty());
    }

    #[test]
    fn a_dress_and_a_top_with_a_bottom_exclude_each_other() {
        let (candidates, held) = wardrobe();
        let (mut dresses, mut separates) = (0, 0);
        for seed in 0..200 {
            let places = places_of(&picks(&candidates, &BTreeSet::new(), &held, seed));
            assert!(places.contains(&Place::Hair) && places.contains(&Place::Shoes));
            if places.contains(&Place::Dress) {
                assert!(!places.contains(&Place::Top) && !places.contains(&Place::Bottom), "seed {seed}");
                dresses += 1;
            } else {
                assert!(places.contains(&Place::Top) && places.contains(&Place::Bottom), "seed {seed}");
                separates += 1;
            }
        }
        assert!(
            dresses > 0 && separates > 0,
            "both are drawn: {dresses} dresses, {separates} separates"
        );
    }

    #[test]
    fn a_locked_top_or_bottom_keeps_the_dress_out_and_a_locked_dress_keeps_them() {
        let (candidates, held) = wardrobe();
        for seed in 0..64 {
            let places = places_of(&picks(&candidates, &set(&[Place::Top]), &held, seed));
            assert!(!places.contains(&Place::Dress) && !places.contains(&Place::Top), "seed {seed}");
            assert!(places.contains(&Place::Bottom), "seed {seed}: the bottom still changes");
            let places = places_of(&picks(&candidates, &set(&[Place::Bottom]), &held, seed));
            assert!(!places.contains(&Place::Dress) && places.contains(&Place::Top), "seed {seed}");
            let places = places_of(&picks(&candidates, &set(&[Place::Dress]), &held, seed));
            assert!(
                !places.contains(&Place::Dress) && !places.contains(&Place::Top) && !places.contains(&Place::Bottom),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn a_place_without_candidates_stays() {
        let (mut candidates, mut held) = wardrobe();
        candidates.remove(&Place::Hair);
        // the only shoes are the ones worn now
        candidates.insert(Place::Shoes, ids(&[4]));
        // in a dress, no bottom to take: a new dress or nothing, never a top alone
        candidates.remove(&Place::Bottom);
        held.remove(&Place::Bottom);
        held.remove(&Place::Top);
        held.insert(Place::Dress, ids(&[5]));
        for seed in 0..64 {
            let picks = picks(&candidates, &BTreeSet::new(), &held, seed);
            assert_eq!(places_of(&picks), set(&[Place::Dress]), "seed {seed}: {picks:?}");
            assert!(picks.iter().all(|(_, item)| *item != id(5)), "the dress worn is not its new one");
        }
        candidates.remove(&Place::Dress);
        assert!(picks(&candidates, &BTreeSet::new(), &held, 3).is_empty());
    }

    #[test]
    fn the_same_seed_gives_the_same_mix() {
        let (candidates, held) = wardrobe();
        let first = picks(&candidates, &BTreeSet::new(), &held, 42);
        assert_eq!(first, picks(&candidates, &BTreeSet::new(), &held, 42));
        let differs = (0..32).any(|seed| picks(&candidates, &BTreeSet::new(), &held, seed) != first);
        assert!(differs, "other seeds give other mixes");
        for (place, item) in &first {
            assert!(candidates[place].contains(item), "{item} is a candidate of {place:?}");
        }
    }

    #[test]
    fn the_generator_stays_in_range() {
        let mut rng = Rng::new(0);
        assert_eq!(rng.below(0), 0);
        assert!((0..1000).all(|_| rng.below(3) < 3));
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

    fn clothing(n: u128, name: &str, kind: u8) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type: AT_CLOTHING,
            flags_type: kind,
            copy: true,
            folders: Vec::new(),
        }
    }

    fn worn(list: &[(u128, u8)]) -> Vec<WornItem> {
        list.iter()
            .map(|(n, point)| WornItem {
                item: id(*n),
                point: *point,
                layer: 0,
            })
            .collect()
    }

    /// A body (shape and mesh body), hair 4, top 5, bottom 6, sneakers 7 and
    /// a ring 8 worn; in the wardrobe hair 20, boots 21, a dress 22, a
    /// shirt 30 and pants 31. The objects' places are set by hand, so the
    /// default rules do not matter here.
    fn closet() -> (Data, Vec<ItemInfo>) {
        let items = vec![
            ItemInfo {
                asset_type: AT_BODYPART,
                ..object(1, "Shape", wt::SHAPE)
            },
            object(2, "Mesh Body", 1),
            object(4, "Long Hair", 2),
            object(5, "Silk Blouse", 6),
            object(6, "Skinny Jeans", 1),
            object(7, "Sneakers", 7),
            object(8, "Gold Ring", 41),
            object(20, "Short Hair", 2),
            object(21, "Leather Boots", 7),
            object(22, "Summer Dress", 1),
            clothing(30, "Old Shirt", wt::SHIRT),
            clothing(31, "Old Pants", wt::PANTS),
        ];
        let mut data = Data::default();
        for (n, place) in [
            (2, Place::Body),
            (4, Place::Hair),
            (5, Place::Top),
            (6, Place::Bottom),
            (7, Place::Shoes),
            (8, Place::Jewelry),
            (20, Place::Hair),
            (21, Place::Shoes),
            (22, Place::Dress),
        ] {
            data.set_place(id(n), Some(place));
        }
        (data, items)
    }

    #[test]
    fn the_change_takes_off_exactly_what_the_swapped_places_held() {
        let (data, items) = closet();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let on = worn(&[(1, 0), (2, 1), (4, 2), (5, 6), (6, 1), (7, 7), (8, 41)]);
        let pinned = HashSet::new();
        let w = Worn {
            data: &data,
            worn: &on,
            pinned: &pinned,
            info,
        };
        let hair_shoes = w
            .swap_places(&[(Place::Hair, id(20)), (Place::Shoes, id(21))])
            .expect("hair and shoes");
        assert_eq!(hair_shoes.wear, ids(&[20, 21]));
        assert_eq!(hair_shoes.remove, ids(&[4, 7]), "the body, top, bottom and ring stay");
        assert_eq!(hair_shoes.replaced, vec![Place::Hair, Place::Shoes]);
        let dress = w.swap_places(&[(Place::Dress, id(22))]).expect("dress");
        assert_eq!(dress.remove, ids(&[5, 6]));
        assert_eq!(dress.replaced, vec![Place::Top, Place::Bottom]);
        assert_eq!(w.swap_places(&[(Place::Hair, id(4))]), Err(Refusal::AlreadyOn));
        assert_eq!(
            w.swap_places(&[(Place::Hair, id(21))]),
            Err(Refusal::WrongPlace { belongs: Place::Shoes })
        );
        assert_eq!(
            w.swap_places(&[(Place::Jewelry, id(8))]),
            Err(Refusal::WrongPlace { belongs: Place::Jewelry }),
            "only the places that hold one thing"
        );

        // in the dress: a new top and bottom take it off once
        let in_dress = worn(&[(1, 0), (2, 1), (4, 2), (22, 1), (7, 7), (8, 41)]);
        let w = Worn {
            data: &data,
            worn: &in_dress,
            pinned: &pinned,
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        let separates = w.swap_places(&[(Place::Top, id(30)), (Place::Bottom, id(31))]).expect("separates");
        assert_eq!(separates.wear, ids(&[30, 31]));
        assert_eq!(separates.remove, ids(&[22]));
        assert_eq!(separates.replaced, vec![Place::Dress]);
    }

    #[test]
    fn a_shuffle_swaps_only_the_places_it_picked() {
        let (data, items) = closet();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let on = worn(&[(1, 0), (2, 1), (4, 2), (5, 6), (6, 1), (7, 7), (8, 41)]);
        let pinned = HashSet::new();
        let held = board(&data, &on, &pinned, info);
        let candidates: BTreeMap<Place, Vec<Uuid>> = [
            (Place::Hair, ids(&[20])),
            (Place::Shoes, ids(&[21])),
            (Place::Dress, ids(&[22])),
            (Place::Top, ids(&[30])),
            (Place::Bottom, ids(&[31])),
        ]
        .into_iter()
        .collect();
        let w = Worn {
            data: &data,
            worn: &on,
            pinned: &pinned,
            info,
        };
        for seed in 0..32u64 {
            let locked = if seed.is_multiple_of(2) {
                set(&[Place::Hair])
            } else {
                BTreeSet::new()
            };
            let picks = picks(&candidates, &locked, &held, seed);
            let change = w.swap_places(&picks).expect("a shuffle within the limits");
            let swapped: BTreeSet<Place> = picks
                .iter()
                .flat_map(|(p, _)| std::iter::once(*p).chain(p.clears().iter().copied()))
                .collect();
            let expected: BTreeSet<Uuid> = swapped.iter().flat_map(|p| held.get(p).into_iter().flatten().copied()).collect();
            let removed: BTreeSet<Uuid> = change.remove.iter().copied().collect();
            assert_eq!(removed, expected, "seed {seed}: {picks:?}");
            assert_eq!(change.remove.len(), removed.len(), "nothing taken off twice");
            assert!(!removed.contains(&id(1)) && !removed.contains(&id(2)) && !removed.contains(&id(8)));
            if locked.contains(&Place::Hair) {
                assert!(!removed.contains(&id(4)), "seed {seed}: the locked hair stays");
            }
        }
    }
}
