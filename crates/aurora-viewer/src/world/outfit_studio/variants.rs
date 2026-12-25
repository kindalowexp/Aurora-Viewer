//! The product cards of the Studio's wardrobe (Aurora's own: none of the
//! reference viewers has it). Second Life clothing comes in one item per
//! mesh body, size and build ("Boots - Maitreya", "Boots - Legacy Perky",
//! "Hair (s)", "Hair - Rigged"), with its HUD, its alpha, bangs or a hat:
//! the wardrobe shows a product as one card that counts as one item, and
//! the card's pick panel chooses the version in rows (body, size, chest…).
//!
//! The cards are found from folder and item names alone (`product` reads
//! one name, `pieces` says what its words are), one product folder at a time:
//! - a product folder is a small folder of the user's (`sets::product`), or
//!   a bigger one whose items say its name (`sets::roomy`), never a saved
//!   look, the Trash nor the Library. A folder that begins with "#" is a
//!   shelf the user sorts products into ("#hair"), unless its items say its
//!   name. A product's body and size folders ("Maitreya", "XS") count as it
//!   and lend their body or size to the items they hold;
//! - a subfolder joins the product when it holds its HUDs, its alphas or a
//!   piece of it ("Juna Crown" in "Juna Hair"), and so do the folders of a
//!   product whose own folder holds nothing ("Kira Set / Top", "Kira Set /
//!   HUD"). The items of a subfolder that are named as the product's own are
//!   the user's own variation, worn as it is. A product unpacked twice is
//!   one, its second items copies;
//! - items are versions of one piece when kind, creator and name are the
//!   same up to the word that says what the thing is ("Kira Top"): what
//!   stands behind it makes rows. Words all versions have belong to the
//!   name, and a difference makes one row only. What stays apart by nothing
//!   but the words of a version (a tone, a number, a release) is one card
//!   all the same (`rejoin`). "Red" and "Blue" stay cards
//!   of their own but for makeup, which gets a row of its colours. An item
//!   that names only a body ("Legacy Perky") takes the folder's name;
//! - a hair is one card: its sizes, chests and styles are rows, its bangs,
//!   ties and hats go on with it (`Extra`); what can be worn without the hair
//!   has a card too. In a folder of clothes a hair is one piece among others;
//! - a left side goes on with its right one, unless the piece is held in one
//!   hand or a hair; an "L" without an "R" is a size;
//! - a HUD (an object on a HUD point, or "HUD" in its name) and an alpha (an
//!   alpha wearable, or "Alpha") have no card: they go to the pieces they
//!   name, to every card of the folder when they name none (`target`); one
//!   of another product stays an item of its own. Of several alphas the one
//!   whose words fit the piece best goes on, for the version picked
//!   (`beside`). HUDs alone in a folder are one card, those above folders of
//!   colours go with each of them;
//! - a kit of painted layers the wearer stacks (`kit`: a hose, a waistband
//!   over it, stars on top) is one card with rows for cut and colour, the
//!   layers that go on with the hose its extras (`stack`);
//! - copies of one item (the same name) are one version, the one the saved
//!   looks use (else the newest) worn. "[15]" and "[-15]" are two names.
//!
//! On a shelf every item is a card of its own; only a HUD or an alpha goes
//! with the piece there whose words it says, and a right half with its left
//! one; the versions of one thing lying there loose are one card as well
//! (`rejoin`). A box still to unpack (`unpack`) is no piece of a product: it stays
//! in sight as an item of its own, several of one name as one card.
//!
//! When in doubt nothing is grouped, since two products must never share a
//! card; "Group these" groups items by hand and "Ungroup" breaks a card up
//! for good, both kept in the Studio's file, never in the inventory.
//!
//! A card starts (`start`) on the version for the worn body when the
//! Studio's switch says so and the product's folder has no choice of its
//! own (`auto_pick`): an add-on's shape first, then the body's shape, then
//! the brand, never a shape of another body (`fit::worn_shape`), and on a
//! man's body none that may be a woman's; otherwise on the body the user
//! picked once for that store (`Data::store_bodies`).
//! Sizes and the other choices always ask, the value the saved looks use
//! most (then the one worn last) marked; a build (Rigged / Non-Rigged)
//! picks itself.

use super::addons::{self, Part};
use super::base;
use super::beside::{self, Purpose};
use super::copies::Copies;
use super::fit::{self, Brand};
use super::pieces::{self, From, Said, Term, Word};
use super::product::{self, Form, Key, Reading};
use super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, Data, ItemInfo, drawn_alphas, is_hud_point, sets, unpack, wt};
use crate::natural_order;
use crate::world::appearance::{self, FT_MY_OUTFITS};
use crate::world::inventory::{Inventory, actions};
use aurora_net::inventory::InvItem;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use uuid::Uuid;

mod rejoin;
mod stack;

const FT_TRASH: i32 = 14;
const AT_LINK: i32 = 24;
/// The most items a group made by hand holds; more items of one name than
/// this are a collection, not copies of one item.
pub const MAX_VERSIONS: usize = 40;
/// More versions of one piece than this are a collection too.
const MAX_FOUND: usize = 200;
/// Groups made by hand kept in the file.
pub const MAX_MANUAL: usize = 1000;
/// Items kept apart ("Ungroup") remembered in the file.
pub const MAX_SPLIT: usize = 20_000;
/// Product folders with a choice of their own kept in the file.
pub const MAX_FOLDERS: usize = 2000;
/// Stores whose body the file remembers (`Data::store_bodies`).
const MAX_STORE_BODIES: usize = 2000;
/// The longest store name or body value kept, in characters.
const MAX_STORE_CHARS: usize = 64;
/// The most folders a subfolder's link to its product is followed up.
const MAX_DEPTH: usize = 8;

/// What kind of item a version is: versions share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    /// Clothing or a body part, by its wearable type.
    Wearable(i32, u8),
    /// An object; one saved on a HUD point apart from the others.
    Object { hud: bool },
}

fn kind(it: &InvItem) -> Option<Kind> {
    // the wearable type of clothing, the saved point of an object
    let flags_type = (it.flags & 0xff) as u8;
    match it.asset_type {
        AT_CLOTHING | AT_BODYPART => Some(Kind::Wearable(it.asset_type, flags_type)),
        AT_OBJECT => Some(Kind::Object {
            hud: is_hud_point(flags_type),
        }),
        _ => None,
    }
}

/// The reading of a folder of one body, size or build of a product: its
/// name is only such words ("Maitreya", "Legacy Perky", "eBody Curvy",
/// "Maitreya Body", "XS", "Rigged").
fn marker_reading(name: &str) -> Option<Reading> {
    let r = product::read_marker(name);
    ((!r.bodies.is_empty() || !r.values.is_empty()) && !r.readable() && !r.hud && !r.alpha).then_some(r)
}

fn marker(name: &str) -> bool {
    marker_reading(name).is_some()
}

/// One card: the versions of its main piece and what goes on with them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    /// The versions, by name.
    pub members: Vec<Uuid>,
    /// The folder of the product they were found in (its body or size
    /// folders count as it), whose own choice of wearing the version for
    /// the body by itself the group follows (`auto_pick`).
    pub folder: Option<Uuid>,
    /// The card's own name ("Juna Hairstyle", "Odell Backpack - White");
    /// `None`: the name of the version the card shows.
    pub title: Option<String>,
    /// The choices the versions differ by, in the order the pick panel
    /// shows them; empty for a card of one version. Versions that no value
    /// tells apart get one row of their names.
    pub rows: Vec<Row>,
    /// Each member's value in each row, in `members` order: `picks[m][r]`
    /// indexes `rows[r].values`. Empty when `rows` is.
    pub picks: Vec<Vec<u16>>,
    /// What goes on with the card: bangs, a tie, a hat, a crown.
    pub extras: Vec<Extra>,
    /// The product's HUDs: one goes on with the card, several are offered
    /// to pick from.
    pub huds: Vec<Uuid>,
    /// Those of `huds` only offered, never worn by themselves: named after
    /// a piece the product's folder does not have, or a store's own (its
    /// news or its redelivery).
    pub spare_huds: Vec<Uuid>,
    /// What each of `huds` is for, in their order.
    pub hud_purposes: Vec<Purpose>,
    /// The product's alphas; those whose words fit the piece best and that
    /// are cut for the version worn go on with it (`beside::alphas_for`).
    pub alphas: Vec<Uuid>,
    /// What each of `alphas` is for, in their order.
    pub alpha_purposes: Vec<Purpose>,
    /// Those of `alphas` the user drew for the card, the newest last.
    pub drawn: Vec<drawn_alphas::DrawnAlpha>,
    /// The parts of the body the card's piece covers (`pieces::covers`).
    pub covers: u8,
    /// The user's own copies of the product's pieces in a subfolder of it
    /// ("#variations / mine 2", "Neuer Ordner"), each worn as it is.
    pub variations: Vec<Variation>,
    /// Pieces that always go on with a member: the right side of a pair
    /// whose left side is the member (gloves, stockings, earrings).
    pub together: Vec<(Uuid, Vec<Uuid>)>,
    /// Further copies of a piece of the card with the same name (the
    /// product unpacked twice), newest first, then those that lie loose
    /// elsewhere (`copies`): a member, an extra's version, a HUD or an alpha
    /// is the copy the card wears.
    pub copies: Vec<(Uuid, Vec<Uuid>)>,
    /// The bodies each member fits (`members` order), as its name and its
    /// body folder say; empty for a version that names none.
    pub fits: Vec<Vec<Fit>>,

    /// How many saved looks (My Outfits) use each item of the card; those
    /// no look uses are left out. `start` marks the value they use most.
    pub used: BTreeMap<Uuid, u32>,
    /// A card of an extra alone (a hat, a crown, shown under Accessories),
    /// where a click wears only it: its members, rows and HUDs are the
    /// extra's, and the hair's card still counts it (`Groups::card_of`).
    pub alone: bool,
}

/// What a row of a card's choices tells apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowKind {
    /// The mesh body and its shape ("Legacy", "Legacy Perky"): picks
    /// itself for the worn body when the card may (`auto_pick`).
    Body,
    /// A size ("Size 2", "S Head", "XL Breast", "Bulge M", "[M/…]"):
    /// always asks, the size the saved looks use most marked.
    Size,
    /// Another choice the maker labelled ("Boobs +", "Style A", "Shorter
    /// fringe", "V2"): asks.
    Choice,
    /// One of a pair of words (Rigged / Non-Rigged, Full / Empty, Open /
    /// Closed, With / Without).
    Pair,
    /// A makeup colour: only makeup gets one, clothing colours stay cards
    /// of their own.
    Colour,
}

/// One row of a card's choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The row's name: the maker's own label ("Size", "Head", "Bulge"),
    /// "Chest" for Breast, Breasts and Boobs, or empty for a row the
    /// window names itself (the body, a pair, a further choice, the
    /// versions' names).
    pub label: String,
    pub kind: RowKind,
    /// The values as the maker wrote them, bodies by one name each
    /// (`fit::shown`), in the order shown ("1", "2", "5 Male"; "S", "M", "L",
    /// "XL"); an empty value stands for the versions that lack the part ("[M]"
    /// beside "[M/Boobs+]", the product's own bangs beside the user's copy).
    pub values: Vec<String>,
}

/// A piece that goes on with a card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Extra {
    /// Its word as the maker wrote it ("Bangs", "Tie", "Hat", "Crown").
    pub label: String,
    /// Goes on with the card unless turned off (bangs); otherwise off until
    /// turned on (a tie, a hat, a crown).
    pub on: bool,
    /// Also a card of its own in the wardrobe, where a click wears only it
    /// (a hat, a crown, a clip: worn without the hair too).
    pub alone: bool,
    /// Its versions, rows and values, as a card's own (a hat in the hair's
    /// sizes, several bangs, the user's copy of the bangs).
    pub members: Vec<Uuid>,
    pub rows: Vec<Row>,
    pub picks: Vec<Vec<u16>>,
    /// Its own HUDs, worn only with it.
    pub huds: Vec<Uuid>,
    /// The right side of each of its versions whose left side it is (a
    /// ribbon's "L" and "R").
    pub together: Vec<(Uuid, Vec<Uuid>)>,
    /// The alphas the user drew for it, worn only with it (`drawn_alphas`).
    pub drawn: Vec<drawn_alphas::DrawnAlpha>,
}

/// The user's own copy of a product's pieces in a subfolder of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variation {
    pub folder: Uuid,
    /// The subfolder's name, as the button shows it ("mine 2", "New Folder /
    /// brown").
    pub label: String,
    pub items: Vec<Uuid>,
}

/// What one wearing of a card puts on: the window's picks, filled in by
/// `start` and changed in the pick panel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    /// A value per row of the card (`Group::rows`); `None` until picked.
    pub picks: Vec<Option<u16>>,
    /// Per extra (`Group::extras`): `None` off, else its own picks.
    pub extras: Vec<Option<Vec<Option<u16>>>>,
    /// The HUDs that go on with it.
    pub huds: Vec<Uuid>,
    /// The user picked no HUD: the one for the version worn goes on, whatever
    /// `huds` says (`beside::huds_on`).
    pub follow_huds: bool,
    /// A variation worn instead of the picks (`Group::variations` index).
    pub variation: Option<usize>,
}

/// How a card starts when it is worn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Start {
    pub choice: Choice,
    /// The pick panel opens first (a size or another choice to make, or a
    /// version the body did not settle); otherwise the card is worn at once.
    pub asks: bool,
}

/// The worn mesh body as the card picks for it: the brand and the shape
/// words of the body and its add-ons ("perky", "petite"), lower case, the
/// add-ons' first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Body {
    pub brand: Option<Brand>,
    pub shapes: Vec<String>,
    /// The makers whose heads' alphas suit what is worn; empty while the
    /// worn mesh head is not known (`base::worn_heads`).
    pub heads: Vec<&'static str>,
}

/// A body a version fits: the brand and its shape (`fit::shape_key`:
/// "perky", "pushup"; empty for the body alone). A shape named without a
/// brand that names none either ("Push Up" alone) has no brand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fit {
    pub brand: Option<Brand>,
    pub shape: String,
    /// The name says it is the woman's body ("Legacy F").
    pub female: bool,
}

/// Every card of the inventory, and the card of each item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Groups {
    list: Vec<Group>,
    /// The group each item is a version of.
    index: HashMap<Uuid, usize>,
    /// The card each item goes with, whatever its role.
    cards: HashMap<Uuid, usize>,
    /// The items a card stands for that get no card of their own.
    hidden: HashSet<Uuid>,
}

impl Groups {
    pub(super) fn new(list: Vec<Group>) -> Self {
        let mut index: HashMap<Uuid, usize> = HashMap::new();
        for (at, group) in list.iter().enumerate() {
            for id in &group.members {
                index.entry(*id).or_insert(at);
            }
        }
        // the cards of the products first: an extra's own card stands for
        // the extra only where no hair's card does
        let mut cards: HashMap<Uuid, usize> = HashMap::new();
        for alone in [false, true] {
            for (at, group) in list.iter().enumerate().filter(|(_, g)| g.alone == alone) {
                for id in items_of(group) {
                    cards.entry(id).or_insert(at);
                }
            }
        }
        let hidden = cards.keys().filter(|id| !index.contains_key(*id)).copied().collect();
        Self {
            list,
            index,
            cards,
            hidden,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Which group holds the item as a version, as a number that stays the
    /// same for one finding of the groups.
    pub fn index(&self, id: Uuid) -> Option<usize> {
        self.index.get(&id).copied()
    }

    /// The group the item is a version of.
    pub fn of(&self, id: Uuid) -> Option<&Group> {
        self.index(id).and_then(|at| self.list.get(at))
    }

    /// How many versions the item's card stands for: 1 for an item alone.
    #[cfg(test)]
    pub fn count(&self, id: Uuid) -> usize {
        self.of(id).map_or(1, |g| g.members.len())
    }

    /// The card the item goes on with, whatever it is on it: a version, an
    /// extra's version, a HUD, an alpha, a variation's piece, a copy, a
    /// pair's other side. A HUD named after several pieces (a top and a
    /// bra) goes with the first of their cards; an extra that is also a
    /// card alone (a crown) goes with the hair's card.
    pub fn card_of(&self, id: Uuid) -> Option<&Group> {
        self.cards.get(&id).and_then(|at| self.list.get(*at))
    }

    /// The number of `card_of`'s card in `all`.
    pub fn card(&self, id: Uuid) -> Option<usize> {
        self.cards.get(&id).copied()
    }

    /// Every item that goes with a card, and the card (`card_of`).
    pub fn on_cards(&self) -> impl Iterator<Item = (Uuid, &Group)> {
        self.cards.iter().filter_map(|(id, at)| Some((*id, self.list.get(*at)?)))
    }

    /// Whether the item gets no card of its own in the wardrobe, because a
    /// card stands for it: an extra that is not also a card alone, a HUD,
    /// an alpha, a variation's piece, a copy, a pair's other side. A card's
    /// versions are not hidden: the wardrobe shows the card by one of them
    /// (`index`).
    pub fn hidden(&self, id: Uuid) -> bool {
        self.hidden.contains(&id)
    }

    /// Every card, in a stable order.
    pub fn all(&self) -> &[Group] {
        &self.list
    }
}

/// Every item the card of `group` stands for, in any role: its versions
/// and their other sides, its extras with theirs and their HUDs, its HUDs
/// and alphas, the user's variations, the copies. "Ungroup" takes them all
/// apart.
pub fn items_of(group: &Group) -> Vec<Uuid> {
    let mut out: Vec<Uuid> = group.members.clone();
    for (_, with) in &group.together {
        out.extend(with.iter().copied());
    }
    for e in &group.extras {
        out.extend(e.members.iter().copied());
        for (_, with) in &e.together {
            out.extend(with.iter().copied());
        }
        out.extend(e.huds.iter().copied());
        out.extend(e.drawn.iter().map(|drawn| drawn.item));
    }
    out.extend(group.huds.iter().copied());
    out.extend(group.alphas.iter().copied());
    for v in &group.variations {
        out.extend(v.items.iter().copied());
    }
    for (id, more) in &group.copies {
        out.push(*id);
        out.extend(more.iter().copied());
    }
    out
}

/// The product folders of a finding, each worked out once.
pub(super) struct Folders<'a> {
    inv: &'a Inventory,
    trash: Option<Uuid>,
    my_outfits: Option<Uuid>,
    /// The place the items of each folder are versions in.
    places: HashMap<Uuid, Option<Uuid>>,
    /// Whether a folder reads as one product.
    products: HashMap<Uuid, bool>,
    /// Whether a folder is one the user sorts products into ("#hair").
    shelves: HashMap<Uuid, bool>,
}

impl<'a> Folders<'a> {
    fn new(inv: &'a Inventory) -> Self {
        Self {
            inv,
            trash: appearance::system_folder(inv, FT_TRASH),
            my_outfits: appearance::system_folder(inv, FT_MY_OUTFITS),
            places: HashMap::new(),
            products: HashMap::new(),
            shelves: HashMap::new(),
        }
    }

    /// A folder small enough to be one product (`sets::product`), or a
    /// bigger one whose items say its name.
    fn product(&mut self, folder: Uuid) -> bool {
        let (inv, my_outfits) = (self.inv, self.my_outfits);
        *self
            .products
            .entry(folder)
            .or_insert_with(|| sets::product(inv, folder, my_outfits) || (sets::roomy(inv, folder, my_outfits) && named_like(inv, folder)))
    }

    /// A folder the user sorts products into ("#hair"), whatever its size.
    /// One whose items say its name is a product all the same: a store's
    /// name may begin with "#". So is one below a variations folder.
    fn shelf(&mut self, folder: Uuid) -> bool {
        let inv = self.inv;
        *self
            .shelves
            .entry(folder)
            .or_insert_with(|| product::sorting_folder(folder_name(inv, folder)) && !in_variations(inv, folder) && !named_like(inv, folder))
    }

    /// The place the items of `folder` are versions in: the product's
    /// folder for its own items and those of its body or size folders, else
    /// their own folder. `None` outside a product: a system folder, a folder
    /// the user sorted many products into (`shelf`), a saved look, the
    /// Trash, the Library.
    pub(super) fn place(&mut self, folder: Uuid) -> Option<Uuid> {
        if let Some(known) = self.places.get(&folder) {
            return *known;
        }
        let found = self.find(folder);
        self.places.insert(folder, found);
        found
    }

    fn find(&mut self, folder: Uuid) -> Option<Uuid> {
        let inv = self.inv;
        if !sets::normal(inv, folder, self.my_outfits)
            || self.trash.is_some_and(|trash| actions::under(inv, folder, trash))
            || self.shelf(folder)
        {
            return None;
        }
        // a body or size folder counts as the product's folder above it
        let mut at = folder;
        for _ in 0..MAX_DEPTH {
            let Some(parent) = inv.folders.get(&at).map(|f| f.info.parent) else {
                break;
            };
            // below "#variations" every name is the user's own
            let own = product::variations_folder(folder_name(inv, parent));
            if own || self.shelf(parent) || !self.product(parent) || !marker(folder_name(inv, at)) || set_apart(inv, at, parent) {
                break;
            }
            at = parent;
        }
        if at != folder {
            return Some(at);
        }
        let parent = inv.folders.get(&folder).map(|f| f.info.parent);
        let below = parent.is_some_and(|p| !self.shelf(p) && sets::subfolders(inv, p).len() >= 2 && self.product(p));
        (below || self.product(folder)).then_some(folder)
    }

    /// Whether loose items lie in `folder` as on a shelf: no product's
    /// folder, but the user's own things all the same.
    pub(super) fn lies_open(&mut self, folder: Uuid) -> bool {
        let inv = self.inv;
        self.place(folder).is_none()
            && inv.folders.get(&folder).is_some_and(|f| !f.library)
            && self.trash.is_none_or(|trash| !actions::under(inv, folder, trash))
            && self.my_outfits.is_none_or(|looks| !actions::under(inv, folder, looks))
    }
}

/// Whether a folder named after what its pieces come with or without ("no
/// bra") holds items named as those of the folder above it: the user's own
/// copies, which such a name tells apart.
fn set_apart(inv: &Inventory, folder: Uuid, above: Uuid) -> bool {
    let Some(mark) = marker_reading(folder_name(inv, folder)) else {
        return false;
    };
    if !mark.bodies.is_empty() || !mark.values.iter().all(|v| v.key == Key::Pair("with")) {
        return false;
    }
    let items = |folder: Uuid| {
        let list = inv.folders.get(&folder).map(|f| f.items.as_slice()).unwrap_or_default();
        list.iter()
            .filter_map(|id| inv.items.get(id))
            .filter(move |it| it.parent == folder && kind(it).is_some())
    };
    let known: HashSet<(&str, Uuid)> = items(above).map(|it| (it.name.trim(), it.creator)).collect();
    items(folder).any(|it| known.contains(&(it.name.trim(), it.creator)))
}

/// Whether a folder lies in one that keeps the user's own copies
/// ("#variations / #free").
pub(super) fn in_variations(inv: &Inventory, folder: Uuid) -> bool {
    let mut at = folder;
    for _ in 0..MAX_DEPTH {
        let Some(parent) = inv.folders.get(&at).map(|f| f.info.parent) else {
            return false;
        };
        if product::variations_folder(folder_name(inv, parent)) {
            return true;
        }
        at = parent;
    }
    false
}

/// Whether a folder's name is a product's by what lies in it: at least half
/// of its items share a telling word with it. With products in folders
/// below it, a single word may be a store's name instead.
fn named_like(inv: &Inventory, folder: Uuid) -> bool {
    let name = folder_name(inv, folder);
    let said = Said::of(name, &product::read(name));
    let told: HashSet<&str> = said.telling().collect();
    if told.is_empty() {
        return false;
    }
    let subfolders = sets::subfolders(inv, folder);
    let items = |folder: &Uuid| -> Vec<&str> {
        let list = inv.folders.get(folder).map(|f| f.items.as_slice()).unwrap_or_default();
        list.iter()
            .filter_map(|id| inv.items.get(id))
            .filter(|it| it.parent == *folder && kind(it).is_some())
            .map(|it| it.name.as_str())
            .collect()
    };
    let own = items(&folder);
    if own.is_empty() {
        let part = |f: &Uuid| {
            let name = folder_name(inv, *f);
            marker(name) || product::variations_folder(name) || product::hud_folder(name)
        };
        return !subfolders.is_empty() && subfolders.iter().all(part);
    }
    let pieces = said.terms.iter().filter(|t| t.word.piece.is_some()).count();
    if told.len() + pieces < 2 && subfolders.iter().any(|f| !items(f).is_empty()) {
        return false;
    }
    let sharing = own
        .iter()
        .filter(|name| pieces::units(name).iter().any(|w| told.contains(pieces::key(&w.to_lowercase()))))
        .count();
    sharing * 2 >= own.len()
}

pub(super) fn folder_name(inv: &Inventory, folder: Uuid) -> &str {
    inv.folders.get(&folder).map_or("", |f| f.info.name.as_str())
}

fn name_of(inv: &Inventory, id: Uuid) -> &str {
    inv.items.get(&id).map_or("", |it| it.name.as_str())
}

/// One item's name read: the reading, and its words as the cards compare
/// them.
#[derive(Clone)]
pub(super) struct Read {
    reading: Arc<Reading>,
    said: Arc<Said>,
}

/// The name of each item and of each product folder as the last finding
/// read it, with a hash of the name: names seldom change, and reading them
/// is most of a finding's work. Only the readings a card's title comes from
/// keep theirs (`Titles`).
pub(super) type Stems = HashMap<Uuid, (u64, Read)>;

fn name_hash(name: &str) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    name.hash(&mut hasher);
    hasher.finish()
}

fn reading_of(old: &mut Stems, next: &mut Stems, id: Uuid, name: &str) -> Read {
    let hash = name_hash(name);
    let read = match old.remove(&id) {
        Some((seen, kept)) if seen == hash => kept,
        _ => {
            let reading = product::read(name);
            Read {
                said: Arc::new(Said::of(name, &reading)),
                reading: Arc::new(reading),
            }
        }
    };
    next.insert(id, (hash, read.clone()));
    read
}

/// The readings the cards of one finding take their titles from.
struct Titles<'a> {
    stems: &'a mut Stems,
    /// Whose readings keep the title for the next finding.
    kept: HashSet<Uuid>,
}

impl Titles<'_> {
    /// The reading of an item's name with its title.
    fn of(&mut self, inv: &Inventory, id: Uuid) -> Arc<Reading> {
        self.kept.insert(id);
        let name = name_of(inv, id);
        let Some((_, read)) = self.stems.get_mut(&id) else {
            return Arc::new(product::read(name));
        };
        if read.reading.title.is_empty() {
            read.reading = Arc::new(product::read(name));
        }
        Arc::clone(&read.reading)
    }

    /// Drops the titles no card asked for.
    fn close(self) {
        for (id, (_, read)) in self.stems.iter_mut() {
            if !read.reading.title.is_empty() && !self.kept.contains(id) {
                Arc::make_mut(&mut read.reading).title = Vec::new();
            }
        }
    }
}

/// The reading of an item in a body or size folder of its product
/// ("Maitreya", "XS"), with the bodies and values of the folders down to it
/// when its own name lacks them.
fn with_marker(
    markers: &mut HashMap<Uuid, Option<Arc<Reading>>>,
    inv: &Inventory,
    folder: Uuid,
    place: Uuid,
    reading: Arc<Reading>,
) -> Arc<Reading> {
    let (mut at, mut reading) = (folder, reading);
    for _ in 0..MAX_DEPTH {
        if at == place {
            break;
        }
        let mark = markers
            .entry(at)
            .or_insert_with(|| marker_reading(folder_name(inv, at)).map(Arc::new));
        if let Some(mark) = mark.as_ref() {
            let lacks_body = reading.bodies.is_empty() && !mark.bodies.is_empty();
            let missing: Vec<&product::Value> = mark
                .values
                .iter()
                .filter(|v| !reading.values.iter().any(|own| own.key == v.key))
                .collect();
            if lacks_body || !missing.is_empty() {
                let mut own = (*reading).clone();
                if lacks_body {
                    own.bodies.extend(mark.bodies.iter().cloned());
                }
                own.values.extend(missing.into_iter().cloned());
                reading = Arc::new(own);
            }
        }
        let Some(parent) = inv.folders.get(&at).map(|f| f.info.parent) else {
            break;
        };
        at = parent;
    }
    reading
}

/// How many saved looks use each item: the links under My Outfits.
struct Looks<'a> {
    inv: &'a Inventory,
    root: Option<Uuid>,
    /// Whether each folder holding a link is under My Outfits.
    inside: HashMap<Uuid, bool>,
    used: HashMap<Uuid, u32>,
}

impl<'a> Looks<'a> {
    fn new(inv: &'a Inventory, root: Option<Uuid>) -> Self {
        Self {
            inv,
            root,
            inside: HashMap::new(),
            used: HashMap::new(),
        }
    }

    fn count(&mut self, link: &InvItem) {
        let Some(root) = self.root else {
            return;
        };
        let inv = self.inv;
        let inside = *self
            .inside
            .entry(link.parent)
            .or_insert_with(|| actions::under(inv, link.parent, root));
        if inside && !link.asset_id.is_nil() {
            *self.used.entry(link.asset_id).or_default() += 1;
        }
    }
}

fn use_of(used: &HashMap<Uuid, u32>, id: Uuid) -> u32 {
    used.get(&id).copied().unwrap_or(0)
}

/// A wearable item of a product folder.
#[derive(Clone)]
struct Entry {
    id: Uuid,
    kind: Kind,
    creator: Uuid,
    created: i64,
    reading: Arc<Reading>,
    said: Arc<Said>,
    /// Its own name says no more than a body or a size: its words are its
    /// folder's (`name_by_folder`).
    by_folder: bool,
}

impl Entry {
    fn new(it: &InvItem, kind: Kind, Read { reading, said }: Read) -> Self {
        Self {
            id: it.id,
            kind,
            creator: it.creator,
            created: it.created_at,
            reading,
            said,
            by_folder: false,
        }
    }

    /// The words that tell its product from others.
    fn telling(&self) -> impl Iterator<Item = &str> {
        self.said.telling()
    }

    fn hair(&self) -> bool {
        self.reading.hair || self.said.terms.iter().any(|t| t.word.hair())
    }

    /// Clothing or a body part, painted on: no object.
    fn layer(&self) -> bool {
        matches!(self.kind, Kind::Wearable(..))
    }
}

/// Every card of `inv`: the groups made by hand first (an item belongs to
/// the first that names it), then the product cards found from the names,
/// leaving out what the user kept apart and the boxes already unpacked; the
/// boxes still to unpack join no product (`twin_boxes`). `stems` holds the
/// last finding's readings and takes this one's.
pub(super) fn find(inv: &Inventory, data: &Data, stems: &mut Stems) -> Groups {
    let mut folders = Folders::new(inv);
    let mut taken: HashSet<Uuid> = HashSet::new();
    let mut hands: Vec<Vec<Uuid>> = Vec::new();
    for hand in &data.variant_groups {
        let mut members: Vec<Uuid> = Vec::new();
        for id in hand {
            if inv.items.get(id).and_then(kind).is_some() && taken.insert(*id) {
                members.push(*id);
            }
        }
        if members.len() < 2 {
            // what a group of one left taken goes back to the names
            for id in &members {
                taken.remove(id);
            }
            continue;
        }
        hands.push(members);
    }
    let mut next: Stems = HashMap::with_capacity(stems.len());
    let mut looks = Looks::new(inv, folders.my_outfits);
    let mut markers: HashMap<Uuid, Option<Arc<Reading>>> = HashMap::new();
    let mut pools: HashMap<Uuid, Vec<Entry>> = HashMap::new();
    let mut open: HashMap<Uuid, Vec<(&InvItem, Kind)>> = HashMap::new();
    let packed = unpack::index(inv);
    // by maker, name and the name of the folder
    let mut boxes: HashMap<(Uuid, String, String), Vec<&InvItem>> = HashMap::new();
    let mut copies = Copies::new(inv, data);
    let linked = drawn_alphas::linked(inv, data);
    let drawn = drawn_alphas::items(&linked);
    for it in inv.items.values() {
        if it.asset_type == AT_LINK {
            looks.count(it);
            continue;
        }
        let Some(item_kind) = kind(it) else {
            continue;
        };
        if taken.contains(&it.id) {
            reading_of(stems, &mut next, it.id, &it.name);
            continue;
        }
        if data.variant_split.contains(&it.id) || drawn.contains(&it.id) || appearance::is_bridge(inv, it.id) {
            continue;
        }
        if packed.is_box(data, it) {
            continue;
        }
        if packed.unopened(data, it) {
            if folders.place(it.parent).is_some() || folders.lies_open(it.parent) {
                let place = folder_name(inv, it.parent).trim().to_lowercase();
                boxes
                    .entry((it.creator, it.name.trim().to_lowercase(), place))
                    .or_default()
                    .push(it);
            }
            continue;
        }
        copies.add(it, item_kind);
        let Some(place) = folders.place(it.parent) else {
            open.entry(it.parent).or_default().push((it, item_kind));
            continue;
        };
        let read = reading_of(stems, &mut next, it.id, &it.name);
        let reading = with_marker(&mut markers, inv, it.parent, place, read.reading);
        let read = Read { reading, ..read };
        pools.entry(place).or_default().push(Entry::new(it, item_kind, read));
    }
    let copies = copies.piles(&mut folders, &looks.used);
    copies.thin(&mut folders, &mut open);
    // loose items are read only where a HUD or an alpha lies among them, or
    // two of them may be the halves of a pair or versions of one thing
    let mut shelves: HashMap<Uuid, Vec<Entry>> = HashMap::new();
    for (folder, list) in open {
        let part = |(it, k): &(&InvItem, Kind)| match k {
            Kind::Object { hud } => *hud || it.name.to_lowercase().contains("hud"),
            Kind::Wearable(asset_type, t) => *asset_type == AT_CLOTHING && *t == wt::ALPHA,
        };
        let hangs = list.iter().any(part) && !list.iter().all(part);
        let sided = |(it, _): &(&InvItem, Kind)| names_side(&it.name);
        let alike = rejoin::alike(&list);
        if !(hangs || !alike.is_empty() || list.iter().filter(|e| sided(e)).nth(1).is_some()) || !folders.lies_open(folder) {
            continue;
        }
        for (it, item_kind) in list {
            if !hangs && !names_side(&it.name) && !alike.contains(&it.id) {
                continue;
            }
            let read = reading_of(stems, &mut next, it.id, &it.name);
            shelves.entry(folder).or_default().push(Entry::new(it, item_kind, read));
        }
    }
    let mut old = std::mem::replace(stems, next);
    let used = looks.used;
    let mut found: Vec<Group> = Vec::new();
    for members in hands {
        found.push(hand_group(inv, &mut folders, stems, &used, members));
    }
    let units = units(inv, &mut folders, pools);
    let places: Vec<Read> = units
        .iter()
        .map(|unit| reading_of(&mut old, stems, unit.folder, folder_name(inv, unit.folder)))
        .collect();
    let kept = units.iter().map(|unit| unit.folder).collect();
    let mut titles = Titles { stems, kept };
    for (unit, place) in units.into_iter().zip(places) {
        cards(inv, &used, &mut titles, (unit, place), &mut found);
    }
    shelf_cards(inv, shelves, &used, &mut titles, &mut found);
    copies.fold(&mut folders, &used, &mut found);
    let store = |id: Uuid| titles.stems.get(&id).map_or_else(Vec::new, |(_, r)| r.reading.store_words());
    super::titles::clear(inv, &store, &|it| kind(it).is_some() && !packed.is_box(data, it), &mut found);
    titles.close();
    found.extend(boxes.into_values().filter_map(twin_boxes));
    drawn_alphas::join(inv, &linked, &mut found);
    found.sort_by_key(|g| g.members.first().copied());
    Groups::new(found)
}

/// The card of a box still to unpack that lies there more than once, in one
/// folder or in folders of one name: the newest one, the others its copies.
fn twin_boxes(mut list: Vec<&InvItem>) -> Option<Group> {
    list.sort_by_key(|it| (std::cmp::Reverse(it.created_at), it.id));
    let (first, rest) = list.split_first()?;
    (!rest.is_empty()).then(|| Group {
        members: vec![first.id],
        folder: Some(first.parent),
        copies: vec![(first.id, rest.iter().map(|it| it.id).collect())],
        fits: vec![Vec::new()],
        ..Group::default()
    })
}

/// A group made by hand: its members by name, told apart by rows when
/// their names allow (else one row of their names), in the product of its
/// first member. Nothing else joins it.
fn hand_group(inv: &Inventory, folders: &mut Folders, stems: &Stems, used: &HashMap<Uuid, u32>, members: Vec<Uuid>) -> Group {
    let list: Vec<Version> = members
        .into_iter()
        .filter_map(|id| {
            let it = inv.items.get(&id)?;
            let (_, read) = stems.get(&id)?;
            Some(Version::plain(Entry::new(it, kind(it)?, read.clone())))
        })
        .collect();
    let main = piece(inv, used, list, false);
    let folder = main
        .members
        .first()
        .and_then(|id| inv.items.get(id))
        .map(|it| folders.place(it.parent).unwrap_or(it.parent));
    let mut group = Group {
        members: main.members,
        folder,
        rows: main.rows,
        picks: main.picks,
        fits: main.fits,
        ..Group::default()
    };
    group.used = used_of(&group, used);
    group
}

/// One product folder as its cards are found: its own pieces with those of
/// the subfolders that join it, and the user's variations.
struct Unit {
    folder: Uuid,
    entries: Vec<Entry>,
    /// Each variation's folder, its name for the button, its pieces.
    variations: Vec<(Uuid, String, Vec<Entry>)>,
}

/// How a subfolder's pieces go with the product above it.
enum Link {
    /// One product: its HUDs, its alphas, a piece in a folder of its own,
    /// the product once more.
    Join,
    /// The items named as the product's own are the user's variation, by
    /// the name its button shows; the others are the product's.
    Variation(String),
}

/// What two items of one name and maker share: they are copies.
type Same<'a> = (&'a str, Uuid);

fn same(e: &Entry) -> Same<'_> {
    (&e.said.name, e.creator)
}

/// The product folders of `pools` (the pieces of each place), with what
/// joins each.
fn units(inv: &Inventory, folders: &mut Folders, mut pools: HashMap<Uuid, Vec<Entry>>) -> Vec<Unit> {
    let mut places: Vec<Uuid> = pools.keys().copied().collect();
    places.sort_unstable();
    // the inventory's items come in no order, the cards always the same
    for list in pools.values_mut() {
        list.sort_unstable_by_key(|e| e.id);
    }
    let mut up: HashMap<Uuid, (Uuid, Link)> = HashMap::new();
    for place in &places {
        if let Some(link) = link_up(inv, folders, &pools, *place) {
            up.insert(*place, link);
        }
    }
    parts(inv, folders, &pools, &places, &mut up);
    let twin = twins(inv, &pools, places.iter().copied().filter(|p| !up.contains_key(p)));
    // the names of each folder above a variation, before its pieces move
    let mut names: HashMap<Uuid, HashSet<(String, Uuid)>> = HashMap::new();
    if up.values().any(|(_, link)| matches!(link, Link::Variation(_))) || twin.values().any(|(_, label)| label.is_some()) {
        for above in up.values().map(|(above, _)| above).chain(twin.values().map(|(root, _)| root)) {
            names.entry(*above).or_insert_with(|| {
                let own = pools.get(above).into_iter().flatten();
                own.map(|e| (e.said.name.clone(), e.creator)).collect()
            });
        }
    }
    let mut out: BTreeMap<Uuid, Unit> = BTreeMap::new();
    for place in places {
        // up to the product's folder; the first variation on the way is the
        // one these pieces belong to
        let (mut at, mut variation) = (place, None);
        let mut aboves: Vec<Uuid> = Vec::new();
        for _ in 0..MAX_DEPTH {
            let Some((above, link)) = up.get(&at) else {
                break;
            };
            if let Link::Variation(label) = link
                && variation.is_none()
            {
                variation = Some((at, label.clone()));
            }
            if variation.is_some() {
                aboves.push(*above);
            }
            at = *above;
        }
        let root = match twin.get(&at) {
            Some((root, label)) => {
                if let (None, Some(label)) = (&variation, label) {
                    variation = Some((at, label.clone()));
                }
                aboves.push(*root);
                *root
            }
            None => at,
        };
        let Some(entries) = pools.remove(&place) else {
            continue;
        };
        let unit = out.entry(root).or_insert_with(|| Unit {
            folder: root,
            entries: Vec::new(),
            variations: Vec::new(),
        });
        let Some((folder, label)) = variation else {
            unit.entries.extend(entries);
            continue;
        };
        let known: Vec<&HashSet<(String, Uuid)>> = aboves.iter().filter_map(|above| names.get(above)).collect();
        let (copied, own): (Vec<Entry>, Vec<Entry>) = entries.into_iter().partition(|e| {
            let name = (e.said.name.clone(), e.creator);
            known.iter().any(|names| names.contains(&name))
        });
        unit.entries.extend(own);
        if copied.is_empty() {
            continue;
        }
        match unit.variations.iter_mut().find(|v| v.0 == folder) {
            Some(v) => v.2.extend(copied),
            None => unit.variations.push((folder, label, copied)),
        }
    }
    colour_folders(inv, &mut out);
    let mut out: Vec<Unit> = out.into_values().collect();
    for unit in &mut out {
        tell_apart(inv, unit);
    }
    out
}

/// Puts the HUDs and alphas of a folder that holds nothing else on the
/// products of its subfolders ("Kira Dress" with the alphas, "Kira Dress /
/// Black" and "Kira Dress / White" with the dresses), when each of them is
/// for a piece there by its words.
fn colour_folders(inv: &Inventory, units: &mut BTreeMap<Uuid, Unit>) {
    let aside =
        |unit: &Unit| !unit.entries.is_empty() && unit.variations.is_empty() && unit.entries.iter().all(|e| is_hud(e) || is_alpha(e));
    let mut above: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    above.extend(units.values().filter(|unit| aside(unit)).map(|unit| (unit.folder, Vec::new())));
    for place in units.keys() {
        let parent = inv.folders.get(place).map(|f| f.info.parent);
        if let Some(below) = parent.and_then(|parent| above.get_mut(&parent)) {
            below.push(*place);
        }
    }
    for (folder, below) in above {
        let Some(unit) = units.get(&folder) else {
            continue;
        };
        let mut given: Vec<(Uuid, Vec<Entry>)> = Vec::new();
        for place in &below {
            let Some(own) = units.get(place).filter(|own| !aside(own)) else {
                continue;
            };
            let names = own
                .entries
                .iter()
                .filter(|e| !is_hud(e) && !is_alpha(e))
                .map(|e| Loose::of(&e.said));
            let shelf = Shelf::new(names.collect());
            let taken = unit.entries.iter().filter(|e| shelf.any_takes(&e.said));
            given.push((*place, taken.cloned().collect()));
        }
        if !unit
            .entries
            .iter()
            .all(|e| given.iter().any(|(_, list)| list.iter().any(|own| own.id == e.id)))
        {
            continue;
        }
        units.remove(&folder);
        for (place, list) in given {
            if let Some(own) = units.get_mut(&place) {
                own.entries.extend(list);
            }
        }
    }
}

/// Joins the folders a product is sorted into below one that holds nothing
/// itself: "Kira Set / Top", "Kira Set / Skirt", "Kira Set / HUD". Their
/// names say no more than a piece or the product's own name, and most of
/// their pieces have that name and no other.
fn parts(inv: &Inventory, folders: &mut Folders, pools: &HashMap<Uuid, Vec<Entry>>, places: &[Uuid], up: &mut HashMap<Uuid, (Uuid, Link)>) {
    let mut below: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    for place in places.iter().filter(|p| !up.contains_key(p)) {
        if let Some(parent) = inv.folders.get(place).map(|f| f.info.parent)
            && !pools.contains_key(&parent)
        {
            below.entry(parent).or_default().push(*place);
        }
    }
    for (parent, mut list) in below {
        let name = title(inv, parent);
        let told: HashSet<&str> = name.iter().map(String::as_str).filter(|w| Word::read(w).telling()).collect();
        if list.len() < 2 || told.is_empty() || folders.place(parent) != Some(parent) {
            continue;
        }
        list.retain(|place| {
            let own = title(inv, *place);
            let part = |w: &String| name.contains(w) || Word::read(w).piece.is_some();
            let place = folder_name(inv, *place);
            product::hud_folder(place) || pieces_folder(place) || (!own.is_empty() && own.iter().all(part))
        });
        let (mut fits, mut all) = (0, 0);
        for e in list
            .iter()
            .filter_map(|p| pools.get(p))
            .flatten()
            .filter(|e| !is_hud(e) && !is_alpha(e))
        {
            let mut words = e.telling().peekable();
            all += 1;
            fits += usize::from(words.peek().is_some() && words.all(|w| told.contains(w)));
        }
        if list.len() < 2 || fits == 0 || fits * 2 < all {
            continue;
        }
        for place in list {
            up.insert(place, (parent, Link::Join));
        }
    }
}

/// Whether a folder's name says no more than that a product's pieces lie in
/// it ("Models", "Clothing", "Wearable Items").
fn pieces_folder(name: &str) -> bool {
    let lower = name.to_lowercase();
    let mut words = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).peekable();
    let plain = |w| {
        matches!(
            w,
            "model" | "models" | "mesh" | "meshes" | "clothes" | "clothing" | "item" | "items" | "wearable" | "wearables"
        )
    };
    words.peek().is_some() && words.all(plain)
}

/// Variations of different folders whose buttons would say the same name
/// take their whole way below the product instead.
fn tell_apart(inv: &Inventory, unit: &mut Unit) {
    let mut count: HashMap<String, usize> = HashMap::new();
    for (_, label, _) in &unit.variations {
        *count.entry(label.to_lowercase()).or_default() += 1;
    }
    for (folder, label, _) in &mut unit.variations {
        if count.get(&label.to_lowercase()).is_some_and(|n| *n > 1) {
            let way = way_down(inv, unit.folder, *folder);
            let named: Vec<&str> = way.iter().copied().filter(|n| !product::variations_folder(n)).collect();
            if !named.is_empty() {
                *label = named.join(" / ");
            }
        }
    }
}

/// The names of the folders from below `top` down to `folder`, itself
/// included.
fn way_down(inv: &Inventory, top: Uuid, folder: Uuid) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let mut at = folder;
    for _ in 0..MAX_DEPTH {
        if at == top {
            break;
        }
        let Some(f) = inv.folders.get(&at) else {
            break;
        };
        out.push(f.info.name.trim());
        at = f.info.parent;
    }
    out.reverse();
    out
}

/// A product the user has twice: a folder whose pieces are all in another
/// one too, by name and maker, when both folders have the same name or all
/// of its pieces say its name ("Pella Heels (Black)" beside "Pella Heels
/// (Black & White)"). Each such folder with the one that takes it in; of
/// two in the folder of their product, which holds nothing itself, the one
/// with less is the user's variation, by its name.
fn twins(inv: &Inventory, pools: &HashMap<Uuid, Vec<Entry>>, places: impl Iterator<Item = Uuid>) -> HashMap<Uuid, (Uuid, Option<String>)> {
    struct Place<'a> {
        id: Uuid,
        all: usize,
        pieces: HashSet<Same<'a>>,
    }
    let mut list: Vec<Place> = places
        .filter_map(|id| {
            let entries = pools.get(&id)?;
            let mut pieces: HashSet<Same> = entries.iter().filter(|e| !is_hud(e) && !is_alpha(e)).map(same).collect();
            if pieces.is_empty() {
                pieces = entries.iter().map(same).collect();
            }
            (!pieces.is_empty()).then_some(Place {
                id,
                all: entries.len(),
                pieces,
            })
        })
        .collect();
    // the fuller folder keeps its place
    list.sort_by(|a, b| b.pieces.len().cmp(&a.pieces.len()).then(b.all.cmp(&a.all)).then(a.id.cmp(&b.id)));
    let mut holding: HashMap<Same, Vec<usize>> = HashMap::new();
    for (at, place) in list.iter().enumerate() {
        for piece in &place.pieces {
            holding.entry(*piece).or_default().push(at);
        }
    }
    let parent = |id: Uuid| inv.folders.get(&id).map(|f| f.info.parent);
    let holds = |host: &Place, own: &Place| own.pieces.iter().all(|p| host.pieces.contains(p));
    let mut out: HashMap<Uuid, (Uuid, Option<String>)> = HashMap::new();
    for (at, place) in list.iter().enumerate() {
        // the rarest of its pieces leads to the few folders that may hold all
        let Some(few) = place.pieces.iter().filter_map(|p| holding.get(p)).min_by_key(|l| l.len()) else {
            continue;
        };
        // most folders hold nothing another one has
        if !few.iter().take_while(|other| **other < at).any(|other| holds(&list[*other], place)) {
            continue;
        }
        let own = title(inv, place.id);
        // "Top" in the folders of two outfits says nothing
        let told = own.iter().any(|w| Word::read(w).telling())
            || pools.get(&place.id).is_some_and(|l| l.iter().any(|e| e.telling().next().is_some()));
        let beside = parent(place.id).filter(|above| says(pools.get(&place.id), &title(inv, *above)));
        let host = few.iter().copied().take_while(|other| *other < at).find_map(|other| {
            let host = &list[other];
            if out.contains_key(&host.id) || !holds(host, place) {
                return None;
            }
            if (told && !own.is_empty() && own == title(inv, host.id)) || says(pools.get(&place.id), &own) {
                return Some((host.id, None));
            }
            // "Red" and "Blue" are two colours of it, no variations
            let near = beside.is_some() && parent(host.id) == beside && !own.iter().any(|w| Word::read(w).colour());
            near.then(|| (host.id, Some(folder_name(inv, place.id).trim().to_string())))
        });
        if let Some(host) = host {
            out.insert(place.id, host);
        }
    }
    out
}

/// The words of a folder's name that name a product, compared in the
/// singular: no pack, no store's tag.
fn title(inv: &Inventory, folder: Uuid) -> BTreeSet<String> {
    let name = folder_name(inv, folder);
    let said = Said::of(name, &product::read(name));
    said.terms.iter().filter(|t| !t.word.noise()).map(|t| t.word.key.clone()).collect()
}

/// Whether every piece of a folder says all the words of its name, one of
/// them telling.
fn says(entries: Option<&Vec<Entry>>, title: &BTreeSet<String>) -> bool {
    let Some(entries) = entries else {
        return false;
    };
    title.iter().any(|w| Word::read(w).telling())
        && entries
            .iter()
            .filter(|e| !is_hud(e) && !is_alpha(e))
            .all(|e| title.iter().all(|w| e.said.terms.iter().any(|t| t.word.key == *w)))
}

/// The product a subfolder's pieces go with, and how: the nearest folder
/// above it that has something to do with them, over others and over those
/// that hold nothing ("#variations / mine 2", "New Folder / brown").
fn link_up(inv: &Inventory, folders: &mut Folders, pools: &HashMap<Uuid, Vec<Entry>>, place: Uuid) -> Option<(Uuid, Link)> {
    let child = pools.get(&place)?;
    let mut at = inv.folders.get(&place)?.info.parent;
    let mut between: Vec<&str> = Vec::new();
    loop {
        let target = folders.place(at).filter(|t| *t != place);
        if let Some(target) = target
            && let Some(above) = pools.get(&target)
            && let Some(link) = link(inv, (place, child), (target, above), &between)
        {
            return Some((target, link));
        }
        if between.len() >= MAX_DEPTH || !sets::normal(inv, at, folders.my_outfits) || folders.shelf(at) {
            return None;
        }
        between.push(folder_name(inv, at));
        at = inv.folders.get(&at)?.info.parent;
    }
}

/// How the pieces of a folder go with those of one above it, with the names
/// of the folders `between` the two; `None` when they are another product's.
fn link(inv: &Inventory, (place, child): (Uuid, &[Entry]), (target, above): (Uuid, &[Entry]), between: &[&str]) -> Option<Link> {
    let name = folder_name(inv, place);
    let near = between.is_empty();
    // the product once more, in a folder of its name inside it
    let again = || {
        let own = title(inv, place);
        !own.is_empty() && own == title(inv, target)
    };
    if near && (product::hud_folder(name) || again()) {
        return Some(Link::Join);
    }
    let part = |e: &Entry| is_hud(e) || is_alpha(e);
    let set_aside = |n: &str| product::variations_folder(n) || pieces::new_folder(n);
    let aside = set_aside(name) || between.iter().any(|n| set_aside(n));
    let known: HashSet<Same> = above.iter().map(same).collect();
    let mut copied = child.iter().filter(|e| known.contains(&same(e))).peekable();
    let shares = copied.peek().is_some();
    // "Kira Dress - White" with the HUD of the black one lying above it
    let other = shares && copied.all(part) && !child.iter().all(part);
    if (shares && !other) || (aside && goes_with(child, above)) {
        return Some(Link::Variation(variation_label(inv, target, place)));
    }
    let joins = || same_words(child, above) || same_product(inv, place, target, child, above) || own_alphas(child, above);
    (other || (near && joins())).then_some(Link::Join)
}

/// Whether a subfolder holds nothing but alphas of the pieces above it.
fn own_alphas(child: &[Entry], above: &[Entry]) -> bool {
    let told: HashSet<&str> = above
        .iter()
        .filter(|e| !is_hud(e) && !is_alpha(e))
        .flat_map(Entry::telling)
        .collect();
    child.iter().all(|e| is_alpha(e) && e.telling().any(|w| told.contains(w)))
}

/// Whether a subfolder holds a version of a piece above it: the same words
/// but for the values, by the same maker.
fn same_words(child: &[Entry], above: &[Entry]) -> bool {
    let words = |e: &Entry| -> (Class, Uuid, String) {
        let own = e.said.terms.iter().filter(|t| t.own() && !t.joins() && !t.word.noise());
        (class(e.kind), e.creator, own.map(Term::key).collect::<Vec<_>>().join(" "))
    };
    let piece = |e: &&Entry| !is_hud(e) && !is_alpha(e) && e.telling().next().is_some();
    let known: HashSet<(Class, Uuid, String)> = above.iter().filter(piece).map(words).collect();
    child.iter().filter(piece).any(|e| known.contains(&words(e)))
}

/// What the button of the variation in `place` says: the folders below the
/// product down to it, without those that say nothing ("#variations", "New
/// Folder"); its own name when nothing is left.
fn variation_label(inv: &Inventory, target: Uuid, place: Uuid) -> String {
    let name = folder_name(inv, place).trim();
    let mut way = way_down(inv, target, place);
    way.pop();
    way.retain(|n| !product::variations_folder(n) && !pieces::new_folder(n));
    if !product::variations_folder(name) {
        way.push(name);
    }
    if way.is_empty() { name.to_string() } else { way.join(" / ") }
}

/// Whether what a set-aside folder holds is the product's: its maker's, and
/// a telling word of a product's piece in a piece of its own.
fn goes_with(child: &[Entry], above: &[Entry]) -> bool {
    let known: HashSet<&str> = above.iter().flat_map(Entry::telling).collect();
    creator_of(child) == creator_of(above) && child.iter().any(|e| e.telling().any(|w| known.contains(w)))
}

/// Whether a subfolder is a piece of the product above it: the same
/// creator and store, and a word of the product's name in its own
/// ("Juna Crown" in "Juna Hair"; "Brisk ~ Tavi Hair" in "Vantar Odell"
/// shares none).
fn same_product(inv: &Inventory, place: Uuid, target: Uuid, child: &[Entry], above: &[Entry]) -> bool {
    if creator_of(child) != creator_of(above) {
        return false;
    }
    let (own, theirs) = (folder_name(inv, place), folder_name(inv, target));
    if let (Some(a), Some(b)) = (product::read(own).store, product::read(theirs).store)
        && !a.eq_ignore_ascii_case(&b)
    {
        return false;
    }
    let mut known: HashSet<String> = product::name_words(theirs).into_iter().collect();
    for e in above {
        known.extend(e.reading.words().map(str::to_string));
    }
    product::name_words(own).iter().any(|w| known.contains(w))
}

/// The creator most of a folder's pieces have.
fn creator_of(list: &[Entry]) -> Uuid {
    let mut count: BTreeMap<Uuid, usize> = BTreeMap::new();
    for e in list {
        *count.entry(e.creator).or_default() += 1;
    }
    count
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(id, _)| id)
        .unwrap_or_default()
}

/// A HUD: an object saved on a HUD point, one whose name says HUD, or an
/// applier.
fn is_hud(e: &Entry) -> bool {
    let says = || e.said.terms.iter().any(|t| t.from == From::Store && t.key() == "hud");
    matches!(e.kind, Kind::Object { hud } if hud || e.reading.hud || says() || is_applier(e))
}

/// An object that puts a layer on a mesh head or body instead of being worn
/// itself ("Kira Tattoo Applier"), not a piece sold with one ("Kira Tights +
/// Appliers").
fn is_applier(e: &Entry) -> bool {
    let terms = &e.said.terms;
    terms.iter().enumerate().any(|(at, t)| {
        let before = at.checked_sub(1).and_then(|p| terms.get(p)).map(Term::key);
        matches!(t.key(), "applier" | "installer") && !matches!(t.gap, '+' | '&') && !matches!(before, Some("with" | "and" | "plus"))
    })
}

/// A HUD worn only by hand: an applier, one its name calls optional, a
/// store's own (its group, a new delivery, an update).
fn by_hand(e: &Entry) -> bool {
    let word = |t: &Term| matches!(t.key(), "optional" | "subscriber" | "redelivery" | "updater");
    is_applier(e) || e.said.terms.iter().any(word)
}

/// Moves the appliers whose names only say the head they are for ("Kira Eyes
/// - Catwa" beside "Kira Eyes - Omega Installer") from the pieces to the HUDs.
fn head_appliers(mains: &mut Vec<Entry>, huds: &mut Vec<Entry>) {
    let headed = |e: &Entry| e.reading.bodies.is_empty() && e.reading.values.iter().any(|v| v.key == Key::Pair("head"));
    let plain = |e: &Entry| -> String {
        let words = e.said.terms.iter().filter(|t| t.own() && !t.joins() && !t.word.noise());
        words.map(Term::key).collect::<Vec<_>>().join(" ")
    };
    let known: HashSet<String> = huds.iter().filter(|e| is_applier(e) && headed(e)).map(plain).collect();
    if known.is_empty() {
        return;
    }
    let applies = |e: &Entry| matches!(e.kind, Kind::Object { .. }) && headed(e) && known.contains(&plain(e));
    let (parts, rest) = std::mem::take(mains).into_iter().partition(applies);
    *mains = rest;
    huds.extend::<Vec<Entry>>(parts);
}

/// An alpha: an alpha wearable, or a piece whose name says Alpha.
fn is_alpha(e: &Entry) -> bool {
    matches!(e.kind, Kind::Wearable(AT_CLOTHING, t) if t == wt::ALPHA) || e.reading.alpha
}

/// What a product folder says about the pieces in it.
struct Scene {
    /// Its pieces are one product's; otherwise it is a small folder of
    /// several ones, where only pieces of one name are versions.
    whole: bool,
    title: Said,
    /// A hair with its parts.
    hair: bool,
    /// The folder's name says makeup.
    makeup: bool,
    /// The pieces the folder's name, its HUDs and its alphas name.
    named: Vec<&'static str>,
    /// Its pieces come alpha masked and blended: "mask" names no piece.
    blended: bool,
}

impl Scene {
    /// `whole`: whether the pieces read as one product before the folder's
    /// name was lent to them; `shelf`: whether the folder lies on a shelf for
    /// hair ("#hair").
    fn new(
        (title, maker): (Said, Option<&str>),
        whole: bool,
        mains: &[Entry],
        extras: &[Entry],
        others: &[&Entry],
        shelf: impl Fn() -> bool,
    ) -> Self {
        let whole = if mains.is_empty() && extras.is_empty() {
            one_product(&title, maker, others)
        } else {
            whole || one_product(&title, maker, &mains.iter().chain(extras).collect::<Vec<_>>())
        };
        let says = |test: fn(&Word) -> bool| title.terms.iter().any(|t| test(&t.word));
        let head = |e: &Entry| e.reading.values.iter().any(|v| v.key == Key::Label("head".into()));
        let bangs = extras
            .iter()
            .any(|e| e.reading.extra.as_ref().is_some_and(|x| product::extra_on(x.key)));
        // a hairbase is a layer: it says that this is a hair, and is no part
        // of what the hair's pieces have in common
        let base = |e: &Entry| e.layer() && e.said.terms.iter().any(|t| t.key() == "hairbase");
        let bare = |e: &Entry| e.said.terms.iter().all(|t| t.word.piece.is_none());
        let mut objects = mains.iter().filter(|e| !e.layer()).peekable();
        let hair = says(Word::hair)
            || mains.iter().chain(extras).any(no_bangs)
            || mains.iter().chain(extras).any(Entry::hair)
            || (mains.iter().any(head) && (bangs || mains.iter().any(|e| e.said.terms.iter().any(|t| t.key() == "bang"))))
            || (objects.peek().is_some() && objects.all(bare) && (bangs || mains.iter().any(base) || shelf()));
        let named = others
            .iter()
            .flat_map(|e| &e.said.terms)
            .chain(&title.terms)
            .filter_map(|t| t.word.piece)
            .collect();
        let blend = |t: &Term| matches!(t.key(), "blend" | "blended");
        let blended = mains.iter().any(|e| e.said.terms.iter().any(blend));
        Self {
            whole,
            hair,
            makeup: says(Word::makeup),
            named,
            blended,
            title,
        }
    }
}

/// The maker of the mesh head a folder holds ("Lelutka Vela Head"): its eyes
/// and its teeth say no more of it than that.
fn head_maker<'a>(place: &'a Reading, title: &Said) -> Option<&'a str> {
    let head = place.values.iter().find(|v| v.key == Key::Pair("head"))?;
    let named = title.terms.iter().any(|t| t.own() && t.key() == "head");
    head.text.split(' ').next().filter(|_| named)
}

/// Whether the pieces of a folder read as one product's, the versions of one
/// piece counted once: at least half of them share a telling word with its
/// name or with each other, those named by their piece or body alone counted
/// in. In a mesh head's folder those that name its `maker` do.
fn one_product(title: &Said, maker: Option<&str>, pieces: &[&Entry]) -> bool {
    let mut names: HashSet<Vec<&str>> = HashSet::new();
    let mut pieces: Vec<&Entry> = pieces.to_vec();
    pieces.retain(|e| {
        let own = e.said.terms.iter().filter(|t| t.own() && !t.joins() && !t.word.noise());
        names.insert(own.map(Term::key).collect())
    });
    if pieces.len() < 2 {
        return true;
    }
    let told: HashSet<&str> = title.telling().collect();
    // "Black Dress": no word tells by itself, all of them together do
    let own = title.terms.iter().filter(|t| t.own() && !t.joins() && !t.word.noise());
    let all: HashSet<&str> = own.map(Term::key).filter(|w| w.chars().nth(1).is_some()).collect();
    let mut count: HashMap<&str, usize> = HashMap::new();
    let (mut shared, mut plain) = (0, 0);
    for e in &pieces {
        // "Topset2" tells one as well
        let glued = e.said.terms.iter().filter(|t| t.from == From::Name && t.word.glued());
        let words: HashSet<&str> = e.telling().chain(glued.map(Term::key)).collect();
        let named = told.is_empty() && all.len() > 1 && all.iter().all(|w| e.said.terms.iter().any(|t| t.key() == *w));
        let head = |v: &product::Value| v.key == Key::Pair("head") && maker.is_some_and(|m| v.text.starts_with(m));
        shared += usize::from(named || words.iter().any(|w| told.contains(w)) || e.reading.values.iter().any(head));
        plain += usize::from(words.is_empty());
        for w in words {
            *count.entry(w).or_default() += 1;
        }
    }
    // a word one piece alone says tells nothing of the others
    let most = count.values().copied().filter(|n| *n > 1).max().unwrap_or(0);
    shared * 2 >= pieces.len() || (most + plain) * 2 >= pieces.len()
}

/// Items that can be versions of one piece: objects, or layers worn in the
/// same place (one makeup sold as a tattoo and as a universal layer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Class {
    Object,
    /// Tattoo and universal layers.
    Paint,
    /// Shirt, undershirt, jacket.
    Upper,
    /// Pants, underpants.
    Lower,
    Eyes,
    Other(i32, u8),
}

fn class(kind: Kind) -> Class {
    match kind {
        Kind::Object { .. } => Class::Object,
        Kind::Wearable(AT_CLOTHING, t) => match t {
            wt::TATTOO | wt::UNIVERSAL => Class::Paint,
            wt::SHIRT | wt::UNDERSHIRT | wt::JACKET => Class::Upper,
            wt::PANTS | wt::UNDERPANTS => Class::Lower,
            _ => Class::Other(AT_CLOTHING, t),
        },
        Kind::Wearable(AT_BODYPART, t) if t == wt::EYES => Class::Eyes,
        Kind::Wearable(asset_type, t) => Class::Other(asset_type, t),
    }
}

/// One half of a pair, as its name says it: "L", "Right", "Top Lashes".
#[derive(Clone, Debug, PartialEq, Eq)]
struct Half {
    /// The left one, the upper one: it stays the version, the other half
    /// goes on with it.
    first: bool,
    text: String,
    /// The word (`Said::terms`) or the value of the reading that says it.
    term: Option<usize>,
    value: Option<usize>,
}

/// What a word says of a pair: its left or upper half (`true`), or the
/// other one; left and right in the languages stores write them in too. It
/// counts only where the other half is there ("Links" is a word of its own
/// elsewhere).
fn half_word(key: &str, lash: bool) -> Option<bool> {
    match key {
        "l" | "left" | "links" | "link" | "gauche" | "izquierda" | "izquierdo" | "sinistra" | "sinistro" | "esquerda" | "esquerdo" => {
            Some(true)
        }
        "r" | "right" | "rechts" | "recht" | "droite" | "droit" | "derecha" | "derecho" | "destra" | "destro" | "direita" | "direito" => {
            Some(false)
        }
        "top" | "upper" if lash => Some(true),
        "bottom" | "lower" if lash => Some(false),
        // "左", "左耳"
        _ if key.chars().count() < 3 && !key.contains("左右") => match key.chars().next() {
            Some('左') => Some(true),
            Some('右') => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// The half of a pair an item may be, its last value or word that names one:
/// a size "L" only where the name has no other side ("Left - L").
fn half_of(e: &Entry) -> Option<Half> {
    let terms = &e.said.terms;
    let lash = terms.iter().any(|t| t.word.lash());
    let values = || e.reading.values.iter().enumerate().rev();
    let side = values()
        .find(|(_, v)| v.key == Key::Side)
        .or_else(|| values().find(|(_, v)| v.left));
    let value = side.map(|(v, value)| Half {
        first: half_word(&value.text.trim().to_lowercase(), true).unwrap_or(value.left),
        text: value.text.trim().to_string(),
        term: None,
        value: Some(v),
    });
    value.or_else(|| {
        terms.iter().enumerate().rev().find_map(|(at, t)| {
            let first = t.own().then(|| half_word(t.key(), lash)).flatten()?;
            Some(Half {
                first,
                text: t.text.clone(),
                term: Some(at),
                value: None,
            })
        })
    })
}

/// The halves among items whose other half is there too: an "L" without an
/// "R" is a size, "Left" alone a word like any other. A hair parted or
/// swept to one side is no half of a pair; `hair`: what names no piece among
/// the items is one.
fn halves(entries: &[Entry], hair: bool) -> Vec<Option<Half>> {
    let mut own: Vec<Option<Half>> = entries.iter().map(half_of).collect();
    if hair {
        for (e, half) in entries.iter().zip(&mut own) {
            let bare = || e.said.terms.iter().all(|t| t.word.piece.is_none());
            if e.reading.extra.is_none() && (e.hair() || bare()) {
                *half = None;
            }
        }
    }
    let key = |e: &Entry, half: &Half| -> (Class, Uuid, String) {
        let words = e
            .said
            .terms
            .iter()
            .enumerate()
            .filter(|(at, t)| Some(*at) != half.term && !matches!(t.from, From::Value(_)) && !t.joins());
        (class(e.kind), e.creator, words.map(|(_, t)| t.key()).collect::<Vec<_>>().join(" "))
    };
    let mut seen: HashMap<(Class, Uuid, String), (bool, bool)> = HashMap::new();
    for (e, half) in entries.iter().zip(&own) {
        if let Some(half) = half {
            let both = seen.entry(key(e, half)).or_default();
            if half.first { both.0 = true } else { both.1 = true }
        }
    }
    for (e, slot) in entries.iter().zip(&mut own) {
        if slot.as_ref().is_some_and(|half| seen.get(&key(e, half)) != Some(&(true, true))) {
            *slot = None;
        }
    }
    own
}

/// Versions found to be one piece.
struct Cluster {
    versions: Vec<Version>,
    creator: Uuid,
    class: Class,
    /// The words that name the piece, as compared; colours too.
    name: Vec<String>,
    /// Every word of every version.
    words: HashSet<String>,
    /// The pieces its name says ("dress"; a suit's "blazer" and "pants").
    pieces: Vec<&'static str>,
    hair: bool,
    /// A set, an outfit, a suit: the whole product as one item.
    whole: bool,
    /// An extra without a hair: its word belongs to the name.
    extra: bool,
}

/// How one item's name is split while the pieces are found, by the places
/// of its words (`Said::terms`).
#[derive(Clone, Debug, Default)]
struct Draft {
    /// The words that name its piece.
    base: Vec<usize>,
    /// The words behind: how this item differs from others of its piece.
    tail: Vec<usize>,
    /// It has a piece's word.
    piece: bool,
    makeup: bool,
    half: Option<Half>,
}

/// The words of `at` as names are compared.
fn joined_keys(e: &Entry, at: &[usize]) -> String {
    let mut out = String::new();
    for i in at {
        if let Some(t) = e.said.terms.get(*i) {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(t.key());
        }
    }
    out
}

/// The words of `at` as the maker wrote them, with the signs that join
/// them ("Lace & Bow").
fn written(e: &Entry, at: &[usize]) -> String {
    let mut out = String::new();
    let mut last: Option<usize> = None;
    for i in at {
        let Some(t) = e.said.terms.get(*i) else {
            continue;
        };
        if let Some(last) = last {
            let between = e.said.terms.get(last + 1..*i).unwrap_or_default();
            if !between.is_empty() && between.iter().all(Term::joins) {
                for t in between {
                    out.push(' ');
                    out.push_str(&t.text);
                }
                out.push(' ');
            } else if between.is_empty() && t.gap != ' ' {
                match t.gap {
                    '&' => out.push_str(" & "),
                    sign => out.push(sign),
                }
            } else {
                out.push(' ');
            }
        }
        out.push_str(&t.text);
        last = Some(*i);
    }
    out
}

/// The place in `sig` of the word that says what an item is: its last
/// piece ("Kira Top"). Behind a garment "Glitter" or "Blush" say how it
/// looks, "Top" beside lashes is the upper one, "Mask" beside "Blend" how a
/// lace is drawn (`blended`), and an "Arm Pose" is no arm.
fn piece_place(e: &Entry, sig: &[usize], blended: bool) -> Option<usize> {
    let word = |i: usize| sig.get(i).and_then(|at| e.said.terms.get(*at)).map(|t| &t.word);
    let lash = e.said.terms.iter().any(|t| t.word.lash());
    let other = |i: usize, w: &Word| {
        (lash && half_word(&w.key, true).is_some())
            || (blended && w.key == "mask")
            || (matches!(w.key.as_str(), "arm" | "hip" | "leg") && word(i + 1).is_some_and(|w| w.key == "pose"))
    };
    let piece = |i: &usize| word(*i).is_some_and(|w| w.piece.is_some() && !other(*i, w));
    // "Kira Jacket with Scarf", "Kira Jacket No Scarf": a jacket
    let with = (1..sig.len()).find(|i| word(*i).is_some_and(|w| matches!(w.key.as_str(), "with" | "without" | "no")));
    let end = with.filter(|with| (0..*with).any(|i| piece(&i))).unwrap_or(sig.len());
    let mut last = (0..end).rev().find(piece)?;
    while word(last).is_some_and(Word::tint) && (0..last).any(|i| piece(&i) && !word(i).is_some_and(Word::makeup)) {
        last = (0..last).rev().find(piece)?;
    }
    Some(last)
}

/// The pieces among a product folder's items. Items of one class and
/// creator are versions of one piece when their names are the same up to
/// the word that says what they are ("Kira Top - Lace", "Kira Top -
/// Sheer"); the words behind it make rows, a colour a card of its own,
/// except for makeup (`tails`). A name without a piece's word is compared
/// whole, but for a closing number and how the thing is made (`alone`).
/// `extra`: the extra's word is part of the name (extras without a hair to
/// go on).
fn cluster(entries: Vec<Entry>, scene: &Scene, extra: bool) -> Vec<Cluster> {
    if entries.is_empty() {
        return Vec::new();
    }
    let mut drafts = drafts(&entries, scene, extra);
    first_number(&entries, &mut drafts);
    last_shade(&entries, &mut drafts);
    alone(&entries, scene, &mut drafts);
    let mut groups: BTreeMap<(Class, Uuid, bool, String), Vec<usize>> = BTreeMap::new();
    for (at, (e, d)) in entries.iter().zip(&drafts).enumerate() {
        let base: Vec<usize> = if d.makeup {
            // "Red Lipstick" and "Rose Lipstick" are one lipstick
            let plain = |i: &usize| e.said.terms.get(*i).is_some_and(|t| !t.word.colour() && !t.word.tone());
            let own: Vec<usize> = d.base.iter().copied().filter(plain).collect();
            if own.is_empty() { d.base.clone() } else { own }
        } else {
            d.base.clone()
        };
        groups
            .entry((class(e.kind), e.creator, d.makeup, joined_keys(e, &base)))
            .or_default()
            .push(at);
    }
    // the names another one of the folder begins with
    let mut begun: HashSet<(Class, Uuid, String)> = HashSet::new();
    if scene.whole && !scene.hair && groups.len() > 1 {
        for (class, creator, _, base) in groups.keys() {
            let fronts = base.match_indices(' ').filter_map(|(at, _)| base.get(..at));
            begun.extend(fronts.map(|front| (*class, *creator, front.to_string())));
        }
    }
    // per card its items, each with the words of its colour and its style
    let mut found: BTreeMap<(Class, Uuid, bool, String, String), Vec<(usize, Tail)>> = BTreeMap::new();
    for ((class, creator, makeup, base), list) in groups {
        let split = !begun.is_empty() && begun.contains(&(class, creator, base.clone()));
        for (at, card, tail) in tails(&entries, &drafts, &list, makeup, split, scene.whole) {
            found
                .entry((class, creator, makeup, base.clone(), card))
                .or_default()
                .push((at, tail));
        }
    }
    let mut cells: Vec<Option<Entry>> = entries.into_iter().map(Some).collect();
    let mut out: Vec<Cluster> = Vec::new();
    for ((class, creator, ..), list) in found {
        let mut versions: Vec<Version> = Vec::with_capacity(list.len());
        let mut name: Option<Vec<String>> = None;
        let mut words: HashSet<String> = HashSet::new();
        for (at, tail) in list {
            let (Some(entry), Some(draft)) = (cells.get_mut(at).and_then(Option::take), drafts.get_mut(at)) else {
                continue;
            };
            let term = |i: usize| entry.said.terms.get(i);
            for t in entry.said.terms.iter().filter(|t| !t.joins()) {
                if !words.contains(t.key()) {
                    words.insert(t.key().to_string());
                }
            }
            let own = draft.base.iter().chain(&draft.tail);
            let mut own = own
                .filter(|i| !tail.colour.contains(i) && !tail.style.contains(i))
                .filter_map(|i| term(*i).map(Term::key));
            name = Some(match name {
                Some(known) => {
                    let own: Vec<&str> = own.collect();
                    known.into_iter().filter(|w| own.contains(&w.as_str())).collect()
                }
                None => own.by_ref().map(str::to_string).collect(),
            });
            versions.push(Version::new(entry, &tail, draft.half.take()));
        }
        if versions.is_empty() {
            continue;
        }
        let name = name.unwrap_or_default();
        let mut pieces: Vec<&'static str> = Vec::new();
        for piece in name.iter().filter_map(|w| Word::read(w).piece) {
            if !pieces.contains(&piece) {
                pieces.push(piece);
            }
        }
        let hair = versions.iter().any(|v| v.entry.hair())
            || (scene.hair && class == Class::Object && pieces.is_empty())
            || class == Class::Other(AT_BODYPART, wt::HAIR);
        let whole = versions.iter().all(|v| v.entry.said.whole);
        out.push(Cluster {
            versions,
            creator,
            class,
            name,
            words,
            pieces,
            hair,
            whole,
            extra,
        });
    }
    if !extra {
        rejoin::rejoin(&mut out);
    }
    skins(&mut out);
    out.retain(|c| c.versions.len() <= MAX_FOUND && !one_name(c));
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.class.cmp(&b.class)).then(a.creator.cmp(&b.creator)));
    out
}

/// One thing sold as a skin and as a tattoo layer, under one name but for a
/// number, is one card (`layers` names the two).
fn skins(clusters: &mut Vec<Cluster>) {
    let name = |c: &Cluster| -> Vec<String> { c.name.iter().filter(|w| !Word::read(w).number()).cloned().collect() };
    let mut at = 0;
    while at < clusters.len() {
        let c = &clusters[at];
        let own = name(c);
        let layer = |other: &Cluster| other.class == Class::Paint && other.creator == c.creator && !own.is_empty() && name(other) == own;
        let single = c.class == Class::Other(AT_BODYPART, wt::SKIN) && c.versions.len() == 1;
        let host = if single {
            clusters.iter().position(|other| other.versions.len() == 1 && layer(other))
        } else {
            None
        };
        let Some(host) = host else {
            at += 1;
            continue;
        };
        let skin = clusters.remove(at);
        // the place moved when the skin stood before it
        if let Some(host) = clusters.get_mut(host - usize::from(at < host)) {
            host.versions.extend(skin.versions);
            host.words.extend(skin.words);
        }
    }
}

/// More items of one name than a card shows: a collection, no versions.
fn one_name(c: &Cluster) -> bool {
    let first = c.versions.first().map(|v| &v.entry.said.name);
    c.versions.len() > MAX_VERSIONS && c.versions.iter().all(|v| Some(&v.entry.said.name) == first)
}

/// Each item's name split at its piece's word.
fn drafts(entries: &[Entry], scene: &Scene, extra: bool) -> Vec<Draft> {
    let halves = halves(entries, scene.hair);
    let told: HashSet<&str> = scene.title.telling().collect();
    let mut out: Vec<Draft> = Vec::with_capacity(entries.len());
    // the names one cut for boots is compared with
    let cut = entries
        .iter()
        .any(|e| !e.reading.bodies.is_empty() && e.said.terms.iter().any(|t| t.word.footwear()));
    let mut whole_names: HashSet<(Class, Uuid, String)> = HashSet::new();
    let mut sigs: Vec<Vec<usize>> = Vec::with_capacity(entries.len());
    for (e, half) in entries.iter().zip(&halves) {
        let skipped = half.as_ref().and_then(|h| h.term);
        let sig: Vec<usize> = e
            .said
            .terms
            .iter()
            .enumerate()
            .filter(|(at, t)| Some(*at) != skipped && !t.joins() && (t.own() || (extra && t.from == From::Extra)))
            .map(|(at, _)| at)
            .collect();
        if cut {
            whole_names.insert((class(e.kind), e.creator, joined_keys(e, &sig)));
        }
        sigs.push(sig);
    }
    for ((e, half), sig) in entries.iter().zip(halves).zip(sigs) {
        let word = |i: usize| sig.get(i).and_then(|at| e.said.terms.get(*at)).map(|t| &t.word);
        let own = class(e.kind);
        let mut place = piece_place(e, &sig, scene.blended);
        // "Velka Jeans Legacy Ankle Boots" beside "Velka Jeans Legacy": the
        // jeans cut for boots, unless the product has such boots
        if let Some(last) = place
            && !e.reading.bodies.is_empty()
            && word(last).is_some_and(Word::footwear)
            && let Some(before) = (0..last)
                .rev()
                .find(|i| word(*i).is_some_and(|w| w.piece.is_some() && !w.footwear()))
            && !(before + 1..=last)
                .filter_map(|i| word(i)?.piece)
                .any(|p| scene.named.iter().any(|n| pieces::alike(p, n)))
            && (before + 1..=last).any(|n| {
                sig.get(..n)
                    .is_some_and(|front| whole_names.contains(&(own, e.creator, joined_keys(e, front))))
            })
        {
            place = Some(before);
        }
        let piece = place.and_then(word);
        let makeup = own == Class::Eyes
            || piece.is_some_and(Word::makeup)
            || (own != Class::Object && (piece.is_none() && scene.makeup || (0..sig.len()).any(|i| word(i).is_some_and(Word::makeup))));
        let cut = place.map_or(0, |at| at + 1);
        let mut base: Vec<usize> = sig.get(..cut).unwrap_or_default().to_vec();
        let mut tail: Vec<usize> = sig.get(cut..).unwrap_or_default().to_vec();
        let tells = |at: &usize| {
            e.said
                .terms
                .get(*at)
                .is_some_and(|t| t.from != From::Store && (t.word.telling() || t.word.glued()))
        };
        // "Ribbon Belt" names a thing by two pieces
        let named = place.is_some_and(|last| (0..last).any(|i| word(i).is_some_and(|w| w.piece.is_some())));
        // the product's name behind the piece ("Hair - Juna"), unless the
        // folder is the one that names it
        let by_folder = scene.whole && !told.is_empty() && !e.telling().any(|w| told.contains(w));
        if cut > 0
            && !by_folder
            && !named
            && !base.iter().any(tells)
            && let Some(at) = tail.iter().position(tells)
        {
            base.push(tail.remove(at));
        }
        out.push(Draft {
            base,
            tail,
            piece: cut > 0,
            makeup,
            half,
        });
    }
    out
}

/// A number in front of names that are the same without it ("01 - Kira
/// Gloss", "02 - Kira Gloss") tells the versions apart, no pieces.
fn first_number(entries: &[Entry], drafts: &mut [Draft]) {
    let number = |e: &Entry, i: usize| e.said.terms.get(i).is_some_and(|t| t.word.number());
    let first = |(e, d): (&Entry, &Draft)| d.base.iter().chain(&d.tail).next().is_some_and(|i| number(e, *i));
    if entries.len() < 2 || !entries.iter().zip(drafts.iter()).any(first) {
        return;
    }
    let cut = |e: &Entry, d: &Draft| -> Option<Vec<usize>> {
        let words: Vec<usize> = d.base.iter().chain(&d.tail).copied().collect();
        let front = words.iter().take_while(|i| number(e, **i)).count();
        (front > 0 && front < words.len()).then(|| words.get(front..).unwrap_or_default().to_vec())
    };
    let mut names: HashMap<(Class, Uuid, String), HashSet<String>> = HashMap::new();
    for (e, d) in entries.iter().zip(drafts.iter()) {
        let words: Vec<usize> = d.base.iter().chain(&d.tail).copied().collect();
        let rest = cut(e, d).unwrap_or_else(|| words.clone());
        let key = (class(e.kind), e.creator, joined_keys(e, &rest));
        names.entry(key).or_default().insert(joined_keys(e, &words));
    }
    for (e, d) in entries.iter().zip(drafts) {
        let Some(rest) = cut(e, d) else {
            continue;
        };
        let known = names.get(&(class(e.kind), e.creator, joined_keys(e, &rest)));
        if known.is_none_or(|names| names.len() < 2) {
            continue;
        }
        let (front, base): (Vec<usize>, Vec<usize>) = std::mem::take(&mut d.base).into_iter().partition(|i| !rest.contains(i));
        d.base = base;
        d.tail.extend(front);
    }
}

/// A makeup whose name ends with its piece's word among more than two whose
/// names say another word in its place: that word is a shade ("Lid Tint
/// Blush" beside "Lid Tint Plum", "Lid Tint Sand").
fn last_shade(entries: &[Entry], drafts: &mut [Draft]) {
    if drafts.iter().filter(|d| d.makeup).count() < 4 {
        return;
    }
    let mut fronts: HashMap<(Class, Uuid, String), HashSet<String>> = HashMap::new();
    for (e, d) in entries.iter().zip(drafts.iter()).filter(|(_, d)| d.makeup) {
        let all: Vec<usize> = d.base.iter().chain(&d.tail).copied().collect();
        if let Some((_, front)) = all.split_last().filter(|(_, front)| !front.is_empty()) {
            let key = (class(e.kind), e.creator, joined_keys(e, front));
            fronts.entry(key).or_default().insert(joined_keys(e, &all));
        }
    }
    for (e, d) in entries.iter().zip(drafts).filter(|(_, d)| d.makeup && d.piece && d.tail.is_empty()) {
        let Some((_, front)) = d.base.split_last() else {
            continue;
        };
        if fronts
            .get(&(class(e.kind), e.creator, joined_keys(e, front)))
            .is_none_or(|names| names.len() < 4)
        {
            continue;
        }
        let cut = d.base.len() - 1;
        let named = d
            .base
            .get(..cut)
            .unwrap_or_default()
            .iter()
            .any(|i| e.said.terms.get(*i).is_some_and(|t| t.word.piece.is_some()));
        if named {
            d.tail = d.base.split_off(cut);
        } else {
            // the others have no piece's word: compared as they are
            d.piece = false;
            d.tail = std::mem::take(&mut d.base);
        }
    }
}

/// Names without a piece's word: the whole name is the piece's, but for a
/// closing number ("Orb 2"), a word for how it is made when the name
/// without it is there too or several differ by it ("Orb Animated"), and
/// what follows a hair's name ("Juna Loose" beside "Juna").
fn alone(entries: &[Entry], scene: &Scene, drafts: &mut [Draft]) {
    let mut names: HashMap<(Class, Uuid, bool, String), usize> = HashMap::new();
    let key = |e: &Entry, d: &Draft, words: &[usize]| (class(e.kind), e.creator, d.makeup, joined_keys(e, words));
    for (e, d) in entries.iter().zip(drafts.iter_mut()).filter(|(_, d)| !d.piece) {
        d.base = std::mem::take(&mut d.tail);
        let number = |at: &usize| e.said.terms.get(*at).is_some_and(|t| t.word.number());
        let mut keep = d.base.len();
        while keep > 0 && d.base.get(keep - 1).is_some_and(number) {
            keep -= 1;
        }
        if keep > 0 {
            d.tail = d.base.split_off(keep);
        }
        *names.entry(key(e, d, &d.base)).or_default() += 1;
    }
    if !scene.whole {
        return;
    }
    // makeup without a piece's word: one card for the names that begin alike
    let mut shades: BTreeMap<(Class, Uuid), Vec<usize>> = BTreeMap::new();
    for (at, (e, d)) in entries.iter().zip(drafts.iter()).enumerate() {
        if !d.piece && d.makeup {
            shades.entry((class(e.kind), e.creator)).or_default().push(at);
        }
    }
    for list in shades.into_values().filter(|l| l.len() > 1) {
        let words = |at: usize| -> Vec<&str> {
            let (Some(e), Some(d)) = (entries.get(at), drafts.get(at)) else {
                return Vec::new();
            };
            d.base.iter().filter_map(|i| e.said.terms.get(*i)).map(Term::key).collect()
        };
        let first = list.first().map(|at| words(*at)).unwrap_or_default();
        let shared = list.iter().fold(first.len(), |n, at| {
            words(*at).iter().zip(&first).take(n).take_while(|(a, b)| a == b).count()
        });
        let coloured = list.iter().any(|at| {
            words(*at)
                .iter()
                .skip(shared)
                .any(|w| Word::read(w).colour() || Word::read(w).shade())
        });
        if shared == 0 || !coloured {
            continue;
        }
        for at in list {
            if let Some(d) = drafts.get_mut(at) {
                let mut tail = d.base.split_off(shared);
                tail.append(&mut d.tail);
                d.tail = tail;
            }
        }
    }
    // the names whose items all come in sizes
    let sized = |e: &Entry| e.reading.values.iter().any(|v| matches!(v.key, Key::Label(_)));
    let mut all_sized: HashSet<(Class, Uuid, bool, String)> = names.keys().cloned().collect();
    for (e, d) in entries.iter().zip(drafts.iter()).filter(|(e, d)| !d.piece && !sized(e)) {
        all_sized.remove(&key(e, d, &d.base));
    }
    // how the thing is made: taken off when that leaves names that meet
    let mut stripped: HashMap<(Class, Uuid, bool, String), HashSet<String>> = HashMap::new();
    let titled: HashSet<&str> = scene.title.terms.iter().map(Term::key).collect();
    let strips = |e: &Entry, d: &Draft| -> Option<(Vec<usize>, Vec<usize>)> {
        let term = |n: usize| d.base.get(n).and_then(|i| e.said.terms.get(*i));
        let says = |n: usize| term(n).is_some_and(|t| t.word.manner() || t.word.tone());
        let end = (0..d.base.len()).rev().find(|n| says(*n))? + 1;
        // "Slightly Open", "Dark Glowing" together
        let from = (0..end).rev().take_while(|n| says(*n)).last()?;
        let coloured = |n: usize| term(n).is_some_and(|t| t.word.colour() && !titled.contains(t.key()));
        // "dark bronze" is a colour, "soft" before the skin's own is none
        if from.checked_sub(1).is_some_and(coloured) || coloured(end) {
            return None;
        }
        // a tone only beside a name of two words or more
        let tone = (from..end).all(|n| term(n).is_some_and(|t| t.word.tone()));
        let mut rest = d.base.clone();
        let taken: Vec<usize> = rest.drain(from..end).collect();
        (rest.len() > usize::from(tone)).then_some((rest, taken))
    };
    for (e, d) in entries.iter().zip(drafts.iter()).filter(|(_, d)| !d.piece && !d.makeup) {
        if let Some((rest, _)) = strips(e, d) {
            stripped.entry(key(e, d, &rest)).or_default().insert(joined_keys(e, &d.base));
        }
    }
    let changes: Vec<(usize, Vec<usize>, Vec<usize>)> = entries
        .iter()
        .zip(drafts.iter())
        .enumerate()
        .filter(|(_, (_, d))| !d.piece && !d.makeup)
        .filter_map(|(at, (e, d))| {
            if scene.hair && class(e.kind) == Class::Object {
                // the shortest name this one begins with; a loose bun beside
                // the sizes of a hair is no style of it
                let loose = e.reading.values.iter().any(|v| v.key == Key::Pair("rig")) && !sized(e);
                let short = (1..d.base.len()).find(|n| {
                    d.base.get(..*n).is_some_and(|front| {
                        let known = key(e, d, front);
                        names.contains_key(&known) && !(loose && all_sized.contains(&known))
                    })
                });
                if let Some(n) = short {
                    return Some((at, d.base.get(..n)?.to_vec(), d.base.get(n..)?.to_vec()));
                }
            }
            let (rest, taken) = strips(e, d)?;
            let meets = names.contains_key(&key(e, d, &rest)) || stripped.get(&key(e, d, &rest)).is_some_and(|s| s.len() > 1);
            meets.then_some((at, rest, taken))
        })
        .collect();
    for (at, base, mut taken) in changes {
        if let Some(d) = drafts.get_mut(at) {
            taken.append(&mut d.tail);
            d.base = base;
            d.tail = taken;
        }
    }
}

/// The words of one item that its row values show.
#[derive(Clone, Debug, Default)]
struct Tail {
    /// A makeup's colour.
    colour: Vec<usize>,
    style: Vec<usize>,
}

/// How the items `list` of one piece differ, by the words behind the
/// piece's. Words all have belong to the name. A colour is a card of its
/// own (the text beside each item tells the cards apart), a makeup's makes
/// a row; every other word is the item's style, a row too. `apart`: another
/// piece's name begins with this one ("Kira Earrings" beside "Kira Earrings
/// Star Drops"), so words behind it name pieces too, unless they say how one
/// is made. `whole`: the folder is one product; elsewhere only equal names
/// are one piece.
fn tails(entries: &[Entry], drafts: &[Draft], list: &[usize], makeup: bool, apart: bool, whole: bool) -> Vec<(usize, String, Tail)> {
    let word = |at: usize, i: usize| entries.get(at).and_then(|e| e.said.terms.get(i)).map(|t| &t.word);
    let keys = |at: usize, words: &[usize]| entries.get(at).map(|e| joined_keys(e, words)).unwrap_or_default();
    // the words behind the name, for makeup with the colours in it
    let differing: Vec<Vec<usize>> = list
        .iter()
        .map(|at| {
            let Some(d) = drafts.get(*at) else {
                return Vec::new();
            };
            let mut own: Vec<usize> = Vec::new();
            if makeup {
                let plain = d.base.iter().any(|i| word(*at, *i).is_some_and(|w| !w.colour() && !w.tone()));
                own.extend(
                    d.base
                        .iter()
                        .filter(|i| plain && word(*at, **i).is_some_and(|w| w.colour() || w.tone())),
                );
            }
            own.extend(&d.tail);
            own
        })
        .collect();
    let whole = whole || makeup;
    if let ([at], true) = (list, whole) {
        // nothing to compare it with: every word is its name's
        return vec![(*at, String::new(), Tail::default())];
    }
    if !whole {
        return list
            .iter()
            .zip(&differing)
            .map(|(at, own)| (*at, keys(*at, own), Tail::default()))
            .collect();
    }
    let common = shared_words(entries, list, &differing, |w| !makeup || !w.colour());
    let rest: Vec<Vec<usize>> = list
        .iter()
        .zip(differing)
        .map(|(at, own)| {
            let kept = |i: &usize| {
                word(*at, *i).is_some_and(|w| !common.contains(&w.key)) || follows_a_difference(entries, *at, *i, &own, &common)
            };
            own.iter().copied().filter(kept).collect()
        })
        .collect();
    let clothes = |at: &usize| {
        let base = drafts.get(*at).filter(|d| d.piece).map(|d| &d.base);
        base.into_iter()
            .flatten()
            .any(|i| word(*at, *i).is_some_and(|w| w.footwear() || w.piece.is_some_and(pieces::clothes)))
    };
    let also = more_colours(entries, list, &rest, makeup, || list.iter().all(clothes));
    let colour_at = |at: usize, own: &[usize]| -> Vec<usize> {
        let plain = |i: &usize| word(at, *i).is_some_and(|w| w.colour() || also.contains(&w.key));
        let beside = |n: usize| {
            let near = |n: Option<usize>| n.and_then(|n| own.get(n)).is_some_and(plain);
            near(n.checked_sub(1)) || near(Some(n + 1))
        };
        own.iter()
            .enumerate()
            .filter(|(n, i)| {
                // "Dark Rose", "D.Rose"
                let joined = |i: usize| {
                    entries
                        .get(at)
                        .and_then(|e| e.said.terms.get(i))
                        .is_some_and(|t| matches!(t.gap, '.' | '-'))
                };
                let letter = |w: &Word| w.key.chars().nth(1).is_none() && own.get(n + 1) == Some(&(**i + 1)) && joined(**i + 1);
                let pack = |i: usize| entries.get(at).and_then(|e| e.said.terms.get(i)).is_some_and(|t| t.pack);
                plain(i) || pack(**i) || (word(at, **i).is_some_and(|w| w.tone() || w.number() || letter(w)) && beside(*n))
            })
            .map(|(_, i)| *i)
            .collect()
    };
    let colours: Vec<Vec<usize>> = list.iter().zip(&rest).map(|(at, own)| colour_at(*at, own)).collect();
    if makeup {
        let plain =
            |(own, colour): (&Vec<usize>, &Vec<usize>)| -> Vec<usize> { own.iter().copied().filter(|i| !colour.contains(i)).collect() };
        let others: Vec<Vec<usize>> = rest.iter().zip(&colours).map(plain).collect();
        // two rows when several styles come in several colours each
        let mut per_style: BTreeMap<String, HashSet<String>> = BTreeMap::new();
        for ((at, other), colour) in list.iter().zip(&others).zip(&colours) {
            per_style.entry(keys(*at, other)).or_default().insert(keys(*at, colour));
        }
        let none = colours.iter().all(Vec::is_empty);
        // "01", "02": a makeup's numbers are its shades
        let numbers = |(at, own): (&usize, &Vec<usize>)| own.iter().all(|i| word(*at, *i).is_some_and(Word::number));
        let none = none && !list.iter().zip(&rest).all(numbers);
        let two = per_style.len() > 1 && per_style.iter().all(|(style, own)| style.is_empty() || own.len() > 1);
        return list
            .iter()
            .zip(rest)
            .zip(colours.iter().zip(others))
            .map(|((at, own), (colour, other))| {
                let tail = if none {
                    Tail {
                        colour: Vec::new(),
                        style: own,
                    }
                } else if two {
                    Tail {
                        colour: colour.clone(),
                        style: other,
                    }
                } else {
                    Tail {
                        colour: own,
                        style: Vec::new(),
                    }
                };
                (*at, String::new(), tail)
            })
            .collect();
    }
    let made = |at: usize, own: &[usize]| own.iter().any(|i| word(at, *i).is_some_and(Word::manner));
    // "Kira Cape" for every body beside "Kira Cape Clasp - Legacy": two things
    let fitted = |at: &usize| entries.get(*at).is_some_and(|e| !e.reading.bodies.is_empty());
    let (plain, more): (Vec<_>, Vec<_>) = list.iter().zip(&rest).partition(|(_, own)| own.is_empty());
    let other = !plain.is_empty() && !more.is_empty() && !plain.iter().any(|(at, _)| fitted(at)) && more.iter().all(|(at, _)| fitted(at));
    let apart = (apart || other) && !list.iter().zip(&rest).any(|(at, own)| made(*at, own));
    // "Kira Jacket Lantern" beside "Kira Jacket - Legacy": a thing of its
    // own, where "Kira Jacket - Zorbax" may be for a body not known here
    let near = |at: &usize| entries.get(*at).is_some_and(|e| e.reading.body_near);
    let bodies = list.iter().any(fitted) && !list.iter().any(near);
    let beside = |at: &usize, own: &[usize]| {
        let term = |i: &usize| entries.get(*at).and_then(|e| e.said.terms.get(*i));
        bodies
            && !fitted(at)
            && own.first().and_then(term).is_some_and(|t| !t.hard)
            && !own.iter().filter_map(term).any(|t| t.word.for_anyone())
    };
    let mut cards: BTreeMap<String, Vec<(usize, Vec<usize>)>> = BTreeMap::new();
    for ((at, own), colour) in list.iter().zip(rest).zip(colours) {
        let apart = apart || beside(at, &own);
        let card = if apart { &own } else { &colour };
        let card = keys(*at, card);
        let style: Vec<usize> = own.into_iter().filter(|i| !apart && !colour.contains(i)).collect();
        cards.entry(card).or_default().push((*at, style));
    }
    let mut out: Vec<(usize, String, Tail)> = Vec::with_capacity(list.len());
    for (card, own) in cards {
        let (items, styles): (Vec<usize>, Vec<Vec<usize>>) = own.into_iter().unzip();
        let common = shared_words(entries, &items, &styles, |_| true);
        for (at, style) in items.into_iter().zip(styles) {
            let own = style.clone();
            let kept =
                |i: &usize| word(at, *i).is_some_and(|w| !common.contains(&w.key)) || follows_a_difference(entries, at, *i, &own, &common);
            let style = style.into_iter().filter(kept).collect();
            out.push((at, card.clone(), Tail { colour: Vec::new(), style }));
        }
    }
    out
}

/// The words every item of `list` has among its `own` ones.
fn shared_words(entries: &[Entry], list: &[usize], own: &[Vec<usize>], fits: impl Fn(&Word) -> bool) -> HashSet<String> {
    let words = |at: usize, own: &[usize]| -> HashSet<String> {
        own.iter()
            .filter_map(|i| entries.get(at)?.said.terms.get(*i))
            .filter(|t| fits(&t.word))
            .map(|t| t.key().to_string())
            .collect()
    };
    let mut all = list.iter().zip(own).map(|(at, own)| words(*at, own));
    let Some(first) = all.next() else {
        return HashSet::new();
    };
    all.fold(first, |known, next| known.intersection(&next).cloned().collect())
}

/// Whether a word all versions have directly follows one that differs, as
/// "waist" does in "loose waist" and "tight waist": it belongs to it.
fn follows_a_difference(entries: &[Entry], at: usize, i: usize, own: &[usize], common: &HashSet<String>) -> bool {
    let Some(terms) = entries.get(at).map(|e| &e.said.terms) else {
        return false;
    };
    let Some(before) = i.checked_sub(1) else {
        return false;
    };
    terms.get(i).is_some_and(|t| !t.hard && !t.word.number())
        && own.contains(&before)
        && terms
            .get(before)
            .is_some_and(|t| !common.contains(t.key()) && !t.word.colour() && !t.word.number())
}

/// Words that are colours only because of the words beside them: a name of
/// one word among others that are plain colours ("Black", "White", "Onyxia"),
/// a shade ("Clear") or a colour with another meaning ("Heather") where every
/// version names one, and the names of three designs of a garment or more
/// that no list knows. `clothes`: whether the piece is a garment or a shoe.
fn more_colours(entries: &[Entry], list: &[usize], rest: &[Vec<usize>], makeup: bool, clothes: impl Fn() -> bool) -> HashSet<String> {
    let term = |at: usize, i: usize| entries.get(at).and_then(|e| e.said.terms.get(i));
    let mut also: HashSet<String> = HashSet::new();
    let named: Vec<(usize, &Vec<usize>)> = list.iter().copied().zip(rest).filter(|(_, own)| !own.is_empty()).collect();
    let pure = |(at, own): &(usize, &Vec<usize>)| {
        own.iter().any(|i| term(*at, *i).is_some_and(|t| t.word.colour()))
            && own.iter().all(|i| term(*at, *i).is_some_and(|t| t.word.colour() || t.word.tone()))
    };
    let plain: HashSet<String> = named
        .iter()
        .filter(|n| pure(n))
        .map(|(at, own)| entries.get(*at).map(|e| joined_keys(e, own)).unwrap_or_default())
        .collect();
    let all: HashSet<String> = named
        .iter()
        .map(|(at, own)| entries.get(*at).map(|e| joined_keys(e, own)).unwrap_or_default())
        .collect();
    let single = |(at, own): &(usize, &Vec<usize>)| match own.as_slice() {
        [i] => term(*at, *i).is_some_and(|t| !t.word.manner() && !t.word.number()),
        _ => false,
    };
    if plain.len() > 1 && plain.len() * 2 >= all.len() && named.iter().all(|n| pure(n) || single(n)) {
        for (at, own) in &named {
            also.extend(own.iter().filter_map(|i| term(*at, *i)).map(|t| t.key().to_string()));
        }
    }
    let firsts: Vec<&Term> = named.iter().filter_map(|(at, own)| term(*at, *own.first()?)).collect();
    let distinct: HashSet<&str> = firsts.iter().map(|t| t.key()).collect();
    let all_named = makeup || named.len() == list.len();
    if all_named
        && distinct.len() > 1
        && firsts.iter().all(|t| t.word.colour() || t.word.shade())
        && (makeup || firsts.iter().any(|t| t.word.colour()) || firsts.iter().all(|t| t.hard))
    {
        also.extend(firsts.iter().filter(|t| t.word.shade()).map(|t| t.key().to_string()));
    }
    let designs = || {
        let known = |t: &Term| t.word.cut() || t.word.tone() || t.word.noise() || t.word.number() || t.word.piece.is_some();
        all.len() > 2 && firsts.iter().all(|t| !known(t) && t.word.telling()) && clothes()
    };
    let hued = || firsts.iter().all(|t| t.word.hue()) && firsts.iter().any(|t| !t.word.shade());
    if !makeup && all_named && distinct.len() > 1 && named.iter().all(single) && (hued() || designs()) {
        also.extend(firsts.iter().map(|t| t.key().to_string()));
    }
    also
}

/// Which row a cell goes in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    /// The bodies it is cut for ("Legacy Perky", "Maitreya / V-Tech").
    Body,
    Value(Key),
    /// The words behind the piece's that no colour is ("Lace", "Sheer").
    Style,
    /// The layer one makeup is sold as (Tattoo, Universal).
    Layer,
    /// The user's copy of an extra, by its folder's name.
    Copy,
    /// The words of the whole names that differ, where nothing above tells
    /// two versions apart.
    Other,
    /// Words that only say the version, by their family (`versions`).
    Word(&'static str),
}

/// One version's value in one row.
#[derive(Clone, Debug)]
struct Cell {
    slot: Slot,
    /// What tells values apart (`value_key`).
    key: String,
    /// As the button shows it.
    text: String,
    /// The row's name, for a labelled value.
    label: String,
    /// Where the value stands in the name: the rows follow that order.
    pos: usize,
}

impl Cell {
    fn plain(slot: Slot, text: String, pos: usize) -> Self {
        Self {
            slot,
            key: text.to_lowercase(),
            text,
            label: String::new(),
            pos,
        }
    }

    /// A second value of the same row.
    fn add(&mut self, key: &str, text: &str) {
        if self.key != key {
            self.key = format!("{} {key}", self.key);
            self.text = format!("{} {text}", self.text);
        }
    }
}

/// One version of a piece as `piece` reads it: the item, the words of its
/// name that make rows (`tails`), the half of a pair it is, and the name of
/// the user's variation it comes from ("Neuer Ordner"; empty for the
/// product's own).
#[derive(Clone)]
struct Version {
    entry: Entry,
    /// Its colour (makeup) and style.
    cells: Vec<Cell>,
    /// The words its cells show, in lower case: not part of the title.
    shown: Vec<String>,
    /// The places of those words in its name (`Said::terms`).
    own: Vec<usize>,
    /// The values of its reading that make no cell: a cell of `cells` says
    /// them (`rejoin`).
    over: Vec<usize>,
    half: Option<Half>,
    /// The "Legacy" of its name is a material, not a body (`materials`).
    material: bool,
    copy: String,
}

impl Version {
    fn plain(entry: Entry) -> Self {
        Self {
            entry,
            cells: Vec::new(),
            shown: Vec::new(),
            own: Vec::new(),
            over: Vec::new(),
            half: None,
            material: false,
            copy: String::new(),
        }
    }

    fn new(entry: Entry, tail: &Tail, half: Option<Half>) -> Self {
        let mut cells: Vec<Cell> = Vec::new();
        let mut shown: Vec<String> = Vec::new();
        for (slot, words) in [(Slot::Value(Key::Colour), &tail.colour), (Slot::Style, &tail.style)] {
            let Some(first) = words.first() else {
                continue;
            };
            cells.push(Cell {
                slot,
                key: joined_keys(&entry, words),
                text: written(&entry, words),
                label: String::new(),
                pos: LATER + first,
            });
            shown.extend(words.iter().filter_map(|i| entry.said.terms.get(*i)).map(|t| t.text.to_lowercase()));
        }
        if let Some(half) = half.as_ref().filter(|half| half.term.is_some()) {
            shown.push(half.text.to_lowercase());
        }
        let mut out = Self::plain(entry);
        out.cells = cells;
        out.shown = shown;
        out.own = tail.colour.iter().chain(&tail.style).copied().collect();
        out.half = half;
        out
    }

    fn bodies(&self) -> &[product::BodyName] {
        if self.material { &[] } else { &self.entry.reading.bodies }
    }
}

/// Where the rows of a name's own words begin, behind those of its values.
const LATER: usize = 1000;

/// What `piece` makes of the versions of one piece.
struct Piece {
    members: Vec<Uuid>,
    rows: Vec<Row>,
    picks: Vec<Vec<u16>>,
    fits: Vec<Vec<Fit>>,
    together: Vec<(Uuid, Vec<Uuid>)>,
    copies: Vec<(Uuid, Vec<Uuid>)>,
}

/// The versions of one piece (a card's main piece, an extra), by name:
/// copies of one item kept once and a right side worn with its left one
/// (`found`, not for a group made by hand), and the rows that tell the rest
/// apart: the body, then the values in the order the names give them;
/// versions still alike get a row of the words their whole names differ by.
fn piece(inv: &Inventory, used: &HashMap<Uuid, u32>, list: Vec<Version>, found: bool) -> Piece {
    let (mut kept, copies) = if found { dedupe(used, list) } else { (list, Vec::new()) };
    if let [v] = &kept[..] {
        let brands: BTreeSet<Brand> = v.bodies().iter().filter_map(|b| b.brand).collect();
        return Piece {
            members: vec![v.entry.id],
            rows: Vec::new(),
            picks: Vec::new(),
            fits: vec![fits_of(v.bodies(), &brands)],
            together: Vec::new(),
            copies,
        };
    }
    kept.sort_by_cached_key(|v| (natural_order::key(name_of(inv, v.entry.id)), v.entry.id));
    let brands: BTreeSet<Brand> = kept.iter().flat_map(|v| v.bodies().iter().filter_map(|b| b.brand)).collect();
    let mut cells: Vec<Vec<Cell>> = kept.iter().map(|v| value_cells(v, &brands)).collect();
    shorter_texts(&mut cells);
    one_difference(&mut cells);
    layers(&kept, &mut cells);
    let together = if found { pair_sides(&mut kept, &mut cells) } else { Vec::new() };
    beside_sides(&mut cells);
    signed_chests(&mut cells);
    let fits: Vec<Vec<Fit>> = kept.iter().map(|v| fits_of(v.bodies(), &brands)).collect();
    let (rows, picks) = if kept.len() < 2 {
        (Vec::new(), Vec::new())
    } else {
        let names: Vec<&str> = kept.iter().map(|v| name_of(inv, v.entry.id).trim()).collect();
        let apart = |cells: &Vec<Vec<Cell>>| {
            let built = build_rows(cells);
            unique(&built.1).then_some(built)
        };
        apart(&cells)
            .or_else(|| {
                other_words(&names, &mut cells);
                apart(&cells).filter(|_| found)
            })
            .unwrap_or_else(|| name_rows(names.iter().map(|n| (*n).to_string()).collect()))
    };
    Piece {
        members: kept.iter().map(|v| v.entry.id).collect(),
        rows,
        picks,
        fits,
        together,
        copies,
    }
}

/// Copies of one item (the same name and values; a product unpacked twice)
/// kept once: the copy the saved looks use most, else the newest. The
/// others go with it, newest first.
fn dedupe(used: &HashMap<Uuid, u32>, list: Vec<Version>) -> (Vec<Version>, Vec<(Uuid, Vec<Uuid>)>) {
    if list.len() < 2 {
        return (list, Vec::new());
    }
    let mut order: Vec<String> = Vec::new();
    let mut same: HashMap<String, Vec<Version>> = HashMap::new();
    for v in list {
        let key = copy_key(&v.entry, &v.copy);
        if !same.contains_key(&key) {
            order.push(key.clone());
        }
        same.entry(key).or_default().push(v);
    }
    let mut kept: Vec<Version> = Vec::with_capacity(order.len());
    let mut copies: Vec<(Uuid, Vec<Uuid>)> = Vec::new();
    for key in order {
        let Some(mut all) = same.remove(&key) else {
            continue;
        };
        all.sort_by(|a, b| {
            use_of(used, b.entry.id)
                .cmp(&use_of(used, a.entry.id))
                .then(b.entry.created.cmp(&a.entry.created))
                .then(a.entry.id.cmp(&b.entry.id))
        });
        let mut all = all.into_iter();
        let Some(best) = all.next() else {
            continue;
        };
        let mut rest: Vec<Version> = all.collect();
        if !rest.is_empty() {
            rest.sort_by(|a, b| b.entry.created.cmp(&a.entry.created).then(a.entry.id.cmp(&b.entry.id)));
            copies.push((best.entry.id, rest.iter().map(|v| v.entry.id).collect()));
        }
        kept.push(best);
    }
    copies.sort_by_key(|(id, _)| *id);
    (kept, copies)
}

/// What copies of one item share: its whole name (`Said::name`), its kind,
/// the bodies and values its folder lent it, the user's variation it comes
/// from.
fn copy_key(e: &Entry, copy: &str) -> String {
    let mut key = e.said.name.clone();
    if let Kind::Wearable(asset_type, t) = e.kind {
        key.push_str(&format!("\u{1}{asset_type}.{t}"));
    }
    for body in &e.reading.bodies {
        key.push('\u{1}');
        key.push_str(&body.text.to_lowercase());
        // the man's from a folder "Men" beside the woman's
        if fit::mens(&body.shape) {
            key.push('\u{1}');
        }
    }
    for value in &e.reading.values {
        key.push('\u{1}');
        key.push_str(&value.text.to_lowercase());
    }
    key.push('\u{2}');
    key.push_str(copy);
    key
}

/// Pairs the halves among the versions: a right side whose left one is a
/// version with the same values goes on with it and is no version of its
/// own. Halves held in one hand, or none of whose other halves is there, get
/// a row that says which each is.
fn pair_sides(kept: &mut Vec<Version>, values: &mut Vec<Vec<Cell>>) -> Vec<(Uuid, Vec<Uuid>)> {
    if kept.iter().all(|v| v.half.is_none()) {
        return Vec::new();
    }
    let held = kept.iter().any(|v| v.entry.reading.held);
    let mut pairs: BTreeMap<String, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    let key = |v: &Version, cells: &[Cell]| {
        let mut key = v.copy.clone();
        for part in cells.iter().map(|c| format!("{:?}{}", c.slot, c.key)) {
            key.push('\u{1}');
            key.push_str(&part);
        }
        key
    };
    for (at, (v, cells)) in kept.iter().zip(values.iter()).enumerate() {
        let Some(half) = v.half.as_ref().filter(|_| !held) else {
            continue;
        };
        let pair = pairs.entry(key(v, cells)).or_default();
        if half.first { pair.0.push(at) } else { pair.1.push(at) }
    }
    let mut other: BTreeMap<usize, usize> = BTreeMap::new();
    for (lefts, rights) in pairs.into_values() {
        if let ([left], [right]) = (&lefts[..], &rights[..]) {
            other.insert(*left, *right);
        }
    }
    let rights: HashSet<usize> = other.values().copied().collect();
    // a row only where halves are all there is, or where nothing else tells
    // one from a pair or from the same in one piece
    let left: Vec<usize> = (0..kept.len()).filter(|at| !rights.contains(at)).collect();
    let told: HashSet<String> = left.iter().map(|at| key(&kept[*at], &values[*at])).collect();
    if other.is_empty() || told.len() < left.len() {
        for (at, (v, cells)) in kept.iter().zip(values.iter_mut()).enumerate() {
            let Some(half) = &v.half else {
                continue;
            };
            let right = other.get(&at).and_then(|r| kept.get(*r)).and_then(|v| v.half.as_ref());
            let text = match right {
                Some(right) => format!("{} + {}", half.text, right.text),
                None => half.text.clone(),
            };
            let mut cell = Cell::plain(Slot::Value(Key::Side), text, LATER - 1);
            if right.is_none() {
                cell.key = if half.first { "l".into() } else { "r".into() };
            }
            cells.push(cell);
        }
    }
    let together = other
        .iter()
        .filter_map(|(left, right)| Some((kept.get(*left)?.entry.id, vec![kept.get(*right)?.entry.id])))
        .collect();
    let mut at = 0;
    kept.retain(|_| {
        at += 1;
        !rights.contains(&(at - 1))
    });
    let mut at = 0;
    values.retain(|_| {
        at += 1;
        !rights.contains(&(at - 1))
    });
    together
}

/// What stands in the place of a side goes in the row of the sides: "J"
/// beside "L" and "R", "Lace" beside a pair.
fn beside_sides(cells: &mut [Vec<Cell>]) {
    let side = Slot::Value(Key::Side);
    let has = |own: &[Cell], slot: &Slot| own.iter().any(|c| c.slot == *slot);
    if !cells.iter().any(|own| has(own, &side)) {
        return;
    }
    for slot in [Slot::Style, Slot::Value(Key::Further)] {
        if cells.iter().all(|own| has(own, &side) != has(own, &slot)) {
            for c in cells.iter_mut().flatten().filter(|c| c.slot == slot) {
                c.slot = side.clone();
            }
        }
    }
}

/// "-" and "+" beside a plain "Boobs" say of what: "Boobs -", "Boobs +".
fn signed_chests(cells: &mut [Vec<Cell>]) {
    let chest = |c: &Cell| c.label == "Chest";
    let sign = |c: &Cell| c.key.chars().all(|c| matches!(c, '+' | '-'));
    let plain = cells.iter().flatten().filter(|c| chest(c)).map(|c| c.text.clone());
    let Some(word) = plain
        .into_iter()
        .find(|text| text.chars().all(char::is_alphabetic) && !product::size_like(text))
    else {
        return;
    };
    for c in cells.iter_mut().flatten().filter(|c| chest(c) && sign(c)) {
        c.text = format!("{word} {}", c.text);
    }
}

/// The bodies a version fits; a shape named alone ("Push Up") takes the
/// piece's only brand, else the body the shape names.
fn fits_of(bodies: &[product::BodyName], brands: &BTreeSet<Brand>) -> Vec<Fit> {
    let sole = if brands.len() == 1 { brands.first().copied() } else { None };
    bodies
        .iter()
        .map(|b| Fit {
            brand: b.brand.or(sole).or_else(|| fit::shape_brand(&b.shape)),
            shape: b.shape.clone(),
            female: b.female,
        })
        .collect()
}

/// What tells a value from the others of its row: lower case, the builds'
/// spellings as one ("Unrigged", "Non-Rigged").
fn value_key(value: &product::Value) -> String {
    let lower = value.text.trim().to_lowercase();
    if value.key != Key::Pair("rig") {
        return lower;
    }
    let bare: String = lower.chars().filter(|c| c.is_alphanumeric()).collect();
    if bare == "rigged" { bare } else { "unrigged".into() }
}

/// A version's cells: its bodies (`brands`: the piece's), the values of its
/// name, several of one row together, then its colour, its style and the user's copy it is. A makeup's colour
/// comes from the words (`tails`), not from the reading's value, and half of
/// a pair makes no cell (`pair_sides`).
fn value_cells(v: &Version, brands: &BTreeSet<Brand>) -> Vec<Cell> {
    let mut cells: Vec<Cell> = Vec::new();
    cells.extend(body_cell(v.bodies(), &fits_of(v.bodies(), brands)));
    for (at, value) in v.entry.reading.values.iter().enumerate() {
        if value.key == Key::Colour || v.over.contains(&at) || v.half.as_ref().is_some_and(|h| h.value == Some(at)) {
            continue;
        }
        let slot = Slot::Value(value.key.clone());
        let (key, text) = (value_key(value), value.text.trim());
        if let Some(known) = cells.iter_mut().find(|c| c.slot == slot) {
            known.add(&key, text);
            continue;
        }
        // a lone "L" that is the left side is no size
        let label = if value.key == Key::Side {
            String::new()
        } else {
            value.label.clone()
        };
        cells.push(Cell {
            slot,
            key,
            text: text.to_string(),
            label,
            pos: at + 1,
        });
    }
    for own in &v.cells {
        match cells.iter_mut().find(|c| c.slot == own.slot) {
            Some(known) => known.add(&own.key, &own.text),
            None => cells.push(own.clone()),
        }
    }
    if v.material {
        let text = v
            .entry
            .reading
            .bodies
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        if !text.is_empty() {
            cells.push(Cell::plain(Slot::Style, text, LATER));
        }
    }
    if !v.copy.is_empty() {
        cells.push(Cell::plain(Slot::Copy, v.copy.clone(), usize::MAX));
    }
    cells
}

/// A style that begins another one is the same style when no two versions
/// tell the two apart: "Swept" and "Swept Bang" for two head sizes.
fn shorter_texts(cells: &mut [Vec<Cell>]) {
    for slot in [Slot::Style, Slot::Value(Key::Pair("with")), Slot::Value(Key::Further)] {
        if !cells.iter().flatten().any(|c| c.slot == slot) {
            continue;
        }
        let own: Vec<(String, String)> = cells
            .iter()
            .map(|c| {
                c.iter()
                    .find(|c| c.slot == slot)
                    .map(|c| (c.key.clone(), c.text.clone()))
                    .unwrap_or_default()
            })
            .collect();
        let others: Vec<String> = cells
            .iter()
            .map(|own| {
                let values = own.iter().filter(|c| c.slot != slot).map(|c| format!("{:?}{}", c.slot, c.key));
                values.collect::<Vec<_>>().join("\u{1}")
            })
            .collect();
        let texts: BTreeMap<&str, &str> = own.iter().map(|(key, text)| (key.as_str(), text.as_str())).collect();
        let with = |key: &str| -> HashSet<&str> {
            own.iter()
                .zip(&others)
                .filter(|((k, _), _)| k == key)
                .map(|(_, o)| o.as_str())
                .collect()
        };
        for (long, _) in texts.iter().rev() {
            let short = texts.iter().find(|(short, _)| {
                let more = long.strip_prefix(**short).is_some_and(|more| more.starts_with(' '));
                !short.is_empty() && more && with(short).is_disjoint(&with(long))
            });
            let Some((key, text)) = short else {
                continue;
            };
            for c in cells.iter_mut().flatten().filter(|c| c.slot == slot && c.key == *long) {
                c.key = (*key).to_string();
                c.text = (*text).to_string();
            }
        }
    }
}

/// One difference makes one row. Two rows that always change together are
/// one ("Animated" with "Rigged", "Static" with "No Rig"), and so are two no
/// version has both of ("Short", "Lace"; "Legacy", "Omega"). A size, which
/// every click asks for, only takes in the build ("S", "M", "Unrigged").
fn one_difference(cells: &mut [Vec<Cell>]) {
    for late in [false, true] {
        while let Some((a, b)) = same_difference(cells, late) {
            join_rows(cells, &a, &b);
        }
    }
}

/// Two rows `one_difference` joins, the one that stands first in the names
/// before the other; `late`: once nothing else is left to join, a size with
/// the build.
fn same_difference(cells: &[Vec<Cell>], late: bool) -> Option<(Slot, Slot)> {
    let mut slots: Vec<(usize, &Slot, bool)> = Vec::new();
    for c in cells.iter().flatten() {
        if matches!(c.slot, Slot::Copy | Slot::Other | Slot::Value(Key::Side)) || c.label == "Area" {
            continue;
        }
        match slots.iter_mut().find(|s| *s.1 == c.slot) {
            Some(known) => known.0 = known.0.min(c.pos),
            None => slots.push((c.pos, &c.slot, asked(c))),
        }
    }
    slots.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    let columns: Vec<Vec<&str>> = slots.iter().map(|(_, slot, _)| column(cells, slot)).collect();
    // "Medium" beside "Thick" and "Thin" is no size
    for (slot, own) in slots.iter_mut().zip(&columns) {
        slot.2 &= !plain_size(own);
    }
    let differs = |c: &[&str]| c.iter().any(|v| Some(v) != c.first());
    let one_to_one = |a: &[&str], b: &[&str]| {
        let (mut there, mut back) = (HashMap::new(), HashMap::new());
        a.iter()
            .zip(b)
            .all(|(x, y)| *there.entry(*x).or_insert(*y) == *y && *back.entry(*y).or_insert(*x) == *x)
    };
    for (i, a) in columns.iter().enumerate().filter(|(_, c)| differs(c)) {
        for (j, b) in columns.iter().enumerate().skip(i + 1).filter(|(_, c)| differs(c)) {
            let ((_, first, ask), (_, other, also)) = (slots[i], slots[j]);
            let apart = a.iter().zip(b).all(|(x, y)| x.is_empty() || y.is_empty());
            let sized = ask || also;
            let build = [first, other].contains(&&Slot::Value(Key::Pair("rig")));
            if one_to_one(a, b) || (apart && (!sized || (late && build))) {
                return Some((first.clone(), other.clone()));
            }
        }
    }
    None
}

/// Each version's value in one row, empty where it has none.
fn column<'a>(cells: &'a [Vec<Cell>], slot: &Slot) -> Vec<&'a str> {
    let value = |own: &'a Vec<Cell>| own.iter().find(|c| c.slot == *slot).map_or("", |c| c.key.as_str());
    cells.iter().map(value).collect()
}

/// Whether the only value of a column is a word that is a size beside others
/// alone ("Medium", "Small").
fn plain_size(column: &[&str]) -> bool {
    let values: HashSet<&str> = column.iter().copied().filter(|v| !v.is_empty()).collect();
    values.len() == 1 && values.iter().all(|v| Word::read(v).tone() || Word::read(v).manner())
}

/// Whether a cell measures something: a size, a head size, a chest.
fn asked(c: &Cell) -> bool {
    match &c.slot {
        Slot::Value(Key::Label(label)) => !matches!(label.as_str(), "style" | "option" | "type" | "version" | "look"),
        _ => c.label == "Thighs",
    }
}

/// Puts the values of the rows `a` and `b` in one row: the body's, else the
/// size's, else the build's when nothing else is said, else a plain choice.
fn join_rows(cells: &mut [Vec<Cell>], a: &Slot, b: &Slot) {
    let rig = Slot::Value(Key::Pair("rig"));
    let of = |slot: &Slot| cells.iter().flatten().filter(|c| c.slot == *slot).collect::<Vec<_>>();
    let sized = |slot: &Slot| of(slot).iter().any(|c| asked(c)) && !plain_size(&column(cells, slot));
    // a style of its own beside the two keeps its row
    let styled = *a != Slot::Style && *b != Slot::Style && !of(&Slot::Style).is_empty();
    let plain = |slot: &Slot| matches!(slot, Slot::Style | Slot::Value(Key::Further)) || (!styled && matches!(slot, Slot::Word(_)));
    let made = |slot: &Slot| {
        let words = of(slot);
        let mut words = words.iter().flat_map(|c| c.text.split_whitespace());
        words.all(|w| Word::read(&w.to_lowercase()).manner())
    };
    let other = if *a == rig { b } else { a };
    let into = if *a == Slot::Body || sized(a) || (*b == rig && !plain(a) && !made(a)) {
        a.clone()
    } else if sized(b) {
        b.clone()
    } else if (*a == rig || *b == rig) && made(other) {
        rig
    } else if plain(a) || plain(b) {
        Slot::Style
    } else if *a == rig {
        b.clone()
    } else {
        a.clone()
    };
    let label = of(&into).first().map(|c| c.label.clone()).unwrap_or_default();
    for own in cells.iter_mut() {
        let (mut both, mut rest): (Vec<Cell>, Vec<Cell>) = std::mem::take(own).into_iter().partition(|c| c.slot == *a || c.slot == *b);
        both.sort_by_key(|c| c.pos);
        if let Some(pos) = both.first().map(|c| c.pos) {
            let text = |of: fn(&Cell) -> &str| both.iter().map(of).collect::<Vec<_>>().join(" ");
            rest.push(Cell {
                slot: into.clone(),
                key: text(|c| &c.key),
                text: text(|c| &c.text),
                label: label.clone(),
                pos,
            });
        }
        *own = rest;
    }
}

/// The layer's name for versions that are one makeup on several layers.
fn layers(kept: &[Version], cells: &mut [Vec<Cell>]) {
    let layer = |v: &Version| match v.entry.kind {
        Kind::Wearable(AT_CLOTHING, wt::TATTOO) => aurora_i18n::tr!("world-appearance-tattoo"),
        Kind::Wearable(AT_CLOTHING, wt::UNIVERSAL) => aurora_i18n::tr!("world-appearance-universal"),
        Kind::Wearable(AT_CLOTHING, wt::SHIRT) => aurora_i18n::tr!("world-appearance-shirt"),
        Kind::Wearable(AT_CLOTHING, wt::UNDERSHIRT) => aurora_i18n::tr!("world-appearance-tank-top"),
        Kind::Wearable(AT_CLOTHING, wt::JACKET) => aurora_i18n::tr!("world-appearance-jacket"),
        Kind::Wearable(AT_CLOTHING, wt::PANTS) => aurora_i18n::tr!("world-appearance-pants"),
        Kind::Wearable(AT_CLOTHING, wt::UNDERPANTS) => aurora_i18n::tr!("world-appearance-underpants"),
        Kind::Wearable(AT_BODYPART, wt::SKIN) => aurora_i18n::tr!("world-appearance-skin"),
        _ => "",
    };
    let names: Vec<&str> = kept.iter().map(layer).collect();
    if names.iter().all(|n| Some(n) == names.first()) {
        return;
    }
    for (name, own) in names.into_iter().zip(cells.iter_mut()).filter(|(n, _)| !n.is_empty()) {
        own.push(Cell::plain(Slot::Layer, name.to_string(), LATER * 2));
    }
}

/// The bodies each version names, in one cell: one name for a body however
/// it is written (`fit::shown`).
fn body_cell(bodies: &[product::BodyName], fits: &[Fit]) -> Option<Cell> {
    let mut texts: Vec<String> = Vec::new();
    for (body, own) in bodies.iter().zip(fits) {
        let text = fit::shown(own.brand, &own.shape).unwrap_or_else(|| body.text.clone());
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    let mut keys: Vec<String> = fits
        .iter()
        .map(|x| format!("{}:{}", x.brand.map(Brand::name).unwrap_or_default(), x.shape))
        .collect();
    keys.sort();
    keys.dedup();
    (!keys.is_empty()).then(|| Cell {
        slot: Slot::Body,
        key: keys.join("+"),
        text: texts.join(" / "),
        label: String::new(),
        pos: 0,
    })
}

fn unique(picks: &[Vec<u16>]) -> bool {
    let mut seen: HashSet<&[u16]> = HashSet::new();
    picks.iter().all(|p| seen.insert(p.as_slice()))
}

/// The order in a row of sides: left, right, then what is neither.
fn side_rank(key: &str) -> u8 {
    match key {
        "" => 0,
        "l" => 1,
        "r" => 2,
        _ => 3,
    }
}

/// The rows of these cells (one list per version) and each version's
/// values; a value all versions share makes no row.
fn build_rows(cells: &[Vec<Cell>]) -> (Vec<Row>, Vec<Vec<u16>>) {
    // the body first, then the values where the names first give them
    let mut slots: Vec<(u8, usize, Slot, String)> = Vec::new();
    for c in cells.iter().flatten() {
        let rank = match c.slot {
            Slot::Body => 0,
            Slot::Value(_) | Slot::Style | Slot::Layer | Slot::Word(_) => 1,
            Slot::Copy => 2,
            Slot::Other => 3,
        };
        if let Some(known) = slots.iter_mut().find(|s| s.2 == c.slot) {
            known.1 = known.1.min(c.pos);
        } else {
            slots.push((rank, c.pos, c.slot.clone(), c.label.clone()));
        }
    }
    slots.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    let mut rows: Vec<Row> = Vec::new();
    let mut columns: Vec<Vec<u16>> = Vec::new();
    for (_, _, slot, label) in slots {
        let mut values: Vec<(String, String)> = Vec::new();
        let mut keys: Vec<&str> = Vec::with_capacity(cells.len());
        for member in cells {
            let (key, text) = member
                .iter()
                .find(|c| c.slot == slot)
                .map_or(("", ""), |c| (c.key.as_str(), c.text.as_str()));
            if !values.iter().any(|(known, _)| known == key) {
                values.push((key.to_string(), text.to_string()));
            }
            keys.push(key);
        }
        if values.len() < 2 {
            continue;
        }
        // in a series of letters "M" and "L" are no sizes
        let letter = |text: &str| text.len() < 2 && text.chars().all(char::is_alphabetic);
        let series = slot == Slot::Value(Key::Named(product::NUMBER)) && values.iter().all(|(_, text)| letter(text));
        values.sort_by(|a, b| {
            let told = match slot {
                Slot::Value(Key::Side) => side_rank(&a.0).cmp(&side_rank(&b.0)),
                _ if series => a.1.cmp(&b.1),
                // "Medium" is no size there
                Slot::Value(Key::Named(product::TONE)) => natural_order::cmp(&a.1, &b.1),
                _ => product::value_cmp(&a.1, &b.1),
            };
            told.then_with(|| a.0.cmp(&b.0))
        });
        let column: Vec<u16> = keys
            .iter()
            .map(|key| values.iter().position(|(known, _)| known == key).map_or(0, |at| at as u16))
            .collect();
        let kind = row_kind(&slot, &values);
        rows.push(Row {
            label,
            kind,
            values: values.into_iter().map(|(_, text)| text).collect(),
        });
        columns.push(column);
    }
    let picks: Vec<Vec<u16>> = (0..cells.len()).map(|m| columns.iter().map(|column| column[m]).collect()).collect();
    (rows, picks)
}

/// Gives the versions whose values are all alike a last cell: the words
/// their names do not share, the whole name where that leaves two alike.
fn other_words(names: &[&str], cells: &mut [Vec<Cell>]) {
    let (_, picks) = build_rows(cells);
    let mut same: BTreeMap<&[u16], Vec<usize>> = BTreeMap::new();
    for (at, own) in picks.iter().enumerate() {
        same.entry(own.as_slice()).or_default().push(at);
    }
    for list in same.values().filter(|l| l.len() > 1) {
        let words: Vec<Vec<String>> = list
            .iter()
            .map(|at| names.get(*at).map(|n| pieces::units(n)).unwrap_or_default())
            .collect();
        let shared = |w: &String| words.iter().all(|own| own.iter().any(|o| o.eq_ignore_ascii_case(w)));
        let mut texts: Vec<String> = words
            .iter()
            .map(|own| own.iter().filter(|w| !shared(w)).cloned().collect::<Vec<_>>().join(" "))
            .collect();
        let distinct: HashSet<String> = texts.iter().map(|t| t.to_lowercase()).collect();
        if distinct.len() < texts.len() {
            texts = list
                .iter()
                .map(|at| names.get(*at).map(|n| (*n).to_string()).unwrap_or_default())
                .collect();
        }
        for (at, text) in list.iter().zip(texts) {
            if let Some(own) = cells.get_mut(*at).filter(|_| !text.is_empty()) {
                own.push(Cell::plain(Slot::Other, text, usize::MAX));
            }
        }
    }
}

fn row_kind(slot: &Slot, values: &[(String, String)]) -> RowKind {
    match slot {
        Slot::Body => RowKind::Body,
        Slot::Value(Key::Label(label)) => {
            if label.as_str() == "size" || values.iter().all(|(_, text)| text.is_empty() || product::size_like(text)) {
                RowKind::Size
            } else {
                RowKind::Choice
            }
        }
        Slot::Value(Key::Pair(_) | Key::Side) => RowKind::Pair,
        Slot::Value(Key::Colour) => RowKind::Colour,
        _ => RowKind::Choice,
    }
}

/// One row of the versions' names, for versions no value tells apart.
fn name_rows(names: Vec<String>) -> (Vec<Row>, Vec<Vec<u16>>) {
    let mut values: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let mut text = name.clone();
        let mut n = 2;
        while values.iter().any(|v| v.eq_ignore_ascii_case(&text)) {
            text = format!("{name} ({n})");
            n += 1;
        }
        values.push(text);
    }
    let picks = (0..values.len()).map(|m| vec![m as u16]).collect();
    (
        vec![Row {
            label: String::new(),
            kind: RowKind::Choice,
            values,
        }],
        picks,
    )
}

/// The hairs an extra goes on: those whose name holds its own words
/// ("Juna" for "Juna Crown") or that it names ("Juna Side
/// Bangs"), the one the folder is named after and the closest name first,
/// by the same creator; the only hair of a folder that holds a hair and its
/// parts takes them all. Several for one hair in several colours, none when
/// several hairs would take it as well.
fn host(clusters: &[Cluster], title: &Said, e: &Entry) -> Vec<usize> {
    let own: BTreeSet<&str> = e.telling().collect();
    let layer = |c: &Cluster| c.versions.iter().all(|v| v.entry.layer());
    let hairs: Vec<usize> = (0..clusters.len())
        .filter(|at| clusters[*at].hair && clusters[*at].creator == e.creator && !layer(&clusters[*at]))
        .collect();
    let telling = |at: &usize| clusters[*at].name.iter().filter(|w| Word::read(w).telling()).count();
    let mut fitting: Vec<usize> = hairs
        .iter()
        .copied()
        .filter(|at| {
            let mut name = clusters[*at].name.iter().filter(|w| Word::read(w).telling()).peekable();
            own.iter().all(|w| clusters[*at].words.contains(*w)) || (name.peek().is_some() && name.all(|w| own.contains(w.as_str())))
        })
        .collect();
    if fitting.is_empty() && clusters.iter().all(|c| c.hair || layer(c)) && one_piece(clusters, &hairs) {
        fitting = hairs;
    }
    // of several the one the folder is named after
    let titled: HashSet<&str> = title.telling().collect();
    let says = |at: &usize| titled.iter().filter(|w| clusters[*at].name.iter().any(|own| own == *w)).count();
    let most = fitting.iter().map(says).max().unwrap_or(0);
    fitting.retain(|at| says(at) == most);
    let least = fitting.iter().map(telling).min().unwrap_or(0);
    fitting.retain(|at| telling(at) == least);
    if one_piece(clusters, &fitting) { fitting } else { Vec::new() }
}

/// Whether these cards are one piece in several colours.
fn one_piece(clusters: &[Cluster], list: &[usize]) -> bool {
    let plain = |at: &usize| -> Vec<&String> {
        clusters[*at]
            .name
            .iter()
            .filter(|w| !Word::read(w).colour() && !Word::read(w).tone())
            .collect()
    };
    list.first().is_some_and(|first| list.iter().all(|at| plain(at) == plain(first)))
}

/// The versions of one extra: the words its name has beyond the extra's and
/// the hair's make a row when they differ ("Bangs Curly", "Bangs Side").
fn extra_versions(list: Vec<(Entry, String)>, hair: &HashSet<String>) -> Vec<Version> {
    let (entries, copies): (Vec<Entry>, Vec<String>) = list.into_iter().unzip();
    let halves = halves(&entries, false);
    let rest: Vec<Vec<usize>> = entries
        .iter()
        .zip(&halves)
        .map(|(e, half)| {
            let side = half.as_ref().and_then(|h| h.term);
            let terms = e.said.terms.iter().enumerate();
            terms
                .filter(|(at, t)| t.from == From::Name && Some(*at) != side && !t.joins() && !hair.contains(t.key()))
                .map(|(at, _)| at)
                .collect()
        })
        .collect();
    let all: Vec<usize> = (0..entries.len()).collect();
    let shared = shared_words(&entries, &all, &rest, |_| true);
    entries
        .into_iter()
        .zip(copies)
        .zip(halves.into_iter().zip(rest))
        .map(|((e, copy), (half, own))| {
            let style = own
                .into_iter()
                .filter(|i| e.said.terms.get(*i).is_some_and(|t| !shared.contains(t.key())))
                .collect();
            let tail = Tail { colour: Vec::new(), style };
            let mut v = Version::new(e, &tail, half);
            v.copy = copy;
            v
        })
        .collect()
}

/// The cards of a product a HUD or an alpha goes to (`target`).
struct Target {
    cards: Vec<usize>,
    /// It names a piece the product does not have here: offered on the
    /// cards, never worn by itself.
    absent: bool,
}

/// Words of a HUD or an alpha for what it changes or hides, no product's
/// name.
const SERVES: &[&str] = &[
    "body", "fabric", "hardware", "metal", "option", "pattern", "print", "resize", "resizer", "shape", "size", "style", "tint", "trim",
];

/// Which cards a HUD or an alpha belongs to: those of the pieces it names,
/// several when it names several; those that share its other words ("Red",
/// "Lace") when it names no piece; else every card of the product. Words
/// that say nothing ("single", "fatpack", "texture change") count for
/// nothing.
fn target(clusters: &[Cluster], scene: &Scene, e: &Entry, alpha: bool) -> Target {
    let alpha = alpha || (is_hud(e) && e.said.terms.iter().any(|t| t.key() == "mesh"));
    let all = || Target {
        cards: (0..clusters.len()).collect(),
        absent: false,
    };
    let only = |cards: Vec<usize>| Target { cards, absent: false };
    if clusters.len() < 2 && !scene.whole {
        return all();
    }
    let said: Vec<&Word> = e
        .said
        .terms
        .iter()
        .filter(|t| t.from != From::Store && !t.joins() && !t.word.noise())
        .map(|t| &t.word)
        .collect();
    let maker = scene
        .title
        .terms
        .first()
        .filter(|t| t.from == From::Store)
        .map(Term::key)
        .unwrap_or_default();
    let or = |some: Vec<usize>, other: Vec<usize>| if some.is_empty() { other } else { some };
    // "Kira Accessory HUD", "Kira Clothes HUD"
    let says = |word: &str| {
        let has = |said: &Said| said.terms.iter().any(|t| t.key() == word);
        has(&e.said) && !has(&scene.title)
    };
    let of_kind = |fits: fn(&Word) -> bool| -> Vec<usize> {
        let piece = |at: &usize| clusters[*at].pieces.iter().any(|p| fits(&Word::read(p)));
        (0..clusters.len()).filter(piece).collect()
    };
    let accessories = of_kind(Word::accessory);
    if !accessories.is_empty() && says("accessory") {
        return only(of_kind(|w| w.accessory() || w.either()));
    }
    if !accessories.is_empty() && (says("clothe") || says("clothing")) {
        let clothes = (0..clusters.len()).filter(|at| !accessories.contains(at)).collect();
        return only(or(clothes, accessories));
    }

    let shared = |w: &str| clusters.len() > 1 && clusters.iter().all(|c| c.words.contains(w));
    let shared_piece = |p: &str| clusters.len() > 1 && clusters.iter().all(|c| c.pieces.contains(&p));
    // the cards with the most of its other words
    let by_words = |list: Vec<usize>| -> Vec<usize> {
        let count = |at: &usize| -> usize {
            let own: HashSet<&str> = said
                .iter()
                .filter(|w| w.piece.is_none() && w.key != maker && !shared(&w.key))
                .map(|w| w.key.as_str())
                .collect();
            own.iter().filter(|w| clusters[*at].words.contains(**w)).count()
        };
        let most = list.iter().map(count).max().unwrap_or(0);
        if most == 0 {
            return Vec::new();
        }
        list.into_iter().filter(|at| count(at) == most).collect()
    };
    let mut pieces = pieces::meant(said.iter().filter(|w| !w.whole()).filter_map(|w| w.piece));
    pieces.retain(|p| !shared_piece(p));
    let every: Vec<usize> = (0..clusters.len()).collect();
    let mut found: BTreeSet<usize> = BTreeSet::new();
    for piece in &pieces {
        let with = |same: &dyn Fn(&str) -> bool| -> Vec<usize> {
            every
                .iter()
                .copied()
                .filter(|at| clusters[*at].pieces.iter().any(|p| same(p)))
                .collect()
        };
        let have = or(with(&|p| p == *piece), with(&|p| pieces::alike(p, piece)));
        let score = |at: &usize| {
            pieces
                .iter()
                .filter(|p| clusters[*at].pieces.iter().any(|own| pieces::alike(own, p)))
                .count()
        };
        let most = have.iter().map(score).max().unwrap_or(0);
        let best: Vec<usize> = have.into_iter().filter(|at| score(at) == most).collect();
        found.extend(or(by_words(best.clone()), best));
    }
    if !found.is_empty() {
        return objects(clusters, only(found.into_iter().collect()), alpha);
    }
    if !pieces.is_empty() {
        let titled = scene
            .title
            .terms
            .iter()
            .filter_map(|t| t.word.piece)
            .any(|p| pieces.iter().any(|own| pieces::alike(own, p)));
        if titled {
            return objects(clusters, all(), alpha);
        }
        let bare: Vec<usize> = every.iter().copied().filter(|at| clusters[*at].pieces.is_empty()).collect();
        if !bare.is_empty() {
            return objects(clusters, only(or(by_words(bare.clone()), bare)), alpha);
        }
        let whole: Vec<usize> = every.iter().copied().filter(|at| clusters[*at].whole).collect();
        if !whole.is_empty() {
            return only(whole);
        }
        if said.iter().filter(|w| w.piece.is_some()).all(|w| w.trim()) {
            return objects(clusters, only(or(by_words(every.clone()), every)), alpha);
        }
        return Target {
            absent: true,
            ..objects(clusters, all(), alpha)
        };
    }
    if alpha && e.said.whole {
        let whole: Vec<usize> = every.iter().copied().filter(|at| clusters[*at].whole).collect();
        if !whole.is_empty() {
            return only(whole);
        }
    }
    let mut found = by_words(every.clone());
    // an alpha for a body that none of these comes for goes with the pieces
    // that do: "Kupra Glute Alpha" not on the tool for the Maitreya
    let bodies = |at: &usize| clusters[*at].versions.iter().flat_map(|v| &v.entry.reading.bodies);
    let own = |at: &usize| bodies(at).any(|b| e.reading.bodies.iter().any(|own| own.brand == b.brand));
    if alpha && !e.reading.bodies.is_empty() && !found.is_empty() && found.iter().all(|at| bodies(at).next().is_some() && !own(at)) {
        let fits: Vec<usize> = every.iter().copied().filter(own).collect();
        if !fits.is_empty() {
            found = or(by_words(fits.clone()), fits);
        }
    }
    let by_words = found;
    // "Kira Cleo Alpha" beside a "Kira Aria Dress" and a "Kira Belle Dress"
    // in a folder "Kira": another product of the maker's
    let new = |w: &&Word| w.telling() && !clusters.iter().any(|c| c.words.contains(&w.key));
    let own_word = |c: &Cluster| c.name.iter().any(|w| Word::read(w).telling() && !shared(w));
    // the same in a folder "Dresses" or "New Folder", for a HUD or an alpha
    // with a word that is a name: "Kira Lace HUD" and "Kira Feet Alpha" name
    // no product
    let titled = |w: &Word| scene.title.terms.iter().any(|t| t.key() == w.key);
    let plain = |w: &Word| w.cut() || w.hue() || pieces::area(&w.key) != 0 || SERVES.contains(&w.key.as_str());
    let name = |w: &&Word| new(w) && !plain(w) && !titled(w);
    let strange = || {
        if makers_folder(&scene.title, &shared) {
            said.iter().any(new)
        } else {
            (alpha || is_hud(e)) && !products_folder(&scene.title, clusters, &shared) && said.iter().any(name)
        }
    };
    if by_words.is_empty() && !scene.hair && clusters.iter().all(own_word) && strange() {
        return only(Vec::new());
    }
    objects(clusters, only(or(by_words, every)), alpha)
}

/// Whether a folder is only named after the maker whose products it holds:
/// its words are those all of them say (`shared`), none names a piece.
fn makers_folder(title: &Said, shared: &impl Fn(&str) -> bool) -> bool {
    let mut words = title.terms.iter().filter(|t| !t.word.noise() && !t.joins()).peekable();
    let store = words.peek().is_some_and(|t| t.from == From::Store);
    words.peek().is_some() && words.all(|t| t.word.telling() && if store { t.from == From::Store } else { shared(t.key()) })
}

/// Whether a folder is named after a product it holds: it says a word that
/// tells one of its cards from the others, or that it is a set.
fn products_folder(title: &Said, clusters: &[Cluster], shared: &impl Fn(&str) -> bool) -> bool {
    let said = |t: &Term| t.word.telling() && !shared(t.key()) && clusters.iter().any(|c| c.words.contains(t.key()));
    title.whole || title.terms.iter().any(said)
}

/// An alpha is for what is worn over it, a HUD that says "mesh" for a mesh:
/// of the cards found, the objects when there are any.
fn objects(clusters: &[Cluster], found: Target, alpha: bool) -> Target {
    let object = |at: &usize| clusters[*at].class == Class::Object;
    if !alpha || !found.cards.iter().any(object) {
        return found;
    }
    Target {
        cards: found.cards.into_iter().filter(object).collect(),
        absent: found.absent,
    }
}

/// How well the words of the alphas `list` fit the card `c`: 0 for one only
/// offered, the more the better. The alpha of its own piece alone ("Dress
/// only") comes before one for it and others, that before one for the whole
/// product; a set takes the one that names the most pieces.
fn alpha_ranks(c: &Cluster, list: &[(Entry, bool)]) -> Vec<u8> {
    let own: Vec<&'static str> = c.pieces.iter().copied().filter(|p| !Word::read(p).whole()).collect();
    let named = |e: &Entry| -> BTreeSet<&'static str> {
        let words = e.said.terms.iter().filter(|t| !t.word.noise() && !t.word.whole());
        // "Legs" is where it goes, no piece
        pieces::meant(
            words
                .filter_map(|t| t.word.piece)
                .filter(|p| own.contains(p) || pieces::area(p) == 0),
        )
    };
    let most = list.iter().map(|(e, _)| named(e).len()).max().unwrap_or(0);
    let hit = |e: &Entry| named(e).iter().filter(|p| own.iter().any(|o| pieces::alike(o, p))).count();
    let any_own = list.iter().any(|(e, _)| hit(e) > 0);
    list.iter()
        .map(|(e, absent)| {
            let names = named(e).len();
            let hits = hit(e);
            if *absent {
                0
            } else if c.whole && own.is_empty() {
                match names {
                    0 if e.said.whole => 5,
                    0 => 3,
                    n if n == most && n > 1 => 4,
                    _ => 0,
                }
            } else if hits > 0 {
                // "Dress only" before "Dress all"
                if hits == names && !e.said.everything { 5 } else { 4 }
            } else if names > 0 {
                1
            } else if any_own && e.said.everything {
                0
            } else {
                3
            }
        })
        .collect()
}

/// The words of a card's piece as what goes on with it is compared with
/// them.
struct CardWords {
    /// Those of its name alone.
    name: Vec<String>,
    /// Those of all its versions.
    own: HashSet<String>,
    /// Those and the ones of its folder's name.
    all: HashSet<String>,
    /// The parts of the body it covers.
    covers: u8,
    /// It is a mesh head itself.
    head: bool,
}

impl CardWords {
    fn of(c: &Cluster, title: &Said) -> Self {
        let covers = if c.whole {
            u8::MAX
        } else {
            pieces::covers(c.pieces.iter().copied())
        };
        Self {
            name: c.name.clone(),
            own: c.words.clone(),
            all: c
                .words
                .iter()
                .cloned()
                .chain(title.terms.iter().map(|t| t.key().to_string()))
                .collect(),
            covers,
            head: c.pieces.is_empty() && c.words.contains("head"),
        }
    }

    /// The words of a piece that lies loose.
    fn loose(e: &Entry) -> Self {
        let own = e.said.terms.iter().filter(|t| !t.joins());
        let all: HashSet<String> = own.clone().map(|t| t.key().to_string()).collect();
        Self {
            name: all.iter().cloned().collect(),
            own: all.clone(),
            head: all.contains("head") && own.clone().all(|t| t.word.piece.is_none()),
            all,
            covers: pieces::covers(own.filter_map(|t| t.word.piece)),
        }
    }

    /// What the HUD or alpha `e` is for on this card with the rows `rows`;
    /// `rank`: how well its words fit the piece.
    fn purpose(&self, rows: &[Row], fits: &[Vec<Fit>], picks: &[Vec<u16>], (e, rank): (&Entry, u8)) -> Purpose {
        let terms = || e.said.terms.iter().filter(|t| t.from != From::Store && !t.joins());
        let words: HashSet<&str> = terms().map(Term::key).collect();
        let known = |w: &str| self.name.iter().any(|n| n == w);
        // a value behind a body the cards know is that body's
        let bodied = |r: usize, v: usize| {
            let own = |m: usize| picks.get(m).and_then(|own| own.get(r)).is_some_and(|p| usize::from(*p) == v);
            (0..fits.len()).any(|m| own(m) && !fits[m].is_empty())
        };
        let values = rows.iter().enumerate().map(|(r, row)| {
            let says = |text: &str| {
                let lower = text.to_lowercase();
                let mut own = lower
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| !w.is_empty())
                    .map(pieces::key)
                    .peekable();
                if row.kind == RowKind::Size {
                    own.any(|w| words.contains(w) && !known(w))
                } else {
                    own.peek().is_some() && own.clone().all(|w| words.contains(w)) && !own.all(known)
                }
            };
            let named = row.values.iter().enumerate();
            let named = named.filter(|(v, text)| says(text) && !(row.kind == RowKind::Body && bodied(r, *v)));
            named.map(|(v, _)| v as u16).collect()
        });
        let values: Vec<Vec<u16>> = values.collect();
        let new = terms().filter(|t| is_alpha(e) && !self.all.contains(t.key()));
        let named = new.fold(0, |all, t| all | pieces::area(t.key()));
        let areas = named & self.covers;
        let against = named != 0 && areas == 0 || pieces::opposed(|w| words.contains(w), |w| self.own.contains(w));
        // "Lara Boots HUD": the name of the boots, no body
        let own_name = |b: &&product::BodyName| {
            let lower = b.text.to_lowercase();
            lower.split_whitespace().map(pieces::key).all(known)
        };
        let bodies: Vec<product::BodyName> = e.reading.bodies.iter().filter(|b| !own_name(b)).cloned().collect();
        // an alpha cut for another head hides the wrong part of this one. A
        // head the piece names itself, or a row picks, is the user's choice,
        // a head brings its own alpha, and one for a body hides that first
        let read = e.reading.values.iter().filter(|v| v.key == Key::Pair("head"));
        let read = read.map(|v| v.text.to_lowercase()).collect::<Vec<_>>().join(" ");
        let reads = |w: &str| read.split_whitespace().any(|own| own == w);
        let mut heads = base::head_makers(
            |w| words.contains(pieces::key(w)) || reads(w),
            |w| reads(w) || (w == "ak" && words.contains(w)),
        );
        let own = |w: &str| self.own.contains(pieces::key(w));
        let picked = |r: usize| values[r].iter().any(|v| product::head_value(&rows[r].values[usize::from(*v)]));
        if !is_alpha(e)
            || self.head
            || !bodies.is_empty()
            || (0..rows.len()).any(picked)
            || base::head_makers(own, own).iter().any(|h| heads.contains(h))
        {
            heads.clear();
        }
        Purpose {
            fits: fits_of(&bodies, &BTreeSet::new()),
            heads,
            values,
            rank: if against { 0 } else { rank },
            areas,
            strange: e.telling().filter(|w| !self.all.contains(*w)).count().min(9) as u8,
        }
    }
}

/// HUDs (or alphas) kept once per name, by name, with the copies.
fn kept_by_name(inv: &Inventory, used: &HashMap<Uuid, u32>, list: Vec<(Entry, bool)>) -> (Vec<(Entry, bool)>, Vec<(Uuid, Vec<Uuid>)>) {
    let spare: HashSet<Uuid> = list.iter().filter(|(_, spare)| *spare).map(|(e, _)| e.id).collect();
    let (mut kept, copies) = dedupe(used, list.into_iter().map(|(e, _)| Version::plain(e)).collect());
    kept.sort_by_cached_key(|v| (natural_order::key(name_of(inv, v.entry.id)), v.entry.id));
    let kept = kept
        .into_iter()
        .map(|v| (spare.contains(&v.entry.id), v.entry))
        .map(|(s, e)| (e, s))
        .collect();
    (kept, copies)
}

/// The card of a folder that holds only HUDs (or only alphas): all of them
/// its versions, told apart by the words their names do not share, called
/// like the folder when its name says something (`named`); a store's own HUD
/// beside them (`by_hand`) is only offered.
fn huds_only(
    inv: &Inventory,
    used: &HashMap<Uuid, u32>,
    titles: &mut Titles,
    (folder, place, named): (Uuid, &Reading, bool),
    list: Vec<Entry>,
) -> Option<Group> {
    let (spare, own): (Vec<Entry>, Vec<Entry>) = list.into_iter().partition(by_hand);
    let (own, spare) = if own.is_empty() { (spare, own) } else { (own, spare) };
    let main = piece(inv, used, own.into_iter().map(Version::plain).collect(), true);
    let (spare, spare_copies) = kept_by_name(inv, used, spare.into_iter().map(|e| (e, true)).collect());
    let huds: Vec<Uuid> = spare.iter().map(|(e, _)| e.id).collect();
    let mut copies = main.copies;
    copies.extend(spare_copies);
    let mut group = Group {
        title: match main.members.first() {
            Some(_) if named => place.title_text(false),
            Some(id) => title_of(&titles.of(inv, *id), &Shown::default(), false, Some(place)),
            None => None,
        },
        members: main.members,
        folder: Some(folder),
        rows: main.rows,
        picks: main.picks,
        fits: main.fits,
        spare_huds: huds.clone(),
        huds,
        copies,
        ..Group::default()
    };
    group.used = used_of(&group, used);
    (group.members.len() > 1 || !group.copies.is_empty() || !group.huds.is_empty()).then_some(group)
}

/// Takes the alphas of one product out of a folder that holds nothing else
/// ("Kira Hip Alpha", "Kira Bust Alpha", "Kira Hip+Bust Alpha"): three or
/// more of one maker that share a telling word. Which to wear is a choice.
fn alpha_kit(alphas: &mut Vec<Entry>) -> Option<Vec<Entry>> {
    let maker = alphas.first()?.creator;
    if !(3..=MAX_VERSIONS).contains(&alphas.len()) || alphas.iter().any(|a| a.creator != maker) {
        return None;
    }
    let mut names: BTreeMap<&str, BTreeSet<Vec<&str>>> = BTreeMap::new();
    for a in alphas.iter() {
        let own = a.said.terms.iter().filter(|t| t.own() && !t.word.noise() && !t.joins());
        let name: Vec<&str> = own.map(Term::key).collect();
        for w in a.telling() {
            names.entry(w).or_default().insert(name.clone());
        }
    }
    let (word, own) = names.into_iter().rev().max_by_key(|(_, own)| own.len())?;
    if own.len() < 3 {
        return None;
    }
    let word = word.to_string();
    let (kit, rest) = std::mem::take(alphas).into_iter().partition(|a| a.telling().any(|w| w == word));
    *alphas = rest;
    Some(kit)
}

/// Gives the items that name neither a piece nor a product ("Maitreya",
/// "Legacy Red") the words of their folder's name in front of their own; in
/// a folder of several products (not `whole`) only those that say nothing
/// but a body or a size.
fn name_by_folder(title: &Said, whole: bool, mains: &mut Vec<Entry>) {
    let named = title.names_it();
    mains.retain_mut(|e| {
        if e.said.names_it() {
            return true;
        }
        let own = |t: &Term| t.own() && t.key().chars().any(char::is_alphabetic);
        e.by_folder = whole || !e.said.terms.iter().any(says_more);
        if !named {
            return e.said.terms.iter().any(own);
        }
        if !e.by_folder {
            return true;
        }
        let mut said = (*e.said).clone();
        let known: HashSet<&str> = title.terms.iter().map(Term::key).collect();
        let own = std::mem::take(&mut said.terms);
        said.terms = title.terms.iter().filter(|t| t.own() && !t.word.noise()).cloned().collect();
        // the folder's words take the place of the item's values, whose
        // numbers stay those of its own reading
        said.terms.extend(
            own.into_iter()
                .filter(|t| !known.contains(t.key()) || matches!(t.from, From::Value(_))),
        );
        e.said = Arc::new(said);
        true
    });
}

/// "Legacy" on a thing that names no piece, beside versions that name no
/// body, is the old kind of material, not the body.
fn materials(c: &mut Cluster) {
    let old = |b: &product::BodyName| b.brand == Some(Brand::Legacy) && b.shape.is_empty();
    let bare = c.versions.iter().any(|v| v.entry.reading.bodies.is_empty());
    if c.class == Class::Object
        && c.pieces.is_empty()
        && !c.hair
        && bare
        && c.versions.iter().all(|v| v.entry.reading.bodies.iter().all(old))
    {
        for v in &mut c.versions {
            v.material = true;
        }
    }
}

/// Whether a name says a hair without its bangs: "(No Bangs)".
fn no_bangs(e: &Entry) -> bool {
    let mut words = e.said.terms.windows(2);
    words.any(|w| matches!(w[0].key(), "no" | "without") && matches!(w[1].key(), "bang" | "fringe"))
}

/// Sorts a hair's bangs: a piece named only by them ("Juna Hair Bang 2") is
/// an extra like the others, unless it comes in the hair's sizes; where the
/// hair is sold without them too ("(No Bangs)"), "(Bangs)" is the whole hair
/// with them.
fn bangs(mains: &mut Vec<Entry>, extras: &mut Vec<Entry>) {
    let bang = |t: &Term| matches!(t.key(), "bang" | "fringe");
    let without = |t: &Term| matches!(t.key(), "no" | "without");
    let bare = no_bangs;
    let sized = |e: &Entry| e.reading.values.iter().any(|v| matches!(v.key, Key::Label(_)));
    let source = |e: &mut Entry, from: From| {
        for t in &mut Arc::make_mut(&mut e.said).terms {
            if t.from == From::Extra || bang(t) {
                t.from = from;
            }
        }
    };
    if mains.iter().chain(extras.iter()).any(bare) {
        extras.retain_mut(|e| {
            if !e.reading.extra.as_ref().is_some_and(|x| product::extra_on(x.key)) {
                return true;
            }
            Arc::make_mut(&mut e.reading).extra = None;
            source(e, From::Name);
            mains.push(e.clone());
            false
        });
        let name: HashSet<String> = mains
            .iter()
            .filter(|e| bare(e))
            .flat_map(Entry::telling)
            .map(str::to_string)
            .collect();
        mains.iter_mut().for_each(|e| with_bangs(e, &name));
        return;
    }
    let named = |e: &Entry| {
        matches!(e.kind, Kind::Object { .. })
            && !sized(e)
            && e.said.terms.iter().any(|t| bang(t) && t.own())
            && !e.said.terms.iter().any(without)
    };
    if mains.iter().all(named) {
        return;
    }
    mains.retain_mut(|e| {
        if !named(e) {
            return true;
        }
        let label = e.said.terms.iter().find(|t| bang(t)).map(|t| t.text.clone()).unwrap_or_default();
        Arc::make_mut(&mut e.reading).extra = Some(product::ExtraWord {
            words: vec![label.to_lowercase()],
            label,
            key: "bangs",
        });
        source(e, From::Extra);
        extras.push(e.clone());
        false
    });
}

/// Makes a value of the words for a hair's bangs ("Side Bangs", "No Bangs")
/// where the reading has none; `name`: the words of the hair's own name.
fn with_bangs(e: &mut Entry, name: &HashSet<String>) {
    let terms = &e.said.terms;
    let Some(at) = terms.iter().rposition(|t| t.own() && matches!(t.key(), "bang" | "fringe")) else {
        return;
    };
    let part = |t: &Term| t.from == From::Name && !t.word.hair() && (!name.contains(t.key()) || t.key() == "without");
    let mut from = at;
    while terms.get(from).is_some_and(|t| !t.hard) && from.checked_sub(1).and_then(|n| terms.get(n)).is_some_and(part) {
        from -= 1;
    }
    let words: Vec<usize> = (from..=at).collect();
    let value = product::Value {
        key: Key::Pair("with"),
        text: written(e, &words),
        label: String::new(),
        form: Form::Lone,
        left: false,
        words: joined_keys(e, &words).split(' ').map(str::to_string).collect(),
    };
    let number = e.reading.values.len();
    for t in Arc::make_mut(&mut e.said).terms.get_mut(from..=at).unwrap_or_default() {
        t.from = From::Value(number);
    }
    Arc::make_mut(&mut e.reading).values.push(value);
}

/// Makes extras of what is worn with a hair beyond the words `product` knows
/// ("Juna Horns", "Juna Bun Strap"), in a folder with nothing else than the
/// hair and such things: what says the hair's name.
fn hair_trims(mains: &mut Vec<Entry>, extras: &mut Vec<Entry>) {
    let object = |e: &Entry| matches!(e.kind, Kind::Object { .. });
    // what the hairs' own names say behind the part's word ("Snowflake-M4")
    let hairs = |e: &&Entry| e.said.terms.iter().any(|t| t.word.hair());
    let own: HashSet<String> = mains
        .iter()
        .filter(hairs)
        .flat_map(|e| &e.said.terms)
        .map(|t| t.key().to_string())
        .collect();
    let part = |e: &Entry| addons::hair_part(&e.said, |w| own.contains(w)).filter(|_| object(e));
    let piece = |e: &Entry| -> Option<(usize, &'static str)> {
        let terms = e.said.terms.iter().enumerate().rev();
        part(e).or_else(|| terms.filter(|(_, t)| t.own()).find_map(|(at, t)| Some((at, t.word.piece?))))
    };
    let hair = |e: &Entry| part(e).is_none() && (piece(e).is_none() || e.said.terms.iter().any(|t| t.word.hair()));
    let trim = |e: &Entry| {
        if part(e).is_some() {
            return true;
        }
        let small = |p: &str| Word::read(p).accessory() || Word::read(p).trim();
        matches!(e.kind, Kind::Object { .. }) && e.reading.bodies.is_empty() && !hair(e) && piece(e).is_some_and(|(_, p)| small(p))
    };
    let names: Vec<HashSet<String>> = mains
        .iter()
        .filter(|e| hair(e))
        .map(|e| e.telling().map(str::to_string).collect::<HashSet<_>>())
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() || !mains.iter().all(|e| hair(e) || trim(e)) {
        return;
    }
    // a hair's part beside the only hair need not say its name
    let one = names.iter().any(|least| names.iter().all(|n| least.is_subset(n)));
    mains.retain_mut(|e| {
        let own: HashSet<&str> = e.telling().collect();
        let named = names.iter().any(|n| n.iter().all(|w| own.contains(w.as_str())));
        let (true, true, Some((at, key))) = (trim(e), named || (one && part(e).is_some()), piece(e)) else {
            return true;
        };
        // what its button says: its words but the hair's
        let more = |t: &Term| t.from == From::Name && !t.joins() && !t.word.noise() && !names.iter().any(|n| n.contains(t.key()));
        let terms = &e.said.terms;
        // "Buns" for the large and the small ones, "Head Part" in full
        let from = if part(e).is_some() {
            at.saturating_sub(usize::from(key == "part"))
        } else {
            0
        };
        let words: Vec<usize> = (from..=at).filter(|i| terms.get(*i).is_some_and(more)).collect();
        let label = written(e, &words);
        if let Some(t) = Arc::make_mut(&mut e.said).terms.get_mut(at) {
            t.from = From::Extra;
            Arc::make_mut(&mut e.reading).extra = Some(product::ExtraWord {
                words: vec![t.text.to_lowercase()],
                label,
                key,
            });
        }
        extras.push(e.clone());
        false
    });
}

/// Whether an extra is also a card of its own: what can be worn without the
/// hair, not a part of it ("Bun Strap").
fn extra_alone(key: &str) -> bool {
    let word = Word::read(key);
    addons::hair_part_alone(key).unwrap_or_else(|| product::extra_alone(key) && (word.accessory() || !word.trim()))
}

/// Makes an extra of the left one of a pair whose right one is an extra:
/// "Moss Hairclip-L" beside "Moss Hairclip-R", where a lone "L" reads as a
/// size and hides the word before it.
fn left_extras(mains: &mut Vec<Entry>, extras: &mut Vec<Entry>) {
    let rights: HashMap<(Uuid, Kind, String), Arc<Reading>> = extras
        .iter()
        .filter(|e| e.reading.values.iter().any(|v| v.key == Key::Side && !v.left))
        .filter_map(|e| {
            Some((
                (e.creator, e.kind, e.reading.plain.strip_suffix(" r")?.to_string()),
                e.reading.clone(),
            ))
        })
        .collect();
    if rights.is_empty() {
        return;
    }
    mains.retain_mut(|e| {
        let right = e.reading.plain.strip_suffix(" l").map(|rest| (e.creator, e.kind, rest.to_string()));
        let Some(extra) = right.and_then(|key| rights.get(&key)).and_then(|right| right.extra.clone()) else {
            return true;
        };
        let end = e.said.terms.iter().rposition(Term::own).map_or(0, |at| at + 1);
        let from = end.saturating_sub(extra.words.len());
        for t in Arc::make_mut(&mut e.said).terms.get_mut(from..end).unwrap_or_default() {
            t.from = From::Extra;
        }
        Arc::make_mut(&mut e.reading).extra = Some(extra);
        extras.push(e.clone());
        false
    });
}

/// Takes the optional parts out of a product's pieces: what its name calls
/// optional, a lock or a pose for the ankles, a meter, a set of scripts, and
/// the system shoes under a pair of mesh ones. None when nothing else is
/// there.
///
/// In any folder also what a name says goes with another piece there
/// (`addons`), and what it calls optional.
fn options(mains: &mut Vec<Entry>, extras: &mut Vec<Entry>, scene: &Scene) -> Vec<Entry> {
    let object = |e: &Entry| matches!(e.kind, Kind::Object { .. });
    // without a hair a bow or a hat is a piece as any other
    let (small, no_pieces) = if scene.hair {
        (Vec::new(), true)
    } else {
        (loose_trims(mains, extras, scene), extras.is_empty())
    };
    let known: Vec<Uuid> = beside_a_piece(mains, if scene.hair { &[] } else { extras }, scene)
        .iter()
        .map(|e| e.id)
        .collect();
    let named = |e: &Entry| {
        let keys: Vec<&str> = e.said.terms.iter().map(Term::key).collect();
        known.contains(&e.id)
            || keys.contains(&"optional")
            || (scene.whole
                && (matches!(keys.last(), Some(&("meter" | "script"))) || keys.windows(2).any(|w| matches!(w, ["ankle", "lock" | "pose"]))))
    };
    let mesh = scene.whole && mains.iter().any(|e| object(e) && !named(e));
    let shoes = |e: &Entry| mesh && matches!(e.kind, Kind::Wearable(AT_CLOTHING, wt::SHOES));
    if no_pieces && mains.iter().all(|e| named(e) || shoes(e)) {
        return small;
    }
    let (mut parts, rest): (Vec<Entry>, Vec<Entry>) = std::mem::take(mains).into_iter().partition(|e| named(e) || shoes(e));
    *mains = rest;
    parts.extend(small);
    parts
}

/// Takes out the bows and the like that are a piece's own once more, to be
/// placed by hand (`addons::loose_trim`).
fn loose_trims(mains: &[Entry], extras: &mut Vec<Entry>, scene: &Scene) -> Vec<Entry> {
    let rigged = |e: &Entry| {
        let mut builds = e.reading.values.iter().filter(|v| v.key == Key::Pair("rig"));
        builds.all(|v| v.text.to_lowercase().starts_with("rig"))
    };
    let titled = |w: &str| scene.title.terms.iter().any(|t| t.key() == w);
    let (loose, rest) = std::mem::take(extras).into_iter().partition(|e| {
        let of = |piece: &Entry| {
            let says = |w: &str| piece.said.terms.iter().any(|t| t.key() == w);
            piece.creator == e.creator && rigged(piece) && addons::loose_trim(&e.said, says, titled)
        };
        !rigged(e) && mains.iter().any(of)
    });
    *extras = rest;
    loose
}

/// The pieces that are parts of another one there by their names
/// (`addons`), all of whose other words are the other one's or the folder's.
fn beside_a_piece<'a>(mains: &'a [Entry], extras: &[Entry], scene: &Scene) -> Vec<&'a Entry> {
    let fits = |e: &Entry| {
        let object = matches!(e.kind, Kind::Object { .. });
        addons::part(&e.said).filter(|part| object || matches!(part, Part::Plain(_) | Part::Shoes))
    };
    let (parts, rest): (Vec<&Entry>, Vec<&Entry>) = mains.iter().partition(|e| fits(e).is_some());
    let whole = |e: &Entry, w: &str| e.said.terms.iter().any(|t| t.key() == w);
    let titled = |w: &str| scene.title.terms.iter().any(|t| t.key() == w);
    let taken = |e: &&Entry| {
        let free = matches!(fits(e), Some(Part::Plain(_) | Part::Shoes));
        // hips are no part of a tail, a tool or a gift beside them: only of
        // clothes, or of the thing the folder is named after
        let main = |other: &Entry| {
            let named = |w: &str| titled(w) || addons::shared(&e.said).any(|own| own == w);
            let gift = |e: &Entry| e.reading.plain.split(' ').any(|w| matches!(w, "gift" | "bonus"));
            let strange = |t: &Term| t.word.piece.is_some() && !titled(t.key());
            let said = &other.said;
            said.terms.iter().any(|t| pieces::clothes(t.key()))
                || (!said.terms.iter().any(strange) && said.telling().all(named) && (gift(e) || !gift(other)))
        };
        let by = |other: &&Entry| {
            let on = !matches!(fits(e), Some(Part::On(_))) || main(other);
            on && other.creator == e.creator && addons::shared(&e.said).all(|w| whole(other, w) || titled(w))
        };
        free || rest.iter().copied().chain(extras).any(|other| by(&other))
    };
    parts.into_iter().filter(taken).collect()
}

/// Puts parts of one kind that no colour makes another card of ("Pasties -
/// Black", "Pasties - White") on their cards as one switch with a row;
/// gives back what is no such part, or finds no card.
fn plain_part(clusters: &[Cluster], switches: &mut [Vec<(String, Vec<Version>)>], list: Vec<Entry>) -> Option<Vec<Entry>> {
    let plain = |e: &Entry| matches!(addons::part(&e.said), Some(Part::Plain(_)));
    let on = list
        .first()
        .filter(|_| list.iter().all(plain))
        .map(|e| part_hosts(clusters, e))
        .unwrap_or_default();
    let label = list.first().and_then(|e| addons::word(&e.said)).map(str::to_string);
    let (Some(label), false) = (label, on.is_empty()) else {
        return Some(list);
    };
    for at in on {
        let own = list.iter().map(|e| (e.clone(), String::new())).collect();
        switches[at].push((label.clone(), extra_versions(own, &clusters[at].words)));
    }
    None
}

/// Whether a part named like a card's piece may go on it: a harness has
/// legs, boots have no sleeves.
fn worn_there(card: &Cluster, e: &Entry) -> bool {
    let shoes = card.pieces.iter().any(|p| Word::read(p).footwear());
    !shoes || !matches!(addons::part(&e.said), Some(Part::On(_) | Part::Plain(_)))
}

/// The cards a part goes on that names none of them itself: those with a
/// piece where it is worn; what goes on anything, the only card there is.
fn part_hosts(clusters: &[Cluster], e: &Entry) -> Vec<usize> {
    let objects: Vec<usize> = (0..clusters.len()).filter(|at| clusters[*at].class == Class::Object).collect();
    let area = match addons::part(&e.said) {
        Some(Part::On(area) | Part::Plain(area)) => area,
        Some(Part::Shoes) => {
            let shoes = |at: &usize| clusters[*at].pieces.iter().any(|p| Word::read(p).footwear());
            let own: Vec<usize> = objects.iter().copied().filter(shoes).collect();
            // boots called by their name alone
            let unknown = clusters.len() == 1 && clusters[0].pieces.is_empty();
            return if own.is_empty() && unknown { vec![0] } else { own };
        }
        Some(Part::Any) => 0,
        // what is only called optional goes with nothing by its words
        None => return if clusters.len() == 1 { vec![0] } else { Vec::new() },
    };
    let fits: Vec<(u8, usize)> = objects
        .iter()
        .filter_map(|at| Some((addons::fit(&clusters[*at].pieces, area)?, *at)))
        .collect();
    let best = fits.iter().map(|(fit, _)| *fit).max();
    let mut own: Vec<usize> = fits.iter().filter(|(fit, _)| Some(*fit) == best).map(|(_, at)| *at).collect();
    // of those the ones that say most of its words
    let shared = |at: &usize| addons::shared(&e.said).filter(|w| clusters[*at].words.contains(*w)).count();
    let most = own.iter().map(shared).max().unwrap_or(0);
    own.retain(|at| shared(at) == most);
    if area == 0 && (most == 0 || !same_piece(clusters, &own)) {
        own.clear();
    }
    if own.is_empty() && area == 0 && clusters.len() == 1 {
        vec![0]
    } else {
        own
    }
}

/// The optional parts that are one thing each: those that share a word the
/// pieces do not have ("Sole Thick", "Sole Thin"), not a lock and a script.
fn parted(options: Vec<Entry>, mains: &[Entry]) -> Vec<Vec<Entry>> {
    let known: HashSet<&str> = mains.iter().flat_map(|e| &e.said.terms).map(Term::key).collect();
    let own = |e: &Entry| -> HashSet<String> {
        let tells = |t: &&Term| t.own() && !t.joins() && !t.word.noise() && t.key() != "optional" && !known.contains(t.key());
        e.said.terms.iter().filter(tells).map(|t| t.key().to_string()).collect()
    };
    let mut out: Vec<(HashSet<String>, Vec<Entry>)> = Vec::new();
    for e in options {
        let words = own(&e);
        match out.iter_mut().find(|(known, _)| *known == words || !known.is_disjoint(&words)) {
            Some((known, list)) => {
                known.extend(words);
                list.push(e);
            }
            None => out.push((words, vec![e])),
        }
    }
    out.into_iter().map(|(_, list)| list).collect()
}

/// What the switch of an optional part says: the words of its name the card
/// does not have ("Ankle Lock"), its whole name when that leaves none.
fn option_label(part: &Cluster, card: &Cluster) -> String {
    let Some(v) = part.versions.first() else {
        return String::new();
    };
    let terms = &v.entry.said.terms;
    let tells = |t: &Term| {
        !t.joins()
            && !t.word.noise()
            && t.from != From::Store
            && t.key() != "optional"
            && !card.words.contains(t.key())
            && part.name.iter().any(|w| w == t.key())
    };
    let own: Vec<usize> = (0..terms.len()).filter(|i| terms.get(*i).is_some_and(tells)).collect();
    let text = written(&v.entry, &own);
    if text.is_empty() {
        v.entry.reading.title_text(true).unwrap_or_default()
    } else {
        text
    }
}

/// Whether these cards are one piece in several colours and finishes: their
/// names are the same up to the piece's word.
fn same_piece(clusters: &[Cluster], list: &[usize]) -> bool {
    let front = |at: &usize| -> Vec<&String> {
        let name = &clusters[*at].name;
        let end = name
            .iter()
            .rposition(|w| Word::read(w).piece.is_some())
            .map_or(name.len(), |i| i + 1);
        name.iter()
            .take(end)
            .filter(|w| !Word::read(w).colour() && !Word::read(w).tone())
            .collect()
    };
    list.first().is_some_and(|first| list.iter().all(|at| front(at) == front(first)))
}

/// A HUD that names the pieces the folder's name does ("Kira Set" and "Kira
/// Set HUD", "Kira Dress HUD") is the product's: it also serves the cards no
/// other HUD is for.
fn serve_all(scene: &Scene, huds: &mut [Vec<(Entry, bool)>]) {
    let pieces = |said: &Said| -> BTreeSet<&'static str> { said.terms.iter().filter_map(|t| t.word.piece).collect() };
    let titled = pieces(&scene.title);
    if !scene.whole || titled.is_empty() || huds.iter().all(|own| !own.is_empty()) {
        return;
    }
    let mut whole: Vec<Entry> = Vec::new();
    for (e, _) in huds.iter().flatten().filter(|(e, spare)| !spare && pieces(&e.said) == titled) {
        if whole.iter().all(|known| known.id != e.id) {
            whole.push(e.clone());
        }
    }
    for own in huds.iter_mut().filter(|own| own.is_empty()) {
        own.extend(whole.iter().map(|e| (e.clone(), false)));
    }
}

/// Takes the box of a pack out of the pieces it was unpacked to: an object
/// called like its folder with the pack ("Kira Hair (Basic Pack) V1"), beside
/// two of its name or more that say no pack but a body or a size each. It is
/// no version of them, and stays an item of its own.
fn pack_box(inv: &Inventory, entries: &mut Vec<Entry>) {
    let object = |e: &Entry| matches!(e.kind, Kind::Object { .. }) && !is_hud(e);
    let told = |e: &Entry| !e.reading.bodies.is_empty() || e.reading.values.iter().any(|v| v.key != Key::Named(product::VERSION));
    let packed = |e: &Entry| {
        let it = inv.items.get(&e.id);
        it.is_some_and(|it| unpack::names_pack(&it.name, folder_name(inv, it.parent)))
    };
    let (several, one) = (entries.iter().filter(|e| told(e)).count() > 1, entries.iter().any(|e| !told(e)));
    if !several || !one {
        return;
    }
    let key = |e: &Entry| (e.creator, e.reading.key(&[], true));
    let boxed: HashSet<Uuid> = entries
        .iter()
        .filter(|e| object(e) && !told(e) && packed(e))
        .filter(|e| {
            let own = key(e);
            let sold = |other: &&Entry| object(other) && told(other) && key(other) == own && !packed(other);
            entries.iter().filter(sold).nth(1).is_some()
        })
        .map(|e| e.id)
        .collect();
    entries.retain(|e| !boxed.contains(&e.id));
}

/// Takes an object called a box ("Kira Upgrade Box") out of a folder that
/// holds nothing else but HUDs and alphas of something else: it is not what
/// they go with. One they name, or the folder does, stays ("Kira Lunch Box"
/// with its HUD).
fn other_box(inv: &Inventory, folder: Uuid, entries: &mut Vec<Entry>) {
    let aside = |e: &Entry| is_hud(e) || is_alpha(e);
    let mut mains = entries.iter().filter(|e| !aside(e));
    let (Some(one), None) = (mains.next(), mains.next()) else {
        return;
    };
    if !unpack::called_box(name_of(inv, one.id)) || !entries.iter().any(aside) {
        return;
    }
    let words = |name: &str| -> BTreeSet<String> {
        let lower = name.to_lowercase();
        let words = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "box");
        words.map(str::to_string).collect()
    };
    let own = words(name_of(inv, one.id));
    let named = |name: &str| own.is_subset(&words(name));
    if named(folder_name(inv, folder)) || entries.iter().filter(|e| aside(e)).any(|e| named(name_of(inv, e.id))) {
        return;
    }
    let id = one.id;
    entries.retain(|e| e.id != id);
}

/// The cards of one product folder, pushed onto `out`.
fn cards(inv: &Inventory, used: &HashMap<Uuid, u32>, titles: &mut Titles, (unit, place): (Unit, Read), out: &mut Vec<Group>) {
    let Unit {
        folder,
        mut entries,
        mut variations,
    } = unit;
    out.extend(stack::take(inv, used, folder, (&mut entries, &mut variations)));
    if entries.is_empty() {
        return;
    }
    let before: Vec<Arc<Reading>> = entries.iter().map(|e| e.reading.clone()).collect();
    product::settle(
        &mut entries.iter_mut().map(|e| &mut e.reading).collect::<Vec<_>>(),
        folder_name(inv, folder),
    );
    // the words of the names that turned out to be values
    let mut settled: HashSet<String> = HashSet::new();
    for (e, before) in entries.iter_mut().zip(before) {
        if !Arc::ptr_eq(&e.reading, &before) {
            settled.extend(
                before
                    .words()
                    .filter(|w| !e.reading.words().any(|own| own == *w))
                    .map(str::to_string),
            );
            let mut said = Said::of(name_of(inv, e.id), &e.reading);
            // the " 1" of a copy, gone from the reading
            if before.plain.strip_suffix(" 1") == Some(&e.reading.plain)
                && let Some(name) = said.name.strip_suffix(" 1").map(str::to_string)
            {
                said.name = name;
            }
            e.said = Arc::new(said);
        }
    }
    pack_box(inv, &mut entries);
    other_box(inv, folder, &mut entries);
    let mut huds: Vec<Entry> = Vec::new();
    let mut alphas: Vec<Entry> = Vec::new();
    let mut extras: Vec<Entry> = Vec::new();
    let mut mains: Vec<Entry> = Vec::new();
    for e in entries {
        if is_hud(&e) {
            huds.push(e);
        } else if is_alpha(&e) {
            alphas.push(e);
        } else if e.reading.extra.is_some() {
            extras.push(e);
        } else {
            mains.push(e);
        }
    }
    head_appliers(&mut mains, &mut huds);
    let title = (*place.said).clone();
    let place = place.reading;
    let maker = head_maker(&place, &title);
    let whole = one_product(&title, maker, &mains.iter().chain(&extras).collect::<Vec<_>>());
    name_by_folder(&title, whole, &mut mains);
    let others: Vec<&Entry> = huds.iter().chain(&alphas).collect();
    let scene = Scene::new((title, maker), whole, &mains, &extras, &others, || hair_shelf(inv, folder));
    if mains.is_empty() && extras.is_empty() {
        let named = scene.title.names_it();
        if huds.is_empty()
            && let Some(kit) = alpha_kit(&mut alphas)
        {
            out.extend(huds_only(inv, used, titles, (folder, &place, named), kit));
        }
        if !scene.whole {
            return;
        }
        if !huds.is_empty() {
            out.extend(huds_only(inv, used, titles, (folder, &place, named), huds));
            return;
        }
        // alphas of one name for several bodies; "Feet" is no version of
        // "Legs"
        let mut by_name: BTreeMap<Vec<String>, Vec<Entry>> = BTreeMap::new();
        for a in alphas {
            let own = a.said.terms.iter().filter(|t| t.own() && !t.word.noise() && !t.joins());
            by_name.entry(own.map(|t| t.key().to_string()).collect()).or_default().push(a);
        }
        let named = named && by_name.len() == 1;
        for list in by_name.into_values() {
            out.extend(huds_only(inv, used, titles, (folder, &place, named), list));
        }
        return;
    }
    left_extras(&mut mains, &mut extras);
    if scene.hair {
        bangs(&mut mains, &mut extras);
        hair_trims(&mut mains, &mut extras);
    }
    let options = options(&mut mains, &mut extras, &scene);
    let options = parted(options, &mains);
    let mut clusters: Vec<Cluster> = cluster(mains, &scene, false);
    // each extra on the hair whose name holds its own, else a piece of its
    // own (a hat sold alone)
    let mut hosted: Vec<Vec<(Entry, String)>> = (0..clusters.len()).map(|_| Vec::new()).collect();
    let mut lone: Vec<Entry> = Vec::new();
    for e in extras {
        let hosts = if scene.hair {
            host(&clusters, &scene.title, &e)
        } else {
            Vec::new()
        };
        for at in &hosts {
            hosted[*at].push((e.clone(), String::new()));
        }
        if hosts.is_empty() {
            lone.push(e);
        }
    }
    clusters.extend(cluster(lone, &scene, true));
    // each optional part a switch on the piece it is for
    let mut switches: Vec<Vec<(String, Vec<Version>)>> = vec![Vec::new(); clusters.len()];
    let mut own_cards: Vec<Cluster> = Vec::new();
    let options = options.into_iter().filter_map(|list| plain_part(&clusters, &mut switches, list));
    for part in options.flat_map(|part| cluster(part, &scene, false)).collect::<Vec<_>>() {
        let first = part.versions.first().map(|v| &v.entry);
        let mut on = first.map(|e| target(&clusters, &scene, e, false).cards).unwrap_or_default();
        let there = |e: &Entry| on.iter().all(|at| worn_there(&clusters[*at], e));
        if !scene.whole || !same_piece(&clusters, &on) || !first.is_some_and(there) {
            on = first.map(|e| part_hosts(&clusters, e)).unwrap_or_default();
        }
        if on.is_empty() {
            own_cards.push(part);
            continue;
        }
        for at in on {
            switches[at].push((option_label(&part, &clusters[at]), part.versions.clone()));
        }
    }
    clusters.extend(own_cards);
    hosted.resize_with(clusters.len(), Vec::new);
    switches.resize_with(clusters.len(), Vec::new);
    if clusters.is_empty() {
        return;
    }
    clusters.iter_mut().for_each(materials);
    let mut own_huds: Vec<Vec<(Entry, bool)>> = vec![Vec::new(); clusters.len()];
    let mut own_alphas: Vec<Vec<(Entry, bool)>> = vec![Vec::new(); clusters.len()];
    let mut extra_huds: Vec<(usize, &'static str, Entry)> = Vec::new();
    for h in huds {
        // "Tie / HUD" goes with the tie, worn only with it; "Accessory HUD"
        // with what is worn beside a hair
        let own_key = h.reading.extra.as_ref().map(|x| x.key);
        let every = h.said.terms.iter().any(|t| t.key() == "accessory");
        let names = |key: &str| h.said.terms.iter().any(|t| t.word.piece == Some(key));
        let meant = |key: &str| own_key == Some(key) || names(key) || (every && Word::read(key).accessory());
        let mut with: BTreeSet<(usize, &'static str)> = BTreeSet::new();
        for (at, own) in hosted.iter().enumerate() {
            let keys = own.iter().filter_map(|(e, _)| Some(e.reading.extra.as_ref()?.key));
            with.extend(keys.filter(|key| meant(key)).map(|key| (at, key)));
        }
        if !with.is_empty() {
            extra_huds.extend(with.into_iter().map(|(at, key)| (at, key, h.clone())));
            continue;
        }
        // its tie is not here: only offered
        let missing = own_key.is_some_and(|key| {
            let is = |word: &str| pieces::alike(word, pieces::key(key));
            !clusters.iter().any(|c| c.pieces.iter().any(|p| is(p))) && !scene.title.terms.iter().any(|t| is(t.key()))
        });
        for (at, spare) in hangs(&clusters, &scene, &h, false) {
            own_huds[at].push((h.clone(), spare || missing));
        }
    }
    serve_all(&scene, &mut own_huds);
    for a in alphas {
        for (at, spare) in hangs(&clusters, &scene, &a, true) {
            own_alphas[at].push((a.clone(), spare));
        }
    }
    let mut own_variations: Vec<Vec<Variation>> = vec![Vec::new(); clusters.len()];
    variations.sort_by_cached_key(|(var_folder, label, _)| (natural_order::key(label), *var_folder));
    for (var_folder, label, list) in variations {
        place_variation(
            inv,
            (&clusters, &mut hosted, &mut own_variations),
            &switches,
            (&own_huds, &own_alphas),
            (var_folder, label, list),
        );
    }
    let single = clusters.len() == 1;
    for (at, c) in clusters.into_iter().enumerate() {
        let extra = c.extra;
        let (alpha_list, alpha_copies) = kept_by_name(inv, used, std::mem::take(&mut own_alphas[at]));
        let alpha_ranks = alpha_ranks(&c, &alpha_list);
        let card = CardWords::of(&c, &scene.title);
        let shown = Shown {
            words: c.versions.iter().flat_map(|v| v.shown.iter()).chain(&settled).cloned().collect(),
            name: c.name,
        };
        let hair = c.words;
        let bare = c.versions.iter().all(|v| v.entry.by_folder);
        let main = piece(inv, used, c.versions, true);
        let mut copies = main.copies;
        copies.extend(alpha_copies);
        // the extras, one per word
        let mut by_word: Vec<(&'static str, Vec<(Entry, String)>)> = Vec::new();
        for (e, copy) in std::mem::take(&mut hosted[at]) {
            let Some(key) = e.reading.extra.as_ref().map(|x| x.key) else {
                continue;
            };
            match by_word.iter_mut().find(|(k, _)| *k == key) {
                Some((_, list)) => list.push((e, copy)),
                None => by_word.push((key, vec![(e, copy)])),
            }
        }
        // bangs first, then the others by word
        by_word.sort_by_key(|(key, _)| (!product::extra_on(key), *key));
        let mut extras: Vec<Extra> = Vec::new();
        let mut alone: Vec<Group> = Vec::new();
        for (key, list) in by_word {
            let label = list
                .iter()
                .min_by_key(|(e, _)| e.id)
                .and_then(|(e, _)| e.reading.extra.as_ref())
                .map(|x| x.label.clone())
                .unwrap_or_default();
            let p = piece(inv, used, extra_versions(list, &hair), true);
            copies.extend(p.copies);
            let own: Vec<(Entry, bool)> = extra_huds
                .iter()
                .filter(|(c, k, _)| *c == at && *k == key)
                .map(|(_, _, h)| (h.clone(), false))
                .collect();
            let (huds, hud_copies) = kept_by_name(inv, used, own);
            copies.extend(hud_copies);
            let extra = Extra {
                label,
                on: product::extra_on(key),
                alone: extra_alone(key),
                members: p.members,
                rows: p.rows,
                picks: p.picks,
                huds: huds.iter().map(|(e, _)| e.id).collect(),
                together: p.together,
                drawn: Vec::new(),
            };
            if extra.alone {
                let mut group = Group {
                    members: extra.members.clone(),
                    folder: Some(folder),
                    title: extra
                        .members
                        .first()
                        .and_then(|id| title_of(&titles.of(inv, *id), &Shown::default(), true, None)),
                    rows: extra.rows.clone(),
                    picks: extra.picks.clone(),
                    huds: extra.huds.clone(),
                    together: extra.together.clone(),
                    fits: p.fits,
                    alone: true,
                    ..Group::default()
                };
                group.used = used_of(&group, used);
                alone.push(group);
            }
            extras.push(extra);
        }
        for (label, versions) in std::mem::take(&mut switches[at]) {
            let p = piece(inv, used, versions, true);
            copies.extend(p.copies);
            extras.push(Extra {
                label,
                members: p.members,
                rows: p.rows,
                picks: p.picks,
                together: p.together,
                ..Extra::default()
            });
        }
        let (huds, hud_copies) = kept_by_name(inv, used, std::mem::take(&mut own_huds[at]));
        copies.extend(hud_copies);
        let purpose = |own| card.purpose(&main.rows, &main.fits, &main.picks, own);
        let hud_purposes: Vec<Purpose> = huds.iter().map(|(e, _)| purpose((e, 1))).collect();
        let alpha_purposes: Vec<Purpose> = alpha_list
            .iter()
            .zip(&alpha_ranks)
            .map(|((e, _), rank)| purpose((e, *rank)))
            .collect();
        let first = main.members.first().map(|id| titles.of(inv, *id));
        let title = first.and_then(|first| {
            // a name with nothing but a body in it is called like the folder
            let named = !bare && first.title_text(false).is_some();
            title_of(&first, &shown, extra, (single || !named).then_some(&place))
        });
        let mut group = Group {
            members: main.members,
            folder: Some(folder),
            title,
            rows: main.rows,
            picks: main.picks,
            extras,
            spare_huds: huds.iter().filter(|(_, spare)| *spare).map(|(e, _)| e.id).collect(),
            huds: huds.iter().map(|(e, _)| e.id).collect(),
            hud_purposes,
            alphas: alpha_list.iter().map(|(e, _)| e.id).collect(),
            alpha_purposes,
            drawn: Vec::new(),
            covers: card.covers,
            variations: std::mem::take(&mut own_variations[at]),
            together: main.together,
            copies,
            fits: main.fits,
            used: BTreeMap::new(),
            alone: false,
        };
        let worth = group.members.len() >= 2
            || !group.extras.is_empty()
            || !group.huds.is_empty()
            || !group.alphas.is_empty()
            || !group.variations.is_empty()
            || !group.together.is_empty()
            || !group.copies.is_empty();
        if worth {
            group.used = used_of(&group, used);
            out.push(group);
            out.extend(alone);
        }
    }
}

/// Whether a folder lies in one named after hair.
fn hair_shelf(inv: &Inventory, folder: Uuid) -> bool {
    let mut at = folder;
    for _ in 0..MAX_DEPTH {
        let Some(above) = inv.folders.get(&at).map(|f| f.info.parent) else {
            return false;
        };
        let mut words = folder_name(inv, above).split(|c: char| !c.is_alphanumeric());
        if words.any(|w| Word::read(&w.to_lowercase()).hair()) {
            return true;
        }
        at = above;
    }
    false
}

/// Whether a word is more than a maker's name, a value and packaging.
fn says_more(t: &Term) -> bool {
    t.from == From::Name && !t.word.noise() && t.key().chars().any(char::is_alphabetic)
}

/// Whether a HUD has the very name of its folder ("Kira Mesh Rings HUD" in
/// "Kira Mesh Rings"), more than one word: it is for all that lies there.
fn called_like(hud: &Said, title: &Said) -> bool {
    fn words(said: &Said) -> BTreeSet<&str> {
        let own = said.terms.iter().filter(|t| t.from != From::Store && !t.word.noise() && !t.joins());
        own.map(Term::key).collect()
    }
    let named = words(title);
    named.len() > 1 && named.iter().any(|w| Word::read(w).telling()) && words(hud) == named
}

/// The cards a HUD or an alpha hangs on, each with whether it is only
/// offered there. In a small folder of several products only a piece whose
/// words it says takes it, or all of its maker's one called like the folder.
fn hangs(clusters: &[Cluster], scene: &Scene, e: &Entry, alpha: bool) -> Vec<(usize, bool)> {
    let spare = !alpha && by_hand(e);
    if !scene.whole {
        let shelf = Shelf::new(clusters.iter().map(Loose::card).collect());
        let mut found = shelf.takers(&e.said);
        if found.is_empty() && called_like(&e.said, &scene.title) {
            found = (0..clusters.len()).filter(|at| clusters[*at].creator == e.creator).collect();
        }
        return found.into_iter().map(|at| (at, spare)).collect();
    }
    let found = target(clusters, scene, e, alpha);
    let mut out: Vec<(usize, bool)> = found.cards.iter().map(|at| (*at, found.absent || spare)).collect();
    // a set sold beside its pieces offers their alphas too, another
    // product's never
    if alpha && !found.cards.is_empty() {
        for (at, c) in clusters.iter().enumerate() {
            if c.whole && c.class == Class::Object && !found.cards.contains(&at) {
                out.push((at, false));
            }
        }
    }
    out
}

/// The words of a loose piece as a HUD beside it is compared with them.
#[derive(Clone, Debug, Default)]
struct Loose<'a> {
    words: BTreeSet<&'a str>,
    /// Those of its store's name.
    store: BTreeSet<&'a str>,
}

impl<'a> Loose<'a> {
    fn of(said: &'a Said) -> Self {
        let own = said.terms.iter().filter(|t| !matches!(t.from, From::Value(_)) && !t.joins());
        Self {
            words: own.clone().map(Term::key).collect(),
            store: own.filter(|t| t.from == From::Store).map(Term::key).collect(),
        }
    }

    fn card(c: &'a Cluster) -> Self {
        let store = c.versions.first().map(|v| Self::of(&v.entry.said).store).unwrap_or_default();
        Self {
            words: c.name.iter().map(String::as_str).collect(),
            store,
        }
    }

    /// The words that tell it from others, without its store's.
    fn telling(&self) -> impl Iterator<Item = &'a str> {
        self.words
            .iter()
            .copied()
            .filter(|w| !self.store.contains(w) && Word::read(w).telling())
    }
}

/// Loose pieces by their words, to find the one a HUD or an alpha beside
/// them is for: built once for a folder, so that a full one is not read
/// again for each HUD.
struct Shelf<'a> {
    names: Vec<Loose<'a>>,
    /// The pieces that say each word, but for a word many of them say.
    by_word: HashMap<&'a str, Vec<usize>>,
    /// Each piece under the one of its words the fewest others say.
    by_rarest: HashMap<&'a str, Vec<usize>>,
    /// The words pieces with different names say: a maker's, or a kind's.
    common: HashSet<&'a str>,
}

impl<'a> Shelf<'a> {
    fn new(names: Vec<Loose<'a>>) -> Self {
        let mut by_word: HashMap<&'a str, Vec<usize>> = HashMap::new();
        let mut rest: HashMap<&'a str, Option<u64>> = HashMap::new();
        for (at, name) in names.iter().enumerate() {
            let whole = name.telling().fold(0, |all, w| all ^ name_hash(w));
            for w in &name.words {
                by_word.entry(w).or_default().push(at);
            }
            for w in name.telling() {
                let others = whole ^ name_hash(w);
                let known = rest.entry(w).or_insert(Some(others));
                if *known != Some(others) {
                    *known = None;
                }
            }
        }
        let mut by_rarest: HashMap<&'a str, Vec<usize>> = HashMap::new();
        for (at, name) in names.iter().enumerate() {
            if let Some(w) = name.words.iter().min_by_key(|w| (by_word.get(**w).map_or(0, Vec::len), **w)) {
                by_rarest.entry(w).or_default().push(at);
            }
        }
        Self {
            names,
            by_word,
            by_rarest,
            common: rest.into_iter().filter(|(_, others)| others.is_none()).map(|(w, _)| w).collect(),
        }
    }

    /// Whether one of the pieces has every telling word and every piece's
    /// word of the HUD or alpha `said`.
    fn any_takes(&self, said: &Said) -> bool {
        let own = said.terms.iter().filter(|t| t.from == From::Name && !t.word.noise() && !t.joins());
        let words: Vec<&Word> = own.map(|t| &t.word).filter(|w| w.telling() || w.piece.is_some()).collect();
        words.iter().any(|w| w.telling())
            && self.names.iter().any(|name| {
                let says = |w: &&Word| {
                    let same = |p: &str| {
                        name.words
                            .iter()
                            .any(|own| Word::read(own).piece.is_some_and(|own| pieces::alike(own, p)))
                    };
                    name.words.contains(w.key.as_str()) || w.piece.is_some_and(same)
                };
                words.iter().all(says)
            })
    }

    /// The pieces a HUD or an alpha belongs to: those whose whole name it
    /// says, else those that have all its telling words and lack one of its
    /// own at most. A word pieces of several names share, the maker's, hangs
    /// nothing by itself, and neither does a piece's word: "Rosie Boots HUD"
    /// is not for the "Rosie Dress". Several only when they are one piece in
    /// several colours.
    fn takers(&self, said: &Said) -> Vec<usize> {
        let own = said.terms.iter().filter(|t| !t.word.noise() && !t.joins());
        let words: BTreeSet<&str> = own.clone().map(Term::key).collect();
        let telling: BTreeSet<&str> = own
            .clone()
            .filter(|t| t.from == From::Name && t.word.telling() && pieces::area(t.key()) == 0)
            .map(Term::key)
            .collect();
        let named = pieces::meant(
            own.filter(|t| !t.word.whole())
                .filter_map(|t| t.word.piece)
                .filter(|p| pieces::area(p) == 0),
        );
        // the pieces that have its rarest word, and those whose rarest it has
        let rare = telling
            .iter()
            .map(|w| self.by_word.get(w).map_or(&[][..], Vec::as_slice))
            .min_by_key(|list| list.len());
        let near = words.iter().filter_map(|w| self.by_rarest.get(w)).flatten();
        let near: BTreeSet<usize> = near.chain(rare.unwrap_or_default()).copied().collect();
        let mut found: Vec<(bool, usize, usize)> = Vec::new();
        for at in near {
            let name = &self.names[at];
            let shared = name.words.iter().filter(|w| words.contains(**w)).count();
            let whole = shared == name.words.len();
            let own = |w: &&str| words.contains(*w) && !name.store.contains(*w);
            let tells = name.telling().any(|w| words.contains(w) && !self.common.contains(w));
            let same = || telling.iter().all(|w| name.words.contains(w)) && name.telling().all(|w| words.contains(w));
            if shared < 2 || shared + 1 < name.words.len() || !name.words.iter().any(own) || !(tells || same()) {
                continue;
            }
            let its = pieces::meant(name.words.iter().filter_map(|w| Word::read(w).piece));
            let fits = |p: &&'static str| its.iter().any(|own| pieces::alike(own, p));
            // "Rosie Dress + Boots HUD" is for the dress too
            let fits = if whole {
                named.is_empty() || its.is_empty() || named.iter().any(fits)
            } else {
                named.iter().all(fits)
            };
            if fits && (whole || telling.iter().all(|w| name.words.contains(w))) {
                found.push((whole, shared, at));
            }
        }
        let best = found.iter().map(|(whole, shared, _)| (*whole, *shared)).max();
        found.retain(|(whole, shared, _)| Some((*whole, *shared)) == best);
        let found: Vec<usize> = found.into_iter().map(|(.., at)| at).collect();
        let plain = |at: &usize| -> Vec<&str> { self.names[*at].words.iter().copied().filter(|w| !Word::read(w).colour()).collect() };
        let same = found.first().is_some_and(|first| found.iter().all(|at| plain(at) == plain(first)));
        if same { found } else { Vec::new() }
    }
}

/// Puts the user's own copies of one folder on the cards they belong to:
/// each piece on the card with the item of its name, a HUD or an alpha on
/// every card with a piece there. A copy of an extra alone ("Neuer Ordner"
/// holding the bangs) is one more version of that extra.
fn place_variation(
    inv: &Inventory,
    (clusters, hosted, own): (&[Cluster], &mut [Vec<(Entry, String)>], &mut [Vec<Variation>]),
    switches: &[Vec<(String, Vec<Version>)>],
    (huds, alphas): (&[Vec<(Entry, bool)>], &[Vec<(Entry, bool)>]),
    (folder, label, list): (Uuid, String, Vec<Entry>),
) {
    let (parts, pieces): (Vec<Entry>, Vec<Entry>) = list.into_iter().partition(|e| is_hud(e) || is_alpha(e));
    let mut per_card: BTreeMap<usize, Vec<Uuid>> = BTreeMap::new();
    let extra_of = |e: &Entry| -> Vec<usize> {
        (0..hosted.len())
            .filter(|at| hosted[*at].iter().any(|(x, copy)| copy.is_empty() && same(x) == same(e)))
            .collect()
    };
    let on_switch = |e: &Entry| {
        let mut parts = switches.iter().map(|own| own.iter().flat_map(|(_, versions)| versions));
        parts.position(|mut own| own.any(|v| same(&v.entry) == same(e)))
    };
    let homes: Vec<(Vec<usize>, bool)> = pieces
        .iter()
        .map(|e| {
            let main = clusters.iter().position(|c| c.versions.iter().any(|v| same(&v.entry) == same(e)));
            match main {
                Some(at) => (vec![at], false),
                None if on_switch(e).is_some() => (on_switch(e).into_iter().collect(), false),
                None => (extra_of(e), true),
            }
        })
        .collect();
    let only_extra = !homes.is_empty() && homes.iter().all(|(at, extra)| *extra && !at.is_empty());
    if only_extra && parts.is_empty() {
        for (e, (at, _)) in pieces.into_iter().zip(homes) {
            for at in at {
                hosted[at].push((e.clone(), label.clone()));
            }
        }
        return;
    }
    for (e, (at, _)) in pieces.iter().zip(&homes) {
        for at in at.iter().copied().chain(at.is_empty().then_some(0)) {
            per_card.entry(at).or_default().push(e.id);
        }
    }
    let with_pieces: Vec<usize> = per_card.keys().copied().collect();
    for e in &parts {
        let on = if is_hud(e) { huds } else { alphas };
        let hung: Vec<usize> = (0..on.len()).filter(|at| on[*at].iter().any(|(x, _)| same(x) == same(e))).collect();
        let near: Vec<usize> = hung.iter().copied().filter(|at| with_pieces.contains(at)).collect();
        let cards = if !near.is_empty() {
            near
        } else if !with_pieces.is_empty() {
            with_pieces.clone()
        } else if !hung.is_empty() {
            hung
        } else {
            vec![0]
        };
        for at in cards {
            per_card.entry(at).or_default().push(e.id);
        }
    }
    for (at, mut items) in per_card {
        items.sort_by_cached_key(|id| (natural_order::key(name_of(inv, *id)), *id));
        if let Some(list) = own.get_mut(at) {
            list.push(Variation {
                folder,
                label: label.clone(),
                items,
            });
        }
    }
}

/// The words of a card its rows show, lower case, which its title leaves
/// out.
#[derive(Default)]
struct Shown {
    words: Vec<String>,
    /// The words of the piece's own name, as they are compared.
    name: Vec<String>,
}

impl Shown {
    fn has(&self, word: &str) -> bool {
        self.words.iter().any(|w| w == word)
    }

    /// Takes the words out of a title: a part that has no others whole, of
    /// the rest what is not the piece's name too ("Lace Top - Lace").
    fn leave_out(&self, title: &mut [product::TitlePart]) {
        for part in title {
            if !part.words.iter().any(|w| self.has(w)) {
                continue;
            }
            let all = part.words.iter().all(|w| self.has(w));
            let out = |w: &str| self.has(w) && (all || !self.name.iter().any(|n| n == pieces::key(w)));
            part.words.retain(|w| !out(w));
            let left = |text: &str| -> String {
                let keeps = |w: &&str| {
                    let bare: String = w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
                    !bare.is_empty() && !out(&bare)
                };
                // "Stand_AO_priority3"
                let words = text
                    .split_whitespace()
                    .map(|w| w.split('_').filter(keeps).collect::<Vec<_>>().join("_"));
                words.filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
            };
            // "w/make" is two words
            part.text = if all { String::new() } else { left(&part.text) };
            part.full = left(&part.full);
        }
    }
}

/// A card's title: the name of its first version without the store, the
/// values, the noise and the words its rows show (`shown`): "Juna
/// Hairstyle"; "Hat - Juna" for an extra's own card (`piece`). The parts
/// of its product folder's name that add to it follow when `folder` holds
/// that product alone and names it ("Juna Hair - Ginger & Violet"); a
/// version named only after a body or a size takes the folder's name.
fn title_of(item: &Reading, shown: &Shown, piece: bool, folder: Option<&Reading>) -> Option<String> {
    let mut item = Cow::Borrowed(item);
    let shows = |part: &product::TitlePart| part.words.iter().any(|w| shown.has(w));
    if item.title.iter().any(shows) {
        shown.leave_out(&mut item.to_mut().title);
    }
    let own = item.title_text(piece);
    let Some(place) = folder else {
        return own;
    };
    let says = |parts: &[product::TitlePart]| {
        parts
            .iter()
            .filter(|p| !p.store)
            .flat_map(|p| &p.words)
            .any(|w| Word::read(w).piece.is_some() || Word::read(w).telling())
    };
    let Some(mut title) = own.filter(|_| says(&item.title)) else {
        return place.title_text(piece);
    };
    let known: BTreeSet<&str> = item
        .title
        .iter()
        .filter(|p| !p.store)
        .flat_map(|p| p.words.iter().map(String::as_str))
        .collect();
    let store = item.store_words();
    let named: BTreeSet<&str> = place.plain.split(' ').collect();
    if known.is_empty() || !known.iter().all(|w| named.contains(w)) {
        return Some(title);
    }
    for part in &place.title {
        let adds = !part.store
            && !part.piece
            && part.words.iter().any(|w| !Word::read(w).noise())
            && part
                .words
                .iter()
                .all(|w| !known.contains(w.as_str()) && !store.contains(w) && !shown.has(w));
        if adds {
            title.push_str(" - ");
            title.push_str(&part.text);
        }
    }
    Some(title)
}

/// The cards of loose items (each place in `shelves` one folder the user
/// sorts things into): every item is a card of its own, but a HUD or an
/// alpha goes with the piece whose words it says (`Shelf::takers`), and a
/// right half with its left one (`loose_pairs`).
fn shelf_cards(inv: &Inventory, shelves: HashMap<Uuid, Vec<Entry>>, used: &HashMap<Uuid, u32>, titles: &mut Titles, out: &mut Vec<Group>) {
    for (folder, list) in shelves {
        let (mut parts, mut pieces): (Vec<Entry>, Vec<Entry>) = list.into_iter().partition(|e| is_hud(e) || is_alpha(e));
        parts.sort_by_key(|e| e.id);
        pieces.sort_by_key(|e| e.id);
        let pairs = loose_pairs(&pieces);
        let rights: HashSet<usize> = pairs.values().copied().collect();
        let left: Vec<usize> = (0..pieces.len()).filter(|at| !parts.is_empty() && !rights.contains(at)).collect();
        let shelf = Shelf::new(left.iter().map(|at| Loose::of(&pieces[*at].said)).collect());
        let mut hung: BTreeMap<usize, (Vec<&Entry>, Vec<&Entry>)> = BTreeMap::new();
        for at in pairs.keys() {
            hung.entry(*at).or_default();
        }
        for e in &parts {
            for at in shelf.takers(&e.said) {
                let card = hung.entry(left[at]).or_default();
                if is_hud(e) { card.0.push(e) } else { card.1.push(e) }
            }
        }
        rejoin::loose(inv, used, titles, (folder, &pieces, &parts), &rights, &pairs, &mut hung, out);
        for (at, (huds, alphas)) in hung {
            let Some(main) = pieces.get(at) else {
                continue;
            };
            let right = pairs.get(&at).and_then(|right| pieces.get(*right));
            let title = right.and_then(|_| title_of(&titles.of(inv, main.id), &Shown::default(), false, None));
            let card = CardWords::loose(main);
            let fits = vec![fits_of(&main.reading.bodies, &BTreeSet::new())];
            let purposes = |list: &[&Entry]| list.iter().map(|e| card.purpose(&[], &fits, &[], (e, 1))).collect();
            let mut group = Group {
                members: vec![main.id],
                folder: Some(folder),
                title,
                together: right.map(|right| (main.id, vec![right.id])).into_iter().collect(),
                huds: huds.iter().map(|e| e.id).collect(),
                hud_purposes: purposes(&huds),
                alphas: alphas.iter().map(|e| e.id).collect(),
                alpha_purposes: purposes(&alphas),
                covers: card.covers,
                fits,
                ..Group::default()
            };
            group.used = used_of(&group, used);
            out.push(group);
        }
    }
}

/// Whether a name may be the left or the right half of a pair.
fn names_side(name: &str) -> bool {
    name.split(|c: char| !c.is_alphanumeric())
        .any(|w| half_word(&w.to_lowercase(), false).is_some())
}

/// The pairs among loose pieces, the left half to the right one: two of one
/// maker and kind whose names differ by the side alone, the word that says it
/// or else the last letter ("Glove Left L", "Glove L R"). A thing held in one
/// hand, a hair parted to a side and a half that lies there twice are none.
fn loose_pairs(pieces: &[Entry]) -> BTreeMap<usize, usize> {
    let mut halves: HashMap<(Uuid, Kind, String), [Vec<usize>; 2]> = HashMap::new();
    for (at, e) in pieces.iter().enumerate().filter(|(_, e)| !e.reading.held && !e.reading.hair) {
        let words: Vec<&str> = e.reading.plain.split(' ').collect();
        let sides = |written: bool| -> Vec<usize> {
            let says = |at: &usize| half_word(words[*at], false).is_some() && (words[*at].len() > 1) == written;
            (0..words.len()).filter(says).collect()
        };
        let side = match (&sides(true)[..], &sides(false)[..]) {
            ([one], _) => *one,
            // "L & R" are both
            ([], [.., before, last]) if before + 1 == *last && words[*before] != "l" => continue,
            ([], [.., last]) => *last,
            _ => continue,
        };
        let Some(first) = half_word(words[side], false) else {
            continue;
        };
        let rest: Vec<&str> = words.iter().enumerate().map(|(at, w)| if at == side { "" } else { w }).collect();
        halves.entry((e.creator, e.kind, rest.join(" "))).or_default()[usize::from(!first)].push(at);
    }
    let both = |[left, right]: [Vec<usize>; 2]| match (&left[..], &right[..]) {
        ([left], [right]) => Some((*left, *right)),
        _ => None,
    };
    halves.into_values().filter_map(both).collect()
}

pub(super) fn used_of(group: &Group, used: &HashMap<Uuid, u32>) -> BTreeMap<Uuid, u32> {
    items_of(group)
        .into_iter()
        .filter_map(|id| used.get(&id).map(|n| (id, *n)))
        .collect()
}

/// Whether a click on the card of `group` wears the version made for the
/// worn body by itself: the product folder's own choice, else the Studio's
/// switch (on unless the user asked to be asked).
pub fn auto_pick(data: &Data, group: &Group) -> bool {
    group
        .folder
        .and_then(|folder| data.variant_folders.get(&folder).copied())
        .unwrap_or(!data.view.ask_variant)
}

/// The version of `versions` made for the body `body`, read as "Fits my
/// body" reads an item (`fit::item_brands`): the only one that names that
/// body alone, else the only one that names it among others, else the only
/// one that names no body at all. `None` when none or several do (the
/// sizes of one body): the card asks.
pub fn pick(versions: &[ItemInfo], body: Brand) -> Option<Uuid> {
    let brands: Vec<(Uuid, BTreeSet<Brand>)> = versions.iter().map(|v| (v.id, fit::item_brands(v))).collect();
    let naming: Vec<&(Uuid, BTreeSet<Brand>)> = brands.iter().filter(|(_, b)| b.contains(&body)).collect();
    if !naming.is_empty() {
        let alone: Vec<Uuid> = naming.iter().filter(|(_, b)| b.len() == 1).map(|(id, _)| *id).collect();
        let all: Vec<Uuid> = naming.iter().map(|(id, _)| *id).collect();
        return only(&alone).or_else(|| only(&all));
    }
    let plain: Vec<Uuid> = brands.iter().filter(|(_, b)| b.is_empty()).map(|(id, _)| *id).collect();
    only(&plain)
}

/// How the card of `group` starts when it is worn: the version for the
/// worn body when the card may pick it (`auto_pick`: an add-on's shape,
/// then the body's, then the brand; else the body the user picked once for
/// the store, `Data::store_bodies`), a build that picks itself, the size and
/// the other values the saved looks (`inv`'s My Outfits) use most or, failing
/// them, the one worn last marked, the extras that go on with it (in the
/// main piece's size), its HUD when it has only one; `asks` when a body,
/// a size or another choice remains to be made, every time, as the user
/// asked.
pub fn start(inv: &Inventory, data: &Data, group: &Group, body: &Body) -> Start {
    let mut picks: Vec<Option<u16>> = vec![None; group.rows.len()];
    let body_rows: Vec<usize> = group
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == RowKind::Body)
        .map(|(at, _)| at)
        .collect();
    if !body_rows.is_empty()
        && auto_pick(data, group)
        && let Some(own) = body_member(group, &body_rows, body)
            .or_else(|| remembered(inv, data, group))
            .and_then(|m| group.picks.get(m))
    {
        for r in &body_rows {
            if let Some(slot) = picks.get_mut(*r) {
                *slot = own.get(*r).copied();
            }
        }
    }
    let fav = favourite(data, group, &group.members, &group.picks, &picks);
    let mut asks = !body_rows.is_empty() && other_body(group, &body_rows, &picks);
    for (r, row) in group.rows.iter().enumerate() {
        if picks.get(r).copied().flatten().is_some() {
            continue;
        }
        let open = open_values(&group.picks, &picks, r, row.values.len());
        let marked = fav
            .and_then(|m| group.picks.get(m))
            .and_then(|own| own.get(r))
            .copied()
            .filter(|v| open.contains(v));
        let (value, ask) = if let [one] = open[..] {
            (Some(one), false)
        } else if row.kind == RowKind::Body {
            (None, true)
        } else if build_row(row) {
            let default = open.iter().copied().find(|v| {
                row.values
                    .get(usize::from(*v))
                    .and_then(|t| build_word(t))
                    .is_some_and(|t| product::build_default(&t))
            });
            (marked.or(default).or_else(|| open.first().copied()), false)
        } else if head_row(row) && marked.is_some() {
            (marked, false)
        } else if pair_row(row)
            && open
                .first()
                .is_some_and(|v| row.values.get(usize::from(*v)).is_some_and(String::is_empty))
        {
            (marked.or_else(|| open.first().copied()), false)
        } else {
            // the newest release, the last of its row
            let newest = || {
                let named = |v: &&u16| row.values.get(usize::from(**v)).is_some_and(|text| !text.is_empty());
                open.iter().rev().find(named).copied()
            };
            (marked.or_else(|| newest().filter(|_| row.label == product::VERSION)), true)
        };
        if let Some(slot) = picks.get_mut(r) {
            *slot = value;
        }
        asks |= ask;
    }
    let mut extras: Vec<Option<Vec<Option<u16>>>> = Vec::with_capacity(group.extras.len());
    for e in &group.extras {
        if !e.on {
            extras.push(None);
            continue;
        }
        let own = extra_start(data, group, e, &picks);
        asks |= own.iter().any(Option::is_none);
        extras.push(Some(own));
    }
    let mut choice = Choice {
        picks,
        extras,
        follow_huds: true,
        ..Choice::default()
    };
    choice.huds = beside::huds_on(group, &choice, body);
    Start { choice, asks }
}

/// Whether the versions the body rows leave name no body but say a word that
/// none made for a body has ("Top - Zorbax" beside "Top - Reborn"): it may
/// be a body not known here, so the card asks.
fn other_body(group: &Group, body_rows: &[usize], picks: &[Option<u16>]) -> bool {
    let fits = |m: usize| group.fits.get(m).is_some_and(|f| !f.is_empty());
    let left: Vec<usize> = (0..group.members.len())
        .filter(|m| group.picks.get(*m).is_some_and(|own| agrees(own, picks)))
        .collect();
    let made: Vec<usize> = (0..group.members.len()).filter(|m| fits(*m)).collect();
    if made.is_empty() || left.iter().any(|m| fits(*m)) || body_rows.iter().any(|r| picks.get(*r).copied().flatten().is_none()) {
        return false;
    }
    let says = |m: usize, r: usize, row: &Row| {
        let value = group
            .picks
            .get(m)
            .and_then(|own| own.get(r))
            .and_then(|v| row.values.get(usize::from(*v)));
        value.is_some_and(|text| !text.is_empty())
    };
    let own = group
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.kind == RowKind::Choice && row.label.is_empty());
    own.into_iter()
        .any(|(r, row)| left.iter().all(|m| says(*m, r, row)) && made.iter().all(|m| !says(*m, r, row)))
}

/// A row of builds (Rigged / Non-Rigged, Mod): picks itself.
fn build_row(row: &Row) -> bool {
    row.kind == RowKind::Pair
        && row.values.iter().all(|v| v.is_empty() || build_word(v).is_some())
        && row.values.iter().any(|v| !v.is_empty())
}

/// A row of both halves in one piece and as two ("", "Left + Right"): the
/// same worn either way, it picks itself.
fn pair_row(row: &Row) -> bool {
    row.kind == RowKind::Pair && row.values.iter().all(|v| v.is_empty() || v.contains(" + ")) && row.values.iter().any(|v| !v.is_empty())
}

/// The build a value says, alone or behind how the thing moves: "Animated
/// Rigged", "Static No Rig".
fn build_word(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    (0..words.len())
        .filter_map(|at| words.get(at..))
        .map(|tail| tail.concat())
        .find(|tail| product::build_value(tail) || tail.eq_ignore_ascii_case("norig"))
}

/// A row of the mesh heads a layer is made for: picks the one the saved
/// looks use, asks otherwise.
fn head_row(row: &Row) -> bool {
    row.kind == RowKind::Pair && row.values.iter().all(|v| v.is_empty() || product::head_value(v))
}

/// The member for the worn body: the most exact fit (an add-on's shape,
/// then the body's, then the brand alone, then a version that names no
/// body), never a shape the body does not wear; `None` when the best
/// versions differ in the body rows `rows`. On a man's body a version that
/// names the brand alone is none when others are a woman's: it may be hers.
fn body_member(group: &Group, rows: &[usize], body: &Body) -> Option<usize> {
    let brand = body.brand?;
    let hers = |f: &Fit| f.brand == Some(brand) && (f.female || !(f.shape.is_empty() || fit::mens(&f.shape)));
    let women = body.shapes.iter().any(|s| s == fit::MALE) && group.fits.iter().flatten().any(hers);
    let mut best: Option<usize> = None;
    let mut chosen: Vec<usize> = Vec::new();
    for (m, fits) in group.fits.iter().enumerate() {
        // "Omega" beside "Legacy" and "Reborn" may be another body
        let says = |r: &usize| {
            let value = group.picks.get(m).and_then(|own| own.get(*r)).copied();
            value.is_some_and(|v| {
                group
                    .rows
                    .get(*r)
                    .and_then(|row| row.values.get(usize::from(v)))
                    .is_some_and(|t| !t.is_empty())
            })
        };
        let rank = if fits.is_empty() {
            (!rows.iter().any(says)).then_some(body.shapes.len() + 1)
        } else {
            fits.iter()
                .filter(|f| !(women && f.shape.is_empty()))
                .filter_map(|f| beside::wears(f, brand, &body.shapes))
                .min()
        };
        let Some(rank) = rank else {
            continue;
        };
        if best.is_none_or(|b| rank < b) {
            best = Some(rank);
            chosen.clear();
        }
        if best == Some(rank) {
            chosen.push(m);
        }
    }
    let first = *chosen.first()?;
    let body_of = |m: usize| -> Vec<Option<u16>> {
        rows.iter()
            .map(|r| group.picks.get(m).and_then(|own| own.get(*r)).copied())
            .collect()
    };
    let wanted = body_of(first);
    chosen.iter().all(|m| body_of(*m) == wanted).then_some(first)
}

/// The member whose body the user picked once for the card's store.
fn remembered(inv: &Inventory, data: &Data, group: &Group) -> Option<usize> {
    let store = store_of(group, inv)?;
    let wanted = fold(data.store_bodies.get(&store)?);
    (0..group.members.len()).find(|m| {
        let picks: Vec<Option<u16>> = group
            .picks
            .get(*m)
            .map(|own| own.iter().map(|v| Some(*v)).collect())
            .unwrap_or_default();
        body_value(group, &picks).is_some_and(|v| fold(&v) == wanted)
    })
}

fn fold(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The text of the body picked ("Legacy Perky"), as a store's body is
/// remembered (`Change::StoreBody`); `None` while none is picked.
pub fn body_value(group: &Group, picks: &[Option<u16>]) -> Option<String> {
    let (r, row) = group.rows.iter().enumerate().find(|(_, row)| row.kind == RowKind::Body)?;
    let at = picks.get(r).copied().flatten()?;
    row.values.get(usize::from(at)).filter(|text| !text.is_empty()).cloned()
}

/// The store a card's product comes from, as `Data::store_bodies` keeps it:
/// the store in its first version's name ("[kumo]", "Tilo."), lower case,
/// else its creator.
pub fn store_of(group: &Group, inv: &Inventory) -> Option<String> {
    let it = group.members.first().and_then(|id| inv.items.get(id))?;
    let store = product::read(&it.name)
        .store
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let store = match store {
        Some(store) => store,
        None if !it.creator.is_nil() => it.creator.to_string(),
        None => return None,
    };
    Some(clip(&store))
}

fn clip(text: &str) -> String {
    text.chars().take(MAX_STORE_CHARS).collect()
}

/// The version among `members` the saved looks use most, then the one
/// worn last, among those whose values (`table`) agree with `chosen`;
/// `None` when none was ever used.
fn favourite(data: &Data, group: &Group, members: &[Uuid], table: &[Vec<u16>], chosen: &[Option<u16>]) -> Option<usize> {
    let mut best: Option<(usize, (u32, i64))> = None;
    for (m, id) in members.iter().enumerate() {
        if !table.is_empty() && !table.get(m).is_some_and(|own| agrees(own, chosen)) {
            continue;
        }
        let score = (
            group.used.get(id).copied().unwrap_or(0),
            data.items.get(id).and_then(|meta| meta.last_worn).unwrap_or(i64::MIN),
        );
        if score == (0, i64::MIN) {
            continue;
        }
        if best.is_none_or(|(_, known)| score > known) {
            best = Some((m, score));
        }
    }
    best.map(|(m, _)| m)
}

/// Whether a version's values agree with the picks (an unpicked row agrees
/// with anything).
fn agrees(own: &[u16], chosen: &[Option<u16>]) -> bool {
    own.iter().zip(chosen).all(|(v, c)| c.is_none_or(|c| c == *v))
}

/// The value of an extra's row `row` that follows the main piece's row of
/// the same kind and name ("S" for the crown when the hair is "S").
fn follow(group: &Group, main: &[Option<u16>], e: &Extra, row: usize) -> Option<u16> {
    let own = e.rows.get(row)?;
    group.rows.iter().enumerate().find_map(|(r, theirs)| {
        if theirs.kind != own.kind || !theirs.label.eq_ignore_ascii_case(&own.label) {
            return None;
        }
        let text = theirs.values.get(usize::from(main.get(r).copied().flatten()?))?;
        own.values.iter().position(|v| product::same_value(v, text)).map(|at| at as u16)
    })
}

/// How an extra that goes on with the card starts: the main piece's size
/// where it has the same row, the only value left, the one used most (then
/// worn last), the product's own one beside the user's copy.
fn extra_start(data: &Data, group: &Group, e: &Extra, main: &[Option<u16>]) -> Vec<Option<u16>> {
    let mut own: Vec<Option<u16>> = (0..e.rows.len()).map(|r| follow(group, main, e, r)).collect();
    let fav = favourite(data, group, &e.members, &e.picks, &own);
    for (r, row) in e.rows.iter().enumerate() {
        if own.get(r).copied().flatten().is_some() {
            continue;
        }
        let open = open_values(&e.picks, &own, r, row.values.len());
        let marked = fav
            .and_then(|m| e.picks.get(m))
            .and_then(|p| p.get(r))
            .copied()
            .filter(|v| open.contains(v));
        let value = if let [one] = open[..] {
            Some(one)
        } else {
            marked.or_else(|| {
                open.first()
                    .copied()
                    .filter(|v| row.values.get(usize::from(*v)).is_some_and(String::is_empty))
            })
        };
        if let Some(slot) = own.get_mut(r) {
            *slot = value;
        }
    }
    own
}

/// The member whose values are `picks` (every row picked), if there is one.
pub fn version(group: &Group, picks: &[Option<u16>]) -> Option<Uuid> {
    let picks: Vec<u16> = picks.iter().copied().collect::<Option<_>>()?;
    group
        .members
        .iter()
        .zip(&group.picks)
        .find(|(_, own)| **own == picks)
        .map(|(id, _)| *id)
}

/// The version of extra `e` its picks `own` lead to, a row left unpicked
/// taking the main piece's value of the same row (`main`): the crown in
/// the hair's size. `None` while several versions remain.
pub fn extra_version(group: &Group, main: &[Option<u16>], e: &Extra, own: &[Option<u16>]) -> Option<Uuid> {
    let chosen: Vec<Option<u16>> = (0..e.rows.len())
        .map(|r| own.get(r).copied().flatten().or_else(|| follow(group, main, e, r)))
        .collect();
    let fitting: Vec<Uuid> = if e.rows.is_empty() {
        e.members.clone()
    } else {
        e.members
            .iter()
            .zip(&e.picks)
            .filter(|(_, p)| agrees(p, &chosen))
            .map(|(id, _)| *id)
            .collect()
    };
    only(&fitting)
}

/// Which values of row `row` lead to a version once the other rows keep
/// their picks (an unpicked row matches anything): the pick panel greys out
/// the others ("[S]" has no "Boobs+").
pub fn available(group: &Group, picks: &[Option<u16>], row: usize) -> Vec<bool> {
    let Some(values) = group.rows.get(row).map(|r| r.values.len()) else {
        return Vec::new();
    };
    open(&group.picks, picks, row, values)
}

fn open(table: &[Vec<u16>], chosen: &[Option<u16>], row: usize, values: usize) -> Vec<bool> {
    let mut out = vec![false; values];
    for own in table {
        let fits = own
            .iter()
            .enumerate()
            .all(|(r, v)| r == row || chosen.get(r).copied().flatten().is_none_or(|p| p == *v));
        if fits && let Some(slot) = own.get(row).and_then(|v| out.get_mut(usize::from(*v))) {
            *slot = true;
        }
    }
    out
}

fn open_values(table: &[Vec<u16>], chosen: &[Option<u16>], row: usize, values: usize) -> Vec<u16> {
    open(table, chosen, row, values)
        .iter()
        .enumerate()
        .filter(|(_, o)| **o)
        .map(|(v, _)| v as u16)
        .collect()
}

/// Every item one wearing of the card puts on, in the order to wear them:
/// the version (or the variation's pieces), what always goes on with it,
/// the extras turned on with their own HUDs, the HUDs picked or the one for
/// the version, and its alphas on `body` (`beside`). Empty while a row is
/// not picked.
pub fn wear_items(group: &Group, choice: &Choice, body: &Body) -> Vec<Uuid> {
    let mut out: Vec<Uuid> = Vec::new();
    if let Some(var) = choice.variation.and_then(|at| group.variations.get(at)) {
        out.extend(var.items.iter().copied());
    } else {
        let single = group
            .members
            .first()
            .copied()
            .filter(|_| group.rows.is_empty() && group.members.len() == 1);
        let Some(id) = version(group, &choice.picks).or(single) else {
            return Vec::new();
        };
        out.push(id);
        push_together(&mut out, &group.together, id);
        for (e, own) in group.extras.iter().zip(&choice.extras) {
            let Some(own) = own else {
                continue;
            };
            let Some(v) = extra_version(group, &choice.picks, e, own) else {
                continue;
            };
            out.push(v);
            push_together(&mut out, &e.together, v);
            if let [hud] = e.huds[..] {
                out.push(hud);
            } else {
                out.extend(e.huds.iter().copied().filter(|h| choice.huds.contains(h)));
            }
            if let Some((drawn, _)) = drawn_alphas::worn_with(&e.drawn, &e.rows, body) {
                out.extend(drawn);
            }
        }
        let member = group.members.iter().position(|m| *m == id);
        out.extend(beside::huds_on(group, choice, body));
        out.extend(beside::alphas_for(group, member, body));
    }
    let mut seen: HashSet<Uuid> = HashSet::new();
    out.retain(|id| seen.insert(*id));
    out
}

fn push_together(out: &mut Vec<Uuid>, together: &[(Uuid, Vec<Uuid>)], id: Uuid) {
    if let Some((_, with)) = together.iter().find(|(m, _)| *m == id) {
        out.extend(with.iter().copied());
    }
}

fn only(ids: &[Uuid]) -> Option<Uuid> {
    match ids {
        [one] => Some(*one),
        _ => None,
    }
}

/// A change of the cards of versions, kept in the Studio's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// "Group these": the items (every version of the groups they show
    /// included, as the window sends them) become one card.
    Group(Vec<Uuid>),
    /// "Ungroup": each of these items a card of its own again, for good
    /// (`items_of` lists every item of a card).
    Ungroup(Vec<Uuid>),
    /// A product folder's own choice of wearing the version for the body by
    /// itself; `None` follows the Studio's switch again.
    Folder(Uuid, Option<bool>),
    /// The Studio's switch: a card wears the version for the body by itself
    /// (on), or asks (off).
    Auto(bool),
    /// Versions grouped into one card at all.
    Grouping(bool),
    /// The body picked on a card whose body the worn body did not settle,
    /// for its store (`store_of`, `body_value`): the store's cards start on
    /// it (`start`). An empty value forgets it.
    StoreBody(String, String),
}

impl Change {
    pub fn apply(self, d: &mut Data) {
        match self {
            Change::Group(ids) => group(d, &ids),
            Change::Ungroup(ids) => ungroup(d, &ids),
            Change::Folder(folder, choice) => set_folder(d, folder, choice),
            Change::Auto(on) => d.view.ask_variant = !on,
            Change::Grouping(on) => d.view.separate_variants = !on,
            Change::StoreBody(store, value) => store_body(d, &store, &value),
        }
    }
}

/// Makes `ids` one group by hand: out of the groups made before, no longer
/// kept apart.
pub fn group(d: &mut Data, ids: &[Uuid]) {
    let mut members: Vec<Uuid> = Vec::new();
    for id in ids {
        if !id.is_nil() && !members.contains(id) {
            members.push(*id);
        }
    }
    members.truncate(MAX_VERSIONS);
    if members.len() < 2 {
        return;
    }
    leave_groups(d, &members);
    for id in &members {
        d.variant_split.remove(id);
    }
    d.variant_groups.push(members);
    bound(d);
}

/// Takes `ids` out of every group: out of those made by hand, and kept
/// apart from those the names make.
pub fn ungroup(d: &mut Data, ids: &[Uuid]) {
    leave_groups(d, ids);
    d.variant_split.extend(ids.iter().copied().filter(|id| !id.is_nil()));
    bound(d);
}

fn leave_groups(d: &mut Data, ids: &[Uuid]) {
    for hand in &mut d.variant_groups {
        hand.retain(|id| !ids.contains(id));
    }
    d.variant_groups.retain(|hand| hand.len() >= 2);
}

fn set_folder(d: &mut Data, folder: Uuid, choice: Option<bool>) {
    match choice {
        Some(on) if !folder.is_nil() => {
            d.variant_folders.insert(folder, on);
        }
        _ => {
            d.variant_folders.remove(&folder);
        }
    }
    bound(d);
}

fn store_body(d: &mut Data, store: &str, value: &str) {
    let store = clip(&store.trim().to_lowercase());
    let value = clip(value.trim());
    if store.is_empty() {
        return;
    }
    if value.is_empty() {
        d.store_bodies.remove(&store);
    } else {
        d.store_bodies.insert(store, value);
    }
    bound(d);
}

/// Keeps what the file holds of the versions within its limits, the oldest
/// groups made by hand first.
fn bound(d: &mut Data) {
    let excess = d.variant_groups.len().saturating_sub(MAX_MANUAL);
    d.variant_groups.drain(..excess);
    while d.variant_split.len() > MAX_SPLIT {
        d.variant_split.pop_last();
    }
    while d.variant_folders.len() > MAX_FOLDERS {
        d.variant_folders.pop_last();
    }
    while d.store_bodies.len() > MAX_STORE_BODIES {
        d.store_bodies.pop_last();
    }
}

/// Brings what a file holds of the versions within the limits, whatever
/// wrote it (`Data::sanitize`): nil ids out, an item in one group made by
/// hand only, groups of one dropped, stores and bodies clipped, empty ones
/// dropped.
pub fn sanitize(d: &mut Data) {
    let mut seen: HashSet<Uuid> = HashSet::new();
    for hand in &mut d.variant_groups {
        hand.retain(|id| !id.is_nil() && seen.insert(*id));
        hand.truncate(MAX_VERSIONS);
    }
    d.variant_groups.retain(|hand| hand.len() >= 2);
    d.variant_split.remove(&Uuid::nil());
    d.variant_folders.remove(&Uuid::nil());
    let bodies = std::mem::take(&mut d.store_bodies);
    for (store, value) in bodies {
        let (store, value) = (clip(&store.trim().to_lowercase()), clip(value.trim()));
        if !store.is_empty() && !value.is_empty() {
            d.store_bodies.insert(store, value);
        }
    }
    bound(d);
}

#[cfg(test)]
mod tests {
    use super::super::ItemMeta;
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::InvFolder;

    const AT_TEXTURE: i32 = 0;
    const AT_LANDMARK: i32 = 3;
    const AT_NOTECARD: i32 = 7;
    const FT_OUTFIT: i32 = 47;
    const MAKER: u128 = 900;
    const OTHER_MAKER: u128 = 901;
    /// The saved point of an object worn as a HUD (`is_hud_point`).
    const HUD: u32 = 33;
    /// The saved point of an object worn on the body (the skull).
    const WORN: u32 = 2;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32, name: &str) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: name.into(),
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

    /// `flags`: the wearable type of clothing, the saved point of an object.
    fn made_by(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, flags: u32, creator: u128) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type,
                flags,
                creator: id(creator),
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, flags: u32) {
        made_by(inv, n, parent, name, asset_type, flags, MAKER);
    }

    /// When item `n` came into the inventory: a copy unpacked later is newer.
    fn made_at(inv: &mut Inventory, n: u128, created: i64) {
        if let Some(it) = inv.items.get_mut(&id(n)) {
            it.created_at = created;
        }
    }

    /// A saved look's link `n` in folder `parent` to item `target`.
    fn link(inv: &mut Inventory, n: u128, parent: u128, target: u128) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                asset_type: AT_LINK,
                asset_id: id(target),
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    /// The inventory's root (1), Clothing (2), Trash (3), My Outfits (4).
    fn inventory() -> Inventory {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, 5, "Clothing");
        folder(&mut inv, 3, 1, FT_TRASH, "Trash");
        folder(&mut inv, 4, 1, FT_MY_OUTFITS, "My Outfits");
        inv
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
    }

    fn members(groups: &Groups, n: u128) -> Vec<Uuid> {
        groups.of(id(n)).map(|g| g.members.clone()).unwrap_or_default()
    }

    fn groups(inv: &Inventory, data: &Data) -> Groups {
        find(inv, data, &mut Stems::new())
    }

    fn row(label: &str, kind: RowKind, values: &[&str]) -> Row {
        Row {
            label: label.into(),
            kind,
            values: values.iter().map(|v| (*v).to_string()).collect(),
        }
    }

    fn wearing(brand: Option<Brand>, shapes: &[&str]) -> Body {
        Body {
            brand,
            shapes: shapes.iter().map(|s| (*s).to_string()).collect(),
            heads: Vec::new(),
        }
    }

    fn info(n: u128, name: &str, folders: &[&str]) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type: AT_OBJECT,
            flags_type: 7,
            copy: true,
            folders: folders.iter().map(|f| (*f).to_string()).collect(),
        }
    }

    #[test]
    fn a_folder_named_for_one_body_size_or_build_lends_it_to_its_items() {
        for name in ["Maitreya", "Legacy Perky", "eBody Curvy", "Maitreya Body", "LEG", "XS", "Rigged"] {
            assert!(marker(name), "{name}");
        }
        for name in ["Red", "HUD", "Alpha", "01", "Body", "Kira Boots"] {
            assert!(!marker(name), "{name}");
        }
    }

    #[test]
    fn the_body_and_size_versions_of_one_product_are_one_card() {
        let mut inv = inventory();
        // one subfolder per body under the product's folder
        folder(&mut inv, 10, 1, -1, "Kira Boots");
        folder(&mut inv, 11, 10, -1, "Maitreya");
        folder(&mut inv, 12, 10, -1, "Legacy Perky");
        folder(&mut inv, 13, 10, -1, "eBody Curvy");
        folder(&mut inv, 14, 10, -1, "HUD");
        item(&mut inv, 20, 11, "Kira Boots", AT_OBJECT, 7);
        item(&mut inv, 21, 12, "Kira Boots", AT_OBJECT, 7);
        item(&mut inv, 22, 13, "Kira Boots", AT_OBJECT, 0);
        item(&mut inv, 23, 14, "Kira Boots HUD", AT_OBJECT, HUD);
        item(&mut inv, 24, 11, "Kira Boots Alpha", AT_CLOTHING, u32::from(wt::ALPHA));
        item(&mut inv, 25, 12, "Kira Boots Alpha", AT_CLOTHING, u32::from(wt::ALPHA));
        // the versions side by side in one folder, named apart
        folder(&mut inv, 30, 2, -1, "Silk Top");
        item(&mut inv, 31, 30, "Silk Top - Maitreya", AT_OBJECT, 6);
        item(&mut inv, 32, 30, "Silk Top [Legacy]", AT_OBJECT, 6);
        item(&mut inv, 33, 30, "Silk Top (Reborn) XS", AT_OBJECT, 6);
        item(&mut inv, 34, 30, "Silk Top (Reborn) S", AT_OBJECT, 0);
        item(&mut inv, 35, 30, "Silk Skirt - Maitreya", AT_OBJECT, 1);
        // a product among others in a folder the user sorted them into
        folder(&mut inv, 40, 1, -1, "Shoes");
        folder(&mut inv, 41, 40, -1, "Lina Heels");
        folder(&mut inv, 42, 40, -1, "Mara Boots");
        item(&mut inv, 43, 41, "Lina Heels Maitreya", AT_OBJECT, 7);
        item(&mut inv, 44, 41, "Lina Heels Legacy", AT_OBJECT, 7);
        item(&mut inv, 45, 42, "Mara Boots", AT_OBJECT, 7);
        let found = groups(&inv, &Data::default());
        let boots = found.of(id(20)).expect("the boots");
        assert_eq!(boots.members, ids(&[20, 21, 22]));
        assert_eq!(boots.folder, Some(id(10)), "the product's folder");
        assert_eq!(
            boots.rows,
            vec![row("", RowKind::Body, &["Legacy Perky", "Maitreya", "Reborn Curvy"])],
            "one name for a body, however its folder calls it"
        );
        assert_eq!(boots.picks, vec![vec![1], vec![0], vec![2]]);
        assert_eq!(boots.huds, ids(&[23]), "the HUD in a folder of its own goes with the boots");
        assert_eq!(boots.alphas, ids(&[24, 25]), "an alpha per body");
        assert_eq!(found.of(id(23)), None, "the HUD is no version");
        assert_eq!(found.of(id(24)), None);
        assert_eq!(found.card_of(id(23)), Some(boots));
        assert!(found.hidden(id(23)) && found.hidden(id(24)));
        assert!(!found.hidden(id(20)), "the wardrobe shows the card by a version");
        let top = found.of(id(31)).expect("the top");
        assert_eq!(top.members, ids(&[34, 33, 31, 32]), "by name");
        assert_eq!(top.folder, Some(id(30)));
        assert_eq!(
            top.rows,
            vec![
                row("", RowKind::Body, &["Legacy", "Maitreya", "Reborn"]),
                row("Size", RowKind::Size, &["", "XS", "S"]),
            ]
        );
        assert_eq!(top.picks, vec![vec![2, 2], vec![2, 1], vec![1, 0], vec![0, 0]]);
        assert_eq!(found.of(id(35)), None, "the skirt is another piece");
        assert_eq!(found.count(id(21)), 3);
        assert_eq!(found.count(id(35)), 1);
        assert_eq!(members(&found, 43), ids(&[44, 43]));
        assert_eq!(found.of(id(44)).and_then(|g| g.folder), Some(id(41)), "the product's own folder");
        assert_eq!(found.all().len(), 3);
        // "Ungroup" takes every item of the card apart
        let mut data = Data::default();
        Change::Ungroup(items_of(boots)).apply(&mut data);
        let apart = groups(&inv, &data);
        assert_eq!(apart.of(id(20)), None);
        assert_eq!(apart.card_of(id(23)), None);
        assert_eq!(apart.count(id(31)), 4, "the other cards stay");
    }

    #[test]
    fn two_different_products_never_share_a_card() {
        let mut inv = inventory();
        // two stores' sneakers in a folder the user sorted them into
        folder(&mut inv, 10, 1, -1, "Shoes");
        made_by(&mut inv, 20, 10, "[A] Sneakers - Maitreya", AT_OBJECT, 7, MAKER);
        made_by(&mut inv, 21, 10, "[B] Sneakers - Legacy", AT_OBJECT, 7, OTHER_MAKER);
        // colours in folders of their own: two cards, not one
        folder(&mut inv, 30, 1, -1, "Kira Top");
        folder(&mut inv, 31, 30, -1, "Red");
        folder(&mut inv, 32, 30, -1, "Blue");
        item(&mut inv, 33, 31, "Kira Top", AT_OBJECT, 6);
        item(&mut inv, 34, 32, "Kira Top", AT_OBJECT, 6);
        // the same name as clothing and as an object
        folder(&mut inv, 40, 1, -1, "Lina");
        folder(&mut inv, 41, 40, -1, "Maitreya");
        folder(&mut inv, 42, 40, -1, "Legacy");
        item(&mut inv, 43, 41, "Lina Shirt", AT_CLOTHING, u32::from(wt::SHIRT));
        item(&mut inv, 44, 42, "Lina Shirt", AT_OBJECT, 6);
        // a letter that is no size, and items that name only their body
        folder(&mut inv, 50, 1, -1, "Mona");
        item(&mut inv, 51, 50, "Mona Top M", AT_OBJECT, 6);
        item(&mut inv, 52, 50, "Mona Top L", AT_OBJECT, 6);
        item(&mut inv, 53, 50, "Mona Top E", AT_OBJECT, 6);
        item(&mut inv, 54, 50, "Maitreya", AT_OBJECT, 1);
        item(&mut inv, 55, 50, "Legacy", AT_OBJECT, 1);
        // loose in a system folder, in the Trash, a link
        item(&mut inv, 60, 2, "Boots Maitreya", AT_OBJECT, 7);
        item(&mut inv, 61, 2, "Boots Legacy", AT_OBJECT, 7);
        folder(&mut inv, 70, 3, -1, "Old Boots");
        item(&mut inv, 71, 70, "Old Boots Maitreya", AT_OBJECT, 7);
        item(&mut inv, 72, 70, "Old Boots Legacy", AT_OBJECT, 7);
        made_by(&mut inv, 56, 50, "Mona Top XS", AT_LINK, 0, MAKER);
        let found = groups(&inv, &Data::default());
        for n in [20, 21, 33, 34, 43, 44, 56, 60, 61, 71, 72] {
            assert_eq!(found.of(id(n)), None, "item {n}");
            assert_eq!(found.card_of(id(n)), None, "item {n}");
        }
        let top = found.of(id(51)).expect("the top");
        assert_eq!(top.members, ids(&[53, 52, 51]));
        assert_eq!(
            top.rows,
            vec![row("Size", RowKind::Size, &["", "M", "L"]), row("", RowKind::Choice, &["", "E"])],
            "sizes M and L, not E"
        );
        assert_eq!(members(&found, 54), ids(&[55, 54]), "the folder names them, not a top");
    }

    #[test]
    fn a_collection_of_many_items_under_one_name_is_no_set_of_versions() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Fatpack");
        for n in 0..=MAX_VERSIONS as u128 {
            item(&mut inv, 100 + n, 10, "Plain Tee", AT_OBJECT, 6);
        }
        assert!(groups(&inv, &Data::default()).is_empty());
    }

    #[test]
    fn a_group_made_by_hand_and_one_broken_up() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Bella Hair");
        item(&mut inv, 11, 10, "Bella Hair Rigged", AT_OBJECT, 2);
        item(&mut inv, 12, 10, "Bella Hair Unrigged", AT_OBJECT, 2);
        folder(&mut inv, 20, 1, -1, "Cora Hair");
        item(&mut inv, 21, 20, "Cora Hair", AT_OBJECT, 2);
        folder(&mut inv, 30, 1, -1, "Dina Hair");
        item(&mut inv, 31, 30, "Dina Hair Blonde", AT_OBJECT, 2);
        let mut data = Data::default();
        assert_eq!(members(&groups(&inv, &data), 11), ids(&[11, 12]), "found from the names");
        // the found group broken up: kept apart for good
        Change::Ungroup(ids(&[11, 12])).apply(&mut data);
        assert!(groups(&inv, &data).is_empty());
        assert_eq!(data.variant_split, ids(&[11, 12]).into_iter().collect::<BTreeSet<_>>());
        // grouped by hand, across products and names
        Change::Group(ids(&[21, 31, 11, 21])).apply(&mut data);
        let found = groups(&inv, &data);
        let hand = found.of(id(31)).expect("by hand");
        assert_eq!(hand.members, ids(&[11, 21, 31]));
        assert_eq!(hand.folder, Some(id(10)), "the product of its first version");
        assert_eq!(found.of(id(12)), None, "still kept apart");
        assert!(!data.variant_split.contains(&id(11)), "grouped again by hand");
        // a new group by hand takes its items out of the older one
        Change::Group(ids(&[11, 12])).apply(&mut data);
        assert_eq!(data.variant_groups, vec![ids(&[21, 31]), ids(&[11, 12])]);
        Change::Ungroup(ids(&[21])).apply(&mut data);
        assert_eq!(data.variant_groups, vec![ids(&[11, 12])], "a group of one is no group");
        // a group by hand naming an item that is gone keeps the others
        data.variant_groups.push(ids(&[21, 99, 31]));
        let found = groups(&inv, &data);
        assert_eq!(members(&found, 21), ids(&[21, 31]));
        assert_eq!(members(&found, 11), ids(&[11, 12]));
    }

    #[test]
    fn the_version_made_for_the_worn_body() {
        let maitreya = info(1, "Kira Boots - Maitreya", &[]);
        let legacy = info(2, "Kira Boots - Legacy", &[]);
        let both = info(3, "Kira Boots (Maitreya, Legacy)", &[]);
        let plain = info(4, "Kira Boots", &[]);
        let in_folder = info(5, "Kira Boots", &["Reborn", "Kira Boots"]);
        let all = [maitreya, legacy.clone(), both.clone(), plain.clone(), in_folder.clone()];
        assert_eq!(pick(&all, Brand::Maitreya), Some(id(1)), "its body alone first");
        assert_eq!(pick(&all, Brand::Legacy), Some(id(2)));
        assert_eq!(pick(&all, Brand::Reborn), Some(id(5)), "the body its folder names");
        assert_eq!(pick(&all, Brand::Kupra), Some(id(4)), "else the one made for no body");
        assert_eq!(pick(&[legacy.clone(), both], Brand::Maitreya), Some(id(3)));
        let sizes = [
            info(6, "Kira Boots Maitreya XS", &[]),
            info(7, "Kira Boots Maitreya S", &[]),
            legacy.clone(),
        ];
        assert_eq!(pick(&sizes, Brand::Maitreya), None, "two sizes for that body: the card asks");
        assert_eq!(pick(&[legacy, in_folder], Brand::Kupra), None, "none fits");
        assert_eq!(pick(&[plain, info(8, "Kira Boots", &[])], Brand::Kupra), None, "two fit as well");
    }

    #[test]
    fn a_product_folder_can_choose_otherwise_than_the_studio() {
        let group = Group {
            members: ids(&[1, 2]),
            folder: Some(id(10)),
            ..Group::default()
        };
        let loose = Group {
            folder: None,
            ..group.clone()
        };
        let mut data = Data::default();
        assert!(auto_pick(&data, &group), "on by default");
        Change::Auto(false).apply(&mut data);
        assert!(data.view.ask_variant);
        assert!(!auto_pick(&data, &group));
        assert!(!auto_pick(&data, &loose));
        Change::Folder(id(10), Some(true)).apply(&mut data);
        assert!(auto_pick(&data, &group), "the folder's own choice wins");
        assert!(!auto_pick(&data, &loose));
        Change::Auto(true).apply(&mut data);
        Change::Folder(id(10), Some(false)).apply(&mut data);
        assert!(!auto_pick(&data, &group), "off for a hair whose versions are styles");
        Change::Folder(id(10), None).apply(&mut data);
        assert!(auto_pick(&data, &group), "the Studio's switch again");
        assert!(data.variant_folders.is_empty());
        Change::Grouping(false).apply(&mut data);
        assert!(data.view.separate_variants);
    }

    #[test]
    fn a_body_in_brackets_its_shape_and_the_body_remembered_for_a_store() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "{Luma} Vela Dress");
        folder(&mut inv, 11, 10, -1, "BLUE");
        folder(&mut inv, 12, 10, -1, "RED");
        item(&mut inv, 20, 11, "{Luma} Vela Dress - BLUE (Legacy)", AT_OBJECT, 6);
        item(&mut inv, 21, 11, "{Luma} Vela Dress - BLUE (LegacyPerky)", AT_OBJECT, 6);
        item(
            &mut inv,
            22,
            11,
            "{Luma} Vela Dress - ALPHA (Legacy/LPerky)",
            AT_CLOTHING,
            u32::from(wt::ALPHA),
        );
        item(&mut inv, 23, 11, "{Luma} Vela Dress - HUD", AT_OBJECT, HUD);
        item(&mut inv, 30, 12, "{Luma} Vela Dress - RED (Legacy)", AT_OBJECT, 6);
        item(&mut inv, 31, 12, "{Luma} Vela Dress - RED (LegacyPerky)", AT_OBJECT, 6);
        let mut data = Data::default();
        let found = groups(&inv, &data);
        let blue = found.of(id(20)).expect("blue");
        assert_eq!(blue.members, ids(&[20, 21]));
        assert_eq!(blue.title.as_deref(), Some("Vela Dress - BLUE"));
        assert_eq!(blue.rows, vec![row("", RowKind::Body, &["Legacy", "Legacy Perky"])]);
        assert_eq!(blue.huds, ids(&[23]));
        assert_eq!(blue.alphas, ids(&[22]));
        let red = found.of(id(30)).expect("red: a card of its own");
        assert_eq!(red.members, ids(&[30, 31]));
        assert_eq!(red.title.as_deref(), Some("Vela Dress - RED"));
        // an add-on's shape first, never a shape the body does not wear
        let perky = wearing(Some(Brand::Legacy), &["perky"]);
        let s = start(&inv, &data, blue, &perky);
        assert_eq!(s.choice.picks, vec![Some(1)]);
        assert!(!s.asks);
        assert_eq!(s.choice.huds, ids(&[23]), "its only HUD goes on with it");
        assert_eq!(wear_items(blue, &s.choice, &perky), ids(&[21, 23, 22]));
        let plain = wearing(Some(Brand::Legacy), &[]);
        let s = start(&inv, &data, blue, &plain);
        assert_eq!(s.choice.picks, vec![Some(0)]);
        assert_eq!(wear_items(blue, &s.choice, &plain), ids(&[20, 23, 22]));
        // a body the product does not fit: the user picks, once per store
        let other = wearing(Some(Brand::Maitreya), &[]);
        assert!(start(&inv, &data, blue, &other).asks);
        let store = store_of(blue, &inv).expect("the store");
        assert_eq!(store, "luma");
        let value = body_value(blue, &[Some(1)]).expect("a body");
        assert_eq!(value, "Legacy Perky");
        Change::StoreBody(store, value).apply(&mut data);
        let s = start(&inv, &data, blue, &other);
        assert_eq!(s.choice.picks, vec![Some(1)], "the body picked for the store");
        assert!(!s.asks);
        Change::Auto(false).apply(&mut data);
        assert!(start(&inv, &data, blue, &plain).asks, "the user asked to be asked");
    }

    #[test]
    fn several_pieces_in_one_pack_each_with_its_hud() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "{Corvid} Tessa");
        item(&mut inv, 20, 10, "{Corvid}Tessa Top ~ Legacy", AT_OBJECT, 6);
        item(&mut inv, 21, 10, "{Corvid}Tessa Top ~ Maitreya", AT_OBJECT, 6);
        item(&mut inv, 22, 10, "{Corvid}Tessa Skirt ~ Legacy", AT_OBJECT, 6);
        item(&mut inv, 23, 10, "{Corvid}Tessa Skirt ~ Legacy ~ Bulge S", AT_OBJECT, 6);
        item(&mut inv, 24, 10, "{Corvid}Tessa Skirt ~ Legacy ~ Bulge M", AT_OBJECT, 6);
        item(&mut inv, 25, 10, "{Corvid}Tessa Top HUD", AT_OBJECT, HUD);
        item(&mut inv, 26, 10, "{Corvid}Tessa Skirt HUD", AT_OBJECT, HUD);
        let found = groups(&inv, &Data::default());
        let top = found.of(id(20)).expect("the top");
        assert_eq!(top.members, ids(&[20, 21]));
        assert_eq!(top.rows, vec![row("", RowKind::Body, &["Legacy", "Maitreya"])]);
        assert_eq!(top.huds, ids(&[25]));
        assert_eq!(top.title.as_deref(), Some("Tessa Top"));
        let skirt = found.of(id(22)).expect("the skirt");
        assert_eq!(skirt.members, ids(&[22, 24, 23]));
        assert_eq!(
            skirt.rows,
            vec![row("Bulge", RowKind::Size, &["", "S", "M"])],
            "one body: no body row"
        );
        assert_eq!(skirt.picks, vec![vec![0], vec![2], vec![1]]);
        assert_eq!(skirt.huds, ids(&[26]));
        assert_eq!(skirt.title.as_deref(), Some("Tessa Skirt"));
        assert_eq!(found.card_of(id(25)), Some(top));
        assert_eq!(found.card_of(id(26)), Some(skirt));
    }

    #[test]
    fn label_rows_bangs_on_and_a_tie_off_with_its_own_hud() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Mira. Delight");
        item(&mut inv, 20, 10, "Mira. / Delight / Size 1 / Boobs -", AT_OBJECT, WORN);
        item(&mut inv, 21, 10, "Mira. / Delight / Size 1 / Boobs ++", AT_OBJECT, WORN);
        item(&mut inv, 22, 10, "Mira. / Delight / Size 2 / Boobs -", AT_OBJECT, WORN);
        item(&mut inv, 23, 10, "Mira. / Delight / Size 2 / Boobs ++", AT_OBJECT, WORN);
        item(&mut inv, 24, 10, "Mira. / Delight / Bangs / Click to Resize", AT_OBJECT, WORN);
        item(&mut inv, 25, 10, "Mira. / Delight / Tie", AT_OBJECT, WORN);
        item(&mut inv, 26, 10, "Mira. / Delight / Tie / HUD", AT_OBJECT, HUD);
        item(&mut inv, 27, 10, "Mira. / Delight / Essencial HUD", AT_OBJECT, HUD);
        item(&mut inv, 28, 10, "Mira. / Delight / Landmark", AT_LANDMARK, 0);
        item(&mut inv, 29, 10, "Mira. / Delight / READ ME", AT_NOTECARD, 0);
        item(&mut inv, 19, 10, "Mira. / Delight / Ad", AT_TEXTURE, 0);
        let data = Data::default();
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the hair");
        assert_eq!(g.members, ids(&[21, 20, 23, 22]));
        assert_eq!(g.title.as_deref(), Some("Delight"));
        assert_eq!(
            g.rows,
            vec![row("Size", RowKind::Size, &["1", "2"]), row("Chest", RowKind::Choice, &["-", "++"])]
        );
        assert_eq!(g.picks, vec![vec![0, 1], vec![0, 0], vec![1, 1], vec![1, 0]]);
        let bangs = Extra {
            label: "Bangs".into(),
            on: true,
            members: ids(&[24]),
            ..Extra::default()
        };
        let tie = Extra {
            label: "Tie".into(),
            members: ids(&[25]),
            huds: ids(&[26]),
            ..Extra::default()
        };
        assert_eq!(g.extras, vec![bangs, tie]);
        assert_eq!(g.huds, ids(&[27]));
        for n in [24, 25, 26, 27] {
            assert!(found.hidden(id(n)), "item {n}");
            assert_eq!(found.card_of(id(n)), Some(g), "item {n}");
        }
        for n in [19, 28, 29] {
            assert_eq!(found.card_of(id(n)), None, "item {n} is no piece");
        }
        let s = start(&inv, &data, g, &wearing(Some(Brand::Legacy), &[]));
        assert_eq!(s.choice.picks, vec![None, None]);
        assert_eq!(s.choice.extras, vec![Some(Vec::new()), None], "bangs on, the tie off");
        assert_eq!(s.choice.huds, ids(&[27]));
        assert!(s.asks);
        assert_eq!(available(g, &[Some(0), None], 1), vec![true, true]);
        let mut choice = Choice {
            picks: vec![Some(1), Some(1)],
            ..s.choice
        };
        assert_eq!(wear_items(g, &choice, &Body::default()), ids(&[23, 24, 27]));
        choice.extras = vec![Some(Vec::new()), Some(Vec::new())];
        assert_eq!(
            wear_items(g, &choice, &Body::default()),
            ids(&[23, 24, 25, 26, 27]),
            "the tie with its HUD"
        );
    }

    #[test]
    fn a_hat_in_the_hairs_sizes_is_off_and_also_a_card_of_its_own() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Kovo - Ilse");
        for (n, size) in [(20, "1"), (21, "2"), (22, "5 Male")] {
            item(&mut inv, n, 10, &format!("Kovo - Hair - Ilse (Size {size})"), AT_OBJECT, WORN);
            item(&mut inv, n + 3, 10, &format!("Kovo - Hat - Ilse (Size {size})"), AT_OBJECT, WORN);
        }
        item(&mut inv, 26, 10, "Kovo - Hat - Ilse (Resize)", AT_OBJECT, WORN);
        item(&mut inv, 27, 10, "Kovo - Ilse - HUD", AT_OBJECT, HUD);
        let data = Data::default();
        let found = groups(&inv, &data);
        let hair = found.of(id(20)).expect("the hair");
        assert_eq!(hair.members, ids(&[20, 21, 22]));
        assert_eq!(hair.title.as_deref(), Some("Hair - Ilse"));
        assert_eq!(hair.rows, vec![row("Size", RowKind::Size, &["1", "2", "5 Male"])]);
        assert_eq!(hair.huds, ids(&[27]));
        assert_eq!(hair.extras.len(), 1);
        let hat = &hair.extras[0];
        assert_eq!((hat.label.as_str(), hat.on, hat.alone), ("Hat", false, true));
        assert_eq!(hat.members, ids(&[26, 23, 24, 25]));
        assert_eq!(hat.rows, vec![row("Size", RowKind::Size, &["1", "2", "5 Male", "Resize"])]);
        assert_eq!(hat.picks, vec![vec![3], vec![0], vec![1], vec![2]]);
        let alone = found.of(id(23)).expect("the hat's own card");
        assert!(alone.alone);
        assert_eq!(alone.title.as_deref(), Some("Hat - Ilse"));
        assert_eq!(alone.members, hat.members);
        assert_eq!(found.all().len(), 2);
        assert_eq!(found.card_of(id(23)), Some(hair), "the hair's card counts the hat");
        assert!(!found.hidden(id(23)), "shown among the accessories too");
        assert!(found.hidden(id(27)));
        let s = start(&inv, &data, hair, &Body::default());
        assert_eq!(s.choice.extras, vec![None], "a hat stays off");
        assert!(s.asks);
        let choice = Choice {
            picks: vec![Some(1)],
            extras: vec![Some(vec![None])],
            huds: ids(&[27]),
            ..Choice::default()
        };
        assert_eq!(
            wear_items(hair, &choice, &Body::default()),
            ids(&[21, 24, 27]),
            "the hat in the hair's size"
        );
    }

    /// A pouch unpacked twice into a sorting folder, the first copy of its
    /// full rigged version worn in a saved look when `look`.
    fn pouch(look: bool) -> Inventory {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "#accessories");
        let versions = ["(Full) (Rigged)", "(Full) (Non-Rigged)", "(Empty) (Rigged)", "(Empty) (Non-Rigged)"];
        for (copy, base, created) in [(11, 20, 100), (12, 30, 200)] {
            folder(&mut inv, copy, 10, -1, "Honey Bee. T-Bar Pouch - White");
            for (n, version) in (base..).zip(versions) {
                item(
                    &mut inv,
                    n,
                    copy,
                    &format!("Honey Bee. T-Bar Pouch - White {version}"),
                    AT_OBJECT,
                    WORN,
                );
                made_at(&mut inv, n, created);
            }
            item(&mut inv, base + 4, copy, "Honey Bee. T-Bar Pouch - HUD (Upd.)", AT_OBJECT, HUD);
            made_at(&mut inv, base + 4, created);
        }
        if look {
            folder(&mut inv, 40, 4, FT_OUTFIT, "Weekend");
            link(&mut inv, 41, 40, 20);
        }
        inv
    }

    #[test]
    fn a_product_unpacked_twice_is_one_card_and_word_pairs_make_rows() {
        let data = Data::default();
        let inv = pouch(true);
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the pouch");
        assert_eq!(g.members, ids(&[33, 32, 31, 20]), "the copy a look wears, else the newest");
        assert_eq!(
            g.rows,
            vec![
                row("", RowKind::Pair, &["Empty", "Full"]),
                row("", RowKind::Pair, &["Non-Rigged", "Rigged"]),
            ]
        );
        assert_eq!(g.picks, vec![vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]]);
        assert_eq!(
            g.copies,
            vec![
                (id(20), ids(&[30])),
                (id(31), ids(&[21])),
                (id(32), ids(&[22])),
                (id(33), ids(&[23])),
                (id(34), ids(&[24])),
            ]
        );
        assert_eq!(g.huds, ids(&[34]));
        assert_eq!(g.folder, Some(id(11)));
        assert_eq!(g.title.as_deref(), Some("T-Bar Pouch - White"));
        assert_eq!(found.all().len(), 1);
        assert_eq!(found.of(id(30)), None);
        assert_eq!(found.card_of(id(30)), Some(g));
        assert!(found.hidden(id(30)) && found.hidden(id(24)));
        let s = start(&inv, &data, g, &Body::default());
        assert_eq!(
            s.choice.picks,
            vec![Some(1), Some(1)],
            "the look's version marked, the build picked"
        );
        assert!(s.asks, "full or empty is the user's choice");
        assert_eq!(wear_items(g, &s.choice, &Body::default()), ids(&[20, 34]));
        let inv = pouch(false);
        let found = groups(&inv, &data);
        let g = found.of(id(30)).expect("the pouch");
        assert_eq!(g.members, ids(&[33, 32, 31, 30]));
        assert_eq!(start(&inv, &data, g, &Body::default()).choice.picks, vec![None, Some(1)]);
    }

    #[test]
    fn every_body_in_one_row_and_a_hud_for_two_pieces() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "KRA Glow");
        for (n, name) in [
            (20, "Glow Bra by KRA (LaraX)"),
            (21, "Glow Bra by KRA (Legacy)"),
            (22, "Glow Bra by KRA (Legacy Perky)"),
            (23, "Glow Bra by KRA (Legacy Push Up)"),
            (24, "Glow Bra by KRA (Reborn)"),
            (25, "Glow Top by KRA (Legacy)"),
            (26, "Glow Top by KRA (Reborn)"),
            (27, "Glow Bracelets by KRA (Legacy)"),
            (28, "Glow Bracelets by KRA (Reborn)"),
        ] {
            item(&mut inv, n, 10, name, AT_OBJECT, 6);
        }
        item(&mut inv, 29, 10, "HUD - Glow Bra & Top by KRA", AT_OBJECT, HUD);
        let data = Data::default();
        let found = groups(&inv, &data);
        let bra = found.of(id(20)).expect("the bra");
        assert_eq!(bra.members, ids(&[20, 22, 23, 21, 24]));
        assert_eq!(
            bra.rows,
            vec![row(
                "",
                RowKind::Body,
                &["LaraX", "Legacy", "Legacy Perky", "Legacy Push Up", "Reborn"]
            )]
        );
        assert_eq!(bra.picks, vec![vec![0], vec![2], vec![3], vec![1], vec![4]]);
        assert_eq!(bra.huds, ids(&[29]));
        let top = found.of(id(25)).expect("the top");
        assert_eq!(top.members, ids(&[25, 26]));
        assert_eq!(top.rows, vec![row("", RowKind::Body, &["Legacy", "Reborn"])]);
        assert_eq!(top.huds, ids(&[29]), "the HUD names both pieces");
        let bracelets = found.of(id(27)).expect("the bracelets");
        assert_eq!(bracelets.members, ids(&[27, 28]));
        assert!(bracelets.huds.is_empty());
        assert_eq!(found.card_of(id(29)), Some(bra));
        let worn = |body: Body| {
            let s = start(&inv, &data, bra, &body);
            (version(bra, &s.choice.picks), s.asks)
        };
        assert_eq!(worn(wearing(Some(Brand::Legacy), &["perky"])), (Some(id(22)), false));
        assert_eq!(worn(wearing(Some(Brand::Legacy), &[])), (Some(id(21)), false));
        assert_eq!(worn(wearing(Some(Brand::Maitreya), &["larax"])), (Some(id(20)), false));
        assert!(
            worn(wearing(Some(Brand::Maitreya), &["petite"])).1,
            "a LaraX's does not fit the Lara"
        );
        assert_eq!(worn(wearing(Some(Brand::Reborn), &[])), (Some(id(24)), false));
        assert!(worn(wearing(Some(Brand::Kupra), &[])).1, "no version for that body");
        assert!(worn(Body::default()).1, "no body known");
    }

    #[test]
    fn sizes_and_a_chest_in_brackets_and_the_users_own_variations() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "NOVA - Pia Hairstyle");
        for (n, value) in [(20, "S"), (21, "S/Boobs"), (22, "M"), (23, "M/Boobs"), (24, "M/Boobs+"), (25, "L")] {
            item(&mut inv, n, 10, &format!("NOVA - Pia Hairstyle [{value}]"), AT_OBJECT, WORN);
        }
        item(&mut inv, 26, 10, "NOVA - Pia Hairstyle /BASIC PACK [COLOR HUD]", AT_OBJECT, HUD);
        item(&mut inv, 27, 10, "NOVA - Pia Hairstyle /BASIC PACK [STYLE HUD]", AT_OBJECT, HUD);
        folder(&mut inv, 11, 10, -1, "#variations");
        folder(&mut inv, 12, 11, -1, "41K#");
        item(&mut inv, 30, 12, "NOVA - Pia Hairstyle [M/Boobs]", AT_OBJECT, WORN);
        let data = Data::default();
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the hair");
        assert_eq!(g.members, ids(&[25, 24, 23, 22, 21, 20]));
        assert_eq!(
            g.rows,
            vec![
                row("Size", RowKind::Size, &["S", "M", "L"]),
                row("Chest", RowKind::Choice, &["", "Boobs", "Boobs +"]),
            ]
        );
        assert_eq!(
            g.picks,
            vec![vec![2, 0], vec![1, 2], vec![1, 1], vec![1, 0], vec![0, 1], vec![0, 0]]
        );
        assert_eq!(g.huds, ids(&[26, 27]));
        assert_eq!(g.title.as_deref(), Some("Pia Hairstyle"));
        assert_eq!(
            g.variations,
            vec![Variation {
                folder: id(12),
                label: "41K#".into(),
                items: ids(&[30]),
            }]
        );
        assert_eq!(found.of(id(30)), None);
        assert_eq!(found.card_of(id(30)), Some(g));
        assert!(found.hidden(id(30)));
        assert_eq!(available(g, &[Some(0), None], 1), vec![true, true, false], "no S with Boobs+");
        assert_eq!(available(g, &[None, Some(2)], 0), vec![false, true, false]);
        let s = start(&inv, &data, g, &wearing(Some(Brand::Maitreya), &[]));
        assert!(s.asks);
        assert!(s.choice.huds.is_empty(), "two HUDs: picked in the panel");
        let mine = Choice {
            variation: Some(0),
            ..Choice::default()
        };
        assert_eq!(wear_items(g, &mine, &Body::default()), ids(&[30]));
    }

    #[test]
    fn bangs_with_the_users_copy_and_huds_without_the_products_name() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "#hair");
        folder(&mut inv, 11, 10, -1, "[kumo] Pela Hair /Ginger & Violet");
        for (n, value) in [(20, "s"), (21, "m"), (22, "l"), (23, "bangs")] {
            item(&mut inv, n, 11, &format!("[kumo] Pela Hair ({value})"), AT_OBJECT, WORN);
        }
        item(&mut inv, 24, 11, "[kumo] Hair HUD - Copper&Mint", AT_OBJECT, HUD);
        item(&mut inv, 25, 11, "[kumo] Ombre HUD", AT_OBJECT, HUD);
        folder(&mut inv, 12, 11, -1, "Neuer Ordner");
        item(&mut inv, 30, 12, "[kumo] Pela Hair (bangs)", AT_OBJECT, WORN);
        folder(&mut inv, 13, 10, -1, "[kumo] Pela Hair /Copper & Mint");
        item(&mut inv, 40, 13, "[kumo] Pela Hair (s)", AT_OBJECT, WORN);
        item(&mut inv, 41, 13, "[kumo] Pela Hair (m)", AT_OBJECT, WORN);
        let data = Data::default();
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the hair");
        assert_eq!(g.members, ids(&[22, 21, 20]));
        assert_eq!(g.rows, vec![row("Size", RowKind::Size, &["s", "m", "l"])]);
        assert_eq!(g.title.as_deref(), Some("Pela Hair - Ginger & Violet"));
        let bangs = Extra {
            label: "bangs".into(),
            on: true,
            members: ids(&[23, 30]),
            rows: vec![row("", RowKind::Choice, &["", "Neuer Ordner"])],
            picks: vec![vec![0], vec![1]],
            ..Extra::default()
        };
        assert_eq!(g.extras, vec![bangs]);
        assert_eq!(g.huds, ids(&[24, 25]), "a HUD without the product's name goes with its folder's");
        assert!(g.variations.is_empty(), "a copy of the bangs is one more version of them");
        assert!(found.hidden(id(23)) && found.hidden(id(30)));
        assert_eq!(found.card_of(id(30)), Some(g));
        let s = start(&inv, &data, g, &Body::default());
        assert_eq!(s.choice.extras, vec![Some(vec![Some(0)])], "the product's own bangs on");
        assert!(s.choice.huds.is_empty());
        assert!(s.asks);
        let choice = Choice {
            picks: vec![Some(1)],
            extras: vec![Some(vec![Some(1)])],
            huds: ids(&[24]),
            ..Choice::default()
        };
        assert_eq!(wear_items(g, &choice, &Body::default()), ids(&[21, 30, 24]));
        let other = found.of(id(40)).expect("another colour, another card");
        assert_eq!(other.members, ids(&[41, 40]));
        assert_eq!(other.title.as_deref(), Some("Pela Hair - Copper & Mint"));
    }

    #[test]
    fn a_crown_in_a_subfolder_joins_the_hair_and_another_stores_hair_does_not() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "#hair");
        folder(&mut inv, 11, 10, -1, "Usaco Club - Lorna Hair // Solids");
        item(&mut inv, 20, 11, "Usaco Club - Lorna Hair // S //", AT_OBJECT, WORN);
        item(&mut inv, 21, 11, "Usaco Club - Lorna Hair // M //", AT_OBJECT, WORN);
        item(&mut inv, 22, 11, "Usaco Club - Lorna Hair HUD // Solids", AT_OBJECT, HUD);
        folder(&mut inv, 12, 11, -1, "Usaco Club - Lorna Crown // FATPACK");
        item(&mut inv, 30, 12, "Usaco Club - Lorna Crown // S //", AT_OBJECT, WORN);
        item(&mut inv, 31, 12, "Usaco Club - Lorna Crown // M //", AT_OBJECT, WORN);
        item(&mut inv, 32, 12, "Usaco Club - Lorna Crown // HUD //", AT_OBJECT, HUD);
        folder(&mut inv, 13, 11, -1, "Verina - Radiant Hair");
        made_by(&mut inv, 40, 13, "Verina - Radiant Hair (S)", AT_OBJECT, WORN, OTHER_MAKER);
        made_by(&mut inv, 41, 13, "Verina - Radiant Hair (M)", AT_OBJECT, WORN, OTHER_MAKER);
        let found = groups(&inv, &Data::default());
        let hair = found.of(id(20)).expect("the hair");
        assert_eq!(hair.members, ids(&[21, 20]));
        assert_eq!(hair.rows, vec![row("Size", RowKind::Size, &["S", "M"])]);
        assert_eq!(hair.title.as_deref(), Some("Lorna Hair - Solids"));
        assert_eq!(hair.huds, ids(&[22]));
        let crown = Extra {
            label: "Crown".into(),
            alone: true,
            members: ids(&[31, 30]),
            rows: vec![row("Size", RowKind::Size, &["S", "M"])],
            picks: vec![vec![1], vec![0]],
            huds: ids(&[32]),
            ..Extra::default()
        };
        assert_eq!(hair.extras, vec![crown]);
        let alone = found.of(id(31)).expect("the crown alone");
        assert!(alone.alone);
        assert_eq!(alone.title.as_deref(), Some("Lorna Crown"));
        assert_eq!(alone.huds, ids(&[32]));
        assert_eq!(found.card_of(id(31)), Some(hair));
        assert_eq!(found.card_of(id(32)), Some(hair));
        assert!(found.hidden(id(32)) && !found.hidden(id(31)));
        let other = found.of(id(40)).expect("another store's hair");
        assert_eq!(other.members, ids(&[41, 40]));
        assert_eq!(other.title.as_deref(), Some("Radiant Hair"));
        assert!(other.extras.is_empty());
        let off = Choice {
            picks: vec![Some(0)],
            extras: vec![None],
            huds: ids(&[22]),
            ..Choice::default()
        };
        assert_eq!(wear_items(hair, &off, &Body::default()), ids(&[20, 22]));
        let on = Choice {
            extras: vec![Some(vec![None])],
            ..off
        };
        assert_eq!(
            wear_items(hair, &on, &Body::default()),
            ids(&[20, 30, 32, 22]),
            "the crown in the hair's size, with its HUD"
        );
    }

    #[test]
    fn a_left_side_goes_on_with_its_right_one_unless_held_in_one_hand() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Vira Gloves");
        item(&mut inv, 20, 10, "Vira Gloves - Left (Maitreya)", AT_OBJECT, 5);
        item(&mut inv, 21, 10, "Vira Gloves - Right (Maitreya)", AT_OBJECT, 5);
        item(&mut inv, 22, 10, "Vira Gloves - Left (Legacy)", AT_OBJECT, 5);
        item(&mut inv, 23, 10, "Vira Gloves - Right (Legacy)", AT_OBJECT, 5);
        folder(&mut inv, 30, 1, -1, "Vira Clutch");
        item(&mut inv, 40, 30, "Vira Clutch - Left", AT_OBJECT, 5);
        item(&mut inv, 41, 30, "Vira Clutch - Right", AT_OBJECT, 5);
        let data = Data::default();
        let found = groups(&inv, &data);
        let gloves = found.of(id(20)).expect("the gloves");
        assert_eq!(gloves.members, ids(&[22, 20]));
        assert_eq!(gloves.rows, vec![row("", RowKind::Body, &["Legacy", "Maitreya"])]);
        assert_eq!(gloves.together, vec![(id(22), ids(&[23])), (id(20), ids(&[21]))]);
        assert_eq!(found.of(id(21)), None);
        assert!(found.hidden(id(21)));
        let maitreya = wearing(Some(Brand::Maitreya), &[]);
        let s = start(&inv, &data, gloves, &maitreya);
        assert!(!s.asks);
        assert_eq!(wear_items(gloves, &s.choice, &maitreya), ids(&[20, 21]));
        let clutch = found.of(id(40)).expect("the clutch");
        assert_eq!(clutch.members, ids(&[40, 41]));
        assert_eq!(clutch.rows, vec![row("", RowKind::Pair, &["Left", "Right"])]);
        assert!(clutch.together.is_empty());
        assert!(start(&inv, &data, clutch, &maitreya).asks, "one hand or the other");
    }

    #[test]
    fn two_sizes_in_one_name_make_two_rows() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Brisk - Lumen");
        for (n, head, chest) in [(20, "S", "S"), (21, "S", "XL"), (22, "L", "S"), (23, "L", "XL")] {
            item(
                &mut inv,
                n,
                10,
                &format!("Brisk - Lumen - {head} Head - {chest} Breast"),
                AT_OBJECT,
                WORN,
            );
        }
        item(&mut inv, 24, 10, "Brisk - Lumen - Full Pack [HUD]", AT_OBJECT, HUD);
        let data = Data::default();
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the hair");
        assert_eq!(g.members, ids(&[22, 23, 20, 21]));
        assert_eq!(
            g.rows,
            vec![row("Head", RowKind::Size, &["S", "L"]), row("Chest", RowKind::Size, &["S", "XL"])]
        );
        assert_eq!(g.picks, vec![vec![1, 0], vec![1, 1], vec![0, 0], vec![0, 1]]);
        assert_eq!(g.huds, ids(&[24]));
        assert_eq!(g.title.as_deref(), Some("Lumen"));
        let s = start(&inv, &data, g, &wearing(Some(Brand::Maitreya), &[]));
        assert_eq!(s.choice.picks, vec![None, None], "sizes always ask");
        assert!(s.asks);
    }

    #[test]
    fn colours_stay_cards_of_their_own_but_makeup_gets_a_colour_row() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Velo Shimmer");
        for (n, colour) in [(20, "01"), (21, "02"), (22, "04")] {
            item(&mut inv, n, 10, &format!("Velo - Shimmer Eyeshadow - {colour}"), AT_CLOTHING, 14);
        }
        folder(&mut inv, 30, 1, -1, "Vela Dress");
        item(&mut inv, 31, 30, "Vela Dress - Red", AT_OBJECT, 6);
        item(&mut inv, 32, 30, "Vela Dress - Blue", AT_OBJECT, 6);
        folder(&mut inv, 40, 1, -1, "Lace Top");
        item(&mut inv, 41, 40, "Lace Top - Sheer", AT_OBJECT, 6);
        item(&mut inv, 42, 40, "Lace Top - Lace", AT_OBJECT, 6);
        folder(&mut inv, 50, 1, -1, "Lace Dress");
        item(&mut inv, 51, 50, "Lace Dress - With Bow", AT_OBJECT, 6);
        item(&mut inv, 52, 50, "Lace Dress - Without Bow", AT_OBJECT, 6);
        folder(&mut inv, 60, 1, -1, "Rosa Tights");
        item(&mut inv, 61, 60, "Rosa Tights - Maitreya", AT_OBJECT, 6);
        item(&mut inv, 62, 60, "Rosa Tights - Legacy", AT_OBJECT, 6);
        folder(&mut inv, 70, 1, -1, "Rosa Face Mask");
        item(&mut inv, 71, 70, "Rosa Face Mask - Black", AT_OBJECT, 6);
        item(&mut inv, 72, 70, "Rosa Face Mask - White", AT_OBJECT, 6);
        let data = Data::default();
        let found = groups(&inv, &data);
        let shadow = found.of(id(20)).expect("the eyeshadow");
        assert_eq!(shadow.members, ids(&[20, 21, 22]));
        assert_eq!(shadow.rows, vec![row("", RowKind::Colour, &["01", "02", "04"])]);
        for n in [31, 32, 71, 72] {
            assert_eq!(found.card_of(id(n)), None, "item {n}");
        }
        let lace = found.of(id(41)).expect("one top in two finishes");
        assert_eq!(lace.rows, vec![row("", RowKind::Choice, &["Lace", "Sheer"])]);
        let bow = found.of(id(51)).expect("with or without the bow");
        assert_eq!(bow.rows, vec![row("", RowKind::Pair, &["With Bow", "Without Bow"])]);
        assert!(start(&inv, &data, bow, &Body::default()).asks);
        assert_eq!(members(&found, 61), ids(&[62, 61]), "tights for two bodies");
    }

    #[test]
    fn a_kit_of_tights_is_one_card_and_its_waistband_takes_the_colour_of_the_hose() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Kova - Layered Pantyhose FULL 2.4 2K Update");
        for (n, name) in [
            (20, "1 Kova - Waistband Black"),
            (21, "1 Kova - Waistband Red"),
            (22, "1 Kova - Scallop Waistband Black"),
            (23, "1 Kova - Scallop Waistband Red"),
            (24, "2 Kova - One Leg Black"),
            (25, "2 Kova - One Leg Red"),
            (26, "2 Kova - Pantyhose Black"),
            (27, "2 Kova - Pantyhose Red"),
            (28, "3 Kova - Swirl Overlay Legs Tintable"),
            (29, "3 Kova - Swirl Overlay Arms Tintable"),
            (30, "2 Kova - Pantyhose Red"),
        ] {
            item(&mut inv, n, 10, name, AT_CLOTHING, wt::TATTOO.into());
        }
        made_at(&mut inv, 27, 5);
        // the user's own versions of the hose and of the waistband
        folder(&mut inv, 60, 10, -1, "#variations");
        folder(&mut inv, 61, 60, -1, "Blue");
        item(&mut inv, 62, 61, "2 Kova - Pantyhose Red", AT_CLOTHING, wt::TATTOO.into());
        folder(&mut inv, 63, 60, -1, "Band");
        item(&mut inv, 64, 63, "1 Kova - Waistband Red", AT_CLOTHING, wt::TATTOO.into());
        // an earlier unpacking is no version to wear at once
        folder(&mut inv, 65, 10, -1, "Old");
        item(&mut inv, 66, 65, "2 Kova - Pantyhose Red", AT_CLOTHING, wt::TATTOO.into());
        item(&mut inv, 67, 65, "2 Kova - Pantyhose Black", AT_CLOTHING, wt::TATTOO.into());
        // the hose alone is no kit, nor are layers that carry no number
        folder(&mut inv, 40, 1, -1, "Kova - Tights");
        item(&mut inv, 41, 40, "2 Kova - Tights Black", AT_CLOTHING, wt::TATTOO.into());
        item(&mut inv, 42, 40, "2 Kova - Tights Red", AT_CLOTHING, wt::TATTOO.into());
        folder(&mut inv, 50, 1, -1, "Mira Tights");
        item(&mut inv, 51, 50, "Mira Tights Black", AT_CLOTHING, wt::TATTOO.into());
        item(&mut inv, 52, 50, "Mira Tights Red", AT_CLOTHING, wt::TATTOO.into());
        let data = Data::default();
        let found = groups(&inv, &data);
        let g = found.of(id(24)).expect("the kit");
        assert_eq!(g.members, ids(&[26, 27, 24, 25]), "the cut the folder is named after first");
        assert_eq!(
            g.rows,
            vec![
                row("Style", RowKind::Choice, &["Pantyhose", "One Leg"]),
                row("", RowKind::Colour, &["Black", "Red"])
            ]
        );
        assert_eq!(g.picks, vec![vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]]);
        assert_eq!(g.copies, vec![(id(27), ids(&[30]))], "the newest of two alike");
        let band = Extra {
            label: "Waistband".into(),
            members: ids(&[20, 21, 22, 23]),
            rows: vec![
                row("", RowKind::Choice, &["", "Scallop"]),
                row("", RowKind::Colour, &["Black", "Red"]),
            ],
            picks: vec![vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]],
            ..Extra::default()
        };
        let stars = |on: &str, n| Extra {
            label: format!("Swirl {on}"),
            members: ids(&[n]),
            ..Extra::default()
        };
        assert_eq!(g.extras, vec![band, stars("Arms", 29), stars("Legs", 28)]);
        let own = |folder, label: &str, n| Variation {
            folder: id(folder),
            label: label.into(),
            items: ids(&[n]),
        };
        assert_eq!(g.variations, vec![own(63, "Band", 64), own(61, "Blue", 62)]);
        for n in (20..=30).chain([62, 64]) {
            assert_eq!(found.card_of(id(n)), Some(g), "item {n}");
        }
        for n in [41, 42, 51, 52] {
            assert_eq!(found.card_of(id(n)), None, "item {n}");
        }
        let s = start(&inv, &data, g, &Body::default());
        assert_eq!(s.choice.extras, vec![None, None, None], "nothing over the hose until asked for");
        let choice = Choice {
            picks: vec![Some(1), Some(1)],
            extras: vec![Some(vec![Some(1), None]), None, Some(Vec::new())],
            ..s.choice
        };
        assert_eq!(
            wear_items(g, &choice, &Body::default()),
            ids(&[25, 23, 28]),
            "the scallop in the red of the hose"
        );
    }

    #[test]
    fn the_size_the_saved_looks_use_most_then_the_one_worn_last_is_marked() {
        let hair = |look: bool| {
            let mut inv = inventory();
            folder(&mut inv, 10, 1, -1, "Nia Hair");
            item(&mut inv, 20, 10, "Nia Hair (S)", AT_OBJECT, WORN);
            item(&mut inv, 21, 10, "Nia Hair (M)", AT_OBJECT, WORN);
            item(&mut inv, 22, 10, "Nia Hair (L)", AT_OBJECT, WORN);
            if look {
                folder(&mut inv, 40, 4, FT_OUTFIT, "Friday");
                folder(&mut inv, 43, 4, FT_OUTFIT, "Party");
                link(&mut inv, 41, 40, 21);
                link(&mut inv, 42, 43, 21);
            }
            inv
        };
        let inv = hair(true);
        let data = Data::default();
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the hair");
        assert_eq!(g.members, ids(&[22, 21, 20]));
        assert_eq!(g.rows, vec![row("Size", RowKind::Size, &["S", "M", "L"])]);
        assert_eq!(g.used, BTreeMap::from([(id(21), 2)]));
        let s = start(&inv, &data, g, &Body::default());
        assert_eq!(s.choice.picks, vec![Some(1)], "M, as the looks wear it");
        assert!(s.asks, "a size always asks");
        let inv = hair(false);
        let mut data = Data::default();
        data.items.insert(
            id(20),
            ItemMeta {
                last_worn: Some(100),
                ..ItemMeta::default()
            },
        );
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the hair");
        assert_eq!(start(&inv, &data, g, &Body::default()).choice.picks, vec![Some(0)], "S, worn last");
    }

    #[test]
    fn a_build_picks_itself_and_loose_items_in_a_sorting_folder_make_no_card() {
        let mut inv = inventory();
        folder(&mut inv, 10, 1, -1, "Bella Hair");
        item(&mut inv, 20, 10, "Bella Hair - Rigged", AT_OBJECT, WORN);
        item(&mut inv, 21, 10, "Bella Hair - Non-Rigged", AT_OBJECT, WORN);
        folder(&mut inv, 30, 1, -1, "#hair");
        item(&mut inv, 31, 30, "Mila Hair (S)", AT_OBJECT, WORN);
        item(&mut inv, 32, 30, "Mila Hair (M)", AT_OBJECT, WORN);
        let data = Data::default();
        let found = groups(&inv, &data);
        let g = found.of(id(20)).expect("the hair");
        assert_eq!(g.members, ids(&[21, 20]));
        assert_eq!(g.rows, vec![row("", RowKind::Pair, &["Non-Rigged", "Rigged"])]);
        let s = start(&inv, &data, g, &Body::default());
        assert_eq!(s.choice.picks, vec![Some(1)]);
        assert!(!s.asks);
        assert_eq!(wear_items(g, &s.choice, &Body::default()), ids(&[20]));
        assert_eq!(found.of(id(31)), None, "a sorting folder holds many products");
    }

    #[test]
    fn a_file_keeps_its_versions_within_the_limits_and_reads_without_them() {
        let mut data = Data {
            variant_groups: vec![ids(&[1, 2, 0]), ids(&[2, 3]), ids(&[4])],
            variant_split: BTreeSet::from([id(0), id(5)]),
            variant_folders: BTreeMap::from([(id(0), true), (id(6), false)]),
            store_bodies: BTreeMap::from([
                (String::new(), "x".to_string()),
                ("A".to_string(), String::new()),
                ("Rena ".to_string(), " Lara ".to_string()),
            ]),
            ..Default::default()
        };
        data.sanitize();
        assert_eq!(
            data.variant_groups,
            vec![ids(&[1, 2])],
            "an item in one group, groups of one dropped"
        );
        assert_eq!(data.variant_split, BTreeSet::from([id(5)]));
        assert_eq!(data.variant_folders, BTreeMap::from([(id(6), false)]));
        assert_eq!(data.store_bodies, BTreeMap::from([("rena".to_string(), "Lara".to_string())]));
        Change::StoreBody("  Luma ".into(), "LegacyPerky".into()).apply(&mut data);
        assert_eq!(data.store_bodies.get("luma").map(String::as_str), Some("LegacyPerky"));
        Change::StoreBody("LUMA".into(), " ".into()).apply(&mut data);
        assert!(!data.store_bodies.contains_key("luma"), "an empty body forgets the store");
        let text = serde_json::to_string(&Data::default()).expect("json");
        for field in [
            "variant_groups",
            "variant_split",
            "variant_folders",
            "separate_variants",
            "ask_variant",
            "store_bodies",
        ] {
            assert!(!text.contains(field), "{field} left out at its default: {text}");
        }
        let older: Data = serde_json::from_str(r#"{"intro_seen":true}"#).expect("parse");
        assert!(older.variant_groups.is_empty() && !older.view.ask_variant && !older.view.separate_variants);
        assert!(older.store_bodies.is_empty());
        let mut many = Data::default();
        for n in 0..(MAX_MANUAL as u128 + 5) {
            group(&mut many, &ids(&[10_000 + 2 * n, 10_001 + 2 * n]));
        }
        assert_eq!(many.variant_groups.len(), MAX_MANUAL);
        let last = 10_000 + 2 * (MAX_MANUAL as u128 + 4);
        assert_eq!(many.variant_groups.last(), Some(&ids(&[last, last + 1])), "the oldest dropped");
        assert_eq!(many.variant_groups.first(), Some(&ids(&[10_010, 10_011])));
    }

    /// An inventory written as lines, "folder / folder | item | type" below
    /// Clothing, with its cards; an item without a type is an object, "*"
    /// before a name says that another maker made it.
    struct Wardrobe {
        inv: Inventory,
        found: Groups,
    }

    fn wardrobe(lines: &[&str]) -> Wardrobe {
        let mut inv = inventory();
        let mut folders: HashMap<String, u128> = HashMap::new();
        let mut next = 1000;
        for line in lines {
            let mut parts = line.split(" | ");
            let (way, name) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            let (asset_type, flags) = match parts.next().unwrap_or_default() {
                "alpha" => (AT_CLOTHING, u32::from(wt::ALPHA)),
                "tattoo" => (AT_CLOTHING, u32::from(wt::TATTOO)),
                "universal" => (AT_CLOTHING, u32::from(wt::UNIVERSAL)),
                "skin" => (AT_BODYPART, u32::from(wt::SKIN)),
                "hud" => (AT_OBJECT, HUD),
                "box" => (AT_OBJECT, 0),
                _ => (AT_OBJECT, WORN),
            };
            let (mut parent, mut path) = (2, String::new());
            for name in way.split(" / ") {
                path = format!("{path} / {name}");
                parent = *folders.entry(path.clone()).or_insert_with(|| {
                    next += 1;
                    folder(&mut inv, next, parent, -1, name);
                    next
                });
            }
            next += 1;
            let (name, maker) = match name.strip_prefix('*') {
                Some(name) => (name, 2000 + next),
                None => (name, MAKER),
            };
            made_by(&mut inv, next, parent, name, asset_type, flags, maker);
        }
        let found = groups(&inv, &Data::default());
        Wardrobe { inv, found }
    }

    impl Wardrobe {
        fn id(&self, name: &str) -> Uuid {
            let mut named: Vec<Uuid> = self.inv.items.values().filter(|it| it.name == name).map(|it| it.id).collect();
            named.sort_unstable();
            *named.first().unwrap_or_else(|| panic!("no item {name}"))
        }

        fn card(&self, name: &str) -> &Group {
            self.found.card_of(self.id(name)).unwrap_or_else(|| panic!("no card of {name}"))
        }

        fn names(&self, ids: &[Uuid]) -> Vec<&str> {
            ids.iter().map(|id| name_of(&self.inv, *id)).collect()
        }

        /// What the wardrobe shows: the cards by their titles, the items
        /// that are cards of their own by their names.
        fn titles(&self) -> Vec<String> {
            let cards = self.found.all().iter().map(|g| {
                let first = g.members.first().map(|id| name_of(&self.inv, *id)).unwrap_or_default();
                g.title.clone().unwrap_or_else(|| first.to_string())
            });
            let single = self.inv.items.values().filter(|it| self.found.card_of(it.id).is_none());
            let mut all: Vec<String> = cards.chain(single.map(|it| it.name.clone())).collect();
            all.sort();
            all
        }

        /// The rows of the card with this item: "Body: Legacy, Reborn".
        fn rows(&self, name: &str) -> Vec<String> {
            let row = |r: &Row| format!("{:?} {}: {}", r.kind, r.label, r.values.join(", ")).replace(" :", ":");
            self.card(name).rows.iter().map(row).collect()
        }

        /// What a click on the card with this item wears, or that it asks.
        fn click(&self, name: &str, body: &Body) -> Vec<&str> {
            self.wears(self.card(name), body)
        }

        /// What goes on when this version is picked on its card.
        fn picked(&self, name: &str, body: &Body) -> Vec<&str> {
            let card = self.card(name);
            let at = card.members.iter().position(|m| *m == self.id(name)).expect("a version");
            let mut choice = start(&self.inv, &Data::default(), card, body).choice;
            choice.picks = card
                .picks
                .get(at)
                .map_or_else(Vec::new, |own| own.iter().map(|v| Some(*v)).collect());
            self.names(&wear_items(card, &choice, body))
        }

        fn wears(&self, card: &Group, body: &Body) -> Vec<&str> {
            let start = start(&self.inv, &Data::default(), card, body);
            if start.asks {
                return vec!["asks"];
            }
            self.names(&wear_items(card, &start.choice, body))
        }
    }

    fn legacy() -> Body {
        wearing(Some(Brand::Legacy), &["perky"])
    }

    #[test]
    fn what_is_named_after_a_body_is_called_like_its_folder() {
        let w = wardrobe(&[
            "[Kira] Juna Bodysuit | Legacy",
            "[Kira] Juna Bodysuit | Legacy Perky",
            "[Kira] Juna Bodysuit | Reborn",
            "[Kira] Juna Bodysuit | HUD | hud",
        ]);
        assert_eq!(w.titles(), ["Juna Bodysuit"]);
        assert_eq!(w.rows("Legacy"), ["Body: Legacy, Legacy Perky, Reborn"]);
        assert_eq!(w.click("Reborn", &legacy()), ["Legacy Perky", "HUD"]);
        // full names: the values say only what differs
        let w = wardrobe(&[
            "Velka Dress | [Velka] Tavi Dress - Legacy",
            "Velka Dress | [Velka] Tavi Dress - Legacy Perky",
            "Velka Dress | [Velka] Tavi Dress - Reborn",
        ]);
        assert_eq!(w.rows("[Velka] Tavi Dress - Reborn"), ["Body: Legacy, Legacy Perky, Reborn"]);
        // beside pieces with names of their own
        let w = wardrobe(&["Tavi | Tavi Skirt", "Tavi | Legacy", "Tavi | Reborn"]);
        assert_eq!(w.titles(), ["Tavi", "Tavi Skirt"]);
    }

    #[test]
    fn a_word_that_may_be_an_unknown_body_asks() {
        let w = wardrobe(&["Pia Top | Pia Top - Zorbax", "Pia Top | Pia Top - Reborn"]);
        assert_eq!(w.rows("Pia Top - Reborn"), ["Body: Reborn, Zorbax"]);
        assert_eq!(w.click("Pia Top - Reborn", &legacy()), ["asks"]);
        assert_eq!(
            w.click("Pia Top - Reborn", &wearing(Some(Brand::Reborn), &[])),
            ["Pia Top - Reborn"]
        );
    }

    #[test]
    fn a_hud_and_an_alpha_go_with_the_pieces_they_name() {
        let w = wardrobe(&[
            "Orla Outfit | Orla Top - Legacy",
            "Orla Outfit | Orla Top - Reborn",
            "Orla Outfit | Orla Skirt",
            "Orla Outfit | Orla Boots",
            "Orla Outfit | Orla Top HUD | hud",
            "Orla Outfit | Orla Skirt + Boots HUD | hud",
            "Orla Outfit | Orla Fatpack Customizations Texture Change HUD | hud",
            "Orla Outfit | Orla Alpha Skirt | alpha",
            "Orla Outfit | Orla Alpha | alpha",
        ]);
        assert_eq!(w.titles(), ["Orla Boots", "Orla Skirt", "Orla Top"]);
        let all = "Orla Fatpack Customizations Texture Change HUD";
        assert_eq!(w.names(&w.card("Orla Top - Legacy").huds), [all, "Orla Top HUD"]);
        assert_eq!(w.names(&w.card("Orla Skirt").huds), [all, "Orla Skirt + Boots HUD"]);
        assert_eq!(w.names(&w.card("Orla Boots").huds), [all, "Orla Skirt + Boots HUD"]);
        assert_eq!(w.names(&w.card("Orla Boots").alphas), ["Orla Alpha"]);
        assert_eq!(w.names(&w.card("Orla Skirt").alphas), ["Orla Alpha", "Orla Alpha Skirt"]);
        // a HUD for what is not there is only offered
        let w = wardrobe(&["Orla Set | Orla Top", "Orla Set | Orla Skirt", "Orla Set | Orla Gloves HUD | hud"]);
        assert_eq!(w.names(&w.card("Orla Top").huds), ["Orla Gloves HUD"]);
        assert_eq!(w.click("Orla Top", &legacy()), ["Orla Top"]);
    }

    #[test]
    fn the_alpha_whose_words_fit_the_piece_and_the_body_is_worn() {
        let w = wardrobe(&[
            "Dax Suit | Dax Suit - Legacy",
            "Dax Suit | Dax Suit - Reborn",
            "Dax Suit | Dax Alpha Pants | alpha",
            "Dax Suit | Dax Alpha Vest+Blouse + Pants | alpha",
        ]);
        assert_eq!(
            w.click("Dax Suit - Legacy", &legacy()),
            ["Dax Suit - Legacy", "Dax Alpha Vest+Blouse + Pants"]
        );
        let w = wardrobe(&[
            "Mila Dress | Mila Dress - Legacy",
            "Mila Dress | Mila Dress - Reborn",
            "Mila Dress | Mila Boots",
            "Mila Dress | Mila Alpha - all | alpha",
            "Mila Dress | Mila Alpha - dress only | alpha",
            "Mila Dress | Mila Alpha - dress only - Reborn | alpha",
        ]);
        assert_eq!(
            w.click("Mila Dress - Legacy", &legacy()),
            ["Mila Dress - Legacy", "Mila Alpha - dress only"]
        );
        assert_eq!(
            w.click("Mila Dress - Legacy", &wearing(Some(Brand::Reborn), &[])),
            ["Mila Dress - Reborn", "Mila Alpha - dress only - Reborn"]
        );
        // its own alpha is for another body: the one for every body
        let w = wardrobe(&[
            "Nera Dress | Nera Dress - Legacy",
            "Nera Dress | Nera Dress Alpha | alpha",
            "Nera Dress | Nera Dress Alpha - Reborn | alpha",
        ]);
        assert_eq!(
            w.click("Nera Dress - Legacy", &legacy()),
            ["Nera Dress - Legacy", "Nera Dress Alpha"]
        );
    }

    #[test]
    fn a_folder_of_huds_is_one_card_and_a_stores_own_hud_only_offered() {
        let w = wardrobe(&[
            "Tarn Nails | Tarn Nails - Gloss HUD | hud",
            "Tarn Nails | Tarn Nails - Matte HUD | hud",
            "Tarn Nails | Tarn Subscriber HUD | hud",
        ]);
        assert_eq!(w.titles(), ["Tarn Nails"]);
        assert_eq!(w.card("Tarn Nails - Gloss HUD").members.len(), 2);
        assert_eq!(w.names(&w.card("Tarn Nails - Gloss HUD").spare_huds), ["Tarn Subscriber HUD"]);
        let w = wardrobe(&[
            "Tarn Boots | Tarn Boots",
            "Tarn Boots | Tarn Boots HUD | hud",
            "Tarn Boots | Tarn Redelivery HUD | hud",
        ]);
        assert_eq!(w.click("Tarn Boots", &legacy()), ["Tarn Boots", "Tarn Boots HUD"]);
    }

    #[test]
    fn a_folder_with_a_hash_is_a_shelf_only_when_its_items_do_not_say_its_name() {
        let w = wardrobe(&[
            "#Halden Vela Coat | Vela Coat - Legacy",
            "#Halden Vela Coat | Vela Coat - Reborn",
            "#Halden Vela Coat | Vela Coat HUD | hud",
        ]);
        assert_eq!(w.rows("Vela Coat HUD"), ["Body: Legacy, Reborn"]);
        let shelf = wardrobe(&[
            "#coats | Vela Coat - Legacy",
            "#coats | Odell Parka - Legacy",
            "#coats | Odell Parka - Reborn",
            "#coats | Juna Cape HUD | hud",
        ]);
        assert!(shelf.found.is_empty());
        // one word may be a store's name when products lie below
        let store = wardrobe(&[
            "#Halden | Halden Parka - Legacy",
            "#Halden | Halden Parka - Reborn",
            "#Halden / Vela Coat | Halden Vela Coat - Legacy",
            "#Halden / Vela Coat | Halden Vela Coat - Reborn",
        ]);
        assert_eq!(store.found.all().len(), 1);
    }

    #[test]
    fn left_and_right_go_on_together_whenever_both_are_there() {
        let w = wardrobe(&[
            "Tavi Gloves | Tavi Gloves L - Legacy",
            "Tavi Gloves | Tavi Gloves R - Legacy",
            "Tavi Gloves | Tavi Gloves L - Reborn",
            "Tavi Gloves | Tavi Gloves R - Reborn",
        ]);
        assert_eq!(w.rows("Tavi Gloves L - Legacy"), ["Body: Legacy, Reborn"]);
        assert_eq!(
            w.click("Tavi Gloves L - Legacy", &legacy()),
            ["Tavi Gloves L - Legacy", "Tavi Gloves R - Legacy"]
        );
        // unrigged, by its full words, and beside another look
        let w = wardrobe(&[
            "Tavi Rings | Tavi Rings Left Unrigged",
            "Tavi Rings | Tavi Rings Right Unrigged",
            "Tavi Rings | Tavi Rings Left Lace Unrigged",
            "Tavi Rings | Tavi Rings Right Lace Unrigged",
        ]);
        assert_eq!(w.rows("Tavi Rings Left Unrigged"), ["Choice: , Lace"]);
        assert_eq!(w.card("Tavi Rings Left Unrigged").together.len(), 2);
        // an "L" without an "R" is a size
        let w = wardrobe(&["Tavi Skirt | Tavi Skirt M", "Tavi Skirt | Tavi Skirt L"]);
        assert_eq!(w.rows("Tavi Skirt M"), ["Size Size: M, L"]);
        assert!(w.card("Tavi Skirt M").together.is_empty());
        // the right half alone for one body: that body's value says enough
        let w = wardrobe(&[
            "Tavi Cuffs | Tavi Cuffs L - Legacy",
            "Tavi Cuffs | Tavi Cuffs R - Legacy",
            "Tavi Cuffs | Tavi Cuffs R - Reborn",
        ]);
        assert_eq!(w.rows("Tavi Cuffs L - Legacy"), ["Body: Legacy, Reborn"]);
        // held things ask, and what stands in the place of a side with them
        let w = wardrobe(&[
            "Tavi Parade Fan | Tavi Parade Fan (L)",
            "Tavi Parade Fan | Tavi Parade Fan (R)",
            "Tavi Parade Fan | Tavi Parade Fan (J)",
        ]);
        assert_eq!(w.rows("Tavi Parade Fan (L)"), ["Pair: L, R, J"]);
        assert_eq!(w.click("Tavi Parade Fan (L)", &legacy()), ["asks"]);
        // a hair pin is no hair
        let w = wardrobe(&[
            "Tavi Hair Pin | Tavi Hair Pin (left)",
            "Tavi Hair Pin | Tavi Hair Pin (right)",
            "Tavi Hair Pin | Tavi Hair Pin Rust (left)",
            "Tavi Hair Pin | Tavi Hair Pin Rust (right)",
        ]);
        assert_eq!(w.card("Tavi Hair Pin (left)").together.len(), 1);
        assert_eq!(
            w.click("Tavi Hair Pin (left)", &legacy()),
            ["Tavi Hair Pin (left)", "Tavi Hair Pin (right)"]
        );
        // a hair parted to a side is no half
        let w = wardrobe(&["Tavi Hair | Tavi Hair Left Part", "Tavi Hair | Tavi Hair Right Part"]);
        let card = w.card("Tavi Hair Left Part");
        assert_eq!((card.members.len(), card.together.len()), (2, 0));
    }

    #[test]
    fn a_pair_lying_loose_is_one_card() {
        let w = wardrobe(&[
            "#odds | Odell Parka - Legacy",
            "#odds | Tavi Studs (left)",
            "#odds | Tavi Studs (right)",
            "#odds | Vela Coat L",
            "#odds | Vela Cap - Left",
            "#odds | *Vela Cap - Right",
            "#odds | Tavi Clutch - Left",
            "#odds | Tavi Clutch - Right",
        ]);
        assert_eq!(w.found.all().len(), 1, "another maker's half and held things stay apart");
        assert_eq!(w.card("Tavi Studs (left)").title.as_deref(), Some("Tavi Studs"));
        assert_eq!(w.click("Tavi Studs (left)", &legacy()), ["Tavi Studs (left)", "Tavi Studs (right)"]);
        // with a HUD beside them
        let w = wardrobe(&[
            "#odds | Tavi Studs (left)",
            "#odds | Tavi Studs (right)",
            "#odds | Tavi Studs HUD | hud",
            "#odds | Vela Coat",
        ]);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(w.click("Tavi Studs (left)", &legacy()).len(), 3);
    }

    #[test]
    fn a_man_s_body_never_picks_what_may_be_a_woman_s() {
        let man = wearing(Some(Brand::Legacy), &[fit::MALE]);
        let w = wardrobe(&["Odell Vest | Odell Vest - Legacy", "Odell Vest | Odell Vest - Legacy Perky"]);
        assert_eq!(w.click("Odell Vest - Legacy", &man), ["asks"]);
        assert_eq!(w.click("Odell Vest - Legacy", &legacy()), ["Odell Vest - Legacy Perky"]);
        let w = wardrobe(&["Odell Vest | Odell Vest - Legacy F", "Odell Vest | Odell Vest - Reborn"]);
        assert_eq!(w.click("Odell Vest - Legacy F", &man), ["asks"]);
        let w = wardrobe(&["Odell Vest | Odell Vest - Legacy", "Odell Vest | Odell Vest - Reborn"]);
        assert_eq!(w.click("Odell Vest - Legacy", &man), ["Odell Vest - Legacy"]);
        let w = wardrobe(&["Odell Vest | Odell Vest - Legacy F", "Odell Vest | Odell Vest - Legacy M"]);
        assert_eq!(w.click("Odell Vest - Legacy F", &man), ["Odell Vest - Legacy M"]);
        // the letter before a body's own name
        let w = wardrobe(&[
            "Odell Vest | Odell Vest - F Legacy",
            "Odell Vest | Odell Vest - F Freya",
            "Odell Vest | Odell Vest - M Jake",
        ]);
        assert_eq!(w.rows("Odell Vest - M Jake"), ["Body: Freya, Jake, Legacy"]);
        assert_eq!(
            w.click("Odell Vest - M Jake", &wearing(Some(Brand::Belleza), &["jake"])),
            ["Odell Vest - M Jake"]
        );
    }

    #[test]
    fn a_hair_is_one_card_whatever_its_store_calls_it() {
        let w = wardrobe(&[
            "Oban - Veska (Deluxe) | Oban - Veska - (S Head/M Breast)",
            "Oban - Veska (Deluxe) | Oban - Veska - (S Head/L Breast)",
            "Oban - Veska (Deluxe) | Oban - Veska - (L Head/M Breast)",
            "Oban - Veska (Deluxe) | Oban - Veska - (L Head/L Breast)",
            "Oban - Veska (Deluxe) | Oban - Veska Bangs",
            "Oban - Veska (Deluxe) | Oban - Veska [HUD] | hud",
        ]);
        assert_eq!(w.found.all().len(), 1);
        let card = w.card("Oban - Veska - (S Head/M Breast)");
        assert_eq!(card.rows.len(), 2);
        assert_eq!((card.extras.len(), card.huds.len()), (1, 1));
        assert!(card.extras[0].on, "bangs");
        // the styles of one hair, its horns and the fur of its bun
        let w = wardrobe(&[
            "Juna Hair | Juna Hair S",
            "Juna Hair | Juna Hair M",
            "Juna Hair | Juna Hair Loose S",
            "Juna Hair | Juna Hair Loose M",
            "Juna Hair | Juna Horns",
            "Juna Hair | Juna Bun Strap",
        ]);
        assert_eq!(w.rows("Juna Hair S"), ["Size Size: S, M", "Choice: , Loose"]);
        let labels: Vec<&str> = w.card("Juna Hair S").extras.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Horns", "Bun Strap"]);
        assert_eq!(w.titles(), ["Juna Hair", "Juna Horns"]);
        // two hairs of one store stay two, and so do two colour packs
        let w = wardrobe(&[
            "#hair / Oban | Oban / Veska / S",
            "#hair / Oban | Oban / Veska / M",
            "#hair / Oban | Oban / Tessa / S",
            "#hair / Oban | Oban / Tessa / M",
        ]);
        assert_eq!(w.found.all().len(), 2);
    }

    #[test]
    fn a_hair_sold_with_and_without_bangs_has_a_row_for_them() {
        let w = wardrobe(&[
            "Orla - Hysta | Orla - Hysta (Bangs)",
            "Orla - Hysta | Orla - Hysta (Side Bangs)",
            "Orla - Hysta | Orla - Hysta (No Bangs)",
        ]);
        let card = w.card("Orla - Hysta (Bangs)");
        assert_eq!((card.members.len(), card.rows[0].kind, card.extras.len()), (3, RowKind::Pair, 0));
        assert!(card.rows[0].values.starts_with(&["Bangs".to_string(), "No Bangs".to_string()]));
        let w = wardrobe(&["Tavi Hair | Tavi Hair - Fringe - S", "Tavi Hair | Tavi Hair - No Fringe - S"]);
        assert_eq!(w.rows("Tavi Hair - Fringe - S"), ["Pair: Fringe, No Fringe"]);
    }

    #[test]
    fn a_hair_in_an_outfit_takes_nothing_in() {
        let w = wardrobe(&[
            "Orla Outfit | Orla Dress - Legacy",
            "Orla Outfit | Orla Dress - Reborn",
            "Orla Outfit | Orla Boots",
            "Orla Outfit | Orla Hair",
            "Orla Outfit | Orla Choker",
        ]);
        assert_eq!(w.titles(), ["Orla Boots", "Orla Choker", "Orla Dress", "Orla Hair"]);
        assert!(w.found.all().iter().all(|g| g.extras.is_empty()));
    }

    #[test]
    fn colours_are_no_variations_of_each_other() {
        // the user's own copies: the same items by name in a subfolder
        let w = wardrobe(&[
            "Kira Top | Kira Top - Legacy",
            "Kira Top | Kira Top - Reborn",
            "Kira Top / silver one | Kira Top - Legacy",
            "Kira Top / #variations / mine 2 | Kira Top - Legacy",
        ]);
        let labels: Vec<&str> = w.card("Kira Top - Legacy").variations.iter().map(|v| v.label.as_str()).collect();
        assert_eq!(labels, ["mine 2", "silver one"]);
        // another colour in a subfolder holds other items
        let w = wardrobe(&[
            "Velka Dress | Velka Dress Black - Legacy",
            "Velka Dress | Velka Dress Black - Reborn",
            "Velka Dress / White | Velka Dress White - Legacy",
            "Velka Dress / White | Velka Dress White - Reborn",
        ]);
        assert_eq!(w.found.all().len(), 2);
        assert!(w.found.all().iter().all(|g| g.variations.is_empty() && g.copies.is_empty()));
        // one product in two folders of the user's, each with a copy
        let w = wardrobe(&[
            "Tavi Tights / one | Tavi Tights - Legacy",
            "Tavi Tights / one | Tavi Tights HUD | hud",
            "Tavi Tights / two | Tavi Tights - Legacy",
        ]);
        assert_eq!(w.titles(), ["Tavi Tights"]);
        assert_eq!(w.card("Tavi Tights HUD").variations.len(), 1);
    }

    #[test]
    fn a_sign_before_a_number_tells_two_names_apart() {
        let w = wardrobe(&[
            "Tarn Lashes | Tarn Lashes [15]",
            "Tarn Lashes | Tarn Lashes [-15]",
            "Tarn Lashes | Tarn Lashes [15] (add me)",
        ]);
        let card = w.card("Tarn Lashes [15]");
        assert_eq!(card.members.len(), 2);
        assert_eq!(card.copies.len(), 1, "only the packaging differs");
    }

    #[test]
    fn legacy_on_a_thing_nobody_wears_is_its_material() {
        let w = wardrobe(&["Ostra Lantern | Ostra Lantern", "Ostra Lantern | Ostra Lantern (Legacy)"]);
        let card = w.card("Ostra Lantern");
        assert!(card.rows.iter().all(|r| r.kind != RowKind::Body), "{:?}", card.rows);
        assert!(card.fits.iter().all(Vec::is_empty));
        assert_eq!(w.click("Ostra Lantern", &legacy()), ["asks"]);
    }

    #[test]
    fn a_product_sorted_into_folders_is_one_and_a_wardrobe_is_not() {
        let bodies = wardrobe(&[
            "Vex Outfit / Legacy | Vex Top - Legacy",
            "Vex Outfit / Legacy | Vex Pants - Legacy",
            "Vex Outfit / Reborn | Vex Top - Reborn",
            "Vex Outfit / Reborn | Vex Pants - Reborn",
            "Vex Outfit / HUD | Vex Outfit HUD | hud",
            "Vex Outfit / Alphas | Vex Alpha - Legacy | alpha",
            "Vex Outfit / Alphas | Vex Alpha - Reborn | alpha",
        ]);
        assert_eq!(bodies.titles(), ["Vex Pants", "Vex Top"]);
        assert_eq!(
            bodies.click("Vex Top - Legacy", &legacy()),
            ["Vex Top - Legacy", "Vex Outfit HUD", "Vex Alpha - Legacy"]
        );
        let pieces = wardrobe(&[
            "Kira Set / Top | Kira Top - Legacy",
            "Kira Set / Top | Kira Top - Reborn",
            "Kira Set / Skirt | Kira Skirt",
            "Kira Set / HUD | Kira Set HUD | hud",
            "Kira Set / Alpha | Kira Skirt Alpha | alpha",
        ]);
        assert_eq!(pieces.titles(), ["Kira Skirt", "Kira Top"]);
        assert_eq!(
            pieces.click("Kira Skirt", &legacy()),
            ["Kira Skirt", "Kira Set HUD", "Kira Skirt Alpha"]
        );
        // clothes of several stores, sorted by the user
        let sorted = wardrobe(&[
            "My Clothes / Legacy | Kira Top - Legacy",
            "My Clothes / Legacy | *Odell Leather Dress",
            "My Clothes / Legacy | *Brisk Metals HUD | hud",
            "My Clothes / Legacy | *Brisk Shoulders | alpha",
            "My Clothes / Reborn | Kira Top - Reborn",
            "My Clothes / Reborn | *Halden Jeans",
        ]);
        assert!(sorted.found.all().iter().all(|g| g.huds.is_empty() && g.alphas.is_empty()));
        assert_eq!(sorted.titles().len(), 5);
        // a piece's word alone names no product
        let tops = wardrobe(&[
            "Kira Outfit / Top | Top - Legacy",
            "Kira Outfit / Top | Top - Reborn",
            "Odell Outfit / Top | Top - Legacy",
            "Odell Outfit / Top | Top - Reborn",
        ]);
        assert_eq!(tops.found.all().len(), 2);
    }

    #[test]
    fn makeup_is_one_card_with_its_colours_numbers_and_strengths() {
        let w = wardrobe(&[
            "Tarn Lipstick | Tarn Lipstick Red | tattoo",
            "Tarn Lipstick | Tarn Lipstick Red Sheer | tattoo",
            "Tarn Lipstick | Tarn Lipstick Rose | tattoo",
            "Tarn Lipstick | Tarn Lipstick Rose Sheer | tattoo",
        ]);
        assert_eq!(w.rows("Tarn Lipstick Red"), ["Colour: Red, Rose", "Choice: , Sheer"]);
        // the number in front, and two layers of one thing
        let w = wardrobe(&[
            "Tarn Lipgloss | 01 - Tarn Lipgloss | tattoo",
            "Tarn Lipgloss | 02 - Tarn Lipgloss | tattoo",
        ]);
        assert_eq!(w.rows("01 - Tarn Lipgloss"), ["Colour: 01, 02"]);
        let w = wardrobe(&[
            "Tarn Freckles | Tarn Freckles | tattoo",
            "Tarn Freckles | Tarn Freckles 1 | universal",
        ]);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(w.card("Tarn Freckles").members.len(), 2);
        // a dress in two colours is two cards, by its finishes one
        let w = wardrobe(&["Kira Dress | Kira Dress - Red", "Kira Dress | Kira Dress - Blue"]);
        assert_eq!(w.titles().len(), 2);
        let w = wardrobe(&["Lace Top | Lace Top - Lace", "Lace Top | Lace Top - Sheer"]);
        assert_eq!(w.titles(), ["Lace Top"]);
        assert_eq!(w.rows("Lace Top - Lace"), ["Choice: Lace, Sheer"]);
    }

    #[test]
    fn one_difference_makes_one_row() {
        let w = wardrobe(&[
            "Ostra Wings | Ostra Wings Animated Rigged",
            "Ostra Wings | Ostra Wings Static Unrigged",
        ]);
        assert_eq!(w.card("Ostra Wings Animated Rigged").rows.len(), 1);
        // a cape for every body and its clasp cut for two are two things
        let w = wardrobe(&[
            "Zilla Cape | Zilla Cape",
            "Zilla Cape | Zilla Cape Clasp - Legacy",
            "Zilla Cape | Zilla Cape Clasp - Reborn",
        ]);
        assert_eq!(w.titles(), ["Zilla Cape", "Zilla Cape Clasp"]);
    }

    #[test]
    fn the_box_of_a_pack_is_no_version_of_its_pieces() {
        let mut lines = vec![
            "Vantar Drift (Basic Pack) | Vantar Drift (Basic Pack) V1",
            "Vantar Drift (Basic Pack) | Vantar Drift - S Head - S Breast",
            "Vantar Drift (Basic Pack) | Vantar Drift - S Head - L Breast",
            "Vantar Drift (Basic Pack) | Vantar Drift - L Head - L Breast",
        ];
        let w = wardrobe(&lines);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(w.rows("Vantar Drift - S Head - S Breast").len(), 2, "head and breast");
        let pack = w.id("Vantar Drift (Basic Pack) V1");
        assert!(w.found.card_of(pack).is_none() && !w.found.hidden(pack), "in sight by itself");
        // releases of the pack itself, with no pieces beside them
        lines.truncate(1);
        lines.push("Vantar Drift (Basic Pack) | Vantar Drift (Basic Pack) V2");
        assert_eq!(wardrobe(&lines).rows("Vantar Drift (Basic Pack) V1"), ["Choice Version: V1, V2"]);
    }

    #[test]
    fn a_box_still_to_unpack_delivered_twice_is_one_card() {
        let w = wardrobe(&[
            "Mail | Tavi Parcel Gown (wear to unpack)",
            "Mail | Tavi Parcel Gown (wear to unpack)",
            "Mail | *Tavi Parcel Gown (wear to unpack)",
            "Older | Tavi Parcel Gown (wear to unpack)",
        ]);
        assert_eq!(w.titles().len(), 3, "another maker's and another folder's stay apart");
        let copies: Vec<usize> = w.found.all().iter().map(|g| g.copies[0].1.len()).collect();
        assert_eq!(copies, [1]);
    }

    #[test]
    fn the_pieces_of_a_mesh_heads_folder_belong_together() {
        let w = wardrobe(&[
            "Lelutka Oriel Head | Lelutka EvoX - Oriel",
            "Lelutka Oriel Head | Eyes - Lelutka EvoX",
            "Lelutka Oriel Head | Teeth - Lelutka EvoX",
            "Lelutka Oriel Head | Teeth crooked - Lelutka EvoX",
            "Lelutka Oriel Head | Lelutka EvoX HUD | hud",
        ]);
        let teeth = w.card("Teeth - Lelutka EvoX");
        assert_eq!(teeth.members.len(), 2);
        for name in ["Teeth - Lelutka EvoX", "Eyes - Lelutka EvoX", "Lelutka EvoX - Oriel"] {
            assert_eq!(w.names(&w.card(name).huds), ["Lelutka EvoX HUD"], "{name}");
        }
        // makeup of several makers for one head
        let w = wardrobe(&[
            "Lelutka | Kira Lipstick - Lelutka EvoX",
            "Lelutka | Mora Blush - Lelutka EvoX",
            "Lelutka | Kira Lipstick HUD | hud",
        ]);
        assert_eq!(w.found.all().len(), 1, "the HUD goes with the lipstick alone");
    }

    #[test]
    fn a_skins_soft_layer_is_a_style_of_it() {
        let w = wardrobe(&[
            "Tarn Dawn Skin Cream | Tarn Dawn Blend Cream | tattoo",
            "Tarn Dawn Skin Cream | Tarn Dawn Blend SOFT Cream | tattoo",
            "Tarn Dawn Skin Cream | Tarn Dawn Skin Cream | skin",
        ]);
        let card = w.card("Tarn Dawn Blend Cream");
        assert_eq!((card.members.len(), card.rows.len()), (2, 1));
    }

    #[test]
    fn a_loose_hud_goes_with_the_piece_whose_words_it_says() {
        let w = wardrobe(&[
            "#mix | Little Fjord - Juna Dress",
            "#mix | Little Fjord - Tavi Skirt",
            "#mix | Little Fjord - Juna Dress HUD | hud",
            "#mix | Little Fjord - Odell Boots HUD | hud",
            "#mix | Little Fjord Alpha | alpha",
        ]);
        assert_eq!(
            w.names(&w.card("Little Fjord - Juna Dress").huds),
            ["Little Fjord - Juna Dress HUD"]
        );
        assert_eq!(w.found.all().len(), 1, "the maker's name alone hangs nothing");
    }

    #[test]
    fn optional_parts_are_switches_of_the_piece() {
        let w = wardrobe(&[
            "Perrin Heels | Perrin Heels - Legacy",
            "Perrin Heels | Perrin Heels - Reborn",
            "Perrin Heels | Perrin Heels - Ankle Lock",
            "Perrin Heels | Perrin Heels Sparkle Script",
        ]);
        assert_eq!(w.found.all().len(), 1);
        let card = w.card("Perrin Heels - Legacy");
        let labels: Vec<&str> = card.extras.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels.len(), 2, "{labels:?}");
        assert!(card.extras.iter().all(|e| !e.on && !e.alone));
        assert_eq!(w.click("Perrin Heels - Legacy", &legacy()), ["Perrin Heels - Legacy"]);
    }

    #[test]
    fn layers_of_one_skin_and_a_version_by_its_folder() {
        let w = wardrobe(&[
            "Tarn Sella | Tarn Sella Skin Milk | skin",
            "Tarn Sella | Tarn Sella Skin Milk 1 | tattoo",
        ]);
        let rows = &w.card("Tarn Sella Skin Milk").rows;
        assert_eq!((rows.len(), rows[0].kind, rows[0].values.len()), (1, RowKind::Choice, 2));
        // the same items in a folder of their own: a variation called like it
        let w = wardrobe(&[
            "Velka Shirt | Velka Shirt - Legacy",
            "Velka Shirt | Velka Shirt - Reborn",
            "Velka Shirt / snow one | Velka Shirt - Legacy",
        ]);
        let card = w.card("Velka Shirt - Reborn");
        assert_eq!(card.variations.iter().map(|v| v.label.as_str()).collect::<Vec<_>>(), ["snow one"]);
        assert_eq!(w.rows("Velka Shirt - Reborn"), ["Body: Legacy, Reborn"]);
    }

    #[test]
    fn a_name_of_one_kanji_is_a_name() {
        let w = wardrobe(&["Halden Shop | 靴 Legacy", "Halden Shop | 靴 Reborn", "Halden Shop | 靴 HUD | hud"]);
        assert_eq!(w.titles(), ["靴"]);
        assert_eq!(w.click("靴 Legacy", &legacy()), ["靴 Legacy", "靴 HUD"]);
    }

    #[test]
    fn the_cards_are_the_same_when_the_names_are_known() {
        let w = wardrobe(&[
            "Kira - Juna Bodysuit (Lace) | Legacy",
            "Kira - Juna Bodysuit (Lace) | Reborn",
            "Odell Hair | Odell Hair S",
            "Odell Hair | Odell Hair M",
            "Odell Hair | Odell Crown",
        ]);
        let (data, mut stems) = (Data::default(), Stems::new());
        let first = find(&w.inv, &data, &mut stems);
        let titled = |stems: &Stems| stems.values().filter(|(_, read)| !read.reading.title.is_empty()).count();
        assert_eq!(titled(&stems), 4, "two folders, the hair and the crown; \"Legacy\" has none");
        assert_eq!(find(&w.inv, &data, &mut stems), first);
        assert_eq!(first, w.found);
        assert_eq!(titled(&stems), 4);
    }

    #[test]
    fn halves_are_found_beside_a_size_in_letters() {
        let sizes = |lines: &[&str], halves: usize| {
            let w = wardrobe(lines);
            assert_eq!(w.found.all().len(), 1, "{lines:?}");
            let card = &w.found.all()[0];
            assert_eq!(card.rows.iter().map(|r| r.kind).collect::<Vec<_>>(), [RowKind::Size], "{lines:?}");
            assert_eq!(card.members.len(), halves);
            assert_eq!(card.together.len(), halves, "{lines:?}");
            for (left, right) in &card.together {
                let left = name_of(&w.inv, *left);
                let other = match left.strip_suffix('L').filter(|_| !left.contains("Left")) {
                    Some(name) => format!("{name}R"),
                    None => left.replace("Left", "Right"),
                };
                assert_eq!(w.names(right), [other]);
            }
            assert_eq!(w.wears(card, &legacy()), ["asks"]);
            w.titles()
        };
        let titles = sizes(
            &[
                "Kira Glove | Kira Glove - Left - S",
                "Kira Glove | Kira Glove - Left - M",
                "Kira Glove | Kira Glove - Left - L",
                "Kira Glove | Kira Glove - Left - XL",
                "Kira Glove | Kira Glove - Right - S",
                "Kira Glove | Kira Glove - Right - M",
                "Kira Glove | Kira Glove - Right - L",
                "Kira Glove | Kira Glove - Right - XL",
            ],
            4,
        );
        assert_eq!(titles, ["Kira Glove"]);
        let titles = sizes(
            &[
                "Loom Glove | Loom Glove S L",
                "Loom Glove | Loom Glove S R",
                "Loom Glove | Loom Glove M L",
                "Loom Glove | Loom Glove M R",
                "Loom Glove | Loom Glove L L",
                "Loom Glove | Loom Glove L R",
            ],
            3,
        );
        assert_eq!(titles, ["Loom Glove"]);
        sizes(
            &[
                "Mina Ring | Mina Ring [Left] [S]",
                "Mina Ring | Mina Ring [Left] [L]",
                "Mina Ring | Mina Ring [Right] [S]",
                "Mina Ring | Mina Ring [Right] [L]",
            ],
            2,
        );
        // one size alone: the pair goes on at once
        let w = wardrobe(&["Loom Ring | Loom Ring M L", "Loom Ring | Loom Ring M R"]);
        assert_eq!(w.titles(), ["Loom Ring"]);
        assert_eq!(w.click("Loom Ring M L", &legacy()), ["Loom Ring M L", "Loom Ring M R"]);
    }

    #[test]
    fn the_halves_of_a_pair_go_on_together_beside_a_hair() {
        let w = wardrobe(&[
            "Vix Outfit | Vix Hair",
            "Vix Outfit | Vix Gloves Left",
            "Vix Outfit | Vix Gloves Right",
            "Vix Outfit | Vix Earring (L)",
            "Vix Outfit | Vix Earring (R)",
        ]);
        assert_eq!(w.click("Vix Gloves Right", &legacy()), ["Vix Gloves Left", "Vix Gloves Right"]);
        let earring = w.found.all().iter().find(|g| g.members.contains(&w.id("Vix Earring (L)")));
        assert_eq!(
            w.wears(earring.expect("its card"), &legacy()),
            ["Vix Earring (L)", "Vix Earring (R)"]
        );
        // the accessory's own card in a hair's folder
        let w = wardrobe(&[
            "Juna Hair | Juna Hair S",
            "Juna Hair | Juna Hair M",
            "Juna Hair | Juna Earring Left",
            "Juna Hair | Juna Earring Right",
        ]);
        let own = w.found.all().iter().find(|g| g.alone).expect("the earring's own card");
        assert_eq!(w.wears(own, &legacy()), ["Juna Earring Left", "Juna Earring Right"]);
    }

    #[test]
    fn halves_are_found_in_other_languages() {
        for (left, right) in [
            ("Greta Boots Links", "Greta Boots Rechts"),
            ("Elodie Gloves Gauche", "Elodie Gloves Droite"),
            ("Ines Earring Izquierda", "Ines Earring Derecha"),
            ("Hana Glove \u{5de6}", "Hana Glove \u{53f3}"),
        ] {
            let w = wardrobe(&[&format!("Finds | {left}"), &format!("Finds | {right}")]);
            assert_eq!(w.click(right, &legacy()), [left, right]);
        }
    }

    #[test]
    fn cups_in_the_left_and_the_right_hand_ask() {
        let w = wardrobe(&["Coffee | Coffee Cup L", "Coffee | Coffee Cup R"]);
        assert_eq!(w.rows("Coffee Cup L"), ["Pair: L, R"]);
        assert_eq!(w.click("Coffee Cup L", &legacy()), ["asks"]);
    }

    #[test]
    fn a_kind_of_ears_is_a_row() {
        let w = wardrobe(&[
            "Loom Hoops | Hoops Human Ear L",
            "Loom Hoops | Hoops Human Ear R",
            "Loom Hoops | Hoops Elf Ear L",
            "Loom Hoops | Hoops Elf Ear R",
        ]);
        assert_eq!(w.titles(), ["Hoops"]);
        assert_eq!(w.rows("Hoops Elf Ear L"), ["Choice Ears: Elf, Human"]);
        assert_eq!(w.picked("Hoops Elf Ear L", &legacy()), ["Hoops Elf Ear L", "Hoops Elf Ear R"]);
    }

    #[test]
    fn an_alpha_for_another_shape_or_sex_is_never_worn() {
        let w = wardrobe(&[
            "Mira Gown | Mira Gown - Legacy Perky",
            "Mira Gown | Mira Gown - Legacy Bombshell",
            "Mira Gown | Mira Gown Alpha | alpha",
            "Mira Gown | Mira Gown Alpha (Bombshell) | alpha",
        ]);
        assert_eq!(
            w.click("Mira Gown Alpha", &legacy()),
            ["Mira Gown - Legacy Perky", "Mira Gown Alpha"]
        );
        assert_eq!(
            w.picked("Mira Gown - Legacy Bombshell", &legacy()),
            ["Mira Gown - Legacy Bombshell", "Mira Gown Alpha (Bombshell)"]
        );
        let w = wardrobe(&[
            "Draven Jacket | Draven Jacket - Legacy F",
            "Draven Jacket | Draven Jacket Alpha - Legacy M | alpha",
        ]);
        assert_eq!(w.click("Draven Jacket - Legacy F", &legacy()), ["Draven Jacket - Legacy F"]);
        let w = wardrobe(&[
            "Draven Tee | Draven Tee - Legacy",
            "Draven Tee | Draven Tee - Legacy F",
            "Draven Tee | Draven Tee Alpha - Legacy | alpha",
            "Draven Tee | Draven Tee Alpha - Legacy F | alpha",
        ]);
        assert_eq!(
            w.click("Draven Tee - Legacy", &legacy()),
            ["Draven Tee - Legacy F", "Draven Tee Alpha - Legacy F"]
        );
        assert_eq!(
            w.click("Draven Tee - Legacy", &wearing(Some(Brand::Legacy), &[fit::MALE])),
            ["Draven Tee - Legacy", "Draven Tee Alpha - Legacy"]
        );
        // a shape nobody wears nor names comes after the one for all
        let w = wardrobe(&[
            "Oda Top | Oda Top - Legacy Perky",
            "Oda Top | Oda Top Alpha | alpha",
            "Oda Top | Oda Top Alpha - Legacy Petite | alpha",
        ]);
        assert_eq!(w.click("Oda Top Alpha", &legacy()), ["Oda Top - Legacy Perky", "Oda Top Alpha"]);
    }

    #[test]
    fn an_alpha_for_another_head_is_never_worn() {
        let on = |heads: &[&'static str]| Body {
            heads: heads.to_vec(),
            ..legacy()
        };
        let (evox, genus) = (on(&["Lelutka"]), on(&["Genus"]));
        let w = wardrobe(&[
            "Pia Hair | Pia Hair - S",
            "Pia Hair | Pia Hair - M",
            "Pia Hair | Pia head alpha(Lel EvoX UV) | alpha",
        ]);
        let alpha = "Pia head alpha(Lel EvoX UV)";
        assert_eq!(w.names(&w.card("Pia Hair - S").alphas), [alpha], "still offered");
        assert_eq!(w.picked("Pia Hair - S", &genus), ["Pia Hair - S"]);
        assert_eq!(w.picked("Pia Hair - S", &evox), ["Pia Hair - S", alpha]);
        assert_eq!(w.picked("Pia Hair - S", &legacy()), ["Pia Hair - S", alpha], "no head known");
        let both = on(&["Genus", "Lelutka"]);
        assert_eq!(w.picked("Pia Hair - S", &both), ["Pia Hair - S", alpha], "a skin for that head");
        // one for each head, and one for any
        let w = wardrobe(&[
            "Rue Hair | Rue Hair",
            "Rue Hair | Rue Hair Alpha | alpha",
            "Rue Hair | Rue Hair Alpha (EvoX) | alpha",
            "Rue Hair | Rue Hair Alpha (Genus) | alpha",
        ]);
        assert_eq!(w.click("Rue Hair", &genus), ["Rue Hair", "Rue Hair Alpha (Genus)"]);
        assert_eq!(w.click("Rue Hair", &evox), ["Rue Hair", "Rue Hair Alpha (EvoX)"]);
        assert_eq!(w.click("Rue Hair", &on(&["Catwa"])), ["Rue Hair", "Rue Hair Alpha"]);
        // one for several heads
        let w = wardrobe(&["Sol Hat | Sol Hat", "Sol Hat | Sol Hat Alpha (EvoX / Genus) | alpha"]);
        assert_eq!(w.click("Sol Hat", &genus), ["Sol Hat", "Sol Hat Alpha (EvoX / Genus)"]);
        // a thing for another head is the user's choice, its alpha too
        let w = wardrobe(&["Fae Ears | Fae Ears (EvoX)", "Fae Ears | Fae Ears Alpha (EvoX) | alpha"]);
        assert_eq!(w.click("Fae Ears (EvoX)", &genus), ["Fae Ears (EvoX)", "Fae Ears Alpha (EvoX)"]);
        let w = wardrobe(&[
            "Lin Ears | Lin Ears (EvoX)",
            "Lin Ears | Lin Ears (Genus)",
            "Lin Ears | Lin Ears Alpha (EvoX) | alpha",
            "Lin Ears | Lin Ears Alpha (Genus) | alpha",
        ]);
        assert_eq!(w.picked("Lin Ears (EvoX)", &genus), ["Lin Ears (EvoX)", "Lin Ears Alpha (EvoX)"]);
        // "Evo" alone is EvoX, a logo in brackets a head, but one for the
        // body goes on whatever head it names, and a head brings its own
        for name in ["Tia Hair Alpha (EVO)", "Tia Hair Alpha (Logo)", "Tia Hair Alpha (AK)"] {
            let w = wardrobe(&["Tia Hair | Tia Hair", &format!("Tia Hair | {name} | alpha")]);
            assert_eq!(w.click("Tia Hair", &genus), ["Tia Hair"], "{name}");
        }
        let w = wardrobe(&["Moa Top | Moa Top", "Moa Top | Moa Top Alpha (Legacy) (EvoX) | alpha"]);
        assert_eq!(w.click("Moa Top", &genus), ["Moa Top", "Moa Top Alpha (Legacy) (EvoX)"]);
        let w = wardrobe(&["Vela | Vela Head 3.1", "Vela | Vela Head Alpha (EvoX) | alpha"]);
        assert_eq!(w.click("Vela Head 3.1", &genus), ["Vela Head 3.1", "Vela Head Alpha (EvoX)"]);
        // a HUD hides nothing: it goes on as before
        let w = wardrobe(&["Ivy Eyes | Ivy Eyes", "Ivy Eyes | Ivy Eyes (EvoX) HUD | hud"]);
        assert_eq!(w.click("Ivy Eyes", &genus), ["Ivy Eyes", "Ivy Eyes (EvoX) HUD"]);
    }

    #[test]
    fn of_a_version_for_two_bodies_the_worn_one_says_the_alpha() {
        let w = wardrobe(&[
            "Oda Dress | Oda Dress - Legacy / Maitreya",
            "Oda Dress | Oda Dress Alpha - Legacy | alpha",
            "Oda Dress | Oda Dress Alpha - Maitreya | alpha",
        ]);
        let lara = wearing(Some(Brand::Maitreya), &[fit::LARA_X]);
        assert_eq!(w.click("Oda Dress - Legacy / Maitreya", &lara)[1..], ["Oda Dress Alpha - Maitreya"]);
        assert_eq!(
            w.click("Oda Dress - Legacy / Maitreya", &legacy())[1..],
            ["Oda Dress Alpha - Legacy"]
        );
    }

    #[test]
    fn the_alpha_and_the_hud_follow_the_values_picked() {
        let w = wardrobe(&[
            "Raven Heels | Raven Heels - Legacy - High",
            "Raven Heels | Raven Heels - Legacy - Mid",
            "Raven Heels | Raven Heels Alpha High | alpha",
            "Raven Heels | Raven Heels Alpha Mid | alpha",
        ]);
        for height in ["High", "Mid"] {
            let (heels, alpha) = (format!("Raven Heels - Legacy - {height}"), format!("Raven Heels Alpha {height}"));
            assert_eq!(w.picked(&heels, &legacy()), [heels, alpha]);
        }
        let w = wardrobe(&[
            "Raven Belt | Raven Belt [S]",
            "Raven Belt | Raven Belt [M]",
            "Raven Belt | Raven Belt Alpha [S] | alpha",
            "Raven Belt | Raven Belt Alpha [M] | alpha",
        ]);
        assert_eq!(w.picked("Raven Belt [M]", &legacy()), ["Raven Belt [M]", "Raven Belt Alpha [M]"]);
        let w = wardrobe(&[
            "Raven Skirt | Raven Skirt Short - Legacy",
            "Raven Skirt | Raven Skirt Long Alpha | alpha",
        ]);
        assert_eq!(w.click("Raven Skirt Short - Legacy", &legacy()), ["Raven Skirt Short - Legacy"]);
        let w = wardrobe(&[
            "Koda Jeans | Koda Jeans - Legacy",
            "Koda Jeans | Koda Jeans Ripped - Legacy",
            "Koda Jeans | Koda Jeans HUD | hud",
            "Koda Jeans | Koda Jeans Ripped HUD | hud",
        ]);
        assert_eq!(
            w.picked("Koda Jeans - Legacy", &legacy()),
            ["Koda Jeans - Legacy", "Koda Jeans HUD"]
        );
        assert_eq!(
            w.picked("Koda Jeans Ripped - Legacy", &legacy()),
            ["Koda Jeans Ripped - Legacy", "Koda Jeans Ripped HUD"]
        );
    }

    #[test]
    fn a_hud_for_one_body_goes_on_with_that_body() {
        let w = wardrobe(&[
            "Mira Dress | Mira Dress - Legacy",
            "Mira Dress | Mira Dress - Maitreya",
            "Mira Dress | Mira Dress HUD - Legacy | hud",
            "Mira Dress | Mira Dress HUD - Maitreya | hud",
        ]);
        for body in ["Legacy", "Maitreya"] {
            let (dress, hud) = (format!("Mira Dress - {body}"), format!("Mira Dress HUD - {body}"));
            assert_eq!(w.picked(&dress, &legacy()), [dress, hud]);
        }
        // the user's own pick stays whatever the version is
        let card = w.card("Mira Dress - Legacy");
        let choice = Choice {
            follow_huds: false,
            ..start(&w.inv, &Data::default(), card, &legacy()).choice
        };
        assert_eq!(w.names(&choice.huds), ["Mira Dress HUD - Legacy"]);
        let none = Choice {
            huds: Vec::new(),
            ..choice
        };
        assert_eq!(w.names(&wear_items(card, &none, &legacy())), ["Mira Dress - Legacy"]);
        let w = wardrobe(&["Mira Gown | Mira Gown - Legacy", "Mira Gown | Mira Gown HUD - Maitreya | hud"]);
        assert_eq!(w.click("Mira Gown - Legacy", &legacy()), ["Mira Gown - Legacy"]);
        // a word of the product's own name is no body
        let w = wardrobe(&["Lara Boots | Lara Boots - Legacy", "Lara Boots | Lara Boots HUD | hud"]);
        assert_eq!(w.click("Lara Boots - Legacy", &legacy()), ["Lara Boots - Legacy", "Lara Boots HUD"]);
    }

    #[test]
    fn alphas_for_a_part_of_the_body_go_on_where_the_piece_is() {
        let w = wardrobe(&[
            "Raven Outfit | Raven Jacket - Legacy",
            "Raven Outfit | Raven Pants - Legacy",
            "Raven Outfit | Raven Boots - Legacy",
            "Raven Outfit | Raven Alpha Feet | alpha",
            "Raven Outfit | Raven Alpha Legs | alpha",
            "Raven Outfit | Raven Alpha Torso | alpha",
        ]);
        for (piece, area) in [("Jacket", "Torso"), ("Pants", "Legs"), ("Boots", "Feet")] {
            let (piece, alpha) = (format!("Raven {piece} - Legacy"), format!("Raven Alpha {area}"));
            assert_eq!(w.click(&piece, &legacy()), [piece, alpha]);
        }
        let parts = [
            "Raven Dress | Raven Dress - Legacy",
            "Raven Dress | Raven Dress Alpha Feet | alpha",
            "Raven Dress | Raven Dress Alpha Lower | alpha",
            "Raven Dress | Raven Dress Alpha Upper | alpha",
        ];
        assert_eq!(
            wardrobe(&parts).click("Raven Dress - Legacy", &legacy())[1..],
            ["Raven Dress Alpha Lower", "Raven Dress Alpha Upper"]
        );
        // one for the half of it beside one for all of it
        let w = wardrobe(&[parts[0], parts[2], "Raven Dress | Raven Dress Alpha | alpha"]);
        assert_eq!(w.click("Raven Dress - Legacy", &legacy())[1..], ["Raven Dress Alpha"]);
        let w = wardrobe(&["Raven Boots | Raven Boots", "Raven Boots | Raven Boots Alpha - Chest | alpha"]);
        assert_eq!(w.click("Raven Boots", &legacy()), ["Raven Boots"]);
        // a way a piece is cut is no part of the body
        let w = wardrobe(&["Kira Knit | Kira Upper Knit Top", "Kira Knit | Kira Upper Knit Top Alpha | alpha"]);
        assert_eq!(w.click("Kira Upper Knit Top", &legacy()).len(), 2);
    }

    #[test]
    fn lingerie_is_the_piece_named_beside_it() {
        let w = wardrobe(&[
            "Yselle Lingerie | Yselle Lingerie Bra",
            "Yselle Lingerie | Yselle Lingerie Panties",
            "Yselle Lingerie | Yselle Lingerie Bra HUD | hud",
            "Yselle Lingerie | Yselle Lingerie Panties HUD | hud",
            "Yselle Lingerie | Yselle Lingerie Bra Alpha | alpha",
            "Yselle Lingerie | Yselle Lingerie Panties Alpha | alpha",
        ]);
        for piece in ["Bra", "Panties"] {
            let name = format!("Yselle Lingerie {piece}");
            assert_eq!(
                w.click(&name, &legacy()),
                [name.clone(), format!("{name} HUD"), format!("{name} Alpha")]
            );
        }
        // the word alone, beside a top: both
        let w = wardrobe(&[
            "Yselle Set | Yselle Top",
            "Yselle Set | Yselle Bra",
            "Yselle Set | Yselle Panties",
            "Yselle Set | Yselle Top & Lingerie HUD | hud",
        ]);
        for piece in ["Yselle Top", "Yselle Bra", "Yselle Panties"] {
            assert_eq!(w.click(piece, &legacy()), [piece, "Yselle Top & Lingerie HUD"]);
        }
    }

    #[test]
    fn a_hud_or_an_alpha_of_another_product_hangs_on_nothing() {
        let alone = |lines: &[&str], parts: &[&str]| {
            let w = wardrobe(lines);
            for part in parts {
                assert_eq!(w.found.card_of(w.id(part)), None, "{part}");
            }
        };
        // three products in a folder of favourites
        alone(
            &[
                "Favorites | *Vix - Nerina Dress - Legacy",
                "Favorites | *Loom - Aria Boots - Legacy",
                "Favorites | *Kestrel - Mori Alpha | alpha",
            ],
            &["Kestrel - Mori Alpha"],
        );
        // a folder of one maker's products
        alone(
            &[
                "Loom | Loom Aria Dress - Legacy",
                "Loom | Loom Belle Dress - Legacy",
                "Loom | Loom Cleo Alpha | alpha",
            ],
            &["Loom Cleo Alpha"],
        );
        // the same in one named after nothing they are
        for folder in ["Dresses", "New Folder", "December 2026", "Loom Stuff"] {
            let lines = [
                "Loom Aria Dress - Legacy",
                "Loom Belle Dress - Legacy",
                "Loom Cleo Alpha | alpha",
                "Loom Cleo HUD | hud",
            ];
            let lines = lines.map(|line| format!("{folder} | {line}"));
            alone(&lines.each_ref().map(String::as_str), &["Loom Cleo Alpha", "Loom Cleo HUD"]);
        }
        alone(
            &[
                "Dresses | Loom Aria Outfit - Legacy",
                "Dresses | Loom Belle Dress - Legacy",
                "Dresses | Loom Cleo Alpha | alpha",
            ],
            &["Loom Cleo Alpha"],
        );
        alone(
            &[
                "New stuff | Fae Moonlit Dress",
                "New stuff | Zed Leather Boots",
                "New stuff | Fae Moonlit Boots HUD | hud",
                "New stuff | Fae Moonlit Boots Alpha | alpha",
            ],
            &["Fae Moonlit Boots HUD", "Fae Moonlit Boots Alpha"],
        );
        // on a shelf
        alone(
            &[
                "#clothing | Fae Moonlit Dress - Legacy",
                "#clothing | Fae Moonlit Dress - Reborn",
                "#clothing | Fae Moonlit Boots HUD | hud",
                "#clothing | Fae Moonlit Boots Alpha - Legacy | alpha",
                "#clothing | Vix Noir Top",
                "#clothing | Vix Noir Jeans HUD | hud",
            ],
            &["Fae Moonlit Boots HUD", "Fae Moonlit Boots Alpha - Legacy", "Vix Noir Jeans HUD"],
        );
        alone(
            &[
                "#accessories | Vale Koer Lace Gloves",
                "#accessories | Vale Koer Lace Stockings HUD | hud",
                "#accessories | Vale Koer Lace Body Alpha | alpha",
                "#accessories | Vale Koer Cap",
                "#accessories | Vale Koer Track Pants HUD | hud",
            ],
            &[
                "Vale Koer Lace Stockings HUD",
                "Vale Koer Lace Body Alpha",
                "Vale Koer Track Pants HUD",
            ],
        );
        let w = wardrobe(&[
            "#clothing | Loom Rosie Dress - Legacy",
            "#clothing | Loom Rosie Boots - Legacy",
            "#clothing | Loom Rosie Boots HUD | hud",
            "#clothing | Loom Marie Dress HUD | hud",
        ]);
        assert_eq!(
            w.click("Loom Rosie Boots - Legacy", &legacy()),
            ["Loom Rosie Boots - Legacy", "Loom Rosie Boots HUD"]
        );
        assert_eq!(w.found.card_of(w.id("Loom Rosie Dress - Legacy")), None);
        assert_eq!(w.found.card_of(w.id("Loom Marie Dress HUD")), None);
        // the HUD called like the folder is for all of the maker's there
        let w = wardrobe(&[
            "[Vix] Da-orry Rings | [Vix] Darry Rings",
            "[Vix] Da-orry Rings | [Vix] Dorry Rings",
            "[Vix] Da-orry Rings | *[Kestrel] Pella Hat",
            "[Vix] Da-orry Rings | [Vix] Da-orry Rings - (Fatpack HUD) | hud",
        ]);
        assert_eq!(w.card("[Vix] Darry Rings").huds.len(), 1);
        assert_eq!(w.card("[Vix] Dorry Rings").huds.len(), 1);
        assert_eq!(w.found.card_of(w.id("[Kestrel] Pella Hat")), None);
    }

    #[test]
    fn a_hud_or_an_alpha_that_names_no_other_product_hangs_on_all() {
        let all = |folder: &str, names: [&str; 2], part: &str, kind: &str| {
            let lines = [names[0].to_string(), names[1].to_string(), format!("{part} | {kind}")];
            let lines = lines.map(|line| format!("{folder} | {line}"));
            let w = wardrobe(&lines.each_ref().map(String::as_str));
            for name in names {
                let card = w.card(name);
                assert_eq!(
                    [&card.huds[..], &card.alphas[..]].concat(),
                    [w.id(part)],
                    "{part} on {name} in {folder}"
                );
            }
        };
        let two = ["Loom Aria Dress - Legacy", "Loom Belle Dress - Legacy"];
        for (part, kind) in [
            ("Loom HUD", "hud"),
            ("Loom Texture HUD", "hud"),
            ("Loom Metal HUD", "hud"),
            ("Loom Lace HUD", "hud"),
            ("Alpha", "alpha"),
            ("Loom Body Alpha", "alpha"),
        ] {
            all("Dresses", two, part, kind);
        }
        // the folder of a product, or of a set
        let product = ["Loom Aria Dress - Legacy", "Loom Aria Belt - Legacy"];
        all("Loom Aria Dress", product, "Aria Texture HUD", "hud");
        all("New Folder", product, "Loom Aria Glint HUD", "hud");
        let pieces = ["Loom Aria Dress - Legacy", "Loom Belle Belt - Legacy"];
        all("Loom Aria Dress", pieces, "Loom Glint HUD", "hud");
        all("Loom Midnight Set", pieces, "Loom Glint HUD", "hud");
        all("Loom Midnight", pieces, "Loom Midnight HUD", "hud");
    }

    #[test]
    fn the_alphas_above_folders_of_colours_go_with_each_of_them() {
        let w = wardrobe(&[
            "Vix Nerina Dress | Nerina Dress Alpha - Legacy | alpha",
            "Vix Nerina Dress | Nerina Dress Alpha - Reborn | alpha",
            "Vix Nerina Dress / Black | Nerina Dress Black - Legacy",
            "Vix Nerina Dress / Black | Nerina Dress Black - Reborn",
            "Vix Nerina Dress / White | Nerina Dress White - Legacy",
            "Vix Nerina Dress / White | Nerina Dress White - Reborn",
        ]);
        assert_eq!(w.titles(), ["Nerina Dress Black", "Nerina Dress White"]);
        for colour in ["Black", "White"] {
            let dress = format!("Nerina Dress {colour} - Legacy");
            assert_eq!(w.click(&dress, &legacy()), [dress.as_str(), "Nerina Dress Alpha - Legacy"]);
        }
    }

    #[test]
    fn a_folder_of_alphas_is_no_product() {
        let w = wardrobe(&[
            "Alphas | Feet Alpha | alpha",
            "Alphas | Legs Alpha | alpha",
            "Alphas | Torso Alpha | alpha",
            "Alphas | Loom Aria Dress Alpha | alpha",
        ]);
        assert!(w.found.is_empty());
        let w = wardrobe(&[
            "Aria Alphas | Aria Alpha - Legacy | alpha",
            "Aria Alphas | Aria Alpha - Reborn | alpha",
            "Aria Alphas | Aria Feet Alpha | alpha",
        ]);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(w.rows("Aria Alpha - Legacy"), ["Body: Legacy, Reborn"]);
        assert_eq!(w.found.card_of(w.id("Aria Feet Alpha")), None);
    }

    /// The switches of the card with this item: "Sleeves: Fenna Sleeves",
    /// one that is a card too behind a "+".
    fn parts_of(w: &Wardrobe, name: &str) -> Vec<String> {
        let part = |x: &Extra| {
            let sign = if x.alone { "+" } else { "" };
            format!("{sign}{}: {}", x.label, w.names(&x.members).join(", "))
        };
        w.card(name).extras.iter().map(part).collect()
    }

    #[test]
    fn a_part_goes_on_the_card_of_the_piece_it_is_worn_with() {
        let w = wardrobe(&[
            "Fenna Set | Fenna Dress",
            "Fenna Set | Fenna Top",
            "Fenna Set | Fenna Panties",
            "Fenna Set | Fenna Sleeves",
        ]);
        assert_eq!(w.titles(), ["Fenna Dress", "Fenna Panties", "Fenna Top"]);
        assert_eq!(parts_of(&w, "Fenna Dress"), ["Sleeves: Fenna Sleeves"]);
        assert_eq!(parts_of(&w, "Fenna Top"), ["Sleeves: Fenna Sleeves"]);
        assert_eq!(w.click("Fenna Dress", &legacy()), ["Fenna Dress"], "off until it is picked");
        // the parts of a harness, wherever they are worn
        let w = wardrobe(&["Oban Harness | Oban Harness Top", "Oban Harness | Oban Harness Legs"]);
        assert_eq!(parts_of(&w, "Oban Harness Top").len(), 1);
        // one switch with a row for its colours
        let w = wardrobe(&[
            "Quilla Dress | Quilla Dress - Legacy",
            "Quilla Dress | Pasties - Black | tattoo",
            "Quilla Dress | Pasties - White | tattoo",
        ]);
        assert_eq!(w.titles(), ["Quilla Dress"]);
        assert_eq!(parts_of(&w, "Quilla Dress - Legacy"), ["Pasties: Pasties - Black, Pasties - White"]);
        // the light of a thing, whatever its versions
        let w = wardrobe(&[
            "Zorb Bow | Zorb Bow - Small",
            "Zorb Bow | Zorb Bow - Large",
            "Zorb Bow | Zorb Lighting (ADD ME!) - [optional]",
        ]);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(parts_of(&w, "Zorb Bow - Large").len(), 1);
    }

    #[test]
    fn what_no_name_says_is_a_part_stays_a_card() {
        for lines in [
            // an arm of its own, pasties with nothing they go under
            ["Brisa Set | Brisa Top", "Brisa Set | Brisa Clockwork Arm"],
            ["Pasties | Pasties Heart | tattoo", "Pasties | Pasties Star | tattoo"],
            // another piece's part
            ["Fenna Set | Fenna Top", "Fenna Set | Tavi Sleeves"],
            ["Fenna Set | Fenna Boots", "Fenna Set | Fenna Sleeves"],
            ["Kira Set | Kira Top", "Kira Set | Kira Belt"],
        ] {
            let w = wardrobe(&lines);
            for line in lines {
                let name = line.split(" | ").nth(1).expect("a name");
                let shown = w.found.card_of(w.id(name)).is_none_or(|g| g.members.contains(&w.id(name)));
                assert!(shown, "{name} of {lines:?}");
            }
        }
    }

    #[test]
    fn the_base_of_a_shoe_goes_on_the_shoe() {
        let w = wardrobe(&[
            "Kira Heels | Kira Heels - Legacy",
            "Kira Heels | Kira Heels - Reborn",
            "Kira Heels | Shoebase",
        ]);
        assert_eq!(w.titles(), ["Kira Heels"]);
        assert_eq!(parts_of(&w, "Kira Heels - Legacy").len(), 1);
        assert_eq!(w.click("Kira Heels - Legacy", &legacy()), ["Kira Heels - Legacy"]);
        let w = wardrobe(&["Rosie Oils | Rosie Base Oil", "Rosie Oils | Rosie Night Oil"]);
        assert!(parts_of_all(&w).is_empty());
    }

    /// Every switch of a wardrobe.
    fn parts_of_all(w: &Wardrobe) -> Vec<&str> {
        w.found.all().iter().flat_map(|g| &g.extras).map(|x| x.label.as_str()).collect()
    }

    #[test]
    fn a_bow_to_place_by_hand_goes_on_the_piece_that_has_it() {
        let w = wardrobe(&[
            "Moss Kira Wide Bow Top | Moss - Kira Wide Bow Top",
            "Moss Kira Wide Bow Top | Moss - Kira Wide Bow (unrigged)",
        ]);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(w.found.all()[0].extras[0].members, [w.id("Moss - Kira Wide Bow (unrigged)")]);
        // rigged too it is another piece, and so are unrigged earrings
        let w = wardrobe(&["Moss Kira Set | Moss - Kira Top", "Moss Kira Set | Moss - Kira Earrings (unrigged)"]);
        let earrings = w.id("Moss - Kira Earrings (unrigged)");
        assert!(w.found.card_of(earrings).is_none_or(|g| g.members.contains(&earrings)));
    }

    #[test]
    fn a_hairs_own_parts_are_switches_of_the_hair() {
        let w = wardrobe(&[
            "Juna Hair | Juna Hair S",
            "Juna Hair | Juna Hair M",
            "Juna Hair | Juna Large Buns",
            "Juna Hair | Juna Small Buns",
            "Juna Hair | Juna Snowflake-S",
            "Juna Hair | Juna Snowflake-M",
            "Juna Hair | Juna Headphones",
        ]);
        assert_eq!(w.titles(), ["Juna Hair", "Juna Headphones"]);
        let parts = parts_of(&w, "Juna Hair S");
        assert_eq!(parts.len(), 3, "{parts:?}");
        assert_eq!(parts.iter().filter(|p| p.starts_with('+')).count(), 1, "{parts:?}");
        let own = w.found.of(w.id("Juna Headphones")).expect("a card of its own");
        assert_eq!(w.wears(own, &legacy()), ["Juna Headphones"]);
    }

    #[test]
    fn the_left_and_the_right_of_a_clip_are_one() {
        for (left, right) in [("Moss Hairclip-L", "Moss Hairclip-R"), ("Moss Bow L", "Moss Bow R")] {
            let w = wardrobe(&[
                "Juna Hair | Juna Hair M",
                &format!("Juna Hair | {left}"),
                &format!("Juna Hair | {right}"),
            ]);
            assert_eq!(w.found.all().len(), 2, "{left}");
            let own = w.found.of(w.id(left)).expect("a card of its own");
            assert_eq!(w.wears(own, &legacy()), [left, right]);
        }
        // three sizes are no sides
        let w = wardrobe(&[
            "Juna Hair | Juna Hair M",
            "Juna Hair | Moss Bow S",
            "Juna Hair | Moss Bow M",
            "Juna Hair | Moss Bow L",
        ]);
        assert_eq!(w.card("Moss Bow L").members.len(), 3);
        assert!(w.card("Moss Bow L").together.is_empty());
    }

    #[test]
    fn the_folders_inside_a_product_are_its_own() {
        // a folder that says nothing more, one of masks
        let w = wardrobe(&[
            "Vix Liora Outfit / Models | Liora Outfit L",
            "Vix Liora Outfit / Models | Liora Outfit M",
            "Vix Liora Outfit / Masks and Alphas | Alpha_Liora Outfit | alpha",
        ]);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(w.names(&w.found.all()[0].alphas), ["Alpha_Liora Outfit"]);
        assert!(pieces_folder("Models") && pieces_folder("Wearable Items") && !pieces_folder("Kira Models") && !pieces_folder(""));
        // alphas in a folder of any name, named after the piece
        let w = wardrobe(&[
            "Vix Liora Skirt | Liora Skirt",
            "Vix Liora Skirt / Still to sort | Liora Skirt Alpha | alpha",
        ]);
        assert_eq!(w.names(&w.card("Liora Skirt").alphas), ["Liora Skirt Alpha"]);
    }

    #[test]
    fn the_alphas_of_one_thing_are_one_card() {
        let lines = [
            "Odds | Kira Hip Alpha | alpha",
            "Odds | Kira Bust Alpha | alpha",
            "Odds | Kira Hip+Bust Alpha | alpha",
        ];
        let w = wardrobe(&lines);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(w.found.all()[0].members.len(), 3);
        assert!(wardrobe(&lines[..2]).found.is_empty(), "two are no kit");
        let w = wardrobe(&[lines[0], lines[1], "Odds | *Kira Hip+Bust Alpha | alpha"]);
        assert!(w.found.is_empty(), "of two makers");
    }

    #[test]
    fn a_box_of_something_else_is_not_what_the_huds_go_with() {
        let w = wardrobe(&[
            "Zorb - Shaper HUDs | Zorb - Shaper HUD Large | hud",
            "Zorb - Shaper HUDs | Zorb - Shaper HUD Small | hud",
            "Zorb - Shaper HUDs | Zorb - Shaper Upgrade Box",
        ]);
        assert_eq!(w.found.card_of(w.id("Zorb - Shaper Upgrade Box")), None);
        assert_eq!(w.rows("Zorb - Shaper HUD Large"), ["Size Size: Small, Large"]);
        let w = wardrobe(&["Kira Lunch Box | Kira Lunch Box", "Kira Lunch Box | Kira Lunch Box HUD | hud"]);
        assert_eq!(w.click("Kira Lunch Box", &legacy()), ["Kira Lunch Box", "Kira Lunch Box HUD"]);
        // the box of the pieces beside it is none of them
        let w = wardrobe(&[
            "Kira Jacket | Kira Jacket - Legacy",
            "Kira Jacket | Kira Jacket - Reborn",
            "Kira Jacket | Kira Jacket Box | box",
        ]);
        assert_eq!(w.rows("Kira Jacket - Legacy"), ["Body: Legacy, Reborn"]);
        // "(wear)" is said to the piece
        let w = wardrobe(&[
            "Orla Gown | Orla Gown (wear)",
            "Orla Gown | Orla Gown Train",
            "Orla Gown | Orla Gown HUD | hud",
        ]);
        assert_eq!(w.click("Orla Gown (wear)", &legacy()), ["Orla Gown (wear)", "Orla Gown HUD"]);
    }

    #[test]
    fn a_hairbase_leaves_the_bangs_on_their_hair() {
        let lines = [
            "#hair / Noctis - Elowen | Elowen - S",
            "#hair / Noctis - Elowen | Elowen - M",
            "#hair / Noctis - Elowen | Elowen - Bangs S",
            "#hair / Noctis - Elowen | Elowen - Bangs M",
            "#hair / Noctis - Elowen | Elowen Hairbase | tattoo",
        ];
        for word in ["Elowen", "Elowen Hair"] {
            let lines: Vec<String> = lines.iter().map(|l| l.replace("Elowen -", &format!("{word} -"))).collect();
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            for lines in [&lines[..], &lines[..4]] {
                let w = wardrobe(lines);
                let hair = w.card(&format!("{word} - S"));
                assert_eq!(hair.extras.len(), 1, "{word}");
                assert!(hair.extras[0].on, "{word}");
            }
        }
    }

    #[test]
    fn a_man_s_thing_is_told_by_its_words() {
        let man = wearing(Some(Brand::Legacy), &[fit::MALE]);
        let w = wardrobe(&[
            "Draven Jeans | Draven Mens Jeans - Legacy",
            "Draven Jeans | Draven Mens Jeans - Jake",
        ]);
        assert_eq!(w.rows("Draven Mens Jeans - Legacy"), ["Body: Jake, Legacy M"]);
        assert_eq!(w.click("Draven Mens Jeans - Legacy", &legacy()), ["asks"]);
        assert_eq!(w.click("Draven Mens Jeans - Jake", &man), ["Draven Mens Jeans - Legacy"]);
        // said by the folder, or by the bodies beside it
        for folder in ["Draven Boxers for Men", "Draven Boxers"] {
            let lines = [
                format!("{folder} | Draven Boxers - Legacy"),
                format!("{folder} | Draven Boxers - Gianni"),
            ];
            let w = wardrobe(&[&lines[0], &lines[1]]);
            assert_eq!(w.click("Draven Boxers - Legacy", &legacy()), ["asks"], "{folder}");
        }
        // a body only women have comes with it: the word is a name's
        let w = wardrobe(&["Quiet Men Tee | Quiet Men Tee - Legacy", "Quiet Men Tee | Quiet Men Tee - Reborn"]);
        assert_eq!(w.click("Quiet Men Tee - Legacy", &legacy()), ["Quiet Men Tee - Legacy"]);
        // both sexes in one folder: the body says which
        let w = wardrobe(&[
            "Kira Tee | Kira Tee Mens - Legacy",
            "Kira Tee | Kira Tee Womens - Legacy",
            "Kira Tee | Kira Tee Womens - Reborn",
        ]);
        assert_eq!(w.rows("Kira Tee Mens - Legacy"), ["Body: Legacy, Legacy M, Reborn"]);
        assert_eq!(w.click("Kira Tee Mens - Legacy", &legacy()), ["Kira Tee Womens - Legacy"]);
        assert_eq!(w.click("Kira Tee Mens - Legacy", &man), ["Kira Tee Mens - Legacy"]);
        let w = wardrobe(&[
            "Kira Tee / Men | Kira Tee - Legacy",
            "Kira Tee / Men | Kira Tee - Jake",
            "Kira Tee / Women | Kira Tee - Legacy",
            "Kira Tee / Women | Kira Tee - Reborn",
        ]);
        assert_eq!(w.rows("Kira Tee - Jake"), ["Body: Jake, Legacy, Legacy M, Reborn"]);
        assert!(w.card("Kira Tee - Jake").copies.is_empty());
    }

    #[test]
    fn a_part_sold_beside_a_piece_is_no_version_of_it() {
        for part in ["Buckle", "Lantern", "Prop", "Lace", "Zipper Pull", "Laces", "Petals"] {
            let lines = ["- Legacy", "- Reborn", part].map(|what| format!("Kira Jacket | Kira Jacket {what}"));
            let w = wardrobe(&[&lines[0], &lines[1], &lines[2]]);
            assert_eq!(w.rows("Kira Jacket - Legacy"), ["Body: Legacy, Reborn"], "{part}");
            assert_eq!(w.found.card_of(w.id(&format!("Kira Jacket {part}"))), None, "{part}");
        }
        let w = wardrobe(&["Mori Boots | Mori Boots", "Mori Boots | Mori Boots Spurs"]);
        assert!(w.found.is_empty());
        // a body not known here stays one, where the others have theirs
        for (one, other, new) in [
            ("- Legacy", "- Reborn", "- Zorbax"),
            ("(Legacy)", "(Reborn)", "(Zorbax)"),
            ("Legacy", "Reborn", "Zorbax"),
        ] {
            let lines = [one, other, new].map(|what| format!("Pia Top | Pia Top {what}"));
            let w = wardrobe(&[&lines[0], &lines[1], &lines[2]]);
            assert_eq!(w.rows(&format!("Pia Top {one}")), ["Body: Legacy, Reborn, Zorbax"]);
        }
        // and the one for any body
        let w = wardrobe(&[
            "Pia Top | Pia Top - Legacy",
            "Pia Top | Pia Top - Reborn",
            "Pia Top | Pia Top Classic",
        ]);
        assert_eq!(w.rows("Pia Top Classic"), ["Body: Classic, Legacy, Reborn"]);
        let w = wardrobe(&["Pia Top | Pia Top Lace - Legacy", "Pia Top | Pia Top Sheer - Legacy"]);
        assert_eq!(w.rows("Pia Top Lace - Legacy"), ["Choice: Lace, Sheer"]);
    }

    #[test]
    fn packs_and_designs_are_cards_of_their_own() {
        let w = wardrobe(&[
            "Loom Skirt | Loom Skirt Pack A - Legacy",
            "Loom Skirt | Loom Skirt Pack A - Reborn",
            "Loom Skirt | Loom Skirt Pack B - Legacy",
            "Loom Skirt | Loom Skirt Pack B - Reborn",
            "Loom Skirt | Loom Skirt Pastel Pack - Legacy",
        ]);
        assert_eq!(w.rows("Loom Skirt Pack A - Legacy"), ["Body: Legacy, Reborn"]);
        assert_eq!(w.rows("Loom Skirt Pack B - Legacy"), ["Body: Legacy, Reborn"]);
        assert_eq!(w.found.card_of(w.id("Loom Skirt Pastel Pack - Legacy")), None);
        // colours that are names too, and designs no list knows
        for names in [["Saffron", "Heather"], ["Periwinkle", "Black"]] {
            let lines = names.map(|name| format!("Loom Cardigan | Loom Cardigan {name}"));
            assert!(wardrobe(&[&lines[0], &lines[1]]).found.is_empty(), "{names:?}");
        }
        let lines = ["Velka", "Orsay", "Tamsin"].map(|name| format!("Loom Cardigan | Loom Cardigan {name}"));
        assert!(wardrobe(&[&lines[0], &lines[1], &lines[2]]).found.is_empty());
        // ways of making it stay versions, and so do those of a thing held
        let lines = ["Lace", "Satin", "Sheer"].map(|name| format!("Loom Cardigan | Loom Cardigan {name}"));
        let w = wardrobe(&[&lines[0], &lines[1], &lines[2]]);
        assert_eq!(w.rows("Loom Cardigan Lace"), ["Choice: Lace, Satin, Sheer"]);
        let lines = ["Hang", "Hold", "Cuddle"].map(|name| format!("Loom Plush | Loom Plush {name}"));
        let w = wardrobe(&[&lines[0], &lines[1], &lines[2]]);
        assert_eq!(w.rows("Loom Plush Hold"), ["Choice: Cuddle, Hang, Hold"]);
    }

    #[test]
    fn the_tones_of_a_skin_are_one_card() {
        let w = wardrobe(&[
            "Mira | [Tarn] Mira Skin - Snow - Brows | tattoo",
            "Mira | [Tarn] Mira Skin - Frost - Brows | tattoo",
            "Mira | [Tarn] Mira Skin - Frost - No Brows | tattoo",
            "Mira | [Tarn] Mira Skin - Grey Imp - Brows | tattoo",
        ]);
        assert_eq!(w.titles(), ["Mira Skin"]);
        assert_eq!(
            w.rows("[Tarn] Mira Skin - Snow - Brows"),
            ["Pair: Brows, No Brows", "Choice Tone: Frost, Grey Imp, Snow"]
        );
        let w = wardrobe(&[
            "Lid | Tarn Lid Gleam - Misty Tone | tattoo",
            "Lid | Tarn Lid Gleam - Orchard Tone | tattoo",
        ]);
        assert_eq!(w.titles(), ["Tarn Lid Gleam"]);
        assert_eq!(w.rows("Tarn Lid Gleam - Misty Tone"), ["Choice Tone: Misty, Orchard"]);
        let w = wardrobe(&[
            "Face | Tarn Mira Face K004 A | tattoo",
            "Face | Tarn Mira Face K004 B | tattoo",
            "Face | Tarn Mira Face K010 A | tattoo",
        ]);
        assert_eq!(w.rows("Tarn Mira Face K004 A"), ["Choice Tone: K004, K010", "Choice: A, B"]);
        // the maker's own numbers in front say nothing
        let w = wardrobe(&[
            "Mira | 03 Tarn - Mira - Skin - Snow - clear",
            "Mira | 04 Tarn - Mira - Skin - Snow - w/make",
            "Odra | 05 Genus - Odra - Skin - Snow - clear",
            "Odra | 06 Genus - Odra - Skin - Snow - w/make",
        ]);
        assert_eq!(w.rows("03 Tarn - Mira - Skin - Snow - clear"), ["Pair: clear, w/make"]);
        assert_eq!(w.rows("05 Genus - Odra - Skin - Snow - clear"), ["Pair: clear, w/make"]);
        assert_eq!(w.titles(), ["Odra - Skin - Snow", "Tarn - Mira - Skin - Snow"]);
        // a card that has a row of tones already takes the others
        let w = wardrobe(&[
            "Horns | Tarn - Scalp Layer - Elf - Rose - BOM | tattoo",
            "Horns | Tarn - Scalp Layer - Elf - Sand - BOM | tattoo",
            "Horns | Tarn - Scalp Layer - Elf - Ivory - BOM | tattoo",
            "Horns | Tarn - Scalp Layer - Elf - Peach - BOM | tattoo",
        ]);
        assert_eq!(
            w.rows("Tarn - Scalp Layer - Elf - Rose - BOM"),
            ["Choice Tone: Ivory, Peach, Rose, Sand"]
        );
    }

    #[test]
    fn a_word_that_may_be_a_tone_keeps_other_things_apart() {
        for lines in [
            // clothing
            [
                "Kira | Kira Stockings - Ivory | tattoo",
                "Kira | Kira Stockings - Chocolate | tattoo",
                "Kira | Kira Stockings - Snow | tattoo",
            ],
            ["Kira | Kira Dress - Rose", "Kira | Kira Dress - Ivory", "Kira | Kira Dress - Olive"],
            // one known tone is not enough
            [
                "Kira | Kira Body Paint - Rose | tattoo",
                "Kira | Kira Body Paint - Skull | tattoo",
                "Kira | Kira Body Paint - Tiger | tattoo",
            ],
            // no tones at all
            [
                "Kira | Kira - Two Tone | tattoo",
                "Kira | Kira - Skin Tone | tattoo",
                "Kira | Kira - Half Tone | tattoo",
            ],
            // tattoos by colour, and three makers
            [
                "Kira | Kira Veins - Green | tattoo",
                "Kira | Kira Veins - Purple | tattoo",
                "Kira | Kira Veins - Red | tattoo",
            ],
            [
                "Kira | *Kira Lid - Misty Tone | tattoo",
                "Kira | *Kira Lid - Orchard Tone | tattoo",
                "Kira | *Kira Lid - Pearl Tone | tattoo",
            ],
        ] {
            assert!(wardrobe(&lines).found.is_empty(), "{lines:?}");
        }
        // what the user broke up stays so
        let w = wardrobe(&[
            "Lid | Tarn Lid Gleam - Misty Tone | tattoo",
            "Lid | Tarn Lid Gleam - Orchard Tone | tattoo",
        ]);
        let data = Data {
            variant_split: BTreeSet::from([w.id("Tarn Lid Gleam - Misty Tone")]),
            ..Data::default()
        };
        assert!(groups(&w.inv, &data).is_empty());
    }

    #[test]
    fn the_versions_of_an_object_the_pieces_left_apart_are_one_card() {
        let heads = ["Lelutka F", "Genus Morph F", "Genus Morphtoon F"];
        let lines: Vec<String> = heads
            .iter()
            .flat_map(|head| [format!("({head})"), format!("({head} - Lips +)")])
            .map(|end| format!("Tavi Candy | Tavi Candy {end}"))
            .collect();
        let w = wardrobe(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(w.titles(), ["Tavi Candy"]);
        assert_eq!(
            w.rows("Tavi Candy (Lelutka F)"),
            ["Pair Head: Genus Morph, Genus Morphtoon, Lelutka", "Choice: , Lips +"]
        );
        let w = wardrobe(&["Candy | Tavi Candy (Lelutka F)", "Candy | Odell Candy (Genus Morph F)"]);
        assert!(w.found.is_empty());
        // two shapes may be two things
        let shapes = |names: &[&str]| -> Vec<String> {
            let stand = |name: &&str| [format!("{name} Shape"), format!("{name} Shape - Tall Stand")];
            names
                .iter()
                .flat_map(stand)
                .map(|end| format!("Kira Lamp | Kira Lamp - {end}"))
                .collect()
        };
        let lines = shapes(&["Oval", "Moon", "Star"]);
        let w = wardrobe(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(
            w.rows("Kira Lamp - Oval Shape"),
            ["Choice Shape: Moon, Oval, Star", "Choice: , Tall Stand"]
        );
        let w = wardrobe(&[
            "Kira Poses | Kira Stand Pose - pr3",
            "Kira Poses | Kira Stand Pose - pr4 (chat off)",
            "Kira Poses | Kira Walk Pose - pr4",
        ]);
        assert_eq!(w.titles(), ["Kira Stand Pose", "Kira Walk Pose - pr4"]);
        assert_eq!(w.rows("Kira Stand Pose - pr3"), ["Choice: pr3, pr4 chat off"]);
        let w = wardrobe(&["Kira Collar | FB // Kira Collar", "Kira Collar | PBR // Kira Collar"]);
        assert_eq!(w.rows("FB // Kira Collar"), ["Choice Look: FB, PBR"]);
        let w = wardrobe(&[
            "Kira Tights | Kira Tights - Sheer",
            "Kira Tights | Kira Tights - Ultra Sheer",
            "Kira Tights | Kira Tights - Red",
        ]);
        assert_eq!(w.titles(), ["Kira Tights", "Kira Tights - Red"]);
        // the release only where nothing else tells two apart
        let w = wardrobe(&["Orla | Orla Dance (pr3) - Bounce v7.4", "Orla | Orla Dance (pr4) - Bounce v7.4b"]);
        assert_eq!(w.rows("Orla Dance (pr3) - Bounce v7.4"), ["Choice: pr3, pr4"]);
        assert_eq!(w.titles(), ["Orla Dance - Bounce"]);
    }

    #[test]
    fn the_strengths_the_numbers_and_the_shades_of_a_layer_are_one_card() {
        let w = wardrobe(&[
            "Ink | Kira Rose Ink (faded) -add | tattoo",
            "Ink | Kira Rose Ink (ultra faded) -add | tattoo",
            "Ink | Kira Rose Ink -add | tattoo",
            "Ink | Kira Moon Ink (faded) -add | tattoo",
        ]);
        assert_eq!(w.rows("Kira Rose Ink -add"), ["Choice Strength: , faded, ultra faded"]);
        assert_eq!(w.found.card_of(w.id("Kira Moon Ink (faded) -add")), None);
        let w = wardrobe(&[
            "Kira Kit | Kira Patch // 01 Black | tattoo",
            "Kira Kit | Kira Patch // 02 Black | tattoo",
            "Kira Kit | Kira Patch // 02 White | tattoo",
        ]);
        assert_eq!(w.titles(), ["Kira Patch - Black", "Kira Patch // 02 White"]);
        assert_eq!(w.rows("Kira Patch // 01 Black"), ["Choice Number: 01, 02"]);
        let w = wardrobe(&[
            "Glow | Glow Eyeshadow - 1 Silver - 60% | tattoo",
            "Glow | Glow Eyeshadow - 7 Moss Extra - 60% | tattoo",
            "Glow | Glow Lipstick - 7 Moss Extra - 60% | tattoo",
        ]);
        assert_eq!(w.rows("Glow Eyeshadow - 1 Silver - 60%"), ["Colour: 1 Silver, 7 Moss Extra"]);
        assert_eq!(w.found.card_of(w.id("Glow Lipstick - 7 Moss Extra - 60%")), None);
    }

    #[test]
    fn versions_that_lie_loose_are_one_card_and_the_newest_is_marked() {
        let w = wardrobe(&[
            "#things | 20260105 Kira Tool HUD | hud",
            "#things | 20260212-02 Kira Tool HUD | hud",
            "#things | Kira Album 2026-01-05",
            "#things | Kira Album 2026-02-12",
            "#things | Kira Chair 1",
            "#things | Kira Chair 2",
            "#things | Kira Vase 1.5",
            "#things | Kira Vase 2.5",
            "#things | Kira Coat (Legacy)",
            "#things | Kira Coat (Reborn)",
            "#things | Kira Board v1.1",
            "#things | Kira Board v1.1.1",
            "#things | *Kira Board v1.2",
            "#things | Odell Parka - Red",
            "#things | Odell Parka - Blue",
        ]);
        assert_eq!(w.found.all().len(), 2);
        assert_eq!(w.rows("20260105 Kira Tool HUD"), ["Choice Version: 20260105, 20260212-02"]);
        let card = w.card("20260105 Kira Tool HUD");
        assert_eq!(card.title.as_deref(), Some("Kira Tool HUD"));
        let s = start(&w.inv, &Data::default(), card, &legacy());
        assert!(s.asks);
        assert_eq!(s.choice.picks, [Some(1)]);
        assert_eq!(w.rows("Kira Board v1.1"), ["Choice Version: v1.1, v1.1.1"]);
        let w = wardrobe(&[
            "#layers | Kira Brows 01 (test) | universal",
            "#layers | Kira Brows 01 White (test) | universal",
            "#layers | Kira Brows 02 (test) | universal",
            "#layers | Kira Lashes 02 (test) | universal",
            "#layers | Kira Liner (test 2) | universal",
            "#layers | Kira Liner (test 3) | universal",
            "#layers | Kira Socks 01 | tattoo",
            "#layers | Kira Socks 02 | tattoo",
            "#layers | Kira Scalp 1 (Crown) | alpha",
            "#layers | Kira Scalp 1 (Crown) v2 | alpha",
            "#layers | Kira Scalp 2 (Top) | alpha",
        ]);
        assert_eq!(w.found.all().len(), 3);
        assert_eq!(w.rows("Kira Brows 01 (test)"), ["Choice Number: 01, 02", "Colour: , White"]);
        assert_eq!(w.card("Kira Brows 02 (test)").title.as_deref(), Some("Kira Brows"));
        assert_eq!(w.rows("Kira Liner (test 2)"), ["Choice Version: test 2, test 3"]);
        assert_eq!(w.rows("Kira Scalp 1 (Crown)"), ["Choice Version: , V2"]);
    }

    #[test]
    fn a_hud_of_a_loose_version_goes_with_the_card() {
        let w = wardrobe(&[
            "#things | Juna Lantern Belt V1",
            "#things | Juna Lantern Belt V2",
            "#things | Juna Lantern Belt HUD | hud",
            "#things | Kira Parka",
        ]);
        let card = w.card("Juna Lantern Belt V1");
        assert_eq!(card.members.len(), 2);
        assert_eq!(w.names(&card.huds), ["Juna Lantern Belt HUD"]);
        assert_eq!((w.found.all().len(), card.hud_purposes.len()), (1, 1));
    }

    #[test]
    fn an_a_at_the_end_is_a_letter() {
        let w = wardrobe(&[
            "Loom Freckles | Loom Freckles A - 50% | tattoo",
            "Loom Freckles | Loom Freckles A - 100% | tattoo",
            "Loom Freckles | Loom Freckles B - 50% | tattoo",
            "Loom Freckles | Loom Freckles B - 100% | tattoo",
        ]);
        assert_eq!(w.rows("Loom Freckles A - 50%"), ["Choice Strength: 50%, 100%", "Choice: A, B"]);
    }

    #[test]
    fn a_boot_for_another_body_never_goes_on_unasked() {
        let w = wardrobe(&[
            "Reed Boots | [Slink High] Reed Boots",
            "Reed Boots | [Maitreya] Reed Boots",
            "Reed Boots | [Meshproject] Reed Boots",
        ]);
        assert_eq!(
            w.rows("[Slink High] Reed Boots"),
            ["Body: Maitreya, Slink, TMP", "Choice Feet: , High"]
        );
        assert_eq!(w.click("[Slink High] Reed Boots", &legacy()), ["asks"]);
    }

    #[test]
    fn what_stands_beside_hips_or_sleeves_is_no_piece_they_go_on() {
        for (product, other) in [
            ("Hips", "Bouncer"),
            ("Hips", "Hips Physics"),
            ("Hips", "Resizer Tool"),
            ("Hips", "Tail"),
            ("Hips", "Gift"),
            ("Hips", "Belt"),
            ("Sleeves", "Choker"),
            ("Sleeves", "Gloves"),
        ] {
            let folder = format!("Volt {product}");
            let lines = [
                format!("{folder} | {folder} - Legacy"),
                format!("{folder} | {folder} - Reborn"),
                format!("{folder} | Volt {other}"),
            ];
            let w = wardrobe(&[&lines[0], &lines[1], &lines[2]]);
            let name = format!("{folder} - Legacy");
            assert_eq!(w.card(&name).title.as_deref(), Some(folder.as_str()), "{other}");
            assert_eq!(w.click(&name, &legacy()), [name.as_str()], "{other}");
        }
        let w = wardrobe(&["Volt Demon | Volt Demon Arms - Legacy", "Volt Demon | Volt Demon Horns"]);
        assert!(w.found.is_empty());
        // clothes, and the thing the folder is named after
        for lines in [
            [
                "Volt Harness | Volt Harness Top - Legacy",
                "Volt Harness | Volt Harness Legs - Legacy",
            ],
            ["Ruby Bell | Ruby Bell [Legacy Perky]", "Ruby Bell | Ruby Bell [Legacy Sleeves]"],
        ] {
            let w = wardrobe(&lines);
            let name = lines[0].split(" | ").nth(1).expect("a name");
            assert_eq!(parts_of(&w, name).len(), 1, "{name}");
        }
    }

    #[test]
    fn an_alpha_for_a_body_goes_with_the_piece_that_comes_for_it() {
        let tool = "Maitreya Glute Motion (Right Click > Choose Edit to adjust)";
        let alpha = "Kupra Glute Alpha [Right Click + Add]";
        let lines = [
            format!("Reed Glute | {tool}"),
            "Reed Glute | Kupra - Reed Glute v7.4".to_string(),
            "Reed Glute | Legacy - Reed Glute v7.4".to_string(),
            format!("Reed Glute | {alpha} | alpha"),
        ];
        let w = wardrobe(&[&lines[0], &lines[1], &lines[2], &lines[3]]);
        assert_eq!(w.names(&w.card("Kupra - Reed Glute v7.4").alphas), [alpha]);
        assert_eq!(w.found.card_of(w.id(tool)), None);
        // no piece for that body: by its words, as ever
        let w = wardrobe(&[&lines[0], &lines[2], &lines[3]]);
        assert_eq!(w.names(&w.card(tool).alphas), [alpha]);
    }

    #[test]
    fn the_motifs_of_a_tattoo_are_no_tones() {
        for name in ["Coven Tattoo", "Ink Sweets", "Coven Face Tattoo", "Coven Full Body Tattoo"] {
            let lines = ["Rose", "Snake", "Peach", "Honey"].map(|motif| format!("{name} | {name} - {motif} | tattoo"));
            let w = wardrobe(&[&lines[0], &lines[1], &lines[2], &lines[3]]);
            assert!(w.found.is_empty(), "{name}");
        }
        let w = wardrobe(&[
            "Coven Tattoo | Coven Tattoo - Rose - Faded | tattoo",
            "Coven Tattoo | Coven Tattoo - Rose - Fresh | tattoo",
            "Coven Tattoo | Coven Tattoo - Ghost - Faded | tattoo",
            "Coven Tattoo | Coven Tattoo - Ghost - Fresh | tattoo",
        ]);
        assert_eq!(w.found.all().len(), 2);
        assert_eq!(w.rows("Coven Tattoo - Rose - Faded"), ["Choice: Faded, Fresh"]);
        // a skin worn as a tattoo layer has tones
        let w = wardrobe(&[
            "Mira | Mira Skin Tattoo - Snow | tattoo",
            "Mira | Mira Skin Tattoo - Frost | tattoo",
            "Mira | Mira Skin Tattoo - Grey Imp | tattoo",
        ]);
        assert_eq!(w.rows("Mira Skin Tattoo - Snow"), ["Choice Tone: Frost, Grey Imp, Snow"]);
    }

    #[test]
    fn a_variation_of_the_same_names_is_one_and_called_like_its_folder() {
        for (folder, list) in [
            ("Reed Lantern Dress", ["Reed Lantern Dress - Legacy", "Reed Lantern Dress - Reborn"]),
            ("Mira Skin", ["Mira Skin - Snow | tattoo", "Mira Skin - Frost | tattoo"]),
        ] {
            let own = list.map(|name| format!("{folder} | {name}"));
            let mine = list.map(|name| format!("{folder} / #variations / Evening | {name}"));
            let w = wardrobe(&[&own[0], &own[1], &mine[0], &mine[1]]);
            assert_eq!(w.found.all().len(), 1, "{folder}");
            assert_eq!(w.titles(), [folder]);
            let card = &w.found.all()[0];
            assert_eq!((card.members.len(), card.rows.len(), card.copies.len()), (2, 1, 0), "{folder}");
            let found: Vec<(&str, usize)> = card.variations.iter().map(|v| (v.label.as_str(), v.items.len())).collect();
            assert_eq!(found, [("Evening", 2)], "{folder}");
            assert!(card.variations[0].items.iter().all(|id| w.found.hidden(*id)));
            let mine = Choice {
                variation: Some(0),
                ..Choice::default()
            };
            assert_eq!(wear_items(card, &mine, &Body::default()), card.variations[0].items);
        }
    }

    #[test]
    fn brows_beside_a_skin_leave_its_tones_on_one_card() {
        let list = ["Porcelain", "Honey", "Tan"].map(|tone| {
            let line = |brows: &str| format!("Orla Mirren | [Orla] Mirren Skin EvoX - {tone} - {brows} | tattoo");
            [line("Brows"), line("No Brows")]
        });
        let lines: Vec<&str> = list.iter().flatten().map(String::as_str).collect();
        let w = wardrobe(&lines);
        assert_eq!(w.found.all().len(), 1);
        assert_eq!(
            w.rows("[Orla] Mirren Skin EvoX - Tan - Brows"),
            ["Pair: Brows, No Brows", "Choice Tone: Honey, Porcelain, Tan"]
        );
        // brows sold alone come in colours
        let w = wardrobe(&["Tarn | Tarn Brows - Honey | tattoo", "Tarn | Tarn Brows - Tan | tattoo"]);
        assert_eq!(w.rows("Tarn Brows - Tan"), ["Colour: Honey, Tan"]);
    }
}
