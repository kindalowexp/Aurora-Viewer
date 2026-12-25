//! Which pieces of the Underwear and the Stockings places are of one kind
//! (Outfit Studio, Aurora's own): both places hold several things at once,
//! so a new piece takes off only the old one it stands in for. A bra takes
//! the bra off, panties the panties, pasties the pasties, a garter belt the
//! garter belt, and a set of bra and panties both; stockings, tights and
//! socks take one another off, arm and leg warmers only their own.
//!
//! The kind is read from the whole words of an item's name (`kinds`). A
//! name that says none, or that leaves a doubt, takes nothing off and is
//! never taken off: the piece goes on beside the others, as jewellery does,
//! and the user takes off what is too much. The planner asks `stands_in`
//! (`board::Worn::drop_item`), which also knows the layers of a kit
//! (`kit`), and the hints of a drag read its plan.

use super::board::Place;
use super::{ItemInfo, kit};

/// The kinds a name says, one bit each.
pub type Kinds = u8;
pub const BRA: Kinds = 1;
pub const PANTIES: Kinds = 1 << 1;
pub const PASTIES: Kinds = 1 << 2;
pub const GARTER: Kinds = 1 << 3;
/// Stockings, tights, socks, knee highs, fishnets.
pub const LEGWEAR: Kinds = 1 << 4;
pub const ARM_WARMERS: Kinds = 1 << 5;
pub const LEG_WARMERS: Kinds = 1 << 6;

/// The words of each kind, lower-cased. Words written apart ("G-String",
/// "Knee Highs") are found joined, two neighbours at a time.
const WORDS: &[(Kinds, &[&str])] = &[
    (
        BRA,
        &["bra", "bras", "bralette", "bralettes", "bralet", "brassiere", "bustier", "bustiers"],
    ),
    (
        PANTIES,
        &[
            "panties",
            "panty",
            "pantie",
            "thong",
            "thongs",
            "gstring",
            "gstrings",
            "tanga",
            "briefs",
            "brief",
            "boxers",
            "boxer",
            "boyshorts",
            "knickers",
            "undies",
            "underpants",
            "jockstrap",
        ],
    ),
    (PASTIES, &["pasties", "pastie", "pasty", "nipplecover", "nipplecovers"]),
    (GARTER, &["garter", "garters", "garterbelt", "suspender", "suspenders"]),
    (
        LEGWEAR,
        &[
            "stocking",
            "stockings",
            "tights",
            "sock",
            "socks",
            "kneesocks",
            "kneehigh",
            "kneehighs",
            "thighhigh",
            "thighhighs",
            "overknees",
            "holdups",
            "fishnet",
            "fishnets",
            "pantyhose",
            "hose",
            "ph",
            "strumpfhose",
            "strümpfe",
            "socken",
            "hosiery",
            "nylons",
        ],
    ),
    (ARM_WARMERS, &["armwarmer", "armwarmers"]),
    (LEG_WARMERS, &["legwarmer", "legwarmers"]),
];

/// Two neighbours that make one word of another kind than the first alone:
/// "Panty Hose" is no panties.
const JOINED_FIRST: &[&str] = &["pantyhose"];

/// The words that make a set of bra and panties with the word "set", for a
/// name that says neither piece: "Lingerie Set".
const SET_OF: &[&str] = &["lingerie", "underwear"];

/// What a name says besides its piece starts with one of these: "Bra (no
/// panties)", "Thong [with garter]".
const ASIDE: &[&str] = &["with", "w", "without", "no", "not", "for", "incl", "includes", "plus"];

/// Whether `place` sorts what it holds by kind: a new piece takes off only
/// what it stands in for (`replaces`).
pub fn by_kind(place: Place) -> bool {
    matches!(place, Place::Underwear | Place::Stockings)
}

/// The kinds of `place` a name says, 0 when it says none: garter stockings
/// on the Stockings place are stockings, a garter belt on the Underwear one
/// a garter belt.
pub fn kinds(place: Place, name: &str) -> Kinds {
    let of_place = match place {
        Place::Underwear => BRA | PANTIES | PASTIES | GARTER,
        Place::Stockings => LEGWEAR | ARM_WARMERS | LEG_WARMERS,
        _ => return 0,
    };
    said(name) & of_place
}

/// Whether the piece named `coming`, put on `place`, stands in for the worn
/// one named `old`: they share a kind, and are not the left and the right
/// one of a pair. In doubt it does not, and both stay.
pub fn replaces(place: Place, coming: &str, old: &str) -> bool {
    kinds(place, coming) & kinds(place, old) != 0 && !pair(coming, old)
}

/// `replaces` for two items: a layer of a kit of tights counts as what it is
/// there, though its name may say no kind ("2 Kova - One Leg Black").
pub fn stands_in(place: Place, coming: &ItemInfo, old: &ItemInfo) -> bool {
    let of_kit = (place == Place::Stockings).then(|| kit::stands_in(coming, old)).flatten();
    of_kit.unwrap_or_else(|| replaces(place, &coming.name, &old.name))
}

/// Whether `item`, put on `place`, may take a worn piece off there.
pub fn swaps(place: Place, item: &ItemInfo) -> bool {
    kinds(place, &item.name) != 0 || (place == Place::Stockings && kit::of(item).is_some_and(|layer| layer.coloured))
}

/// The kinds a whole name says. The last part of it that says one counts:
/// "Lingerie Set - Bra" is the bra of the set, "Bra & Panty Set" both.
fn said(name: &str) -> Kinds {
    parts(name)
        .iter()
        .map(|part| words(part))
        .filter(|words| !words.first().is_some_and(|w| ASIDE.contains(&w.as_str())))
        .map(|words| of_words(&words))
        .rfind(|kinds| *kinds != 0)
        .unwrap_or(0)
}

/// A name's parts: what " - ", a bracket or a bar keeps apart.
fn parts(name: &str) -> Vec<String> {
    name.replace(" - ", "|")
        .replace(" – ", "|")
        .split(['|', '(', ')', '[', ']', '{', '}', '~', ':'])
        .map(str::to_string)
        .collect()
}

/// The words of a part, lower-cased, a word written "KneeSocks" as two.
fn words(part: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut before = ' ';
    for c in part.chars() {
        if c.is_alphanumeric() {
            let starts = !before.is_alphanumeric() || (before.is_lowercase() && c.is_uppercase());
            if starts {
                out.push(String::new());
            }
            if let Some(word) = out.last_mut() {
                word.extend(c.to_lowercase());
            }
        }
        before = c;
    }
    out
}

/// The kinds the words of one part say.
fn of_words(words: &[String]) -> Kinds {
    let mut kinds = 0;
    let mut i = 0;
    while i < words.len() {
        let joined = words.get(i + 1).map(|next| format!("{}{next}", words[i]));
        let both = joined.as_deref().map_or(0, kind);
        let alone = kind(&words[i]);
        if both != 0 && (alone == 0 || joined.as_deref().is_some_and(|w| JOINED_FIRST.contains(&w))) {
            kinds |= both;
            i += 2;
        } else {
            // "Bra Set": the bra and its panties
            let set = alone & (BRA | PANTIES) != 0 && words.get(i + 1).is_some_and(|w| w == "set");
            kinds |= if set { BRA | PANTIES } else { alone };
            i += 1;
        }
    }
    let says = |word: &str| words.iter().any(|w| w == word);
    if says("warmers") {
        // "Arm & Leg Warmers"
        if says("arm") {
            kinds |= ARM_WARMERS;
        }
        if says("leg") {
            kinds |= LEG_WARMERS;
        }
    }
    // fishnet arm warmers and gloves are no stockings
    let on_arms = ["glove", "gloves", "sleeve", "sleeves"].iter().any(|w| says(w));
    if on_arms || kinds & (ARM_WARMERS | LEG_WARMERS) != 0 {
        kinds &= !LEGWEAR;
    }
    if kinds & (BRA | PANTIES) == 0 && says("set") && SET_OF.iter().any(|w| says(w)) {
        kinds |= BRA | PANTIES;
    }
    kinds
}

/// The kind one word says.
fn kind(word: &str) -> Kinds {
    WORDS.iter().find(|(_, words)| words.contains(&word)).map_or(0, |(kinds, _)| *kinds)
}

/// Whether two names are the left and the right one of a pair ("Sock L" and
/// "Sock R"), worn together.
fn pair(one: &str, other: &str) -> bool {
    let side = |name: &str| {
        let words = words(name);
        let left = words.iter().any(|w| matches!(w.as_str(), "l" | "left"));
        let right = words.iter().any(|w| matches!(w.as_str(), "r" | "right"));
        (left != right).then_some(left)
    };
    matches!((side(one), side(other)), (Some(a), Some(b)) if a != b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_of_a_kit_counts_as_tights_on_the_stockings_only() {
        let item = |name: &str, folder: &str| ItemInfo {
            id: uuid::Uuid::nil(),
            name: name.into(),
            asset_type: super::super::AT_CLOTHING,
            flags_type: super::super::wt::TATTOO,
            copy: true,
            folders: vec![folder.into()],
        };
        let leg = item("2 Kova - One Leg Black", "Kova - Layered Pantyhose");
        let stars = item("3 Kova - Swirl Overlay Legs Tintable", "Kova - Layered Pantyhose");
        let tights = item("Mira Tights", "Mira Tights");
        assert!(stands_in(Place::Stockings, &leg, &tights) && stands_in(Place::Stockings, &tights, &stars));
        assert!(!stands_in(Place::Stockings, &stars, &leg), "the stars go on over the hose");
        assert!(!stands_in(Place::Underwear, &leg, &tights));
        assert!(swaps(Place::Stockings, &leg) && !swaps(Place::Stockings, &stars) && !swaps(Place::Underwear, &leg));
    }

    #[test]
    fn a_name_says_its_kind_by_whole_words() {
        for (name, want) in [
            ("Mira - Lace Bra - Black", BRA),
            ("Mira Bralette [Maitreya]", BRA),
            ("Kana Bustier", BRA),
            ("Sports Bra", BRA),
            ("Kana Panties", PANTIES),
            ("Kana Panty V2", PANTIES),
            ("Satin Thong", PANTIES),
            ("Runa G-String", PANTIES),
            ("Runa GString", PANTIES),
            ("Tavi Boxers", PANTIES),
            ("Heart Pasties", PASTIES),
            ("Nipple Covers", PASTIES),
            ("Velvet Garter Belt", GARTER),
            ("Garterbelt_Red", GARTER),
            ("Bra and Panties", BRA | PANTIES),
            ("Bra & Panty Set", BRA | PANTIES),
            ("Mira Lingerie Set", BRA | PANTIES),
            ("Mira Bra Set", BRA | PANTIES),
            // the last part that says a piece counts
            ("Mira Lingerie Set - Bra", BRA),
            ("Mira Bra & Panty Set - Panties", PANTIES),
            ("Mira Lingerie Set (Garter)", GARTER),
            // what comes with it does not
            ("Mira Bra (no panties)", BRA),
            ("Mira Thong [with garter]", PANTIES),
            // no kind, or no whole word of one
            ("Mira Lingerie", 0),
            ("Zebra Bodysuit", 0),
            ("Library Corset", 0),
            ("", 0),
        ] {
            assert_eq!(kinds(Place::Underwear, name), want, "{name}");
        }
        for (name, want) in [
            ("Lace Stockings", LEGWEAR),
            ("Opaque Tights", LEGWEAR),
            ("KneeSocks", LEGWEAR),
            ("Wool Knee Highs", LEGWEAR),
            ("Thigh-High", LEGWEAR),
            ("Ripped Fishnets", LEGWEAR),
            ("Sheer Panty Hose", LEGWEAR),
            ("Garter Stockings", LEGWEAR),
            ("Knit Leg Warmers", LEG_WARMERS),
            ("Knit Legwarmers", LEG_WARMERS),
            ("Fishnet Arm Warmers", ARM_WARMERS),
            ("Knit Arm & Leg Warmers", ARM_WARMERS | LEG_WARMERS),
            ("Fishnet Gloves", 0),
            ("Tight Jeans", 0),
        ] {
            assert_eq!(kinds(Place::Stockings, name), want, "{name}");
        }
        assert_eq!(kinds(Place::Underwear, "Sheer Panty Hose"), 0, "no panties");
        assert_eq!(kinds(Place::Top, "Lace Bra"), 0, "only the two places sort by kind");
    }

    #[test]
    fn a_piece_stands_in_for_its_own_kind_only() {
        let under = |coming, old| replaces(Place::Underwear, coming, old);
        assert!(under("Kana Bralette", "Mira Lace Bra"));
        assert!(under("Kana Thong", "Mira Panties"));
        assert!(!under("Kana Bra", "Mira Panties"));
        assert!(!under("Kana Garter Belt", "Mira Panties"));
        assert!(under("Kana Lingerie Set", "Mira Bra"));
        assert!(under("Kana Lingerie Set", "Mira Panties"));
        assert!(!under("Kana Lingerie Set", "Mira Pasties"));
        assert!(under("Kana Bra", "Mira Bra & Panty Set"), "the set's bra would show under it");
        assert!(!under("Kana Lingerie Set - Bra", "Kana Lingerie Set - Panties"));
        assert!(!under("Kana Harness", "Mira Harness"), "no kind known: both stay");
        let legs = |coming, old| replaces(Place::Stockings, coming, old);
        assert!(legs("Kana Socks", "Mira Tights"));
        assert!(legs("Kana Leg Warmers", "Mira Legwarmers"));
        assert!(!legs("Kana Leg Warmers", "Mira Stockings"));
        assert!(!legs("Kana Socks", "Mira Arm Warmers"));
        assert!(!legs("Kana Sock R", "Kana Sock L"), "a pair is worn together");
        assert!(!legs("Kana Sock (right)", "Mira Sock Left"));
        assert!(legs("Kana Socks", "Mira Sock L"));
    }

    #[test]
    fn only_the_two_places_sort_by_kind() {
        for place in Place::ALL {
            assert_eq!(by_kind(place), matches!(place, Place::Underwear | Place::Stockings), "{place:?}");
        }
    }

    #[test]
    fn every_word_of_a_place_that_names_one_piece_has_its_kind() {
        for name in [
            "Vela [high waist ph] Torn",
            "Vela Hose",
            "Vela Strumpfhose",
            "Vela Strümpfe",
            "Vela Socken",
        ] {
            assert_eq!(kinds(Place::Stockings, name), LEGWEAR, "{name}");
        }
        assert_eq!(kinds(Place::Underwear, "Vela Underpants"), PANTIES);
        assert_eq!(kinds(Place::Underwear, "Vela Underwear"), 0, "in doubt");
        assert!(replaces(Place::Stockings, "Kana [high waist ph]", "Mira Tights"));
    }
}
