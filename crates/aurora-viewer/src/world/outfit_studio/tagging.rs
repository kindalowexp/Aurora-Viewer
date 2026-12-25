//! Rule-based category suggestions: a rule names attachment points,
//! wearable types and words of the item's name; an item matching it is
//! offered the rule's category until the user confirms or declines it. A
//! category set by hand always wins over a rule. When several of the rules
//! the Studio starts with match, one of them answers, and the same answer
//! gives the item its place on the look (`settle`).

use super::{BUILTIN_CATEGORIES, CategoryId, Data, ItemInfo, Rule, settle, wt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

/// Every list that is not empty must match; inside a list, any entry does.
/// A rule with every list empty matches nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wearable_types: Vec<u8>,
    /// Whole words of the name, case-insensitive (`ring` matches "Gold Ring
    /// (R)", not "Earrings"); a word ending in `*` matches a prefix, and two
    /// words with a space between them match only one behind the other
    /// (`garter belt`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub name_words: Vec<String>,
}

pub const MAX_WORDS: usize = 64;

impl Condition {
    fn is_empty(&self) -> bool {
        self.points.is_empty() && self.wearable_types.is_empty() && self.name_words.is_empty()
    }

    /// Whether the item's point and kind are what the rule asks for; the
    /// words of its name are left to `said`.
    pub(super) fn is_for(&self, item: &ItemInfo, point: Option<u8>) -> bool {
        if self.is_empty() {
            return false;
        }
        let point = point.filter(|p| *p != 0).or(item.saved_point().filter(|p| *p != 0));
        (self.points.is_empty() || point.is_some_and(|p| self.points.contains(&p)))
            && (self.wearable_types.is_empty() || item.wearable_type().is_some_and(|t| self.wearable_types.contains(&t)))
    }

    #[cfg(test)]
    pub fn matches(&self, item: &ItemInfo, point: Option<u8>) -> bool {
        self.is_for(item, point)
            && (self.name_words.is_empty() || {
                let words = words(&item.name);
                self.name_words.iter().any(|w| word_matches(&words, w, |_| true))
            })
    }
}

/// The words of a name in lower case: runs of letters and digits.
pub(super) fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Sizes a hair gives for the head it fits, right before "head": "S Head",
/// "XL Head".
const HEAD_SIZES: &[&str] = &[
    "xxs", "xs", "s", "m", "l", "xl", "xxl", "xxxl", "2xl", "3xl", "4xl", "5xl", "small", "medium", "large",
];

/// Whether the word at `at` is the "head" of a size before it ("S Head").
pub(super) fn head_size(words: &[String], at: usize) -> bool {
    words[at] == "head" && at.checked_sub(1).is_some_and(|size| HEAD_SIZES.contains(&words[size].as_str()))
}

/// Whether `name` gives a head size ("Bramble - (S Head - XL Breast)"): a
/// size right before the whole word "head". Such a piece is a hair sold in
/// head sizes, never a mesh head: only its other words can name one
/// ("Lelutka").
pub fn sized_head(name: &str) -> bool {
    let words = words(name);
    (0..words.len()).any(|at| head_size(&words, at))
}

/// Whether `words` hold what a rule's word asks for (`Condition::name_words`),
/// beginning at a word `counts` lets through.
pub(super) fn word_matches(words: &[String], wanted: &str, counts: impl Fn(usize) -> bool) -> bool {
    let wanted = wanted.trim().to_lowercase();
    let (wanted, prefix) = wanted.strip_suffix('*').map_or((wanted.as_str(), false), |start| (start, true));
    let parts: Vec<&str> = wanted.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let Some((last, first)) = parts.split_last() else {
        return false;
    };
    words.windows(parts.len()).enumerate().any(|(at, said)| {
        let (end, begin) = (&said[first.len()], &said[..first.len()]);
        begin.iter().zip(first).all(|(a, b)| a == b) && (end == last || (prefix && end.starts_with(last))) && counts(at)
    })
}

/// The id of the rule that finds mesh heads by their name.
pub const HEAD_WORDS: &str = "head-words";
/// The id of the rule that finds mesh bodies and their parts by their name.
pub const BODY_WORDS: &str = "body-words";
/// The id of the rule that finds HUDs by their name (`settle::hud_named`).
pub const HUD_WORDS: &str = "hud-words";

/// The two kinds of layer that are anything: makeup, a skin, tights.
const LAYERS: &[u8] = &[wt::TATTOO, wt::UNIVERSAL];

/// The rules a new file starts with, each with its id, its category, the
/// wearable types it asks for and its words, English and German; two words
/// joined by "_" count only one behind the other. An id never changes, and
/// a word that moves or goes needs its line in `rule_update`.
const START: &[(&str, &str, &[u8], &str)] = &[
    ("huds", "huds", &[], ""),
    (HUD_WORDS, "huds", &[], "hud huds"),
    (
        "tops",
        "tops",
        &[],
        "top tops shirt shirts blouse blouses sweater sweaters hoodie hoodies jacket jackets coat coats tank tanks tanktop tanktops tee \
         bluse pullover jacke mantel",
    ),
    ("tops-type", "tops", &[wt::SHIRT, wt::JACKET, wt::UNDERSHIRT], ""),
    ("bottoms", "bottoms", &[], "pants jeans shorts skirt skirts trousers leggings"),
    ("bottoms-type", "bottoms", &[wt::PANTS, wt::UNDERPANTS, wt::SKIRT], ""),
    (
        "dresses",
        "dresses",
        &[],
        "dress dresses gown gowns kleid kleider robe robes jumpsuit jumpsuits",
    ),
    (
        "shoes",
        "shoes",
        &[],
        "shoe shoes boot boots booties heel heels sneaker sneakers sandal sandals pump pumps schuh schuhe stiefel slipper slippers loafer \
         loafers hi_top hi_tops high_top high_tops",
    ),
    ("shoes-type", "shoes", &[wt::SHOES], ""),
    ("hair", "hair", &[], "hair haar haare hairbase"),
    (
        "underwear-words",
        "underwear",
        &[],
        "bra bras bralette bralettes panty pantie panties pasty pastie pasties thong thongs gstring gstrings g_string g_strings lingerie \
         underwear undies underpants briefs boxers garterbelt garter_belt garter_belts",
    ),
    (
        "stockings-words",
        "stockings",
        &[],
        "sock socks stocking stockings tights pantyhose hose hosiery fishnet fishnets nylons legwarmer legwarmers leg_warmer leg_warmers \
         thigh_highs knee_highs strumpfhose strümpfe socken",
    ),
    ("stockings-type", "stockings", &[wt::SOCKS], ""),
    ("stockings-layers", "stockings", LAYERS, "ph"),
    (
        "jewelry-words",
        "jewelry",
        &[],
        "ring rings earring earrings necklace necklaces bracelet bracelets anklet anklets pendant pendants choker chokers piercing \
         piercings jewel jewels jewelry jewellery collar collars bangle bangles brooch amulet amulets watch watches wristwatch bindi kette \
         ohrring ohrringe armband schmuck halskette",
    ),
    (
        "gloves-words",
        "gloves",
        &[],
        "glove gloves mitten mittens sleeve sleeves armwarmer armwarmers arm_warmer arm_warmers handschuh handschuhe",
    ),
    ("gloves-type", "gloves", &[wt::GLOVES], ""),
    (
        "hats-words",
        "hats",
        &[],
        "hat hats cap caps beanie beanies beret crown crowns tiara tiaras headband headbands headdress headdresses headpiece headpieces \
         helmet helmets hardhat hardhats tophat witchhat headphone headphones earmuffs halo hut mütze krone",
    ),
    (
        "ears-words",
        "ears",
        &[],
        "ear ears horn horns antler antlers tail tails wing wings",
    ),
    (
        "weapons-words",
        "weapons",
        &[],
        "sword swords katana dagger daggers knife knives axe axes machete scythe spear gun guns pistol pistols revolver rifle rifles \
         shotgun grenade launcher crossbow schwert",
    ),
    (
        "held-words",
        "held",
        &[],
        "cigarette cigarettes cigar bong vape lollipop lollipops cup beer cocktail bottle phone smartphone umbrella parasol spellbook \
         grimoire wand glowstick glowsticks glowstix balloon balloons plush plushie plushies leash bouquet boombox popcorn",
    ),
    (
        "makeup-words",
        "makeup",
        &[],
        "makeup make_up eyeshadow eyeshadows lipstick lipsticks lipgloss lip lips eyeliner eyeliners mascara highlighter lash lashes \
         eyelash eyelashes brow brows eyebrow eyebrows eyelid eyelids facepaint",
    ),
    ("makeup-layers", "makeup", LAYERS, "contour contouring liner liners concealer blush"),
    ("tattoos-words", "tattoos", &[], "tattoo tattoos scar scars"),
    ("tattoos-type", "tattoos", LAYERS, ""),
    ("skin", "skin", &[wt::SKIN], ""),
    ("skin-words", "skin", &[], "skin skins bodyskin freckles"),
    (
        "skin-layers",
        "skin",
        LAYERS,
        "ear ears face base body neck neckblend cheeks nose forehead cleavage nipple nipples vein veins mole beauty tone tones overlay \
         scalp boob pubic browless lelutka genus catwa legacy reborn maitreya kupra",
    ),
    (
        "aos-words",
        "aos",
        &[],
        "ao aos pose poses animation animations dance dances dancer overrider croucher",
    ),
    ("alphas", "alphas", &[wt::ALPHA], ""),
    ("body", "body", &[wt::SHAPE, wt::PHYSICS], ""),
    (
        BODY_WORDS,
        "body",
        &[],
        "body hands feet legacy maitreya reborn kupra belleza signature",
    ),
    // no point: a rigged head shows on the head from any point it is worn
    // on (the right hand, the chin…), not only the skull
    (HEAD_WORDS, "head", &[], "head kopf lelutka genus catwa"),
];

/// The rules a new file starts with.
pub fn default_rules() -> Vec<Rule> {
    let rule = |(id, category, types, words): &(&str, &str, &[u8], &str)| Rule {
        id: (*id).into(),
        enabled: true,
        category: (*category).into(),
        when: Condition {
            points: if *id == "huds" { (31..=38).collect() } else { Vec::new() },
            wearable_types: types.to_vec(),
            name_words: words.split_whitespace().map(|w| w.replace('_', " ")).collect(),
        },
    };
    START.iter().map(rule).collect()
}

/// The default rules, found by their id and by their words: reading a name
/// costs one look-up a word, however many words the rules have.
pub(super) struct Starts {
    pub rules: Vec<Rule>,
    ids: HashMap<String, usize>,
    /// By the first word of what a rule asks for: the rule, and the words
    /// that must follow.
    words: HashMap<String, Vec<(usize, Vec<String>)>>,
}

pub(super) static STARTS: LazyLock<Starts> = LazyLock::new(|| {
    let rules = default_rules();
    let ids = rules.iter().enumerate().map(|(at, r)| (r.id.clone(), at)).collect();
    let mut index: HashMap<String, Vec<(usize, Vec<String>)>> = HashMap::new();
    for (at, rule) in rules.iter().enumerate() {
        for word in &rule.when.name_words {
            let mut parts = words(word).into_iter();
            if let Some(first) = parts.next() {
                index.entry(first).or_default().push((at, parts.collect()));
            }
        }
    }
    Starts { rules, ids, words: index }
});

impl Starts {
    /// Where the rule `id` stands in `rules`; none for a rule of the user's.
    pub fn at(&self, id: &str) -> Option<usize> {
        self.ids.get(id).copied()
    }

    /// The rules whose words `words` hold, one bit each; `counts` says
    /// whether a rule means the word at a place of the name.
    pub fn said(&self, words: &[String], counts: impl Fn(&str, usize) -> bool) -> u64 {
        let mut found = 0;
        for (at, word) in words.iter().enumerate() {
            for (rule, rest) in self.words.get(word).into_iter().flatten() {
                if found & (1 << rule) == 0 && words[at + 1..].starts_with(rest) && counts(&self.rules[*rule].id, at) {
                    found |= 1 << rule;
                }
            }
        }
        found
    }
}

pub use super::rule_update::update_rules;

/// The categories the rules offer an item and the user has neither taken
/// nor declined, in the order of the category list: those of the user's own
/// rules, and the one the built-in rules settle on.
pub fn suggestions(data: &Data, item: &ItemInfo, point: Option<u8>) -> Vec<CategoryId> {
    let settled = settle::settle(data, item, point);
    let mut found = settled.own;
    if let Some(own) = settled.built_in {
        found.insert(own.category);
        found.extend(own.also);
    }
    if let Some(meta) = data.items.get(&item.id) {
        found.retain(|c| !meta.categories.contains(c));
    }
    if found.is_empty() {
        return Vec::new();
    }
    // not `category_ids`, which compares every own name for each item
    let mut list: Vec<CategoryId> = Vec::with_capacity(found.len());
    list.extend(BUILTIN_CATEGORIES.iter().filter(|c| found.contains(**c)).map(|c| (*c).to_string()));
    list.extend(data.categories.iter().map(|c| &c.id).filter(|c| found.contains(*c)).cloned());
    list
}

/// The categories an item shows in: those set by hand, or else the
/// suggestions, so that a new wardrobe is sorted before anyone confirms.
pub fn effective(data: &Data, item: &ItemInfo, point: Option<u8>) -> BTreeSet<CategoryId> {
    match data.items.get(&item.id) {
        Some(meta) if !meta.categories.is_empty() => meta.categories.clone(),
        _ => suggestions(data, item, point).into_iter().collect(),
    }
}

/// Checks a rule typed in the editor: a known category, at least one
/// condition, at most `MAX_WORDS` words, no empty word.
pub fn valid(data: &Data, rule: &Rule) -> bool {
    data.category_ids().contains(&rule.category)
        && !rule.when.is_empty()
        && rule.when.name_words.len() <= MAX_WORDS
        && rule.when.name_words.iter().all(|w| !w.trim().trim_end_matches('*').is_empty())
}
