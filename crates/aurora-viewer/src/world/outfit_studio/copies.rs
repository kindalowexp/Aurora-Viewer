//! One card for the copies of one item (Aurora's own: none of the reference
//! viewers has it). An inventory holds the same thing many times: bought
//! again, taken back into Objects, sent to Lost And Found. The product cards
//! (`variants`) keep the copies inside one product as one version; this
//! module does so for the items that lie loose.
//!
//! Two items are copies when their maker, their kind and their whole name
//! are the same (capitals and spaces around it aside); where an object was
//! last worn makes no difference. A name that says nothing ("Object",
//! "HUD 2") makes no copies: it is the name of many things.
//!
//! - Copies in one folder are one card.
//! - One that lies loose in Objects, in Lost And Found or among the Received
//!   Items goes to the same item where it belongs (`Rank`): in the folder of
//!   its product, else in a folder the user sorted it into. A folder that
//!   says nothing of the item (a saved set, "still to sort") is no such place.
//!
//! The card wears one of them (`Group::members`, or whatever it is on the
//! product's card) and keeps the others as its copies (`Group::copies`,
//! `held`): the one the user set something for by hand, else the one the
//! saved looks use most, else the newest.
//!
//! What the wardrobe leaves out (furniture, boxes, hidden folders and
//! hidden cards) is no copy of anything, so that no card in sight goes to
//! one out of sight; what lies in or below the user's own "#variations" is
//! left alone too.

use super::pieces::{Said, Word};
use super::variants::{self, Folders, Group, Kind, MAX_VERSIONS};
use super::{Data, fit, furniture, hidden, product};
use crate::world::inventory::{Inventory, actions};
use aurora_net::inventory::InvItem;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use uuid::Uuid;

const FT_OBJECTS: i32 = 6;
const FT_LOST_AND_FOUND: i32 = 16;
const FT_INBOX: i32 = 50;

/// Words that say nothing about a thing: what builders, scripts and the
/// viewer itself call one without a name.
const EMPTY: &[&str] = &[
    "object",
    "objects",
    "prim",
    "primitive",
    "hud",
    "huds",
    "note",
    "notecard",
    "notecards",
    "sphere",
    "box",
    "cube",
    "cylinder",
    "torus",
    "tube",
    "ring",
    "prism",
    "mesh",
    "meshid",
    "name",
    "slot",
    "item",
    "items",
    "new",
    "untitled",
    "unnamed",
    "copy",
    "script",
    "texture",
    "default",
    "root",
    "part",
    "link",
    "test",
];

/// Parts of a product a maker names by nothing else ("Alpha").
const PARTS: [&str; 4] = ["alpha", "applier", "style", "texture"];

/// Whether a name is nobody's in particular ("Object", "HUD 2",
/// "prim0-mesh"), or what a maker calls the same part of every product
/// ("Shoes [Legacy]", "Color HUD"): two things called so are not one.
pub fn says_nothing(name: &str) -> bool {
    name.split(|c: char| !c.is_alphanumeric())
        .map(|w| w.trim_matches(char::is_numeric))
        .filter(|w| !w.is_empty())
        .all(|w| {
            let lower = w.to_lowercase();
            let word = Word::read(&lower);
            EMPTY.contains(&lower.as_str())
                || PARTS.contains(&word.key.as_str())
                || word.piece.is_some()
                || word.colour()
                || word.noise()
                || fit::body_word(w, true).is_some()
        })
}

/// How many items `id` stands for on its card: itself and its copies there.
pub fn held(group: &Group, id: Uuid) -> usize {
    let own = group.copies.iter().find(|(kept, more)| *kept == id || more.contains(&id));
    own.map_or(1, |(_, more)| more.len() + 1)
}

/// The further copies of a card's main piece: of its versions and their
/// other sides, none of what only goes along (a HUD, an alpha, an extra).
pub fn of_main(group: &Group) -> impl Iterator<Item = &Uuid> {
    let main = |id: &Uuid| group.members.contains(id) || group.together.iter().any(|(_, with)| with.contains(id));
    group.copies.iter().filter(move |(kept, _)| main(kept)).flat_map(|(_, more)| more)
}

/// What copies of one item share: the maker, the kind, the name (hashed).
type Key = (Uuid, Kind, u64);

fn key(it: &InvItem, kind: Kind) -> Key {
    let mut hasher = std::hash::DefaultHasher::new();
    for c in it.name.trim().chars().flat_map(char::to_lowercase) {
        c.hash(&mut hasher);
    }
    // one of them may have been worn as a HUD once
    let kind = match kind {
        Kind::Object { .. } => Kind::Object { hud: false },
        worn => worn,
    };
    (it.creator, kind, hasher.finish())
}

/// How well a place says where an item belongs, the best last. A loose copy
/// goes only to one in a better place than its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// Lost And Found, the Received Items.
    Arrived,
    /// Loose in Objects itself.
    Objects,
    /// In a folder of the user's below Objects.
    Sorted,
    /// On any other shelf of the user's ("#hair").
    Shelf,
    /// In the folder of its product, as a part, a HUD or an alpha there.
    Part,
    /// In the folder of its product, as a version of it.
    Product,
}

/// Copies of one item in one folder, the one that stands for them first.
struct Pile<'a> {
    first: &'a InvItem,
    more: Vec<Uuid>,
    /// The user set something by hand for the first.
    hand: bool,
    /// How many saved looks use the first.
    looks: u32,
}

/// The items of a finding as they are met (`add`).
pub(super) struct Copies<'a> {
    inv: &'a Inventory,
    data: &'a Data,
    /// The folders the user hid, and the items of the cards they hid.
    hidden: HashSet<Uuid>,
    cards: HashSet<Uuid>,
    /// The first item of each key, and all of them once there is a second.
    single: HashMap<Key, &'a InvItem>,
    several: HashMap<Key, Vec<&'a InvItem>>,
}

impl<'a> Copies<'a> {
    pub(super) fn new(inv: &'a Inventory, data: &'a Data) -> Self {
        Self {
            inv,
            data,
            hidden: hidden::hidden_tree(inv, &data.hidden_folders),
            cards: data.hidden_card_items(),
            single: HashMap::with_capacity(inv.items.len()),
            several: HashMap::new(),
        }
    }

    /// An item that takes part in the finding: no box, in no group made by
    /// hand, not kept apart.
    pub(super) fn add(&mut self, it: &'a InvItem, kind: Kind) {
        if self.hidden.contains(&it.parent) || self.cards.contains(&it.id) {
            return;
        }
        let key = key(it, kind);
        match self.single.get(&key) {
            Some(first) => self.several.entry(key).or_insert_with(|| vec![first]).push(it),
            None => {
                self.single.insert(key, it);
            }
        }
    }

    /// The copies found, by folder. `used`: how many saved looks use each
    /// item.
    pub(super) fn piles(self, folders: &mut Folders, used: &HashMap<Uuid, u32>) -> Piles<'a> {
        let Self { inv, data, several, .. } = self;
        let mut piles = Piles {
            inv,
            items: Vec::new(),
            hands: HashSet::new(),
        };
        if several.is_empty() {
            return piles;
        }
        // asked for these few items only, not for the whole inventory
        let none = HashSet::new();
        let mut furniture = furniture::Guess::new(inv, data, &none);
        let by_hand = |it: &InvItem| {
            let meta = data.items.get(&it.id);
            meta.is_some_and(|m| m.place.is_some() || !m.categories.is_empty() || !m.declined.is_empty() || m.favorite || m.wearable)
        };
        let looks = |it: &InvItem| used.get(&it.id).copied().unwrap_or(0);
        // whether anything in a folder may be a copy at all
        let mut open: HashMap<Uuid, bool> = HashMap::new();
        let mut takes = |folders: &mut Folders, folder: Uuid| {
            *open.entry(folder).or_insert_with(|| {
                (folders.place(folder).is_some() || folders.lies_open(folder))
                    && !product::variations_folder(variants::folder_name(inv, folder))
                    && !variants::in_variations(inv, folder)
            })
        };
        for list in several.into_values() {
            let mut places: BTreeMap<Uuid, Vec<&InvItem>> = BTreeMap::new();
            for it in list {
                if takes(folders, it.parent) && !furniture.leaves_out(it) {
                    places.entry(it.parent).or_default().push(it);
                }
            }
            // forty of one name lying loose are a collection; in a product's
            // folder they are copies on its card already
            places.retain(|folder, own| own.len() <= MAX_VERSIONS || folders.place(*folder).is_some());
            let Some(one) = places.values().flatten().next() else {
                continue;
            };
            if places.values().map(Vec::len).sum::<usize>() < 2 || says_nothing(&one.name) {
                continue;
            }
            let mut item: Vec<Pile> = Vec::with_capacity(places.len());
            for mut own in places.into_values() {
                own.sort_by_cached_key(|it| (Reverse(by_hand(it)), Reverse(looks(it)), Reverse(it.created_at), it.id));
                if let Some((first, more)) = own.split_first() {
                    item.push(Pile {
                        first,
                        more: more.iter().map(|it| it.id).collect(),
                        hand: by_hand(first),
                        looks: looks(first),
                    });
                }
            }
            piles.hands.extend(item.iter().filter(|pile| pile.hand).map(|pile| pile.first.id));
            piles.items.push(item);
        }
        // the inventory's items come in no order, the cards always the same
        piles.items.sort_by_key(|item| item.first().map(|pile| pile.first.id));
        piles
    }
}

/// The copies of a finding: for each item its piles, a folder each.
pub(super) struct Piles<'a> {
    inv: &'a Inventory,
    items: Vec<Vec<Pile<'a>>>,
    /// The first ones the user set something by hand for.
    hands: HashSet<Uuid>,
}

impl<'a> Piles<'a> {
    /// Leaves one of each pile in the lists of loose items, which goes on
    /// a HUD point when one of its copies did.
    pub(super) fn thin(&self, folders: &mut Folders, open: &mut HashMap<Uuid, Vec<(&'a InvItem, Kind)>>) {
        for pile in self.items.iter().flatten().filter(|pile| !pile.more.is_empty()) {
            let folder = pile.first.parent;
            if folders.place(folder).is_some() {
                continue;
            }
            let Some(list) = open.get_mut(&folder) else {
                continue;
            };
            let on_hud = |(it, kind): &(&InvItem, Kind)| *kind == Kind::Object { hud: true } && pile.more.contains(&it.id);
            if list.iter().any(on_hud)
                && let Some((_, kind)) = list.iter_mut().find(|(it, _)| it.id == pile.first.id)
            {
                *kind = Kind::Object { hud: true };
            }
            list.retain(|(it, _)| !pile.more.contains(&it.id));
        }
    }

    /// Puts every pile on the card its first item is on, or makes one, and
    /// then the loose piles on the card of the same item where it belongs.
    pub(super) fn fold(self, folders: &mut Folders, used: &HashMap<Uuid, u32>, found: &mut Vec<Group>) {
        if self.items.is_empty() {
            return;
        }
        let mut cards = Cards::new(&self.items, found);
        for pile in self.items.iter().flatten().filter(|pile| !pile.more.is_empty()) {
            // a product's own copies are on its card already
            let known = || pile.more.iter().chain([&pile.first.id]).any(|id| cards.on.contains_key(id));
            if folders.place(pile.first.parent).is_none() || (pile.more.len() < MAX_VERSIONS && !known()) {
                cards.join(pile.first, &pile.more);
            }
        }
        let mut places = Places {
            inv: self.inv,
            system: HashMap::new(),
            words: HashMap::new(),
        };
        for item in self.items.iter().filter(|item| item.len() > 1) {
            places.gather(folders, &mut cards, item);
        }
        cards.lead(&self.hands);
        cards.close(used);
    }
}

/// The cards found so far, and those each copy is on.
struct Cards<'g> {
    found: &'g mut Vec<Group>,
    on: HashMap<Uuid, Vec<usize>>,
    /// Cards whose items went to another one, and those with new copies.
    gone: HashSet<usize>,
    changed: HashSet<usize>,
}

impl<'g> Cards<'g> {
    fn new(items: &[Vec<Pile>], found: &'g mut Vec<Group>) -> Self {
        let mut asked: HashSet<Uuid> = HashSet::new();
        for pile in items.iter().flatten() {
            asked.insert(pile.first.id);
            asked.extend(&pile.more);
        }
        let mut on: HashMap<Uuid, Vec<usize>> = HashMap::new();
        // an extra's own card is the hair's (`Groups::card_of`)
        for (at, group) in found.iter().enumerate().filter(|(_, g)| !g.alone) {
            for id in variants::items_of(group).into_iter().filter(|id| asked.contains(id)) {
                let list = on.entry(id).or_default();
                if list.last() != Some(&at) {
                    list.push(at);
                }
            }
        }
        Self {
            found,
            on,
            gone: HashSet::new(),
            changed: HashSet::new(),
        }
    }

    /// Makes `more` copies of `first` on every card it is on; on one of its
    /// own when it is on none.
    fn join(&mut self, first: &InvItem, more: &[Uuid]) {
        let on = match self.on.get(&first.id) {
            Some(on) => on.clone(),
            None if more.is_empty() => return,
            None => {
                self.found.push(Group {
                    members: vec![first.id],
                    folder: Some(first.parent),
                    fits: vec![Vec::new()],
                    ..Group::default()
                });
                vec![self.found.len() - 1]
            }
        };
        for at in &on {
            let Some(group) = self.found.get_mut(*at) else {
                continue;
            };
            let own = group
                .copies
                .iter_mut()
                .find(|(kept, older)| *kept == first.id || older.contains(&first.id));
            match own {
                Some((_, older)) => older.extend(more),
                None => group.copies.push((first.id, more.to_vec())),
            }
            self.changed.insert(*at);
        }
        for id in more.iter().chain([&first.id]) {
            self.on.insert(*id, on.clone());
        }
    }

    /// The card of a loose pile, if any, when nothing but the pile is on it.
    fn loose(&self, pile: &Pile) -> Option<Option<usize>> {
        let Some(on) = self.on.get(&pile.first.id) else {
            return Some(None);
        };
        let [at] = on[..] else {
            return None;
        };
        let group = self.found.get(at)?;
        let own = variants::items_of(group);
        let alone = own.iter().all(|id| *id == pile.first.id || pile.more.contains(id));
        alone.then_some(Some(at))
    }

    fn version(&self, id: Uuid) -> bool {
        self.on
            .get(&id)
            .is_none_or(|on| on.iter().any(|at| self.found.get(*at).is_some_and(|g| g.members.contains(&id))))
    }

    /// Has the copy the user set something by hand for worn in the place of
    /// one they set nothing for (`variants::dedupe` knows the looks alone).
    fn lead(&mut self, hands: &HashSet<Uuid>) {
        for group in self.found.iter_mut().filter(|g| !g.copies.is_empty()) {
            for at in 0..group.copies.len() {
                let Some((kept, older)) = group.copies.get(at) else {
                    continue;
                };
                let first = older.iter().find(|id| hands.contains(*id) && !hands.contains(kept));
                if let Some((kept, first)) = first.map(|first| (*kept, *first)) {
                    swap(group, kept, first);
                }
            }
        }
    }

    fn close(self, used: &HashMap<Uuid, u32>) {
        for at in &self.changed {
            if let Some(group) = self.found.get_mut(*at) {
                group.used = variants::used_of(group, used);
            }
        }
        let mut at = 0;
        self.found.retain(|_| {
            at += 1;
            !self.gone.contains(&(at - 1))
        });
    }
}

/// Changes the places of two copies on their card.
fn swap(group: &mut Group, a: Uuid, b: Uuid) {
    let pairs = |list: &mut Vec<(Uuid, Vec<Uuid>)>, change: &dyn Fn(&mut Uuid)| {
        for (id, more) in list {
            change(id);
            more.iter_mut().for_each(change);
        }
    };
    let change = |id: &mut Uuid| {
        if *id == a {
            *id = b;
        } else if *id == b {
            *id = a;
        }
    };
    for e in &mut group.extras {
        e.members.iter_mut().chain(&mut e.huds).for_each(change);
        pairs(&mut e.together, &change);
    }
    let parts = [&mut group.members, &mut group.huds, &mut group.spare_huds, &mut group.alphas];
    parts.into_iter().flatten().for_each(change);
    pairs(&mut group.together, &change);
    pairs(&mut group.copies, &change);
}

/// What the folders of copies say, each read once.
struct Places<'a> {
    inv: &'a Inventory,
    /// Whether a folder is, or lies below, one things only arrive in.
    system: HashMap<Uuid, Option<Rank>>,
    /// The telling words of a folder's name.
    words: HashMap<Uuid, Vec<String>>,
}

impl Places<'_> {
    /// The place of a folder in or below Objects, Lost And Found and the
    /// Received Items; `None` for any other.
    fn system(&mut self, folder: Uuid) -> Option<Rank> {
        let inv = self.inv;
        *self.system.entry(folder).or_insert_with(|| {
            let kind = |id: Uuid| inv.folders.get(&id).map_or(-1, |f| f.info.type_default);
            actions::ancestors(inv, folder).find_map(|at| match kind(at) {
                FT_OBJECTS if at == folder => Some(Rank::Objects),
                FT_OBJECTS => Some(Rank::Sorted),
                FT_LOST_AND_FOUND | FT_INBOX => Some(Rank::Arrived),
                _ => None,
            })
        })
    }

    /// Whether the name of a folder has one of these words.
    fn named(&mut self, folder: Uuid, words: &[String]) -> bool {
        let inv = self.inv;
        let own = self
            .words
            .entry(folder)
            .or_insert_with(|| telling(variants::folder_name(inv, folder)));
        own.iter().any(|w| words.contains(w))
    }

    /// How well an item lies; `None` in a product's folder that says
    /// nothing of it, or in one that is a collection of it.
    fn rank(&mut self, folders: &mut Folders, cards: &Cards, pile: &Pile, words: &[String]) -> Option<Rank> {
        let folder = pile.first.parent;
        if pile.more.len() >= MAX_VERSIONS && !cards.on.contains_key(&pile.first.id) {
            return None;
        }
        let Some(place) = folders.place(folder) else {
            return Some(self.system(folder).unwrap_or(Rank::Shelf));
        };
        let whole = variants::folder_name(self.inv, folder)
            .trim()
            .eq_ignore_ascii_case(pile.first.name.trim());
        let said = whole || self.named(place, words) || (place != folder && self.named(folder, words));
        let rank = if cards.version(pile.first.id) { Rank::Product } else { Rank::Part };
        said.then_some(rank)
    }

    /// Puts the loose piles of one item on the card of the one that lies
    /// where it belongs.
    fn gather(&mut self, folders: &mut Folders, cards: &mut Cards, item: &[Pile]) {
        let words = item.first().map_or_else(Vec::new, |pile| telling(&pile.first.name));
        let ranks: Vec<Option<Rank>> = item.iter().map(|pile| self.rank(folders, cards, pile, &words)).collect();
        // a name without a word of its own goes to its product only
        let best = item.iter().zip(&ranks).filter_map(|(pile, rank)| Some(((*rank)?, pile)));
        let best = best.filter(|(rank, _)| !words.is_empty() || *rank >= Rank::Part);
        let best = best.max_by_key(|(rank, pile)| (*rank, pile.hand, pile.looks, pile.first.created_at, Reverse(pile.first.id)));
        let Some((best, host)) = best else {
            return;
        };
        for (pile, rank) in item.iter().zip(&ranks) {
            // only from where things arrive or lie loose; what the user set
            // by hand would be lost on another's card
            let moves = rank.is_some_and(|rank| rank < Rank::Shelf && rank < best) && (host.hand || !pile.hand);
            if !moves {
                continue;
            }
            let Some(card) = cards.loose(pile) else {
                continue;
            };
            cards.gone.extend(card);
            let all: Vec<Uuid> = [pile.first.id].iter().chain(&pile.more).copied().collect();
            cards.join(host.first, &all);
        }
    }
}

/// The words of a name that tell a product from others.
fn telling(name: &str) -> Vec<String> {
    Said::of(name, &product::read(name)).telling().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::super::store::Store;
    use super::super::{AT_CLOTHING, AT_OBJECT, ItemMeta, wt};
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::InvFolder;
    use std::sync::Arc;
    use variants::Groups;

    /// The saved points of an object worn on the body and of a HUD.
    const WORN: u32 = 2;
    const HUD: u32 = 33;

    fn id(n: usize) -> Uuid {
        Uuid::from_u128(n as u128)
    }

    /// An inventory of lines, "folder / folder | item | type": the items are
    /// `id(100)`, `id(101)`… in their order, each made a day after the one
    /// before. "*" before a name says that another maker made it.
    fn wardrobe(lines: &[&str]) -> (Inventory, HashMap<String, Uuid>) {
        let mut inv = Inventory::default();
        let mut folders: HashMap<String, Uuid> = HashMap::new();
        let folder = |inv: &mut Inventory, own: Uuid, parent: Uuid, kind: i32, name: &str| {
            let info = InvFolder {
                id: own,
                parent,
                name: name.into(),
                type_default: kind,
                ..Default::default()
            };
            inv.folders.insert(
                own,
                Folder {
                    info,
                    children: Vec::new(),
                    items: Vec::new(),
                    state: FetchState::Fetched,
                    library: false,
                },
            );
            if let Some(above) = inv.folders.get_mut(&parent) {
                above.children.push(own);
            }
        };
        folder(&mut inv, id(1), Uuid::nil(), 8, "My Inventory");
        inv.root = id(1);
        for (n, line) in lines.iter().enumerate() {
            let mut parts = line.split(" | ");
            let (way, name) = (parts.next().expect("a folder"), parts.next().expect("a name"));
            let (asset_type, flags) = match parts.next().unwrap_or_default() {
                "tattoo" => (AT_CLOTHING, u32::from(wt::TATTOO)),
                "hud" => (AT_OBJECT, HUD),
                "never worn" => (AT_OBJECT, 0),
                _ => (AT_OBJECT, WORN),
            };
            let (mut parent, mut path) = (id(1), String::new());
            for name in way.split(" / ") {
                path = if path.is_empty() { name.into() } else { format!("{path} / {name}") };
                let kind = match path.as_str() {
                    "Objects" => FT_OBJECTS,
                    "Lost And Found" => FT_LOST_AND_FOUND,
                    "Received Items" => FT_INBOX,
                    _ => -1,
                };
                let next = id(10_000 + folders.len());
                parent = *folders.entry(path.clone()).or_insert_with(|| {
                    folder(&mut inv, next, parent, kind, name);
                    next
                });
            }
            let own = name.strip_prefix('*');
            inv.items.insert(
                id(100 + n),
                InvItem {
                    id: id(100 + n),
                    parent,
                    name: own.unwrap_or(name).into(),
                    asset_type,
                    flags,
                    creator: id(if own.is_some() { 8 } else { 7 }),
                    created_at: 1_000 + 86_400 * i64::try_from(n).expect("few"),
                    ..Default::default()
                },
            );
            if let Some(f) = inv.folders.get_mut(&parent) {
                f.items.push(id(100 + n));
            }
        }
        (inv, folders)
    }

    fn cards(inv: &Inventory, data: &Data) -> Arc<Groups> {
        Store::in_memory(data.clone()).variants_now(inv)
    }

    /// The cards that hold copies: what each wears, the first line 0, and
    /// its copies in their order.
    fn found(inv: &Inventory, data: &Data) -> Vec<(usize, Vec<usize>)> {
        let at = |id: &Uuid| usize::try_from(id.as_u128()).expect("small") - 100;
        let groups = cards(inv, data);
        let own = groups.all().iter().flat_map(|g| &g.copies);
        let mut out: Vec<(usize, Vec<usize>)> = own.map(|(kept, more)| (at(kept), more.iter().map(at).collect())).collect();
        out.sort();
        out
    }

    fn copies(lines: &[&str]) -> Vec<(usize, Vec<usize>)> {
        found(&wardrobe(lines).0, &Data::default())
    }

    #[test]
    fn copies_in_one_folder_are_one_card() {
        let three = ["#odds | Tavi Clutch"; 3];
        assert_eq!(copies(&three), [(2, vec![1, 0])], "the newest is worn");
        let (inv, _) = wardrobe(&three);
        let groups = cards(&inv, &Data::default());
        assert_eq!(groups.all().len(), 1);
        assert_eq!(held(&groups.all()[0], id(102)), 3);
        assert_eq!(held(&groups.all()[0], id(100)), 3);
        assert!(groups.hidden(id(100)) && !groups.hidden(id(102)));
        assert_eq!(copies(&["#odds | tavi clutch ", "#odds | Tavi Clutch"]), [(1, vec![0])]);
        assert_eq!(copies(&["#odds | Tavi Remote | hud", "#odds | Tavi Remote"]), [(1, vec![0])]);
    }

    #[test]
    fn two_things_are_no_copies() {
        for lines in [
            ["#odds | Tavi Clutch", "#odds | *Tavi Clutch"],
            ["#odds | Tavi Clutch", "#odds | Tavi Clutch | tattoo"],
            ["#odds | Tavi Clutch", "#odds | Tavi Clutch 2"],
            ["#odds | Object", "#odds | Object"],
            ["#odds | HUD 2", "#odds | HUD 2"],
            ["#odds | meshId0_name", "#odds | meshId0_name"],
        ] {
            assert_eq!(copies(&lines), [], "{lines:?}");
        }
        assert_eq!(copies(&["#odds | Vela Brick"; 41]), [], "a collection");
        assert_eq!(copies(&["#odds | Vela Brick"; 40]).len(), 1);
    }

    #[test]
    fn what_a_name_says() {
        for name in ["Object", "HUD 2", "meshId0_name", "prim0-mesh", "slot5", "Ring", "***", ""] {
            assert!(says_nothing(name), "{name}");
        }
        for name in ["Tavi Ring", "Vela", "HUD Vela", "指輪"] {
            assert!(!says_nothing(name), "{name}");
        }
    }

    #[test]
    fn a_pair_with_a_copy_of_one_side_stays_a_pair() {
        let (inv, _) = wardrobe(&[
            "#odds | Tavi Studs (left)",
            "#odds | Tavi Studs (left)",
            "#odds | Tavi Studs (right)",
        ]);
        let groups = cards(&inv, &Data::default());
        assert_eq!(groups.all().len(), 1);
        assert_eq!(groups.all()[0].together, [(id(101), vec![id(102)])]);
        assert_eq!(groups.all()[0].copies, [(id(101), vec![id(100)])]);
    }

    #[test]
    fn a_choice_by_hand_then_a_saved_look_then_the_date_says_which_is_worn() {
        let (mut inv, _) = wardrobe(&["#odds | Tavi Clutch"; 3]);
        let mut data = Data::default();
        // a look that uses the oldest
        let looks = InvFolder {
            id: id(2),
            parent: id(1),
            name: "My Outfits".into(),
            type_default: crate::world::appearance::FT_MY_OUTFITS,
            ..Default::default()
        };
        inv.folders.insert(
            id(2),
            Folder {
                info: looks,
                children: Vec::new(),
                items: vec![id(3)],
                state: FetchState::Fetched,
                library: false,
            },
        );
        inv.items.insert(
            id(3),
            InvItem {
                id: id(3),
                parent: id(2),
                asset_type: 24,
                asset_id: id(100),
                ..Default::default()
            },
        );
        assert_eq!(found(&inv, &data), [(0, vec![2, 1])]);
        let favorite = ItemMeta {
            favorite: true,
            ..Default::default()
        };
        data.items.insert(id(101), favorite.clone());
        assert_eq!(found(&inv, &data), [(1, vec![0, 2])]);
        // in a product's folder too
        let (inv, _) = wardrobe(&[
            "Vix Liora Dress | Liora Dress - Legacy",
            "Vix Liora Dress | Liora Dress - Legacy",
            "Vix Liora Dress | Liora Dress - Reborn",
        ]);
        assert_eq!(found(&inv, &Data::default()), [(1, vec![0])]);
        let mut data = Data::default();
        data.items.insert(id(100), favorite);
        assert_eq!(found(&inv, &data), [(0, vec![1])]);
        assert!(cards(&inv, &data).of(id(100)).is_some_and(|g| g.members.len() == 2));
    }

    #[test]
    fn a_loose_copy_goes_to_its_product() {
        assert_eq!(
            copies(&["Vix Liora Dress | Liora Dress - Legacy", "Objects | Liora Dress - Legacy"]),
            [(0, vec![1])],
            "the product's is worn, older as it is"
        );
        let lost = "Lost And Found | Liora Dress - Legacy";
        assert_eq!(
            copies(&["Vix Liora Dress | Liora Dress - Legacy", lost, lost, lost]),
            [(0, vec![3, 2, 1])]
        );
        // on a card of several versions, and as its HUD
        let (inv, _) = wardrobe(&[
            "Vix Liora Dress | Liora Dress - Legacy",
            "Vix Liora Dress | Liora Dress - Reborn",
            "Vix Liora Dress | Liora Dress HUD | hud",
            "Objects | Liora Dress - Reborn",
            "Lost And Found | Liora Dress HUD | hud",
        ]);
        let groups = cards(&inv, &Data::default());
        assert_eq!(groups.all().len(), 1);
        assert_eq!(groups.all()[0].members.len(), 2);
        assert_eq!(groups.all()[0].copies, [(id(101), vec![id(103)]), (id(102), vec![id(104)])]);
        // on a product's card however many there are, but on no collection
        let mut many = vec!["Vix Liora Dress | Liora Dress - Legacy"; 60];
        many.push("Objects | Liora Dress - Legacy");
        assert_eq!(copies(&many), []);
        many.push("Vix Liora Dress | Liora Dress - Reborn");
        assert_eq!(copies(&many).iter().map(|(_, more)| more.len()).collect::<Vec<_>>(), [60]);
    }

    #[test]
    fn a_loose_copy_goes_to_where_the_user_sorted_it() {
        assert_eq!(
            copies(&["Objects / #art | Tavi Clutch", "Lost And Found | Tavi Clutch"]),
            [(0, vec![1])]
        );
        assert_eq!(copies(&["#hair | Tavi Clutch", "Objects / #art | Tavi Clutch"]), [(0, vec![1])]);
        assert_eq!(copies(&["Objects | Tavi Clutch", "Received Items | Tavi Clutch"]), [(0, vec![1])]);
        // two shelves are the user's own doing
        assert_eq!(copies(&["#hair | Tavi Clutch", "#odds | Tavi Clutch"]), []);
        assert_eq!(copies(&["Lost And Found | Tavi Clutch", "Received Items | Tavi Clutch"]), []);
    }

    #[test]
    fn a_loose_copy_stays_when_its_place_is_unsure() {
        for lines in [
            // a saved set, and a folder that may be a product's
            ["Weekend | Rosie Base Hands", "Objects | Rosie Base Hands"],
            ["Vix Liora Dress | Liora Dress - Legacy", "Objects / Tavi | Liora Dress - Legacy"],
            ["Vix Liora Dress | Object", "Objects | Object"],
            ["Vix Liora Dress | Liora Dress - Legacy", "Objects | *Liora Dress - Legacy"],
            ["Oban Hair - Core | Oban Hair", "Oban Hair - Pastel | Oban Hair Tie"],
            ["Vix Liora Dress / #variations | Liora Dress", "Objects | Liora Dress"],
            // the other one is no card in the wardrobe
            ["#art | Zorb Lamp | never worn", "Objects | Zorb Lamp"],
        ] {
            assert_eq!(copies(&lines), [], "{lines:?}");
        }
        let (inv, folders) = wardrobe(&["Vix Liora Dress | Liora Dress - Legacy", "Objects | Liora Dress - Legacy"]);
        for (hidden, stays) in [("Vix Liora Dress", true), ("Objects", true)] {
            let mut data = Data::default();
            data.hidden_folders.insert(folders[hidden]);
            assert_eq!(found(&inv, &data).is_empty(), stays, "{hidden}");
        }
        // what the user set for the loose one is not lost
        let mut data = Data::default();
        let favorite = ItemMeta {
            favorite: true,
            ..Default::default()
        };
        data.items.insert(id(101), favorite.clone());
        assert_eq!(found(&inv, &data), []);
        data.items.insert(id(100), favorite);
        assert_eq!(found(&inv, &data), [(0, vec![1])]);
        // nor taken out of a card again once broken up
        let mut data = Data::default();
        variants::ungroup(&mut data, &[id(100), id(101)]);
        assert_eq!(found(&inv, &data), []);
    }

    #[test]
    fn a_hidden_card_is_not_brought_back_by_a_loose_copy() {
        let (inv, _) = wardrobe(&[
            "Vix Liora Dress | Liora Dress - Legacy",
            "Vix Liora Dress | Liora Dress - Reborn",
            "Vix Liora Dress | Liora Dress HUD | hud",
            "Objects | Liora Dress - Legacy",
            "Objects | Liora Dress - Legacy",
        ]);
        assert_eq!(found(&inv, &Data::default()), [(0, vec![4, 3])]);
        let mut data = Data::default();
        data.hide_card(&[id(100), id(101), id(102)]);
        assert_eq!(found(&inv, &data), [(4, vec![3])], "the loose ones are a card of their own");
        assert!(cards(&inv, &data).of(id(104)).is_some_and(|g| g.members == [id(104)]));
        // hidden with its copies, all of it stays hidden
        data.hide_card(&[id(100), id(101), id(102), id(103), id(104)]);
        assert_eq!(found(&inv, &data), []);
        data.show_card(id(100));
        assert_eq!(found(&inv, &data), [(0, vec![4, 3])]);
    }

    #[test]
    fn a_name_every_product_of_a_maker_uses_makes_no_copies() {
        for name in [
            "Color HUD",
            "Fatpack HUD",
            "Legacy",
            "Top",
            "Shoes [Legacy]",
            "Alpha",
            "Black",
            "Style 2",
            "Textures",
        ] {
            assert!(says_nothing(name), "{name}");
            let line = format!("Objects | {name}");
            assert_eq!(copies(&[&line, &line]), [], "{name}");
        }
        for name in ["Vela Top", "Vela Color HUD", "Vela - Legacy", "Vela Body - Lara"] {
            assert!(!says_nothing(name), "{name}");
            let line = format!("Objects | {name}");
            assert_eq!(copies(&[&line, &line]), [(1, vec![0])], "{name}");
        }
    }

    #[test]
    fn a_category_taken_off_by_hand_is_kept() {
        let (inv, _) = wardrobe(&["Vix Liora Dress | Liora Dress - Legacy", "Objects | Liora Dress - Legacy"]);
        let mut data = Data::default();
        data.set_category(id(101), "jewelry", false);
        assert!(!data.items[&id(101)].declined.is_empty());
        assert_eq!(found(&inv, &data), [], "the loose one stays a card of its own");
        // on one card, it is the one that stands for both
        let (inv, _) = wardrobe(&["#odds | Tavi Clutch"; 2]);
        let mut data = Data::default();
        data.set_category(id(100), "jewelry", false);
        assert_eq!(found(&inv, &data), [(0, vec![1])]);
    }

    #[test]
    fn only_the_main_pieces_copies_are_of_it() {
        let group = Group {
            members: vec![id(1)],
            together: vec![(id(1), vec![id(2)])],
            huds: vec![id(3)],
            alphas: vec![id(4)],
            copies: (1..=4).map(|n| (id(n), vec![id(10 + n)])).collect(),
            ..Group::default()
        };
        assert_eq!(of_main(&group).copied().collect::<Vec<_>>(), [id(11), id(12)]);
    }
}
