//! What the Studio's window reads of the worn outfit at every frame, kept
//! from one frame to the next: the Current Outfit's originals on their
//! points (`inventory::worn`), the bridge left out of changes
//! (`inventory::pinned`), what the Studio knows of each worn item, the
//! worn alphas and HUDs of the side panel, the items of each place
//! (`board::board`, `board::own_board`), what the change that led to each
//! moment of the history did (`recall::recall`) and where an item shows on
//! the look. Reading them walks the Current Outfit and runs the tagging rules
//! word by word on every worn item, more than a frame should spend with a
//! big outfit and a big inventory open, so they are read again only once
//! the inventory, a worn point or the Studio's data changed. Also when the
//! wardrobe's list is built again (`rebuild`), and whether forgetting the
//! missing items changes anything (`forget_changes`). Aurora's own.

use super::board::{self, Place};
use super::follow::Moving;
use super::recall::{self, Recall};
use super::{CategoryId, Data, FORGET_AFTER_SECS, ItemInfo, WornItem, inventory as studio_inv, is_hud_point, wt};
use crate::world::inventory::Inventory;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The least time between two builds of the wardrobe's list that only a
/// change of the inventory or of a worn point asks for: one wear changes
/// the inventory a few times within a moment, and its objects arrive one
/// by one.
pub const LIST_GAP: Duration = Duration::from_millis(250);
/// The same while the inventory is still loading, when every folder it
/// reads changes it.
pub const LIST_GAP_LOADING: Duration = Duration::from_secs(1);
/// How many answers of `Outfit::placed` are kept between two changes; then
/// they are forgotten together, so that a long scroll through a big
/// wardrobe does not keep one for every card it passed.
pub const PLACED_MAX: usize = 4096;

/// Where an item shows on the look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Its place (`board::place_of`).
    pub place: Place,
    /// The category of the user's whose own place shows it instead
    /// (`board::own_place`).
    pub own: Option<CategoryId>,
}

/// The worn outfit as the frames read it.
#[derive(Default)]
pub struct Outfit {
    /// The inventory generation the worn items were read at.
    generation: Option<u64>,
    /// The points the worn attachments were on.
    points: HashMap<Uuid, u8>,
    /// What was on its way to the avatar or off it.
    moving: Moving,
    /// The Studio data's revision the places were read at.
    revision: Option<u64>,
    /// How many times the worn items were read (`changes`).
    changes: u64,
    /// The worn originals in Current Outfit order, then those it does not
    /// link yet (`inventory::wearing`).
    pub worn: Vec<WornItem>,
    /// The same items as a set.
    pub set: HashSet<Uuid>,
    /// The worn items no change takes off (`inventory::pinned`).
    pub pinned: HashSet<Uuid>,
    infos: HashMap<Uuid, ItemInfo>,
    alphas: Vec<Uuid>,
    huds: Vec<(Uuid, u8)>,
    places: BTreeMap<Place, Vec<Uuid>>,
    own: Vec<(CategoryId, Vec<Uuid>)>,
    recalls: Vec<Recall>,
    /// Where each item asked for shows (`placed`), worn or not: the cards
    /// of the wardrobe ask at every frame. Behind a lock because the frame
    /// reads the outfit through a shared reference.
    placed: Mutex<HashMap<Uuid, Option<Placed>>>,
}

impl Outfit {
    /// Reads the outfit again if the inventory, a worn point or what is
    /// `moving` changed since the last call, and its places and the history's recalls if the
    /// Studio's data (at `revision`) changed too.
    pub fn refresh(&mut self, inv: &Inventory, data: &Data, revision: u64, points: HashMap<Uuid, u8>, moving: &Moving) {
        if self.generation != Some(inv.generation) || self.points != points || self.moving != *moving {
            self.generation = Some(inv.generation);
            self.points = points;
            self.moving.clone_from(moving);
            self.worn = studio_inv::wearing(inv, &self.points, moving);
            self.set = self.worn.iter().map(|w| w.item).collect();
            self.pinned = studio_inv::pinned(inv, &self.worn);
            self.infos = self
                .worn
                .iter()
                .filter_map(|w| studio_inv::item_info(inv, w.item).map(|it| (w.item, it)))
                .collect();
            let infos = &self.infos;
            self.alphas = self
                .worn
                .iter()
                .filter(|w| infos.get(&w.item).is_some_and(|it| it.is_clothing() && it.flags_type == wt::ALPHA))
                .map(|w| w.item)
                .collect();
            let pinned = &self.pinned;
            self.huds = self
                .worn
                .iter()
                .filter(|w| is_hud_point(w.point) && !pinned.contains(&w.item))
                .map(|w| (w.item, w.point))
                .collect();
            self.changes += 1;
            self.revision = None;
        }
        if self.revision != Some(revision) {
            self.revision = Some(revision);
            let infos = &self.infos;
            let info = |id: Uuid| infos.get(&id).cloned();
            self.places = board::board(data, &self.worn, &self.pinned, info);
            self.own = board::own_board(data, &self.worn, &self.pinned, info);
            // what the change that led to a moment did: told from the moment
            // before it
            let history = &data.history;
            self.recalls = history
                .iter()
                .enumerate()
                .map(|(index, moment)| {
                    let before = index.checked_sub(1).and_then(|before| history.get(before));
                    recall::recall(&moment.items, before.map(|h| h.items.as_slice()))
                })
                .collect();
            self.placed.get_mut().unwrap_or_else(PoisonError::into_inner).clear();
        }
    }

    /// Counts the readings of the worn items: a new count, a new worn list
    /// or new points.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// The points the worn attachments are on, as last read.
    pub fn points(&self) -> &HashMap<Uuid, u8> {
        &self.points
    }

    /// What the Studio knows of a worn item; `None` for anything else.
    pub fn info(&self, id: Uuid) -> Option<&ItemInfo> {
        self.infos.get(&id)
    }

    /// The worn alpha layers, in Current Outfit order.
    pub fn alphas(&self) -> &[Uuid] {
        &self.alphas
    }

    /// The worn HUDs with their points, the bridge left out.
    pub fn huds(&self) -> &[(Uuid, u8)] {
        &self.huds
    }

    /// The worn items of each place (`board::board`).
    pub fn places(&self) -> &BTreeMap<Place, Vec<Uuid>> {
        &self.places
    }

    /// The categories shown as places of their own, with their worn items
    /// (`board::own_board`).
    pub fn own(&self) -> &[(CategoryId, Vec<Uuid>)] {
        &self.own
    }

    /// What the change that led to the history's moment `index` did
    /// (`recall::recall`), the moments in the data's order.
    pub fn recall(&self, index: usize) -> Option<&Recall> {
        self.recalls.get(index)
    }

    /// Where the item `id` shows: `read` finds it the first time it is
    /// asked for after a change, the answer is kept until the next one.
    pub fn placed(&self, id: Uuid, read: impl FnOnce() -> Option<Placed>) -> Option<Placed> {
        if let Some(known) = self.placed.lock().unwrap_or_else(PoisonError::into_inner).get(&id) {
            return known.clone();
        }
        // read without the lock held
        let found = read();
        let mut placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
        if placed.len() >= PLACED_MAX {
            placed.clear();
        }
        placed.insert(id, found.clone());
        found
    }
}

/// When the wardrobe's list is built again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rebuild {
    Now,
    /// Not before this much more time has passed.
    Later(Duration),
    No,
}

/// Whether the wardrobe's list, built at `built` (`None`: never yet), is
/// built again at `now`: at once for what the user changed (`asked`: the
/// search, a pill, the sort, the Studio's data); for a change of the
/// inventory or of a worn point alone (`moved`), at most once per
/// `LIST_GAP`, or per `LIST_GAP_LOADING` while the inventory is `loading`.
/// The first change after a quiet moment is shown at once; those that
/// follow it closely come together.
pub fn rebuild(built: Option<Instant>, asked: bool, moved: bool, loading: bool, now: Instant) -> Rebuild {
    let Some(at) = built else {
        return Rebuild::Now;
    };
    if asked {
        return Rebuild::Now;
    }
    if !moved {
        return Rebuild::No;
    }
    let gap = if loading { LIST_GAP_LOADING } else { LIST_GAP };
    let waited = now.saturating_duration_since(at);
    if waited >= gap {
        Rebuild::Now
    } else {
        Rebuild::Later(gap - waited)
    }
}

/// Whether `Data::forget_missing` would change anything: an item found
/// again, one newly missing, or one missing for `FORGET_AFTER_SECS`. The
/// edit copies and compares the whole data, which the app spares at each
/// change of the inventory when nothing is missing.
pub fn forget_changes(data: &Data, exists_item: impl Fn(Uuid) -> bool, now: i64) -> bool {
    data.items.iter().any(|(id, meta)| match meta.missing_since {
        None => !exists_item(*id),
        Some(since) => exists_item(*id) || now.saturating_sub(since) >= FORGET_AFTER_SECS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use crate::world::outfit::FT_CURRENT_OUTFIT;
    use crate::world::outfit_studio::{AT_CLOTHING, AT_OBJECT, HistoryEntry};
    use aurora_net::inventory::{InvFolder, InvItem};
    use std::cell::Cell;

    const AT_LINK: i32 = 24;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: format!("folder {n}"),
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

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, asset: u128, flags: u32) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type,
                asset_id: id(asset),
                flags,
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    /// The Current Outfit (1) linking a shirt and a ring kept in a folder of
    /// the user's (2).
    fn dressed() -> Inventory {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, FT_CURRENT_OUTFIT);
        folder(&mut inv, 2, 0, -1);
        item(&mut inv, 10, 2, "Linen Shirt", AT_CLOTHING, 100, u32::from(wt::SHIRT));
        item(&mut inv, 11, 2, "Gold Ring", AT_OBJECT, 101, 41);
        item(&mut inv, 20, 1, "Linen Shirt", AT_LINK, 10, 0);
        item(&mut inv, 21, 1, "Gold Ring", AT_LINK, 11, 0);
        inv
    }

    fn points(list: &[(u128, u8)]) -> HashMap<Uuid, u8> {
        list.iter().map(|(n, p)| (id(*n), *p)).collect()
    }

    #[test]
    fn the_outfit_is_read_again_only_once_the_inventory_or_a_point_changed() {
        let mut inv = dressed();
        let data = Data::default();
        let on_finger = points(&[(11, 41)]);
        let mut outfit = Outfit::default();
        outfit.refresh(&inv, &data, 0, on_finger.clone(), &Moving::default());
        assert_eq!(outfit.worn, studio_inv::worn(&inv, &on_finger));
        assert_eq!(outfit.set, HashSet::from([id(10), id(11)]));
        assert!(outfit.pinned.is_empty());
        assert_eq!(outfit.points(), &on_finger);
        assert_eq!(outfit.info(id(11)), studio_inv::item_info(&inv, id(11)).as_ref());
        assert_eq!(outfit.info(id(99)), None, "only worn items are kept");
        assert_eq!(outfit.changes(), 1);
        // a link taken out without a new generation: still the outfit read before
        inv.items.remove(&id(20));
        outfit.refresh(&inv, &data, 0, on_finger.clone(), &Moving::default());
        assert_eq!(outfit.worn.len(), 2, "read from the cache");
        assert_eq!(outfit.changes(), 1);
        inv.generation += 1;
        outfit.refresh(&inv, &data, 0, on_finger.clone(), &Moving::default());
        assert_eq!(outfit.worn, studio_inv::worn(&inv, &on_finger), "read again");
        assert_eq!(outfit.set, HashSet::from([id(11)]));
        assert_eq!(outfit.changes(), 2);
        // the ring arrives on another point: the generation alone is not enough
        let mut inv = dressed();
        inv.generation = 1;
        let moved = points(&[(11, 42)]);
        outfit.refresh(&inv, &data, 0, moved.clone(), &Moving::default());
        assert_eq!(outfit.worn, studio_inv::worn(&inv, &moved));
        assert_eq!(outfit.changes(), 3);
        outfit.refresh(&inv, &data, 0, moved, &Moving::default());
        assert_eq!(outfit.changes(), 3, "nothing changed");
    }

    #[test]
    fn a_piece_shows_from_the_click_on_and_before_it_is_linked() {
        let mut inv = dressed();
        item(&mut inv, 12, 2, "Leather Boots", AT_OBJECT, 102, 0);
        let data = Data::default();
        let (ring, boots) = (id(11), id(12));
        let shoes = |outfit: &Outfit| outfit.places().get(&Place::Shoes).cloned().unwrap_or_default();
        let mut outfit = Outfit::default();
        outfit.refresh(&inv, &data, 0, points(&[(11, 41)]), &Moving::default());
        assert!(shoes(&outfit).is_empty());
        // asked for, on its way: worn for the next change, with no point yet
        let on_way = Moving {
            coming: vec![(boots, 0)],
            going: Vec::new(),
        };
        outfit.refresh(&inv, &data, 0, points(&[(11, 41)]), &on_way);
        assert_eq!(shoes(&outfit), [boots]);
        assert!(outfit.set.contains(&boots) && !outfit.points().contains_key(&boots));
        // arrived, and not linked in the Current Outfit yet
        outfit.refresh(&inv, &data, 0, points(&[(11, 41), (12, 7)]), &Moving::default());
        assert_eq!(shoes(&outfit), [boots]);
        assert_eq!(outfit.worn.iter().filter(|w| w.item == ring).count(), 1, "a linked one counts once");
        // taken off, still on the avatar for a moment
        let off = Moving {
            coming: Vec::new(),
            going: vec![boots],
        };
        outfit.refresh(&inv, &data, 0, points(&[(11, 41), (12, 7)]), &off);
        assert!(shoes(&outfit).is_empty());
    }

    #[test]
    fn the_side_panels_lists_leave_the_bridge_out() {
        let mut inv = dressed();
        item(&mut inv, 12, 2, "Skin Alpha", AT_CLOTHING, 102, u32::from(wt::ALPHA));
        item(&mut inv, 13, 2, "Radar HUD", AT_OBJECT, 103, 33);
        item(&mut inv, 14, 2, crate::world::bridge::NAME, AT_OBJECT, 104, 35);
        for (link, target) in [(22, 12), (23, 13), (24, 14)] {
            item(&mut inv, link, 1, "link", AT_LINK, target, 0);
        }
        let mut outfit = Outfit::default();
        outfit.refresh(
            &inv,
            &Data::default(),
            0,
            points(&[(11, 41), (13, 33), (14, 35)]),
            &Moving::default(),
        );
        assert_eq!(outfit.pinned, HashSet::from([id(14)]));
        assert_eq!(outfit.alphas(), &[id(12)][..]);
        assert_eq!(outfit.huds(), &[(id(13), 33)][..], "the bridge on a HUD point is not one");
    }

    #[test]
    fn the_places_are_the_boards_and_follow_the_data() {
        let inv = dressed();
        let on_finger = points(&[(11, 41)]);
        let mut data = Data::default();
        let mut outfit = Outfit::default();
        outfit.refresh(&inv, &data, 0, on_finger.clone(), &Moving::default());
        let info = |id| studio_inv::item_info(&inv, id);
        assert_eq!(outfit.places(), &board::board(&data, &outfit.worn, &outfit.pinned, info));
        assert_eq!(outfit.places().get(&Place::Top), Some(&vec![id(10)]));
        assert_eq!(outfit.places().get(&Place::Jewelry), Some(&vec![id(11)]));
        assert!(outfit.own().is_empty());
        // the ring put in a category with its own place: read again with the new revision
        let evening = data.add_category("Evening", None).expect("category");
        data.set_category_place(&evening, true);
        data.set_category(id(11), &evening, true);
        outfit.refresh(&inv, &data, 0, on_finger.clone(), &Moving::default());
        assert_eq!(outfit.places().get(&Place::Jewelry), Some(&vec![id(11)]), "same revision: kept");
        outfit.refresh(&inv, &data, 1, on_finger, &Moving::default());
        assert_eq!(outfit.places(), &board::board(&data, &outfit.worn, &outfit.pinned, info));
        assert_eq!(outfit.own(), &board::own_board(&data, &outfit.worn, &outfit.pinned, info)[..]);
        assert_eq!(outfit.places().get(&Place::Jewelry), None);
        assert_eq!(outfit.own(), &[(evening, vec![id(11)])][..]);
        assert_eq!(outfit.changes(), 1, "the worn items were not read again");
    }

    #[test]
    fn each_moment_of_the_history_is_recalled_against_the_one_before_it() {
        let inv = dressed();
        let on_finger = points(&[(11, 41)]);
        let worn = studio_inv::worn(&inv, &on_finger);
        let moment = |items: &[WornItem], at: i64| HistoryEntry {
            at,
            label: format!("moment {at}"),
            items: items.to_vec(),
        };
        let mut data = Data::default();
        // the shirt alone, then the ring alone
        data.push_history(moment(&worn[..1], 1));
        data.push_history(moment(&worn[1..], 2));
        let mut outfit = Outfit::default();
        outfit.refresh(&inv, &data, 0, on_finger.clone(), &Moving::default());
        assert_eq!(outfit.recall(0), Some(&recall::recall(&data.history[0].items, None)));
        assert_eq!(
            outfit.recall(1),
            Some(&recall::recall(&data.history[1].items, Some(&data.history[0].items)))
        );
        assert_eq!(
            outfit.recall(1).map(|r| r.off.clone()),
            Some(vec![id(10)]),
            "the change took the shirt off"
        );
        assert_eq!(outfit.recall(2), None);
        // a new moment is read with the data
        data.push_history(moment(&worn, 3));
        outfit.refresh(&inv, &data, 1, on_finger, &Moving::default());
        assert_eq!(outfit.recall(2).map(|r| r.on.clone()), Some(vec![id(10)]), "the shirt on again");
    }

    #[test]
    fn where_an_item_shows_is_found_once_per_change() {
        let inv = dressed();
        let data = Data::default();
        let on_finger = points(&[(11, 41)]);
        let mut outfit = Outfit::default();
        outfit.refresh(&inv, &data, 0, on_finger.clone(), &Moving::default());
        let reads = Cell::new(0);
        let ring = Some(Placed {
            place: Place::Jewelry,
            own: None,
        });
        let read = || {
            reads.set(reads.get() + 1);
            ring.clone()
        };
        assert_eq!(outfit.placed(id(11), read), ring);
        assert_eq!(outfit.placed(id(11), read), ring);
        assert_eq!(reads.get(), 1, "the second answer is the kept one");
        let none = || {
            reads.set(reads.get() + 1);
            None
        };
        assert_eq!(outfit.placed(id(99), none), None);
        assert_eq!(outfit.placed(id(99), none), None);
        assert_eq!(reads.get(), 2, "no place is kept too");
        // a new revision of the data: asked again
        outfit.refresh(&inv, &data, 1, on_finger, &Moving::default());
        assert_eq!(outfit.placed(id(11), read), ring);
        assert_eq!(reads.get(), 3);
        // so does a point
        outfit.refresh(&inv, &data, 1, points(&[(11, 42)]), &Moving::default());
        assert_eq!(outfit.placed(id(11), read), ring);
        assert_eq!(reads.get(), 4);
    }

    #[test]
    fn the_answers_kept_are_bounded() {
        let outfit = Outfit::default();
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            None
        };
        for n in 0..PLACED_MAX as u128 {
            outfit.placed(id(1000 + n), read);
        }
        outfit.placed(id(1000), read);
        assert_eq!(reads.get(), PLACED_MAX, "all kept up to the bound");
        // one more forgets them all, then keeps the new one
        outfit.placed(id(5), read);
        outfit.placed(id(1000), read);
        assert_eq!(reads.get(), PLACED_MAX + 2);
        outfit.placed(id(5), read);
        assert_eq!(reads.get(), PLACED_MAX + 2);
    }

    #[test]
    fn the_list_follows_the_user_at_once_and_the_inventory_at_most_once_per_gap() {
        let start = Instant::now();
        assert_eq!(rebuild(None, false, false, false, start), Rebuild::Now, "never built");
        let built = Some(start);
        assert_eq!(
            rebuild(built, false, false, false, start + LIST_GAP),
            Rebuild::No,
            "nothing changed"
        );
        assert_eq!(rebuild(built, true, false, false, start), Rebuild::Now, "a new search or pill");
        assert_eq!(rebuild(built, true, true, true, start), Rebuild::Now);
        let soon = start + LIST_GAP / 5;
        assert_eq!(rebuild(built, false, true, false, soon), Rebuild::Later(LIST_GAP - LIST_GAP / 5));
        assert_eq!(rebuild(built, false, true, false, start + LIST_GAP), Rebuild::Now);
        assert_eq!(
            rebuild(built, false, true, true, start + LIST_GAP),
            Rebuild::Later(LIST_GAP_LOADING - LIST_GAP),
            "longer while the inventory loads"
        );
        assert_eq!(rebuild(built, false, true, true, start + LIST_GAP_LOADING), Rebuild::Now);
    }

    #[test]
    fn forgetting_is_skipped_exactly_when_it_would_change_nothing() {
        let now = 10 * FORGET_AFTER_SECS;
        let exists = |item: Uuid| item != id(2) && item != id(3);
        let changes = |data: &Data| {
            let mut after = data.clone();
            after.forget_missing(exists, now);
            after != *data
        };
        let mut data = Data::default();
        data.set_favorite(id(1), true);
        assert!(!forget_changes(&data, exists, now), "every item is there");
        assert!(!changes(&data));
        data.set_favorite(id(2), true);
        assert!(forget_changes(&data, exists, now), "newly missing");
        assert!(changes(&data));
        data.forget_missing(exists, now - 60);
        assert!(!forget_changes(&data, exists, now), "missing for a minute");
        assert!(!changes(&data));
        data.set_favorite(id(3), true);
        data.forget_missing(exists, now - FORGET_AFTER_SECS);
        assert!(forget_changes(&data, exists, now), "missing long enough to go");
        assert!(changes(&data));
        data.forget_missing(exists, now);
        assert!(!forget_changes(&data, exists, now));
        assert!(forget_changes(&data, |_| true, now), "found again");
    }
}
