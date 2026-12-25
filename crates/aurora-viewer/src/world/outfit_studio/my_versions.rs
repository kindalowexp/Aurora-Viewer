//! The user's own versions of a product (Outfit Studio, Aurora's own): two
//! of the same top in two colours, from one fatpack HUD. A HUD recolours the
//! object that is worn, and only that one, so a copy of the item keeps the
//! colours picked on it. The copies lie in the product's own folder, under
//! "#variations / <the name the user gave>", with the item's own name: the
//! cards read them there as the user's variations (`variants::Variation`),
//! and any other viewer shows them as plain folders. Only ordinary names go
//! into the inventory; a version's colour dot and whether it shows as a card
//! of its own stay in the Studio's file (`Data::my_versions`), by the
//! version's folder.
//!
//! The rights are the inventory's own (`inventory::actions`): what may not
//! be copied has no versions, and the change itself is planned by the
//! window's own copy (`actions::copy_tree`).

use super::beside;
use super::variants::{Body, Extra, Group};
use super::{Data, ItemMeta, copies, inventory as studio_inv, product, sets};
use crate::text_validation::generated_name;
use crate::world::appearance::{FT_CLOTHING, FT_MY_OUTFITS};
use crate::world::inventory::{FetchState, Inventory, actions};
use aurora_net::inventory::InvItem;
use aurora_net::inventory::operations::{Mutation, Operation};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

/// The folder of a product that holds the user's versions.
pub const FOLDER: &str = "#variations";
/// The longest name the inventory keeps, in bytes (plain ASCII).
const NAME_LEN: usize = 63;
/// The versions the file keeps a colour or a card for.
const MAX_MARKS: usize = 2000;
/// Folders up from an item to its product, or to "#variations".
const MAX_UP: usize = 4;

/// What the Studio knows of a version, by its folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// The dot's colour (`DOTS`, by its id); empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// "Show as its own card".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alone: bool,
}

impl Mark {
    fn is_empty(&self) -> bool {
        self.color.is_empty() && !self.alone
    }
}

/// A colour of the dots: its id in the file, what it looks like, and the
/// words of a version's name that ask for it.
pub struct Dot {
    pub id: &'static str,
    pub rgb: [u8; 3],
    words: &'static [&'static str],
}

/// The dots' small palette, in the order the menu shows it.
pub const DOTS: &[Dot] = &[
    Dot {
        id: "black",
        rgb: [38, 38, 42],
        words: &["black", "noir", "onyx"],
    },
    Dot {
        id: "gray",
        rgb: [138, 140, 146],
        words: &["gray", "grey", "silver", "charcoal"],
    },
    Dot {
        id: "white",
        rgb: [240, 240, 240],
        words: &["white", "cream", "ivory"],
    },
    Dot {
        id: "brown",
        rgb: [128, 84, 54],
        words: &["brown", "tan", "beige", "nude", "camel", "chocolate"],
    },
    Dot {
        id: "red",
        rgb: [214, 58, 58],
        words: &["red", "burgundy", "wine", "crimson", "cherry"],
    },
    Dot {
        id: "orange",
        rgb: [234, 132, 48],
        words: &["orange", "coral", "peach"],
    },
    Dot {
        id: "yellow",
        rgb: [238, 200, 62],
        words: &["yellow", "gold", "mustard", "lemon"],
    },
    Dot {
        id: "green",
        rgb: [72, 164, 92],
        words: &["green", "olive", "mint", "emerald"],
    },
    Dot {
        id: "blue",
        rgb: [66, 122, 220],
        words: &["blue", "navy", "teal", "denim", "turquoise"],
    },
    Dot {
        id: "purple",
        rgb: [146, 88, 206],
        words: &["purple", "violet", "lilac", "plum", "lavender"],
    },
    Dot {
        id: "pink",
        rgb: [236, 126, 176],
        words: &["pink", "rose", "fuchsia", "magenta"],
    },
];

/// What the dot `id` looks like; none for a colour this version does not
/// know.
pub fn rgb(id: &str) -> Option<[u8; 3]> {
    DOTS.iter().find(|dot| dot.id == id).map(|dot| dot.rgb)
}

/// The colour a version's name says ("Dark blue"): its last colour word,
/// the thing itself after what qualifies it.
pub fn guess(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .rev()
        .find_map(|word| DOTS.iter().find(|dot| dot.words.contains(&word)).map(|dot| dot.id))
}

/// Why a piece has no version of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing there to copy: gone, or nothing the avatar wears.
    Nothing,
    /// A shape, a skin, eyes: not a piece a HUD colours.
    BodyPart,
    NoCopy,
    /// The product's folder is not read yet: what it holds is not known.
    Loading,
}

/// Where a piece's versions go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    /// The folder "#variations" lies in, or is made in.
    pub folder: Uuid,
    /// The name of a piece that lies loose, among others or in a folder of
    /// the inventory's own: its versions' folders say whose they are ("Nice
    /// Top - Blue"), where a product's own folder says it for them.
    pub loose: Option<String>,
}

fn name_of(inv: &Inventory, folder: Uuid) -> &str {
    inv.folders.get(&folder).map_or("", |f| f.info.name.as_str())
}

fn above(inv: &Inventory, folder: Uuid) -> Option<Uuid> {
    inv.folders
        .get(&folder)
        .map(|f| f.info.parent)
        .filter(|parent| inv.folders.contains_key(parent))
}

fn loaded(inv: &Inventory, folder: Uuid) -> bool {
    inv.folders.get(&folder).is_some_and(|f| f.state == FetchState::Fetched)
}

/// A folder of one body or size of a product, which counts as the product's
/// folder above it (`variants` reads it the same way).
fn size_folder(name: &str) -> bool {
    let r = product::read_marker(name);
    (!r.bodies.is_empty() || !r.values.is_empty()) && !r.readable() && !r.hud && !r.alpha
}

/// The folder of the product an item in `parent` belongs to: `parent`
/// itself, the one above a body's or a size's folder, and for a version of
/// the user's the one its "#variations" lies in, so that a version of a
/// version lies beside it. `top`: the card's own folder, never left.
pub(super) fn product_folder(inv: &Inventory, parent: Uuid, top: Option<Uuid>) -> Uuid {
    let set_aside = actions::ancestors(inv, parent)
        .take(MAX_UP)
        .find(|at| product::variations_folder(name_of(inv, *at)));
    if let Some(product) = set_aside.and_then(|at| above(inv, at)) {
        return product;
    }
    let mut at = parent;
    for _ in 0..MAX_UP {
        if Some(at) == top || !size_folder(name_of(inv, at)) {
            break;
        }
        match above(inv, at) {
            Some(up) if sets::normal(inv, up, None) && !product::sorting_folder(name_of(inv, up)) => at = up,
            _ => break,
        }
    }
    at
}

/// What lies in a product's folder and in those of its bodies and sizes, the
/// ones `product_folder` steps out of.
pub(super) fn pieces(inv: &Inventory, product: Uuid) -> impl Iterator<Item = &InvItem> {
    let mut folders = vec![product];
    let mut from = 0;
    for _ in 0..MAX_UP {
        let deeper = folders[from..].iter().flat_map(|at| sets::subfolders(inv, *at));
        let deeper: Vec<Uuid> = deeper.filter(|at| size_folder(name_of(inv, *at))).collect();
        from = folders.len();
        folders.extend(deeper);
    }
    let items = folders.into_iter().filter_map(|at| inv.folders.get(&at)).flat_map(|f| &f.items);
    items.filter_map(|id| inv.items.get(id))
}

/// The folder whose name says what an item is: the product's for a version
/// of the user's ("#variations / Blue"), which has the name of a piece
/// there, else the one it lies in. A product of its own under "Variants"
/// keeps its folder.
pub fn version_home(inv: &Inventory, item: &InvItem) -> Uuid {
    let up = above(inv, item.parent).filter(|up| product::variations_folder(name_of(inv, *up)));
    let original = |home: &Uuid| pieces(inv, *home).any(|it| it.asset_type == item.asset_type && it.name == item.name);
    up.and_then(|up| above(inv, up)).filter(original).unwrap_or(item.parent)
}

/// The "#variations" folder of a product, by any of the names it is read by.
fn variations(inv: &Inventory, product: Uuid) -> Option<Uuid> {
    sets::subfolders(inv, product)
        .into_iter()
        .filter(|f| product::variations_folder(name_of(inv, *f)))
        .min_by_key(|f| name_of(inv, *f) != FOLDER)
}

/// Where the versions of `item` go, or why it has none. `top`: the folder
/// of the card it is on (`Group::folder`). What lies in the Library, or
/// anywhere the user cannot add to, has its versions in their own Clothing
/// folder.
pub fn home(inv: &Inventory, item: Uuid, top: Option<Uuid>) -> Result<Home, Refusal> {
    let info = studio_inv::item_info(inv, item).ok_or(Refusal::Nothing)?;
    let parent = inv.items.get(&item).map(|it| it.parent).ok_or(Refusal::Nothing)?;
    if info.is_bodypart() {
        return Err(Refusal::BodyPart);
    }
    // as `actions::copy_tree` checks it
    if !info.copy && !actions::library(inv, item) {
        return Err(Refusal::NoCopy);
    }
    let found = product_folder(inv, parent, top);
    let own = actions::destination(inv, found);
    let folder = if own {
        found
    } else {
        actions::system(inv, FT_CLOTHING).unwrap_or(inv.root)
    };
    if !loaded(inv, folder) || variations(inv, folder).is_some_and(|f| !loaded(inv, f)) {
        return Err(Refusal::Loading);
    }
    let my_outfits = actions::system(inv, FT_MY_OUTFITS);
    let product = own
        && sets::normal(inv, folder, my_outfits)
        && !product::sorting_folder(name_of(inv, folder))
        && (top.is_some_and(|top| actions::under(inv, folder, top)) || sets::product(inv, folder, my_outfits));
    Ok(Home {
        folder,
        loose: (!product).then_some(info.name),
    })
}

/// The name of the folder of the version the user calls `name`.
pub fn folder_name(home: &Home, name: &str) -> String {
    let name = generated_name(name, NAME_LEN);
    let Some(piece) = &home.loose else {
        return name;
    };
    let piece = generated_name(piece, NAME_LEN.saturating_sub(name.len() + 3));
    let piece = piece.trim_end();
    if piece.is_empty() { name } else { format!("{piece} - {name}") }
}

/// Why a version cannot have a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameRefusal {
    Empty,
    Taken,
}

fn named(inv: &Inventory, variations: Uuid, name: &str) -> Option<Uuid> {
    sets::subfolders(inv, variations)
        .into_iter()
        .find(|f| name_of(inv, *f).trim().eq_ignore_ascii_case(name.trim()))
}

/// A folder that holds nothing, as a copy that failed leaves it: the next
/// one of that name goes into it.
fn empty(inv: &Inventory, folder: Uuid) -> bool {
    inv.folders
        .get(&folder)
        .is_some_and(|f| f.state == FetchState::Fetched && f.items.is_empty() && f.children.is_empty())
}

/// Whether a new version can be called `name`.
pub fn name_free(inv: &Inventory, home: &Home, name: &str) -> Result<(), NameRefusal> {
    if generated_name(name, NAME_LEN).is_empty() {
        return Err(NameRefusal::Empty);
    }
    let there = variations(inv, home.folder).and_then(|v| named(inv, v, &folder_name(home, name)));
    if there.is_some_and(|f| !empty(inv, f)) {
        return Err(NameRefusal::Taken);
    }
    Ok(())
}

/// Whether the version in `folder` can be renamed `name`.
pub fn rename_free(inv: &Inventory, folder: Uuid, name: &str) -> Result<(), NameRefusal> {
    let name = generated_name(name, NAME_LEN);
    if name.is_empty() {
        return Err(NameRefusal::Empty);
    }
    let there = above(inv, folder).and_then(|v| named(inv, v, &name));
    if there.is_some_and(|f| f != folder) {
        return Err(NameRefusal::Taken);
    }
    Ok(())
}

/// A copy to make: the folder it goes in, by the id the change asks for
/// (the server's own is in its reply), and the change.
#[derive(Clone, Debug)]
pub struct Plan {
    pub root: Uuid,
    pub change: Mutation,
}

/// The copy of `items` as the version `name`: the folders that are missing,
/// then the items under their own names, planned by the inventory window's
/// own copy, which also checks the rights of each.
pub fn plan(inv: &Inventory, home: &Home, name: &str, items: &[Uuid]) -> Result<Plan, String> {
    let mut change = Mutation::default();
    let folder = |parent: Uuid, name: String| {
        let id = Uuid::new_v4();
        let made = Operation::Folder {
            id,
            parent,
            name,
            type_default: -1,
        };
        (id, made)
    };
    let own = variations(inv, home.folder);
    let variations = own.unwrap_or_else(|| {
        let (id, made) = folder(home.folder, FOLDER.to_owned());
        change.operations.push(made);
        id
    });
    let name = folder_name(home, name);
    let left = own.and_then(|v| named(inv, v, &name)).filter(|f| empty(inv, *f));
    let root = left.unwrap_or_else(|| {
        let (id, made) = folder(variations, name);
        change.operations.push(made);
        id
    });
    for item in items {
        change.copies.extend(actions::copy_tree(inv, *item, root)?.copies);
    }
    change.refresh = vec![home.folder, variations, root];
    Ok(Plan { root, change })
}

/// A version just made, for the window to put on once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub folder: Uuid,
    /// As the user called it.
    pub name: String,
    /// Each piece copied, with its copy.
    pub items: Vec<(Uuid, Uuid)>,
}

/// The copies of `originals` in `folder`; `None` until each has arrived.
pub fn made(inv: &Inventory, folder: Uuid, name: &str, originals: &[Uuid]) -> Option<Made> {
    let mut left: Vec<Uuid> = inv
        .folders
        .get(&folder)?
        .items
        .iter()
        .copied()
        .filter(|id| inv.items.contains_key(id))
        .collect();
    let mut items = Vec::with_capacity(originals.len());
    for original in originals {
        let wanted = inv.items.get(original)?.name.trim();
        let at = left
            .iter()
            .position(|id| inv.items.get(id).is_some_and(|it| it.name.trim() == wanted))?;
        items.push((*original, left.remove(at)));
    }
    (!items.is_empty()).then(|| Made {
        folder,
        name: name.to_owned(),
        items,
    })
}

/// What the app does for a version, asked by the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    /// Copy `items` as the version `name`, then hand it to the window to
    /// put on.
    Make {
        home: Home,
        name: String,
        items: Vec<Uuid>,
    },
    Rename {
        folder: Uuid,
        name: String,
    },
    /// Its folder to the Trash, once nothing of it is worn.
    Delete {
        folder: Uuid,
    },
}

/// A choice of the user about a version, kept in the Studio's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The dot (`DOTS`), or none.
    Color(Uuid, Option<&'static str>),
    Alone(Uuid, bool),
}

impl Change {
    pub fn apply(self, d: &mut Data) {
        match self {
            Change::Color(folder, color) => d.mark_version(folder, |mark| mark.color = color.unwrap_or_default().to_owned()),
            Change::Alone(folder, on) => d.mark_version(folder, |mark| mark.alone = on),
        }
    }
}

impl Data {
    /// The colour of a version's dot, when it has one.
    pub fn version_rgb(&self, folder: Uuid) -> Option<[u8; 3]> {
        self.my_versions.get(&folder).and_then(|mark| rgb(&mark.color))
    }

    /// Whether a version shows as a card of its own.
    pub fn version_alone(&self, folder: Uuid) -> bool {
        self.my_versions.get(&folder).is_some_and(|mark| mark.alone)
    }

    fn mark_version(&mut self, folder: Uuid, change: impl FnOnce(&mut Mark)) {
        if folder.is_nil() {
            return;
        }
        change(self.my_versions.entry(folder).or_default());
        sanitize(&mut self.my_versions);
    }

    /// What the user said of the pieces holds for their copies: the place,
    /// the categories, "This is wearable". The dot starts on the colour the
    /// name says.
    pub fn version_made(&mut self, made: &Made) {
        for (original, copy) in &made.items {
            let Some(meta) = self.items.get(original) else {
                continue;
            };
            let own = ItemMeta {
                categories: meta.categories.clone(),
                declined: meta.declined.clone(),
                place: meta.place,
                wearable: meta.wearable,
                ..Default::default()
            };
            if !own.is_empty() {
                self.items.insert(*copy, own);
            }
        }
        if let Some(color) = guess(&made.name) {
            Change::Color(made.folder, Some(color)).apply(self);
        }
    }

    /// A version in the Trash: nothing more is kept of it.
    pub fn forget_version(&mut self, folder: Uuid) {
        self.my_versions.remove(&folder);
    }
}

/// Brings what a file holds of the versions within its limits, whatever
/// wrote it (`Data::sanitize`): a colour this version does not know stays,
/// for the newer one that wrote it, and draws no dot.
pub fn sanitize(marks: &mut BTreeMap<Uuid, Mark>) {
    marks.remove(&Uuid::nil());
    marks.retain(|_, mark| {
        if mark.color.len() > NAME_LEN {
            mark.color.clear();
        }
        !mark.is_empty()
    });
    while marks.len() > MAX_MARKS {
        marks.pop_last();
    }
}

/// The version an item is a piece of: its folder, right under a
/// "#variations" one.
pub fn version_of(inv: &Inventory, item: Uuid) -> Option<Uuid> {
    let folder = inv.items.get(&item)?.parent;
    let up = above(inv, folder)?;
    product::variations_folder(name_of(inv, up)).then_some(folder)
}

/// Whether a folder the cards read as the user's variation may be renamed
/// or thrown away from the Studio: only one kept under "#variations". A
/// second unpacked box, or a "New Folder" with more in it, is the
/// inventory's to change.
pub fn manageable(inv: &Inventory, folder: Uuid) -> bool {
    above(inv, folder).is_some_and(|up| {
        actions::ancestors(inv, up)
            .take(MAX_UP)
            .any(|at| product::variations_folder(name_of(inv, at)))
    }) && actions::renameable(inv, folder)
}

/// Every item in a version's folder and below it, links included: what its
/// delete takes along.
pub fn contents(inv: &Inventory, folder: Uuid) -> Vec<Uuid> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![folder];
    while let Some(at) = stack.pop() {
        if !seen.insert(at) {
            continue;
        }
        if let Some(f) = inv.folders.get(&at) {
            out.extend(f.items.iter().copied());
            stack.extend(f.children.iter().copied());
        }
    }
    out
}

/// The name of a version on a card of its own: the piece's, then the
/// version's ("Nice Top - Blue"), unless its folder says both already.
pub fn full_name(piece: &str, version: &str) -> String {
    let (piece, version) = (piece.trim(), version.trim());
    let start: String = generated_name(piece, NAME_LEN).to_lowercase().chars().take(20).collect();
    if version.is_empty() {
        piece.to_owned()
    } else if piece.is_empty() || version.to_lowercase().starts_with(start.trim_end()) {
        version.to_owned()
    } else {
        format!("{piece} - {version}")
    }
}

/// `id` with the other sides of its pair on its card, or the whole version
/// when it is a piece of one: what a version of it copies.
pub fn with_sides(group: &Group, id: Uuid) -> Vec<Uuid> {
    if let Some(version) = group.variations.iter().find(|v| v.items.contains(&id)) {
        return version.items.clone();
    }
    let pairs = group.together.iter().chain(group.extras.iter().flat_map(|e| &e.together));
    for (first, with) in pairs {
        if *first == id || with.contains(&id) {
            return std::iter::once(*first).chain(with.iter().copied()).collect();
        }
    }
    vec![id]
}

fn folded(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The extra of the card that `id` is a version, a side or a copy of; none
/// for a piece of the card's main one.
fn extra_of<'a>(group: &Group, id: Uuid, name: &impl Fn(Uuid) -> &'a str) -> Option<usize> {
    let sides = |e: &Extra| -> Vec<Uuid> {
        let with = e.together.iter().flat_map(|(_, with)| with.iter().copied());
        e.members.iter().copied().chain(with).collect()
    };
    let kept = group.copies.iter().find(|(_, more)| more.contains(&id));
    let id = kept.map_or(id, |(kept, _)| *kept);
    if let Some(at) = group.extras.iter().position(|e| sides(e).contains(&id)) {
        return Some(at);
    }
    let own = folded(name(id));
    let copied = group.variations.iter().any(|v| v.items.contains(&id));
    (copied && !own.is_empty())
        .then(|| group.extras.iter().position(|e| sides(e).iter().any(|m| folded(name(*m)) == own)))
        .flatten()
}

/// What wearing `items` takes off of the card's own: whatever is worn of
/// the same piece, in any version, the user's own included. A version of the
/// top leaves the hat on, one of the hat the top; a HUD or an alpha stays
/// on, whichever of its copies is worn.
pub fn replaced<'a>(group: &Group, items: &[Uuid], worn: &HashSet<Uuid>, name: impl Fn(Uuid) -> &'a str) -> Vec<Uuid> {
    let pieces: HashSet<Option<usize>> = items.iter().map(|id| extra_of(group, *id, &name)).collect();
    let sides = |together: &[(Uuid, Vec<Uuid>)]| -> Vec<Uuid> { together.iter().flat_map(|(_, with)| with.iter().copied()).collect() };
    let mut all: Vec<Uuid> = group.members.clone();
    let along = |id: &Uuid| group.huds.contains(id) || group.alphas.contains(id) || group.extras.iter().any(|e| e.huds.contains(id));
    all.extend(group.copies.iter().filter(|(kept, _)| !along(kept)).flat_map(|(_, more)| more));
    all.extend(sides(&group.together));
    all.extend(group.variations.iter().flat_map(|v| v.items.iter().copied()));
    for extra in &group.extras {
        all.extend(extra.members.iter().copied());
        all.extend(sides(&extra.together));
    }
    let mut out: Vec<Uuid> = Vec::new();
    for id in all {
        if worn.contains(&id) && !items.contains(&id) && !out.contains(&id) && pieces.contains(&extra_of(group, id, &name)) {
            out.push(id);
        }
    }
    out
}

/// The pieces the maker's box has for a version `items`: those of the card
/// with the same names, the user's own copies left out. Empty when the
/// version holds none of them any more.
pub fn originals<'a>(group: &Group, items: &[Uuid], name: impl Fn(Uuid) -> &'a str) -> Vec<Uuid> {
    let names: HashSet<String> = items.iter().map(|id| folded(name(*id))).collect();
    let sides = group.together.iter().flat_map(|(_, with)| with.iter().copied());
    let mut out: Vec<Uuid> = Vec::new();
    let mut said: HashSet<String> = HashSet::new();
    for id in group.members.iter().copied().chain(sides) {
        let own = folded(name(id));
        if names.contains(&own) && said.insert(own) {
            out.push(id);
        }
    }
    out
}

/// What goes on with a version `items`: the alpha of the version it is a
/// copy of, while the card's main piece is not worn already with its own;
/// with `hud` (just made, its colours still to pick) also the HUD, unless
/// one of the product's is on.
pub fn goes_with<'a>(
    group: &Group,
    items: &[Uuid],
    body: &Body,
    worn: &HashSet<Uuid>,
    hud: bool,
    name: impl Fn(Uuid) -> &'a str,
) -> Vec<Uuid> {
    let names: HashSet<String> = items.iter().map(|id| folded(name(*id))).collect();
    let member = group.members.iter().position(|m| names.contains(&folded(name(*m))));
    let extra = items.first().and_then(|id| extra_of(group, *id, &name));
    let dressed = group
        .members
        .iter()
        .chain(copies::of_main(group))
        .chain(group.variations.iter().flat_map(|v| &v.items))
        .any(|id| worn.contains(id) && extra_of(group, *id, &name).is_none());
    let mut out = Vec::new();
    if extra.is_none() && !dressed {
        out = beside::alphas_for(group, member, body);
    }
    if hud {
        let of_extra = extra
            .and_then(|at| group.extras.get(at))
            .map(|e| e.huds.as_slice())
            .unwrap_or_default();
        let huds = if of_extra.is_empty() { group.huds.as_slice() } else { of_extra };
        // a second copy of a HUD is that HUD
        let copy_on = |hud: &Uuid| {
            let own = group.copies.iter().find(|(kept, _)| kept == hud);
            own.is_some_and(|(_, more)| more.iter().any(|id| worn.contains(id)))
        };
        if !huds.iter().any(|h| worn.contains(h) || items.contains(h) || copy_on(h)) {
            out.extend(color_hud(group, huds, member, body, &name));
        }
    }
    out.retain(|id| !items.contains(id) && !worn.contains(id));
    out
}

/// The HUD to pick a version's colours in: the one that goes on with the
/// version by itself, else the one its name says does colours, else the
/// first one that is not for something else.
fn color_hud<'a>(group: &Group, huds: &[Uuid], member: Option<usize>, body: &Body, name: &impl Fn(Uuid) -> &'a str) -> Option<Uuid> {
    let colors = |hud: &Uuid| {
        let said = folded(name(*hud));
        ["color", "colour", "texture", "fatpack"].iter().any(|word| said.contains(word))
    };
    let own: Vec<Uuid> = huds.iter().copied().filter(|h| !group.spare_huds.contains(h)).collect();
    beside::hud_for(group, member, body)
        .filter(|hud| huds.contains(hud))
        .or_else(|| own.iter().copied().find(|h| colors(h)))
        .or_else(|| own.first().or(huds.first()).copied())
}

#[cfg(test)]
mod tests {
    use super::super::variants::Variation;
    use super::super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, board::Place};
    use super::*;
    use crate::world::inventory::Folder;
    use aurora_net::inventory::{InvFolder, InvItem};

    const AGENT: u128 = 500;
    const ALL: u32 = 0x7fff_ffff;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn ids(list: &[u128]) -> Vec<Uuid> {
        list.iter().map(|n| id(*n)).collect()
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

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, owner_mask: u32) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type,
                owner: id(AGENT),
                owner_mask,
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    /// Two products and a sorting folder with loose tops, all made up.
    fn inventory() -> Inventory {
        let mut inv = Inventory {
            owner: id(AGENT),
            root: id(1),
            ..Default::default()
        };
        folder(&mut inv, 1, 0, 8, "My Inventory");
        folder(&mut inv, 2, 1, FT_CLOTHING, "Clothing");
        folder(&mut inv, 3, 1, FT_MY_OUTFITS, "My Outfits");
        folder(&mut inv, 10, 1, -1, "Mira Top");
        item(&mut inv, 20, 10, "Mira Top - S", AT_OBJECT, ALL);
        item(&mut inv, 21, 10, "Mira Top - M", AT_OBJECT, ALL);
        folder(&mut inv, 11, 10, -1, "Maitreya");
        item(&mut inv, 22, 11, "Mira Top - L", AT_OBJECT, ALL);
        folder(&mut inv, 12, 1, -1, "#tops");
        item(&mut inv, 23, 12, "Lumen Shirt", AT_CLOTHING, ALL);
        inv
    }

    fn folders_made(plan: &Plan) -> Vec<(Uuid, Uuid, String)> {
        plan.change
            .operations
            .iter()
            .filter_map(|op| match op {
                Operation::Folder { id, parent, name, .. } => Some((*id, *parent, name.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_version_goes_in_the_products_own_folder() {
        let mut inv = inventory();
        let product = Home {
            folder: id(10),
            loose: None,
        };
        assert_eq!(home(&inv, id(20), Some(id(10))), Ok(product.clone()));
        assert_eq!(home(&inv, id(20), None), Ok(product.clone()), "an item on no card");
        assert_eq!(
            home(&inv, id(22), Some(id(10))),
            Ok(product.clone()),
            "a body's folder is the product's"
        );
        // a version of a version lies beside it
        folder(&mut inv, 30, 10, -1, FOLDER);
        folder(&mut inv, 31, 30, -1, "Blue");
        item(&mut inv, 40, 31, "Mira Top - S", AT_OBJECT, ALL);
        assert_eq!(home(&inv, id(40), Some(id(10))), Ok(product));
        assert_eq!(version_of(&inv, id(40)), Some(id(31)));
        assert_eq!(version_of(&inv, id(20)), None);
        // a loose piece's versions say whose they are
        let shirt = home(&inv, id(23), None).expect("a shirt");
        assert_eq!(shirt.folder, id(12));
        assert_eq!(folder_name(&shirt, "Blue"), "Lumen Shirt - Blue");
        assert_eq!(full_name("Lumen Shirt", "Lumen Shirt - Blue"), "Lumen Shirt - Blue");
        assert_eq!(full_name("Mira Top", "Blue"), "Mira Top - Blue");
    }

    #[test]
    fn what_cannot_be_copied_says_why() {
        let mut inv = inventory();
        item(&mut inv, 24, 10, "Mira Belt", AT_OBJECT, ALL & !actions::COPY);
        item(&mut inv, 25, 10, "Mira Shape", AT_BODYPART, ALL);
        item(&mut inv, 26, 10, "Mira Notes", 7, ALL);
        assert_eq!(home(&inv, id(24), None), Err(Refusal::NoCopy));
        assert_eq!(home(&inv, id(25), None), Err(Refusal::BodyPart));
        assert_eq!(home(&inv, id(26), None), Err(Refusal::Nothing));
        assert_eq!(home(&inv, id(99), None), Err(Refusal::Nothing));
        // someone else's item allows what it allows everyone
        if let Some(it) = inv.items.get_mut(&id(20)) {
            it.owner = id(501);
        }
        assert_eq!(home(&inv, id(20), None), Err(Refusal::NoCopy));
        if let Some(f) = inv.folders.get_mut(&id(10)) {
            f.state = FetchState::Fetching;
        }
        assert_eq!(home(&inv, id(21), None), Err(Refusal::Loading));
    }

    #[test]
    fn a_library_piece_is_copied_into_the_users_clothing_folder() {
        let mut inv = inventory();
        folder(&mut inv, 50, 0, 8, "Library");
        folder(&mut inv, 51, 50, -1, "Pia Dress");
        item(&mut inv, 60, 51, "Pia Dress", AT_CLOTHING, ALL);
        inv.lib_root = id(50);
        inv.lib_owner = id(700);
        for n in [50, 51] {
            if let Some(f) = inv.folders.get_mut(&id(n)) {
                f.library = true;
            }
        }
        if let Some(it) = inv.items.get_mut(&id(60)) {
            it.owner = id(700);
        }
        let home = home(&inv, id(60), None).expect("the Library allows it");
        assert_eq!(home.folder, id(2));
        assert_eq!(folder_name(&home, "Red"), "Pia Dress - Red");
        let plan = plan(&inv, &home, "Red", &[id(60)]).expect("a copy");
        assert_eq!(plan.change.copies[0].owner, id(700));
    }

    #[test]
    fn the_copy_keeps_the_name_and_makes_only_the_missing_folders() {
        let mut inv = inventory();
        let place = home(&inv, id(20), None).expect("a home");
        let first = plan(&inv, &place, " Blue ", &[id(20)]).expect("a copy");
        let made = folders_made(&first);
        assert_eq!(made.len(), 2);
        assert_eq!((made[0].1, made[0].2.as_str()), (id(10), FOLDER));
        assert_eq!((made[1].1, made[1].2.as_str()), (made[0].0, "Blue"));
        assert_eq!(first.root, made[1].0);
        let copy = &first.change.copies[0];
        assert_eq!((copy.item, copy.parent, copy.name.as_str()), (id(20), first.root, ""));
        // "Blue" is there now, "Red" goes beside it
        folder(&mut inv, 30, 10, -1, "My Variations");
        folder(&mut inv, 31, 30, -1, "Blue");
        item(&mut inv, 40, 31, "Mira Top - S", AT_OBJECT, ALL);
        assert_eq!(name_free(&inv, &place, "blue"), Err(NameRefusal::Taken));
        assert_eq!(name_free(&inv, &place, "  "), Err(NameRefusal::Empty));
        assert_eq!(name_free(&inv, &place, "Red"), Ok(()));
        let second = plan(&inv, &place, "Red", &[id(20)]).expect("a copy");
        assert_eq!(folders_made(&second), vec![(second.root, id(30), "Red".to_owned())]);
        // a folder a failed copy left empty is used again
        folder(&mut inv, 32, 30, -1, "Red");
        assert_eq!(name_free(&inv, &place, "Red"), Ok(()));
        let again = plan(&inv, &place, "Red", &[id(20)]).expect("a copy");
        assert!(again.change.operations.is_empty());
        assert_eq!(again.root, id(32));
        assert_eq!(rename_free(&inv, id(31), "RED"), Err(NameRefusal::Taken));
        assert_eq!(rename_free(&inv, id(31), "BLUE"), Ok(()), "its own name");
    }

    #[test]
    fn a_version_is_made_once_every_copy_has_arrived() {
        let mut inv = inventory();
        folder(&mut inv, 30, 10, -1, FOLDER);
        folder(&mut inv, 31, 30, -1, "Blue");
        let pair = ids(&[20, 21]);
        assert_eq!(made(&inv, id(31), "Blue", &pair), None);
        item(&mut inv, 41, 31, "Mira Top - M", AT_OBJECT, ALL);
        assert_eq!(made(&inv, id(31), "Blue", &pair), None);
        item(&mut inv, 40, 31, "Mira Top - S", AT_OBJECT, ALL);
        let blue = made(&inv, id(31), "Blue", &pair).expect("both arrived");
        assert_eq!(blue.items, vec![(id(20), id(40)), (id(21), id(41))]);
        assert_eq!(contents(&inv, id(30)), ids(&[41, 40]));
        assert!(manageable(&inv, id(31)));
        assert!(!manageable(&inv, id(11)), "a size's folder is no version");
        // what was said of the top holds for its copy, the star does not
        let mut data = Data::default();
        data.set_place(id(20), Some(Place::Top));
        data.set_favorite(id(20), true);
        data.version_made(&blue);
        assert_eq!(data.items.get(&id(40)).and_then(|m| m.place), Some(Place::Top));
        assert!(!data.items.get(&id(40)).is_some_and(|m| m.favorite));
        assert_eq!(data.version_rgb(id(31)), rgb("blue"));
        data.forget_version(id(31));
        assert!(data.my_versions.is_empty());
    }

    #[test]
    fn a_name_gives_the_dot_its_colour() {
        assert_eq!(guess("Blue"), Some("blue"));
        assert_eq!(guess("dark-red lace"), Some("red"));
        assert_eq!(guess("Rose gold"), Some("yellow"));
        assert_eq!(guess("Party"), None);
        assert_eq!(guess("Redhead"), None, "a word of its own");
        assert_eq!(rgb("no such colour"), None);
        let all: HashSet<&str> = DOTS.iter().map(|dot| dot.id).collect();
        assert_eq!(all.len(), DOTS.len());
    }

    #[test]
    fn the_file_keeps_the_dots_and_the_cards_only() {
        let mut data = Data::default();
        let text = serde_json::to_string(&data).expect("a file");
        assert!(!text.contains("my_versions"), "left out while empty");
        Change::Color(id(31), Some("red")).apply(&mut data);
        Change::Alone(id(32), true).apply(&mut data);
        Change::Alone(Uuid::nil(), true).apply(&mut data);
        assert_eq!(data.my_versions.len(), 2);
        let text = serde_json::to_string(&data).expect("a file");
        let mut read: Data = serde_json::from_str(&text).expect("the same file");
        read.sanitize();
        assert_eq!(read.my_versions, data.my_versions);
        assert!(read.version_alone(id(32)) && !read.version_alone(id(31)));
        Change::Color(id(31), None).apply(&mut read);
        Change::Alone(id(32), false).apply(&mut read);
        assert!(read.my_versions.is_empty(), "nothing said, nothing kept");
    }

    /// A top in two sizes with a hat, a HUD, an alpha; the user's blue top
    /// and red hat.
    fn card() -> Group {
        Group {
            members: ids(&[1, 2]),
            extras: vec![Extra {
                label: "Hat".into(),
                members: ids(&[5]),
                ..Default::default()
            }],
            huds: ids(&[8, 9]),
            alphas: ids(&[10]),
            covers: 1,
            together: vec![(id(1), ids(&[3]))],
            variations: vec![
                Variation {
                    folder: id(40),
                    label: "Blue".into(),
                    items: ids(&[30, 33]),
                },
                Variation {
                    folder: id(41),
                    label: "Red".into(),
                    items: ids(&[35]),
                },
            ],
            ..Default::default()
        }
    }

    fn piece(item: Uuid) -> &'static str {
        match item.as_u128() {
            1 | 30 => "Mira Glove S - Left",
            3 | 33 => "Mira Glove S - Right",
            2 => "Mira Glove M",
            5 | 35 => "Mira Hat",
            8 => "Mira Style HUD",
            9 => "Mira Color HUD",
            _ => "something else",
        }
    }

    #[test]
    fn a_version_takes_the_place_of_its_own_piece_only() {
        let group = card();
        let worn: HashSet<Uuid> = ids(&[1, 3, 5, 8, 10]).into_iter().collect();
        assert_eq!(replaced(&group, &ids(&[30, 33]), &worn, piece), ids(&[1, 3]), "the hat stays");
        assert_eq!(replaced(&group, &ids(&[35]), &worn, piece), ids(&[5]), "the gloves stay");
        let blue: HashSet<Uuid> = ids(&[30, 33, 35]).into_iter().collect();
        assert_eq!(replaced(&group, &ids(&[2]), &blue, piece), ids(&[30, 33]));
        assert_eq!(originals(&group, &ids(&[30, 33]), piece), ids(&[1, 3]));
        assert!(originals(&group, &ids(&[77]), piece).is_empty());
        assert_eq!(with_sides(&group, id(3)), ids(&[1, 3]));
        assert_eq!(with_sides(&group, id(33)), ids(&[30, 33]));
        assert_eq!(with_sides(&group, id(2)), ids(&[2]));
    }

    #[test]
    fn a_new_version_comes_with_the_hud_that_colours_it() {
        let group = card();
        let body = Body::default();
        let blue = ids(&[30, 33]);
        let on = |worn: &[u128], hud: bool| goes_with(&group, &blue, &body, &ids(worn).into_iter().collect(), hud, piece);
        assert_eq!(on(&[1, 3, 10], true), ids(&[9]), "the original's alpha stays on");
        assert_eq!(on(&[1, 3, 8], true), Vec::<Uuid>::new(), "a HUD is on already");
        assert_eq!(on(&[], false), ids(&[10]), "worn from the wardrobe: its alpha, no HUD");
        let mut group = card();
        group.copies = vec![(id(8), ids(&[28]))];
        let worn: HashSet<Uuid> = ids(&[1, 3, 28]).into_iter().collect();
        assert!(
            goes_with(&group, &blue, &body, &worn, true, piece).is_empty(),
            "a copy of a HUD is on"
        );
    }

    #[test]
    fn a_copy_is_the_piece_it_is_a_copy_of() {
        let mut group = card();
        group.extras[0].huds = ids(&[6]);
        group.copies = [(1, 21), (3, 23), (5, 25), (6, 26), (8, 28), (10, 29)]
            .map(|(kept, copy)| (id(kept), ids(&[copy])))
            .into();
        let copies = [21, 23, 25, 26, 28, 29];
        let name = |item: Uuid| match item.as_u128() {
            n if copies.contains(&n) => piece(group.copies.iter().find(|(_, c)| c.contains(&item)).map_or(item, |(kept, _)| *kept)),
            _ => piece(item),
        };
        let worn: HashSet<Uuid> = ids(&copies).into_iter().collect();
        assert_eq!(
            replaced(&group, &ids(&[30, 33]), &worn, name),
            ids(&[21, 23]),
            "HUD, alpha and hat stay"
        );
        assert_eq!(replaced(&group, &ids(&[35]), &worn, name), ids(&[25]), "of the hat only the hat");
        // a copy of the hat, the HUD or the alpha is no top worn already
        let goes = |worn: &[u128]| {
            goes_with(
                &group,
                &ids(&[30, 33]),
                &Body::default(),
                &ids(worn).into_iter().collect(),
                false,
                name,
            )
        };
        assert_eq!(goes(&[21]), Vec::<Uuid>::new(), "worn with its own alpha");
        for other in [25, 26, 28, 29] {
            assert_eq!(goes(&[other]), ids(&[10]), "{other}");
        }
    }
}
