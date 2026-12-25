//! "Extra icons": the icon an item shows for a word of its name, so that a
//! skirt looks like a skirt and not like the box every mesh object is in the
//! inventory: large without a picture, else small in the picture's corner,
//! which tells apart the pieces of an outfit that all show the same one. Aurora's own: none of the reference
//! viewers has it. The Studio comes with an icon for each usual piece of
//! clothing (`BUILTIN`, English words and the usual German ones); the user
//! changes their words or their icon, deletes one, or adds icons for words
//! of their own.
//!
//! Only what differs from the built-in icons is kept (`ExtraIcons`), so
//! the ones a later build adds or improves still arrive. An icon is only
//! looked at: it never gives an item a place or a category
//! (`board::place_of`, `tagging`).

use super::tagging::MAX_WORDS;
use super::{clip_name, dedup_by_id};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// The icons a user may add or change, and the built-in ones they may
/// delete, at most.
pub const MAX_ICONS: usize = 200;

/// An icon the Studio comes with.
pub struct Builtin {
    pub id: &'static str,
    /// An embedded icon, by its name in `ui/icons.rs`.
    pub icon: &'static str,
    /// Whole words of an item's name, each form written out; several words
    /// in a row count together ("tank top").
    pub words: &'static [&'static str],
}

const fn builtin(id: &'static str, icon: &'static str, words: &'static [&'static str]) -> Builtin {
    Builtin { id, icon, words }
}

/// The built-in icons, in the order of the list. A word stands under one
/// icon only (a test checks it).
pub const BUILTIN: &[Builtin] = &[
    builtin(
        "top",
        "studio-top",
        &[
            "top",
            "tops",
            "tank",
            "tank top",
            "crop top",
            "tube top",
            "camisole",
            "corset",
            "corsets",
            "bustier",
            "oberteil",
            "oberteile",
        ],
    ),
    builtin(
        "shirt",
        "shirt",
        &[
            "shirt",
            "shirts",
            "tshirt",
            "tshirts",
            "tee",
            "tees",
            "blouse",
            "blouses",
            "sweater",
            "sweaters",
            "sweatshirt",
            "sweatshirts",
            "pullover",
            "jumper",
            "hoodie",
            "hoodies",
            "hemd",
            "hemden",
            "bluse",
            "blusen",
        ],
    ),
    builtin(
        "vest",
        "studio-vest",
        &["vest", "vests", "waistcoat", "waistcoats", "gilet", "weste", "westen"],
    ),
    builtin(
        "bra",
        "studio-bra",
        &[
            "bra",
            "bras",
            "bralette",
            "bralettes",
            "bikini",
            "bikinis",
            "bikini top",
            "lingerie",
            "bh",
        ],
    ),
    builtin(
        "jacket",
        "studio-jacket",
        &[
            "jacket",
            "jackets",
            "coat",
            "coats",
            "blazer",
            "blazers",
            "parka",
            "cardigan",
            "cardigans",
            "bolero",
            "jacke",
            "jacken",
            "mantel",
            "mäntel",
        ],
    ),
    builtin("shorts", "studio-shorts", &["shorts", "hotpants", "hot pants", "kurze hose"]),
    // not the German "rock": in Second Life it names stones
    builtin(
        "skirt",
        "studio-skirt",
        &["skirt", "skirts", "miniskirt", "miniskirts", "röcke", "minirock"],
    ),
    builtin(
        "pants",
        "studio-pants",
        &["pants", "jeans", "trousers", "leggings", "joggers", "sweatpants", "hose", "hosen"],
    ),
    builtin(
        "dress",
        "studio-dress",
        &[
            "dress",
            "dresses",
            "gown",
            "gowns",
            "sundress",
            "minidress",
            "kleid",
            "kleider",
            "minikleid",
        ],
    ),
    builtin(
        "suit",
        "studio-suit",
        &["suit", "suits", "tuxedo", "tuxedos", "tracksuit", "tracksuits", "anzug", "anzüge"],
    ),
    builtin(
        "bodysuit",
        "studio-bodysuit",
        &[
            "bodysuit",
            "bodysuits",
            "leotard",
            "leotards",
            "romper",
            "rompers",
            "catsuit",
            "catsuits",
            "jumpsuit",
            "jumpsuits",
            "playsuit",
            "playsuits",
            "swimsuit",
            "swimsuits",
            "monokini",
            "badeanzug",
        ],
    ),
    builtin(
        "panties",
        "studio-panties",
        &[
            "panties",
            "panty",
            "thong",
            "thongs",
            "gstring",
            "g string",
            "briefs",
            "underwear",
            "underpants",
            "bikini bottom",
            "bikini bottoms",
            "unterhose",
            "höschen",
        ],
    ),
    builtin(
        "stockings",
        "studio-stockings",
        &[
            "stocking",
            "stockings",
            "tights",
            "pantyhose",
            "nylons",
            "fishnet",
            "fishnets",
            "thigh highs",
            "strümpfe",
            "strumpfhose",
            "strumpfhosen",
        ],
    ),
    builtin(
        "socks",
        "sock",
        &["sock", "socks", "legwarmers", "leg warmers", "knee highs", "socken"],
    ),
    builtin(
        "shoes",
        "shoe",
        &[
            "shoe", "shoes", "sneaker", "sneakers", "trainers", "sandal", "sandals", "flats", "loafers", "slippers", "schuh", "schuhe",
            "sandalen",
        ],
    ),
    builtin("boots", "studio-boot", &["boot", "boots", "stiefel", "stiefeletten"]),
    builtin(
        "heels",
        "studio-heel",
        &["heel", "heels", "highheels", "pumps", "stiletto", "stilettos"],
    ),
    builtin(
        "gloves",
        "studio-glove",
        &["glove", "gloves", "mitten", "mittens", "handschuh", "handschuhe"],
    ),
    builtin(
        "hat",
        "studio-hat",
        &[
            "hat", "hats", "cap", "caps", "beanie", "beanies", "beret", "berets", "fedora", "hut", "hüte", "mütze", "mützen",
        ],
    ),
    builtin(
        "glasses",
        "sunglasses",
        &[
            "glasses",
            "sunglasses",
            "eyeglasses",
            "shades",
            "goggles",
            "brille",
            "brillen",
            "sonnenbrille",
        ],
    ),
    builtin(
        "bag",
        "studio-bag",
        &[
            "bag",
            "bags",
            "handbag",
            "handbags",
            "purse",
            "purses",
            "clutch",
            "tote",
            "backpack",
            "backpacks",
            "tasche",
            "taschen",
            "handtasche",
            "rucksack",
        ],
    ),
    builtin("belt", "studio-belt", &["belt", "belts", "gürtel"]),
    builtin(
        "necklace",
        "studio-necklace",
        &[
            "necklace",
            "necklaces",
            "choker",
            "chokers",
            "pendant",
            "pendants",
            "kette",
            "ketten",
            "halskette",
            "halsketten",
        ],
    ),
    builtin(
        "hair",
        "scissors",
        &["hair", "hairs", "wig", "wigs", "ponytail", "pigtails", "haare", "haar", "perücke"],
    ),
    builtin("earrings", "studio-earring", &["earring", "earrings", "ohrring", "ohrringe"]),
    builtin("ring", "studio-ring", &["ring", "rings", "ringe"]),
    builtin("wings", "studio-wings", &["wing", "wings", "flügel"]),
    builtin("tail", "studio-tail", &["tail", "tails", "schweif"]),
    builtin("ears", "studio-ears", &["ear", "ears", "ohren"]),
];

fn builtin_of(id: &str) -> Option<&'static Builtin> {
    BUILTIN.iter().find(|b| b.id == id)
}

/// Words a built-in icon came with once. A file keeps all the words of an
/// icon the user changed: these are not the user's own.
const FORMER: &[(&str, &str)] = &[("skirt", "rock")];

/// An icon of the user's: one they made, or a built-in one they changed,
/// which keeps its id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnIcon {
    pub id: String,
    pub icon: String,
    #[serde(default)]
    pub words: Vec<String>,
}

/// What the user changed of the icons; the default while every icon is as
/// built in, and then left out of the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraIcons {
    /// The icons made or changed, the newest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<OwnIcon>,
    /// The built-in icons deleted, by id.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub removed: BTreeSet<String>,
    /// "Also on cards with a picture": the icon in a corner of the picture
    /// too. On by default; only switched off is it in the file.
    #[serde(default = "super::yes", skip_serializing_if = "Clone::clone")]
    pub on_pictures: bool,
}

impl Default for ExtraIcons {
    fn default() -> Self {
        Self {
            own: Vec::new(),
            removed: BTreeSet::new(),
            on_pictures: true,
        }
    }
}

/// A change of the icons made in the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The icon `id` with these words, a new one without an id.
    Put {
        id: Option<String>,
        icon: String,
        words: Vec<String>,
    },
    Remove(String),
    /// The built-in icons again, those of the user's own gone.
    Reset,
    OnPictures(bool),
}

/// An icon as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub icon: String,
    pub words: Vec<String>,
}

impl ExtraIcons {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether an icon was made, changed or deleted: what `Change::Reset`
    /// takes back.
    pub fn changed(&self) -> bool {
        !self.own.is_empty() || !self.removed.is_empty()
    }

    /// Every icon there is: the user's own first, the newest at the top,
    /// then the built-in ones in their order, each as the user changed it.
    pub fn entries(&self) -> Vec<Entry> {
        let mine = self.own.iter().rev().filter(|own| builtin_of(&own.id).is_none());
        let mut out: Vec<Entry> = mine.map(Entry::of).collect();
        for b in BUILTIN.iter().filter(|b| !self.removed.contains(b.id)) {
            out.push(match self.own.iter().find(|own| own.id == b.id) {
                Some(own) => Entry::of(own),
                None => Entry {
                    id: b.id.to_string(),
                    icon: b.icon.to_string(),
                    words: b.words.iter().map(|w| (*w).to_string()).collect(),
                },
            });
        }
        out
    }

    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Put { id, icon, words } => self.put(id, icon, words),
            Change::Remove(id) => {
                self.own.retain(|own| own.id != id);
                if builtin_of(&id).is_some() {
                    self.removed.insert(id);
                }
            }
            Change::Reset => {
                self.own.clear();
                self.removed.clear();
            }
            Change::OnPictures(on) => self.on_pictures = on,
        }
    }

    /// Keeps an icon with its words; nothing without a word, or past
    /// `MAX_ICONS`. A built-in icon back to its own words and drawing is
    /// no longer kept.
    fn put(&mut self, id: Option<String>, icon: String, words: Vec<String>) {
        let words = clean_words(words);
        if icon.is_empty() || words.is_empty() {
            return;
        }
        let id = id.unwrap_or_else(|| format!("i{}", Uuid::new_v4().simple()));
        self.removed.remove(&id);
        if builtin_of(&id).is_some_and(|b| b.icon == icon && b.words.iter().copied().eq(words.iter().map(String::as_str))) {
            self.own.retain(|own| own.id != id);
            return;
        }
        let new = OwnIcon { id, icon, words };
        if let Some(old) = self.own.iter_mut().find(|own| own.id == new.id) {
            *old = new;
        } else if self.own.len() < MAX_ICONS {
            self.own.push(new);
        }
    }

    /// Brings what a file holds within the limits (`Data::sanitize`). An
    /// icon this build does not know keeps its entry: a later one drew it.
    pub fn sanitize(&mut self) {
        for own in &mut self.own {
            own.words = clean_words(std::mem::take(&mut own.words));
        }
        self.own
            .retain(|own| !own.id.is_empty() && !own.icon.is_empty() && !own.words.is_empty());
        dedup_by_id(&mut self.own, |own| own.id.clone());
        self.own.truncate(MAX_ICONS);
        self.removed.retain(|id| !id.is_empty());
        while self.removed.len() > MAX_ICONS {
            self.removed.pop_last();
        }
    }
}

impl Entry {
    fn of(own: &OwnIcon) -> Self {
        Self {
            id: own.id.clone(),
            icon: own.icon.clone(),
            words: own.words.clone(),
        }
    }
}

/// The words of an icon as they are kept: trimmed, without control
/// characters, those that hold no letter or digit and the repeated ones
/// left out, `MAX_WORDS` at most.
fn clean_words(words: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    words
        .into_iter()
        .map(|w| clip_name(w.trim()))
        .filter(|w| {
            let phrase = phrase(w);
            !phrase.is_empty() && seen.insert(phrase)
        })
        .take(MAX_WORDS)
        .collect()
}

/// The words typed for an icon, separated by commas, as they are kept.
pub fn read_words(text: &str) -> Vec<String> {
    clean_words(super::categories::words(text))
}

/// Finds the icon of a name, built from the icons for many names.
#[derive(Clone, Debug, Default)]
pub struct Matcher {
    /// The words of the icons by their last one ("top" for "tank top").
    phrases: HashMap<String, Vec<Phrase>>,
    /// The icons' names the phrases point into.
    icons: Vec<String>,
}

#[derive(Clone, Debug)]
struct Phrase {
    words: Vec<String>,
    icon: usize,
    /// A word the user gave, not one the icon came with.
    own: bool,
}

/// The icon found for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found<'a> {
    pub icon: &'a str,
    /// Found by a word of the user's own.
    pub own: bool,
}

impl Matcher {
    pub fn new(icons: &ExtraIcons) -> Self {
        let mut out = Self::default();
        for entry in icons.entries() {
            let start = builtin_of(&entry.id).map_or(&[] as &[&str], |b| b.words);
            let icon = out.icons.len();
            out.icons.push(entry.icon);
            for word in &entry.words {
                let words = phrase(word);
                let Some(last) = words.last().cloned() else {
                    continue;
                };
                let own = !start.contains(&word.as_str()) && !FORMER.contains(&(entry.id.as_str(), word.as_str()));
                out.phrases.entry(last).or_default().push(Phrase { words, icon, own });
            }
        }
        out
    }

    /// The icon of an item's name: the last word of it that has one, as a
    /// name ends in what the thing is ("Dress Shoes" are shoes, a "Shirt
    /// Dress" is a dress), a word of the user's own before every built-in
    /// one. A word in brackets or after "with" says what comes along
    /// ("Dress with Belt"): it counts only when none before it does.
    pub fn find(&self, name: &str) -> Option<Found<'_>> {
        let words = words(name);
        let (mut own, mut other) = (None, None);
        for (at, word) in words.iter().enumerate() {
            if word.aside && (own.is_some() || other.is_some()) {
                continue;
            }
            let Some(phrases) = self.phrases.get(&word.text) else {
                continue;
            };
            // of the words that end here the longest says the most: a
            // "bikini bottom" is no bikini
            let ending = |mine: bool| {
                phrases
                    .iter()
                    .filter(|p| p.own == mine && p.ends_at(&words[..=at]))
                    .reduce(|best, p| if p.words.len() > best.words.len() { p } else { best })
                    .map(|p| p.icon)
            };
            own = ending(true).or(own);
            other = ending(false).or(other);
        }
        let icon = own.or(other)?;
        Some(Found {
            icon: self.icons.get(icon)?,
            own: own.is_some(),
        })
    }
}

impl Phrase {
    /// Whether `words` end in this one's.
    fn ends_at(&self, words: &[Word]) -> bool {
        words
            .len()
            .checked_sub(self.words.len())
            .is_some_and(|from| words[from..].iter().map(|w| &w.text).eq(self.words.iter()))
    }
}

/// A word of a name, in lower case.
#[derive(Debug, PartialEq, Eq)]
struct Word {
    text: String,
    /// In brackets, or after "with": beside the thing itself.
    aside: bool,
}

const OPEN: &[char] = &['(', '[', '{', '【'];
const CLOSE: &[char] = &[')', ']', '}', '】'];

/// The words of a name, split at everything that is no letter or digit.
/// What follows "with", "w/" (or the German "mit") stands beside the thing
/// up to a dash or a stroke between spaces, where the name goes on ("Lola
/// Dress with Belt - Boots"), or to the end of the brackets it is in.
fn words(name: &str) -> Vec<Word> {
    let chars: Vec<(usize, char)> = name.char_indices().collect();
    let mut out = Vec::new();
    let mut depth = 0_usize;
    // the brackets a "with" was read in, while what follows it lasts
    let mut with: Option<usize> = None;
    let mut at = 0;
    while at < chars.len() {
        let (from, c) = chars[at];
        if c.is_alphanumeric() {
            let mut end = at;
            while chars.get(end).is_some_and(|(_, c)| c.is_alphanumeric()) {
                end += 1;
            }
            let text = name[from..chars.get(end).map_or(name.len(), |(i, _)| *i)].to_lowercase();
            let short = text == "w" && chars.get(end).is_some_and(|(_, c)| *c == '/');
            if short || matches!(text.as_str(), "with" | "mit") {
                with = with.or(Some(depth));
            } else {
                out.push(Word {
                    text,
                    aside: depth > 0 || with.is_some(),
                });
            }
            at = end + usize::from(short);
            continue;
        }
        if OPEN.contains(&c) {
            depth += 1;
        } else if CLOSE.contains(&c) {
            depth = depth.saturating_sub(1);
            with = with.filter(|w| *w <= depth);
        } else if matches!(c, '-' | '–' | '—' | '/' | '|') {
            let space = |c: Option<&(usize, char)>| c.is_none_or(|(_, c)| c.is_whitespace());
            if at > 0 && space(chars.get(at - 1)) && space(chars.get(at + 1)) {
                with = with.filter(|w| *w != depth);
            }
        }
        at += 1;
    }
    out
}

/// The words one of an icon's stands for ("T-Shirt" → "t", "shirt").
fn phrase(word: &str) -> Vec<String> {
    word.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(icons: &ExtraIcons, name: &str) -> Option<String> {
        Matcher::new(icons).find(name).map(|f| f.icon.to_string())
    }

    /// The id of the built-in icon a name gets.
    fn kind(name: &str) -> Option<&'static str> {
        let icon = find(&ExtraIcons::default(), name)?;
        BUILTIN.iter().find(|b| b.icon == icon).map(|b| b.id)
    }

    fn put(icons: &mut ExtraIcons, id: Option<&str>, icon: &str, words: &[&str]) {
        icons.apply(Change::Put {
            id: id.map(str::to_string),
            icon: icon.into(),
            words: words.iter().map(|w| (*w).to_string()).collect(),
        });
    }

    #[test]
    fn every_built_in_word_stands_under_one_icon() {
        let mut seen = HashMap::new();
        let mut ids = BTreeSet::new();
        for b in BUILTIN {
            assert!(ids.insert(b.id), "{} twice", b.id);
            assert!(b.words.len() <= MAX_WORDS, "{}: too many words", b.id);
            for word in b.words {
                assert_eq!(*word, word.to_lowercase(), "{word} is not in lower case");
                assert_eq!(phrase(word).join(" "), *word, "{word} is not written as it is read");
                if let Some(other) = seen.insert(*word, b.id) {
                    panic!("{word} stands under {other} and {}", b.id);
                }
                assert_eq!(kind(word), Some(b.id), "{word}");
            }
        }
    }

    #[test]
    fn the_last_word_says_what_a_thing_is() {
        assert_eq!(kind("Lola Skirt - Black"), Some("skirt"));
        assert_eq!(kind("Nova Dress Shoes"), Some("shoes"));
        assert_eq!(kind("Nova Shirt Dress"), Some("dress"));
        assert_eq!(kind("[NOVA] Kira BOOTS_v2"), Some("boots"));
        assert_eq!(kind("Nova - Top Hat"), Some("hat"));
        assert_eq!(kind("Schwarze Stiefel"), Some("boots"));
        assert_eq!(kind("Kira T-Shirt"), Some("shirt"));
    }

    #[test]
    fn only_whole_words_count() {
        assert_eq!(kind("Nova Laptop"), None);
        assert_eq!(kind("Spring Garden"), None, "no ring");
        assert_eq!(kind("Strapless Ringlet"), None);
        assert_eq!(kind(""), None);
        assert_eq!(kind("--- ★ ---"), None);
    }

    #[test]
    fn a_stone_is_no_skirt() {
        assert_eq!(kind("Kira Rock Pile Dark"), None);
        assert_eq!(kind("Kira Minirock"), Some("skirt"));
        // nor a word of the user's own where they changed the skirt before
        let mut icons = ExtraIcons::default();
        put(&mut icons, Some("skirt"), "studio-skirt", &["skirt", "rock", "tutu"]);
        let boots = find(&icons, "Kira Rock Boots");
        assert_eq!(boots, find(&ExtraIcons::default(), "Kira Boots"));
        assert_ne!(boots, find(&icons, "Kira Tutu"));
    }

    #[test]
    fn words_in_a_row_count_together_the_longest_first() {
        assert_eq!(kind("Kira Bikini"), Some("bra"));
        assert_eq!(kind("Kira Bikini Top"), Some("bra"));
        assert_eq!(kind("Kira Bikini Bottom - Red"), Some("panties"));
        assert_eq!(kind("Kira Hot Pants"), Some("shorts"));
        assert_eq!(kind("Kira Hot Red Pants"), Some("pants"));
    }

    #[test]
    fn what_comes_along_counts_only_when_nothing_before_it_does() {
        assert_eq!(kind("Kira Dress with Belt"), Some("dress"));
        assert_eq!(kind("Kira Dress w/ Belt"), Some("dress"));
        assert_eq!(kind("Kira Dress w/Belt"), Some("dress"));
        assert_eq!(kind("Kira Kleid mit Gürtel"), Some("dress"));
        assert_eq!(kind("Kira Dress (Belt)"), Some("dress"));
        assert_eq!(kind("Kira Dress [with Belt] Shoes"), Some("shoes"), "the brackets end it");
        assert_eq!(kind("Kira with Belt and Bag"), Some("belt"), "nothing before the first");
        assert_eq!(kind("Kira (Boots)"), Some("boots"));
        assert_eq!(kind("[Boots] Kira Socks"), Some("socks"));
        assert_eq!(kind("Kira Outfit with Bag - Top"), Some("top"), "the name goes on after the dash");
        assert_eq!(kind("Kira ) Dress ( Belt"), Some("dress"), "brackets that do not match");
        assert_eq!(kind("W Dress"), Some("dress"), "a letter is no \"with\"");
    }

    #[test]
    fn the_users_words_win_over_the_built_in_ones() {
        let mut icons = ExtraIcons::default();
        put(&mut icons, None, "flower", &["Kimono", "kimonos"]);
        assert_eq!(find(&icons, "Red Kimono Dress").as_deref(), Some("flower"));
        assert_eq!(find(&icons, "Dress with Kimono").as_deref(), Some("studio-dress"));
        assert!(Matcher::new(&icons).find("Kimono").is_some_and(|f| f.own));
        assert!(Matcher::new(&icons).find("Boots").is_some_and(|f| !f.own));
        // the same word as a built-in one
        put(&mut icons, None, "star", &["boots"]);
        assert_eq!(find(&icons, "Kira Boots").as_deref(), Some("star"));
        // a word added to a built-in icon is the user's, its others are not
        let mut words = BUILTIN[0].words.to_vec();
        words.push("kira");
        let mut icons = ExtraIcons::default();
        put(&mut icons, Some("top"), "studio-top", &words);
        assert_eq!(find(&icons, "Kira Skirt").as_deref(), Some("studio-top"));
        assert_eq!(find(&icons, "Top Skirt").as_deref(), Some("studio-skirt"));
    }

    #[test]
    fn only_what_differs_is_kept() {
        let mut icons = ExtraIcons::default();
        let boots = builtin_of("boots").expect("built in");
        put(&mut icons, Some("boots"), "star", boots.words);
        assert_eq!(icons.own.len(), 1);
        assert_eq!(find(&icons, "Kira Boots").as_deref(), Some("star"));
        assert_eq!(icons.entries().len(), BUILTIN.len(), "changed in its place");
        put(&mut icons, Some("boots"), boots.icon, boots.words);
        assert!(icons.is_default(), "as built in again");
        icons.apply(Change::Remove("boots".into()));
        assert_eq!(find(&icons, "Kira Boots"), None);
        assert_eq!(icons.entries().len(), BUILTIN.len() - 1);
        put(&mut icons, None, "flower", &["kimono"]);
        let id = icons.own[0].id.clone();
        assert_eq!(icons.entries()[0].id, id, "the user's own first");
        icons.apply(Change::Remove(id));
        assert!(icons.own.is_empty());
        assert!(!icons.removed.iter().any(|r| r != "boots"), "only built-in ones are remembered");
        icons.apply(Change::OnPictures(false));
        icons.apply(Change::Reset);
        assert!(!icons.changed());
        assert!(!icons.on_pictures, "a switch, not an icon");
    }

    #[test]
    fn an_icon_needs_a_word_and_a_drawing() {
        let mut icons = ExtraIcons::default();
        put(&mut icons, None, "star", &["", "  ", "--"]);
        put(&mut icons, None, "", &["kimono"]);
        assert!(icons.is_default());
        put(&mut icons, None, "star", &["Kimono", "kimono", " KIMONO "]);
        assert_eq!(icons.own[0].words, ["Kimono"]);
        assert_eq!(read_words(" Kimono,, -, kimono , Obi Belt"), ["Kimono", "Obi Belt"]);
        assert!(read_words(" , ").is_empty());
    }

    #[test]
    fn a_file_is_brought_within_the_limits() {
        let own = |id: &str, icon: &str, words: &[&str]| OwnIcon {
            id: id.into(),
            icon: icon.into(),
            words: words.iter().map(|w| (*w).to_string()).collect(),
        };
        let mut icons = ExtraIcons {
            own: vec![
                own("a", "star", &["kimono", ""]),
                own("a", "flower", &["obi"]),
                own("", "star", &["cape"]),
                own("b", "star", &[]),
                own("c", "drawn-by-a-later-build", &["cape"]),
            ],
            ..ExtraIcons::default()
        };
        icons.sanitize();
        assert_eq!(
            icons.own,
            [own("a", "star", &["kimono"]), own("c", "drawn-by-a-later-build", &["cape"])]
        );
    }

    #[test]
    fn untouched_icons_stay_out_of_the_file() {
        let json = serde_json::to_string(&crate::world::outfit_studio::Data::default()).expect("json");
        assert!(!json.contains("extra_icons"));
        let mut data = crate::world::outfit_studio::Data::default();
        data.extra_icons.apply(Change::Remove("tail".into()));
        let read: crate::world::outfit_studio::Data = serde_json::from_str(&serde_json::to_string(&data).expect("json")).expect("read");
        assert_eq!(read.extra_icons, data.extra_icons);
    }

    #[test]
    fn the_icons_are_on_pictures_until_switched_off() {
        use crate::world::outfit_studio::Data;
        let saved = |data: &Data| serde_json::to_string(data).expect("json");
        let read = |json: &str| serde_json::from_str::<Data>(json).expect("read");
        let mut data = Data::default();
        assert!(read(&saved(&data)).extra_icons.on_pictures, "a file without the icons");
        data.extra_icons.apply(Change::Remove("tail".into()));
        let json = saved(&data);
        assert!(!json.contains("on_pictures"));
        assert!(read(&json).extra_icons.on_pictures, "a file of the time it was off by default");
        data.extra_icons.apply(Change::Put {
            id: Some("tail".into()),
            icon: builtin_of("tail").expect("built in").icon.into(),
            words: builtin_of("tail")
                .expect("built in")
                .words
                .iter()
                .map(|w| (*w).to_string())
                .collect(),
        });
        data.extra_icons.apply(Change::OnPictures(false));
        assert!(!data.extra_icons.changed(), "the icons are as built in");
        assert!(!read(&saved(&data)).extra_icons.on_pictures, "off stays off");
        data.extra_icons.apply(Change::OnPictures(true));
        assert!(!saved(&data).contains("extra_icons"));
    }
}
