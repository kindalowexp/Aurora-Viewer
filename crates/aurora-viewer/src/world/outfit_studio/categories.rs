//! What the Studio's Categories tab reads and changes: the items each
//! category holds (put there by hand, or given by a rule while the item has
//! no category set by hand, as the wardrobe's filter shows them,
//! `tagging::effective`), the items a rule only proposes, a category of the
//! user's renamed, and a rule written or changed in place. Everything stays
//! in the Studio's own file (`store.rs`): nothing reaches the inventory.
//!
//! Sorting every wearable of a big inventory into the categories runs the
//! tagging rules word by word on each item, more than a frame should spend:
//! `Background` sorts on a thread of its own and the tab shows the lists
//! last sorted meanwhile.

use super::{
    AT_BODYPART, AT_CLOTHING, AT_OBJECT, CategoryId, Data, ItemInfo, MAX_RULES, Rule, clip_name, inventory as studio_inv, tagging,
};
use crate::world::appearance;
use crate::world::inventory::{Inventory, actions};
use crossbeam_channel::{Receiver, TryRecvError};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The Trash's folder type.
const FT_TRASH: i32 = 14;
/// How long a change of the inventory alone waits after the last sort began
/// before the lists are sorted again: it changes in bursts while it loads.
pub const RESORT: Duration = Duration::from_secs(1);

/// The items of one category, each list in the natural order of the names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Members {
    /// Put in it by hand.
    pub chosen: Vec<Uuid>,
    /// In it because a rule gives it and the item has no category set by
    /// hand: a suggestion not confirmed yet.
    pub by_rule: Vec<Uuid>,
    /// Proposed by a rule, but left out because the item's categories set
    /// by hand win (`tagging::effective`): to confirm or turn down.
    pub proposed: Vec<Uuid>,
}

impl Members {
    /// The items the category shows in the wardrobe.
    pub fn count(&self) -> usize {
        self.chosen.len() + self.by_rule.len()
    }
}

/// Sorts `items`, each with the point it is worn on, into the categories
/// they show in, the way the wardrobe's category filter does: the
/// categories set by hand, or else the rules' suggestions. A category that
/// holds nothing has no entry.
pub fn members(data: &Data, items: impl IntoIterator<Item = (ItemInfo, Option<u8>)>) -> BTreeMap<CategoryId, Members> {
    let mut items: Vec<(ItemInfo, Option<u8>)> = items.into_iter().collect();
    items.sort_by_cached_key(|(item, _)| (crate::natural_order::key(&item.name), item.id));
    let mut out: BTreeMap<CategoryId, Members> = BTreeMap::new();
    for (item, point) in &items {
        let offered = tagging::suggestions(data, item, *point);
        match data.items.get(&item.id).filter(|m| !m.categories.is_empty()) {
            Some(meta) => {
                for c in &meta.categories {
                    out.entry(c.clone()).or_default().chosen.push(item.id);
                }
                for c in offered {
                    out.entry(c).or_default().proposed.push(item.id);
                }
            }
            None => {
                for c in offered {
                    out.entry(c).or_default().by_rule.push(item.id);
                }
            }
        }
    }
    out
}

/// The wardrobe's items as the Categories tab sorts them, each with the
/// point it is worn on: wearable originals outside the Library and the
/// Trash, the viewer's bridge left out, as the wardrobe lists them
/// (`ui::outfit_studio::wardrobe_items`).
pub fn wardrobe(inv: &Inventory, points: &HashMap<Uuid, u8>) -> Vec<(ItemInfo, Option<u8>)> {
    // looked up once, where `actions::in_type` looks it up for each item
    let trash = appearance::system_folder(inv, FT_TRASH);
    inv.items
        .values()
        .filter(|it| matches!(it.asset_type, AT_CLOTHING | AT_OBJECT | AT_BODYPART))
        .filter(|it| !actions::library(inv, it.id) && !trash.is_some_and(|folder| actions::under(inv, it.id, folder)))
        .filter(|it| !appearance::is_bridge(inv, it.id))
        .filter_map(|it| studio_inv::item_info(inv, it.id))
        .map(|info| {
            let point = points.get(&info.id).copied();
            (info, point)
        })
        .collect()
}

/// The lists of every category (`members`), shared with the frames.
pub type Lists = Arc<BTreeMap<CategoryId, Members>>;

/// What a set of lists is sorted for: the inventory's generation and the
/// Studio data's revision.
type Key = (u64, u64);

/// The wardrobe's items with their points (`wardrobe`), shared with the
/// sorting thread.
type Wardrobe = Arc<Vec<(ItemInfo, Option<u8>)>>;

/// The items of every category (`members`), sorted on a thread of their
/// own so that the frame never waits on a big inventory. The newest lists
/// sorted stay shown while newer ones are on their way; a change of the
/// Studio's data is sorted at once, a change of the inventory alone at most
/// once a `RESORT`, and one sort runs at a time, the next for whatever is
/// newest when it ends. The wardrobe's items are read from the inventory on
/// the frame's thread (the inventory is the frame's), once per generation:
/// a change of the data sorts the same items again.
#[derive(Default)]
pub struct Background {
    /// The newest lists sorted, and what for.
    done: Option<(Key, Lists)>,
    /// The sort under way: what for, and where its lists come.
    running: Option<(Key, Receiver<BTreeMap<CategoryId, Members>>)>,
    /// The last sort begun: what for, and when.
    started: Option<(Key, Instant)>,
    /// The wardrobe's items as last read (`wardrobe`), for an inventory
    /// generation.
    items: Option<(u64, Wardrobe)>,
}

/// What a frame gets from `Background::lists`.
pub struct Sorted {
    /// The newest lists sorted: those asked for, or older ones while newer
    /// ones are sorted.
    pub lists: Lists,
    /// A frame is wanted after this long: a change of the inventory alone
    /// waits for `RESORT`. A sort under way asks for its frame itself.
    pub again: Option<Duration>,
}

impl Background {
    /// The lists for the inventory at `generation` and the data at
    /// `revision`. A sort is begun when they are not those last sorted and
    /// none runs: `read` gives the wardrobe's items when the generation is
    /// new (`wardrobe`), and `wake` is called on the sorting thread once its
    /// lists are ready, to bring the frame that takes them.
    pub fn lists(
        &mut self,
        generation: u64,
        revision: u64,
        data: &Data,
        read: impl FnOnce() -> Vec<(ItemInfo, Option<u8>)>,
        wake: impl FnOnce() + Send + 'static,
        now: Instant,
    ) -> Sorted {
        self.receive();
        let want = (generation, revision);
        let current = self.done.as_ref().is_some_and(|(key, _)| *key == want);
        if !current && self.running.is_none() {
            let waited = self
                .started
                .filter(|(key, _)| key.1 == revision)
                .map(|(_, at)| now.saturating_duration_since(at));
            match waited {
                Some(waited) if waited < RESORT => {
                    return Sorted {
                        lists: self.shown(),
                        again: Some(RESORT - waited),
                    };
                }
                _ => self.start(want, data, read, wake, now),
            }
        }
        Sorted {
            lists: self.shown(),
            again: None,
        }
    }

    /// The newest lists sorted; none before the first sort ends.
    fn shown(&self) -> Lists {
        self.done.as_ref().map(|(_, lists)| Arc::clone(lists)).unwrap_or_default()
    }

    /// Takes the lists of the sort under way once they are ready.
    fn receive(&mut self) {
        let Some((key, rx)) = &self.running else {
            return;
        };
        let key = *key;
        let lists = match rx.try_recv() {
            Ok(lists) => Arc::new(lists),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                // the lists shown stand for it, so that a sort that cannot
                // end is not begun again at every frame
                log::warn!("outfit studio: sorting the categories stopped");
                self.shown()
            }
        };
        self.done = Some((key, lists));
        self.running = None;
    }

    /// Begins the sort for `want`; sorted on the frame's thread only when
    /// no thread can be started.
    fn start(
        &mut self,
        want: Key,
        data: &Data,
        read: impl FnOnce() -> Vec<(ItemInfo, Option<u8>)>,
        wake: impl FnOnce() + Send + 'static,
        now: Instant,
    ) {
        let items = match &self.items {
            Some((generation, items)) if *generation == want.0 => Arc::clone(items),
            _ => {
                let items = Arc::new(read());
                self.items = Some((want.0, Arc::clone(&items)));
                items
            }
        };
        self.started = Some((want, now));
        let (tx, rx) = crossbeam_channel::bounded(1);
        let owned = data.clone();
        let shared = Arc::clone(&items);
        let spawned = std::thread::Builder::new()
            .name("aurora-outfit-studio-categories".into())
            .spawn(move || {
                let lists = members(&owned, shared.iter().cloned());
                if tx.send(lists).is_ok() {
                    wake();
                }
            });
        match spawned {
            Ok(_) => self.running = Some((want, rx)),
            Err(error) => {
                log::warn!("outfit studio: cannot sort the categories on a thread: {error}");
                self.done = Some((want, Arc::new(members(data, items.iter().cloned()))));
            }
        }
    }

    /// What the newest lists were sorted for.
    #[cfg(test)]
    fn sorted_for(&self) -> Option<Key> {
        self.done.as_ref().map(|(key, _)| *key)
    }
}

/// The words a rule's name field holds: split at the commas, trimmed, the
/// empty ones and the repeated ones (whatever their case) left out.
pub fn words(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    text.split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty() && seen.insert(w.to_lowercase()))
        .map(str::to_string)
        .collect()
}

impl Data {
    /// Renames a category of the user's; the built-in ones keep their
    /// names, and a name with nothing left once trimmed is refused. True
    /// when the name changed.
    pub fn rename_category(&mut self, id: &str, name: &str) -> bool {
        let name = clip_name(name.trim());
        if name.is_empty() {
            return false;
        }
        match self.categories.iter_mut().find(|c| c.id == id) {
            Some(c) if c.name.as_deref() != Some(name.as_str()) => {
                c.name = Some(name);
                self.merge_twins();
                true
            }
            _ => false,
        }
    }

    /// Stores a rule checked like one typed in the editor (`tagging::valid`):
    /// in place of the rule of the same id, or as a new one while there is
    /// room (`MAX_RULES`). True when it was stored.
    pub fn put_rule(&mut self, rule: Rule) -> bool {
        if !tagging::valid(self, &rule) {
            return false;
        }
        if let Some(old) = self.rules.iter_mut().find(|r| r.id == rule.id) {
            *old = rule;
            return true;
        }
        if self.rules.len() >= MAX_RULES {
            return false;
        }
        self.rules.push(rule);
        true
    }

    pub fn set_rule_enabled(&mut self, id: &str, on: bool) {
        if let Some(r) = self.rules.iter_mut().find(|r| r.id == id) {
            r.enabled = on;
        }
    }

    pub fn remove_rule(&mut self, id: &str) {
        self.rules.retain(|r| r.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagging::Condition;
    use super::super::{AT_CLOTHING, AT_OBJECT, wt};
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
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

    fn rule(id: &str, category: &str, words: &[&str]) -> Rule {
        Rule {
            id: id.into(),
            enabled: true,
            category: category.into(),
            when: Condition {
                name_words: words.iter().map(|w| (*w).to_string()).collect(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn an_item_is_in_the_categories_set_by_hand_else_in_the_rules_ones() {
        let mut data = Data::default();
        let makeup = data.add_category("Makeup", None).expect("a category");
        assert!(data.put_rule(rule("r1", &makeup, &["lipstick", "gloss"])));
        // the default rules put a ring in jewelry
        let ring = object(1, "Gold Ring", 6);
        let lipstick = object(2, "Red Lipstick", 15);
        // set by hand: the rules' categories are only proposed
        let gloss_ring = object(3, "Gloss Ring", 6);
        data.set_category(gloss_ring.id, "jewelry", true);
        let map = members(&data, [(ring, None), (lipstick, None), (gloss_ring, None)]);
        assert_eq!(map["jewelry"].by_rule, vec![id(1)]);
        assert_eq!(map["jewelry"].chosen, vec![id(3)]);
        assert_eq!(map["jewelry"].count(), 2);
        assert_eq!(map[&makeup].by_rule, vec![id(2)]);
        assert_eq!(map[&makeup].proposed, vec![id(3)]);
        assert_eq!(map[&makeup].count(), 1);
    }

    #[test]
    fn a_declined_category_neither_holds_nor_proposes_the_item() {
        let mut data = Data::default();
        let lipstick = object(2, "Red Lipstick", 15);
        let makeup = data.add_category("Makeup", None).expect("a category");
        assert!(data.put_rule(rule("r1", &makeup, &["lipstick"])));
        data.set_category(lipstick.id, &makeup, false);
        let map = members(&data, [(lipstick, None)]);
        assert!(!map.contains_key(&makeup));
    }

    #[test]
    fn the_members_follow_the_natural_order_of_the_names() {
        let data = Data::default();
        let items = [
            clothing(1, "Shirt 10", wt::SHIRT),
            clothing(2, "shirt 2", wt::SHIRT),
            clothing(3, "Shirt 1", wt::SHIRT),
        ];
        let map = members(&data, items.into_iter().map(|i| (i, None)));
        assert_eq!(map["tops"].by_rule, vec![id(3), id(2), id(1)]);
    }

    #[test]
    fn the_worn_point_counts_for_the_rules() {
        let data = Data::default();
        // saved on the chest, worn on a HUD point
        let gadget = object(1, "Gadget", 1);
        let map = members(&data, [(gadget, Some(35))]);
        assert_eq!(map["huds"].by_rule, vec![id(1)]);
    }

    #[test]
    fn only_a_category_of_the_user_s_is_renamed() {
        let mut data = Data::default();
        let nails = data.add_category("Nails", None).expect("a category");
        assert!(data.rename_category(&nails, "  Nail polish "));
        assert_eq!(data.categories[0].name.as_deref(), Some("Nail polish"));
        assert!(!data.rename_category(&nails, "Nail polish"), "the same name changes nothing");
        assert!(!data.rename_category(&nails, "   "));
        assert_eq!(data.categories[0].name.as_deref(), Some("Nail polish"));
        assert!(!data.rename_category("tops", "Shirts"));
        let long = "x".repeat(200);
        assert!(data.rename_category(&nails, &long));
        assert_eq!(
            data.categories[0].name.as_ref().map(|n| n.chars().count()),
            Some(super::super::MAX_NAME_CHARS)
        );
    }

    #[test]
    fn a_rule_is_changed_in_place_or_added_while_there_is_room() {
        let mut data = Data::default();
        data.rules.clear();
        assert!(data.put_rule(rule("r1", "tops", &["tee"])));
        assert!(data.put_rule(rule("r1", "tops", &["tee", "shirt*"])));
        assert_eq!(data.rules.len(), 1);
        assert_eq!(data.rules[0].when.name_words, vec!["tee".to_string(), "shirt*".to_string()]);
        assert!(!data.put_rule(rule("r2", "tops", &[])), "a rule needs a condition");
        assert!(!data.put_rule(rule("r3", "nowhere", &["tee"])), "a rule needs a known category");
        assert!(!data.put_rule(rule("r4", "tops", &["*"])), "a word needs more than the star");
        data.set_rule_enabled("r1", false);
        assert!(!data.rules[0].enabled);
        for n in data.rules.len()..MAX_RULES {
            assert!(data.put_rule(rule(&format!("x{n}"), "tops", &["tee"])));
        }
        assert!(!data.put_rule(rule("full", "tops", &["tee"])));
        assert!(data.put_rule(rule("r1", "tops", &["top"])), "a change needs no room");
        data.remove_rule("r1");
        assert!(data.rules.iter().all(|r| r.id != "r1"));
    }

    #[test]
    fn the_name_field_gives_its_words_once_each() {
        assert_eq!(words(" lipstick, Gloss ,, gloss, lip* "), vec!["lipstick", "Gloss", "lip*"]);
        assert!(words(" , ").is_empty());
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32, library: bool) {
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
                library,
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
    fn the_tab_sorts_the_wardrobe_s_items_with_their_worn_points() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, -1, false);
        folder(&mut inv, 2, 0, FT_TRASH, false);
        folder(&mut inv, 3, 0, -1, true);
        item(&mut inv, 10, 1, "Linen Shirt", AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 11, 1, "Gold Ring", AT_OBJECT, 41);
        item(&mut inv, 12, 1, "A notecard", 7, 0);
        item(&mut inv, 13, 2, "Old Shoes", AT_OBJECT, 7);
        item(&mut inv, 14, 3, "Library Hair", AT_OBJECT, 2);
        item(&mut inv, 15, 1, crate::world::bridge::NAME, AT_OBJECT, 35);
        let points = HashMap::from([(id(11), 42)]);
        let mut read: Vec<(Uuid, Option<u8>)> = wardrobe(&inv, &points).into_iter().map(|(it, point)| (it.id, point)).collect();
        read.sort();
        assert_eq!(
            read,
            vec![(id(10), None), (id(11), Some(42))],
            "no notecard, nothing in the Trash or the Library, no bridge"
        );
    }

    /// Asks for the lists until those of (`generation`, `revision`) are
    /// sorted, and returns them.
    fn settle(
        bg: &mut Background,
        generation: u64,
        revision: u64,
        data: &Data,
        items: &[(ItemInfo, Option<u8>)],
        reads: &Cell<usize>,
        now: Instant,
    ) -> Lists {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let read = || {
                reads.set(reads.get() + 1);
                items.to_vec()
            };
            let sorted = bg.lists(generation, revision, data, read, || {}, now);
            if bg.sorted_for() == Some((generation, revision)) {
                return sorted.lists;
            }
            assert!(Instant::now() < deadline, "the sort never ended");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn the_lists_are_sorted_on_a_thread_and_the_last_ones_shown_meanwhile() {
        let mut data = Data::default();
        let party = data.add_category("Party", None).expect("a category");
        assert!(data.put_rule(rule("r1", &party, &["red"])));
        let items = vec![(object(1, "Gold Ring", 6), None), (object(2, "Red Lipstick", 15), None)];
        let reads = Cell::new(0);
        let woken = Arc::new(AtomicUsize::new(0));
        let start = Instant::now();
        let mut bg = Background::default();
        let wake = {
            let woken = Arc::clone(&woken);
            move || {
                woken.fetch_add(1, Ordering::SeqCst);
            }
        };
        let read = || {
            reads.set(reads.get() + 1);
            items.clone()
        };
        let first = bg.lists(1, 1, &data, read, wake, start);
        assert!(first.lists.is_empty(), "nothing sorted yet");
        assert_eq!(first.again, None, "the sorting thread brings the frame");
        let lists = settle(&mut bg, 1, 1, &data, &items, &reads, start);
        assert_eq!(*lists, members(&data, items.clone()));
        assert_eq!(lists[&party].by_rule, vec![id(2)]);
        assert_eq!(reads.get(), 1, "the inventory read once");
        let deadline = Instant::now() + Duration::from_secs(20);
        while woken.load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < deadline, "the frame was never woken");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(woken.load(Ordering::SeqCst), 1, "woken once");
        // the data changes: sorted again at once, from the same items
        assert!(data.put_rule(rule("r1", &party, &["ring"])));
        let read = || {
            reads.set(reads.get() + 1);
            items.clone()
        };
        let meanwhile = bg.lists(1, 2, &data, read, || {}, start);
        assert_eq!(meanwhile.again, None, "no wait for a change of the data");
        let lists = settle(&mut bg, 1, 2, &data, &items, &reads, start);
        assert_eq!(lists[&party].by_rule, vec![id(1)]);
        assert_eq!(reads.get(), 1, "the inventory not read again");
    }

    #[test]
    fn a_change_of_the_inventory_alone_waits_a_moment() {
        let data = Data::default();
        let before = [(object(1, "Gold Ring", 6), None::<u8>)];
        let after = vec![(object(1, "Gold Ring", 6), None), (object(2, "Silver Ring", 6), None)];
        let reads = Cell::new(0);
        let start = Instant::now();
        let mut bg = Background::default();
        settle(&mut bg, 1, 1, &data, &before, &reads, start);
        let read = || {
            reads.set(reads.get() + 1);
            after.clone()
        };
        let waiting = bg.lists(2, 1, &data, read, || {}, start + RESORT / 4);
        assert_eq!(waiting.again, Some(RESORT - RESORT / 4));
        assert_eq!(waiting.lists["jewelry"].by_rule, vec![id(1)], "the last lists shown");
        assert_eq!(reads.get(), 1, "the inventory not read yet");
        let lists = settle(&mut bg, 2, 1, &data, &after, &reads, start + RESORT);
        assert_eq!(lists["jewelry"].by_rule, vec![id(1), id(2)]);
        assert_eq!(reads.get(), 2);
    }
}
