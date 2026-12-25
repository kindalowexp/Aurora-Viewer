//! Reading one item's name as a piece of a product, for the product cards
//! of the Studio's wardrobe (`variants`; Aurora's own: none of the
//! reference viewers has it). Only names are read: nothing is written
//! anywhere.
//!
//! A name is split into parts at the separators makers use (" / ", " - ",
//! " ~ ", " // ", "|", ": ") and at brackets; inside brackets "[M/Boobs+]"
//! is a size ("M") and a further part ("Boobs+"), unless it names bodies
//! ("(Legacy/LPerky)"). A store's tag at the front ("[kumo]",
//! "{Marlow}"), a store's name before a dot ("Tilo.", "Soft Pine.")
//! or as the first of three parts ("Noor - Hair - Juna") is the store.
//! Parts that are only noise ("(add me)", "[wear]", "(unpacked)", "(Upd.)",
//! "BASIC PACK", "Click to Resize", release numbers as "1.7.1") count for
//! nothing. The rest is read part by part:
//! - a body: "(Legacy)", "LegacyPerky", "Petite Lara", "L. PERKY",
//!   "Lara/Petite" (one version for each body named), "Lara+V-Tech" (that
//!   chest on the body before it), "(Legacy Push Up)" (the words in the
//!   brackets of a body name are its shape, so new shapes need no list). "F"
//!   or "Female" behind a body is the plain body, "M" or "Male" the man's.
//!   The name of a body before a piece nobody cuts for one ("Tilda Lara
//!   Hair") or before another body's part is a word of the product;
//! - "HUD" and "Alpha" make the item a HUD or an alpha;
//! - an extra's word (`board::HAIR_EXTRAS`: bangs, tie, hat, crown…) at the
//!   end of a part ("Pela Crown") or as a part of its own ("Noor - Hat
//!   - Juna");
//! - values with a word that names their row: a size or a number beside
//!   what it measures (`MEASURES`: "Size 2", "Bulge S", "Boobs ++", "Style
//!   A", "Size 5 Male", "S Head", "Extra L Chest"). Breast, Breasts and
//!   Boobs make the label "Chest", the buttons keep the maker's words;
//! - values that say themselves what they are (`Key::Named`): the height of
//!   the foot, PBR, a layer's strength ("40%") and area, the ears and the
//!   mesh head it is made for, a version ("V2"), a number ("[15]", "Tree
//!   2"), soft thighs, whom it is for;
//! - a size alone ("(m)"), one of a pair of words (Rigged / Non-Rigged /
//!   Unrigged, Full / Empty, Open / Closed, With / Without), left or right,
//!   a shape that names no body ("petite", "plus1"). "Size" counts only with
//!   a value ("Resize" alone is a value of its own beside the sizes);
//! - every other word is the product's name (`Reading::key`), colours
//!   included, so clothing colours stay cards of their own. Only makeup
//!   reads what stands behind its word as a colour value, so ten eyeshadows
//!   of one product make one card.
//!
//! What one name alone does not tell is settled among the names of its
//! product (`settle`): whether an "M" is a size or a man's, whose plain
//! version it is, what an item named only "Legacy Perky" is called.

use super::board::HAIR_EXTRAS;
use super::fit::{self, Brand};
use crate::natural_order;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

/// What a value tells apart: the row it goes in.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    /// A labelled value, by the label in lower case ("size", "chest",
    /// "bulge", "head", "style").
    Label(String),
    /// One of a pair of words, by its family: "rig", "mod", "script" (a
    /// build: picks itself), "fill" (Full / Empty), "open", "with".
    Pair(&'static str),
    /// A value that says itself what it is, by the name of its row (`LOOK`,
    /// `FEET_ROW`, `STRENGTH`…, also its `Value::label`). A version may leave
    /// it out: the standard one.
    Named(&'static str),
    /// Left or right, a top or a bottom lash.
    Side,
    /// A further choice without a label: a shape ("petite", "plus1"), what
    /// follows a size in brackets ("V2", "Shorter fringe"), an extra's style
    /// ("Bangs A").
    Further,
    /// A makeup colour.
    Colour,
}

/// The rows of the values that say themselves what they are (`Key::Named`),
/// in English as the names write them; `HEAD` is the row of the mesh heads
/// (`Key::Pair("head")`).
pub const LOOK: &str = "Look";
pub const FEET_ROW: &str = "Feet";
pub const STRENGTH: &str = "Strength";
pub const AREA: &str = "Area";
pub const EARS: &str = "Ears";
pub const HEAD: &str = "Head";
pub const THIGHS: &str = "Thighs";
pub const VERSION: &str = "Version";
pub const NUMBER: &str = "Number";
pub const GENDER: &str = "Gender";
/// A skin's tone, found beside its other tones (`versions`).
pub const TONE: &str = "Tone";

/// How a value was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The label first: "Size 2", "Bulge S", "Boobs ++".
    LabelFirst,
    /// The size first: "S Head", "XL Breast"; every version names it.
    SizeFirst,
    /// After the "/" of a bracket: "[M/Boobs+]".
    Tail,
    /// A value alone: "(m)", "(Rigged)", "// R".
    Lone,
}

/// One value of a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    pub key: Key,
    /// As the maker wrote it, the button's text: "2", "++", "S", "Boobs",
    /// "Non-Rigged", "5 Male".
    pub text: String,
    /// The row's name for a labelled or a named value ("Size", "Chest",
    /// "Bulge", "Feet"), empty otherwise.
    pub label: String,
    pub form: Form,
    /// The left one of a pair ("Left", a top lash), or a lone "L", which is
    /// left beside an "R" and Large otherwise.
    pub left: bool,
    /// Its words in lower case: they go back to the product's name when the
    /// value turns out not to tell versions apart.
    pub words: Vec<String>,
}

/// A body a name says it fits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BodyName {
    /// `None`: a shape that names no body by itself ("Push Up" alone).
    pub brand: Option<Brand>,
    /// The shape's key (`fit::shape_key`): "perky", "pushup", "thicc", the
    /// LaraX's with its name before it ("laraxpetite"), `fit::MALE` for a
    /// man's body; empty for the body alone.
    pub shape: String,
    /// As written: "Legacy Perky", "LegacyPerky", "LaraX".
    pub text: String,
    /// The body's part as written ("Legacy", "Lara X"), the brand's own
    /// name for a short code ("LG", "L.").
    pub brand_text: String,
    /// The shape's part as written ("Perky", "Push Up").
    pub shape_text: String,
    /// The name says it is the woman's body ("Legacy F").
    pub female: bool,
    /// A man's body by an "M" alone or the Legacy as "LG", which may be a
    /// size (`letter_sizes`).
    letter: bool,
}

/// The name read in order: the product's words, a value, the extra's word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tok {
    Word(String),
    Value(usize),
    Extra,
}

/// An extra's word in a name ("Bangs", "Crown", "Wings Headpiece").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtraWord {
    /// As written, for the extra's tag.
    pub label: String,
    /// The word of `board::HAIR_EXTRAS` it is.
    pub key: &'static str,
    pub words: Vec<String>,
}

/// One part of a name as a card's title may use it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TitlePart {
    /// The part without its values and extra's word ("Pela").
    pub text: String,
    /// The part with its extra's word ("Pela Crown").
    pub full: String,
    /// The product's words of the part, lower case.
    pub words: Vec<String>,
    /// The store's name ("Noor", "Tilo."): never in a title.
    pub store: bool,
    /// Only a piece's word ("Hair", "Top"): left out of a title that has
    /// more.
    pub piece: bool,
}

/// What a name says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub tokens: Vec<Tok>,
    pub values: Vec<Value>,
    pub bodies: Vec<BodyName>,
    /// A body stands right behind the product's words, no dash nor bracket
    /// between ("Vela Dress Legacy").
    pub body_near: bool,
    pub extra: Option<ExtraWord>,
    pub hud: bool,
    pub alpha: bool,
    /// Eyeshadow, lipstick, blush…: the colour is a value.
    pub makeup: bool,
    /// A hair's word ("Hair", "Hairstyle", "Ponytail").
    pub hair: bool,
    /// Held in one hand (a bag, a cup, a phone): left or right is a choice.
    pub held: bool,
    /// The store as written ("kumo", "Tilo", "Moss Society").
    pub store: Option<String>,
    pub title: Vec<TitlePart>,
    /// The whole name in lower case without its noise: two items with the
    /// same `plain` are copies of one item.
    pub plain: String,
}

impl Reading {
    /// The product's name the versions share, lower case: its words, the
    /// words of the values `back` (values that turned out not to tell
    /// versions apart) and the extra's word when `extra`.
    pub fn key(&self, back: &[usize], extra: bool) -> String {
        let mut out = String::new();
        for tok in &self.tokens {
            match tok {
                Tok::Word(w) => push_word(&mut out, w),
                Tok::Value(at) => {
                    if back.contains(at)
                        && let Some(v) = self.values.get(*at)
                    {
                        for w in &v.words {
                            push_word(&mut out, w);
                        }
                    }
                }
                Tok::Extra => {
                    if extra && let Some(e) = &self.extra {
                        for w in &e.words {
                            push_word(&mut out, w);
                        }
                    }
                }
            }
        }
        out
    }

    /// The product's words, lower case.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.tokens.iter().filter_map(|t| match t {
            Tok::Word(w) => Some(w.as_str()),
            _ => None,
        })
    }

    /// Whether the name says what the product is: a word with a letter
    /// once bodies, sizes and noise are out ("Maitreya" alone does not).
    pub fn readable(&self) -> bool {
        self.words().any(|w| w.chars().any(char::is_alphabetic)) || self.extra.is_some()
    }

    /// The store's words in lower case.
    pub fn store_words(&self) -> Vec<String> {
        self.store
            .as_deref()
            .map(|s| tokenize(s).into_iter().filter(|w| !w.sign).map(|w| w.lower).collect())
            .unwrap_or_default()
    }

    /// The name as a card's title: its parts without the store, the
    /// values and the noise, joined by " - ". A part that is only a piece's
    /// word ("Hair") is left out when others remain, unless `piece` (an
    /// extra's own card: "Hat - Juna"), which also keeps the extra's
    /// word.
    pub fn title_text(&self, piece: bool) -> Option<String> {
        let parts: Vec<&TitlePart> = self.title.iter().filter(|p| !p.store && !shown(p, piece).is_empty()).collect();
        let plain = parts.iter().any(|p| !p.piece);
        let kept: Vec<&str> = parts
            .iter()
            .filter(|p| piece || !plain || !p.piece)
            .map(|p| shown(p, piece))
            .collect();
        (!kept.is_empty()).then(|| kept.join(" - "))
    }
}

fn shown(part: &TitlePart, piece: bool) -> &str {
    if piece { &part.full } else { &part.text }
}

fn push_word(out: &mut String, word: &str) {
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(word);
}

/// Sizes, in their order (`value_cmp`).
fn size_rank(lower: &str) -> Option<u8> {
    Some(match lower {
        "xxs" | "2xs" | "xxsmall" => 1,
        "xs" | "xsmall" => 2,
        "s" | "sm" | "small" => 3,
        "m" | "md" | "medium" | "med" => 4,
        "l" | "large" => 5,
        "xl" | "xlarge" => 6,
        "xxl" | "2xl" | "xxlarge" => 7,
        "xxxl" | "3xl" => 8,
        "4xl" => 9,
        "5xl" => 10,
        _ => return None,
    })
}

fn is_size(lower: &str) -> bool {
    size_rank(lower).is_some()
}

/// The rank of a row value that is a size, whatever sign or word stands
/// behind it, in one word or in two ("X-Small", "Extra Large").
fn written_size(lower: &str) -> Option<u8> {
    let joined = || size_rank(&lower.replacen("extra", "x", 1).replace(['-', ' '], ""));
    size_rank(unsigned(lower)).or_else(|| lower.starts_with(['x', 'e']).then(joined).flatten())
}

/// Whether a row value looks like a size or a number ("S", "XL", "2",
/// "5 Male"): such a row is a Size row.
pub fn size_like(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    written_size(&lower).is_some() || lower.starts_with(|c: char| c.is_ascii_digit())
}

/// A size without the sign or the word behind it: "s+", "m plus", "s/m".
fn unsigned(lower: &str) -> &str {
    lower.split(['+', '-', ' ', '/']).next().unwrap_or(lower)
}

fn is_number(lower: &str) -> bool {
    !lower.is_empty() && lower.len() <= 3 && lower.bytes().all(|b| b.is_ascii_digit())
}

fn is_letter(lower: &str) -> bool {
    let mut chars = lower.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next().is_none()
}

/// The number of a version sold beside others: "v2".
fn is_version(lower: &str) -> bool {
    lower
        .strip_prefix('v')
        .is_some_and(|rest| (1..=2).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// The number of a release, which an update changes: "V1.2", "1.7.1".
fn is_release(lower: &str) -> bool {
    let digits = lower.strip_prefix('v').unwrap_or(lower);
    digits.contains('.') && digits.starts_with(|c: char| c.is_ascii_digit()) && digits.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// Words that say nothing about the product: pack words, release numbers,
/// "unpacked".
fn noise_word(lower: &str) -> bool {
    is_release(lower)
        || matches!(
            lower,
            "unpacked" | "fatpack" | "fatpacks" | "megapack" | "pack" | "packs" | "set" | "upd" | "updated" | "gift" | "fp"
        )
}

/// Parts that are only noise: what an unpacker or a box adds to a name,
/// or a pack's name.
const NOISE_PARTS: &[&str] = &[
    "add",
    "add me",
    "addme",
    "wear",
    "wear me",
    "unpacked",
    "upd",
    "updated",
    "update",
    "new",
    "copy",
    "gift",
    "group gift",
    "click to resize",
    "touch to resize",
    "click",
    "touch",
    "click me",
    "touch me",
    "rez me",
    "rezz me",
    "box",
    "boxed",
    "open me",
    "please wear",
    // the plain one beside "(EvoX)", "(Sheer)"
    "standard",
    "normal",
];

/// What a pack is called besides "Pack" ("Essential Pack", "BASIC PACK",
/// "Full Pack"): such a part is the pack, not the product.
const PACK_WORDS: &[&str] = &[
    "basic",
    "essential",
    "essencial",
    "essentials",
    "deluxe",
    "full",
    "mega",
    "fat",
    "mini",
    "starter",
    "complete",
    "bonus",
    "extra",
    "special",
    "color",
    "colors",
    "colour",
    "colours",
    "texture",
    "textures",
    "style",
    "styles",
    "hud",
    "gift",
    "group",
    "single",
    "multi",
    "mix",
    "maxi",
    "exclusive",
];

fn noise_part(words: &[W]) -> bool {
    let lower: Vec<&str> = words.iter().filter(|w| !w.sign).map(|w| w.lower.as_str()).collect();
    if lower.is_empty() {
        return true;
    }
    if lower.iter().any(|w| w.starts_with("unpack")) {
        return true;
    }
    if lower.iter().all(|w| noise_word(w)) {
        return true;
    }
    // a part of noise or a pack's name has no more words
    if lower.len() > 4 {
        return false;
    }
    let said = |noise: &&str| noise.starts_with(lower[0]) && noise.split(' ').eq(lower.iter().copied());
    if NOISE_PARTS.iter().any(said) {
        return true;
    }
    // a pack: "Essential Pack", "BASIC PACK", "Mega Set"
    let (last, rest) = match lower.split_last() {
        Some(split) => split,
        None => return false,
    };
    matches!(*last, "pack" | "packs" | "set" | "bundle" | "collection" | "fatpack" | "megapack")
        && rest.len() <= 3
        && rest.iter().all(|w| PACK_WORDS.contains(w) || noise_word(w))
}

/// Breast, Breasts and Boobs: the "Chest" label.
const CHEST: &[&str] = &["breast", "breasts", "boob", "boobs", "chest", "bust", "boobies"];

/// Words that never label a row: colours and their tones, packs, the
/// pieces of a name that are not values.
const NOT_LABELS: &[&str] = &[
    "color",
    "colour",
    "colors",
    "colours",
    "tone",
    "tones",
    "shade",
    "shades",
    "pack",
    "set",
    "version",
    "ver",
    "texture",
    "textures",
    "hud",
    "huds",
    "alpha",
    "alphas",
    "fatpack",
    "options",
    "edition",
    "gift",
    "group",
    "full",
    "bundle",
    "collection",
    "part",
    "piece",
    "look",
    "outfit",
    "number",
    "variant",
    "variants",
    "resize",
    "resizer",
    "male",
    "female",
    "unisex",
    "demo",
];

const STOP: &[&str] = &[
    "the", "and", "for", "with", "without", "by", "of", "in", "on", "to", "a", "an", "my", "your", "new", "old", "click", "touch", "me",
];

/// Colour words: a colour stays in the product's name (a red dress is its
/// own card), and never labels a row.
const COLOURS: &[&str] = &[
    "black",
    "white",
    "red",
    "blue",
    "green",
    "yellow",
    "pink",
    "purple",
    "orange",
    "brown",
    "blonde",
    "blond",
    "grey",
    "gray",
    "beige",
    "cream",
    "nude",
    "gold",
    "silver",
    "bronze",
    "copper",
    "navy",
    "teal",
    "mint",
    "peach",
    "rose",
    "lilac",
    "lavender",
    "violet",
    "burgundy",
    "maroon",
    "wine",
    "ivory",
    "tan",
    "khaki",
    "olive",
    "coral",
    "turquoise",
    "aqua",
    "cyan",
    "magenta",
    "brunette",
    "ginger",
    "auburn",
    "platinum",
    "ash",
    "dark",
    "light",
    "pastel",
    "neon",
    "solid",
    "solids",
    "ombre",
    "natural",
    "naturals",
    "rainbow",
    "champagne",
    "chocolate",
    "caramel",
    "honey",
    "sand",
    "stone",
    "charcoal",
    "smoke",
    "ruby",
    "emerald",
    "sapphire",
    "crimson",
    "scarlet",
    "jade",
    "plum",
    "denim",
    "redhead",
    "blondes",
    "brunettes",
    "reds",
    "browns",
    "blacks",
    "fantasy",
    "tone",
];

fn colour(lower: &str) -> bool {
    COLOURS.contains(&lower)
}

/// Piece words: what a product is ("Dress", "Top"). They never label a
/// row, and a part that is only one is left out of a card's title.
const PIECES: &[&str] = &[
    "top",
    "shirt",
    "blouse",
    "tee",
    "tshirt",
    "tank",
    "crop",
    "bra",
    "bralette",
    "bikini",
    "swimsuit",
    "dress",
    "gown",
    "skirt",
    "shorts",
    "pants",
    "jeans",
    "trousers",
    "leggings",
    "tights",
    "stockings",
    "socks",
    "boots",
    "shoes",
    "heels",
    "sandals",
    "sneakers",
    "jacket",
    "coat",
    "bomber",
    "hoodie",
    "sweater",
    "cardigan",
    "vest",
    "corset",
    "bodysuit",
    "lingerie",
    "panties",
    "thong",
    "belt",
    "gloves",
    "necklace",
    "earrings",
    "earring",
    "bracelet",
    "bracelets",
    "ring",
    "rings",
    "choker",
    "glasses",
    "bag",
    "backpack",
    "outfit",
    "jumpsuit",
    "romper",
    "blazer",
    "suit",
    "robe",
    "kimono",
    "sleeves",
    "harness",
    "garter",
    "collar",
    "mask",
    "piercing",
    "nails",
    "camisole",
    "cami",
    "bustier",
    "tunic",
    "catsuit",
    "overalls",
    "sweatshirt",
    "sweatpants",
    "joggers",
    "leotard",
    "nightgown",
    "pajamas",
    "scarf",
    "poncho",
    "bodychain",
    "anklet",
    "watch",
    "pasties",
    "flats",
    "pumps",
    "loafers",
    "slippers",
    "mules",
    "wedges",
    "stilettos",
    "platforms",
    "fishnets",
    "pantyhose",
];

/// What is worn on a foot: only these come in heights of the foot (`feet`).
const FOOT: &[&str] = &[
    "anklet",
    "anklets",
    "boot",
    "boots",
    "bootie",
    "booties",
    "clogs",
    "fishnet",
    "fishnets",
    "flats",
    "flops",
    "heel",
    "heels",
    "hose",
    "jane",
    "janes",
    "legging",
    "leggings",
    "loafer",
    "loafers",
    "mules",
    "pantyhose",
    "plateau",
    "plateaus",
    "platform",
    "platforms",
    "pumps",
    "sandal",
    "sandals",
    "shoe",
    "shoes",
    "skate",
    "skates",
    "slipper",
    "slippers",
    "sneaker",
    "sneakers",
    "sock",
    "socks",
    "stiletto",
    "stilettos",
    "stocking",
    "stockings",
    "stomper",
    "stompers",
    "tights",
    "toe",
    "toenails",
    "toering",
    "toerings",
    "toes",
    "wedges",
];

/// The heights of a foot, from the ground up; a row of them keeps this order
/// ("No feet" before all).
const FEET: &[&str] = &["bare", "flat", "low", "mid", "high", "ouch", "ballet", "dancer"];

/// Which of the lists a word is on, all asked at once: names have many
/// words and most are on none.
const PIECE: u8 = 1;
const ON_FOOT: u8 = 1 << 1;
const IN_HAND: u8 = 1 << 2;
const HAIR: u8 = 1 << 3;
const EXTRA: u8 = 1 << 4;
const ON_FACE: u8 = 1 << 5;
const WHOLE: u8 = 1 << 6;
const JOINED: u8 = 1 << 7;

static LISTED: LazyLock<HashMap<&'static str, u8>> = LazyLock::new(|| {
    let mut out = HashMap::new();
    for (words, list) in [
        (PIECES, PIECE),
        (FOOT, ON_FOOT),
        (HELD, IN_HAND),
        (HAIR_WORDS, HAIR),
        (HAIR_EXTRAS, EXTRA),
        (MAKEUP, ON_FACE),
        (UNCUT, WHOLE),
    ] {
        for word in words {
            *out.entry(*word).or_default() |= list;
        }
    }
    for (first, ..) in JOINS {
        *out.entry(*first).or_default() |= JOINED;
    }
    out
});

/// The lists a word is on by itself.
fn listed(lower: &str) -> u8 {
    LISTED.get(lower).copied().unwrap_or_default()
}

fn piece(lower: &str) -> bool {
    let on = |word: &str| listed(word) & PIECE != 0;
    on(lower) || lower.strip_suffix('s').is_some_and(on)
}

/// Whether a word starting with "hair" is a thing worn in it.
fn worn_in_hair(lower: &str) -> bool {
    let bare = lower.strip_prefix("hair").unwrap_or_default();
    matches!(bare.strip_suffix('s').unwrap_or(bare), "pin" | "band" | "stick" | "net")
}

/// Hair words besides those starting with "hair".
const HAIR_WORDS: &[&str] = &[
    "ponytail", "pigtails", "braid", "braids", "updo", "wig", "bun", "buns", "curls", "fringe", "bangs",
];

fn hair_word(lower: &str) -> bool {
    lower.starts_with("hair") || listed(lower) & HAIR != 0
}

/// Things held in one hand: their left and right are a choice, not a pair
/// worn together.
const HELD: &[&str] = &[
    "bag",
    "purse",
    "clutch",
    "handbag",
    "phone",
    "cup",
    "coffee",
    "tea",
    "latte",
    "espresso",
    "cappuccino",
    "cocoa",
    "smoothie",
    "milkshake",
    "lemonade",
    "juice",
    "soda",
    "beer",
    "cocktail",
    "drink",
    "mug",
    "glass",
    "bottle",
    "umbrella",
    "fan",
    "book",
    "bouquet",
    "flower",
    "flowers",
    "cigarette",
    "cig",
    "wand",
    "sword",
    "gun",
    "pistol",
    "leash",
    "lantern",
    "candle",
    "sign",
    "tote",
    "rose",
    "axe",
    "knife",
    "broom",
    "staff",
    "plush",
    "plushie",
    // worn on one arm, whichever it is
    "watch",
];

/// Makeup words: a makeup product's colour is a value.
const MAKEUP: &[&str] = &[
    "eyeshadow",
    "eyeshadows",
    "shadow",
    "eyeliner",
    "eyeliners",
    "liner",
    "lipstick",
    "lipsticks",
    "lipgloss",
    "gloss",
    "blush",
    "blusher",
    "highlight",
    "highlighter",
    "contour",
    "makeup",
    "mascara",
    "lip",
    "lips",
    "freckles",
    "eyes",
    "eyelashes",
    "lashes",
    "lash",
    "eyebrows",
    "brows",
];

/// An extra's word, as `board::HAIR_EXTRAS` lists it: "Bangs", "Hats",
/// "Hairclip".
fn extra_key(lower: &str) -> Option<&'static str> {
    let bare = lower.strip_prefix("hair").filter(|rest| !rest.is_empty()).unwrap_or(lower);
    let (one, other) = (bare.strip_suffix('s'), bare.strip_suffix("es"));
    let on = |word: &str| listed(word) & EXTRA != 0;
    if !(on(bare) || one.is_some_and(on) || other.is_some_and(on)) {
        return None;
    }
    HAIR_EXTRAS
        .iter()
        .copied()
        .find(|e| bare == *e || one == Some(*e) || other == Some(*e))
}

/// Whether an extra goes on with the card by itself (bangs).
pub fn extra_on(key: &str) -> bool {
    matches!(key, "bangs" | "fringe")
}

/// Whether an extra is also a card of its own, worn without the hair (a
/// hat, a crown, a clip; not bangs nor a hair tie).
pub fn extra_alone(key: &str) -> bool {
    !matches!(key, "bangs" | "fringe" | "tie")
}

/// A build's word, by family.
fn pair_word(lower: &str) -> Option<&'static str> {
    match lower {
        "rigged" | "unrigged" | "nonrigged" | "unrig" | "unrigg" | "nonrig" => Some("rig"),
        "mod" | "nomod" => Some("mod"),
        "scripted" | "unscripted" | "noscript" => Some("script"),
        _ => None,
    }
}

/// The mesh heads a skin or makeup layer is made for ("[Lelutka EvoX]",
/// "(Catwa)"): one of a pair of words, like a build.
const HEADS: &[&str] = &[
    "lelutka", "lelu", "lel", "evox", "evo", "genus", "catwa", "hdpro", "akeruka", "visage", "omega", "logo",
];

fn head_word(lower: &str) -> bool {
    HEADS.contains(&lower)
}

/// A pair's word that counts only as a part of its own: "(Full)", "(Open)".
fn lone_pair(lower: &str) -> Option<&'static str> {
    match lower {
        "full" | "empty" => Some("fill"),
        "open" | "closed" => Some("open"),
        "static" | "animated" => Some("move"),
        _ => None,
    }
}

/// Whether a row value is a build's word (Rigged, Non-Rigged, Mod…): such a
/// row picks itself.
pub fn build_value(text: &str) -> bool {
    let lower: String = text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    pair_word(&lower).is_some()
}

/// Whether a row value names a mesh head ("Lelutka EvoX", "Catwa").
pub fn head_value(text: &str) -> bool {
    let words = tokenize(text);
    let model = |lower: &str| matches!(lower, "slink" | "morph" | "morphtoon");
    !words.is_empty() && words.iter().all(|w| head_word(&w.lower) || model(&w.lower))
}

/// Whether a build's value is the one a card starts on when nothing else
/// says: rigged, modify, scripted.
pub fn build_default(text: &str) -> bool {
    let lower: String = text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    matches!(lower.as_str(), "rigged" | "mod" | "scripted")
}

fn resize_word(lower: &str) -> bool {
    matches!(lower, "resize" | "resizer" | "resizable" | "resized" | "resizing")
}

/// A body's shape written without a brand, that names no body ("petite"
/// on a hair, "plus1"): a further choice.
fn shapeish(lower: &str) -> bool {
    matches!(
        lower,
        "petite" | "curvy" | "busty" | "plus" | "regular" | "tall" | "short" | "slim" | "thick" | "thicc" | "flat" | "perky"
    ) || lower
        .strip_prefix("plus")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Words a body's name carries around it ("Maitreya Body", "for Legacy").
const BODY_FILLER: &[&str] = &["body", "bodies", "mesh", "meshbody", "for", "fit", "fits", "and", "only", "edition"];

/// One word of a part.
#[derive(Clone, Debug, Default)]
struct W {
    /// As written; a joined pair with what stood between ("Non-Rigged").
    text: String,
    /// Its letters and digits as written ("LPERKY", "VTech").
    word: String,
    /// Lower case; a joined pair's joined word ("nonrigged").
    lower: String,
    /// A run of + and -: "++", "-".
    sign: bool,
    /// "/", "+", "&" or "," stood before it: another body.
    alt: bool,
    /// That sign was a "+" ("Legacy+V-Tech").
    plus: bool,
    /// Written to the word before it ("LegacyPerky").
    glued: bool,
    /// What it says of a body, once `cook` has asked.
    atom: Option<Atom>,
    start: usize,
    end: usize,
}

/// Two words makers write apart for one.
const JOINS: &[(&str, &str, &str)] = &[
    ("non", "rigged", "nonrigged"),
    ("non", "rig", "nonrigged"),
    ("no", "rig", "nonrigged"),
    ("not", "rigged", "nonrigged"),
    ("un", "rigged", "unrigged"),
    ("no", "mod", "nomod"),
    ("non", "mod", "nomod"),
    ("no", "script", "noscript"),
    ("no", "scripts", "noscript"),
    ("non", "scripted", "unscripted"),
    ("v", "tech", "vtech"),
    ("juicy", "boobs", "juicyboobs"),
    ("juicy", "boob", "juicyboobs"),
    ("juicy", "rolls", "juicyrolls"),
    ("juicy", "roll", "juicyrolls"),
    ("waifu", "boobs", "waifu"),
    ("waifus", "boobs", "waifu"),
    ("perky", "boobs", "perky"),
    ("petite", "boobs", "petite"),
    ("flat", "chest", "flatchest"),
    ("flat", "boobs", "flatchest"),
    ("soft", "thighs", "softthighs"),
    ("soft", "thigh", "softthighs"),
    ("lara", "x", "larax"),
    ("maitreya", "x", "larax"),
    ("maitreya", "lara", "maitreya"),
    ("maitreya", "larax", "larax"),
    ("petite", "x", "petitex"),
    ("push", "up", "pushup"),
    ("nerido", "pushup", "nerido"),
    ("e", "body", "ebody"),
    ("e", "reborn", "reborn"),
    ("ebody", "reborn", "reborn"),
    ("gen", "x", "genx"),
    ("belleza", "genx", "genx"),
    ("inithium", "kupra", "kupra"),
    ("inithium", "kups", "kups"),
    ("inithium", "kario", "kario"),
    ("ml", "x", "mlx"),
    ("evo", "x", "evox"),
    ("hard", "pbr", "hardpbr"),
    ("soft", "pbr", "softpbr"),
    ("no", "pbr", "nopbr"),
    ("non", "pbr", "nopbr"),
    ("not", "pbr", "nopbr"),
    ("no", "feet", "nofeet"),
    ("hair", "pin", "hairpin"),
    ("hair", "pins", "hairpins"),
    ("x", "small", "xsmall"),
    ("xx", "small", "xxsmall"),
    ("x", "large", "xlarge"),
    ("xx", "large", "xxlarge"),
    ("extra", "small", "xsmall"),
    ("extra", "s", "xsmall"),
    ("extra", "large", "xlarge"),
    ("extra", "l", "xlarge"),
];

fn join(a: &str, b: &str) -> Option<&'static str> {
    if listed(a) & JOINED == 0 {
        return None;
    }
    JOINS.iter().find(|(x, y, _)| *x == a && *y == b).map(|(_, _, j)| *j)
}

/// The letters that stand for a body right before a dot and one of its
/// shapes ("L. BOMBSHELL", "m.petite"), or the Lara ("m.lara").
const LETTERS: &[(&str, &str)] = &[("lx", "larax"), ("l", "legacy"), ("m", "maitreya"), ("r", "reborn")];

/// The body's name a letter before a dot stands for, by the word behind it.
fn dotted(letter: &str, next: &str) -> Option<&'static str> {
    let body = LETTERS.iter().find(|(l, _)| *l == letter).map(|(_, body)| *body)?;
    if next == "lara" {
        return Some("lara");
    }
    fit::shape(next).map(|_| body)
}

/// What makers write onto a body's name without a space besides its shapes
/// ("LegacyF", "MaitreyaOG").
const GLUED: &[&str] = &["f", "m", "og", "female", "male", "evox", "reborn"];

/// Where a word parts into two makers wrote as one, and what the first of
/// them stands for: "LegacyF", "PerkyPetite", "LPerky", "LelutkaEvoX".
fn glued(lower: &str) -> Option<(usize, &'static str)> {
    const FIRST: &[&str] = &[
        "maitreya", "larax", "lara", "legacy", "reborn", "ebody", "kupra", "belleza", "slink", "lelutka", "perky",
    ];
    if lower.len() < 5 {
        return None;
    }
    let second = |rest: &str| fit::shape(rest).is_some() || GLUED.contains(&rest);
    if let Some(first) = FIRST
        .iter()
        .find(|first| lower.strip_prefix(**first).is_some_and(|rest| !rest.is_empty() && second(rest)))
    {
        return Some((first.len(), first));
    }
    LETTERS.iter().find_map(|(letter, body)| {
        let key = fit::shape(lower.strip_prefix(letter)?)?;
        let own = fit::shape_brand(key).or((key == "pushup").then_some(Brand::Legacy));
        let fits = *letter == "lx" || (key.len() > 4 && own == fit::body_word(body, false));
        fits.then_some((letter.len(), *body))
    })
}

/// The words and sign runs of a text. A "-" or "+" between two letters or
/// digits only joins them ("X-Ray", "Lara+V-Tech"), a "+" between two words
/// lists them ("Legacy + Perky"); elsewhere a run of them is a value
/// ("Boobs+", "Boobs -"). Dots between digits stay in the word ("1.7.1"),
/// as an apostrophe between letters does and a "%" behind a number. Names
/// makers write in two words become one (`JOINS`), two written as one are
/// parted (`glued`, "ArmLeft").
fn tokenize(text: &str) -> Vec<W> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<W> = Vec::new();
    let (mut alt, mut plus) = (false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let between = i > 0 && chars[i - 1].is_alphanumeric() && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
        if c.is_alphanumeric() {
            let start = i;
            while i < chars.len() {
                let d = chars[i];
                let inner = i > start && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
                let dot = d == '.' && inner && chars[i - 1].is_ascii_digit() && chars.get(i + 1).is_some_and(char::is_ascii_digit);
                let apostrophe = d == '\'' && inner && chars[i - 1].is_alphabetic();
                if d.is_alphanumeric() || dot || apostrophe {
                    i += 1;
                } else {
                    break;
                }
            }
            let word = i;
            let gap = usize::from(chars.get(i) == Some(&' '));
            if chars.get(i + gap) == Some(&'%') && chars[start..i].iter().all(char::is_ascii_digit) {
                i += gap + 1;
            }
            push_words(&mut out, &chars, start, word, alt, plus);
            // "40 %" is "40%"
            if i > word
                && let Some(last) = out.last_mut()
            {
                last.text.push('%');
                last.lower.push('%');
                last.end = i;
            }
            (alt, plus) = (false, false);
            continue;
        }
        if (c == '+' || c == '-') && !between {
            let start = i;
            while i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                i += 1;
            }
            // a "+" with a space and a word on both sides lists them
            let listed = i == start + 1
                && c == '+'
                && out.last().is_some_and(|w| !w.sign && w.end + 1 == start)
                && chars.get(i).is_some_and(|n| n.is_whitespace())
                && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
            if listed {
                (alt, plus) = (true, true);
                continue;
            }
            let run: String = chars[start..i].iter().collect();
            out.push(W {
                text: run.clone(),
                word: run.clone(),
                lower: run,
                sign: true,
                start,
                end: i,
                ..W::default()
            });
            continue;
        }
        if matches!(c, '/' | '+' | '&' | ',') {
            alt = true;
            plus |= c == '+';
        }
        i += 1;
    }
    out
}

/// Adds the word at `start..end` to the words before it: joined to the last
/// one, parted in two, or as it is (`tokenize`).
fn push_words(out: &mut Vec<W>, chars: &[char], start: usize, end: usize, alt: bool, plus: bool) {
    let mut text = String::with_capacity(end - start);
    text.extend(&chars[start..end]);
    let word = if text.bytes().all(|b| b.is_ascii_alphanumeric()) {
        text.clone()
    } else {
        text.chars().filter(|c| c.is_alphanumeric()).collect()
    };
    let low = if text.is_ascii() {
        text.to_ascii_lowercase()
    } else {
        text.to_lowercase()
    };
    let lower = fit::spelt(&low);
    let next = W {
        word,
        lower: lower.to_string(),
        text,
        sign: false,
        alt,
        plus,
        glued: false,
        atom: None,
        start,
        end,
    };
    if let Some(prev) = out.last_mut()
        && !alt
        && !prev.sign
    {
        if let Some(both) = join(&prev.lower, lower) {
            prev.text = chars[prev.start..end].iter().collect();
            prev.word.push_str(&next.word);
            prev.lower = both.to_string();
            prev.end = end;
            // "Quill Soft Thighs", "Belleza Gen X": two joins
            if out.len() >= 2 {
                let last = out.len() - 1;
                if !out[last].alt
                    && !out[last - 1].sign
                    && let Some(all) = join(&out[last - 1].lower, &out[last].lower)
                    && let Some(tail) = out.pop()
                    && let Some(head) = out.last_mut()
                {
                    head.text = chars[head.start..end].iter().collect();
                    head.word.push_str(&tail.word);
                    head.lower = all.to_string();
                    head.end = end;
                }
            }
            part_petite_x(out);
            return;
        }
        if start == prev.end + 1 || (start == prev.end + 2 && chars.get(prev.end + 1) == Some(&' ')) {
            // "L. PERKY", "L Perky"
            let dot = chars.get(prev.end) == Some(&'.') || (prev.lower == "l" && lower == "perky");
            if dot && let Some(body) = dotted(&prev.lower, lower) {
                prev.lower = body.to_string();
                prev.word = body.to_string();
                prev.text = String::new();
            }
        }
    }
    if let Some((at, first)) = glued(lower) {
        let own: String = next.text.chars().take(at).collect();
        out.push(W {
            // a letter for the body's name says nothing on a button
            text: if at <= 2 { String::new() } else { own.clone() },
            word: if at <= 2 { first.to_string() } else { own },
            lower: first.to_string(),
            end: start + at,
            ..next.clone()
        });
        let rest: String = next.text.chars().skip(at).collect();
        out.push(W {
            word: rest.clone(),
            lower: rest.to_lowercase(),
            text: rest,
            sign: false,
            alt: false,
            plus: false,
            glued: at > 2,
            atom: None,
            start: start + at,
            end,
        });
        return;
    }
    // "ArmLeft", "BootsRight"
    if let Some(side) = ["Left", "Right"].iter().find(|side| next.text.ends_with(**side))
        && let Some(own) = next.text.strip_suffix(*side)
        && own.len() >= 2
        && own.chars().skip(1).all(|c| c.is_ascii_lowercase())
        && own.starts_with(|c: char| c.is_ascii_alphabetic())
    {
        let at = own.len();
        let own = own.to_string();
        out.push(W {
            word: own.clone(),
            lower: own.to_lowercase(),
            text: own,
            end: start + at,
            ..next
        });
        out.push(W {
            word: (*side).to_string(),
            lower: side.to_lowercase(),
            text: (*side).to_string(),
            glued: true,
            start: start + at,
            end,
            ..W::default()
        });
        return;
    }
    let petite_x = matches!(next.lower.as_str(), "petitex" | "petitx");
    out.push(next);
    if petite_x {
        part_petite_x(out);
    }
}

/// The LaraX's petite shape, written "Petite X", "PetiteX" or "PetitX", as
/// its body and its shape.
fn part_petite_x(out: &mut Vec<W>) {
    let Some(last) = out.last_mut().filter(|w| matches!(w.lower.as_str(), "petitex" | "petitx")) else {
        return;
    };
    let petite = W {
        text: "Petite".into(),
        word: "Petite".into(),
        lower: "petite".into(),
        alt: false,
        plus: false,
        ..last.clone()
    };
    last.text = "LaraX".into();
    last.word = "LaraX".into();
    last.lower = fit::LARA_X.into();
    // "LaraX PetiteX" names its body twice
    if out.len() >= 2 && out[out.len() - 2].lower == fit::LARA_X && !out[out.len() - 1].alt {
        out.pop();
    }
    out.push(petite);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartKind {
    Plain,
    Bracket,
    /// Before the "/" in brackets: "[M/…]".
    Head,
    /// After the "/" in brackets: "[…/Boobs+]".
    Tail,
    /// The store's name ("Noor", "Tilo").
    Store,
}

struct Part {
    text: String,
    kind: PartKind,
    /// Behind a "," of the same brackets ("(Maitreya, Legacy)").
    listed: bool,
}

fn push_part(out: &mut Vec<Part>, text: &str, kind: PartKind) {
    let text = text.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';' | '*' | '|' | '/' | '~' | '•' | '_'));
    // a "-" before a number in brackets is its sign ("[-15]")
    let signed = kind == PartKind::Bracket
        && text
            .strip_prefix('-')
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    let text = if signed {
        text
    } else {
        text.trim_start_matches(|c: char| matches!(c, '-' | '–' | '—') || c.is_whitespace())
    };
    if text.chars().any(char::is_alphanumeric) {
        out.push(Part {
            text: text.to_string(),
            kind,
            listed: false,
        });
    }
}

fn closing(chars: &[char], open: usize) -> Option<usize> {
    let (o, c) = match *chars.get(open)? {
        '(' => ('(', ')'),
        '[' => ('[', ']'),
        '{' => ('{', '}'),
        _ => ('<', '>'),
    };
    let mut depth = 0usize;
    for (at, ch) in chars.iter().enumerate().skip(open) {
        if *ch == o {
            depth += 1;
        } else if *ch == c {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(at);
            }
        }
    }
    None
}

/// Splits a name into its parts (module comment).
fn split_parts(text: &str, mixed: bool, out: &mut Vec<Part>) {
    let chars: Vec<char> = text.chars().collect();
    let mut cur = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let space_before = i == 0 || chars[i - 1].is_whitespace();
        match c {
            '(' | '[' | '{' | '<' => {
                if let Some(end) = closing(&chars, i) {
                    push_part(out, &cur, PartKind::Plain);
                    cur.clear();
                    let inner: String = chars[i + 1..end].iter().collect();
                    bracket(&inner, mixed, out);
                    i = end + 1;
                    continue;
                }
                cur.push(c);
            }
            '~' | '|' | '•' => {
                push_part(out, &cur, PartKind::Plain);
                cur.clear();
            }
            ':' if chars.get(i + 1).is_none_or(|n| n.is_whitespace()) => {
                push_part(out, &cur, PartKind::Plain);
                cur.clear();
            }
            '/' => {
                let double = chars.get(i + 1) == Some(&'/');
                let step = if double { 2 } else { 1 };
                let space_after = chars.get(i + step).is_none_or(|n| n.is_whitespace());
                if double || space_before || space_after {
                    push_part(out, &cur, PartKind::Plain);
                    cur.clear();
                    i += step;
                    continue;
                }
                cur.push(c);
            }
            '-' | '–' | '—' => {
                let mut end = i;
                while end < chars.len() && matches!(chars[end], '-' | '–' | '—') {
                    end += 1;
                }
                if i > 0 && space_before && chars.get(end).is_some_and(|n| n.is_whitespace()) {
                    push_part(out, &cur, PartKind::Plain);
                    cur.clear();
                } else {
                    cur.extend(&chars[i..end]);
                }
                i = end;
                continue;
            }
            _ => cur.push(c),
        }
        i += 1;
    }
    push_part(out, &cur, PartKind::Plain);
}

/// The parts of one pair of brackets: several when commas list them
/// ("(Maitreya, Legacy)"); a size and further parts at "/" ("[M/Boobs+]"),
/// unless the "/" lists bodies ("(Legacy/LPerky)") or sizes ("[S/M]") or is
/// short for "with" ("(w/ Bow)", "(w/o Bow)").
fn bracket(inner: &str, mixed: bool, out: &mut Vec<Part>) {
    for (at, sub) in inner.split(',').enumerate() {
        let sub = sub.trim();
        let from = out.len();
        let short = [("w/o", "without"), ("W/O", "Without"), ("w/", "with"), ("W/", "With")];
        let long = short
            .iter()
            .find_map(|(own, long)| sub.strip_prefix(own).map(|rest| format!("{long} {}", rest.trim_start())));
        let sub = long.as_deref().unwrap_or(sub);
        let sizes = || tokenize(sub).iter().all(|w| is_size(&w.lower));
        if sub.contains('/') && !names_body(sub, mixed) && !sizes() {
            let mut pieces = sub.split('/');
            if let Some(head) = pieces.next() {
                push_part(out, head, PartKind::Head);
            }
            for tail in pieces {
                push_part(out, tail, PartKind::Tail);
            }
        } else if sub.contains(" - ") || sub.contains('~') || sub.contains('|') {
            let mut inside: Vec<Part> = Vec::new();
            split_parts(sub, mixed, &mut inside);
            for p in inside {
                let kind = if p.kind == PartKind::Plain { PartKind::Bracket } else { p.kind };
                out.push(Part { kind, ..p });
            }
        } else {
            push_part(out, sub, PartKind::Bracket);
        }
        if at > 0
            && let Some(first) = out.get_mut(from)
        {
            first.listed = true;
        }
    }
}

/// What one word says of a body (`atom`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Atom {
    /// A body by its maker's or its own name: "Legacy", "LEG", "LaraX" (a
    /// shape of the Maitreya, `fit::LARA_X`).
    Body(Brand, &'static str),
    /// A body whose name is also a woman's or a plain word: "Hourglass",
    /// "Freya".
    Model(Brand, &'static str),
    /// A shape, whose brand another word may give: "Perky", "Flat Chest".
    Shape(&'static str),
}

fn atom(w: &W, mixed: bool) -> Option<Atom> {
    if w.sign || w.word.is_empty() {
        return None;
    }
    let lower = w.lower.trim_end_matches(|c: char| c.is_ascii_digit());
    if lower == fit::LARA_X {
        return Some(Atom::Body(Brand::Maitreya, fit::LARA_X));
    }
    if lower == "flatchest" {
        return Some(Atom::Shape("flat"));
    }
    // a row of its own (`thighs`), beside every shape
    if lower == "softthighs" {
        return None;
    }
    if let Some(key) = fit::shape(lower) {
        return Some(Atom::Shape(key));
    }
    if let Some((brand, key)) = fit::model(lower)
        && (lower != "hg" || mixed && w.word == "HG")
    {
        return Some(Atom::Model(brand, key));
    }
    if w.word == "eB" {
        return Some(Atom::Body(Brand::Reborn, ""));
    }
    fit::brand_word(lower, &w.word, mixed)
        .map(|brand| Atom::Body(brand, ""))
        .or_else(|| match (fit::code_word(&w.word)?, lower) {
            (brand, "lx" | "mlx") => Some(Atom::Body(brand, fit::LARA_X)),
            (brand, _) => Some(Atom::Body(brand, "")),
        })
}

/// Whether a word is a code that names a body only among body words ("MT",
/// "eB", `fit::code_word`): `cluster` asks where it stands.
fn coded(w: &W) -> bool {
    w.word == "eB" || fit::code_word(&w.word).is_some()
}

/// Whether a word names a body wherever it stands: a maker's name, not a
/// shape nor a plain word.
fn names_brand(w: &W, mixed: bool) -> bool {
    matches!(atom(w, mixed), Some(Atom::Body(..)))
}

/// A shape's word nobody uses for anything else: it names its body even
/// without the maker's name. The others ("Petite", "Flat", "Juicy",
/// "Mounds") do so only alone in their part.
fn own_shape(key: &str) -> bool {
    matches!(
        key,
        "perky" | "bombshell" | "nerido" | "waifu" | "vtech" | "juicyboob" | "juicyroll" | "kups"
    )
}

/// Whether a text only names bodies ("Legacy/LPerky", "Lara 5.3",
/// "Maitreya Body").
fn names_body(text: &str, mixed: bool) -> bool {
    let mut any = false;
    for w in tokenize(text).iter().filter(|w| !w.sign) {
        match atom(w, mixed) {
            Some(Atom::Body(..)) => any = true,
            Some(Atom::Shape(key)) => any |= own_shape(key),
            Some(Atom::Model(brand, _)) => any |= brand == Brand::Slink,
            None if body_filler(w) || (any && w.alt && w.lower == "p") => {}
            None => return false,
        }
    }
    any
}

/// A word that may stand beside a body's name without being the product's.
fn body_filler(w: &W) -> bool {
    let l = w.lower.as_str();
    BODY_FILLER.contains(&l) || FOR_WOMEN.contains(&l) || FOR_MEN.contains(&l) || is_release(l) || is_number(l) || l == "or"
}

/// Whether a word can label a row: a plain word of three letters or more
/// that is no colour, piece, extra, size, body, pair word or noise ("Size",
/// "Bulge", "Head", "Boobs", "Style", "Cup").
fn label_word(w: &W) -> bool {
    let l = w.lower.as_str();
    !w.sign
        && l.chars().count() >= 3
        && l.chars().all(char::is_alphabetic)
        && !NOT_LABELS.contains(&l)
        && !STOP.contains(&l)
        && !colour(l)
        && !hair_word(l)
        && extra_key(l).is_none()
        && !piece(l)
        && !is_size(l)
        && pair_word(l).is_none()
        && lone_pair(l).is_none()
        && !MAKEUP.contains(&l)
        && !resize_word(l)
        && !head_word(l)
        && w.atom.is_none()
}

/// A word a size or a number beside it measures, or whose styles are
/// counted ("Size 2", "S Head", "Bulge M", "Option A"): it labels a row
/// wherever it stands. Behind any other word a size or a number is a value
/// of its own, and the word stays in the name ("Tree 1").
const MEASURES: &[&str] = &[
    "size", "head", "bulge", "butt", "ass", "hip", "hips", "belly", "waist", "thigh", "thighs", "cup", "length", "height", "style", "type",
    "option",
];

fn measure(lower: &str) -> bool {
    MEASURES.contains(&lower) || CHEST.contains(&lower)
}

/// A short value after a label: a number, a letter, a size.
fn value_word(w: &W) -> bool {
    !w.sign && (is_number(&w.lower) || is_letter(&w.lower) || is_size(&w.lower))
}

/// A word that can only be a product's name, not a value or a body.
fn distinctive(w: &W) -> bool {
    let l = w.lower.as_str();
    !w.sign
        && l.chars().count() >= 3
        && l.chars().all(char::is_alphabetic)
        && !STOP.contains(&l)
        && !noise_word(l)
        && !colour(l)
        && !is_size(l)
        && !piece(l)
        && !hair_word(l)
        && extra_key(l).is_none()
        && !matches!(l, "hud" | "huds" | "alpha" | "alphas")
        && !matches!(w.atom, Some(Atom::Body(..) | Atom::Shape(_)))
}

/// The sign run right after word `at` ("Boobs+", "Boobs ++"); a "-" with a
/// word behind it only parts the two ("Cup- Rose").
fn sign_after(words: &[W], at: usize) -> Option<&W> {
    words
        .get(at + 1)
        .filter(|w| w.sign && (w.text.contains('+') || words.len() == at + 2))
}

/// The role of each word of a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Key,
    Value(usize),
    Body,
    Extra,
    Hud,
    Alpha,
    Noise,
}

/// One part of a name as it is read: its words and what each one is.
struct Cooked {
    kind: PartKind,
    text: String,
    words: Vec<W>,
    roles: Vec<Role>,
    listed: bool,
}

impl Cooked {
    /// The words nothing has read yet: the product's name so far.
    fn free(&self) -> Vec<usize> {
        (0..self.words.len()).filter(|i| self.roles[*i] == Role::Key).collect()
    }

    fn lower(&self, at: usize) -> &str {
        self.words.get(at).map_or("", |w| w.lower.as_str())
    }

    fn is_free(&self, at: usize) -> bool {
        self.roles.get(at) == Some(&Role::Key)
    }

    /// Whether no word of the name stands behind `at` in the part.
    fn closes(&self, at: usize) -> bool {
        !(at + 1..self.words.len()).any(|i| self.is_free(i))
    }

    /// Whether only sizes, letters or numbers stand behind `at` in the part.
    fn ends(&self, at: usize) -> bool {
        !(at + 1..self.words.len()).any(|i| self.is_free(i) && !value_word(&self.words[i]))
    }

    /// The word at `at` is the only one left.
    fn alone(&self, at: usize) -> bool {
        self.closes(at) && self.opens(at)
    }

    /// `ends`, but a demo's own word and further body words may stand behind
    /// too: "_MT_DEMO", "(eB. Reborn)".
    fn ends_bodies(&self, at: usize) -> bool {
        let passed = |w: &W| value_word(w) || w.atom.is_some() || matches!(w.lower.as_str(), "demo" | "demos");
        !(at + 1..self.words.len()).any(|i| self.is_free(i) && !passed(&self.words[i]))
    }

    /// Whether no word of the name stands before `at` in the part.
    fn opens(&self, at: usize) -> bool {
        !(0..at).any(|i| self.is_free(i))
    }

    fn give(&mut self, at: impl IntoIterator<Item = usize>, role: Role) {
        for i in at {
            if let Some(own) = self.roles.get_mut(i) {
                *own = role;
            }
        }
    }

    fn joined(&self, at: &[usize]) -> String {
        at.iter().map(|i| self.words[*i].text.as_str()).collect::<Vec<_>>().join(" ")
    }

    fn lowers(&self, at: &[usize]) -> Vec<String> {
        at.iter().map(|i| self.words[*i].lower.clone()).collect()
    }
}

/// Reads the words `at` of a part as one value.
fn take(r: &mut Reading, part: &mut Cooked, at: &[usize], key: Key, text: String, label: &str) {
    let words = part.lowers(at);
    let role = add_value(r, key, text, label.into(), Form::Lone, false, words);
    part.give(at.iter().copied(), role);
}

fn add_value(r: &mut Reading, key: Key, text: String, label: String, form: Form, left: bool, words: Vec<String>) -> Role {
    r.values.push(Value {
        key,
        text,
        label,
        form,
        left,
        words,
    });
    Role::Value(r.values.len() - 1)
}

/// What the whole name says that a part alone does not.
struct Context {
    /// The name of a body's or a size's own folder (`read_marker`).
    marker: bool,
    /// A hair: a shape alone is the chest it is cut for, not a body.
    hair: bool,
    /// Whether it is worn on a foot; `None` when no piece is named.
    foot: Option<bool>,
    /// Lashes: a top and a bottom one are worn together.
    lashes: bool,
    /// The name has one part only.
    single: bool,
    /// It names a piece nobody cuts for a body (`UNCUT`) or makeup.
    uncut: bool,
    /// It names a garment or a jewel (`piece`).
    piece: bool,
    /// It names something held in one hand besides a cup: "Coffee Cup".
    held: bool,
}

/// Words behind a body's name that say it is the woman's or the plain body
/// ("Legacy (f)", "Maitreya OG").
const FOR_WOMEN: &[&str] = &["f", "female", "og", "original", "regular", "women", "womens"];
const FOR_MEN: &[&str] = &["m", "male", "men", "mens"];

/// Pieces nobody cuts for a body, besides hair and its extras: before one of
/// them the name of a body is what the thing is called ("Lara Earrings").
const UNCUT: &[&str] = &[
    "necklace",
    "earring",
    "earrings",
    "ring",
    "rings",
    "glasses",
    "sunglasses",
    "mask",
    "lash",
    "lashes",
    "eyelashes",
    "brow",
    "brows",
    "eyebrows",
    "freckles",
    "ears",
    "piercing",
    "wig",
];

/// A run of body words in a part (`cluster`).
struct Cluster {
    part: usize,
    from: usize,
    /// Behind its last word.
    to: usize,
    bodies: Vec<BodyName>,
    /// It names a maker or a body, not only a shape.
    body: bool,
    /// It begins with "Regular" or "Original": the plain body goes with the
    /// shapes behind it ("(Regular+Perky)").
    plain: bool,
}

/// A body by one word. A short code and a letter are shown as the body's
/// name.
fn body_name(brand: Brand, base: &str, w: &W) -> BodyName {
    let short = w.text.is_empty() || w.word.chars().count() <= 4 && w.word.chars().all(char::is_uppercase);
    let text = if short { brand.name().to_string() } else { w.text.clone() };
    BodyName {
        brand: Some(brand),
        shape: base.to_string(),
        text: text.clone(),
        brand_text: text,
        letter: w.word == "LG",
        ..BodyName::default()
    }
}

/// A shape alone, with the body it means.
fn shape_name(brand: Option<Brand>, key: &str, w: &W) -> BodyName {
    BodyName {
        brand,
        shape: key.to_string(),
        text: w.text.clone(),
        brand_text: brand.map(|b| b.name().to_string()).unwrap_or_default(),
        shape_text: w.text.clone(),
        ..BodyName::default()
    }
}

/// The shapes more than one body has: behind another body's name they are
/// that body's.
fn shared_shape(key: &str) -> bool {
    matches!(key, "petite" | "flat" | "vtech" | "pushup" | "curvy" | "busty" | "thicc")
}

/// Adds the shape `key` to a body: "Legacy" becomes "Legacy Perky", "LaraX"
/// the "LaraX Petite"; petite goes on another shape ("Perky Petite").
/// `false`: the body has a shape already, this is another version.
fn with_shape(body: &mut BodyName, key: &str, w: &W) -> bool {
    let shape = match body.shape.as_str() {
        "" => key.to_string(),
        fit::LARA_X if shared_shape(key) => format!("{}{key}", fit::LARA_X),
        fit::LARA_X | fit::MALE => return false,
        _ if key == "petite" => key.to_string(),
        _ => return false,
    };
    let glue = if w.glued { "" } else { " " };
    body.shape = shape;
    body.text = format!("{}{glue}{}", body.text, w.text);
    body.shape_text = if body.shape_text.is_empty() {
        w.text.clone()
    } else {
        format!("{}{glue}{}", body.shape_text, w.text)
    };
    true
}

/// Gives a shape written before its body the body: "Petite Lara", "Perky
/// Legacy". `false`: the shape is no shape of that body.
fn with_brand(shape: &mut BodyName, brand: Brand, base: &str, w: &W) -> bool {
    if !(shared_shape(&shape.shape) || shape.brand == Some(brand)) || (shape.shape == "vtech" && base == fit::LARA_X) {
        return false;
    }
    let own = body_name(brand, base, w);
    shape.brand = Some(brand);
    shape.shape = format!("{base}{}", shape.shape);
    shape.text = format!("{} {}", own.text, shape.shape_text);
    shape.brand_text = own.brand_text;
    true
}

/// The run of body words that starts at word `from` of a part, if one does:
/// a body and the shape behind or before it ("Legacy Perky", "Petite
/// Lara"), the bodies a sign or a word lists ("Lara/Petite", "Legacy or
/// Reborn"; "+V-Tech" is that chest on the body before it), whom it is cut
/// for ("Legacy F" is the plain body, "Legacy M" the man's).
fn cluster(part: &Cooked, at: usize, from: usize, cx: &Context) -> Option<Cluster> {
    let mut out = Cluster {
        part: at,
        from,
        to: from,
        bodies: Vec::new(),
        body: false,
        plain: false,
    };
    // the last entry is a shape nothing stood before
    let mut lone = false;
    let mut alt = false;
    let mut k = from;
    while let Some(w) = part.words.get(k) {
        match part.roles[k] {
            Role::Key if !w.sign => {}
            // a version number or a pack's word inside it
            Role::Noise if !w.sign && !out.bodies.is_empty() => {
                k += 1;
                continue;
            }
            _ => break,
        }
        alt |= w.alt;
        let joined = !alt;
        match w.atom {
            Some(Atom::Body(brand, base)) => {
                // "LG" is also a size, "EB" also an initial
                if matches!(w.word.as_str(), "LG" | "EB") && !(part.ends(k) && (k > 0 || at > 0 || cx.marker)) {
                    break;
                }
                // "Rocky MT Skybox": a code only where bodies are listed
                if coded(w) && !(part.ends_bodies(k) && (k > 0 || at > 0) && (part.opens(k) || !out.bodies.is_empty())) {
                    break;
                }
                let led = joined && lone && out.bodies.last_mut().is_some_and(|last| with_brand(last, brand, base, w));
                if !led {
                    // "Maitreya LaraX": the maker, then its body
                    let maker = |b: &BodyName| joined && b.brand == Some(brand) && b.shape.is_empty();
                    if out.bodies.last().is_some_and(maker) {
                        out.bodies.pop();
                    }
                    out.bodies.push(body_name(brand, base, w));
                }
                out.body = true;
                lone = false;
            }
            Some(Atom::Model(brand, key)) => match out.bodies.last_mut() {
                Some(last) if joined && last.brand == Some(brand) && (last.shape.is_empty() || last.shape == "physique") => {
                    last.shape = key.to_string();
                    last.shape_text = w.text.clone();
                    last.text = format!("{} {}", last.brand_text, w.text);
                }
                Some(_) if out.body => {
                    let mut own = shape_name(Some(brand), key, w);
                    if key.is_empty() {
                        own.shape_text.clear();
                    }
                    out.bodies.push(own);
                }
                // "M Jake", "F Freya": whose body it is before its name
                None if (part.opens(k) || for_one(part, k)) && part.ends_bodies(k) && model_alone(part, at, brand, cx) => {
                    let mut own = shape_name(Some(brand), key, w);
                    if key.is_empty() {
                        own.shape_text.clear();
                    }
                    out.bodies.push(own);
                    out.body = true;
                }
                _ => break,
            },
            // "Sandals (Legacy Flat)": the height of the foot
            Some(Atom::Shape("flat")) if w.lower == "flat" && cx.foot == Some(true) => break,
            Some(Atom::Shape(key)) => {
                let sum = w.plus && key == "vtech";
                let attached = (joined || sum) && out.bodies.last_mut().is_some_and(|last| with_shape(last, key, w));
                if !attached {
                    let last = out.bodies.last();
                    let brand = last
                        .filter(|_| joined || shared_shape(key))
                        .and_then(|b| b.brand)
                        .or_else(|| fit::shape_brand(key));
                    let base = last.filter(|b| b.shape.starts_with(fit::LARA_X) && shared_shape(key));
                    let mut own = shape_name(brand, key, w);
                    if base.is_some() {
                        own.shape = format!("{}{key}", fit::LARA_X);
                    }
                    lone = last.is_none();
                    out.bodies.push(own);
                }
            }
            None => {
                let l = w.lower.as_str();
                let next = part.words.get(k + 1).filter(|_| part.is_free(k + 1));
                if out.bodies.is_empty() {
                    // "(Regular+Perky)"
                    if k == from
                        && matches!(l, "regular" | "original")
                        && next.is_some_and(|n| n.alt && matches!(n.atom, Some(Atom::Shape(_))))
                    {
                        out.plain = true;
                        k += 1;
                        continue;
                    }
                    return None;
                }
                let lists = matches!(l, "and" | "or") && next.is_some_and(|n| n.atom.is_some());
                if lists {
                    alt = true;
                    k += 1;
                    continue;
                }
                let sized = next.is_some_and(|n| n.alt && is_size(&n.lower));
                let shape = match l {
                    "p" if w.alt => match out.bodies.last().and_then(|b| b.brand) {
                        Some(Brand::Legacy) => Some("perky"),
                        Some(Brand::Maitreya) => Some("petite"),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(key) = shape {
                    let brand = out.bodies.last().and_then(|b| b.brand);
                    out.bodies.push(shape_name(brand, key, w));
                } else if !w.alt && out.bodies.last().is_some_and(|b| b.brand == Some(Brand::GenX)) && l == fit::CLASSIC {
                    // the Gen.X that is not the Curvy
                    if let Some(body) = out.bodies.last_mut() {
                        with_shape(body, l, w);
                    }
                } else if !w.alt && matches!(l, "fit" | "flex") && out.bodies.last().is_some_and(|b| b.brand == Some(Brand::Kario)) {
                    // the Kario's own shapes, beside its Flat
                    if let Some(body) = out.bodies.last_mut() {
                        with_shape(body, l, w);
                    }
                } else if w.alt || sized || !for_whom(out.bodies.last_mut(), w) {
                    break;
                }
            }
        }
        alt = false;
        k += 1;
        out.to = k;
    }
    (!out.bodies.is_empty()).then_some(out)
}

/// Whether a body's name that is also a plain word names the body when it is
/// alone in its part: not as the first part, where a store may be called so
/// ("Prima - Vela Dress"), unless it is only Slink's.
fn model_alone(part: &Cooked, at: usize, brand: Brand, cx: &Context) -> bool {
    at > 0 || cx.marker || (brand == Brand::Slink && part.kind == PartKind::Bracket)
}

/// Reads the word behind a body that says whom it is cut for: "F", "OG" are
/// the plain body, "M" and "Male" the man's. `false`: it says no such
/// thing. A number behind the Lara is its release ("Lara 5").
fn for_whom(body: Option<&mut BodyName>, w: &W) -> bool {
    let Some(body) = body else {
        return false;
    };
    let l = w.lower.as_str();
    if FOR_WOMEN.contains(&l) {
        body.female |= !matches!(l, "og" | "original" | "regular");
        return true;
    }
    if FOR_MEN.contains(&l) && body.shape.is_empty() && body.brand.is_some_and(Brand::for_men) {
        body.shape = fit::MALE.into();
        body.shape_text = w.text.clone();
        body.text = format!("{} {}", body.text, w.text);
        body.letter = l == "m";
        return true;
    }
    is_number(l) && body.brand == Some(Brand::Maitreya)
}

/// Whether the one word before this one in its part says whose body it is:
/// "F", "Male".
fn for_one(part: &Cooked, at: usize) -> bool {
    at == 1 && part.is_free(0) && (FOR_MEN.contains(&part.lower(0)) || matches!(part.lower(0), "f" | "female" | "women" | "womens"))
}

/// Whether a shape alone names its body where it stands: it ends its part,
/// and is either a word for nothing else or alone in it.
fn shape_stands(part: &Cooked, c: &Cluster, cx: &Context) -> bool {
    if cx.hair || !part.ends(c.to - 1) {
        return false;
    }
    let word = part.lower(c.from);
    let whole = part.opens(c.from);
    let apart = whole && (c.part > 0 || cx.marker || cx.single);
    c.bodies.iter().any(|b| match b.shape.as_str() {
        "juicyboob" if word == "juicy" => apart && !cx.uncut,
        key if own_shape(key) => whole || !cx.uncut,
        "petite" => apart || (!whole && !cx.uncut),
        "flat" => word == "flatchest",
        "mound" | "teacup" => apart,
        "pushup" => apart && part.kind == PartKind::Bracket,
        _ => false,
    })
}

/// Reads the bodies a name says it fits (`Reading::bodies`) and takes their
/// words out of the name. The last run of them counts, with the others that
/// are alone in their part or name the same maker at its end: one before it
/// that other words follow belongs to the product ("Legacy Bomber -
/// Maitreya").
fn bodies(r: &mut Reading, parts: &mut [Cooked], cx: &Context) {
    let mut found: Vec<Cluster> = Vec::new();
    let mut cut = false;
    for (at, part) in parts.iter().enumerate() {
        if part.kind == PartKind::Store {
            continue;
        }
        let mut k = 0;
        while k < part.words.len() {
            if part.is_free(k)
                && let Some(c) = cluster(part, at, k, cx)
            {
                k = c.to;
                let called = c.body && !cut && c.bodies.iter().all(|b| b.shape.is_empty()) && called_so(part, c.to);
                if (c.body && !called) || (!c.body && shape_stands(part, &c, cx)) {
                    found.push(c);
                }
                continue;
            }
            cut |= part.is_free(k) && (piece(part.lower(k)) || HELD.contains(&part.lower(k)));
            k += 1;
        }
    }
    let Some(main) = found.iter().rposition(|c| c.body).or_else(|| found.len().checked_sub(1)) else {
        return;
    };
    let brands: Vec<Option<Brand>> = found[main].bodies.iter().map(|b| b.brand).collect();
    let whole = |c: &Cluster| parts[c.part].ends(c.to - 1) && parts[c.part].opens(c.from);
    let kept: Vec<usize> = (0..found.len())
        .filter(|i| {
            let c = &found[*i];
            let same = || c.bodies.iter().all(|b| brands.contains(&b.brand)) && parts[c.part].ends(c.to - 1);
            *i == main || !c.body || whole(c) || same()
        })
        .collect();
    let mut list: Vec<BodyName> = Vec::new();
    let mut lone = false;
    let mut ends: Option<usize> = None;
    for (i, mut c) in found.into_iter().enumerate() {
        if !kept.contains(&i) {
            continue;
        }
        let part = &mut parts[c.part];
        let listed = part.listed;
        let first = part.words[c.from].clone();
        r.body_near |= c.body && !part.opens(c.from);
        if c.body {
            sculpted(part, &mut c, cx);
            let mut own = std::mem::take(&mut c.bodies).into_iter();
            if let Some(head) = own.next() {
                // a shape in a part before its body: "Perky (Legacy)"
                let led = lone
                    && !listed
                    && head.shape.is_empty()
                    && head
                        .brand
                        .is_some_and(|b| list.last_mut().is_some_and(|last| with_brand(last, b, "", &worded(&head))));
                if !led {
                    // the maker, then its body: "Belleza - Freya"
                    if !listed && list.last().is_some_and(|last| last.brand == head.brand && last.shape.is_empty()) {
                        list.pop();
                    }
                    list.push(head);
                }
            }
            list.extend(own);
            lone = false;
        } else if c.plain {
            let brand = list.last().and_then(|b| b.brand);
            list.extend(c.bodies.drain(..).map(|b| BodyName {
                brand: brand.or(b.brand),
                ..b
            }));
        } else {
            for shape in c.bodies.drain(..) {
                let word = W {
                    text: shape.shape_text.clone(),
                    glued: false,
                    ..first.clone()
                };
                let attached = !listed && list.len() == 1 && !lone && with_shape(&mut list[0], &shape.shape, &word);
                if attached {
                    continue;
                }
                let brand = list
                    .last()
                    .filter(|_| shared_shape(&shape.shape))
                    .and_then(|b| b.brand)
                    .or(shape.brand);
                lone = list.is_empty();
                list.push(BodyName { brand, ..shape });
            }
        }
        beside_body(part, &mut c);
        let own: Vec<usize> = (c.from..c.to).filter(|i| part.is_free(*i)).collect();
        part.give(own, Role::Body);
        ends = part.closes(c.to.saturating_sub(1)).then_some(c.part);
    }
    // "(Legacy) (f)", "Legacy - M": in a part of its own right behind it
    if let Some(at) = ends
        && let Some(part) = parts.get_mut(at + 1)
        && let [i] = part.free()[..]
        && part.words.iter().all(|w| !w.sign)
        && !is_number(part.lower(i))
    {
        let w = part.words[i].clone();
        if for_whom(list.last_mut(), &w) {
            part.give([i], Role::Body);
        }
    }
    let mut seen: Vec<(Option<Brand>, String)> = Vec::new();
    list.retain(|b| {
        let own = (b.brand, b.shape.clone());
        let new = !seen.contains(&own);
        if new {
            seen.push(own);
        }
        new
    });
    r.bodies = list;
}

/// A body's name as the word it was read from.
fn worded(body: &BodyName) -> W {
    W {
        text: body.text.clone(),
        word: body.text.clone(),
        lower: body.text.to_lowercase(),
        ..W::default()
    }
}

/// Whether the words behind a body in its part name a piece nobody cuts for
/// a body, which is called so ("Tilda Lara Hair", "Legacy Ring").
fn called_so(part: &Cooked, to: usize) -> bool {
    let uncut = |l: &str| listed(l) & (WHOLE | ON_FACE) != 0 || hair_word(l) || extra_key(l).is_some();
    (to..part.words.len())
        .take_while(|i| part.is_free(*i))
        .any(|i| uncut(part.lower(i)))
}

/// In brackets, the plain words beside a body's name are its shape:
/// "(Reborn Sculpted)".
fn sculpted(part: &mut Cooked, c: &mut Cluster, cx: &Context) {
    let [body] = &mut c.bodies[..] else {
        return;
    };
    if part.kind != PartKind::Bracket || !body.shape.is_empty() {
        return;
    }
    let rest: Vec<usize> = part.free().into_iter().filter(|i| !(c.from..c.to).contains(i)).collect();
    let shapes = rest.iter().all(|i| {
        let l = part.lower(*i);
        l.chars().all(char::is_alphabetic)
            && !part.words[*i].alt
            && l != "softthighs"
            && !measure(l)
            && !colour(l)
            && !is_size(l)
            && !is_letter(l)
            && pair_word(l).is_none()
            && lone_pair(l).is_none()
            && extra_key(l).is_none()
            && !hair_word(l)
            && !piece(l)
            && !NOT_LABELS.contains(&l)
            && !STOP.contains(&l)
            && !BODY_FILLER.contains(&l)
            && !matches!(l, "left" | "right")
            && !(FEET.contains(&l) && cx.foot != Some(false))
    });
    if rest.is_empty() || !shapes {
        return;
    }
    let text = part.joined(&rest);
    body.shape = fit::shape_key(&text);
    body.text = format!("{} {}", body.text, text);
    body.shape_text = text;
    part.give(rest, Role::Body);
}

/// Takes the words around a body that only introduce it: "for Legacy",
/// "Maitreya Mesh Body", "Legacy only".
fn beside_body(part: &mut Cooked, c: &mut Cluster) {
    let behind: Vec<usize> = (c.to..part.words.len()).filter(|i| part.is_free(*i)).collect();
    if !behind.is_empty() && behind.iter().all(|i| BODY_FILLER.contains(&part.lower(*i))) {
        part.give(behind, Role::Body);
    }
    while c.from > 0 && part.is_free(c.from - 1) && matches!(part.lower(c.from - 1), "for" | "fits" | "fit" | "fitted" | "mesh") {
        c.from -= 1;
    }
}

/// How a layer or a skin is lit: "PBR", "Hard PBR". "(NO PBR)", "Legacy
/// Material" and "[BP]" are the plain look, as is the "+Legacy" of
/// "PBR+Legacy", which has both. "FB" (full bright) counts in a part of
/// its own only.
fn look(r: &mut Reading, part: &mut Cooked) {
    let material = |l: &str| matches!(l, "material" | "materials");
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        let shown = match part.lower(i) {
            "pbr" => "PBR",
            "hardpbr" => "Hard PBR",
            "softpbr" => "Soft PBR",
            "fb" if part.alone(i) => "FB",
            "nopbr" => {
                part.give([i], Role::Noise);
                continue;
            }
            "bp" if part.alone(i) => {
                part.give([i], Role::Noise);
                continue;
            }
            "legacy" if material(part.lower(i + 1)) => {
                part.give([i, i + 1], Role::Noise);
                continue;
            }
            _ => continue,
        };
        take(r, part, &[i], Key::Named(LOOK), shown.into(), LOOK);
        let mut next = i + 1;
        if part.words.get(next).is_some_and(|w| w.alt && w.lower == "legacy") {
            part.give([next], Role::Noise);
            next += 1;
        }
        if material(part.lower(next)) {
            part.give([next], Role::Noise);
        }
    }
}

/// How strong a layer is: "40%".
fn strength(r: &mut Reading, part: &mut Cooked) {
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        if part.lower(i).ends_with('%') {
            let text = part.words[i].text.clone();
            take(r, part, &[i], Key::Named(STRENGTH), text, STRENGTH);
        }
    }
}

/// Soft thighs, with the words between them and the body before them: the
/// add-on's maker ("Legacy Nova Soft Thighs").
fn thighs(r: &mut Reading, part: &mut Cooked) {
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        if part.lower(i) == "softthighs" {
            let mut from = i;
            while from > 0 && part.is_free(from - 1) {
                from -= 1;
            }
            let from = if from > 0 && part.roles[from - 1] == Role::Body { from } else { i };
            let own: Vec<usize> = (from..=i).collect();
            take(r, part, &own, Key::Named(THIGHS), "Soft".into(), THIGHS);
        }
    }
}

/// The mesh head a layer or a jewel is made for: "[Lelutka EvoX]",
/// "HDPRO F", "(Genus)"; heads a name lists are one value.
fn heads(r: &mut Reading, part: &mut Cooked) {
    let mut i = 0;
    while i < part.words.len() {
        let at = i;
        i += 1;
        if !part.is_free(at) {
            continue;
        }
        let next = part.lower(at + 1).to_string();
        let before_hud = matches!(next.as_str(), "hud" | "huds" | "applier" | "appliers" | "installer");
        let (shown, words) = match part.lower(at) {
            "lelutka" | "lelu" | "lel" => match next.as_str() {
                "evox" | "evo" | "evolution" => ("Lelutka EvoX", 2),
                _ => ("Lelutka", 1),
            },
            "evox" => ("Lelutka EvoX", 1),
            "evo" if part.alone(at) => ("Lelutka EvoX", 1),
            "catwa" if next == "hdpro" => ("Catwa HDPRO", 2),
            "catwa" => ("Catwa", 1),
            "hdpro" => ("Catwa HDPRO", if next == "catwa" { 2 } else { 1 }),
            // elsewhere they are in the names of products
            "genus" if next == "morph" && part.kind == PartKind::Bracket => ("Genus Morph", 2),
            "genus" if next == "morphtoon" && part.kind == PartKind::Bracket => ("Genus Morphtoon", 2),
            "genus" => ("Genus", 1),
            "sluv" => ("SL UV", 1),
            "sl" if next == "uv" => ("SL UV", 2),
            "slink" if next == "visage" => ("Slink Visage", 2),
            "omega" if part.alone(at) || before_hud => ("Omega", 1),
            "logo" if part.alone(at) || before_hud => ("Logo", 1),
            "akeruka" if part.alone(at) || before_hud => ("Akeruka", 1),
            _ => continue,
        };
        let own: Vec<usize> = (at..at + words).collect();
        i = at + words;
        if let Some((v, value)) = r.values.iter_mut().enumerate().find(|(_, v)| v.key == Key::Pair("head")) {
            if !value.text.split(" / ").any(|t| t == shown) {
                value.text = format!("{} / {shown}", value.text);
            }
            value.words.extend(part.lowers(&own));
            part.give(own, Role::Value(v));
        } else {
            take(r, part, &own, Key::Pair("head"), shown.into(), HEAD);
        }
        while part.is_free(i) && matches!(part.lower(i), "f" | "female" | "head" | "heads") {
            part.give([i], Role::Noise);
            i += 1;
        }
    }
}

/// The ears a jewel or a layer is made for, beside a head's name or on a
/// thing for the ears: "EvoX Elf", "Earrings (human)".
fn ears(r: &mut Reading, part: &mut Cooked) {
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        let shown = match part.lower(i) {
            "elf" | "elven" => "Elf",
            "human" => "Human",
            _ => continue,
        };
        if r.values.iter().any(|v| v.key == Key::Named(EARS)) {
            continue;
        }
        let ear = part.is_free(i + 1) && matches!(part.lower(i + 1), "ear" | "ears");
        let own: Vec<usize> = (i..=i + usize::from(ear)).collect();
        take(r, part, &own, Key::Named(EARS), shown.into(), EARS);
        // "EvoX Elf F": the woman's head
        let next = i + 1 + usize::from(ear);
        if part.is_free(next) && matches!(part.lower(next), "f" | "female") && r.values.iter().any(|v| v.key == Key::Pair("head")) {
            part.give([next], Role::Noise);
        }
    }
}

/// Whom a version is for where no body says it: "(Female)", "Boots Male",
/// "(f)". A small "(m)" alone is a size as long as no "(f)" stands beside
/// it (`settle`).
fn gender(r: &mut Reading, part: &mut Cooked) {
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        let shown = match part.lower(i) {
            "female" | "women" | "womens" => "Female",
            "male" | "men" | "mens" => "Male",
            "f" if part.alone(i) => "Female",
            _ => continue,
        };
        // "Size 5 Male" is a size of its own
        let sized = i > 0 && part.is_free(i - 1) && value_word(&part.words[i - 1]);
        // "[Female Head]", "(Male Version)"
        let rest: Vec<usize> = (i + 1..part.words.len()).filter(|n| part.is_free(*n)).collect();
        let only = |l: &str| matches!(l, "head" | "version" | "avatar" | "avatars" | "fit" | "size" | "only");
        if part.kind == PartKind::Bracket && part.opens(i) && rest.iter().all(|n| only(part.lower(*n))) {
            part.give(rest, Role::Noise);
        }
        if part.closes(i) && !sized && !r.values.iter().any(|v| v.key == Key::Named(GENDER)) {
            take(r, part, &[i], Key::Named(GENDER), shown.into(), GENDER);
        }
    }
}

/// What of a body a layer covers: "(Face)", "(Hands)", "(All)".
fn area(r: &mut Reading, part: &mut Cooked) {
    if part.kind == PartKind::Bracket
        && let [i] = part.free()[..]
        && matches!(part.lower(i), "all" | "face" | "body" | "hands")
        && part.alone(i)
    {
        let text = part.words[i].text.clone();
        take(r, part, &[i], Key::Named(AREA), text, AREA);
    }
}

/// The version of a thing sold in several: "V2", "Version 3". The release
/// number of an update ("v1.7.1") says nothing.
fn version(r: &mut Reading, part: &mut Cooked) {
    if part.kind == PartKind::Tail {
        return;
    }
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        let l = part.lower(i);
        let own: Vec<usize> = if is_version(l) {
            vec![i]
        } else if matches!(l, "v" | "ver" | "vers" | "version") && part.is_free(i + 1) && is_number(part.lower(i + 1)) {
            vec![i, i + 1]
        } else if matches!(l, "ver" | "vers" | "version") {
            part.give([i], Role::Noise);
            continue;
        } else {
            continue;
        };
        if !r.values.iter().any(|v| v.key == Key::Named(VERSION)) {
            let digits: String = part.joined(&own).chars().filter(char::is_ascii_digit).collect();
            take(r, part, &own, Key::Named(VERSION), format!("V{digits}"), VERSION);
        }
    }
}

/// The height of the foot a shoe or a stocking is cut for: "Heels - High",
/// "(Mid 1)", "Boots Flat (Legacy)", "Low Feet", "No Feet". On a piece worn
/// elsewhere a height alone in its part is how it sits ("Skirt - Low").
fn feet(r: &mut Reading, part: &mut Cooked, later: bool, cx: &Context) {
    if cx.foot == Some(false) {
        if later
            && let [i] = part.free()[..]
            && matches!(part.lower(i), "high" | "mid" | "low")
        {
            let text = part.words[i].text.clone();
            take(r, part, &[i], Key::Further, text, "");
        }
        return;
    }
    // without a word for what it is, only beside a body or in a part of its
    // own
    let shoe = cx.foot == Some(true);
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        let l = part.lower(i);
        if l == "nofeet" {
            take(r, part, &[i], Key::Named(FEET_ROW), "No feet".into(), FEET_ROW);
            return;
        }
        if !FEET.contains(&l) {
            continue;
        }
        let mut end = i + 1;
        while part.is_free(end) && is_number(part.lower(end)) {
            end += 1;
        }
        let text = part.joined(&(i..end).collect::<Vec<_>>());
        let named = part.is_free(end) && matches!(part.lower(end), "feet" | "foot");
        if named {
            end += 1;
        }
        // it ends its part, or a body's name follows it
        let beside = part.roles.get(end) == Some(&Role::Body) || (i > 0 && part.roles.get(i - 1) == Some(&Role::Body));
        let ends = beside || part.closes(end - 1) && (shoe || part.opens(i));
        // "[Slink High] Reed Boots": in brackets the body before it says so
        let behind = later || cx.marker || !part.opens(i) || (beside && part.kind == PartKind::Bracket);
        if named || (ends && behind) {
            let own: Vec<usize> = (i..end).collect();
            take(r, part, &own, Key::Named(FEET_ROW), text, FEET_ROW);
            return;
        }
    }
}

/// Rigged or not, modify, scripted: a build's word anywhere, "(Full)",
/// "(Open)", "(Animated)" as a part of its own.
fn builds(r: &mut Reading, part: &mut Cooked) {
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        if let Some(family) = pair_word(part.lower(i)) {
            let text = part.words[i].text.clone();
            // "Unrigged&Resized" is as unrigged as "Unrigged"
            let more = usize::from(part.is_free(i + 1) && part.words[i + 1].alt && resize_word(part.lower(i + 1)));
            take(r, part, &(i..=i + more).collect::<Vec<_>>(), Key::Pair(family), text, "");
            // "Animated Rigged", "Static Unrigged"
            if let Some(before) = i.checked_sub(1).filter(|b| part.is_free(*b))
                && matches!(part.lower(before), "animated" | "static")
            {
                let text = part.words[before].text.clone();
                take(r, part, &[before], Key::Pair("move"), text, "");
            }
        }
    }
}

/// Left or right: "Glove Left", "Earring (R)", "Bag - Left Hand", "Bangle
/// (Left Wrist)". Both together ("L & R") are the pair, and "Left Part",
/// "Swept Right" say how a hair falls. A lone "L" stays a size
/// (`Value::left`). A top and a bottom lash are a pair too.
fn sides(r: &mut Reading, part: &mut Cooked, later: bool, cx: &Context) {
    let side = |l: &str| matches!(l, "left" | "right" | "l" | "r");
    let falls = |l: &str| matches!(l, "part" | "parted" | "parting" | "swept" | "sweep");
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        let l = part.lower(i).to_string();
        if !side(&l) {
            if cx.lashes && matches!(l.as_str(), "top" | "bottom") && part.closes(i) {
                let text = part.words[i].text.clone();
                take(r, part, &[i], Key::Side, text, "");
                left_side(r, l == "top");
            }
            continue;
        }
        // both: "L & R", "Left and Right"
        let and = usize::from(part.is_free(i + 1) && part.lower(i + 1) == "and");
        let other = part.lower(i + 1 + and);
        // "Right L" is the right one in the size L
        let both = part.is_free(i + 1 + and)
            && side(other)
            && other.starts_with('l') != l.starts_with('l')
            && (other.len() > 1) == (l.len() > 1)
            && (and == 1 || part.words[i + 1].alt || l.len() > 1);
        if both {
            part.give(i..=i + 1 + and, Role::Noise);
            continue;
        }
        if l == "l" {
            continue;
        }
        let long = l != "r";
        if long {
            let swept = usize::from(part.is_free(i + 1) && part.lower(i + 1) == "side");
            let own: Vec<usize> = if part.is_free(i + 1 + swept) && falls(part.lower(i + 1 + swept)) {
                (i..=i + 1 + swept).collect()
            } else if i > 0 && part.is_free(i - 1) && falls(part.lower(i - 1)) {
                vec![i - 1, i]
            } else {
                Vec::new()
            };
            if !own.is_empty() {
                let text = part.joined(&own);
                take(r, part, &own, Key::Further, text, "");
                continue;
            }
        }
        let named = long || (part.closes(i) && (later || !part.opens(i) || part.kind == PartKind::Bracket));
        if !named || r.values.iter().any(|v| v.key == Key::Side) {
            continue;
        }
        let text = part.words[i].text.clone();
        let next = part.lower(i + 1);
        let hand = long
            && part.is_free(i + 1)
            && (matches!(next, "hand" | "side") || (part.closes(i + 1) && matches!(next, "wrist" | "ear" | "foot" | "ankle")));
        let own: Vec<usize> = (i..=i + usize::from(hand)).collect();
        take(r, part, &own, Key::Side, text, "");
        left_side(r, l == "left");
    }
}

/// Marks the value read last as the left side of a pair.
fn left_side(r: &mut Reading, left: bool) {
    if let Some(v) = r.values.last_mut() {
        v.left = left;
    }
}

/// A size or a number beside the word it measures, in the word's own part:
/// "S Head", "M Head PLUS", "Extra L Chest", "Size 2", "Bulge S", "Boobs
/// ++", "Size 5 Male"; "Boobs" alone is a chest of its own.
fn measures(r: &mut Reading, part: &mut Cooked, later: bool, cx: &Context) {
    let mut last = 0;
    for i in 0..part.words.len() {
        if !part.is_free(i) {
            continue;
        }
        if i < last || !measure(part.lower(i)) {
            continue;
        }
        // "Coffee Cup L" is held in the left hand
        if part.lower(i) == "cup" && !cx.piece && (cx.held || part.lower(i + 1) == "l") {
            continue;
        }
        if !later && part.opens(i) && part.kind == PartKind::Plain {
            // the product's own first word
            continue;
        }
        let (key, label) = label_of(&part.words[i]);
        if r.values.iter().any(|v| v.key == Key::Label(key.clone())) {
            continue;
        }
        let cut = |l: &str| matches!(l, "loose" | "tight" | "slim" | "wide");
        let before = i.checked_sub(1).filter(|b| {
            *b >= last && part.is_free(*b) && !part.words[i].alt && (is_size(part.lower(*b)) || (cut(part.lower(*b)) && part.closes(i)))
        });
        if let Some(b) = before.filter(|_| !matches!(key.as_str(), "size" | "style" | "type" | "option")) {
            let mut own = vec![b, i];
            let mut text = part.words[b].text.clone();
            if part.is_free(i + 1) && part.lower(i + 1) == "plus" {
                own.push(i + 1);
                text.push_str(" Plus");
            } else if let Some(s) = sign_after(&part.words, i) {
                own.push(i + 1);
                text.push_str(&s.text.clone());
            }
            last = own[own.len() - 1] + 1;
            let words = part.lowers(&own);
            let role = add_value(r, Key::Label(key), text, label, Form::LabelFirst, false, words);
            part.give(own, role);
            continue;
        }
        let tail = part.kind == PartKind::Tail;
        let form = if tail { Form::Tail } else { Form::LabelFirst };
        let sign = sign_after(&part.words, i).map(|s| s.text.clone());
        let behind =
            (part.is_free(i + 1) && (value_word(&part.words[i + 1]) || (key == "size" && resize_word(part.lower(i + 1))))).then_some(i + 1);
        let (own, text) = if let Some(sign) = sign {
            (vec![i, i + 1], sign)
        } else if let Some(v) = behind {
            let mut own = vec![i, v];
            let mut text = part.words[v].text.clone();
            // "Size 5 Male": a word behind it that ends the part
            let more = part.is_free(v + 1)
                && part.closes(v + 1)
                && !part.words[v + 1].alt
                && part.lower(v + 1).chars().all(char::is_alphabetic)
                && !colour(part.lower(v + 1))
                && !is_size(part.lower(v + 1));
            if more {
                own.push(v + 1);
                text = format!("{text} {}", part.words[v + 1].text);
            } else if let Some(s) = sign_after(&part.words, v) {
                own.push(v + 1);
                text.push_str(&s.text.clone());
            }
            (own, text)
        } else if (CHEST.contains(&part.lower(i)) && part.alone(i) && (tail || part.lower(i).starts_with("boob")) && (later || tail))
            || (key == "bulge" && part.words[i].alt && part.closes(i))
        {
            // the measure's word alone: "Boobs", "Legacy/Bulge"
            (vec![i], part.words[i].text.clone())
        } else {
            continue;
        };
        last = own[own.len() - 1] + 1;
        let words = part.lowers(&own);
        let role = add_value(r, Key::Label(key), text, label, form, false, words);
        part.give(own, role);
    }
}

/// A size in brackets before the word it measures, alone in its part: "(L)
/// Head" is a head size.
fn size_of(r: &mut Reading, parts: &mut [Cooked]) {
    for p in 1..parts.len() {
        let (front, rest) = parts.split_at_mut(p);
        let (Some(size), Some(part)) = (front.last(), rest.first_mut()) else {
            continue;
        };
        let ([Role::Value(v)], [w]) = (&size.roles[..], &part.free()[..]) else {
            continue;
        };
        let (v, w) = (*v, *w);
        if part.kind != PartKind::Plain || !measure(part.lower(w)) || part.lower(w) == "size" {
            continue;
        }
        let (key, label) = label_of(&part.words[w]);
        let known = r.values.iter().any(|known| known.key == Key::Label(key.clone()));
        let Some(value) = r.values.get_mut(v).filter(|v| v.label == "Size" && !known) else {
            continue;
        };
        value.words.push(part.lower(w).to_string());
        value.key = Key::Label(key);
        value.label = label;
        part.give([w], Role::Value(v));
    }
}

fn size_value(r: &mut Reading, part: &mut Cooked, at: usize, form: Form) {
    let w = &part.words[at];
    let left = form == Form::Lone && w.lower == "l";
    let mut text = w.text.clone();
    let mut words = vec![w.lower.clone()];
    let mut own = vec![at];
    // "[S+]" is another size than "[S]"
    if let Some(s) = sign_after(&part.words, at) {
        text.push_str(&s.text);
        words.push(s.lower.clone());
        own.push(at + 1);
    }
    let role = add_value(r, Key::Label("size".into()), text, "Size".into(), form, left, words);
    part.give(own, role);
}

/// The key and the row's name of a label word.
fn label_of(w: &W) -> (String, String) {
    if CHEST.contains(&w.lower.as_str()) {
        return ("chest".into(), "Chest".into());
    }
    if w.lower == "size" {
        return ("size".into(), "Size".into());
    }
    let mut chars = w.text.chars();
    let shown = match chars.next() {
        Some(first) => {
            let rest: String = chars.collect();
            let rest = if rest.chars().all(|c| !c.is_lowercase()) {
                rest.to_lowercase()
            } else {
                rest
            };
            first.to_uppercase().collect::<String>() + &rest
        }
        None => String::new(),
    };
    (w.lower.clone(), shown)
}

/// Reads what is left of a part once bodies, heads, builds, sides and
/// measures are out: an extra's word, a value alone in its part, a size at
/// the end of it. `later`: a part of the product's name came before (a lone
/// value is never the product's first part, but in brackets).
fn classify(r: &mut Reading, part: &mut Cooked, later: bool, cx: &Context) {
    let free = part.free();
    if free.is_empty() {
        return;
    }
    // sizes listed for one version: "[S/M]"
    if (later || part.kind == PartKind::Bracket)
        && free.len() >= 2
        && free.iter().all(|i| is_size(part.lower(*i)))
        && free[1..].iter().all(|i| part.words[*i].alt)
    {
        let text = free.iter().map(|i| part.words[*i].text.as_str()).collect::<Vec<_>>().join("/");
        take(r, part, &free, Key::Label("size".into()), text, "Size");
        return;
    }
    // after the "/" in brackets: a colour (part of the name), or a further
    // choice
    if part.kind == PartKind::Tail {
        if !free.iter().all(|i| colour(part.lower(*i))) {
            let signed = sign_after(&part.words, free[free.len() - 1]).map(|s| s.text.clone());
            let text = part.joined(&free) + &signed.unwrap_or_default();
            let words = part.lowers(&free);
            let role = add_value(r, Key::Further, text, String::new(), Form::Tail, false, words);
            part.give(free, role);
        }
        return;
    }
    // "With Bow" / "Without Bow" / "No Bow"
    if later && (2..=4).contains(&free.len()) && matches!(part.lower(free[0]), "with" | "without" | "no") {
        let text = part.joined(&free);
        take(r, part, &free, Key::Pair("with"), text, "");
        return;
    }
    // an extra's word: at the end of a part ("Pela Crown", "Bangs"), or
    // first with a value after it ("Bangs A", "Cap S")
    if r.extra.is_none() {
        let mut from = free.len();
        while from > 0 && extra_key(part.lower(free[from - 1])).is_some() {
            from -= 1;
        }
        if from < free.len() {
            let at: Vec<usize> = free[from..].to_vec();
            if let Some(key) = at.last().and_then(|i| extra_key(part.lower(*i))) {
                r.extra = Some(ExtraWord {
                    label: part.joined(&at),
                    key,
                    words: part.lowers(&at),
                });
                part.give(at, Role::Extra);
            }
        } else if (2..=3).contains(&free.len())
            && let Some(key) = extra_key(part.lower(free[0]))
            && free[1..].iter().all(|i| value_word(&part.words[*i]) || resize_word(part.lower(*i)))
        {
            r.extra = Some(ExtraWord {
                label: part.words[free[0]].text.clone(),
                key,
                words: part.lowers(&free[..1]),
            });
            part.give([free[0]], Role::Extra);
            match free[1..] {
                [i] if is_size(part.lower(i)) => size_value(r, part, i, Form::Lone),
                [i] if resize_word(part.lower(i)) => {
                    let text = part.words[i].text.clone();
                    take(r, part, &[i], Key::Label("size".into()), text, "Size");
                }
                ref rest => {
                    let text = part.joined(rest);
                    take(r, part, rest, Key::Further, text, "");
                }
            }
            return;
        }
    }
    let free = part.free();
    // how a hair is worn: "[Tucked Back]", "[Swept Up - L Head]"
    let style =
        |l: &str| l.chars().count() >= 2 && l.chars().all(char::is_alphabetic) && !colour(l) && !hair_word(l) && !NOT_LABELS.contains(&l);
    if cx.hair
        && later
        && part.kind == PartKind::Bracket
        && (1..=3).contains(&free.len())
        && free.iter().all(|i| style(part.lower(*i)) && !is_size(part.lower(*i)))
    {
        let text = part.joined(&free);
        take(r, part, &free, Key::Further, text, "");
        return;
    }
    // a value alone in its part
    if (later || part.kind != PartKind::Plain)
        && let [i] = free[..]
    {
        let l = part.lower(i).to_string();
        let text = part.words[i].text.clone();
        if let Some(family) = lone_pair(&l) {
            take(r, part, &[i], Key::Pair(family), text, "");
            return;
        }
        if is_size(&l) {
            size_value(r, part, i, Form::Lone);
            return;
        }
        if resize_word(&l) {
            take(r, part, &[i], Key::Label("size".into()), text, "Size");
            return;
        }
        if later && shapeish(&l) {
            take(r, part, &[i], Key::Further, text, "");
            return;
        }
    }
    if later && let [s, l] = free[..] {
        if is_size(part.lower(s)) && label_word(&part.words[l]) {
            let (key, label) = label_of(&part.words[l]);
            let words = part.lowers(&free);
            let text = part.words[s].text.clone();
            let role = add_value(r, Key::Label(key), text, label, Form::SizeFirst, false, words);
            part.give(free, role);
            return;
        }
        if is_size(part.lower(s))
            && let Some(family) = lone_pair(part.lower(l))
        {
            size_value(r, part, s, Form::Lone);
            let text = part.words[l].text.clone();
            take(r, part, &[l], Key::Pair(family), text, "");
            return;
        }
        if is_size(part.lower(s)) && shapeish(part.lower(l)) {
            size_value(r, part, s, Form::Lone);
            let text = part.words[l].text.clone();
            take(r, part, &[l], Key::Further, text, "");
            return;
        }
    }
    let first = free.first().copied().filter(|_| !later);
    for i in free {
        if !part.is_free(i) || Some(i) == first {
            continue;
        }
        if label_word(&part.words[i])
            && let Some(sign) = sign_after(&part.words, i).map(|s| s.text.clone())
        {
            let (key, label) = label_of(&part.words[i]);
            let own = [i, i + 1];
            let words = part.lowers(&own);
            let role = add_value(r, Key::Label(key), sign, label, Form::LabelFirst, false, words);
            part.give(own, role);
        } else if part.closes(i) || part.roles.get(i + 1) == Some(&Role::Body) {
            if is_size(part.lower(i)) {
                size_value(r, part, i, Form::Lone);
            } else if shapeish(part.lower(i)) {
                let text = part.words[i].text.clone();
                take(r, part, &[i], Key::Further, text, "");
            }
        }
    }
}

/// Makeup's colour or number: the parts behind the one that names the
/// makeup ("Shimmer Eyeshadow - 04", "Lipstick - #3 (Coral)"), else what
/// stands behind the makeup's word ("Glam Lipstick Rose"), else a number in
/// front ("01 - Glam Lipstick"). A name that also says a piece is none
/// ("Gloss Skirt").
fn makeup(r: &mut Reading, parts: &mut [Cooked]) {
    let named = |p: &Cooked| p.kind != PartKind::Store;
    let mut last: Option<(usize, usize)> = None;
    let mut head = false;
    for (p, part) in parts.iter().enumerate().filter(|(_, p)| named(p)) {
        for (i, role) in part.roles.iter().enumerate() {
            let l = part.lower(i);
            match role {
                // "Glow (Genus) Blush": a shade called like a makeup
                Role::Key if MAKEUP.contains(&l) => {
                    let listed = part.words[i].alt || (i > 0 && part.lower(i - 1) == "and");
                    if listed || !(matches!(l, "blush" | "highlight") && (head || last.is_some())) {
                        last = Some((p, i));
                    }
                }
                Role::Key if piece(l) => return,
                Role::Value(v) => head |= r.values.get(*v).is_some_and(|v| v.key == Key::Pair("head")),
                _ => {}
            }
        }
    }
    let Some((at, word)) = last.or_else(|| face_layer(r, parts)) else {
        return;
    };
    r.makeup = true;
    let mut own: Vec<(usize, usize)> = Vec::new();
    for (p, part) in parts.iter().enumerate().skip(at + 1).filter(|(_, p)| named(p)) {
        own.extend(part.free().into_iter().map(|i| (p, i)));
    }
    if own.is_empty() {
        own = parts[at].free().into_iter().filter(|i| *i > word).map(|i| (at, i)).collect();
        if own.first().is_some_and(|(p, i)| parts[*p].lower(*i) == "by") {
            return;
        }
    }
    if own.is_empty()
        && let Some(p) = (0..at).find(|p| named(&parts[*p]) && matches!(parts[*p].free()[..], [i] if is_number(parts[*p].lower(i))))
    {
        own = parts[p].free().into_iter().map(|i| (p, i)).collect();
    }
    if own.len() > 1 {
        own.retain(|(p, i)| parts[*p].lower(*i) != "bom");
    }
    // "#3 (Coral)": each of five lines in each of two colours
    if let Some(&(p, i)) = own.first()
        && is_number(parts[p].lower(i))
        && own.get(1).is_some_and(|(next, _)| *next != p)
    {
        let text = parts[p].words[i].text.clone();
        take(r, &mut parts[p], &[i], Key::Named(NUMBER), text, NUMBER);
        own.remove(0);
    }
    if own.is_empty() {
        return;
    }
    let text = own
        .iter()
        .map(|(p, i)| parts[*p].words[*i].text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let words = own.iter().map(|(p, i)| parts[*p].words[*i].lower.clone()).collect();
    let role = add_value(r, Key::Colour, text, String::new(), Form::Lone, false, words);
    for (p, i) in own {
        parts[p].give([i], role);
    }
}

/// Where the name of a layer for a mesh head ends that says no word for
/// makeup: at the head's name ("Nova Glow (EvoX) Coral"). Not a piece, a
/// hair, a skin or a shape.
fn face_layer(r: &Reading, parts: &[Cooked]) -> Option<(usize, usize)> {
    if r.extra.is_some() || !r.bodies.is_empty() {
        return None;
    }
    let other = |l: &str| {
        piece(l)
            || hair_word(l)
            || UNCUT.contains(&l)
            || FOOT.contains(&l)
            || l.ends_with("skin")
            || matches!(l, "skins" | "shape" | "shapes" | "head" | "heads" | "ear")
    };
    let mut at = None;
    let mut named = false;
    for (p, part) in parts.iter().enumerate().filter(|(_, p)| p.kind != PartKind::Store) {
        for (i, role) in part.roles.iter().enumerate() {
            match role {
                Role::Key if other(part.lower(i)) => return None,
                Role::Key => named |= at.is_none(),
                Role::Value(v) if r.values.get(*v).is_some_and(|v| v.key == Key::Pair("head")) => at = Some((p, i)),
                _ => {}
            }
        }
    }
    at.filter(|_| named)
}

/// Words whose number belongs to them: "Vela Set 3" is a set of its own.
pub const NUMBERED: &[&str] = &[
    "set", "sets", "pack", "packs", "fatpack", "vol", "volume", "part", "chapter", "gen", "no", "number", "series", "season", "level",
];

/// The number that counts a thing among others of its name: alone in its
/// part ("[-15]", "- 04"), or at the end of one behind the thing's word
/// ("Tree 2", "Heap A"). One letter counts only beside another (`settle`).
fn number(r: &mut Reading, parts: &mut [Cooked]) {
    let named = |p: &Cooked| p.kind != PartKind::Store;
    let any = parts.iter().filter(|p| named(p)).any(|p| {
        p.free()
            .iter()
            .any(|i| p.lower(*i).chars().filter(|c| c.is_alphabetic()).count() >= 2)
    });
    if !any {
        return;
    }
    for part in parts.iter_mut().rev().filter(|p| named(p)) {
        let free = part.free();
        let Some(&i) = free.last() else {
            continue;
        };
        let l = part.lower(i);
        let series = |i: usize| matches!(part.words[i].text.as_bytes(), [b'A'..=b'J']);
        if free.len() == 1 {
            let packed = i > 0 && NUMBERED.contains(&part.lower(i - 1));
            if !(is_number(l) || series(i)) || packed {
                continue;
            }
            // "[-15]" is another thing than "[15]"
            let sign = i.checked_sub(1).filter(|s| part.words[*s].sign && part.words[*s].text.len() == 1);
            let own: Vec<usize> = sign.into_iter().chain([i]).collect();
            let text: String = own.iter().map(|i| part.words[*i].text.as_str()).collect();
            let role = add_value(r, Key::Named(NUMBER), text.clone(), NUMBER.into(), Form::Lone, false, vec![text]);
            part.give(own, role);
            return;
        }
        let before = part.lower(free[free.len() - 2]);
        let letter = series(i) && before.chars().count() >= 3;
        // "Mint 2" is a colour of its own
        let counts = ((is_number(l) && l.len() <= 2) || letter) && !colour(before);
        if counts && i > 0 && free[free.len() - 2] == i - 1 && !NUMBERED.contains(&before) && !part.words[i].alt {
            let text = part.words[i].text.clone();
            take(r, part, &[i], Key::Named(NUMBER), text, NUMBER);
            return;
        }
    }
}

/// Puts the values in the order the name gives them, without those whose
/// words went back into the name.
fn in_order(r: &mut Reading, parts: &mut [Cooked]) {
    let mut order: Vec<usize> = Vec::with_capacity(r.values.len());
    for role in parts.iter().flat_map(|p| &p.roles) {
        if let Role::Value(v) = role
            && !order.contains(v)
        {
            order.push(*v);
        }
    }
    let mut old: Vec<Option<Value>> = std::mem::take(&mut r.values).into_iter().map(Some).collect();
    r.values = order.iter().filter_map(|v| old.get_mut(*v).and_then(Option::take)).collect();
    for role in parts.iter_mut().flat_map(|p| &mut p.roles) {
        if let Role::Value(v) = role {
            *v = order.iter().position(|o| o == v).unwrap_or(0);
        }
    }
}

/// A store's tag at the front of a name: "[kumo]", "{Marlow}". A tag
/// that is noise ("(ADD ME)", "[+]") is dropped without being a store; one
/// that is a size or a body is a part of the name.
fn split_tag(name: &str, mixed: bool) -> (Option<String>, &str) {
    let name = name.trim_start();
    let close = match name.chars().next() {
        Some('[') => ']',
        Some('{') => '}',
        Some('(') => ')',
        _ => return (None, name),
    };
    let Some(end) = name.find(close) else {
        return (None, name);
    };
    let inner = name.get(1..end).unwrap_or("").trim();
    let rest = name.get(end + close.len_utf8()..).unwrap_or("");
    if !rest.chars().any(char::is_alphanumeric) {
        return (None, name);
    }
    let words = tokenize(inner);
    let lower: Vec<&str> = words.iter().filter(|w| !w.sign).map(|w| w.lower.as_str()).collect();
    let value =
        |l: &str| is_size(l) || resize_word(l) || matches!(l, "pbr" | "hardpbr" | "softpbr" | "nopbr" | "fb" | "f" | "female" | "male");
    // "[HUD] Reed Boots" says what the thing is
    if matches!(lower[..], ["hud" | "huds"]) {
        return (None, name);
    }
    if matches!(lower[..], [l] if value(l)) || (names_body(inner, mixed) && !tokenize(inner).iter().all(coded)) {
        return (None, name);
    }
    // "[Slink High] Reed Boots": the height of the foot behind the body
    let foot = |w: &&W| FEET.contains(&w.lower.as_str()) || matches!(w.lower.as_str(), "feet" | "foot");
    let behind = words.iter().rev().take_while(foot).count();
    let body: Vec<&str> = words[..words.len() - behind].iter().map(|w| w.text.as_str()).collect();
    if behind > 0 && names_body(&body.join(" "), mixed) {
        return (None, name);
    }
    if lower.is_empty() || !lower.iter().any(|w| w.chars().any(char::is_alphabetic)) || noise_part(&words) {
        return (None, rest);
    }
    (Some(inner.to_string()), rest)
}

/// A store's name before a dot at the front: "Tilo.", "Soft Pine. Day
/// Backpack". One to three words, not a single letter ("L. PERKY") nor a
/// body.
fn dot_store(text: &str, mixed: bool) -> Option<(String, String)> {
    if !text.contains('.') {
        return None;
    }
    let bytes: Vec<(usize, char)> = text.char_indices().collect();
    let (at, _) = *bytes
        .iter()
        .enumerate()
        .find(|(k, (_, c))| *c == '.' && bytes.get(k + 1).is_none_or(|(_, n)| n.is_whitespace()))
        .map(|(_, pair)| pair)?;
    let store = text.get(..at)?.trim();
    let rest = text.get(at + 1..)?.trim();
    let words: Vec<W> = tokenize(store);
    let fine = (1..=3).contains(&words.len())
        && store.chars().count() >= 2
        && words.iter().all(|w| {
            !w.sign
                && w.text.starts_with(|c: char| c.is_alphabetic())
                && !names_brand(w, mixed)
                && !is_version(&w.lower)
                && !is_release(&w.lower)
                && !piece(&w.lower)
        });
    fine.then(|| (store.to_string(), rest.to_string()))
}

/// Whether a first part reads as a store's name ("Noor", "Moss
/// Society", "VERO"): one to three words, none a piece, hair, body, size or
/// colour word.
fn store_like(words: &[W]) -> bool {
    let words: Vec<&W> = words.iter().filter(|w| !w.sign).collect();
    (1..=3).contains(&words.len())
        && words.iter().all(|w| {
            let l = w.lower.as_str();
            w.text.starts_with(|c: char| c.is_alphabetic())
                && !piece(l)
                && !hair_word(l)
                && extra_key(l).is_none()
                && !matches!(l, "hud" | "huds" | "alpha" | "alphas" | "pbr" | "hardpbr" | "softpbr" | "fb")
                && !matches!(w.atom, Some(Atom::Body(..) | Atom::Shape(_)))
                && !is_size(l)
                && !colour(l)
                && !head_word(l)
                && pair_word(l).is_none()
                && !MAKEUP.contains(&l)
        })
}

/// Reads one name (module comment).
pub fn read(name: &str) -> Reading {
    read_with(name, false)
}

/// Reads the name of a product's body or size folder ("Maitreya", "XS",
/// "Rigged"): its parts are values even as the first part, and a code in
/// capitals names a body even in a name all in capitals ("LEG").
pub fn read_marker(name: &str) -> Reading {
    read_with(name, true)
}

/// The words of the parts and what is no part of the product's name: signs,
/// "HUD", "Alpha", packs, release numbers.
fn cook(r: &mut Reading, parts: Vec<Part>, mixed: bool) -> Vec<Cooked> {
    let mut cooked: Vec<Cooked> = Vec::with_capacity(parts.len());
    for p in parts {
        let mut words = tokenize(&p.text);
        if words.iter().all(|w| w.sign) {
            continue;
        }
        for w in &mut words {
            w.atom = atom(w, mixed);
        }
        if !matches!(p.kind, PartKind::Store | PartKind::Tail) && noise_part(&words) {
            continue;
        }
        let mut roles: Vec<Role> = words
            .iter()
            .map(|w| {
                if w.sign {
                    Role::Noise
                } else if p.kind == PartKind::Store {
                    Role::Key
                } else if matches!(w.lower.as_str(), "hud" | "huds") {
                    r.hud = true;
                    Role::Hud
                } else if matches!(w.lower.as_str(), "alpha" | "alphas") {
                    r.alpha = true;
                    Role::Alpha
                } else if p.kind != PartKind::Tail && noise_word(&w.lower) {
                    Role::Noise
                } else {
                    Role::Key
                }
            })
            .collect();
        // "Vela Scarf *Wear Me*"
        for at in 1..words.len() {
            if words[at].lower == "me" && matches!(words[at - 1].lower.as_str(), "add" | "wear" | "click" | "touch" | "unpack") {
                for role in &mut roles[at - 1..=at] {
                    *role = Role::Noise;
                }
            }
        }
        cooked.push(Cooked {
            kind: p.kind,
            text: p.text,
            words,
            roles,
            listed: p.listed,
        });
    }
    cooked
}

/// What the words of the whole name say for the reading of each part.
fn context(parts: &[Cooked], marker: bool) -> Context {
    let mut cx = Context {
        marker,
        hair: false,
        foot: None,
        lashes: false,
        uncut: false,
        piece: false,
        held: false,
        single: parts.iter().filter(|p| p.kind != PartKind::Store).count() == 1,
    };
    for part in parts.iter().filter(|p| p.kind != PartKind::Store) {
        for (w, _) in part.words.iter().zip(&part.roles).filter(|(_, role)| **role == Role::Key) {
            let l = w.lower.as_str();
            let (on, piece) = (listed(l), piece(l));
            let (hair, extra, makeup) = (hair_word(l), extra_key(l).is_some(), on & ON_FACE != 0);
            if on & ON_FOOT != 0 {
                cx.foot = Some(true);
            } else if cx.foot.is_none() && (hair || extra || makeup || piece) {
                cx.foot = Some(false);
            }
            cx.hair |= hair;
            cx.lashes |= matches!(l, "lash" | "lashes" | "eyelash" | "eyelashes");
            cx.uncut |= makeup || (extra && l != "tie") || on & WHOLE != 0;
            cx.piece |= piece;
            cx.held |= on & IN_HAND != 0 && l != "cup";
        }
    }
    cx
}

fn read_with(name: &str, values_first: bool) -> Reading {
    let mixed = values_first || name.chars().any(char::is_lowercase);
    let mut r = Reading::default();
    let mut plain = String::with_capacity(name.len());
    let (tag, rest) = split_tag(name, mixed);
    if let Some(tag) = &tag {
        for w in tokenize(tag).iter().filter(|w| !w.sign) {
            push_word(&mut plain, &w.lower);
        }
    }
    r.store = tag;
    let mut parts: Vec<Part> = Vec::new();
    split_parts(rest, mixed, &mut parts);
    let count = parts.len();
    let dot = if r.store.is_none() {
        parts
            .first()
            .filter(|p| p.kind == PartKind::Plain)
            .and_then(|p| dot_store(&p.text, mixed))
    } else {
        None
    };
    if let Some((store, rest)) = dot {
        r.store = Some(store.clone());
        if let Some(first) = parts.first_mut() {
            first.text = rest;
        }
        parts.insert(
            0,
            Part {
                text: store,
                kind: PartKind::Store,
                listed: false,
            },
        );
    }
    let mut cooked = cook(&mut r, parts, mixed);
    // the store as the first of three parts or more, not in front of a
    // bracket, when another part still names the product ("Noor - Hair -
    // Juna")
    let first_store = match cooked.first() {
        Some(first)
            if first.kind == PartKind::Plain
                && r.store.is_none()
                && count >= 3
                && store_like(&first.words)
                && cooked.get(1).is_some_and(|p| p.kind == PartKind::Plain)
                && cooked.iter().skip(1).any(|p| p.words.iter().any(distinctive)) =>
        {
            Some(first.text.clone())
        }
        _ => None,
    };
    if let Some(store) = first_store {
        r.store = Some(store);
        if let Some(first) = cooked.first_mut() {
            first.kind = PartKind::Store;
            for (role, w) in first.roles.iter_mut().zip(&first.words) {
                *role = if w.sign { Role::Noise } else { Role::Key };
            }
        }
    }

    let cx = context(&cooked, values_first);
    let own = |p: &&mut Cooked| p.kind != PartKind::Store;
    let mut later = values_first;
    for part in cooked.iter_mut().filter(own) {
        look(&mut r, part);
        strength(&mut r, part);
        builds(&mut r, part);
        heads(&mut r, part);
        sides(&mut r, part, later, &cx);
        later = true;
    }
    // "Elf Ears" at the start of a name are the thing itself
    let headed = r.values.iter().any(|v| v.key == Key::Pair("head"));
    let own_word = |p: &Cooked, at: usize| at == 0 || !matches!(p.lower(at - 1), "elf" | "elven" | "human");
    let ear = |p: &Cooked, at: usize| p.lower(at).starts_with("earring") || (matches!(p.lower(at), "ear" | "ears") && own_word(p, at));
    let eared = headed || cooked.iter().any(|p| (0..p.words.len()).any(|at| ear(p, at)));
    bodies(&mut r, &mut cooked, &cx);
    later = values_first;
    for part in cooked.iter_mut().filter(own) {
        if eared {
            ears(&mut r, part);
        }
        thighs(&mut r, part);
        feet(&mut r, part, later, &cx);
        gender(&mut r, part);
        area(&mut r, part);
        version(&mut r, part);
        measures(&mut r, part, later, &cx);
        classify(&mut r, part, later, &cx);
        later = true;
    }
    size_of(&mut r, &mut cooked);
    makeup(&mut r, &mut cooked);
    if !r.makeup {
        number(&mut r, &mut cooked);
    }
    // a name that is only such words is called so: "Elf Ears", "PBR"
    let says = |p: &Cooked| p.kind != PartKind::Store && p.free().iter().any(|i| p.lower(*i).chars().any(char::is_alphabetic));
    if !values_first && r.extra.is_none() && r.bodies.is_empty() && !cooked.iter().any(says) {
        for role in cooked.iter_mut().flat_map(|p| &mut p.roles) {
            if let Role::Value(v) = role
                && matches!(r.values.get(*v).map(|v| &v.key), Some(Key::Named(_) | Key::Pair("head")))
            {
                *role = Role::Key;
            }
        }
    }
    in_order(&mut r, &mut cooked);

    for part in &cooked {
        let mut key_words: Vec<String> = Vec::new();
        let mut kept: Vec<&str> = Vec::new();
        let mut full: Vec<&str> = Vec::new();
        let (mut all_key, mut all_full) = (true, true);
        let mut extra_done = false;
        for (w, role) in part.words.iter().zip(&part.roles) {
            push_word(&mut plain, &w.lower);
            match role {
                Role::Key => {
                    r.tokens.push(Tok::Word(w.lower.clone()));
                    key_words.push(w.lower.clone());
                    kept.push(&w.text);
                    full.push(&w.text);
                }
                Role::Value(at) => {
                    if !r.tokens.contains(&Tok::Value(*at)) {
                        r.tokens.push(Tok::Value(*at));
                    }
                    all_key = false;
                    all_full = false;
                }
                Role::Extra => {
                    if !extra_done {
                        r.tokens.push(Tok::Extra);
                        extra_done = true;
                    }
                    full.push(&w.text);
                    all_key = false;
                }
                _ => {
                    all_key = false;
                    all_full = false;
                }
            }
        }
        if kept.is_empty() && full.is_empty() {
            continue;
        }
        let whole = part.text.trim().to_string();
        let piece_only = !key_words.is_empty() && key_words.iter().all(|w| piece(w) || hair_word(w));
        r.title.push(TitlePart {
            text: if kept.is_empty() {
                String::new()
            } else if all_key {
                whole.clone()
            } else {
                kept.join(" ")
            },
            full: if all_full { whole } else { full.join(" ") },
            words: key_words,
            store: part.kind == PartKind::Store,
            piece: piece_only,
        });
    }
    r.plain = plain;
    let hair = r.words().any(|w| hair_word(w) && !worn_in_hair(w));
    r.hair = hair;
    r.held = held(&r);
    r
}

/// Whether the thing is held in one hand: it is no piece worn elsewhere
/// ("Rose Earrings") and its name says what it is ("Umbrella - Left") or
/// the hand ("Vela Orb - Left Hand").
fn held(r: &Reading) -> bool {
    let hand = |v: &Value| v.key == Key::Side && v.words.iter().any(|w| w == "hand");
    r.extra.is_none()
        && (r.values.iter().any(hand) || r.words().any(|w| HELD.contains(&w)))
        && !r.words().any(|w| !HELD.contains(&w) && (piece(w) || FOOT.contains(&w)))
}

/// Puts value `v` of a reading back into the product's name.
fn give_back(r: &mut Reading, v: usize) {
    if v >= r.values.len() {
        return;
    }
    let value = r.values.remove(v);
    let tokens = std::mem::take(&mut r.tokens);
    for tok in tokens {
        match tok {
            Tok::Value(at) if at == v => r.tokens.extend(value.words.iter().cloned().map(Tok::Word)),
            Tok::Value(at) if at > v => r.tokens.push(Tok::Value(at - 1)),
            tok => r.tokens.push(tok),
        }
    }
}

/// What only the names of one product (or of one folder of things) together
/// tell, settled in its items' readings; `folder`: the folder's name.
/// - An item named only after its body or size ("Legacy Perky") is called
///   like its folder.
/// - "M" behind a body is a size where the others have an S or an L; "(M)"
///   beside "(F)" is a man's.
/// - Where one version is a woman's ("Boots Legacy F") and the same one is
///   there without the "F", the plain one is the man's: it is never worn by
///   itself on a woman's body.
/// - A thing for men or for women by its own words, its folder's or the
///   bodies beside it ("Mens Jeans - Legacy", "Legacy" beside "Jake" alone)
///   fits the body of that sex; the row says it, not a row of its own.
/// - A woman's name that ends a name, and a shape's word anywhere in it, is a
///   body where the same thing comes for others ("Vela Dress Freya" beside
///   "Vela Dress Maitreya", "Perky Vela Top" beside "Legacy Vela Top").
/// - "Legacy" beside a PBR version of a thing that is no piece of clothing
///   is its material, no body.
/// - "L" behind a size is the left side where the size comes with an "R" too
///   ("Glove M L" beside "Glove M R"); "Human Ear" beside "Elf Ear" says the
///   ears a thing is made for.
/// - A single letter counts a thing only beside another letter ("Heap A",
///   "Heap B"); in a series that goes on ("Heap K", "Heap M") every letter
///   does, also one that is a size or a side. The " 1" the grid puts behind
///   a copy's name is no number of the maker's when the name is there
///   without it.
pub fn settle(readings: &mut [&mut Arc<Reading>], folder: &str) {
    if readings.len() < 2 {
        return;
    }
    called_like(readings, folder);
    copies(readings);
    sized_sides(readings);
    kinds_of_ears(readings);
    letter_series(readings);
    letter_sizes(readings);
    men_twice(readings);
    men(readings);
    for_one_sex(readings, folder);
    letters(readings);
    models(readings);
    materials(readings);
}

fn called_like(readings: &mut [&mut Arc<Reading>], folder: &str) {
    let bare = |r: &Reading| !r.hud && !r.alpha && !r.readable() && (!r.bodies.is_empty() || !r.values.is_empty());
    if !readings.iter().any(|r| bare(r)) {
        return;
    }
    let place = read(folder);
    if !place.readable() {
        return;
    }
    for r in readings.iter_mut().filter(|r| bare(r)) {
        let r = Arc::make_mut(r);
        let mut tokens: Vec<Tok> = place.words().map(|w| Tok::Word(w.to_string())).collect();
        tokens.append(&mut r.tokens);
        r.tokens = tokens;
        r.store.clone_from(&place.store);
        r.title.clone_from(&place.title);
        r.hair |= place.hair;
        r.held |= place.held;
    }
}

fn copies(readings: &mut [&mut Arc<Reading>]) {
    if !readings.iter().any(|r| r.plain.ends_with(" 1")) {
        return;
    }
    let names: HashSet<String> = readings.iter().map(|r| r.plain.clone()).collect();
    for r in readings.iter_mut() {
        let Some(own) = r.plain.strip_suffix(" 1").map(str::to_string) else {
            continue;
        };
        if !names.contains(&own) || names.contains(&format!("{own} 2")) {
            continue;
        }
        let r = Arc::make_mut(r);
        match r.tokens.last().cloned() {
            Some(Tok::Word(w)) if w == "1" => {
                r.tokens.pop();
            }
            Some(Tok::Value(v)) => {
                if let Some(value) = r.values.get_mut(v)
                    && value.words.last().is_some_and(|w| w == "1")
                {
                    value.words.pop();
                    value.text = value.text.strip_suffix('1').unwrap_or(&value.text).trim_end().to_string();
                    if value.words.is_empty() {
                        give_back(r, v);
                    }
                }
            }
            _ => continue,
        }
        r.plain = own;
    }
}

/// Reads the "L" behind a size as the left side where the same size comes
/// with an "R" too: "Glove M L" beside "Glove M R", "Glove L L" beside
/// "Glove L R".
fn sized_sides(readings: &mut [&mut Arc<Reading>]) {
    let size = |v: &Value| v.key == Key::Label("size".into()) && is_size(&v.text.to_lowercase());
    let side = |v: &Value| v.key == Key::Side;
    let mut rights: HashSet<(String, String)> = HashSet::new();
    for r in readings.iter().filter(|r| r.values.iter().any(|v| side(v) && v.words == ["r"])) {
        rights.extend(
            r.values
                .iter()
                .filter(|v| size(v))
                .map(|v| (r.key(&[], true), v.text.to_lowercase())),
        );
    }
    if rights.is_empty() {
        return;
    }
    for r in readings.iter_mut() {
        let left = r
            .values
            .iter()
            .position(|v| v.left && size(v))
            .filter(|_| !r.values.iter().any(side));
        let Some(left) = left else {
            continue;
        };
        let before = r
            .tokens
            .iter()
            .position(|t| *t == Tok::Value(left))
            .and_then(|at| at.checked_sub(1));
        let mut own = (***r).clone();
        let text = match before.and_then(|at| Some((at, own.tokens.get(at)?.clone()))) {
            Some((at, Tok::Word(w))) if is_size(&w) => {
                own.tokens.remove(at);
                own.tokens.insert(at, Tok::Value(own.values.len()));
                own.values.push(Value {
                    key: Key::Label("size".into()),
                    text: w.to_uppercase(),
                    label: "Size".into(),
                    form: Form::Lone,
                    left: false,
                    words: vec![w.clone()],
                });
                w
            }
            Some((_, Tok::Value(v))) if own.values.get(v).is_some_and(size) => own.values[v].text.to_lowercase(),
            _ => continue,
        };
        if !rights.contains(&(own.key(&[], true), text)) {
            continue;
        }
        if let Some(v) = own.values.get_mut(left) {
            v.key = Key::Side;
            v.label.clear();
        }
        **r = Arc::new(own);
    }
}

/// Reads "Human Ear" and "Elf Ear" as the ears a thing is made for where it
/// comes for both; the name of the ears themselves otherwise ("Elf Ears").
fn kinds_of_ears(readings: &mut [&mut Arc<Reading>]) {
    // which ears, where they stand among the words, and the name without them
    let ears = |r: &Reading| -> Option<(&'static str, usize, String)> {
        let word = |at: usize| match r.tokens.get(at) {
            Some(Tok::Word(w)) => w.as_str(),
            _ => "",
        };
        let at = (0..r.tokens.len()).find(|at| matches!(word(at + 1), "ear" | "ears") && matches!(word(*at), "elf" | "elven" | "human"))?;
        let shown = if word(at) == "human" { "Human" } else { "Elf" };
        let rest = r.words().filter(|w| !matches!(*w, "ear" | "ears" | "elf" | "elven" | "human"));
        Some((shown, at, rest.collect::<Vec<_>>().join(" ")))
    };
    let mut kinds: HashMap<String, HashSet<&str>> = HashMap::new();
    for (shown, _, rest) in readings.iter().filter_map(|r| ears(r)).filter(|(_, _, rest)| !rest.is_empty()) {
        kinds.entry(rest).or_default().insert(shown);
    }
    kinds.retain(|_, own| own.len() > 1);
    if kinds.is_empty() {
        return;
    }
    for r in readings.iter_mut() {
        let Some((shown, at, _)) = ears(r).filter(|(_, _, rest)| kinds.contains_key(rest)) else {
            continue;
        };
        let r = Arc::make_mut(r);
        let words: Vec<String> = r
            .tokens
            .splice(at..at + 2, [Tok::Value(r.values.len())])
            .filter_map(|t| match t {
                Tok::Word(w) => Some(w),
                _ => None,
            })
            .collect();

        r.values.push(Value {
            key: Key::Named(EARS),
            text: shown.into(),
            label: EARS.into(),
            form: Form::Lone,
            left: false,
            words,
        });
    }
}

/// Counts by every letter of a series: of four letters or more, two of them
/// none that says a size, a side or a gender.
fn letter_series(readings: &mut [&mut Arc<Reading>]) {
    let counted = |v: &Value| v.key == Key::Named(NUMBER) && is_letter(&v.text.to_lowercase());
    if !readings.iter().any(|r| r.values.iter().any(counted)) {
        return;
    }
    // the letter that ends a name, and the name without it
    let ended = |r: &Reading| -> Option<(char, String)> {
        let letter = |w: &str| w.chars().next().filter(|_| is_letter(w)).map(|c| c.to_ascii_uppercase());
        match r.tokens.last()? {
            Tok::Word(w) => {
                let own = letter(w)?;
                let key = r.key(&[], true);
                Some((own, key.strip_suffix(w.as_str())?.trim_end().to_string()))
            }
            Tok::Value(v) => match r.values.get(*v)?.words.as_slice() {
                [w] => Some((letter(w)?, r.key(&[], true))),
                _ => None,
            },
            Tok::Extra => None,
        }
    };
    let mut series: HashMap<String, HashSet<char>> = HashMap::new();
    for (letter, key) in readings.iter().filter_map(|r| ended(r)) {
        series.entry(key).or_default().insert(letter);
    }
    series.retain(|_, own| own.len() > 3 && own.iter().filter(|c| !"SMLRF".contains(**c)).count() > 1);
    if series.is_empty() {
        return;
    }
    for r in readings.iter_mut() {
        let Some((letter, _)) = ended(r).filter(|(_, key)| series.contains_key(key)) else {
            continue;
        };
        let r = Arc::make_mut(r);
        let text = letter.to_string();
        let value = Value {
            key: Key::Named(NUMBER),
            text: text.clone(),
            label: NUMBER.into(),
            form: Form::Lone,
            left: false,
            words: vec![text.to_lowercase()],
        };
        match r.tokens.last() {
            Some(Tok::Value(v)) => {
                let v = *v;
                if let Some(own) = r.values.get_mut(v) {
                    *own = value;
                }
            }
            _ => {
                r.tokens.pop();
                r.tokens.push(Tok::Value(r.values.len()));
                if let Some(part) = r.title.last_mut()
                    && part.words.last() == value.words.first()
                {
                    part.words.pop();
                    for shown in [&mut part.text, &mut part.full] {
                        let end = shown.trim_end_matches(char::is_alphabetic).trim_end().len();
                        shown.truncate(end);
                    }
                }
                r.values.push(value);
            }
        }
    }
}

fn letters(readings: &mut [&mut Arc<Reading>]) {
    let letter = |r: &Reading| {
        r.values
            .iter()
            .position(|v| v.key == Key::Named(NUMBER) && v.text.starts_with(|c: char| c.is_ascii_alphabetic()))
    };
    let mut seen: HashMap<String, HashSet<String>> = HashMap::new();
    for r in readings.iter() {
        if let Some(v) = letter(r) {
            seen.entry(r.key(&[], true)).or_default().insert(r.values[v].text.clone());
        }
    }
    if seen.is_empty() {
        return;
    }
    for r in readings.iter_mut() {
        if let Some(v) = letter(r)
            && seen.get(&r.key(&[], true)).is_none_or(|own| own.len() < 2)
        {
            give_back(Arc::make_mut(r), v);
        }
    }
}

/// The sizes of the things of one name.
fn sizes_by_name(readings: &[&mut Arc<Reading>]) -> HashMap<String, HashSet<String>> {
    let mut sizes: HashMap<String, HashSet<String>> = HashMap::new();
    for r in readings {
        let own = r.values.iter().filter(|v| v.key == Key::Label("size".into()));
        for v in own.filter(|v| is_size(&v.text.to_lowercase())) {
            sizes.entry(r.key(&[], true)).or_default().insert(v.text.to_lowercase());
        }
    }
    sizes
}

/// The names, each with a body, where an "M" behind that body is a size and
/// no man's body: the name comes in an L, an XXL or a larger size too. Not
/// where the body has a woman's version ("Legacy F"), nor by an "L" that is
/// the left one beside an "R". Where the body comes without a size as well
/// ("Legacy"), the larger size must be its own.
fn sized_bodies(readings: &[&mut Arc<Reading>]) -> HashSet<(String, Option<Brand>)> {
    let man = |b: &&BodyName| b.letter && b.shape == fit::MALE;
    let mut names: HashMap<String, (HashSet<Option<Brand>>, Vec<&Reading>)> = HashMap::new();
    for r in readings {
        let own = names.entry(r.key(&[], true)).or_default();
        own.0.extend(r.bodies.iter().filter(man).map(|b| b.brand));
        own.1.push(r);
    }
    let mut out = HashSet::new();
    for (name, (brands, own)) in names {
        let right = own.iter().any(|r| r.values.iter().any(|v| v.key == Key::Side && v.words == ["r"]));
        let size = |r: &Reading| {
            let sizes = r.values.iter().filter(|v| v.key == Key::Label("size".into()) && !(right && v.left));
            sizes.filter_map(|v| size_rank(&v.text.to_lowercase())).max()
        };
        let larger: Vec<&Reading> = own.iter().copied().filter(|r| size(r) > size_rank("m")).collect();
        if larger.is_empty() {
            continue;
        }
        for brand in brands {
            let has = |r: &Reading, test: fn(&BodyName) -> bool| r.bodies.iter().any(|b| b.brand == brand && test(b));
            let mut pieces = own.iter().filter(|r| !r.hud && !r.alpha);
            let plain = pieces.clone().any(|r| size(r).is_none() && has(r, |b| !b.letter));
            if !pieces.any(|r| has(r, |b| b.female)) && (!plain || larger.iter().any(|r| has(r, |_| true))) {
                out.insert((name.clone(), brand));
            }
        }
    }
    out
}

/// Reads the body letters that are sizes after all as the size: an "M"
/// beside an S or an L, an "LG" beside an SM.
fn letter_sizes(readings: &mut [&mut Arc<Reading>]) {
    if !readings.iter().any(|r| r.bodies.iter().any(|b| b.letter)) {
        return;
    }
    let sizes = sizes_by_name(readings);
    let sized = sized_bodies(readings);
    for r in readings.iter_mut().filter(|r| r.bodies.iter().any(|b| b.letter)) {
        let mut body = (r.key(&[], true), None);
        let Some(own) = sizes.get(&body.0) else {
            continue;
        };
        let has = |size: &str| own.contains(size);
        let large = has("sm") || has("md");
        let medium = ["xs", "s", "xl"].into_iter().any(has);
        let r = Arc::make_mut(r);
        let mut found: Vec<&str> = Vec::new();
        r.bodies.retain_mut(|b| {
            let man = b.shape == fit::MALE;
            body.1 = b.brand;
            if !b.letter || !(if man { medium || sized.contains(&body) } else { large }) {
                return true;
            }
            b.letter = false;
            b.shape.clear();
            b.shape_text.clear();
            b.text.clone_from(&b.brand_text);
            found.push(if man { "M" } else { "LG" });
            man
        });
        for text in found {
            r.values.push(Value {
                key: Key::Label("size".into()),
                text: text.into(),
                label: "Size".into(),
                form: Form::Lone,
                left: false,
                words: vec![text.to_lowercase()],
            });
            r.tokens.push(Tok::Value(r.values.len() - 1));
        }
    }
}

/// "Legacy Male (m)" says twice whose body it is: the "m" is no size where
/// the thing comes in no other one.
fn men_twice(readings: &mut [&mut Arc<Reading>]) {
    let twice = |r: &Reading| {
        let man = !r.bodies.is_empty() && r.bodies.iter().all(|b| b.shape == fit::MALE && !b.letter);
        let size = |v: &Value| v.key == Key::Label("size".into()) && v.text == "m";
        r.values.iter().position(size).filter(|_| man)
    };
    if !readings.iter().any(|r| twice(r).is_some()) {
        return;
    }
    let sizes = sizes_by_name(readings);
    for r in readings.iter_mut() {
        if let Some(at) = twice(r)
            && sizes.get(&r.key(&[], true)).is_some_and(|own| own.len() == 1)
        {
            let r = Arc::make_mut(r);
            if let Some(v) = r.values.get_mut(at) {
                v.words.clear();
            }
            give_back(r, at);
        }
    }
}

fn men(readings: &mut [&mut Arc<Reading>]) {
    // "Boots (F)" beside "Boots (M)", "Boots F" beside "Boots M"
    let size = Key::Label("size".into());
    let woman = |v: &Value| (v.key == Key::Named(GENDER) && v.text == "Female") || (v.key == Key::Named(NUMBER) && v.text == "F");
    let man = |v: &Value| v.key == size && v.text.eq_ignore_ascii_case("m");
    let women: HashSet<String> = readings
        .iter()
        .filter(|r| r.values.iter().any(woman))
        .map(|r| r.key(&[], true))
        .collect();
    if !women.is_empty() {
        let sizes = sizes_by_name(readings);
        for r in readings.iter_mut().filter(|r| r.values.iter().any(|v| woman(v) || man(v))) {
            let key = r.key(&[], true);
            let only = |own: &HashSet<String>| own.len() == 1 && own.contains("m");
            if !women.contains(&key) || !sizes.get(&key).is_some_and(only) {
                continue;
            }
            for v in Arc::make_mut(r).values.iter_mut().filter(|v| woman(v) || man(v)) {
                v.text = if man(v) { "Male" } else { "Female" }.into();
                v.key = Key::Named(GENDER);
                v.label = GENDER.into();
            }
        }
    }
    // a woman's version beside the plain one
    if !readings.iter().any(|r| r.bodies.iter().any(|b| b.female)) {
        return;
    }
    let mut both: HashMap<(String, Option<Brand>), (bool, bool)> = HashMap::new();
    for r in readings.iter().filter(|r| !r.hud && !r.alpha) {
        for b in r.bodies.iter().filter(|b| b.shape.is_empty()) {
            let own = both.entry((r.key(&[], true), b.brand)).or_default();
            if b.female {
                own.0 = true;
            } else {
                own.1 = true;
            }
        }
    }
    both.retain(|_, own| *own == (true, true));
    if both.is_empty() {
        return;
    }
    for r in readings.iter_mut().filter(|r| !r.hud && !r.alpha) {
        let key = r.key(&[], true);
        if !r
            .bodies
            .iter()
            .any(|b| b.shape.is_empty() && both.contains_key(&(key.clone(), b.brand)))
        {
            continue;
        }
        for b in Arc::make_mut(r).bodies.iter_mut().filter(|b| b.shape.is_empty()) {
            if b.female {
                b.shape_text = "F".into();
                b.text = format!("{} F", b.brand_text);
            } else {
                b.shape = fit::MALE.into();
            }
        }
    }
}

/// Whom a name or a folder is for by a word anywhere in it: a man's
/// (`true`), a woman's, `None` when it says neither or both.
fn sex_of<'a>(words: impl Iterator<Item = &'a str>) -> Option<bool> {
    let (mut man, mut woman) = (false, false);
    let mut last = "";
    for w in words {
        match w {
            "mens" | "men's" | "men" | "male" | "males" | "guys" | "homme" | "herren" => man = true,
            "womens" | "women's" | "women" | "female" | "females" | "ladies" | "femme" | "damen" => woman = true,
            "him" => man |= last == "for",
            "her" => woman |= last == "for",
            _ => {}
        }
        last = w;
    }
    (man != woman).then_some(man)
}

/// A body whose maker has one for men too is the man's in a man's product
/// ("Mens Jeans - Legacy", a folder "Boxers for Men", the "Legacy" beside a
/// "Jake" alone) and the woman's in a woman's, unless a body only women have
/// comes in it too.
fn for_one_sex(readings: &mut [&mut Arc<Reading>], folder: &str) {
    // the Kario is a man's body as it is
    let kario = |b: &BodyName| b.brand == Some(Brand::Kario);
    let open = |b: &BodyName| b.shape.is_empty() && !b.female && b.brand.is_some_and(Brand::for_men) && !kario(b);
    if !readings.iter().any(|r| r.bodies.iter().any(open)) {
        return;
    }
    let lower = folder.to_lowercase();
    let place = sex_of(lower.split(|c: char| !c.is_alphanumeric() && c != '\''));
    let said = |r: &Reading| {
        let gender = r.values.iter().filter(|v| v.key == Key::Named(GENDER));
        let gender = gender.map(|v| if v.text == "Male" { "male" } else { "female" });
        sex_of(r.words().chain(gender))
    };
    // by product: a body only women have, one only men have
    let mut models: HashMap<(String, Option<bool>), (bool, bool)> = HashMap::new();
    for r in readings.iter().filter(|r| !r.bodies.is_empty()) {
        let own = models.entry((r.key(&[], true), said(r))).or_default();
        for b in &r.bodies {
            if kario(b) {
                own.1 = true;
                continue;
            }
            own.0 |= b.female || b.brand.is_some_and(|b| !b.for_men()) || !(b.shape.is_empty() || fit::mens(&b.shape));
            own.1 |= b.shape != fit::MALE && fit::mens(&b.shape);
        }
    }
    let hers = models.values().any(|(woman, _)| *woman);
    for r in readings.iter_mut().filter(|r| r.bodies.iter().any(open)) {
        let own = said(r);
        let (woman, man) = models.get(&(r.key(&[], true), own)).copied().unwrap_or_default();
        let his = match own.or(place.filter(|his| !(*his && hers))) {
            Some(true) => !woman,
            Some(false) => false,
            None => man && !woman,
        };
        if !his && own.or(place) != Some(false) {
            continue;
        }
        for b in Arc::make_mut(r).bodies.iter_mut().filter(|b| open(b)) {
            if his {
                b.shape = fit::MALE.into();
            } else {
                b.female = true;
            }
        }
    }
    // the body now says it: no "Legacy M Male"
    let gender = |r: &Reading| r.values.iter().position(|v| v.key == Key::Named(GENDER));
    let told = |r: &Reading, at: usize| {
        let man = r.values.get(at).is_some_and(|v| v.text == "Male");
        !r.bodies.is_empty() && r.bodies.iter().all(|b| fit::mens(&b.shape) == man)
    };
    let untold: HashSet<String> = readings
        .iter()
        .filter(|r| gender(r).is_some_and(|at| !told(r, at)))
        .map(|r| r.key(&[], true))
        .collect();
    for r in readings.iter_mut() {
        if let Some(at) = gender(r)
            && !untold.contains(&r.key(&[], true))
        {
            let r = Arc::make_mut(r);
            if let Some(v) = r.values.get_mut(at) {
                v.words.clear();
            }
            give_back(r, at);
        }
    }
}

fn models(readings: &mut [&mut Arc<Reading>]) {
    // the word that would be a body: a woman's name at the end, a shape's
    // word wherever it stands
    let named = |r: &Reading| {
        if !r.bodies.is_empty() {
            return None;
        }
        r.tokens.iter().enumerate().find_map(|(at, tok)| match tok {
            Tok::Word(w) => match fit::shape(w).filter(|key| own_shape(key)) {
                Some(key) => Some((at, fit::shape_brand(key)?, key)),
                None => fit::model(w)
                    .filter(|(_, key)| at + 1 == r.tokens.len() && !key.is_empty())
                    .map(|(brand, key)| (at, brand, key)),
            },
            _ => None,
        })
    };
    if !readings.iter().any(|r| named(r).is_some()) {
        return;
    }
    let others: HashSet<String> = readings.iter().filter(|r| !r.bodies.is_empty()).map(|r| r.key(&[], true)).collect();
    for r in readings.iter_mut() {
        let Some((at, brand, key)) = named(r) else {
            continue;
        };
        let mut own = (***r).clone();
        let Tok::Word(word) = own.tokens.remove(at) else {
            continue;
        };
        if !others.contains(&own.key(&[], true)) {
            continue;
        }
        let mut chars = word.chars();
        let text = chars
            .next()
            .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
            .unwrap_or_default();
        own.bodies.push(BodyName {
            brand: Some(brand),
            shape: key.to_string(),
            text: text.clone(),
            brand_text: brand.name().to_string(),
            shape_text: text,
            ..BodyName::default()
        });
        **r = Arc::new(own);
    }
}

fn materials(readings: &mut [&mut Arc<Reading>]) {
    let lit = |r: &Reading| r.values.iter().any(|v| v.key == Key::Named(LOOK));
    let legacy = |b: &BodyName| b.brand == Some(Brand::Legacy) && b.shape.is_empty() && !b.female;
    let worn = |r: &Reading| r.hair || r.extra.is_some() || r.words().any(|w| piece(w) || FOOT.contains(&w));
    let beside = readings.iter().any(|r| lit(r) && r.bodies.is_empty());
    if beside && readings.iter().all(|r| r.bodies.iter().all(legacy) && !worn(r)) {
        for r in readings.iter_mut().filter(|r| !r.bodies.is_empty()) {
            Arc::make_mut(r).bodies.clear();
        }
    }
}

/// Whether a folder holds only a product's HUDs or alphas ("HUD",
/// "Alphas", "Masks and Alphas"): it joins the product's card.
pub fn hud_folder(name: &str) -> bool {
    let words = tokenize(name);
    let mut any = false;
    for w in words.iter().filter(|w| !w.sign) {
        match w.lower.as_str() {
            "hud" | "huds" | "alpha" | "alphas" | "layer" | "layers" | "applier" | "appliers" | "texture" | "textures" => any = true,
            // "Mask" alone is a mask
            "mask" | "masks" | "and" | "kit" => {}
            l if noise_word(l) || is_number(l) || is_version(l) => {}
            _ => return false,
        }
    }
    any
}

/// Whether a folder is where the user keeps their own copies of a
/// product's pieces: "#variations", "My Variations".
pub fn variations_folder(name: &str) -> bool {
    let lower = name.trim().trim_start_matches('#').trim().to_lowercase();
    matches!(lower.as_str(), "variations" | "variation" | "my variations" | "variants")
}

/// A sorting folder of the user's ("#hair", "#clothing"): never a product.
pub fn sorting_folder(name: &str) -> bool {
    name.trim_start().starts_with('#') && !variations_folder(name)
}

/// The words of a folder's name that only a product's name has, without
/// the store's: two folders sharing one belong to one product ("Moss
/// Society - Pela Crown" inside "Moss Society - Pela Hair").
pub fn name_words(name: &str) -> Vec<String> {
    let reading = read(name);
    let store = reading.store_words();
    let mixed = name.chars().any(char::is_lowercase);
    let mut out: Vec<String> = Vec::new();
    for mut w in tokenize(name) {
        w.atom = atom(&w, mixed);
        if distinctive(&w) && !store.contains(&w.lower) && !out.contains(&w.lower) && reading.words().any(|k| k == w.lower) {
            out.push(w.lower);
        }
    }
    out
}

/// Whether two values are the same but for how they are written ("+",
/// "Boobs +").
pub fn same_value(a: &str, b: &str) -> bool {
    let sign = |text: &str| matches!(value_rank(text), (1, _));
    a.eq_ignore_ascii_case(b) || (sign(a) && sign(b) && value_rank(a) == value_rank(b))
}

/// The order of a row's values: none first, then signs ("-", "Boobs",
/// "+", "Boobs ++"), sizes (XS to 5XL), heights of the foot, numbers, the rest by
/// name.
pub fn value_cmp(a: &str, b: &str) -> Ordering {
    value_rank(a).cmp(&value_rank(b)).then_with(|| natural_order::cmp(a, b))
}

fn value_rank(text: &str) -> (u8, i64) {
    let lower = text.trim().to_lowercase();
    if lower.is_empty() {
        return (0, 0);
    }
    if lower.chars().all(|c| c == '+' || c == '-') {
        let plus = lower.chars().filter(|c| *c == '+').count() as i64;
        let minus = lower.chars().filter(|c| *c == '-').count() as i64;
        return (1, plus - minus);
    }
    if let Some(rest) = CHEST.iter().filter_map(|w| lower.strip_prefix(w)).min_by_key(|rest| rest.len())
        && rest.trim().chars().all(|c| c == '+' || c == '-')
    {
        return if rest.is_empty() { (1, 0) } else { value_rank(rest) };
    }
    if let Some(rank) = written_size(&lower) {
        return (2, i64::from(rank));
    }
    let word = lower.split(' ').next().unwrap_or(&lower);
    if lower == "no feet" {
        return (3, -1);
    }
    if let Some(at) = FEET.iter().position(|f| *f == word) {
        return (3, at as i64);
    }
    let digits: String = lower.chars().take_while(char::is_ascii_digit).collect();
    if let Ok(n) = digits.parse::<i64>() {
        return (4, n);
    }
    (5, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(r: &Reading) -> Vec<(Key, String)> {
        r.values.iter().map(|v| (v.key.clone(), v.text.clone())).collect()
    }

    fn label(name: &str) -> Key {
        Key::Label(name.into())
    }

    /// Each body as "text|shape's key".
    fn bodies_of(r: &Reading) -> Vec<String> {
        r.bodies.iter().map(|b| format!("{}|{}", b.text, b.shape)).collect()
    }

    /// A name's bodies (`bodies_of`), checking that they left the name `key`.
    fn fits(name: &str, key: &str) -> Vec<String> {
        let r = read(name);
        assert_eq!(r.key(&[], true), key, "{name}");
        bodies_of(&r)
    }

    /// The readings of a product's items once they are settled together.
    fn settled(folder: &str, names: &[&str]) -> Vec<Reading> {
        let mut all: Vec<Arc<Reading>> = names.iter().map(|n| Arc::new(read(n))).collect();
        settle(&mut all.iter_mut().collect::<Vec<_>>(), folder);
        all.iter().map(|r| (**r).clone()).collect()
    }

    fn named(row: &'static str, text: &str) -> (Key, String) {
        (Key::Named(row), text.into())
    }

    #[test]
    fn a_store_tag_the_noise_and_a_body_in_brackets() {
        let r = read("{LUMA*ROSE} Vela Dress - BLUE (LegacyPerky)");
        assert_eq!(r.store.as_deref(), Some("LUMA*ROSE"));
        assert_eq!(r.key(&[], false), "vela dress blue");
        assert_eq!(r.bodies.len(), 1);
        assert_eq!(r.bodies[0].brand, Some(Brand::Legacy));
        assert_eq!(r.bodies[0].shape, "perky");
        assert_eq!(r.title_text(false).as_deref(), Some("Vela Dress - BLUE"));
        let alpha = read("{LUMA*ROSE} Vela Dress - ALPHA (Legacy/LPerky)");
        assert!(alpha.alpha);
        assert_eq!(alpha.bodies.len(), 2, "one alpha for both bodies");
        assert_eq!(alpha.bodies[1].shape, "perky");
        let boxed = read("{LUMA*ROSE} Vela Dress - BLUE (add) (unpacked) (1.7.1)");
        assert_eq!(boxed.key(&[], false), "vela dress blue");
        assert!(boxed.values.is_empty() && boxed.bodies.is_empty());
        assert_eq!(read("(ADD ME)Vela Dress // Solids").store, None, "a noise tag is no store");
    }

    #[test]
    fn a_maker_s_code_is_a_body_among_bodies_only() {
        assert_eq!(fits("Vela Heels (RB)", "vela heels"), ["Reborn|"]);
        assert_eq!(fits("Vela Heels (KP)", "vela heels"), ["Kupra|"]);
        assert_eq!(fits("Vela Heels (ML-X)", "vela heels"), ["Maitreya|larax"]);
        assert_eq!(fits("Vela Heels [eB. Reborn]", "vela heels"), ["Reborn|"]);
        assert_eq!(fits("Vela_Jacket(Black)_MT_DEMO", "vela jacket black demo"), ["Maitreya|"]);
        assert_eq!(fits("Vela_Jacket(Black)_Freya_DEMO", "vela jacket black demo"), ["Freya|freya"]);
        assert!(fits("Rocky MT Skybox", "rocky mt skybox").is_empty());
        assert!(fits("TMP upload", "tmp upload").is_empty());
        assert_eq!(read("[MT] Vela Dress").store.as_deref(), Some("MT"), "a store in front");
    }

    #[test]
    fn the_kario_is_a_man_s_body_with_its_own_shapes() {
        assert_eq!(fits("Kario Flex - Vela Trunks", "vela trunks"), ["Kario Flex|flex"]);
        assert_eq!(fits("Vela Trunks (Kario)", "vela trunks"), ["Kario|"]);
        // beside it a Legacy of the same thing is the man's
        let trunks = settled("Vela Trunks", &["Vela Trunks (Kario)", "Vela Trunks (Legacy)"]);
        assert_eq!(bodies_of(&trunks[0]), ["Kario|"]);
        assert_eq!(bodies_of(&trunks[1]), ["Legacy|male"]);
    }

    #[test]
    fn a_body_anywhere_in_the_name_and_joined_with_plus_or_slash() {
        let r = read("{Corvid}Tessa Top ~ Legacy ~ Fatpack");
        assert_eq!(r.key(&[], false), "tessa top");
        assert_eq!(r.bodies[0].brand, Some(Brand::Legacy));
        let both = read("Tessa Top - Lara+V-Tech");
        assert_eq!(
            bodies_of(&both),
            ["Lara V-Tech|vtech"],
            "that chest on the body before it, no second body"
        );
        let slash = read("Tessa Top - Lara/Petite");
        assert_eq!(slash.bodies.len(), 2);
        assert_eq!(slash.bodies[1].brand, Some(Brand::Maitreya));
        assert_eq!(slash.bodies[1].shape, "petite");
        let shape = read("Glow Bra by KRA (Legacy Push Up)");
        assert_eq!(shape.bodies[0].brand, Some(Brand::Legacy));
        assert_eq!(shape.bodies[0].shape, "pushup");
        assert_eq!(shape.bodies[0].shape_text, "Push Up");
        let new = read("Glow Bra by KRA (Reborn Sculpted)");
        assert_eq!(new.bodies[0].shape, "sculpted", "words beside a body in brackets are its shape");
        let joy = read("Glow Bra by KRA (Reborn Juicy Boobs)");
        assert_eq!(joy.bodies[0].shape, "juicyboob");
        assert!(joy.values.is_empty(), "Boobs of Juicy Boobs is no chest label");
        let dotted = read("Glow Bra - L. PERKY");
        assert_eq!(dotted.bodies[0].brand, Some(Brand::Legacy));
        assert_eq!(dotted.store, None, "a single letter before a dot is no store");
        let pair = read("Glow Bra (Legacy Perky)");
        assert_eq!(pair.bodies[0].shape, "perky");
        assert_eq!(pair.bodies[0].text, "Legacy Perky");
    }

    #[test]
    fn whom_a_body_is_cut_for_is_no_word_of_the_name_and_no_size() {
        for name in [
            "Vela Dress (Legacy F)",
            "Vela Dress LegacyF",
            "Vela Dress (Legacy (f))",
            "Vela Dress - Legacy - F",
            "Vela Dress - Legacy Female",
        ] {
            assert_eq!(fits(name, "vela dress"), ["Legacy|"], "{name}");
            assert!(read(name).bodies[0].female && read(name).values.is_empty(), "{name}");
        }
        assert_eq!(fits("Vela Dress (Legacy F Perky)", "vela dress"), ["Legacy Perky|perky"]);
        assert_eq!(fits("Vela Boots (Legacy M)", "vela boots"), ["Legacy M|male"]);
        assert_eq!(fits("Vela Boots - Legacy Male", "vela boots"), ["Legacy Male|male"]);
        assert_eq!(fits("Vela Boots [gen.x classic]", "vela boots"), ["gen.x classic|classic"]);
        assert_eq!(fits("Vela Boots - Legacy Classic", "vela boots classic"), ["Legacy|"]);
        for name in ["Vela Kiss [FEMALE HEAD]", "Vela Kiss (Female Version)", "Vela Kiss [Female]"] {
            assert_eq!(values(&read(name)), vec![named(GENDER, "Female")], "{name}");
            assert_eq!(read(name).key(&[], true), "vela kiss", "{name}");
        }
        assert!(read("Vela Kiss (Female Jacket)").key(&[], true).contains("jacket"));
        assert!(read("Vela Boots (Legacy M)").values.is_empty(), "M behind a body is no size");
        let size = read("Vela Boots (Maitreya M)");
        assert_eq!(values(&size), vec![(label("size"), "M".into())], "nobody makes a man's Maitreya");
    }

    #[test]
    fn a_body_in_every_spelling() {
        assert_eq!(fits("Vela Top (Maitreya X)", "vela top"), ["Maitreya X|larax"]);
        assert_eq!(fits("Vela Top (MaitreyaX Petite)", "vela top"), ["MaitreyaX Petite|laraxpetite"]);
        assert_eq!(fits("Vela Top PETTITE X", "vela top"), ["LaraX Petite|laraxpetite"]);
        assert_eq!(fits("Vela Top (PetiteX)", "vela top"), ["LaraX Petite|laraxpetite"]);
        assert_eq!(fits("Vela Top - MaitreyaOG", "vela top"), ["Maitreya|"]);
        assert_eq!(fits("Vela Top - m.lara", "vela top"), ["lara|"]);
        assert_eq!(fits("Vela Top - Petite Lara", "vela top"), ["Lara Petite|petite"]);
        assert_eq!(fits("Vela Top L. BOMBSHELL", "vela top"), ["Legacy BOMBSHELL|bombshell"]);
        assert_eq!(fits("Vela Top (E.Reborn Mounds)", "vela top"), ["E.Reborn Mounds|mound"]);
        assert_eq!(fits("Vela Top (Reborn Juicy Rolls)", "vela top"), ["Reborn Juicy Rolls|juicyroll"]);
        assert_eq!(fits("Vela Top (Reborn Juicy)", "vela top"), ["Reborn Juicy|juicyboob"]);
        assert_eq!(fits("Vela Top - Reborn Teacups", "vela top"), ["Reborn Teacups|teacup"]);
        assert_eq!(
            fits("Vela Top (Legacy Nerido push-up)", "vela top"),
            ["Legacy Nerido push-up|nerido"]
        );
        assert_eq!(fits("Vela Top (Legacy - Flat Chest)", "vela top"), ["Legacy Flat Chest|flat"]);
        assert_eq!(fits("Vela Top [HOURGLASS]", "vela top"), ["HOURGLASS|hourglass"]);
        assert_eq!(fits("Vela Top (SLink Physique)", "vela top"), ["SLink Physique|physique"]);
        assert_eq!(fits("Vela Top [Perky]", "vela top"), ["Perky|perky"]);
        assert_eq!(read("Vela Top [Perky]").bodies[0].brand, Some(Brand::Legacy));
        assert_eq!(fits("Vela Top LG", "vela top"), ["Legacy|"]);
        assert_eq!(fits("Vela Top for Legacy only", "vela top"), ["Legacy|"]);
        assert_eq!(
            fits("Vela Top (Legacy/Perky, Reborn or Kupra)", "vela top"),
            ["Legacy|", "Perky|perky", "Reborn|", "Kupra|"]
        );
        assert_eq!(fits("Vela Top (Legacy/P)", "vela top"), ["Legacy|", "P|perky"]);
    }

    #[test]
    fn the_name_of_a_body_may_be_a_word_of_the_product() {
        assert!(fits("Lara Hair - Rigged", "lara hair").is_empty());
        assert!(fits("Vela Lara Earrings", "vela lara earrings").is_empty());
        assert!(fits("Perky Bunny Dress", "perky bunny dress").is_empty());
        assert!(fits("Petite Fleur Skirt", "petite fleur skirt").is_empty());
        assert!(fits("Hourglass Skirt", "hourglass skirt").is_empty());
        assert!(fits("LG Vela Skirt", "lg vela skirt").is_empty());
        assert_eq!(fits("Legacy Bomber - Maitreya", "legacy bomber"), ["Maitreya|"]);
        assert_eq!(fits("Lara Boots - Black [maitreya]", "lara boots black"), ["maitreya|"]);
        assert_eq!(fits("Lara Boots - Black [legacy]", "lara boots black"), ["legacy|"]);
        assert_eq!(
            fits("Legacy Vela Harness", "vela harness"),
            ["Legacy|"],
            "in front of a piece cut for a body"
        );
    }

    #[test]
    fn the_height_of_the_foot() {
        let feet = |name: &str| {
            let r = read(name);
            r.values.iter().find(|v| v.key == Key::Named(FEET_ROW)).map(|v| v.text.clone())
        };
        assert_eq!(feet("Vela Heels - High").as_deref(), Some("High"));
        assert_eq!(feet("Vela Heels (Legacy) Mid 1").as_deref(), Some("Mid 1"));
        assert_eq!(feet("Vela Heels High (Legacy)").as_deref(), Some("High"));
        assert_eq!(feet("Vela Stockings [No Feet]").as_deref(), Some("No feet"));
        assert_eq!(feet("Vela Stockings - Ballet Feet").as_deref(), Some("Ballet"));
        assert_eq!(feet("Vela Low Boots (Legacy)"), None, "low boots are called so");
        assert_eq!(feet("Vela Skirt (Legacy) *High*"), None, "a skirt has no foot");
        assert_eq!(values(&read("Vela Skirt (Legacy) *High*")), vec![(Key::Further, "High".into())]);
        assert!(read("Vela High Waist Skirt - Low Rise").values.is_empty(), "a word among others");
        let flat = read("Vela Sandals (Lara Flat)");
        assert_eq!(values(&flat), vec![named("Feet", "Flat")], "of the foot, not of the chest");
        assert_eq!(bodies_of(&flat), ["Lara|"]);
        assert_eq!(bodies_of(&read("Vela Top (Lara Flat)")), ["Lara Flat|flat"]);
        let soft = read("Vela Stockings (Legacy Perky Soft Thighs - Low)");
        assert_eq!(values(&soft), vec![named("Thighs", "Soft"), named("Feet", "Low")]);
        assert_eq!(bodies_of(&soft), ["Legacy Perky|perky"]);
        let maker = read("Vela Stockings - Lara Quill Soft Thighs");
        assert_eq!((maker.key(&[], true).as_str(), maker.values.len()), ("vela stockings", 1));
        let mut order = vec!["Ballet", "Mid 2", "Flat", "", "High", "No feet", "Mid 1", "Low", "Bare", "Ouch"];
        order.sort_by(|a, b| value_cmp(a, b).then_with(|| a.cmp(b)));
        assert_eq!(
            order,
            ["", "No feet", "Bare", "Flat", "Low", "Mid 1", "Mid 2", "High", "Ouch", "Ballet"]
        );
    }

    #[test]
    fn full_bright_is_a_look_and_a_head_has_its_model() {
        assert_eq!(values(&read("FB // Vela Necklace")), vec![named("Look", "FB")]);
        assert_eq!(values(&read("Vela Necklace [FB]")), vec![named("Look", "FB")]);
        assert_eq!(read("Vela FB Necklace").key(&[], true), "vela fb necklace");
        let texts = |name: &str| -> Vec<String> { values(&read(name)).into_iter().map(|(_, text)| text).collect() };
        assert_eq!(texts("Vela Candy (Genus Morph F)"), ["Genus Morph"]);
        assert_eq!(texts("Vela Candy (Genus Morphtoon F)"), ["Genus Morphtoon"]);
        assert!(!texts("Genus Morph - Vela Candy").contains(&"Genus Morph".to_string()));
        assert!(head_value("Genus Morphtoon") && !head_value("Vela Morph"));
    }

    #[test]
    fn pbr_the_mesh_head_and_the_ears() {
        assert_eq!(values(&read("Vela Necklace (PBR)")), vec![named("Look", "PBR")]);
        assert_eq!(values(&read("Vela Necklace [Hard PBR]")), vec![named("Look", "Hard PBR")]);
        for plain in [
            "Vela Necklace",
            "Vela Necklace (NO PBR)",
            "Vela Necklace [BP]",
            "Vela Necklace - Legacy Material",
        ] {
            let r = read(plain);
            assert!(r.values.is_empty() && r.bodies.is_empty(), "{plain}");
            assert_eq!(r.key(&[], true), "vela necklace", "{plain}");
        }
        assert_eq!(read("PBR").key(&[], true), "pbr", "a name of nothing else keeps it");
        let head = |text: &str| (Key::Pair("head"), text.to_string());
        assert_eq!(
            values(&read("Vela Earrings (EvoX Elf F)")),
            vec![head("Lelutka EvoX"), named("Ears", "Elf")]
        );
        assert_eq!(
            values(&read("Vela Earrings - lel evo - human ears")),
            vec![head("Lelutka EvoX"), named("Ears", "Human")]
        );
        assert_eq!(values(&read("Vela Earrings { HDPRO F }")), vec![head("Catwa HDPRO")]);
        assert_eq!(values(&read("Vela Earrings [EvoX/Genus]")), vec![head("Lelutka EvoX / Genus")]);
        assert_eq!(read("Vela Earrings (EvoX)").values[0].label, "Head");
        assert!(read("Vela Elf Ears - Pale").values.is_empty(), "the ears themselves");
        assert!(read("Vela Elf Dress").values.is_empty());
    }

    #[test]
    fn left_and_right_wherever_they_stand() {
        let side = |name: &str| {
            let r = read(name);
            assert!(r.values.iter().filter(|v| v.key == Key::Side).count() <= 1, "{name}");
            r.values.iter().find(|v| v.key == Key::Side).map(|v| (v.text.clone(), v.left))
        };
        assert_eq!(side("Vela Glove Left (Legacy)"), Some(("Left".into(), true)));
        assert_eq!(side("Vela Glove (Legacy Right)"), Some(("Right".into(), false)));
        assert_eq!(
            bodies_of(&read("Vela Glove (Legacy Right)")),
            ["Legacy|"],
            "no second shape of the body"
        );
        assert_eq!(side("Vela Glove (Legacy Perky) R PBR"), Some(("R".into(), false)));
        assert_eq!(side("Vela ArmLeft"), Some(("Left".into(), true)));
        assert_eq!(side("Vela Gloves - L & R"), None, "both in one");
        assert_eq!(read("Vela Gloves (Left and Right)").key(&[], true), "vela gloves");
        let part = read("Vela Hair - Left Part");
        assert_eq!(values(&part), vec![(Key::Further, "Left Part".into())], "how a hair falls");
        assert_eq!(side("Vela Lashes - Doe - Top"), Some(("Top".into(), true)));
        assert_eq!(side("Vela Lashes - Doe - Bottom"), Some(("Bottom".into(), false)));
        assert!(read("Vela Umbrella - Left").held && read("Vela Orb - Left Hand").held && read("Vela Watch (R)").held);
        assert!(!read("Rose Earrings - Left").held && !read("Vela Ring - Left Hand").held);
    }

    #[test]
    fn numbers_versions_and_the_grid_s_copies() {
        assert_eq!(values(&read("Vela Horn [15]")), vec![named("Number", "15")]);
        assert_eq!(
            values(&read("Vela Horn [-15]")),
            vec![named("Number", "-15")],
            "another thing than [15]"
        );
        assert_eq!(values(&read("Vela Tree 2")), vec![named("Number", "2")]);
        assert_eq!(values(&read("Vela Dress - V2")), vec![named("Version", "V2")]);
        assert_eq!(values(&read("Vela Dress - Version 3")), vec![named("Version", "V3")]);
        for name in [
            "Vela Dress - Set 3",
            "Vela Mint 2",
            "Vela 2 Dress",
            "Vela Dress v1.2",
            "Vela Dress - 2026",
        ] {
            assert!(read(name).values.is_empty(), "{name}");
        }
        assert_ne!(read("Vela Mint 2").key(&[], true), read("Vela Mint 1").key(&[], true));
        let heaps = settled("Vela Heaps", &["Vela Heap A", "Vela Heap B", "Vela Mound C"]);
        assert_eq!(values(&heaps[0]), vec![named("Number", "A")]);
        assert_eq!(heaps[2].key(&[], true), "vela mound c", "one letter alone is no series");
        let blush = settled("Vela Blush", &["Vela Blush 01", "Vela Blush 01 1", "Vela Blush 02"]);
        assert_eq!(blush[1].plain, blush[0].plain);
        assert_eq!(values(&blush[1]), vec![(Key::Colour, "01".into())]);
        let rocks = settled("Vela Rock", &["Vela Rock", "Vela Rock 1", "Vela Rock 2"]);
        assert_eq!(values(&rocks[1]), vec![named("Number", "1")], "the maker counts them");
    }

    #[test]
    fn a_product_s_names_settle_what_one_alone_leaves_open() {
        let bare = settled("Nova - Vela Dress", &["Legacy", "Legacy Perky", "Reborn"]);
        assert!(bare.iter().all(|r| r.key(&[], true) == "nova vela dress"), "called like the folder");
        assert_eq!(bodies_of(&bare[1]), ["Legacy Perky|perky"]);
        assert_eq!(bare[1].title_text(false).as_deref(), Some("Nova - Vela Dress"));

        let sizes = settled(
            "Vela Dress",
            &["Vela Dress (Legacy S)", "Vela Dress (Legacy M)", "Vela Boots (Legacy M)"],
        );
        assert_eq!(values(&sizes[1]), vec![(label("size"), "M".into())]);
        assert_eq!(bodies_of(&sizes[1]), ["Legacy|"]);
        assert_eq!(bodies_of(&sizes[2]), ["Legacy M|male"], "another thing's sizes say nothing");
        let large = settled("Vela Dress", &["Vela Dress SM", "Vela Dress LG"]);
        assert_eq!((values(&large[1]), large[1].bodies.len()), (vec![(label("size"), "LG".into())], 0));

        let both = settled(
            "Vela Boots",
            &["Vela Boots (Legacy F)", "Vela Boots (Legacy)", "Vela Socks (Legacy)"],
        );
        assert_eq!(bodies_of(&both[0]), ["Legacy F|"]);
        assert_eq!(bodies_of(&both[1]), ["Legacy|male"], "never worn by itself on a woman's body");
        assert_eq!(bodies_of(&both[2]), ["Legacy|"]);
        let gender = settled("Vela Boots", &["Vela Boots (F)", "Vela Boots (M)"]);
        assert_eq!(values(&gender[1]), vec![named("Gender", "Male")]);

        let names = settled(
            "Vela Dress",
            &["Vela Dress Freya", "Vela Dress Maitreya", "Perky Vela Dress", "Vela Skirt Freya"],
        );
        assert_eq!(bodies_of(&names[0]), ["Freya|freya"]);
        assert_eq!(bodies_of(&names[2]), ["Perky|perky"]);
        assert!(names[3].bodies.is_empty(), "nothing else is a Vela Skirt for a body");

        let lamp = settled("Vela Lamp", &["Vela Lamp (Legacy)", "Vela Lamp (PBR)"]);
        assert!(lamp[0].bodies.is_empty(), "the material of a thing nobody wears");
        let dress = settled("Vela Dress", &["Vela Dress (Legacy)", "Vela Dress (PBR)"]);
        assert_eq!(bodies_of(&dress[0]), ["Legacy|"]);
    }

    #[test]
    fn a_large_size_says_that_the_m_beside_it_is_one() {
        let first = |names: &[&str]| {
            let r = settled("Vela Dress", names).remove(0);
            (bodies_of(&r), values(&r))
        };
        let m = |body: &str| (vec![format!("{body}|")], vec![(label("size"), "M".to_string())]);
        for large in ["L", "XXL", "2XL", "XXXL", "4XL"] {
            for body in ["Legacy", "Reborn"] {
                let names = [format!("Vela Dress - {body} M"), format!("Vela Dress - {body} {large}")];
                assert_eq!(first(&[&names[0], &names[1]]), m(body), "{names:?}");
            }
        }
        let bodies = [
            "Vela Dress - Legacy M",
            "Vela Dress - Legacy L",
            "Vela Dress - Maitreya M",
            "Vela Dress - Maitreya L",
        ];
        assert_eq!(first(&bodies), m("Legacy"));
        assert_eq!(first(&[bodies[0], bodies[2], bodies[3]]), m("Legacy"));
        // a man's body beside the woman's or the plain one, whatever sizes
        // another body has
        for other in ["Vela Dress - Legacy F", "Vela Dress - Legacy"] {
            for names in [vec![bodies[0], other], vec![bodies[0], other, bodies[2], bodies[3]]] {
                assert_eq!(first(&names), (vec!["Legacy M|male".to_string()], vec![]), "{names:?}");
            }
        }
        // the left one of a pair is no size, another thing's sizes say nothing
        let pair = ["Vela Glove - Legacy M", "Vela Glove - Legacy L", "Vela Glove - Legacy R"];
        assert_eq!(first(&pair).0, ["Legacy M|male"]);
        assert_eq!(first(&[bodies[0], "Vela Boots - Legacy L"]).0, ["Legacy M|male"]);
    }

    #[test]
    fn a_series_of_letters_counts_by_every_letter() {
        let names = ["Marsh Reed A", "Marsh Reed B", "Marsh Reed K", "Marsh Reed M", "Marsh Reed"];
        let all = settled("Marsh Plants", &names);
        for (r, letter) in all.iter().zip(["A", "B", "K", "M"]) {
            assert_eq!(values(r), [named(NUMBER, letter)]);
            assert_eq!(r.title_text(false).as_deref(), Some("Marsh Reed"));
        }
        assert!(all[4].values.is_empty());
        // sizes beside a lone letter are no series
        let all = settled("Marsh Sash", &["Marsh Sash S", "Marsh Sash M", "Marsh Sash L", "Marsh Sash B"]);
        assert_eq!(values(&all[1]), [(label("size"), "M".into())]);
    }

    #[test]
    fn labels_with_values_make_rows_and_size_needs_a_value() {
        let r = read("Mira. / Delight / Size 2 / Boobs ++");
        assert_eq!(r.store.as_deref(), Some("Mira"));
        assert_eq!(r.key(&[], false), "mira delight");
        assert_eq!(values(&r), vec![(label("size"), "2".into()), (label("chest"), "++".into())]);
        assert_eq!(r.values[1].label, "Chest");
        assert_eq!(r.title_text(false).as_deref(), Some("Delight"));
        let minus = read("Mira. / Delight / Size 1 / Boobs -");
        assert_eq!(values(&minus)[1], (label("chest"), "-".into()));
        let bangs = read("Mira. / Delight / Bangs / Click to Resize");
        assert_eq!(bangs.extra.as_ref().map(|e| e.key), Some("bangs"));
        assert!(bangs.values.is_empty(), "Click to Resize is no size");
        let tie = read("Mira. / Delight / Tie / HUD");
        assert!(tie.hud);
        assert_eq!(tie.extra.as_ref().map(|e| e.key), Some("tie"));
        let hud = read("Mira. / Delight / Essencial HUD");
        assert!(hud.hud && hud.extra.is_none());
        let male = read("Kovo - Hair - Ilse (Size 5 Male)");
        assert_eq!(male.store.as_deref(), Some("Kovo"));
        assert_eq!(values(&male), vec![(label("size"), "5 Male".into())]);
        assert_eq!(male.title_text(false).as_deref(), Some("Ilse"));
        assert!(male.hair);
        let hat = read("Kovo - Hat - Ilse (Size 1)");
        assert_eq!(hat.extra.as_ref().map(|e| e.label.as_str()), Some("Hat"));
        assert_eq!(hat.key(&[], false), "kovo ilse");
        assert_eq!(hat.title_text(true).as_deref(), Some("Hat - Ilse"));
        let resize = read("Kovo - Hat - Ilse (Resize)");
        assert_eq!(values(&resize), vec![(label("size"), "Resize".into())]);
        let bulge = read("{Corvid}Tessa Skirt ~ Legacy ~ Bulge M");
        assert_eq!(values(&bulge), vec![(label("bulge"), "M".into())]);
        assert!(read("Tessa Skirt - Size HUD").values.is_empty(), "a Size HUD is no size");
    }

    #[test]
    fn a_size_before_a_word_names_the_row_and_a_slash_splits_brackets() {
        let r = read("Brisk - Lumen - S Head - XL Breast");
        assert_eq!(values(&r), vec![(label("head"), "S".into()), (label("chest"), "XL".into())]);
        assert_eq!(
            r.values[0].form,
            Form::LabelFirst,
            "a word that is always measured needs no size in every version"
        );
        let head = read("Brisk - Lumen - (L) Head (fits)");
        assert_eq!(values(&head), vec![(label("head"), "L".into())]);
        let guess = read("Brisk - Lumen - S Scallop");
        assert_eq!(values(&guess), vec![(label("scallop"), "S".into())]);
        assert_eq!(guess.values[0].form, Form::SizeFirst);
        let m = read("NOVA - Pia Hairstyle [M/Boobs+]");
        assert_eq!(m.store.as_deref(), Some("NOVA"));
        assert_eq!(values(&m), vec![(label("size"), "M".into()), (label("chest"), "+".into())]);
        let bare = read("NOVA - Pia Hairstyle [S/Boobs]");
        assert_eq!(values(&bare)[1], (label("chest"), "Boobs".into()));
        let brunette = read("NOVA - Kesi Hairstyle [S/BRUNETTE]");
        assert_eq!(values(&brunette), vec![(label("size"), "S".into())], "a colour stays in the name");
        assert!(brunette.key(&[], false).ends_with("brunette"));
        let v2 = read("NOVA - Klee Hairstyle [M/V2]");
        assert_eq!(values(&v2)[1], (Key::Further, "V2".into()));
        let hud = read("NOVA - Pia Hairstyle /BASIC PACK [COLOR HUD]");
        assert!(hud.hud);
        assert!(hud.values.is_empty());
    }

    #[test]
    fn pairs_sides_and_further_choices() {
        let r = read("Honey Bee. T-Bar Pouch - White (Full) (Non-Rigged)");
        assert_eq!(r.store.as_deref(), Some("Honey Bee"));
        assert_eq!(
            values(&r),
            vec![(Key::Pair("fill"), "Full".into()), (Key::Pair("rig"), "Non-Rigged".into())]
        );
        assert_eq!(r.title_text(false).as_deref(), Some("T-Bar Pouch - White"));
        let hud = read("Honey Bee. T-Bar Pouch - HUD (Upd.)");
        assert!(hud.hud && hud.values.is_empty());
        let side = read("Lyra Hair Ribbon // L");
        assert_eq!(values(&side), vec![(label("size"), "L".into())]);
        assert!(side.values[0].left, "an L may be the left side");
        assert_eq!(values(&read("Lyra Hair Ribbon // R")), vec![(Key::Side, "R".into())]);
        let fern = read("[kumo] Wren Hair (s petite)");
        assert_eq!(values(&fern), vec![(label("size"), "s".into()), (Key::Further, "petite".into())]);
        assert!(fern.bodies.is_empty(), "petite on a hair names no body");
        let with = read("Lace Dress - With Bow");
        assert_eq!(values(&with), vec![(Key::Pair("with"), "With Bow".into())]);
        let unlabelled = read("Lace Top - Sheer");
        assert!(unlabelled.values.is_empty(), "a word without a label stays in the name");
    }

    #[test]
    fn extras_hair_and_the_store_of_a_first_part() {
        let r = read("Usaco Club - Lorna Hair // S //");
        assert_eq!(r.store.as_deref(), Some("Usaco Club"));
        assert_eq!(r.key(&[], false), "usaco club lorna hair");
        assert_eq!(values(&r), vec![(label("size"), "S".into())]);
        assert_eq!(r.title_text(false).as_deref(), Some("Lorna Hair"));
        let crown = read("Lorna Crown // M //");
        assert_eq!(crown.extra.as_ref().map(|e| e.key), Some("crown"));
        assert_eq!(crown.key(&[], false), "lorna");
        assert_eq!(crown.key(&[], true), "lorna crown");
        let crown_hud = read("Lorna Crown // HUD //");
        assert!(crown_hud.hud && crown_hud.extra.is_some());
        let bangs = read("[kumo] Pela Hair (bangs)");
        assert_eq!(bangs.extra.as_ref().map(|e| e.key), Some("bangs"));
        assert!(extra_on("bangs") && !extra_alone("bangs"));
        assert!(!extra_on("crown") && extra_alone("crown") && !extra_alone("tie"));
        let style = read("Pela Hair - Bangs A");
        assert_eq!(values(&style), vec![(Key::Further, "A".into())]);
        let posed = read("Pela Hair [Swept Up - L Head]");
        assert_eq!(values(&posed), vec![(Key::Further, "Swept Up".into()), (label("head"), "L".into())]);
        let two = read("Pela Hair [S Head/Extra L Chest]");
        assert_eq!(values(&two), vec![(label("head"), "S".into()), (label("chest"), "Extra L".into())]);
        assert_eq!(values(&read("Pela Hair (M Head PLUS)")), vec![(label("head"), "M Plus".into())]);
        assert_eq!(values(&read("Pela Hair [S/M]")), vec![(label("size"), "S/M".into())]);
        assert_eq!(values(&read("Pela Hair [S+]")), vec![(label("size"), "S+".into())]);
        assert_eq!(
            values(&read("Pela Hair (w/o Clips)")),
            vec![(Key::Pair("with"), "without Clips".into())]
        );
        assert_eq!(values(&read("Pela Hair [M] (add me)")), vec![(label("size"), "M".into())]);
        let plain = read("Disco Pearl Bracelets by KRA (Legacy)");
        assert_eq!(plain.store, None, "two parts: no store");
    }

    #[test]
    fn makeup_reads_its_colour_and_clothing_does_not() {
        let r = read("Velo - Shimmer Eyeshadow - 04");
        assert!(r.makeup);
        assert_eq!(values(&r), vec![(Key::Colour, "04".into())]);
        let lip = read("Velo Glam Lipstick Rose");
        assert_eq!(values(&lip), vec![(Key::Colour, "Rose".into())]);
        let front = read("12 - Velo Lipstick");
        assert_eq!(
            (front.key(&[], true).as_str(), values(&front)),
            ("velo lipstick", vec![(Key::Colour, "12".into())])
        );
        let line = read("Velo Lipstick - #3 (Rose Gold)");
        assert_eq!(values(&line), vec![named("Number", "3"), (Key::Colour, "Rose Gold".into())]);
        let strong = read("Velo Blush (EvoX) Rose 40%");
        assert_eq!(
            values(&strong),
            vec![
                (Key::Pair("head"), "Lelutka EvoX".into()),
                (Key::Colour, "Rose".into()),
                named("Strength", "40%")
            ]
        );
        assert_eq!(values(&read("Velo Blush - 60 %")), vec![named("Strength", "60%")]);
        assert_eq!(values(&read("Velo Tattoo (Face)")), vec![named("Area", "Face")]);
        let layer = read("Velo Soft Glow (Genus) Blush");
        assert!(layer.makeup, "a layer for a mesh head");
        assert_eq!(
            (layer.key(&[], true).as_str(), values(&layer)[1].1.as_str()),
            ("velo soft glow", "Blush")
        );
        assert!(!read("Velo Gloss Skirt - Red").makeup && !read("Velo Earrings (EvoX) Gold").makeup);
        let dress = read("Vela Dress - Red");
        assert!(!dress.makeup && dress.values.is_empty());
    }

    #[test]
    fn unrigged_and_resizable_is_one_build() {
        for name in ["Juna Hair Unrigged&Resized", "Juna Hair Unrigged"] {
            assert_eq!(values(&read(name)), vec![(Key::Pair("rig"), "Unrigged".into())], "{name}");
        }
    }

    #[test]
    fn folders_and_the_order_of_values() {
        assert!(hud_folder("HUD"));
        assert!(hud_folder("Alphas"));
        assert!(!hud_folder("Neuer Ordner"));
        assert!(hud_folder("Masks and Alphas"));
        assert!(!hud_folder("Masks") && !hud_folder("Kit"), "masks are worn");
        assert!(variations_folder("#variations"));
        assert!(sorting_folder("#hair"));
        assert!(!sorting_folder("#variations"));
        assert_eq!(name_words("Usaco Club - Lorna Crown // FATPACK"), vec!["lorna".to_string()]);
        assert_eq!(name_words("Usaco Club - Lorna Hair // Solids"), vec!["lorna".to_string()]);
        let mut sizes = vec!["XL", "S", "L", "M"];
        sizes.sort_by(|a, b| value_cmp(a, b));
        assert_eq!(sizes, ["S", "M", "L", "XL"]);
        let mut chest = vec!["+", "", "Boobs ++", "Boobs", "-"];
        chest.sort_by(|a, b| value_cmp(a, b));
        assert_eq!(chest, ["", "-", "Boobs", "+", "Boobs ++"]);
        assert!(same_value("Boobs +", "+") && same_value("s", "S"));
        assert!(!same_value("Boobs -", "+") && !same_value("S", "Small"));
        let mut words = vec!["Small", "X-Large", "Extra Small", "XX-Small", "Large"];
        words.sort_by(|a, b| value_cmp(a, b));
        assert_eq!(words, ["XX-Small", "Extra Small", "Small", "Large", "X-Large"]);
        let mut numbers = vec!["Resize", "5 Male", "2", "1"];
        numbers.sort_by(|a, b| value_cmp(a, b));
        assert_eq!(numbers, ["1", "2", "5 Male", "Resize"]);
        assert!(build_default("Rigged") && !build_default("Non-Rigged"));
        assert!(build_value("Non-Rigged") && !build_value("Full"));
        assert!(head_value("Lelutka EvoX") && !head_value("Lelutka Dress"));
        let marker = read_marker("XS");
        assert_eq!(values(&marker), vec![(label("size"), "XS".into())]);
        let head = read("Glow Makeup [Lelutka EvoX]");
        assert_eq!(values(&head), vec![(Key::Pair("head"), "Lelutka EvoX".into())]);
        assert!(head.makeup && head.key(&[], false) == "glow makeup", "a head is no colour");
        assert_eq!(read("Vela Dress (add)").plain, read("Vela Dress").plain);
    }

    #[test]
    fn a_foot_beside_the_body_in_a_bracket_in_front() {
        for (name, feet) in [
            ("[Slink High] Reed Boots", "High"),
            ("[SLINK HIGH FEET] .:Reed:. MARLOW BOOTS / PAIR", "HIGH"),
            ("(Slink Mid) Reed Boots", "Mid"),
        ] {
            let r = read(name);
            assert_eq!(bodies_of(&r)[0].to_lowercase(), "slink|", "{name}");
            assert_eq!(values(&r), vec![named(FEET_ROW, feet)], "{name}");
        }
        assert_eq!(bodies_of(&read("[Legacy Low] Reed Boots")), ["Legacy|"]);
        // a store may be called like a height, alone or in front of a word
        for (name, store) in [("[High] Reed Boots", "High"), ("[Ballet Juna] Reed Boots", "Ballet Juna")] {
            let r = read(name);
            assert_eq!((r.store.as_deref(), r.bodies.len()), (Some(store), 0), "{name}");
        }
        // "[HUD]" says what the thing is, no store
        let hud = read("[HUD] Reed Boots // Textures");
        assert!(hud.hud && hud.store.is_none());
    }

    #[test]
    fn a_man_s_body_said_twice_is_no_size() {
        let names = ["Legacy Male (m) - Reed Pants", "Legacy Female - Reed Pants", "Kupra - Reed Pants"];
        let all = settled("Reed Pants", &names);
        assert_eq!(bodies_of(&all[0]), ["Legacy Male|male"]);
        assert_eq!(values(&all[0]), vec![]);
        assert_eq!(all[0].key(&[], true), "reed pants");
        // beside another size it is one
        let names = ["Legacy Male (s) - Reed Pants", "Legacy Male (m) - Reed Pants"];
        let all = settled("Reed Pants", &names);
        assert_eq!(values(&all[1]), vec![(label("size"), "m".into())]);
        let names = ["Legacy Male (M) - Reed Pants", "Kupra - Reed Pants"];
        assert_eq!(values(&settled("Reed Pants", &names)[0]).len(), 1, "a size as it is written");
    }
}
