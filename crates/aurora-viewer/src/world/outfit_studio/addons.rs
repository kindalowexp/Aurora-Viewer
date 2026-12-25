//! The parts sold beside a piece, by the words of their names (Aurora's own:
//! none of the reference viewers has it): the sleeves of a dress, the legs
//! of a harness, pasties, the base a pair of shoes stands on, a hair's buns.
//! They are worn with the piece or not at all, so `variants` makes them
//! switches on its card instead of cards of their own.
//!
//! Only the word a name ends in says that a thing is a part, as the maker
//! wrote it: "Harness Legs" are the legs of a harness, "Clockwork Arm" is a
//! thing of its own. What is also worn alone (a belt, a choker, a garter)
//! is no part here.

use super::pieces::{self, From, Said, Term, Word};

/// What a part is, by what it can go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// It goes with a piece that covers one of these parts of the body
    /// (`pieces::covers`).
    On(u8),
    /// The same, called by nothing the piece is called by ("Pasties"), and a
    /// layer or an object.
    Plain(u8),
    /// It goes with the only piece there is.
    Any,
    /// The base under a pair of shoes: it goes with them.
    Shoes,
}

/// Words behind "addon" that only say which one it is.
const BEHIND: &[&str] = &["default", "set", "pack"];

/// The part a name says it is, by its last word that is more than a value, a
/// colour or packaging.
pub fn part(said: &Said) -> Option<Part> {
    if shoe_base(said) {
        return Some(Part::Shoes);
    }
    let upper = pieces::covers(["top"].into_iter());
    if said.terms.iter().any(|t| t.from == From::Name && t.key() == "pastie") {
        return Some(Part::Plain(upper));
    }
    let own = |t: &&Term| {
        let plain = t.joins() || t.word.noise() || t.word.colour() || t.word.tone() || t.word.number();
        t.from == From::Name && !plain && !matches!(t.key(), "fullpack" | "optional")
    };
    if addon(said) {
        return Some(Part::Any);
    }
    // a word of a value is no name's: "Hips" beside a size measures it
    let last = said.terms.iter().rfind(own)?;
    match last.text.to_lowercase().as_str() {
        "arms" | "sleeve" | "sleeves" => Some(Part::On(upper)),
        "embroidery" => Some(Part::Plain(upper)),
        "legs" | "hips" => Some(Part::On(pieces::covers(["skirt"].into_iter()))),
        "lighting" => Some(Part::Any),
        _ => None,
    }
}

/// "Addon" or "Add-On" behind the product's name, with no more than which
/// one it is behind it; first in a name it is a store's.
fn addon(said: &Said) -> bool {
    let terms = &said.terms;
    let at = terms.iter().enumerate().skip(1).find_map(|(at, t)| {
        let two = t.key() == "on" && t.gap == '-' && at > 1 && terms[at - 1].key() == "add";
        (t.key() == "addon" || two).then_some(at)
    });
    at.is_some_and(|at| {
        let mut behind = terms.iter().skip(at + 1);
        behind.all(|t| matches!(t.from, From::Value(_)) || t.word.noise() || t.word.number() || BEHIND.contains(&t.key()))
    })
}

/// Whether a name is that of the base under a pair of shoes ("Shoebase",
/// "Heels Base", "Feet Base"), not of a base for anything else nor of its
/// colour.
pub fn shoe_base(said: &Said) -> bool {
    let terms = &said.terms;
    let glued = |t: &Term| matches!(t.key(), "shoebase" | "shoesbase" | "footbase" | "feetbase" | "heelbase");
    let under = |t: &Term| t.word.footwear() || matches!(t.key(), "foot" | "feet");
    terms.iter().any(glued)
        || terms.iter().enumerate().skip(1).any(|(at, t)| {
            let behind = terms.get(at + 1).map(Term::key);
            t.key() == "base" && under(&terms[at - 1]) && !matches!(behind, Some("color" | "colour"))
        })
}

/// The word a plain part is called by, as the maker wrote it.
pub fn word(said: &Said) -> Option<&str> {
    let own = said.terms.iter().rev().find(|t| matches!(t.key(), "pastie" | "embroidery"));
    own.map(|t| t.text.as_str())
}

/// The words of a part's name that have to be its piece's too.
pub fn shared(said: &Said) -> impl Iterator<Item = &str> {
    said.telling()
        .filter(|w| !matches!(*w, "addon" | "lighting" | "default" | "optional"))
}

/// Whether a small piece that is not rigged is a bigger one's once more, to
/// be placed by hand: "Kira Wide Bow (unrigged)" beside "Kira Wide Bow Top".
/// `words`: whether the bigger one says a word; `titled`: whether their
/// folder does.
pub fn loose_trim(said: &Said, words: impl Fn(&str) -> bool, titled: impl Fn(&str) -> bool) -> bool {
    let trim = said
        .terms
        .iter()
        .rfind(|t| matches!(t.from, From::Name | From::Extra) && t.word.piece.is_some());
    // a "bonus" is one of the pack
    let mut own = said.telling().filter(|w| *w != pieces::key("bonus"));
    trim.is_some_and(|t| t.word.trim() && words(t.key())) && said.telling().any(&words) && own.all(|w| words(w) || titled(w))
}

/// Words a name of a hair's part ends in: the part's word as the card lists
/// it, whether it is also worn without the hair.
const HAIR_PARTS: &[(&str, &str, bool)] = &[
    ("bun", "bun", false),
    ("snowflake", "snowflake", false),
    ("bindi", "bindi", true),
    ("headphone", "headphone", true),
];

/// The part of a hair a name ends in ("Juna Large Buns", "Juna Head Part"):
/// the place of its word and the word. `hair`: whether the hair's own name
/// says a word, which then tells nothing behind the part's.
pub fn hair_part(said: &Said, hair: impl Fn(&str) -> bool) -> Option<(usize, &'static str)> {
    let plain = |t: &Term| t.joins() || t.word.noise() || t.word.colour() || t.word.tone();
    let named = |t: &Term| t.from == From::Name && !plain(t) && (t.key() == "part" || !hair(t.key()));
    let at = said.terms.iter().rposition(named)?;
    let last = said.terms.get(at)?;
    if let Some((_, word, _)) = HAIR_PARTS.iter().find(|(key, ..)| *key == last.key()) {
        return (!said.terms.iter().any(|t| t.word.hair())).then_some((at, word));
    }
    let before = said.terms.get(at.checked_sub(1)?)?;
    (last.key() == "part" && matches!(before.key(), "head" | "front" | "back" | "hair")).then_some((at, "part"))
}

/// Whether what `hair_part` found is worn without the hair too; `None` for
/// another word.
pub fn hair_part_alone(key: &str) -> Option<bool> {
    if key == "part" {
        return Some(false);
    }
    HAIR_PARTS.iter().find(|(_, word, _)| *word == key).map(|(.., alone)| *alone)
}

/// How well a card's piece takes a part that goes on `area` of the body (0:
/// anywhere): the clothes there first, then what may cover anything, never
/// what is worn elsewhere. A bra or a panty takes one only when nothing else
/// does.
pub fn fit(own: &[&'static str], area: u8) -> Option<u8> {
    if area == 0 {
        return Some(0);
    }
    let covered = pieces::covers(own.iter().copied());
    if covered == u8::MAX {
        let small = own
            .iter()
            .any(|p| Word::read(p).accessory() || Word::read(p).makeup() || Word::read(p).footwear());
        return (!small).then_some(0);
    }
    let under = !own.is_empty() && own.iter().all(|p| pieces::alike(p, "bra") || pieces::alike(p, "panty"));
    (covered & area != 0).then_some(if under { 1 } else { 2 })
}

#[cfg(test)]
mod tests {
    use super::super::product;
    use super::*;

    fn said(name: &str) -> Said {
        Said::of(name, &product::read(name))
    }

    #[test]
    fn a_part_by_the_word_its_name_ends_in() {
        for name in [
            "Fenna Sleeves",
            "Fenna Sleeves - Fullpack (Legacy)",
            "Oban Harness Arms",
            "Brisa [Legacy Sleeves]",
        ] {
            assert!(matches!(part(&said(name)), Some(Part::On(_))), "{name}");
        }
        for name in ["Pasties - Black", "rosy pasties", "Fenna Embroidery"] {
            assert!(matches!(part(&said(name)), Some(Part::Plain(_))), "{name}");
        }
        for name in ["Zorb Lighting (ADD ME!)", "Zorb Comet Addon - Basic Set", "Zorb Comet Add-On"] {
            assert_eq!(part(&said(name)), Some(Part::Any), "{name}");
        }
        for name in [
            "Brisa Clockwork Arm [Red]",
            "Kira Sleeves Top",
            "Kira Belt",
            "Moss Garter",
            "addon+ Moss Eyes",
            "Kira Addon Boots",
        ] {
            assert_eq!(part(&said(name)), None, "{name}");
        }
    }

    #[test]
    fn the_base_of_a_pair_of_shoes() {
        for name in ["Shoebase", "Kira Heels Base", "High Shoes Base", "Feet Base"] {
            assert!(shoe_base(&said(name)), "{name}");
        }
        for name in ["Rosie Base Oil", "Kira Head Base", "Shoes Base Color", "nc_base", "Kira Shoes"] {
            assert!(!shoe_base(&said(name)), "{name}");
        }
    }

    #[test]
    fn a_part_of_a_hair() {
        let of = |name: &str| hair_part(&said(name), |w| w == "juna").map(|(_, word)| word);
        assert_eq!(of("Juna Large Buns"), Some("bun"));
        assert_eq!(of("Juna Head part Unrigged&Resized"), Some("part"));
        assert_eq!(of("Juna Headphones"), Some("headphone"));
        for name in ["Juna Bun Strap", "Juna Snowflake Hair", "Juna Hair", "Juna Part"] {
            assert_eq!(of(name), None, "{name}");
        }
        assert_eq!(hair_part_alone("bindi"), Some(true));
        assert_eq!(hair_part_alone("bun"), Some(false));
        assert_eq!(hair_part_alone("hat"), None);
    }
}
