//! What the Studio's rules say of every piece the wardrobe may show, read
//! ahead (Aurora's own): its place, its categories, the bodies it is made
//! for, whether the Unsorted inbox waits for it, and its name as a search
//! reads it.
//!
//! A filter on a place asked the rules about every piece on the frame that
//! drew it, a visible stutter with a big wardrobe. The shelf is part of the
//! `reading` instead, made on its thread; a frame looks the answers up. An
//! answer stands while what it was read from is the same (`Piece::holds`),
//! so a reading after a change asks the rules about the changed pieces only.
//!
//! The answers are those of pieces that are not worn: a worn one is asked
//! about with the point it is on (`Shelf::fact`), and so is one the user has
//! just changed, whose answer must not wait for the next reading.

use super::board::{self, Place, Sure};
use super::fit::{self, Brand};
use super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, CategoryId, Data, ItemInfo, ItemMeta, inbox, inventory as studio_inv, search, tagging};
use crate::natural_order;
use crate::world::inventory::Inventory;
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use uuid::Uuid;

/// What the rules say of one piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub place: Place,
    pub sure: Sure,
    /// The categories it shows in (`tagging::effective`).
    pub categories: BTreeSet<CategoryId>,
    /// The bodies it is made for; empty for one that names none.
    pub brands: BTreeSet<Brand>,
    /// The Unsorted inbox waits for it (`inbox::unplaced`).
    pub unplaced: bool,
}

impl Fact {
    /// Asks the rules; `point` is the one the piece is worn on, if it is.
    pub fn of(data: &Data, info: &ItemInfo, point: Option<u8>) -> Self {
        let (place, sure) = board::place_of(data, info, point);
        Self {
            place,
            sure,
            categories: tagging::effective(data, info, point),
            brands: fit::item_brands(info),
            unplaced: inbox::unplaced(data, info, point),
        }
    }

    /// Whether the piece fits `body`, as `fit::fits` says it.
    pub fn fits(&self, body: Brand) -> bool {
        self.brands.is_empty() || self.brands.contains(&body)
    }
}

/// What the user said of a piece by hand, as far as the rules read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Said {
    place: Option<Place>,
    categories: BTreeSet<CategoryId>,
    declined: BTreeSet<CategoryId>,
}

impl Said {
    fn of(meta: Option<&ItemMeta>) -> Self {
        meta.map_or_else(Self::default, |m| Self {
            place: m.place,
            categories: m.categories.clone(),
            declined: m.declined.clone(),
        })
    }

    fn is(&self, meta: Option<&ItemMeta>) -> bool {
        match meta {
            Some(m) => self.place == m.place && self.categories == m.categories && self.declined == m.declined,
            None => self.place.is_none() && self.categories.is_empty() && self.declined.is_empty(),
        }
    }
}

/// A piece with what its answer was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Piece {
    info: ItemInfo,
    said: Said,
    fact: Fact,
    /// The name in plain letters (`search::plain`).
    plain: String,
}

/// The answers for every piece, and the pieces by name.
#[derive(Debug, Default)]
pub struct Shelf {
    /// The data the answers were read with: its rules and categories.
    data: Arc<Data>,
    /// Each piece, with the folder it is in.
    pieces: HashMap<Uuid, (Uuid, Arc<Piece>)>,
    /// The names of these folders as a search reads them
    /// (`search::Folders::names`).
    folders: HashMap<Uuid, String>,
    /// Every piece in the order of the names, capital letters or not, those
    /// of one name by their id.
    by_name: Vec<Uuid>,
}

/// Every piece of `inv` by name, capital letters or not, those of one name
/// by their id.
pub fn by_name(inv: &Inventory) -> Vec<Uuid> {
    let pieces = inv.items.values().filter(|it| wearable(it.asset_type));
    let mut named: Vec<(natural_order::Key, Uuid)> = pieces.map(|it| (natural_order::key(&it.name), it.id)).collect();
    named.sort_unstable();
    named.into_iter().map(|(_, id)| id).collect()
}

fn wearable(asset_type: i32) -> bool {
    matches!(asset_type, AT_CLOTHING | AT_OBJECT | AT_BODYPART)
}

/// Whether the rules answer the same with both.
fn same_rules(a: &Data, b: &Data) -> bool {
    std::ptr::eq(a, b) || (a.rules == b.rules && a.categories == b.categories)
}

impl Shelf {
    /// Reads every wearable of `inv`, taking over from `last` what still
    /// holds. Those the wardrobe leaves out (the Library, the Trash, a hidden
    /// folder) are read too: whether they show changes with a click.
    pub fn read(inv: &Inventory, data: &Arc<Data>, last: Option<&Self>) -> Self {
        let last = last.filter(|last| same_rules(&last.data, data));
        let mut pieces = HashMap::new();
        let mut above = search::Folders::new(inv);
        let mut folders: HashMap<Uuid, String> = HashMap::new();
        for it in inv.items.values() {
            if !wearable(it.asset_type) {
                continue;
            }
            let Some(info) = studio_inv::item_info(inv, it.id) else {
                continue;
            };
            folders.entry(it.parent).or_insert_with(|| above.names(it.parent).to_owned());
            let meta = data.items.get(&it.id);
            let kept = last
                .and_then(|last| last.pieces.get(&it.id))
                .map(|(_, piece)| piece)
                .filter(|piece| piece.info == info && piece.said.is(meta));
            let piece = match kept {
                Some(piece) => Arc::clone(piece),
                None => Arc::new(Piece {
                    said: Said::of(meta),
                    fact: Fact::of(data, &info, None),
                    plain: search::plain(&info.name),
                    info,
                }),
            };
            pieces.insert(it.id, (it.parent, piece));
        }
        Self {
            data: Arc::clone(data),
            pieces,
            folders,
            by_name: by_name(inv),
        }
    }

    /// Every piece in the order of the names.
    pub fn by_name(&self) -> &[Uuid] {
        &self.by_name
    }

    /// The name of `id` and those of its folders as a search reads them
    /// (`Search::look_in`).
    pub fn names(&self, id: Uuid) -> Option<(&str, &str)> {
        let (folder, piece) = self.pieces.get(&id)?;
        Some((&piece.plain, self.folders.get(folder).map_or("", String::as_str)))
    }

    /// What the rules say of `id` for `data` as it is now, worn on `point` if
    /// it is worn. Read ahead for a piece that is not worn and that the user
    /// changed nothing about since; a rule changed since tells with the next
    /// reading. `None` for what cannot be worn.
    pub fn fact(&self, inv: &Inventory, data: &Data, id: Uuid, point: Option<u8>) -> Option<Cow<'_, Fact>> {
        if point.is_none()
            && let Some((_, piece)) = self.pieces.get(&id)
            && piece.said.is(data.items.get(&id))
        {
            return Some(Cow::Borrowed(&piece.fact));
        }
        ask(inv, data, id, point)
    }
}

/// `Shelf::fact` without a shelf: the rules asked now.
pub fn ask(inv: &Inventory, data: &Data, id: Uuid, point: Option<u8>) -> Option<Cow<'static, Fact>> {
    studio_inv::item_info(inv, id).map(|info| Cow::Owned(Fact::of(data, &info, point)))
}

#[cfg(test)]
mod tests {
    use super::super::wt;
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, name: &str) {
        let info = InvFolder {
            id: id(n),
            parent: id(parent),
            name: name.into(),
            type_default: if parent == 0 { 8 } else { -1 },
            ..Default::default()
        };
        let folder = Folder {
            info,
            children: Vec::new(),
            items: Vec::new(),
            state: FetchState::Fetched,
            library: false,
        };
        inv.folders.insert(id(n), folder);
    }

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, flags: u32) {
        let item = InvItem {
            id: id(n),
            parent: id(parent),
            name: name.into(),
            asset_type,
            flags,
            ..Default::default()
        };
        inv.items.insert(id(n), item);
    }

    /// Folders and pieces of every kind, among them two of one name.
    fn wardrobe() -> Inventory {
        let mut inv = Inventory {
            root: id(1),
            ..Default::default()
        };
        folder(&mut inv, 1, 0, "My Inventory");
        for (n, name) in ["Summer Dress", "Zorblax", "Boots [Legacy]", "Top and Skirt"]
            .into_iter()
            .enumerate()
        {
            folder(&mut inv, 10 + n as u128, 1, name);
        }
        let names = [
            "Gold Ring",
            "Zorblax 3000",
            "kana Top 10",
            "Kana Top 2",
            "Kana Top 2",
            "Skirt [Reborn]",
            "Color HUD",
            "Hair Bow",
            "Lace Panties",
            "Alpha",
            "2 Socks",
            "10 Socks",
        ];
        for n in 0..96_u128 {
            let name = names[(n * 7 % 12) as usize];
            let (kind, flags) = match n % 8 {
                0 => (AT_BODYPART, u32::from(wt::SKIN)),
                1 => (AT_CLOTHING, u32::from(wt::ALPHA)),
                2 => (AT_CLOTHING, u32::from(wt::TATTOO)),
                3 => (AT_OBJECT, 33),
                4 => (AT_OBJECT, 7),
                _ => (AT_OBJECT, 0),
            };
            item(&mut inv, 100 + n, 10 + n % 4, name, kind, flags);
        }
        // no piece to wear
        item(&mut inv, 900, 10, "Notes", 7, 0);
        inv
    }

    /// The shelf says of every piece what the rules say now, and holds the
    /// same as one read from nothing.
    fn check(shelf: &Shelf, inv: &Inventory, data: &Arc<Data>) {
        let fresh = Shelf::read(inv, data, None);
        assert_eq!(shelf.pieces, fresh.pieces);
        assert_eq!(shelf.folders, fresh.folders);
        assert_eq!(shelf.by_name, fresh.by_name);
        let mut named: Vec<&InvItem> = inv.items.values().filter(|it| it.asset_type != 7).collect();
        named.sort_by_key(|it| it.id);
        named.sort_by(|a, b| natural_order::cmp(&a.name, &b.name));
        assert_eq!(shelf.by_name(), named.iter().map(|it| it.id).collect::<Vec<_>>());
        let mut folders = search::Folders::new(inv);
        for it in &named {
            let names = (search::plain(&it.name), folders.names(it.parent).to_owned());
            assert_eq!(shelf.names(it.id), Some((names.0.as_str(), names.1.as_str())));
        }
        for it in inv.items.values() {
            let info = studio_inv::item_info(inv, it.id);
            for point in [None, Some(2), Some(35)] {
                let said = shelf.fact(inv, data, it.id, point).map(Cow::into_owned);
                assert_eq!(said, info.as_ref().map(|i| Fact::of(data, i, point)), "{} on {point:?}", it.name);
            }
        }
    }

    #[test]
    fn a_fact_is_what_the_rules_say() {
        let (inv, data) = (wardrobe(), Arc::new(Data::default()));
        let shelf = Shelf::read(&inv, &data, None);
        check(&shelf, &inv, &data);
        for it in inv.items.values().filter(|it| it.asset_type != 7) {
            let info = studio_inv::item_info(&inv, it.id).expect("a piece");
            let fact = shelf.fact(&inv, &data, it.id, None).expect("a fact");
            assert_eq!((fact.place, fact.sure), board::place_of(&data, &info, None));
            assert_eq!(fact.categories, tagging::effective(&data, &info, None));
            assert_eq!(fact.unplaced, inbox::unplaced(&data, &info, None));
            for body in [Brand::Legacy, Brand::Reborn] {
                assert_eq!(fact.fits(body), fit::fits(&info, body), "{}", it.name);
            }
        }
        let any = |is: fn(&Fact) -> bool| shelf.pieces.values().any(|(_, piece)| is(&piece.fact));
        assert!(any(|f| f.unplaced) && any(|f| !f.brands.is_empty()));
    }

    #[test]
    fn what_did_not_change_is_taken_over() {
        let (mut inv, data) = (wardrobe(), Arc::new(Data::default()));
        let first = Shelf::read(&inv, &data, None);
        // renamed, moved to another folder, its folder renamed, gone, new
        if let Some(it) = inv.items.get_mut(&id(105)) {
            it.name = "Summer Boots".into();
        }
        if let Some(it) = inv.items.get_mut(&id(107)) {
            it.parent = id(10);
        }
        if let Some(f) = inv.folders.get_mut(&id(12)) {
            f.info.name = "Shoes [Reborn]".into();
        }
        inv.items.remove(&id(110));
        item(&mut inv, 300, 13, "New Hair", AT_OBJECT, 2);
        let second = Shelf::read(&inv, &data, Some(&first));
        check(&second, &inv, &data);
        let same = |n: u128| match (first.pieces.get(&id(n)), second.pieces.get(&id(n))) {
            (Some((_, a)), Some((_, b))) => Arc::ptr_eq(a, b),
            _ => false,
        };
        assert!(same(101) && same(109), "untouched pieces are not asked about again");
        assert!(!same(105) && !same(107) && !same(102) && !same(300));
    }

    #[test]
    fn what_the_user_says_counts_at_once() {
        let (inv, data) = (wardrobe(), Arc::new(Data::default()));
        let shelf = Shelf::read(&inv, &data, None);
        let mut changed = (*data).clone();
        let party = changed.add_category("Party", None).expect("a category");
        changed.set_place(id(105), Some(Place::Hair));
        // before the next reading: the piece changed, all others as read
        let now = |n: u128| shelf.fact(&inv, &changed, id(n), None).expect("a fact");
        assert_eq!((now(105).place, now(105).sure), (Place::Hair, Sure::Chosen));
        assert!(matches!(now(106), Cow::Borrowed(_)));
        // and with it, whatever the rules became
        changed.items.entry(id(106)).or_default().categories.insert(party.clone());
        changed.items.entry(id(107)).or_default().declined.insert("tops".into());
        for rule in changed.rules.iter_mut().filter(|r| r.category == "jewelry") {
            rule.enabled = false;
        }
        let changed = Arc::new(changed);
        let next = Shelf::read(&inv, &changed, Some(&shelf));
        check(&next, &inv, &changed);
        assert!(
            next.fact(&inv, &changed, id(106), None)
                .expect("a fact")
                .categories
                .contains(&party)
        );
    }
}
