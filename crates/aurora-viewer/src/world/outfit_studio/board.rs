// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer sources (indra/):
//   [Second Life viewer] llappearance/llwearabledata.cpp,
//   llappearance/llwearabledata.h
//     Copyright (C) 2002-2012, Linden Research, Inc.
//     originally LGPL 2.1 only
// Translated to Rust and modified by the Aurora Viewer contributors from
// October 2026 on (dates in the Git history). LGPL 2.1 code is distributed
// here under GPL-3.0-or-later.
// See NOTICE.md.

//! The Studio's board: every worn item on one place of the look (hair,
//! top, shoes…), what dropping an item on a place changes, and what wearing
//! a whole saved look changes. Aurora's own.
//!
//! A drop swaps only its place: the hair for the hair, the top for the
//! top; a dress takes the top and the bottom off and either of them the
//! dress. Jewellery and accessories are only ever added. The underwear and
//! the stockings are worn beside all of them: no clothes take them off, nor
//! they any clothes, and a piece put there takes off only the old one of its
//! kind, a bra the bra (`under`). The body is the base of every look: its
//! attachments give way only to body items on the same point, and a look
//! worn whole leaves it alone. A drop that adds
//! (Shift, or the Studio's Always add) takes nothing off, and so does every
//! drop on a place the user locked to add (`adds_on`). On the hair, the
//! bangs, a hat or a crown (`HAIR_EXTRAS`) go on beside the hair: an extra
//! takes off only the old one of its kind, a hair the old hair and the old
//! extras of other products. The limits are the Second Life viewer's
//! (MAX_CLOTHING_LAYERS, indra/llappearance/llwearabledata.h) and the
//! grid's attachment limit.

use super::variants::Groups;
use super::{CategoryId, Data, ItemInfo, WornItem, is_hud_point, settle, under, wt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use uuid::Uuid;

/// MAX_CLOTHING_LAYERS (indra/llappearance/llwearabledata.h).
pub const MAX_CLOTHING: usize = 60;
/// The attachments an avatar may wear on Second Life.
pub const MAX_ATTACHMENTS: usize = 38;

/// The words that make a piece of the Hair place an extra of a hair rather
/// than a hair (a whole word of its name, any case, `hair_extra`): it goes
/// on beside the hair, never in its stead. The product cards name their
/// extras with the same words (`variants::Extra`).
pub const HAIR_EXTRAS: &[&str] = &[
    "bangs",
    "fringe",
    "hat",
    "cap",
    "crown",
    "tie",
    "clip",
    "ribbon",
    "bow",
    "headpiece",
    "wings",
];

/// The extra word of a piece's name (`HAIR_EXTRAS`), as the list writes
/// it: "[Store] Tavi Hair (bangs)", "Shop - Hat - Wren (Size 1)", "Shop.
/// / Velour / Bangs / Click to Resize". A word inside brackets that also
/// hold a "/" is a choice of the version, not a piece of its own: "Pella
/// Hairstyle [M/Shorter fringe]" is a hair (the size before the "/", the
/// further choices after it).
pub fn hair_extra(name: &str) -> Option<&'static str> {
    outside_choices(name)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .find_map(|w| HAIR_EXTRAS.iter().copied().find(|extra| extra.eq_ignore_ascii_case(w)))
}

/// `name` without the brackets that hold a "/" ("[M/Boobs+]"), the other
/// brackets' words kept.
fn outside_choices(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(open) = rest.find(['[', '(', '{']) {
        let close = match rest.as_bytes()[open] {
            b'[' => ']',
            b'(' => ')',
            _ => '}',
        };
        out.push_str(&rest[..open]);
        let inside = &rest[open + 1..];
        match inside.find(close) {
            Some(end) => {
                if !inside[..end].contains('/') {
                    out.push(' ');
                    out.push_str(&inside[..end]);
                    out.push(' ');
                }
                rest = &inside[end + 1..];
            }
            None => {
                out.push(' ');
                out.push_str(inside);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// One kind of extra under its makers' words: a fringe is bangs, a cap a
/// hat. A new extra takes off the old one of its kind.
fn extra_kind(word: &str) -> &str {
    match word {
        "fringe" => "bangs",
        "cap" => "hat",
        other => other,
    }
}

/// A place the user may lock to add (the lock in its header,
/// `View::add_places`): one that holds one thing at a time, or one of each
/// kind (`under`), where adding and swapping differ. Jewellery and
/// accessories only ever add, and the body's shape, skin and eyes replace
/// each other whatever happens (one of each is worn).
pub fn add_lockable(place: Place) -> bool {
    place.exclusive() || under::by_kind(place)
}

/// Whether the user locked `place` to add.
pub fn add_locked(data: &Data, place: Place) -> bool {
    add_lockable(place) && data.view.add_places.contains(&place)
}

/// Whether a drop on `place` adds. `add` is what the window's `clash::adds`
/// gives: Shift held, turned around by Always add. On a place locked to add
/// every drop adds and Shift swaps once, as under Always add, whatever
/// Always add says: Shift held is `add != always_add`.
pub fn adds_on(data: &Data, add: bool, place: Place) -> bool {
    if add_locked(data, place) {
        add == data.view.always_add
    } else {
        add
    }
}

/// Whether two pieces come from one product: on one card of the Studio's
/// (`Groups::card_of`) when `cards` holds both, else in one folder, or one
/// in a subfolder of the other's (the user's own copy in "New Folder").
fn same_product(a: &ItemInfo, b: &ItemInfo, cards: Option<&Groups>) -> bool {
    if let Some(cards) = cards
        && let (Some(x), Some(y)) = (cards.card_of(a.id), cards.card_of(b.id))
    {
        return std::ptr::eq(x, y);
    }
    let (Some(a0), Some(b0)) = (a.folders.first(), b.folders.first()) else {
        return false;
    };
    a0 == b0 || a.folders.get(1) == Some(b0) || b.folders.get(1) == Some(a0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Body,
    Hair,
    Top,
    Bottom,
    Dress,
    Shoes,
    Jewelry,
    Accessories,
    Alpha,
    Hud,
    /// Bras, panties, garter belts…: worn under the clothes, so no clothing
    /// place takes them off.
    Underwear,
    /// Stockings, socks, tights: beside the clothes and the shoes.
    Stockings,
}

impl Place {
    /// The places of the board, left column then right column.
    pub const LEFT: [Place; 5] = [Place::Hair, Place::Top, Place::Bottom, Place::Dress, Place::Underwear];
    pub const RIGHT: [Place; 5] = [Place::Body, Place::Shoes, Place::Stockings, Place::Jewelry, Place::Accessories];
    pub const ALL: [Place; 12] = [
        Place::Hair,
        Place::Top,
        Place::Bottom,
        Place::Dress,
        Place::Underwear,
        Place::Stockings,
        Place::Shoes,
        Place::Jewelry,
        Place::Accessories,
        Place::Body,
        Place::Alpha,
        Place::Hud,
    ];

    /// A place that holds one thing at a time: a new item takes the old off.
    pub fn exclusive(self) -> bool {
        matches!(self, Place::Hair | Place::Top | Place::Bottom | Place::Dress | Place::Shoes)
    }

    /// Shown as a tile of the board; alphas and HUDs have the side panel.
    pub fn on_board(self) -> bool {
        !matches!(self, Place::Alpha | Place::Hud)
    }

    /// The other places an item of this one empties.
    pub fn clears(self) -> &'static [Place] {
        match self {
            Place::Dress => &[Place::Top, Place::Bottom],
            Place::Top | Place::Bottom => &[Place::Dress],
            _ => &[],
        }
    }

    /// The place a built-in category of the rules stands for. An object the
    /// rules find to be makeup, a tattoo or a skin is an exception
    /// (`settle`): it shows with the accessories.
    pub fn of_category(id: &str) -> Option<Place> {
        Some(match id {
            "tops" => Place::Top,
            "bottoms" => Place::Bottom,
            "dresses" => Place::Dress,
            "underwear" => Place::Underwear,
            "stockings" => Place::Stockings,
            "shoes" => Place::Shoes,
            "hair" => Place::Hair,
            "jewelry" => Place::Jewelry,
            "huds" => Place::Hud,
            "body" | "head" | "skin" | "makeup" | "tattoos" => Place::Body,
            "alphas" => Place::Alpha,
            "hats" | "gloves" | "ears" | "held" | "weapons" | "aos" | "other" => Place::Accessories,
            _ => return None,
        })
    }
}

/// How sure the Studio is of an item's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sure {
    /// Its kind says it: a body part, an alpha layer, a HUD, a clothing layer.
    Fixed,
    /// The user put it there.
    Chosen,
    /// A rule of the categories matched it.
    Guessed,
    /// Nothing matched: it shows with the accessories until it is moved.
    Unknown,
}

/// The place of the clothing layer of wearable type `kind`.
fn clothing_place(kind: u8) -> Place {
    match kind {
        wt::SHIRT | wt::JACKET | wt::UNDERSHIRT => Place::Top,
        wt::PANTS | wt::UNDERPANTS | wt::SKIRT => Place::Bottom,
        wt::SHOES => Place::Shoes,
        wt::SOCKS => Place::Stockings,
        wt::TATTOO | wt::UNIVERSAL | wt::PHYSICS => Place::Body,
        wt::ALPHA => Place::Alpha,
        _ => Place::Accessories,
    }
}

/// The place of an item and how sure that is; `point` is the one it is worn
/// on now, if it is worn. What the rules, the name and the folders say is
/// `settle`'s, which gives the item its category too.
pub fn place_of(data: &Data, item: &ItemInfo, point: Option<u8>) -> (Place, Sure) {
    if item.is_bodypart() {
        return (Place::Body, Sure::Fixed);
    }
    if item.is_clothing() && item.flags_type == wt::ALPHA {
        return (Place::Alpha, Sure::Fixed);
    }
    let point = point.filter(|p| *p != 0).or(item.saved_point().filter(|p| *p != 0));
    if item.is_attachment() && point.is_some_and(is_hud_point) {
        return (Place::Hud, Sure::Fixed);
    }
    let meta = data.items.get(&item.id);
    if let Some(place) = meta.and_then(|m| m.place).filter(|p| p.on_board()) {
        return (place, Sure::Chosen);
    }
    // one of the user's with the name of a built-in one gives its place
    let kinds: BTreeSet<&str> = meta
        .into_iter()
        .flat_map(|m| m.categories.iter())
        .filter_map(|c| data.builtin_of(c))
        .collect();
    if let Some(place) = kinds
        .into_iter()
        .filter_map(|kind| settle::place_for(kind, item))
        .find(|p| p.on_board() || (*p == Place::Hud && item.is_attachment()))
    {
        return (place, Sure::Chosen);
    }
    if item.is_clothing() {
        // tights and panties are made as layers that are anything else too
        let read = matches!(item.flags_type, wt::TATTOO | wt::UNIVERSAL | wt::UNDERSHIRT | wt::UNDERPANTS);
        let named = read.then(|| settle::settle(data, item, point).place(data, item)).flatten();
        return match named {
            Some(place @ (Place::Underwear | Place::Stockings)) => (place, Sure::Guessed),
            _ => (clothing_place(item.flags_type), Sure::Fixed),
        };
    }
    if let Some(place) = settle::settle(data, item, point).place(data, item) {
        return (place, Sure::Guessed);
    }
    // the point last of all: a rigged piece shows where its mesh is, not
    // where it is attached, so only a piece nothing else names goes by it
    if item.is_attachment() && point.is_some_and(|p| FEET.contains(&p)) {
        return (Place::Shoes, Sure::Guessed);
    }
    if item.is_attachment() && point.is_some_and(|p| RING_FINGERS.contains(&p)) {
        return (Place::Jewelry, Sure::Guessed);
    }
    (Place::Accessories, Sure::Unknown)
}

/// Left and right foot.
const FEET: [u8; 2] = [7, 8];

/// Left and right ring finger.
const RING_FINGERS: [u8; 2] = [41, 42];

/// The category of the user's whose own place shows an item (makeup, nails…):
/// one it was put in by hand, else one a rule of the user's gives it. Never
/// for what its kind fixes (a body part, an alpha layer, a HUD), nor for an
/// item put on a fixed place by hand; a rule gives none to a HUD by its name
/// either.
pub fn own_place(data: &Data, item: &ItemInfo, point: Option<u8>) -> Option<CategoryId> {
    if !data.categories.iter().any(|c| c.place) {
        return None;
    }
    let point = point.filter(|p| *p != 0).or(item.saved_point().filter(|p| *p != 0));
    if item.is_bodypart()
        || (item.is_clothing() && item.flags_type == wt::ALPHA)
        || (item.is_attachment() && point.is_some_and(is_hud_point))
    {
        return None;
    }
    let meta = data.items.get(&item.id);
    if meta.is_some_and(|m| m.place.is_some()) {
        return None;
    }
    let own = |id: &CategoryId| data.categories.iter().any(|c| c.place && &c.id == id);
    meta.and_then(|m| m.categories.iter().find(|c| own(c)).cloned()).or_else(|| {
        let settled = settle::settle(data, item, point);
        let mut places = data.categories.iter().filter(|c| c.place).map(|c| &c.id);
        places.find(|c| settled.puts_in(c)).cloned()
    })
}

/// The worn items of each place, in Current Outfit order; `pinned` items
/// (the viewer's bridge) are on no place, those of a category's own place
/// on its place (`own_board`).
pub fn board(
    data: &Data,
    worn: &[WornItem],
    pinned: &HashSet<Uuid>,
    info: impl Fn(Uuid) -> Option<ItemInfo>,
) -> BTreeMap<Place, Vec<Uuid>> {
    let mut out: BTreeMap<Place, Vec<Uuid>> = BTreeMap::new();
    for w in worn.iter().filter(|w| !pinned.contains(&w.item)) {
        if let Some(it) = info(w.item)
            && own_place(data, &it, Some(w.point)).is_none()
        {
            let (place, _) = place_of(data, &it, Some(w.point));
            out.entry(place).or_default().push(w.item);
        }
    }
    out
}

/// The categories shown as places of their own, in the list's order, with
/// their worn items.
pub fn own_board(
    data: &Data,
    worn: &[WornItem],
    pinned: &HashSet<Uuid>,
    info: impl Fn(Uuid) -> Option<ItemInfo>,
) -> Vec<(CategoryId, Vec<Uuid>)> {
    let mut out: Vec<(CategoryId, Vec<Uuid>)> = data
        .categories
        .iter()
        .filter(|c| c.place)
        .map(|c| (c.id.clone(), Vec::new()))
        .collect();
    for w in worn.iter().filter(|w| !pinned.contains(&w.item)) {
        if let Some(it) = info(w.item)
            && let Some(own) = own_place(data, &it, Some(w.point))
            && let Some((_, items)) = out.iter_mut().find(|(c, _)| *c == own)
        {
            items.push(w.item);
        }
    }
    out
}

/// One change of the worn outfit, sent as one Current Outfit update.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub remove: Vec<Uuid>,
    /// Each on its own saved point, added beside what is there.
    pub wear: Vec<Uuid>,
    /// The place to remember for an item the user put somewhere new.
    pub learn: Option<(Uuid, Place)>,
    /// The category whose own place an item was put on: it goes in it, and
    /// leaves the fixed place it was put on by hand.
    pub tag: Option<(Uuid, CategoryId)>,
    /// The places whose items came off for the new ones, for the message.
    pub replaced: Vec<Place>,
    /// A look worn whole left body items of its own out.
    pub kept_body: bool,
    /// Those of `remove` that only go along with a piece that comes off:
    /// the alpha and the HUD of its card (`along::Along::complete`, once the
    /// change is planned).
    pub along: Vec<Uuid>,
}

impl Change {
    pub fn changes_outfit(&self) -> bool {
        !self.remove.is_empty() || !self.wear.is_empty()
    }
}

/// Why a drop does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The item belongs on another place, and the Studio is sure of it.
    WrongPlace {
        belongs: Place,
    },
    AlreadyOn,
    /// The inventory has no wearable item by that id.
    NotWearable,
    TooManyAttachments {
        limit: usize,
    },
    TooMuchClothing {
        limit: usize,
    },
}

/// The worn outfit with its places, as a drop reads it.
pub struct Worn<'a, F: Fn(Uuid) -> Option<ItemInfo>> {
    pub data: &'a Data,
    pub worn: &'a [WornItem],
    pub pinned: &'a HashSet<Uuid>,
    pub info: F,
}

impl<F: Fn(Uuid) -> Option<ItemInfo>> Worn<'_, F> {
    fn places(&self) -> BTreeMap<Place, Vec<Uuid>> {
        board(self.data, self.worn, self.pinned, &self.info)
    }

    fn is_worn(&self, item: Uuid) -> bool {
        self.worn.iter().any(|w| w.item == item)
    }

    fn worn_point(&self, item: Uuid) -> Option<u8> {
        self.worn.iter().find(|w| w.item == item).map(|w| w.point).filter(|p| *p != 0)
    }

    /// Whether an item shown with the accessories is a part of the mesh head
    /// or body (`settle::base_place`).
    fn base_part(&self, it: &ItemInfo) -> bool {
        let point = self.worn_point(it.id);
        place_of(self.data, it, point).0 == Place::Accessories && settle::base_place(self.data, it, point) == Place::Body
    }

    /// The point an item goes on or is worn on: the worn one, else its saved one.
    fn point(&self, it: &ItemInfo) -> Option<u8> {
        self.worn_point(it.id).or(it.saved_point().filter(|p| *p != 0))
    }

    /// What dropping `item` on `target` changes. `add` keeps what the place
    /// holds (the Shift drop, or every drop under the Studio's Always add:
    /// the window's `clash::adds`), and on the body and the HUDs what holds
    /// the item's point too: an add never takes anything off, only a body
    /// part or the physics layer still swaps its type by itself
    /// (`clash::Why::Kind`). On a place locked to add, every drop adds and
    /// Shift swaps once (`adds_on`). A worn item dropped on another place
    /// only moves there.
    pub fn drop_item(&self, item: Uuid, target: Place, add: bool) -> Result<Change, Refusal> {
        self.drop_planned(item, target, adds_on(self.data, add, target))
    }

    /// What dropping `item` on `target` would change as a swap, whatever
    /// the place's lock says: what an add left on (`clash::after`).
    pub fn swap_item(&self, item: Uuid, target: Place) -> Result<Change, Refusal> {
        self.drop_planned(item, target, false)
    }

    /// `drop_item` with `add` as decided, the place's lock already read.
    fn drop_planned(&self, item: Uuid, target: Place, add: bool) -> Result<Change, Refusal> {
        let it = (self.info)(item).ok_or(Refusal::NotWearable)?;
        let (place, sure) = place_of(self.data, &it, self.worn_point(item));
        let on_own = own_place(self.data, &it, self.worn_point(item)).is_some();
        let learn = if place == target {
            // out of a category's own place, back on its own
            on_own.then_some((item, target))
        } else if sure == Sure::Fixed || (!self.is_worn(item) && sure != Sure::Unknown) || !target.on_board() {
            return Err(Refusal::WrongPlace { belongs: place });
        } else {
            Some((item, target))
        };
        if self.is_worn(item) {
            return match learn {
                Some(_) => Ok(Change {
                    learn,
                    ..Default::default()
                }),
                None => Err(Refusal::AlreadyOn),
            };
        }
        let places = self.places();
        let mut change = Change {
            wear: vec![item],
            learn,
            ..Default::default()
        };
        // an add goes on beside everything, the head the ears go on included
        if !add {
            if target == Place::Body {
                change.remove = self.same_point(&places, &[&it], Place::Body, false);
            } else if target.exclusive() {
                for p in std::iter::once(target).chain(target.clears().iter().copied()) {
                    let off = if p == Place::Hair {
                        self.hair_off(&[&it], places.get(&p), None)
                    } else {
                        self.removable(places.get(&p))
                    };
                    if !off.is_empty() {
                        change.replaced.push(p);
                        change.remove.extend(off);
                    }
                }
            } else if under::by_kind(target) {
                let off = self.under_off(&it, target, places.get(&target));
                if !off.is_empty() {
                    change.replaced.push(target);
                    change.remove = off;
                }
            } else if target == Place::Hud {
                change.remove = self.same_point(&places, &[&it], Place::Hud, false);
            }
        }
        self.within_limits(&change)?;
        Ok(change)
    }

    /// What putting each of `picks` on its place changes, as one change (the
    /// Studio's Shuffle, `shuffle::picks`): each takes off what its place
    /// and the places it clears hold, as a drop does (`drop_item`). Only
    /// items of the places that hold one thing at a time, not worn yet.
    pub fn swap_places(&self, picks: &[(Place, Uuid)]) -> Result<Change, Refusal> {
        let places = self.places();
        let mut change = Change::default();
        for (target, item) in picks {
            let it = (self.info)(*item).ok_or(Refusal::NotWearable)?;
            let (place, _) = place_of(self.data, &it, self.worn_point(*item));
            if place != *target || !target.exclusive() {
                return Err(Refusal::WrongPlace { belongs: place });
            }
            if self.is_worn(*item) {
                return Err(Refusal::AlreadyOn);
            }
            if !change.wear.contains(item) {
                change.wear.push(*item);
            }
            for p in std::iter::once(*target).chain(target.clears().iter().copied()) {
                let off: Vec<Uuid> = self
                    .removable(places.get(&p))
                    .into_iter()
                    .filter(|id| !change.remove.contains(id))
                    .collect();
                if !off.is_empty() {
                    if !change.replaced.contains(&p) {
                        change.replaced.push(p);
                    }
                    change.remove.extend(off);
                }
            }
        }
        self.within_limits(&change)?;
        Ok(change)
    }

    /// What dropping `item` on the own place of `category` changes: it goes
    /// in the category, and on beside everything else when it is not worn.
    /// What its kind fixes stays on its place.
    pub fn drop_own(&self, item: Uuid, category: &CategoryId) -> Result<Change, Refusal> {
        let it = (self.info)(item).ok_or(Refusal::NotWearable)?;
        let point = self.worn_point(item);
        if own_place(self.data, &it, point).as_ref() == Some(category) {
            return if self.is_worn(item) {
                Err(Refusal::AlreadyOn)
            } else {
                let change = Change {
                    wear: vec![item],
                    ..Default::default()
                };
                self.within_limits(&change)?;
                Ok(change)
            };
        }
        let (place, _) = place_of(self.data, &it, point);
        if it.is_bodypart() || matches!(place, Place::Alpha | Place::Hud) {
            return Err(Refusal::WrongPlace { belongs: place });
        }
        let change = Change {
            wear: if self.is_worn(item) { Vec::new() } else { vec![item] },
            tag: Some((item, category.clone())),
            ..Default::default()
        };
        self.within_limits(&change)?;
        Ok(change)
    }

    /// What wearing the pieces of one product beside the outfit changes
    /// (the Studio's "Wear the whole set", `sets.rs`): each piece not worn
    /// yet as if dropped on its own place, in one change. Its exclusive
    /// places swap (the set's top for the worn one), underwear and
    /// stockings their own kind (`under`), jewellery,
    /// accessories, alphas and a category's own place only add, and a
    /// worn piece of the set never comes off for another; unlike a look
    /// worn whole (`wear_look`), which swaps every place it fills. A place
    /// locked to add only gains (`add_locked`), and on the hair the extras
    /// go on beside it (`hair_off`; `cards`, the Studio's product cards when
    /// at hand, tell the old extras of the hair's own product from the
    /// others'). No limit is checked per piece: a piece may only fit once
    /// another took something off.
    pub fn wear_set(&self, items: &[Uuid], cards: Option<&Groups>) -> Result<Change, Refusal> {
        let places = self.places();
        let set: HashSet<Uuid> = items.iter().copied().collect();
        let mut change = Change::default();
        for id in items {
            if self.is_worn(*id) || change.wear.contains(id) {
                continue;
            }
            let Some(it) = (self.info)(*id) else {
                continue;
            };
            change.wear.push(*id);
            let point = self.worn_point(*id);
            if own_place(self.data, &it, point).is_some() {
                continue;
            }
            let (place, _) = place_of(self.data, &it, point);
            let off = match place {
                Place::Body | Place::Hud => self.same_point(&places, &[&it], place, false),
                // a place locked to add only gains
                place if add_locked(self.data, place) => Vec::new(),
                place if under::by_kind(place) => {
                    let mut off = self.under_off(&it, place, places.get(&place));
                    off.retain(|gone| !set.contains(gone));
                    if !off.is_empty() && !change.replaced.contains(&place) {
                        change.replaced.push(place);
                    }
                    off
                }
                place if place.exclusive() => {
                    let mut off = Vec::new();
                    for p in std::iter::once(place).chain(place.clears().iter().copied()) {
                        let held = if p == Place::Hair {
                            self.hair_off(&[&it], places.get(&p), cards)
                        } else {
                            self.removable(places.get(&p))
                        };
                        let gone: Vec<Uuid> = held.into_iter().filter(|g| !set.contains(g)).collect();
                        if !gone.is_empty() && !change.replaced.contains(&p) {
                            change.replaced.push(p);
                        }
                        off.extend(gone);
                    }
                    off
                }
                _ => Vec::new(),
            };
            for gone in off {
                if !set.contains(&gone) && !change.remove.contains(&gone) {
                    change.remove.push(gone);
                }
            }
        }
        if change.wear.is_empty() {
            return Err(Refusal::AlreadyOn);
        }
        self.within_limits(&change)?;
        Ok(change)
    }

    /// What wearing the saved look `items` changes: every place the look
    /// fills is swapped, the others stay, the body stays. A look that holds
    /// only extras of a hair (a hat, bangs: `hair_extra`) leaves the hair
    /// on and swaps only the old extras of their kind. A look of body items
    /// only, or `body` (dropped on the body), wears just its body and HUDs
    /// instead. What of it counts for the body is `settle::base_place`'s:
    /// the head's own ears and lashes, shown with the accessories, too.
    pub fn wear_look(&self, items: &[Uuid], body: bool) -> Result<Change, Refusal> {
        let infos: Vec<ItemInfo> = items.iter().filter_map(|id| (self.info)(*id)).collect();
        let placed: Vec<(Place, &ItemInfo)> = infos
            .iter()
            .map(|it| (settle::base_place(self.data, it, self.worn_point(it.id)), it))
            .collect();
        let body = body || placed.iter().all(|(p, _)| matches!(p, Place::Body | Place::Hud));
        let places = self.places();
        let mut change = Change::default();
        let ids: HashSet<Uuid> = infos.iter().map(|it| it.id).collect();
        let wanted = |p: &Place| {
            if body {
                matches!(p, Place::Body | Place::Hud)
            } else {
                *p != Place::Body
            }
        };
        for (_, it) in placed.iter().filter(|(p, _)| wanted(p)) {
            if !self.is_worn(it.id) && !change.wear.contains(&it.id) {
                change.wear.push(it.id);
            }
        }
        change.kept_body = !body && placed.iter().any(|(p, _)| *p == Place::Body);
        let filled: BTreeSet<Place> = placed.iter().map(|(p, _)| *p).filter(|p| wanted(p)).collect();
        let hair: Vec<&ItemInfo> = placed.iter().filter(|(p, _)| *p == Place::Hair).map(|(_, it)| *it).collect();
        let extras_only = !hair.is_empty() && hair.iter().all(|it| hair_extra(&it.name).is_some());
        let mut off: Vec<Uuid> = Vec::new();
        for place in &filled {
            match place {
                Place::Body | Place::Hud => {
                    let of_place: Vec<&ItemInfo> = placed.iter().filter(|(p, _)| p == place).map(|(_, it)| *it).collect();
                    // ears and lashes give way to the new ones on their
                    // point, and take off no head worn there
                    let own: Vec<&ItemInfo> = of_place.iter().copied().filter(|it| !self.base_part(it)).collect();
                    off.extend(self.same_point(&places, &own, *place, true));
                    if *place == Place::Body {
                        let mut old = self.same_point(&places, &of_place, Place::Accessories, false);
                        old.retain(|id| (self.info)(*id).is_some_and(|it| self.base_part(&it)));
                        off.extend(old);
                    }
                }
                _ => {
                    for p in std::iter::once(*place).chain(place.clears().iter().copied()) {
                        let held = if p == Place::Hair && extras_only {
                            self.hair_off(&hair, places.get(&p), None)
                        } else {
                            self.removable(places.get(&p))
                        };
                        let mut gone: Vec<Uuid> = held.into_iter().filter(|id| !ids.contains(id)).collect();
                        if p == Place::Accessories {
                            gone.retain(|id| (self.info)(*id).is_some_and(|it| !self.base_part(&it)));
                        }
                        if !gone.is_empty() && !change.replaced.contains(&p) {
                            change.replaced.push(p);
                        }
                        off.extend(gone);
                    }
                }
            }
        }
        for id in off {
            if !ids.contains(&id) && !change.remove.contains(&id) {
                change.remove.push(id);
            }
        }
        self.within_limits(&change)?;
        Ok(change)
    }

    /// What wearing the pieces of the wardrobe's selection changes (Wear
    /// all): each one as a drop on its own place would wear it (`drop_item`,
    /// `drop_own`), all in one change. A place that holds one thing is
    /// swapped, jewellery and accessories only gain, a body item goes on as
    /// on the body, and no piece of the selection comes off for another one.
    /// Unlike `wear_look`, which swaps every place a saved look fills and
    /// keeps the body: a selection is a list of pieces, not a look. What is
    /// worn already stays; a piece that cannot go on is left out.
    pub fn wear_items(&self, items: &[Uuid]) -> Result<Change, Refusal> {
        self.wear_pieces(items, false)
    }

    /// `wear_items`, each piece added beside what its place holds when
    /// `add` (Shift, or the Studio's Always add), as a drop that adds
    /// (`drop_item`); a place locked to add adds unless Shift asks
    /// otherwise, as a drop there (`adds_on`).
    pub fn wear_pieces(&self, items: &[Uuid], add: bool) -> Result<Change, Refusal> {
        let chosen: HashSet<Uuid> = items.iter().copied().collect();
        let mut change = Change::default();
        let mut refused = None;
        for &item in items {
            if self.is_worn(item) || change.wear.contains(&item) {
                continue;
            }
            let Some(it) = (self.info)(item) else {
                refused = refused.or(Some(Refusal::NotWearable));
                continue;
            };
            let point = self.worn_point(item);
            let one = match own_place(self.data, &it, point) {
                Some(category) => self.drop_own(item, &category),
                None => {
                    let place = place_of(self.data, &it, point).0;
                    self.drop_planned(item, place, adds_on(self.data, add, place))
                }
            };
            let one = match one {
                Ok(one) => one,
                Err(refusal) => {
                    refused = refused.or(Some(refusal));
                    continue;
                }
            };
            let off: Vec<Uuid> = one.remove.into_iter().filter(|id| !chosen.contains(id)).collect();
            if !off.is_empty() {
                for place in one.replaced {
                    if !change.replaced.contains(&place) {
                        change.replaced.push(place);
                    }
                }
            }
            for id in off {
                if !change.remove.contains(&id) {
                    change.remove.push(id);
                }
            }
            for id in one.wear {
                if !change.wear.contains(&id) {
                    change.wear.push(id);
                }
            }
        }
        if change.wear.is_empty() {
            return Err(refused.unwrap_or(Refusal::AlreadyOn));
        }
        self.within_limits(&change)?;
        Ok(change)
    }

    /// Takes worn items off; body parts never come off (an avatar always
    /// wears one of each), nor the pinned ones.
    pub fn take_off(&self, items: &[Uuid]) -> Change {
        Change {
            remove: items
                .iter()
                .copied()
                .filter(|id| self.is_worn(*id) && !self.pinned.contains(id))
                .filter(|id| (self.info)(*id).is_some_and(|it| !it.is_bodypart()))
                .collect(),
            ..Default::default()
        }
    }

    /// The items of `held` that a change may take off.
    fn removable(&self, held: Option<&Vec<Uuid>>) -> Vec<Uuid> {
        held.into_iter()
            .flatten()
            .copied()
            .filter(|id| !self.pinned.contains(id))
            .filter(|id| (self.info)(*id).is_some_and(|it| !it.is_bodypart()))
            .collect()
    }

    /// What `coming`, put on the hair, takes off of what the Hair place
    /// holds (`held`), so that a hair, its bangs and a hat go on in one
    /// step: a hair takes off the old hair and every old extra
    /// (`hair_extra`) that is not of its own product (`same_product`, on
    /// its card when `cards` are at hand); an extra takes off only the old
    /// extra of its kind (bangs for bangs), never the hair.
    fn hair_off(&self, coming: &[&ItemInfo], held: Option<&Vec<Uuid>>, cards: Option<&Groups>) -> Vec<Uuid> {
        let hairs: Vec<&ItemInfo> = coming.iter().copied().filter(|it| hair_extra(&it.name).is_none()).collect();
        let kinds: Vec<&str> = coming.iter().filter_map(|it| hair_extra(&it.name)).map(extra_kind).collect();
        self.removable(held)
            .into_iter()
            .filter(|id| !coming.iter().any(|c| c.id == *id))
            .filter(|id| {
                let Some(old) = (self.info)(*id) else {
                    return false;
                };
                match hair_extra(&old.name) {
                    None => !hairs.is_empty(),
                    Some(word) => {
                        kinds.contains(&extra_kind(word))
                            || (!hairs.is_empty() && !hairs.iter().any(|hair| same_product(hair, &old, cards)))
                    }
                }
            })
            .collect()
    }

    /// What `coming`, put on the underwear or the stockings, takes off of
    /// what that place holds (`held`): the old piece it stands in for, a bra
    /// for a bra, and nothing in doubt (`under::stands_in`).
    fn under_off(&self, coming: &ItemInfo, place: Place, held: Option<&Vec<Uuid>>) -> Vec<Uuid> {
        self.removable(held)
            .into_iter()
            .filter(|id| (self.info)(*id).is_some_and(|old| under::stands_in(place, coming, &old)))
            .collect()
    }

    /// The worn attachments of `place` on a point one of `coming` goes to,
    /// and with `layers` its clothing layers of a wearable type one of them
    /// brings (a single tattoo only adds a layer); body parts replace their
    /// type by themselves.
    fn same_point(&self, places: &BTreeMap<Place, Vec<Uuid>>, coming: &[&ItemInfo], place: Place, layers: bool) -> Vec<Uuid> {
        let points: HashSet<u8> = coming
            .iter()
            .filter(|it| it.is_attachment())
            .filter_map(|it| self.point(it))
            .collect();
        let types: HashSet<u8> = coming
            .iter()
            .filter(|it| layers && it.is_clothing())
            .map(|it| it.flags_type)
            .collect();
        self.removable(places.get(&place))
            .into_iter()
            .filter(|id| !coming.iter().any(|c| c.id == *id))
            .filter(|id| {
                (self.info)(*id).is_some_and(|it| {
                    (it.is_attachment() && self.point(&it).is_some_and(|p| points.contains(&p)))
                        || (it.is_clothing() && types.contains(&it.flags_type))
                })
            })
            .collect()
    }

    pub fn within_limits(&self, change: &Change) -> Result<(), Refusal> {
        let gone: HashSet<Uuid> = change.remove.iter().copied().collect();
        let after = self
            .worn
            .iter()
            .map(|w| w.item)
            .filter(|id| !gone.contains(id))
            .chain(change.wear.iter().copied())
            .filter_map(|id| (self.info)(id));
        let (mut clothing, mut attachments) = (0usize, 0usize);
        for it in after {
            clothing += usize::from(it.is_clothing());
            attachments += usize::from(it.is_attachment());
        }
        let worn_attachments = self
            .worn
            .iter()
            .filter(|w| (self.info)(w.item).is_some_and(|it| it.is_attachment()))
            .count();
        if attachments > MAX_ATTACHMENTS && attachments > worn_attachments {
            return Err(Refusal::TooManyAttachments { limit: MAX_ATTACHMENTS });
        }
        if clothing > MAX_CLOTHING {
            return Err(Refusal::TooMuchClothing { limit: MAX_CLOTHING });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AT_OBJECT, tagging};
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    /// An object saved on `point`, in `folders` (the nearest first).
    fn object(n: u128, name: &str, point: u8, folders: &[&str]) -> ItemInfo {
        ItemInfo {
            id: id(n),
            name: name.into(),
            asset_type: AT_OBJECT,
            flags_type: point,
            copy: true,
            folders: folders.iter().map(|f| (*f).to_string()).collect(),
        }
    }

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

    /// On the avatar: a body, a hair with its bangs, another store's hat
    /// and a top; in the wardrobe another size of the hair, another hair
    /// with its bangs, a cap, the user's own copy of the first bangs, a
    /// top, and a hair whose size bracket holds a fringe choice.
    fn closet() -> Vec<ItemInfo> {
        vec![
            object(1, "Mesh Body", 1, &[]),
            object(2, "[Rua] Tavi Hair (m)", 2, &["[Rua] Tavi Hair", "#hair"]),
            object(3, "[Rua] Tavi Hair (bangs)", 2, &["[Rua] Tavi Hair", "#hair"]),
            object(4, "Pom Hair - Hat", 2, &["Pom Hair Hat", "#hair"]),
            object(5, "Silk Top", 6, &[]),
            object(20, "[Rua] Tavi Hair (l)", 2, &["[Rua] Tavi Hair", "#hair"]),
            object(21, "Lumi Hair", 2, &["Lumi Hair", "#hair"]),
            object(22, "Lumi Hair (bangs)", 2, &["Lumi Hair", "#hair"]),
            object(23, "Nova Hair - Cap", 2, &["Nova Hair", "#hair"]),
            object(24, "[Rua] Tavi Hair (bangs)", 2, &["New Folder", "[Rua] Tavi Hair"]),
            object(25, "Lina Top", 6, &[]),
            object(26, "Pella Hairstyle [M/Shorter fringe]", 2, &["Pella Hairstyle", "#hair"]),
        ]
    }

    #[test]
    fn the_extras_of_a_hair_are_read_from_whole_words_of_its_name() {
        assert_eq!(hair_extra("[Rua] Tavi Hair (bangs)"), Some("bangs"));
        assert_eq!(hair_extra("Shop. / Velour / Bangs / Click to Resize"), Some("bangs"));
        assert_eq!(hair_extra("Shop - Hat - Wren (Size 1)"), Some("hat"));
        assert_eq!(hair_extra("Lapin - Odette Crown // S //"), Some("crown"));
        assert_eq!(hair_extra("Mira Ribbon // L"), Some("ribbon"));
        assert_eq!(hair_extra("Pella Hairstyle [M/Shorter fringe]"), None, "a choice of the version");
        assert_eq!(hair_extra("Pella Hairstyle [Shorter fringe]"), Some("fringe"));
        assert_eq!(hair_extra("Odd Hair (unclosed bangs"), Some("bangs"));
        assert_eq!(hair_extra("Hatter Hair"), None, "a whole word only");
        assert_eq!(hair_extra("[Rua] Tavi Hair (m)"), None);
    }

    #[test]
    fn a_hair_its_bangs_and_a_hat_go_on_beside_each_other() {
        let data = Data::default();
        let items = closet();
        let worn = worn(&[(1, 1), (2, 2), (3, 2), (4, 2), (5, 6)]);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        let size = board.drop_item(id(20), Place::Hair, false).expect("another size");
        assert_eq!(size.remove, vec![id(2), id(4)], "its own bangs stay, the other store's hat goes");
        assert_eq!(size.replaced, vec![Place::Hair]);
        let other = board.drop_item(id(21), Place::Hair, false).expect("another hair");
        assert_eq!(other.remove, vec![id(2), id(3), id(4)], "the old hair with every extra");
        let bangs = board.drop_item(id(22), Place::Hair, false).expect("bangs");
        assert_eq!(bangs.remove, vec![id(3)], "only the old bangs, never the hair");
        let cap = board.drop_item(id(23), Place::Hair, false).expect("cap");
        assert_eq!(cap.remove, vec![id(4)], "a cap is a hat");
        let copy = board.drop_item(id(24), Place::Hair, false).expect("the user's copy");
        assert_eq!(copy.remove, vec![id(3)]);
        let choice = board.drop_item(id(26), Place::Hair, false).expect("a fringe choice");
        assert_eq!(choice.remove, vec![id(2), id(3), id(4)], "a hair, not bangs");
        // one card: the hair and the user's copy of its bangs in one change
        let card = board.wear_pieces(&[id(20), id(24)], false).expect("card");
        assert_eq!(card.wear, vec![id(20), id(24)]);
        assert_eq!(card.remove, vec![id(2), id(4), id(3)]);
        let set = board.wear_set(&[id(21), id(22)], None).expect("set");
        assert_eq!(set.remove, vec![id(2), id(3), id(4)]);
        // a look of a cap alone keeps the hair; one with a hair swaps it all
        let hat = board.wear_look(&[id(23)], false).expect("a cap");
        assert_eq!(hat.remove, vec![id(4)], "the hair and its bangs stay");
        let look = board.wear_look(&[id(21), id(25)], false).expect("a look");
        assert_eq!(look.remove, vec![id(2), id(3), id(4), id(5)]);
    }

    #[test]
    fn a_place_locked_to_add_keeps_what_it_holds_until_shift_swaps_once() {
        let mut data = Data::default();
        data.view.add_places.insert(Place::Hair);
        // never lockable, from a file written by hand
        data.view.add_places.insert(Place::Body);
        let items = closet();
        let worn = worn(&[(1, 1), (2, 2), (5, 6)]);
        let pinned = HashSet::new();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info,
        };
        // a click: `clash::adds` is false without Always add
        let added = board.drop_item(id(21), Place::Hair, false).expect("added");
        assert!(added.remove.is_empty(), "the old hair stays");
        assert_eq!(added.wear, vec![id(21)]);
        let swapped = board.drop_item(id(21), Place::Hair, true).expect("Shift");
        assert_eq!(swapped.remove, vec![id(2)], "Shift swaps once");
        assert_eq!(board.swap_item(id(21), Place::Hair).expect("swap").remove, vec![id(2)]);
        assert_eq!(
            board.drop_item(id(25), Place::Top, false).expect("top").remove,
            vec![id(5)],
            "the top swaps"
        );
        assert!(board.wear_pieces(&[id(21)], false).expect("pieces").remove.is_empty());
        let set = board.wear_set(&[id(21), id(25)], None).expect("set");
        assert_eq!(set.remove, vec![id(5)], "the hair only gains, the top swaps");
        // under Always add a click adds and Shift swaps, the lock or not
        let mut always = data.clone();
        always.view.always_add = true;
        let board = Worn {
            data: &always,
            worn: &worn,
            pinned: &pinned,
            info,
        };
        assert!(board.drop_item(id(21), Place::Hair, true).expect("click").remove.is_empty());
        assert_eq!(board.drop_item(id(21), Place::Hair, false).expect("Shift").remove, vec![id(2)]);
        // the body has no lock: a shape still replaces the shape
        assert!(!add_lockable(Place::Body) && !add_locked(&data, Place::Body));
        assert!(!adds_on(&data, false, Place::Body));
        assert!(adds_on(&data, true, Place::Body), "Shift still adds there");
        assert!(!add_lockable(Place::Jewelry), "jewellery only adds anyway");
        let text = serde_json::to_string(&Data::default()).expect("json");
        assert!(!text.contains("add_places"), "left out of the file while none is");
        let older: Data = serde_json::from_str(r#"{"view":{"always_add":true}}"#).expect("parse");
        assert!(older.view.add_places.is_empty());
    }

    #[test]
    fn an_outfit_named_after_the_body_it_fits_takes_the_top_and_the_bottom_off() {
        let data = Data::default();
        let items = [
            object(1, "[BODY] Legacy (f) Perky", 45, &[]),
            object(2, "Runa Jacket [Legacy F]", 1, &[]),
            object(3, "Runa Crop Top [Legacy F Perky]", 1, &[]),
            object(4, "Pella Skirt - BLACK (Legacy)", 6, &[]),
            object(5, "Bikini Nima Bottom (Legacy)", 10, &[]),
            object(6, "Ilse Tights [Legacy]", 6, &[]),
            object(7, "Vela Lashes - Toon - Bottom", 4, &[]),
            object(8, "Vela Lashes - Toon - Top", 4, &[]),
            object(20, "Kana Outfit [Legacy F Perky] *PBR*", 1, &["Kana Outfit [LEGACY FEMALE]"]),
            object(21, "Kana Outfit [HUD]", 31, &["Kana Outfit [LEGACY FEMALE]"]),
            object(22, "Mira Corset - legacy", 1, &[]),
        ];
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let on = worn(&[(1, 45), (2, 1), (3, 1), (4, 6), (5, 10), (6, 6), (7, 4), (8, 4)]);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &on,
            pinned: &pinned,
            info,
        };
        let change = board.wear_pieces(&[id(20), id(21)], false).expect("the outfit's card");
        assert_eq!(change.wear, vec![id(20), id(21)]);
        assert_eq!(change.remove, vec![id(2), id(3), id(4), id(5)]);
        assert_eq!(change.replaced, vec![Place::Top, Place::Bottom]);
        // worn, it shows on the dress place, and a top takes it off again
        let after = worn(&[(1, 45), (6, 6), (7, 4), (8, 4), (20, 1), (21, 31)]);
        let places = super::board(&data, &after, &pinned, info);
        assert_eq!(places.get(&Place::Dress), Some(&vec![id(20)]));
        assert!(!places.contains_key(&Place::Top) && !places.contains_key(&Place::Bottom));
        let board = Worn {
            data: &data,
            worn: &after,
            pinned: &pinned,
            info,
        };
        assert_eq!(board.wear_pieces(&[id(22)], false).expect("a corset").remove, vec![id(20)]);
    }

    #[test]
    fn a_rule_of_the_users_own_keeps_a_garment_on_the_body() {
        let mut data = Data::default();
        let sleeves = object(1, "Mira Corset - legacy", 1, &[]);
        assert_eq!(place_of(&data, &sleeves, None), (Place::Top, Sure::Guessed));
        data.rules.push(super::super::Rule {
            id: "mine".into(),
            enabled: true,
            category: "body".into(),
            when: tagging::Condition {
                name_words: vec!["mira".into()],
                ..Default::default()
            },
        });
        assert_eq!(place_of(&data, &sleeves, None), (Place::Body, Sure::Guessed));
        // the same for a word added to the rule the body's names start in
        data.rules.pop();
        let body = data.rules.iter_mut().find(|r| r.id == tagging::BODY_WORDS).expect("a default rule");
        body.when.name_words.push("mira".into());
        let plain = object(2, "Mira Corset", 1, &[]);
        assert_eq!(place_of(&data, &plain, None), (Place::Body, Sure::Guessed));
        let both = place_of(&data, &sleeves, None);
        assert_eq!(both, (Place::Body, Sure::Guessed), "beside a body's name");
    }

    #[test]
    fn a_place_the_user_turned_down_does_not_come_back_by_the_name() {
        let corset = object(1, "Mira Corset", 1, &[]);
        let mut data = Data::default();
        assert_eq!(place_of(&data, &corset, None), (Place::Top, Sure::Guessed));
        data.set_category(id(1), "tops", false);
        assert_eq!(place_of(&data, &corset, None), (Place::Accessories, Sure::Unknown));
        let mut data = Data::default();
        for rule in data.rules.iter_mut().filter(|r| r.category == "tops") {
            rule.enabled = false;
        }
        assert_eq!(place_of(&data, &corset, None), (Place::Accessories, Sure::Unknown));
        data.rules.retain(|r| r.category != "tops");
        assert_eq!(place_of(&data, &corset, None), (Place::Accessories, Sure::Unknown));
    }

    #[test]
    fn a_box_to_unpack_goes_on_beside_what_is_worn() {
        let data = Data::default();
        for (n, name) in [
            "Runa Bodysuit wear to unpack",
            "Kana Outfit - MegaPack",
            "Pella hairstyle [BASIC PACK]",
            "Pella hairstyle [BLOGGER PACK]",
            "Kana Outfit [BOX]",
            "Mira Corset - Unpacking Box",
            "Mira Corset - Unpacking",
        ]
        .into_iter()
        .enumerate()
        {
            let sold = object(n as u128 + 1, name, 1, &[]);
            assert_eq!(place_of(&data, &sold, None), (Place::Accessories, Sure::Unknown), "{name}");
        }
    }

    #[test]
    fn a_size_before_head_is_a_hair_and_takes_the_old_hair_off() {
        let data = Data::default();
        let gift = object(
            30,
            "Elin - Bramble - (S Head - XL Breast)",
            2,
            &["Elin - Bramble (Group Gift)", "#hair"],
        );
        assert_eq!(place_of(&data, &gift, None), (Place::Hair, Sure::Guessed));
        let loose = object(31, "Elin - Bramble - (L Head - M Breast)", 2, &[]);
        assert_eq!(
            place_of(&data, &loose, None),
            (Place::Hair, Sure::Guessed),
            "the head size alone says it"
        );
        assert!(!tagging::suggestions(&data, &loose, None).contains(&"head".to_string()));
        for name in ["Lelutka Head S", "Genus Head", "Lelutka M Head"] {
            assert_eq!(place_of(&data, &object(32, name, 2, &[]), None).0, Place::Body, "{name}");
        }
        let mut items = closet();
        items.push(gift);
        let worn = worn(&[(1, 1), (2, 2), (3, 2)]);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        let hair = board.drop_item(id(30), Place::Hair, false).expect("the gift's hair");
        assert_eq!(hair.remove, vec![id(2), id(3)]);
        assert_eq!(
            board.drop_item(id(30), Place::Body, false),
            Err(Refusal::WrongPlace { belongs: Place::Hair })
        );
    }

    /// On the avatar: a top, a skirt, shoes, a bra, panties and socks; in
    /// the wardrobe a second bra, a lingerie set, a garter belt, tights, leg
    /// warmers, a dress and shoes. The underwear and the stockings are put
    /// on their places by hand, whatever the rules say of them.
    fn drawer() -> (Data, Vec<ItemInfo>, Vec<WornItem>) {
        let mut data = Data::default();
        for n in [4, 5, 20, 21, 22] {
            data.set_place(id(n), Some(Place::Underwear));
        }
        for n in [6, 23, 24] {
            data.set_place(id(n), Some(Place::Stockings));
        }
        let items = vec![
            object(1, "Mira Blouse", 1, &[]),
            object(2, "Mira Skirt", 1, &[]),
            object(3, "Mira Pumps", 7, &[]),
            object(4, "Mira Lace Bra", 1, &[]),
            object(5, "Mira Lace Panties", 1, &[]),
            object(6, "Mira Knee Socks", 1, &[]),
            object(20, "Kana Bralette", 1, &[]),
            object(21, "Kana Lingerie Set", 1, &[]),
            object(22, "Kana Garter Belt", 1, &[]),
            object(23, "Kana Tights", 1, &[]),
            object(24, "Kana Leg Warmers", 1, &[]),
            object(25, "Kana Dress", 1, &[]),
            object(26, "Kana Boots", 7, &[]),
        ];
        let worn = worn(&[(1, 1), (2, 1), (3, 7), (4, 1), (5, 1), (6, 1)]);
        (data, items, worn)
    }

    #[test]
    fn underwear_and_stockings_take_off_only_their_own_kind() {
        let (data, items, worn) = drawer();
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        let off = |n: u128, place: Place| board.drop_item(id(n), place, false).expect("drop");
        assert_eq!(off(20, Place::Underwear).remove, vec![id(4)], "a bra for the bra");
        assert_eq!(off(20, Place::Underwear).replaced, vec![Place::Underwear]);
        assert_eq!(off(21, Place::Underwear).remove, vec![id(4), id(5)], "a set for both");
        assert!(off(22, Place::Underwear).remove.is_empty(), "no garter belt is worn");
        assert!(off(22, Place::Underwear).replaced.is_empty());
        assert_eq!(off(23, Place::Stockings).remove, vec![id(6)], "tights for the socks");
        assert!(off(24, Place::Stockings).remove.is_empty(), "leg warmers go on over them");
        // Shift adds, and no clothes touch the two places
        assert!(board.drop_item(id(20), Place::Underwear, true).expect("Shift").remove.is_empty());
        assert_eq!(off(25, Place::Dress).remove, vec![id(1), id(2)]);
        assert_eq!(off(26, Place::Shoes).remove, vec![id(3)]);
        // several at once: each its own kind, and none of them for another
        let picked = board.wear_pieces(&[id(20), id(22), id(23)], false).expect("selection");
        assert_eq!(picked.remove, vec![id(4), id(6)]);
        let set = board.wear_set(&[id(20), id(23), id(24)], None).expect("set");
        assert_eq!(set.remove, vec![id(4), id(6)]);
        assert_eq!(set.replaced, vec![Place::Underwear, Place::Stockings]);
    }

    #[test]
    fn the_underwear_and_the_stockings_lock_to_add_like_the_clothes() {
        let (mut data, items, worn) = drawer();
        assert!(add_lockable(Place::Underwear) && add_lockable(Place::Stockings));
        data.view.add_places.insert(Place::Underwear);
        let pinned = HashSet::new();
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &pinned,
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        assert!(board.drop_item(id(20), Place::Underwear, false).expect("click").remove.is_empty());
        assert_eq!(
            board.drop_item(id(20), Place::Underwear, true).expect("Shift").remove,
            vec![id(4)],
            "Shift swaps once on a locked place"
        );
        let set = board.wear_set(&[id(20), id(23)], None).expect("set");
        assert_eq!(set.remove, vec![id(6)], "the locked underwear only gains");
    }

    #[test]
    fn a_look_keeps_the_ears_and_lashes_of_the_head() {
        let items = [
            object(1, "Vela Head [Lelutka]", 2, &[]),
            object(2, "Vela Elf Ears [Lelutka Evo]", 2, &[]),
            object(3, "Vela Lashes [Lelutka]", 2, &[]),
            object(4, "Vela Freckles Legacy", 1, &[]),
            object(5, "Mira Cat Ears", 12, &[]),
            object(6, "Mira Backpack", 9, &[]),
            object(10, "Runa Backpack", 9, &[]),
            object(11, "Runa Dress", 1, &[]),
            object(12, "Juniper Lashes [Lelutka]", 2, &[]),
            object(13, "Juniper Head [Lelutka]", 2, &[]),
            object(14, "Vela Fox Tail [Legacy]", 11, &[]),
            object(15, "Vela Angel Wings (Legacy)", 9, &[]),
        ];
        let on = worn(&[(1, 2), (2, 2), (3, 2), (4, 1), (5, 12), (6, 9)]);
        let look = |data: &Data, on: &[WornItem], look: &[u128], body: bool| {
            let pinned = HashSet::new();
            let board = Worn {
                data,
                worn: on,
                pinned: &pinned,
                info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
            };
            let look: Vec<Uuid> = look.iter().copied().map(id).collect();
            let change = board.wear_look(&look, body).expect("a look");
            let mut remove = change.remove;
            remove.sort();
            (change.wear, remove)
        };
        let ids = |list: &[u128]| list.iter().copied().map(id).collect::<Vec<_>>();
        let mut data = Data::default();
        assert_eq!(place_of(&data, &items[1], None).0, Place::Accessories);
        // a bag takes off the bag and the ears of no head
        assert_eq!(look(&data, &on, &[10, 11], false), (ids(&[10, 11]), ids(&[5, 6])));
        // its category confirmed, they still go with the head
        data.set_category(id(3), "makeup", true);
        assert_eq!(look(&data, &on, &[10, 11], false).1, ids(&[5, 6]));
        // put on the accessories by hand, they are one
        data.set_place(id(3), Some(Place::Accessories));
        assert_eq!(look(&data, &on, &[10, 11], false).1, ids(&[3, 5, 6]));
        // the other way round: the body of a look brings them along
        let data = Data::default();
        assert_eq!(look(&data, &[], &[1, 2, 3, 4, 10, 11], true), (ids(&[1, 2, 3, 4]), Vec::new()));
        // a new head takes the old one off with all on its point
        assert_eq!(look(&data, &on, &[12, 13], true), (ids(&[12, 13]), ids(&[1, 2, 3])));
        // lashes alone take off no head
        assert_eq!(look(&data, &on, &[12], false), (ids(&[12]), ids(&[2, 3])));
        // a tail and wings are the look's, whatever body they are made for
        assert_eq!(look(&data, &on, &[11, 14, 15], false), (ids(&[11, 14, 15]), ids(&[5, 6])));
        let winged = worn(&[(1, 2), (2, 2), (14, 11), (15, 9)]);
        assert_eq!(look(&data, &winged, &[10], false).1, ids(&[14, 15]));
    }
}
