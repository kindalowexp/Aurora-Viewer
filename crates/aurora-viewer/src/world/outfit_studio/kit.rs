//! Layers sold as a kit (Outfit Studio, Aurora's own: none of the reference
//! viewers has it): tights a store hands out as painted layers the wearer
//! stacks on their own, a hose, a waistband over it, a sock or stars on top.
//! Their names begin with the number of the layer, "1 Kova - Waistband
//! Black", "2 Kova - Ribbed Tights Black", "3 Kova - Swirl Overlay Legs
//! Tintable", and the folder says that it is legwear ("Kova - Layered
//! Pantyhose").
//!
//! This module reads one name; the card of a kit is made by
//! `variants::stack`. Three rules ask it for a piece on its own: its place
//! is the Stockings whatever its name says (`settle`: "Swirl Overlay" is no
//! skin there), what it takes off and what takes it off (`stands_in`), and
//! which object beside the layers is the box of an older release (`pack`).
//! The outfit asks for a layer's number (`layer_in`): a new one goes on
//! under the higher ones worn (`world::appearance`).
//! Only a name that begins with one digit in a folder of legwear is read, so
//! that nothing else changes.

use super::pieces::Word;
use super::under::{self, LEGWEAR};
use super::{AT_CLOTHING, ItemInfo, board::Place, my_versions, wt};
use crate::world::inventory::Inventory;
use aurora_net::inventory::InvItem;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// The fewest layers of the hose a kit has.
pub const LEAST: usize = 2;

/// Words of a layer that goes on with the hose and is none itself.
const BESIDE: &[&str] = &[
    "waistband",
    "waistbands",
    "waist",
    "band",
    "belt",
    "overlay",
    "overlays",
    "seam",
    "seams",
    "bow",
    "bows",
];
/// A word that says a layer takes the wearer's own colour.
const TINTABLE: &[&str] = &["tintable", "tintables", "tint", "tinted"];
/// Words that say nothing of what a layer shows.
const FILLERS: &[&str] = &["overlay", "overlays", "layer", "layers"];
/// Words on a pack that name no product.
const PACK: &[&str] = &["full", "pack", "fatpack", "update", "updated", "the", "and", "with", "box"];

/// A layer of a kit, as its name reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// The number its name begins with: the layers are worn in that order.
    pub number: u8,
    /// What it is, in the maker's words, without the store, the colour and
    /// the release: "Ribbed Tights", "Scallop Waistband", "Swirl Legs".
    pub style: Vec<String>,
    /// Its colour as the maker wrote it ("White Tintable"); empty without.
    pub colour: String,
    /// It comes in a colour, not only tintable.
    pub coloured: bool,
    /// It goes on with the hose (`BESIDE`).
    pub beside: bool,
}

/// Whether a folder's name says legwear.
pub fn of_legs(folder: &str) -> bool {
    under::kinds(Place::Stockings, folder) & LEGWEAR != 0
}

/// The layer a name says; `None` for one that does not begin with a single
/// digit and a word ("20 Den Tights", "3D Lashes") or says nothing else.
pub fn read(name: &str) -> Option<Layer> {
    let mut chars = name.trim().chars();
    let number = chars.next()?.to_digit(10).filter(|n| *n > 0).and_then(|n| u8::try_from(n).ok())?;
    let rest = chars.as_str();
    if !rest.starts_with(char::is_whitespace) || !rest.trim_start().starts_with(char::is_alphabetic) {
        return None;
    }
    let parts: Vec<&str> = rest.split(" - ").map(str::trim).filter(|p| !p.is_empty()).collect();
    // the store's name first, unless what is left says only a colour
    let past_store = parts.get(1..).filter(|rest| !rest.is_empty()).and_then(|rest| layer(number, rest));
    past_store.or_else(|| layer(number, &parts))
}

fn layer(number: u8, parts: &[&str]) -> Option<Layer> {
    let mut words: Vec<&str> = parts.iter().flat_map(|part| part.split_whitespace()).collect();
    while words.last().is_some_and(|w| release(w)) {
        words.pop();
    }
    let mut colour: Vec<&str> = Vec::new();
    let mut coloured = false;
    while let Some(word) = words.last() {
        let lower = bare(word);
        let hue = Word::read(&lower).hue();
        if !hue && !TINTABLE.contains(&lower.as_str()) {
            break;
        }
        coloured |= hue;
        colour.insert(0, word);
        words.pop();
    }
    let says = |list: &[&str]| words.iter().any(|w| list.contains(&bare(w).as_str()));
    let beside = says(BESIDE);
    let telling: Vec<&str> = words.iter().copied().filter(|w| !FILLERS.contains(&bare(w).as_str())).collect();
    let style = if telling.is_empty() { words } else { telling };
    (!style.is_empty()).then(|| Layer {
        number,
        style: style.into_iter().map(str::to_string).collect(),
        colour: colour.join(" "),
        coloured,
        beside,
    })
}

/// The name of a kit's folder without the pack and the release it ends
/// with: "Kova - Layered Pantyhose" of "… FULL 2.4 2K Update".
pub fn title(folder: &str) -> String {
    let mut words: Vec<&str> = folder.split_whitespace().collect();
    while words.len() > 1
        && words
            .last()
            .is_some_and(|w| release(w) || bare(w).is_empty() || PACK.contains(&bare(w).as_str()))
    {
        words.pop();
    }
    words.join(" ")
}

/// A word in lower case without the signs around it.
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// "V3", "1.21", "2K".
fn release(word: &str) -> bool {
    let word = bare(word);
    let digits = word.strip_prefix('v').or_else(|| word.strip_suffix('k')).unwrap_or(&word);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// The layer of a kit an item is: painted on, in a folder of legwear.
pub fn of(item: &ItemInfo) -> Option<Layer> {
    let painted = item.is_clothing() && matches!(item.flags_type, wt::TATTOO | wt::UNIVERSAL);
    if !painted || !item.folders.first().is_some_and(|folder| of_legs(folder)) {
        return None;
    }
    read(&item.name)
}

/// The kit an item of the inventory is a layer of, by its folder, and the
/// layer's number: `world::appearance` stacks the worn ones by it. A version
/// of the user's in the kit's "#variations" is a layer of the same kit.
pub fn layer_in(inv: &Inventory, id: Uuid) -> Option<(Uuid, u8)> {
    let item = inv.items.get(&id)?;
    let number = painted(item).then(|| read(&item.name)).flatten()?.number;
    let folder = my_versions::product_folder(inv, item.parent, None);
    (of_legs(&inv.folders.get(&folder)?.info.name) && stacked(inv, folder, item.creator)).then_some((folder, number))
}

/// Whether two layers of a kit are the same piece, in two colours maybe.
pub fn same_piece(inv: &Inventory, a: Uuid, b: Uuid) -> bool {
    let piece = |id: Uuid| {
        let layer = read(&inv.items.get(&id)?.name)?;
        Some((layer.number, layer.beside, layer.style.join(" ").to_lowercase()))
    };
    piece(a).is_some_and(|own| piece(b) == Some(own))
}

fn painted(item: &InvItem) -> bool {
    item.asset_type == AT_CLOTHING && matches!((item.flags & 0xff) as u8, wt::TATTOO | wt::UNIVERSAL)
}

/// Whether a folder of legwear holds a kit of `maker`'s, by what its card
/// asks for (`variants::stack`): a hose in some cuts or colours, and a layer
/// of another number. Tights and socks of several stores the user keeps in
/// "Stockings" are none.
fn stacked(inv: &Inventory, folder: Uuid, maker: Uuid) -> bool {
    let mut numbers: BTreeSet<u8> = BTreeSet::new();
    let mut hoses: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    for item in my_versions::pieces(inv, folder) {
        if item.creator == maker
            && painted(item)
            && let Some(layer) = read(&item.name)
        {
            numbers.insert(layer.number);
            if layer.coloured && !layer.beside {
                let own = format!("{}|{}", layer.style.join(" "), layer.colour).to_lowercase();
                hoses.entry(layer.number).or_default().insert(own);
            }
        }
    }
    numbers.len() > 1 && hoses.values().any(|own| own.len() >= LEAST)
}

/// Whether `coming`, put on the Stockings, stands in for the worn `old`
/// where one of them is a layer of a kit; `None` when none is, and the
/// names say it alone (`under::replaces`). New tights take off the whole
/// kit; of the same kit only the same layer in another cut or colour goes.
pub fn stands_in(coming: &ItemInfo, old: &ItemInfo) -> Option<bool> {
    let legs = |item: &ItemInfo| under::kinds(Place::Stockings, &item.name) & LEGWEAR != 0;
    Some(match (of(coming), of(old)) {
        (None, None) => return None,
        (Some(new), Some(worn)) if coming.folders.first() == old.folders.first() => {
            new.number == worn.number && new.coloured && worn.coloured && new.beside == worn.beside
        }
        (Some(new), worn) => new.coloured && !new.beside && (worn.is_some() || legs(old)),
        (None, Some(_)) => legs(coming),
    })
}

/// Whether an object lying among a kit's layers is a box of the kit, an
/// older release beside the new layers ("Kova - Layered Pantyhose FULL 2.3
/// 1K" in "Kova - Layered Pantyhose FULL 2.4 2K Update"): every word of its
/// name is the folder's, two at least.
pub fn pack(name: &str, folder: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let split = text.split(|c: char| !c.is_alphanumeric());
        let words = split.map(str::to_lowercase).filter(|w| w.chars().nth(1).is_some());
        words
            .filter(|w| !w.chars().any(|c| c.is_ascii_digit()) && !PACK.contains(&w.as_str()))
            .collect()
    };
    let (own, place) = (words(name), words(folder));
    own.len() > 1 && own.iter().all(|w| place.contains(w))
}

#[cfg(test)]
mod tests {
    use super::super::{AT_CLOTHING, AT_OBJECT};
    use super::*;
    use uuid::Uuid;

    const KIT: &str = "Kova - Layered Pantyhose FULL 2.4 2K Update";

    fn said(name: &str) -> (u8, String, String, bool, bool) {
        let l = read(name).unwrap_or_else(|| panic!("{name}"));
        (l.number, l.style.join(" "), l.colour, l.coloured, l.beside)
    }

    fn item(name: &str, folder: &str) -> ItemInfo {
        ItemInfo {
            id: Uuid::nil(),
            name: name.into(),
            asset_type: AT_CLOTHING,
            flags_type: wt::TATTOO,
            copy: true,
            folders: vec![folder.into()],
        }
    }

    #[test]
    fn a_layer_says_its_number_its_cut_and_its_colour() {
        let is = |name: &str, number, style: &str, colour: &str, coloured, beside| {
            assert_eq!(said(name), (number, style.into(), colour.into(), coloured, beside), "{name}");
        };
        is("1 Kova - Waistband Black", 1, "Waistband", "Black", true, true);
        is(
            "1 Kova - Scallop Waistband White Tintable",
            1,
            "Scallop Waistband",
            "White Tintable",
            true,
            true,
        );
        is("2 Kova - One Leg Low Red", 2, "One Leg Low", "Red", true, false);
        is("2 Kova - Tights - Pink", 2, "Tights", "Pink", true, false);
        is("2 Tights - Pink", 2, "Tights", "Pink", true, false);
        is("3 Kova - Sock Overlay Tintable V2", 3, "Sock", "Tintable", false, true);
        is("3 Kova - Swirl Overlay Legs Tintable", 3, "Swirl Legs", "Tintable", false, true);
        for name in ["20 Den Tights Black", "3D Tights", "2 - 3", "Tights Black", "0 Tights", "2K Tights"] {
            assert_eq!(read(name), None, "{name}");
        }
    }

    #[test]
    fn only_a_painted_layer_in_a_folder_of_legwear_is_one() {
        assert!(of(&item("1 Kova - Waistband Black", KIT)).is_some());
        assert_eq!(of(&item("1 Kova - Blush Pink", "Kova Makeup")), None);
        assert_eq!(of(&item("Kova - Waistband Black", KIT)), None);
        let object = ItemInfo {
            asset_type: AT_OBJECT,
            flags_type: 0,
            ..item("1 Kova - Waistband Black", KIT)
        };
        assert_eq!(of(&object), None);
    }

    #[test]
    fn new_tights_take_the_whole_kit_off_and_a_layer_only_its_own() {
        let kit = |name: &str| item(name, KIT);
        let other = item("Mira Tights", "Mira Tights");
        for worn in [
            "1 Kova - Waistband Black",
            "2 Kova - One Leg Black",
            "3 Kova - Swirl Overlay Legs Tintable",
        ] {
            assert_eq!(stands_in(&other, &kit(worn)), Some(true), "{worn}");
        }
        assert_eq!(stands_in(&kit("2 Kova - One Leg Black"), &other), Some(true));
        assert_eq!(stands_in(&kit("1 Kova - Waistband Black"), &other), Some(false));
        assert_eq!(stands_in(&kit("3 Kova - Sock Overlay Tintable V2"), &other), Some(false));
        let warmers = item("Mira Leg Warmers", "Mira");
        assert_eq!(stands_in(&kit("2 Kova - One Leg Black"), &warmers), Some(false));
        assert_eq!(stands_in(&warmers, &kit("2 Kova - One Leg Black")), Some(false));
        assert_eq!(stands_in(&other, &warmers), None);
        let within = |coming: &str, old: &str| stands_in(&kit(coming), &kit(old));
        assert_eq!(within("2 Kova - One Leg Black", "2 Kova - Tights Red"), Some(true));
        assert_eq!(within("1 Kova - Waistband Black", "1 Kova - Scallop Waistband Red"), Some(true));
        assert_eq!(within("1 Kova - Waistband Black", "2 Kova - Tights Black"), Some(false));
        let stars = |on: &str| format!("3 Kova - Swirl Overlay {on} Tintable");
        assert_eq!(within(&stars("Legs"), &stars("Arms")), Some(false));
    }

    #[test]
    fn the_title_of_a_kit_leaves_the_pack_and_the_release_out() {
        for (folder, want) in [
            (KIT, "Kova - Layered Pantyhose"),
            ("Kova - Layered Pantyhose (Full Pack) V2", "Kova - Layered Pantyhose"),
            ("Kova Tights - ", "Kova Tights"),
            ("Full", "Full"),
        ] {
            assert_eq!(title(folder), want, "{folder}");
        }
    }

    #[test]
    fn an_older_box_beside_the_layers_is_told_by_its_words() {
        assert!(pack("Kova - Layered Pantyhose FULL 2.31 1K", KIT));
        assert!(!pack("Kova - Garter Belt", KIT));
        assert!(!pack("Kova - Layered Pantyhose HUD", KIT), "no box");
        assert!(!pack("Kova", KIT), "one word says too little");
        assert!(!pack("1.21 1K", KIT));
    }
}
