//! What the Body (base) place of the Studio's look is made of: the mesh
//! head and the mesh body, the system body parts by wearable type (shape,
//! skin, eyes, hair base), and the rest (tattoo and universal layers,
//! physics, hands, feet, any other piece of the base). Aurora's own: the
//! reference viewers have no such board.
//!
//! The head and the body are told from the other attachments of the place
//! by their names, the nearest folder's when the name says nothing, and
//! their categories: a head names itself or a maker of heads, a body names
//! itself or a maker of bodies (`fit`), and hands, feet, lashes or ears are
//! pieces beside them. When in doubt a piece stays with the rest: the tile
//! then shows "no mesh head" rather than a wrong one. Only names are read.

use super::{AT_OBJECT, Data, ItemInfo, fit, pieces, tagging, wt};
use std::collections::BTreeMap;
use uuid::Uuid;

/// The skull, attachment point 2, where mesh heads go.
const SKULL: u8 = 2;
/// The least score of a head, and of a body (`scores`).
const HEAD_MIN: i32 = 3;
const BODY_MIN: i32 = 2;

/// Makers of mesh heads, as the words their heads' names carry and as they
/// write their names (never translated).
const HEAD_MAKERS: &[(&str, &str)] = &[
    ("lelutka", "Lelutka"),
    ("genus", "Genus"),
    ("catwa", "Catwa"),
    ("laq", "LAQ"),
    ("akeruka", "Akeruka"),
    // the short names clothing and skins use
    ("lel", "Lelutka"),
    ("lelu", "Lelutka"),
    ("evox", "Lelutka"),
    ("lelutkaevox", "Lelutka"),
    ("hdpro", "Catwa"),
];

/// Words of the pieces worn beside a head or a body, never the head or the
/// body itself.
const BESIDE: &[&str] = &[
    "hand",
    "hands",
    "foot",
    "feet",
    "nails",
    "lashes",
    "eyelashes",
    "brows",
    "eyebrows",
    "ears",
    "teeth",
];

/// Words of what is worn on a head that name no piece of clothing by
/// themselves (`pieces`): "Silk Head Wrap".
const ON_HEAD: &[&str] = &["wrap", "scarf", "chain", "net", "bandage", "pet", "plush"];

/// The worn items of the Body (base) place, sorted for its tile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Base {
    pub head: Option<Uuid>,
    pub body: Option<Uuid>,
    /// The system body parts, one of each wearable type.
    pub shape: Option<Uuid>,
    pub skin: Option<Uuid>,
    pub eyes: Option<Uuid>,
    /// The system hair: the base under a mesh hair.
    pub hair: Option<Uuid>,
    /// Everything else, in the place's order.
    pub rest: Vec<Uuid>,
    /// Whether any piece is an attachment: a mesh avatar, even when neither
    /// its head nor its body is told from the other pieces.
    pub mesh: bool,
}

impl Base {
    /// The system body parts worn, with their wearable type, in the order
    /// the tile lists them: shape, skin, eyes, hair base.
    pub fn parts(&self) -> Vec<(u8, Uuid)> {
        [
            (wt::SHAPE, self.shape),
            (wt::SKIN, self.skin),
            (wt::EYES, self.eyes),
            (wt::HAIR, self.hair),
        ]
        .into_iter()
        .filter_map(|(kind, id)| id.map(|id| (kind, id)))
        .collect()
    }
}

/// Sorts the items of the Body (base) place, `items` in the place's order;
/// `point` gives the point an attachment is worn on. The best head and the
/// best body win, the first of them on a tie; a second body part of a type
/// and an item the inventory does not know go with the rest.
pub fn base(data: &Data, items: &[Uuid], info: impl Fn(Uuid) -> Option<ItemInfo>, point: impl Fn(Uuid) -> Option<u8>) -> Base {
    let mut base = Base::default();
    let mut head: Option<(Uuid, i32)> = None;
    let mut body: Option<(Uuid, i32)> = None;
    let mut others: Vec<Uuid> = Vec::new();
    for &id in items {
        let Some(it) = info(id) else {
            others.push(id);
            continue;
        };
        if it.is_bodypart() {
            let slot = match it.flags_type {
                wt::SHAPE => &mut base.shape,
                wt::SKIN => &mut base.skin,
                wt::EYES => &mut base.eyes,
                wt::HAIR => &mut base.hair,
                _ => {
                    others.push(id);
                    continue;
                }
            };
            if slot.is_none() {
                *slot = Some(id);
            } else {
                others.push(id);
            }
            continue;
        }
        if !it.is_attachment() {
            others.push(id);
            continue;
        }
        base.mesh = true;
        // the point it is worn on, else the one it was saved with
        let at = point(id).filter(|p| *p != 0).or(it.saved_point().filter(|p| *p != 0));
        let (as_head, as_body) = scores(data, &it, at);
        if as_head >= HEAD_MIN && as_head >= as_body {
            if head.is_none_or(|(_, best)| as_head > best) {
                head = Some((id, as_head));
            }
        } else if as_body >= BODY_MIN && body.is_none_or(|(_, best)| as_body > best) {
            body = Some((id, as_body));
        }
        others.push(id);
    }
    base.head = head.map(|(id, _)| id);
    base.body = body.map(|(id, _)| id);
    base.rest = others
        .into_iter()
        .filter(|id| Some(*id) != base.head && Some(*id) != base.body)
        .collect();
    base
}

/// The words of a name, lower case, split on everything that is not a
/// letter or a digit, each with the version digits after it dropped
/// ("Genus2" is "genus"), as `fit` reads a body's name.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn says(words: &[String], wanted: &[&str]) -> bool {
    words.iter().any(|w| wanted.contains(&w.as_str()))
}

/// How much an attachment looks like a mesh head, and like a mesh body,
/// `point` the one it is on. A head says "head" (+4), names a maker of
/// heads (+2), is in the head category (+2: the default rule asks for the
/// skull and a head word) and sits on the skull (+1). A body says "body"
/// (+4), names a maker of bodies (+2, `fit::item_brands`) and is in the body
/// category (+1). A piece worn beside them (lashes, ears, hands, feet…)
/// loses 4 on both.
fn scores(data: &Data, it: &ItemInfo, point: Option<u8>) -> (i32, i32) {
    let words = words(&it.name);
    let categories = tagging::effective(data, it, point);
    let (mut head, mut body) = (0, 0);
    if says(&words, &["head", "kopf"]) {
        head += 4;
    }
    if head_maker(it).is_some() {
        head += 2;
    }
    if categories.contains("head") {
        head += 2;
    }
    if point == Some(SKULL) {
        head += 1;
    }
    if says(&words, &["body", "meshbody"]) {
        body += 4;
    }
    if !fit::item_brands(it).is_empty() {
        body += 2;
    }
    if categories.contains("body") {
        body += 1;
    }
    if says(&words, BESIDE) {
        head -= 4;
        body -= 4;
    }
    (head, body)
}

/// The maker of a mesh head, as it writes its name: the one its name
/// names, else its own folder's, else the folder above (as `fit` reads a
/// body's).
pub fn head_maker(item: &ItemInfo) -> Option<&'static str> {
    std::iter::once(item.name.as_str())
        .chain(item.folders.iter().map(String::as_str))
        .find_map(|text| {
            let words = words(text);
            HEAD_MAKERS
                .iter()
                .find(|(word, _)| words.iter().any(|w| w == word))
                .map(|(_, name)| *name)
        })
}

/// Short names of heads that are other words too ("AK-47", a logo tee): they
/// count only on a head and on what says what it is made for.
const HEAD_CODES: &[(&str, &str)] = &[("ak", "Akeruka"), ("visage", "Slink"), ("logo", "Logo")];

/// The makers of mesh heads a name says, each once, as they write their
/// names; `says` tells whether it says a word (lower case), `codes` whether
/// it says one of `HEAD_CODES`.
pub fn head_makers(says: impl Fn(&str) -> bool, codes: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let named = HEAD_MAKERS.iter().filter(|(word, _)| says(word));
    let coded = HEAD_CODES.iter().filter(|(word, _)| codes(word));
    let mut makers: Vec<&'static str> = named.chain(coded).map(|(_, name)| *name).collect();
    if says("evo") && says("x") {
        makers.push("Lelutka");
    }
    makers.sort_unstable();
    makers.dedup();
    makers
}

/// The makers whose heads' alphas suit what is worn: those the mesh head
/// itself names (else the nearest folder's that names any) and the one its
/// skin names, for a head may wear the skins, and so the alphas, made for
/// another maker's. When neither says one, every item that names one maker
/// only votes for it (eyes, lashes, the head's HUD, a jewel), and two votes
/// or more, and more than any other maker has, tell it. An alpha has no
/// vote: it may be the wrong one. Empty while the head is not known.
pub fn worn_heads(worn: &[ItemInfo]) -> Vec<&'static str> {
    let mut heads: Vec<&'static str> = Vec::new();
    let mut votes: BTreeMap<&'static str, u32> = BTreeMap::new();
    for item in worn {
        let layer = item.asset_type != AT_OBJECT;
        if layer && item.flags_type == wt::ALPHA {
            continue;
        }
        let own = words(&item.name);
        // "Silk Head Wrap", "Crown S Head": worn on the head
        let on_it = || says(&own, ON_HEAD) || own.iter().any(|w| pieces::Word::read(w).piece.is_some());
        let head = !layer && says(&own, &["head", "kopf"]) && !says(&own, BESIDE) && !says(&own, &["hud"]) && !on_it();
        let skin = layer && (item.flags_type == wt::SKIN || says(&own, &["skin"])) && !says(&own, &["body"]);
        let said = |words: &[String]| {
            let has = |w: &str| words.iter().any(|own| own == w);
            head_makers(has, |w| head && has(w))
        };
        let named = said(&own);
        if skin && named.len() == 1 {
            heads.extend(&named);
        }
        let folders = || {
            item.folders
                .iter()
                .map(|folder| said(&words(folder)))
                .find(|makers| !makers.is_empty())
        };
        let makers = if named.is_empty() { folders().unwrap_or_default() } else { named };
        if head {
            heads.extend(&makers);
        } else if let [maker] = makers[..] {
            *votes.entry(maker).or_default() += 1;
        }
    }
    if heads.is_empty() {
        let best = votes.values().copied().max().filter(|n| *n > 1);
        let leaders: Vec<&'static str> = votes.iter().filter(|(_, n)| Some(**n) == best).map(|(maker, _)| *maker).collect();
        if let [maker] = leaders[..] {
            heads.push(maker);
        }
    }
    heads.sort_unstable();
    heads.dedup();
    heads
}

/// The maker of a mesh body, when its names say one only.
pub fn body_maker(item: &ItemInfo) -> Option<&'static str> {
    let brands = fit::item_brands(item);
    let mut named = brands.iter();
    match (named.next(), named.next()) {
        (Some(brand), None) => Some(brand.name()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AT_BODYPART, AT_CLOTHING};
    use super::*;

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

    fn layer(n: u128, name: &str, kind: u8) -> ItemInfo {
        ItemInfo {
            asset_type: AT_CLOTHING,
            flags_type: kind,
            ..object(n, name, 0)
        }
    }

    fn part(n: u128, name: &str, kind: u8) -> ItemInfo {
        ItemInfo {
            asset_type: AT_BODYPART,
            flags_type: kind,
            ..object(n, name, 0)
        }
    }

    /// Sorts `items` as worn, each on its saved point.
    fn sort(items: &[ItemInfo]) -> Base {
        let ids: Vec<Uuid> = items.iter().map(|i| i.id).collect();
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let point = |u: Uuid| items.iter().find(|i| i.id == u).and_then(ItemInfo::saved_point);
        base(&Data::default(), &ids, info, point)
    }

    #[test]
    fn a_mesh_avatar_is_its_head_its_body_its_parts_and_the_rest() {
        let items = [
            part(1, "Lara Shape", wt::SHAPE),
            object(2, "Maitreya Mesh Body - Lara V5.3", 10),
            part(3, "Skin Base", wt::SKIN),
            object(4, "LeLutka EVO X Head - Avalon 3.1", 2),
            part(5, "Eyes", wt::EYES),
            part(6, "Hair Base", wt::HAIR),
            object(7, "Slink Feet", 7),
            layer(8, "Freckles Tattoo", wt::TATTOO),
            layer(9, "Body Hair BOM", wt::UNIVERSAL),
            object(10, "Lelutka Lashes", 2),
        ];
        let base = sort(&items);
        assert_eq!(base.head, Some(id(4)));
        assert_eq!(base.body, Some(id(2)));
        assert_eq!(
            base.parts(),
            vec![(wt::SHAPE, id(1)), (wt::SKIN, id(3)), (wt::EYES, id(5)), (wt::HAIR, id(6))]
        );
        assert_eq!(base.rest, vec![id(7), id(8), id(9), id(10)], "the place's order kept");
        assert!(base.mesh);
    }

    #[test]
    fn a_body_named_by_its_maker_alone_is_the_body() {
        let base = sort(&[object(1, "eBody REBORN Waifu", 10), object(2, "Kupra Hands", 5)]);
        assert_eq!(base.body, Some(id(1)));
        assert_eq!(base.rest, vec![id(2)], "hands are beside the body");
        // a folder names the maker of a body that only says it is one
        let mut body = object(3, "Mesh Body v6", 10);
        body.folders = vec!["Legacy Perky".into(), "Bodies".into()];
        assert_eq!(body_maker(&body), Some("Legacy"));
        assert_eq!(body_maker(&object(4, "Top (Maitreya, Legacy)", 10)), None, "made for two bodies");
    }

    #[test]
    fn lashes_or_a_lone_skull_piece_are_no_head() {
        let base = sort(&[object(1, "Lelutka Lashes", 2), object(2, "Pearl Clip", 2)]);
        assert_eq!(base.head, None);
        assert!(base.mesh, "a mesh avatar whose head is not told");
        assert_eq!(base.rest, vec![id(1), id(2)]);
        let base = sort(&[object(1, "Lelutka Lashes", 2), object(2, "GENUS Project - Head W001", 2)]);
        assert_eq!(base.head, Some(id(2)));
    }

    #[test]
    fn a_system_avatar_has_no_mesh_head_nor_body() {
        let base = sort(&[part(1, "Shape", wt::SHAPE), part(2, "Skin", wt::SKIN), part(3, "Eyes", wt::EYES)]);
        assert_eq!((base.head, base.body), (None, None));
        assert!(!base.mesh, "no attachment: a system avatar");
        assert_eq!(base.hair, None);
        assert_eq!(base.parts().len(), 3);
        assert!(base.rest.is_empty());
    }

    #[test]
    fn a_second_part_of_a_type_an_unknown_item_and_a_tie_go_in_order() {
        let items = [
            part(1, "Shape A", wt::SHAPE),
            part(2, "Shape B", wt::SHAPE),
            object(3, "Mesh Body v6", 10),
            object(4, "Mesh Body v7", 10),
        ];
        let mut ids: Vec<Uuid> = items.iter().map(|i| i.id).collect();
        ids.insert(1, id(99));
        let info = |u: Uuid| items.iter().find(|i| i.id == u).cloned();
        let base = base(&Data::default(), &ids, info, |_| None);
        assert_eq!(base.shape, Some(id(1)));
        assert_eq!(base.body, Some(id(3)), "the first of two equal bodies");
        assert_eq!(base.rest, vec![id(99), id(2), id(4)]);
    }

    #[test]
    fn the_maker_of_a_head_comes_from_its_name_or_its_folder() {
        assert_eq!(head_maker(&object(1, "LeLutka EVO X Head", 2)), Some("Lelutka"));
        assert_eq!(head_maker(&object(2, "CATWA HEAD Jessica", 2)), Some("Catwa"));
        let mut head = object(3, "Head v3", 2);
        head.folders = vec!["GENUS Project".into(), "Heads".into()];
        assert_eq!(head_maker(&head), Some("Genus"));
        assert_eq!(head_maker(&object(4, "Long Hair", 2)), None);
        assert_eq!(head_maker(&object(5, "Vela Head / lel evox", 2)), Some("Lelutka"));
        assert_eq!(head_maker(&object(6, "Vela Head (HDPRO)", 2)), Some("Catwa"));
        assert_eq!(head_maker(&object(7, "Level Up Hat", 2)), None);
        assert_eq!(head_maker(&object(8, "Evolution Tee", 2)), None);
    }

    #[test]
    fn the_worn_head_is_told_by_what_is_made_for_it() {
        let none: [&str; 0] = [];
        let head = |name: &str, folders: &[&str]| ItemInfo {
            folders: folders.iter().map(|f| (*f).into()).collect(),
            ..object(1, name, 2)
        };
        let skin = |name| ItemInfo {
            asset_type: AT_BODYPART,
            ..layer(2, name, wt::SKIN)
        };
        let jewels = [
            object(5, "Pearl Earrings { EvoX human F }", 13),
            layer(6, "Lipstick [EvoX]", wt::TATTOO),
            object(7, "Silk Head Wrap (EvoX)", 2),
            layer(8, "Hair head alpha(Lel EvoX UV)", wt::ALPHA),
            layer(9, "Freckles [EvoX] [Genus] [Catwa]", wt::TATTOO),
        ];
        let with = |own: &[ItemInfo]| worn_heads(&[own, &jewels[..]].concat());
        // the head itself says it, or its folder, whatever else is worn
        assert_eq!(with(&[head("GENUS Head Baby", &[])]), ["Genus"]);
        assert_eq!(with(&[head("Vela Head", &["2.0", "GENUS Project"])]), ["Genus"]);
        assert_eq!(with(&[head("AK Kira Head", &[])]), ["Akeruka"]);
        assert_eq!(with(&[head("Genus Head (EvoX UV)", &[])]), ["Genus", "Lelutka"]);
        // a renamed one by its skin, but the body's says nothing
        assert_eq!(with(&[head("my head", &["Objects"]), skin("GENUS - Skin - Mira")]), ["Genus"]);
        let bodies = [head("my head", &["Objects"]), skin("Mira Body Skin (Genus)")];
        assert_eq!(with(&bodies), ["Lelutka"], "the most votes");
        // a skin for another maker's heads: its alphas suit as well
        assert_eq!(
            worn_heads(&[head("Genus Head", &[]), skin("Mira Skin [EvoX]")]),
            ["Genus", "Lelutka"]
        );
        // else by the most that is made for one, twice at least
        let toon = [
            object(10, "GENUS Toon - Eye Mesh", 17),
            object(11, "GENUS Toon - Lashes", 11),
            object(12, "GENUS Toon - HUD", 32),
        ];
        assert_eq!(worn_heads(&[&toon[..], &jewels[..1]].concat()), ["Genus"]);
        assert_eq!(worn_heads(&[&toon[..2], &jewels[..2]].concat()), none, "two makers tie");
        assert_eq!(worn_heads(&jewels[..1]), none, "one jewel says too little");
        let others = [
            object(3, "Evo Jacket", 1),
            object(4, "Evo Skirt", 10),
            object(5, "AK-47", 6),
            object(6, "AK Belt", 6),
        ];
        assert_eq!(worn_heads(&others), none);
    }
}
