//! What a piece's own name says it is, read with more care than the word
//! lists of the tagging rules can: "corset" is a top, the last word of
//! "Outfit Gloves" counts, a bow named behind "with" is a trim, "CatEars"
//! is two words, the "cup" of a bust size is nothing to hold. It answers
//! where no rule of the tagging does (`settle`), with the id of a built-in
//! category, and so never against them: the kinds are the same, underwear
//! and stockings are clothes of their own and take nothing off.
//!
//! The words here are kept apart from `pieces::PIECES`: a word there tells
//! the pieces of one product apart and splits its card.

use super::furniture_words;
use super::pieces::{self, key};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

/// Pieces worn over the whole body when the name says no part of it: an
/// "outfit" is one thing, "outfit gloves" are gloves, a "bikini bottom" a
/// bottom.
const WHOLE_BODY: &[&str] = &["outfit", "suit", "costume", "uniform", "bikini"];
/// Words of a thing no garment's word places: the "bottom" of lashes is an
/// eyelid's.
const NO_GARMENT: &[&str] = &["lash", "eyelash", "eyeliner", "brow", "eyebrow", "eye", "lip", "nail"];

/// The words of the kinds worn beside or under the clothes, in the
/// singular.
const BESIDE: &[(&str, &str)] = &[
    (
        "underwear",
        "bra bralette panty thong gstring brief boxers undies underwear knicker jockstrap pastie lingerie garterbelt intimate",
    ),
    ("stockings", "stocking tights pantyhose hose fishnet sock legwarmer nylons"),
    (
        "hats",
        "hat cap beret beanie helmet hardhat crown tiara diadem headband headdress headpiece headwear tophat partyhat bonnet sombrero \
         earmuff headphone headset",
    ),
    ("gloves", "glove mitten gauntlet armwarmer sleeve"),
    (
        "weapons",
        "sword knife dagger axe gun rifle pistol revolver shotgun katana scythe spear crossbow quiver grenade machete glock bazooka \
         lightsaber saber",
    ),
    (
        "held",
        "cup mug beer cocktail cigarette cigar cig joint doobie phone umbrella parasol fan lollipop spellbook spellwand grimoire glowstick \
         glowstix boombox plush plushie bouquet guitar microphone wand broom staff balloon banana leash sausage ramen",
    ),
    ("ears", "ear horn antler antenna tail wing"),
    (
        "other",
        "sunglasses eyeglasses spectacle visor balaclava lanyard pouch wallet bandage kneepad elbowpad",
    ),
];

/// Two words that are one thing, the second in the singular.
const PAIRS: &[(&str, &str, &str)] = &[
    ("arm hand wrist", "warmer", "gloves"),
    ("leg ankle", "warmer", "stockings"),
    ("garter", "belt", "underwear"),
    ("g", "string", "underwear"),
    // German: trousers, where "hose" alone is English for stockings
    ("kurze lange enge weite", "hose", "bottoms"),
    ("baseball", "bat", "weapons"),
    ("rocket grenade", "launcher", "weapons"),
    ("ear", "muff", "hats"),
    ("glow", "stick", "held"),
];

/// What a thing to hold or to put on the head is shown on or drawn on, or
/// moved by: the name is this one's, not the thing's.
const SHOWN: &str = "\
    stand display cabinet shelf bookshelf pile stack rack arrangement plaque poster target blueprint measuring wall table ceiling ride ship \
    dance opening deformer devkit";
/// Words that make a layer for a system body out of a garment.
const APPLIERS: &[&str] = &["applier", "appliers", "installer"];

/// Words that name a garment only behind another word and at the end of a
/// part of the name ("Kana Short - Red", "Pella Crop"), when nothing else in
/// it says what the piece is: elsewhere a short is a length, a crop a way to
/// cut a top, a slip-on a shoe.
const CUTS: &[(&str, &str)] = &[("short", "bottoms"), ("crop", "tops"), ("slip", "dresses")];
/// What stands before such a word that is none: "Extra Short", a "Riding
/// Crop".
const NO_CUT: &str = "extra very super too medium mid riding horse spanking";
/// What has a length and is no garment, in the singular.
const GROWN: &str =
    "beard stubble goatee mustache moustache pube pubic bang fringe bob pixie fur claw fang strap cape cane whip rope penis cock pose";

fn has(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|w| w == word)
}

/// The kind one word (`pieces::key`) names; none for the words of
/// `WHOLE_BODY`, which only count alone. `beside` puts the words of
/// `BESIDE` in.
fn table(beside: bool) -> HashMap<&'static str, &'static str> {
    use pieces::{ARMS, LEGS, TORSO};
    const TOP: u8 = TORSO | ARMS;
    const ALL: u8 = TORSO | ARMS | LEGS;
    let covering = pieces::COVERS.iter().map(|(covered, words)| {
        let kind = match *covered {
            TOP => "tops",
            LEGS => "bottoms",
            ALL => "dresses",
            // a mask, a hood: beside everything
            _ => "other",
        };
        (kind, *words)
    });
    // the lists that say it best come last
    let lists = covering
        .chain([
            ("tops", "coat parka rashguard"),
            ("dresses", "bunnysuit"),
            ("other", pieces::EITHER),
            ("other", pieces::ACCESSORIES),
            ("shoes", pieces::FOOTWEAR),
            ("shoes", "bootie sandale sandalen sandalette sandaletten stiefelette stiefeletten"),
            ("hair", pieces::HAIRS),
        ])
        .chain(BESIDE.iter().copied().filter(|_| beside));
    let mut out = HashMap::new();
    for (kind, words) in lists {
        out.extend(words.split_whitespace().map(|word| (key(word), kind)));
    }
    out.retain(|word, _| !WHOLE_BODY.contains(word));
    out
}

static KINDS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| table(true));
/// The kinds of the words without `BESIDE`: a crown on a stand is still an
/// accessory, a sword on one is nothing to wear.
static PLAIN: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| table(false));

/// Whether `words` (lower case) say that a garment is an applier's.
pub fn applier(words: &[String]) -> bool {
    words.iter().any(|w| APPLIERS.contains(&w.as_str()))
}

/// Whether `words` name what something is shown on (`SHOWN`).
pub fn shown_on(words: &[String]) -> bool {
    words.iter().any(|w| has(SHOWN, key(w)))
}

/// Whether the word at `at` of `words` (lower case) means another thing than
/// the one it names alone: an ear cuff and an ear's blush are no ears, a "C
/// Cup" is a bust, "Knife Pumps" are shoes, a "Garden Hose" is none.
pub fn another_thing(words: &[String], at: usize) -> bool {
    let near = |at: Option<usize>| at.and_then(|at| words.get(at)).map_or("", |w| key(w));
    let (before, after) = (near(at.checked_sub(1)), near(Some(at + 1)));
    let bust = |w: &str| matches!(w, "a" | "b" | "c" | "d" | "e" | "f" | "g" | "h" | "aa" | "dd" | "ddd");
    let makeup = |w: &str| matches!(w, "blush" | "makeup" | "tattoo");
    match key(&words[at]) {
        "ear" => {
            matches!(after, "muff" | "ring" | "cuff" | "piercing" | "stud" | "gauge")
                || makeup(before)
                || makeup(after)
                || (matches!(before, "human" | "elf" | "for") && words.iter().any(|w| matches!(key(w), "earring" | "piercing")))
        }
        "cup" => bust(before) || bust(after),
        "knife" | "sword" | "axe" => matches!(
            after,
            "pump" | "pumps" | "heel" | "pleat" | "plush" | "plushie" | "earring" | "necklace"
        ),
        // a store
        "mug" => at == 0,
        "hose" => matches!(before, "garden" | "fire"),
        "wing" => matches!(before, "hot" | "chicken"),
        "skate" => after == "board",
        _ => false,
    }
}

/// The words of a name in lower case, without the digits at their ends, each
/// with whether an "&" or a "+" alone stands before it, and whether a new
/// part of the name begins with it, behind more than a space or one sign
/// ("O-Ring"). A word on no list that its capitals part in two ("CatEars",
/// "SkirtPack1") is those two, or the one they are together ("FishNet").
fn read(name: &str) -> (Vec<String>, Vec<bool>, Vec<bool>) {
    let (mut words, mut joined, mut apart) = (Vec::new(), Vec::new(), Vec::new());
    let mut gap = 0;
    let mut rest = name;
    let mut at = 0;
    while let Some(start) = rest.find(char::is_alphanumeric) {
        let from = at + start;
        let len = name[from..].find(|c: char| !c.is_alphanumeric()).unwrap_or(name.len() - from);
        let word = &name[from..from + len];
        let between = &name[gap..from];
        let sign = matches!(between.trim(), "&" | "+");
        apart.push(!between.trim().is_empty() && !matches!(between, "-" | "_" | "'" | "’"));
        (at, gap) = (from + len, from + len);
        rest = &name[at..];
        let bare = word.trim_matches(|c: char| c.is_ascii_digit());
        let bare = if bare.is_empty() { word } else { bare };
        let lower = bare.to_lowercase();
        joined.push(sign);
        match humps(bare).filter(|_| !KINDS.contains_key(key(&lower)) && !WHOLE_BODY.contains(&key(&lower))) {
            Some((a, b)) => {
                words.extend([a.to_lowercase(), b.to_lowercase()]);
                joined.push(false);
                apart.push(false);
            }
            None => words.push(lower),
        }
    }
    (words, joined, apart)
}

/// The garment a word of `CUTS` names, in a name that says none else.
fn by_its_cut(name: &str, words: &[String], apart: &[bool]) -> Option<&'static str> {
    let kind = (1..words.len()).find_map(|at| {
        let (_, kind) = CUTS.iter().find(|(cut, _)| *cut == words[at])?;
        let ends = apart.get(at + 1).is_none_or(|next| *next);
        (ends && !apart[at] && !has(NO_CUT, &words[at - 1])).then_some(*kind)
    })?;
    // a short curtain, a short beard
    let no_garment = words.iter().any(|w| has(GROWN, key(w))) || furniture_words::says(name).hard;
    (!no_garment).then_some(kind)
}

/// Whether at most a word of `CUTS` says what the piece is.
pub fn only_a_cut(name: &str) -> bool {
    let named = |w: &String| WHOLE_BODY.contains(&key(w)) || KINDS.contains_key(key(w));
    !read(name).0.iter().any(named)
}

/// The two words a word written like "CatEars" is made of: two letters or
/// more each, parted by its only capital behind a small letter.
fn humps(word: &str) -> Option<(&str, &str)> {
    if !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let bytes = word.as_bytes();
    let mut turns = (1..bytes.len()).filter(|i| bytes[i - 1].is_ascii_lowercase() && bytes[*i].is_ascii_uppercase());
    match (turns.next(), turns.next()) {
        (Some(turn), None) if turn > 1 && bytes.len() - turn > 1 => Some(word.split_at(turn)),
        _ => None,
    }
}

/// What a name's own words say a piece is, as the id of a built-in category:
/// "Mira Corset [Legacy]" is a top, "Bikini Bottom" a bottom, "Kana Outfit"
/// a dress. A name that speaks of two garments says none; underwear beside
/// one gives way to it ("Corset and Panties"); of a garment and a thing
/// beside the clothes the last word counts ("Corset Belt" is a belt), unless
/// it is only a trim ("Top (w/ bow)") or joined to it ("Corset & Gloves").
/// An outfit called after a thing ("Bunny Ears Costume") is an outfit.
/// A box or pack still to unpack says none: it goes on beside what is worn.
pub fn kind_named(name: &str) -> Option<&'static str> {
    let (words, joined, apart) = read(name);
    if words.iter().any(|w| NO_GARMENT.contains(&key(w))) {
        return None;
    }
    let shown = shown_on(&words);
    let mut found: BTreeSet<&'static str> = BTreeSet::new();
    let mut last = None;
    let mut whole = false;
    // a thing named in this part of the name, and an "outfit" right after it
    let (mut near, mut ends_whole) = (false, false);
    let mut last_at = 0;
    let (mut trim, mut beside) = (false, false);
    let mut before = "";
    let mut pair = None;
    for (at, said) in words.iter().enumerate() {
        let word = key(said);
        near &= !apart[at] && word != "for";
        let second = pair.take();
        pair = words.get(at + 1).and_then(|next| {
            let of = |(first, second, kind): &(&str, &str, &'static str)| (has(first, word) && key(next) == *second).then_some(*kind);
            PAIRS.iter().find_map(of)
        });
        // "Thigh Highs" are stockings, "Thigh High Boots" are not
        let highs = matches!(before, "thigh" | "knee") && (said == "highs" || (word == "high" && at + 1 == words.len()));
        let kind = if pair.is_some() || another_thing(&words, at) {
            None
        } else if highs {
            Some("stockings")
        } else {
            second.or_else(|| KINDS.get(word).copied()).filter(|_| match word {
                // "mary janes" are shoes, Jane is a name
                "jane" => before == "mary",
                // "hi tops" are sneakers
                "top" => !matches!(before, "hi" | "high"),
                // the "bikini swimsuit bottom" is a bikini's
                "swimsuit" | "swimwear" => !whole && !words[at + 1..].iter().any(|w| matches!(key(w), "bottom" | "top")),
                // an "intimate" thing is anything
                "intimate" => said == "intimates",
                _ => true,
            })
        };
        let kind = match kind {
            Some("weapons" | "held" | "hats" | "ears") if shown => PLAIN.get(word).copied(),
            kind => kind,
        };
        // what follows "with" is a trim of the piece named before it; "w/o"
        // is read as two words
        let begun = whole || !found.is_empty();
        trim |= begun && matches!(before, "w" | "with" | "wo" | "without");
        beside |= begun && (joined[at] || matches!(before, "and" | "plus"));
        let kind = kind.filter(|k| garment(k) || !(trim || beside)).filter(|_| !(trim && whole));
        if let Some(kind) = kind {
            found.insert(kind);
            last = Some(kind);
            (near, ends_whole) = (true, false);
            last_at = at;
        }
        if WHOLE_BODY.contains(&word) {
            whole = true;
            // a "Lingerie Outfit" is still lingerie
            // "Gloves Kana Outfit" are the gloves of one
            let of_it = matches!(last, Some("gloves" | "stockings" | "other")) && last_at + 1 != at;
            ends_whole = near && !of_it && !trim && !beside && last != Some("underwear");
        }
        before = word;
    }
    let cut = if whole || !found.is_empty() {
        None
    } else {
        by_its_cut(name, &words, &apart)
    };
    if !whole && found.is_empty() && cut.is_none() {
        return None;
    }
    let plain: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if pieces::to_unpack(name, &plain) {
        return None;
    }
    let mut garments = found.iter().copied().filter(|k| garment(k) && *k != "underwear");
    let kind = match (garments.next(), garments.next()) {
        (Some(_), Some(_)) => None,
        // the panties beside a corset go on with it
        (Some(one), None) => last.map(|last| if last == "underwear" { one } else { last }),
        _ if cut.is_some() => cut,
        _ if found.is_empty() || ends_whole => Some("dresses"),
        _ => last,
    };
    kind.filter(|k| !matches!(*k, "underwear" | "stockings") || !applier(&plain))
}

/// Whether the kind is a garment, rather than one worn beside the clothes.
fn garment(kind: &str) -> bool {
    matches!(kind, "tops" | "bottoms" | "dresses" | "shoes" | "hair" | "underwear")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_what_a_piece_is() {
        for (name, kind) in [
            ("Kana Outfit [Legacy F Perky] *PBR*", Some("dresses")),
            ("Kana Outfit Gloves [Legacy F]", Some("gloves")),
            ("Bikini Runa Bottom (Legacy)", Some("bottoms")),
            ("Bikini Runa (Legacy)", Some("dresses")),
            ("Mira Corset v2 [Legacy]", Some("tops")),
            ("Corset Belt", Some("other")),
            ("Tilly Sweatpants - WHITE (Reborn)", Some("bottoms")),
            ("Runa Romper", Some("dresses")),
            ("Ilse Tights [Legacy] 2.0", Some("stockings")),
            ("lio mary janes : reborn", Some("shoes")),
            ("Jane Outfit", Some("dresses")),
            ("Pella Hairstyle", Some("hair")),
            ("Corset and Panties", Some("tops")),
            ("Corset and Skirt", None),
            ("Ilse Ruffle Tops (w/ bow)", Some("tops")),
            ("Ilse Ruffle Tops (w/o bow)", Some("tops")),
            ("Mira Corset (w/ silk bow)", Some("tops")),
            ("Kana Outfit (w/ bow)", Some("dresses")),
            ("Kana Suit with Tie", Some("dresses")),
            ("With Love Corset", Some("tops")),
            ("Kana Outfit [FATPACK]", Some("dresses")),
            ("Kana Outfit wear to unpack", None),
            ("Pella Hairstyle [BASIC PACK]", None),
            ("Nima Lashes - Toon - Bottom", None),
            // `settle` says whether it is the HUD itself
            ("Bikini Runa HUD", Some("dresses")),
            ("Vela Hi Tops (Legacy)", None),
            ("Lingerie Vela", Some("underwear")),
            ("Legacy Petite Add-On", None),
            ("Glowstick", Some("held")),
        ] {
            assert_eq!(kind_named(name), kind, "{name}");
        }
    }

    #[test]
    fn what_is_worn_beside_the_clothes_has_kinds_of_its_own() {
        for (name, kind) in [
            ("Vela Arm Warmers", Some("gloves")),
            ("CatEars", Some("ears")),
            ("Vela Bunny EarMuffs", Some("hats")),
            ("Vela Cat Ear Headband", Some("hats")),
            ("Vela Bra Top", Some("tops")),
            ("Vela Thong Bodysuit", Some("dresses")),
            ("Vela Knife Pumps", Some("shoes")),
            ("Vela Shape A Cup", None),
            ("Vela Sword Display Stand", None),
            ("Vela Crown Display", Some("other")),
            ("Vela Dress with Gloves", Some("dresses")),
            ("Vela Corset & Gloves", Some("tops")),
            ("Vela Outfit + Stockings", Some("dresses")),
            ("Vela Knee High Boots", Some("shoes")),
            ("Vela Thigh Highs", Some("stockings")),
            ("Vela Earrings Human Ears", Some("other")),
            ("Vela Garter", Some("other")),
            ("Vela Garter Belt", Some("underwear")),
            ("Vela G-String", Some("underwear")),
            ("Vela Panties Applier", None),
            ("Vela Mask w/ HUD", Some("other")),
        ] {
            assert_eq!(kind_named(name), kind, "{name}");
        }
    }

    #[test]
    fn words_written_together_part_at_their_capital() {
        assert_eq!(kind_named("VelaJacket"), Some("tops"));
        assert_eq!(kind_named("VelaThongs3"), Some("underwear"));
        assert_eq!(kind_named("FishNet Vela"), Some("stockings"), "one word on the list");
        assert_eq!(kind_named("vela_collar1"), Some("other"));
        assert_eq!(kind_named("VELAjacket"), None, "no capital parts them");
        assert_eq!(kind_named("VelaNightJacket"), None, "more than two words");
        assert_eq!(kind_named("Velajackets"), None);
    }

    #[test]
    fn an_outfit_called_after_a_thing_is_an_outfit() {
        for name in [
            "Vela Gun Moll Costume",
            "Sword Maiden Outfit",
            "Knife Girl Outfit [Legacy]",
            "Axe Throwing Outfit",
            "Umbrella Girl Costume",
            "Beer Maid Costume",
            "Phone Girl Outfit",
            "Plush Bear Costume",
            "Bunny Tail Outfit",
            "Bunny Ears Costume",
            "Cat Tail Bikini",
            "Wing Commander Uniform",
            "Crown Princess Outfit",
            "Witch Hat Costume",
            "Bow Bikini",
            "O-Ring Bikini",
            "Fishnet Outfit",
        ] {
            assert_eq!(kind_named(name), Some("dresses"), "{name}");
        }
        for (name, kind) in [
            ("Bunny Costume Ears", "ears"),
            ("Vela Ears - Bunny Costume", "ears"),
            ("Vela Necklace [Moon Outfit]", "other"),
            ("Vela Belt for Kana Outfit", "other"),
            ("Vela Hat & Gloves Outfit", "hats"),
            ("Vela Lingerie Outfit", "underwear"),
            ("Vela Gloves Kana Outfit", "gloves"),
            ("Vela Stockings Bunny Suit", "stockings"),
            ("Vela Harness Kana Outfit", "other"),
            ("Vela Corset Outfit", "tops"),
        ] {
            assert_eq!(kind_named(name), Some(kind), "{name}");
        }
    }

    #[test]
    fn a_rare_word_names_a_garment_only_at_its_end() {
        for (name, kind) in [
            ("Vela - Kana Short - Blue", Some("bottoms")),
            ("Vela // Kana Short // Perky", Some("bottoms")),
            ("Vela Pella Crop - LEGACY", Some("tops")),
            ("vela / mira - silk slip / cream (maitreya)", Some("dresses")),
            // a length, a way to cut, another thing
            ("Vela Tail - Short", Some("ears")),
            ("Vela - Pubes - Short - No 1", None),
            ("Vela Beard Short", None),
            ("Vela Cut - Extra Short", None),
            ("Vela Nails - Coffin Short", None),
            ("Vela Short Bob Wig", Some("hair")),
            ("Vela Short Gloves", Some("gloves")),
            ("Vela Dress - Kana Short", Some("dresses")),
            ("Vela Crop Jeans", Some("bottoms")),
            ("Vela Riding Crop", None),
            ("Vela Spanking Crop", None),
            ("Vela Pixie Crop", None),
            ("Vela Bangs - Kana Short", None),
            ("Vela Claws Short", None),
            ("Vela Slip On - Red", None),
            ("Vela Slip-On", None),
            ("Vela Candle Short [Black]", None),
            ("Vela Boardwalk [Bend Short]", None),
            ("Short", None),
            ("Vela Kana Short wear to unpack", None),
        ] {
            assert_eq!(kind_named(name), kind, "{name}");
        }
    }

    #[test]
    fn words_of_other_languages_and_rare_ones_have_their_kind() {
        for (name, kind) in [
            ("Vela Bikini Swimsuit Bottom XS", Some("bottoms")),
            ("MyThongs - Vela Swimsuit", Some("dresses")),
            ("Vela Swimsuit", Some("dresses")),
            ("Vela Swimsuit Bottom", Some("bottoms")),
            ("Vela Swimsuit Top", Some("tops")),
            ("Vela's Intimates (M) - Black", Some("underwear")),
            ("Vela Intimate Lamp", None),
            ("Vela Ankle Bootie - Legacy", Some("shoes")),
            ("Vela Sandale", Some("shoes")),
            ("Vela Sandalen", Some("shoes")),
            ("Vela Sandales", Some("shoes")),
            ("Vela Sandalette", Some("shoes")),
            ("Vela Stiefelette", Some("shoes")),
            ("Vela Stiefeletten", Some("shoes")),
            ("Vela Kurze Hose", Some("bottoms")),
            ("Vela Weite Hose - Legacy", Some("bottoms")),
            ("Vela Hose - Legacy", Some("stockings")),
            ("Vela Skate Board - add to wear", None),
            ("Vela Skates", Some("shoes")),
        ] {
            assert_eq!(kind_named(name), kind, "{name}");
        }
    }
}
