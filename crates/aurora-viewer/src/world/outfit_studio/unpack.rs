//! Unpack boxes and unpackers: the objects a store sells its clothes in,
//! worn or rezzed once to hand out the real pieces. They are no clothes:
//! never a piece of a product's card, never in Unsorted nor in "Goes with
//! it" (Aurora's own: none of the reference viewers has the Studio). The
//! wardrobe shows the ones still to unpack, so that the user finds them,
//! and leaves out the ones whose product lies in the inventory.
//!
//! Only names, folders, kinds and dates are read, never what the object
//! holds. Two kinds:
//! - a box by its own name ("Kira Dress Unpacker", "UNPACK ME", "[UNPK]",
//!   "(touch to unpack)"; `Word`). It is left out once its product is there
//!   (`Finder::unpacked`): a folder named like it that holds something, or
//!   an item named like it. What came before the box, or a HUD or an alpha
//!   alone, does not show that an unpacker was opened. "[BOX]", "(Delivery Box)", "Boxed" and a "Box"
//!   or "Package" at the end say less, since real things carry them too (a
//!   lunch box): such an object is a box only once its product is there,
//!   and an item like any other until then;
//! - a box that carries only its product's name ("Store - Product Hair",
//!   "(ADD ME)Store - Product", "Product (wear)"): left out when a folder of
//!   that name elsewhere holds the pieces (`named_box`), unless the user gave
//!   it a place by hand. A real piece is easily named like a folder too, so
//!   it is none when it lies in its own product's folder, when such a folder
//!   holds an item of the very same name, or when it was worn on the body;
//! - the box of a pack called like the folder its pieces lie in ("Kira Hair
//!   (Basic Pack) V1" in "Kira Hair (Basic Pack)"; `pack_box`), and that of
//!   an older release beside the layers of a kit (`kit::pack`).
//!
//! What tells products apart is compared, the rest is not (`Said`): the
//! words for unpacking, the pack and the body are left aside, the words, the
//! version and "demo" are not. "Kira Dress Unpacker v2" stays in sight beside
//! a "Kira Dress v1", and so does a black dress's box beside the white dress.
//! In doubt a box stays in sight. "(add me)" and "(wear)" alone never make a
//! box.
//!
//! Never left out: an object worn now (linked in the Current Outfit) or in
//! a saved look (linked under My Outfits), clothing and body parts (only an
//! object can be a box), an object the user marked "This is wearable". The
//! wardrobe shows them all again while "Show unpackers" is on
//! (`View::show_unpackers`); they still never join a product's card nor
//! Unsorted. Nothing is written to the inventory.

use super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, Data, fit, is_hud_point, kit, pieces, wt};
use crate::world::appearance::{self, FT_MY_OUTFITS, FT_OUTFIT};
use crate::world::inventory::{Folder, Inventory, actions};
use aurora_net::inventory::InvItem;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use uuid::Uuid;

const AT_TEXTURE: i32 = 0;
const AT_LANDMARK: i32 = 3;
const AT_NOTECARD: i32 = 7;
const AT_LINK: i32 = 24;
const AT_LINK_FOLDER: i32 = 25;
const FT_TRASH: i32 = 14;
/// The attachment point an object goes to when it never had one: the right
/// hand (LLAgentWearables, `attachToRightHand` in every reference viewer's
/// menus). A box somebody wore to unpack it is saved there.
const RIGHT_HAND: u8 = 6;

/// The verbs of an instruction to unpack ("touch to unpack", "rez me to
/// unpack"), dropped from a name with the rest of the instruction.
const VERBS: &[&str] = &["wear", "add", "attach", "rez", "rezz", "touch", "click", "open"];
/// The words between and around them ("wear & click me to auto-unpack",
/// "touch this box to unpack", "HUD.Unpack").
const FILLERS: &[&str] = &["to", "me", "and", "the", "this", "it", "auto", "please", "box", "hud"];
/// Words that say nothing about the product, on a box and on its folder.
const EMPTY: &[&str] = &[
    "a", "an", "the", "and", "for", "of", "on", "in", "by", "from", "to", "with", "w", "x", "my", "me", "your", "add", "wear", "hud",
    "huds", "box", "boxed", "boxes", "package", "packages", "packaged", "parcel", "delivery", "unpacked", "pack", "packs", "copy", "upd",
    "update", "updated", "edition", "version", "ver", "vers",
];
/// Words of how it was sold. They count only for a product with a single
/// word besides ("Kira Group Gift" is not the folder "Kira").
const SOLD: &[&str] = &["gift", "gifts", "group", "vip", "free", "exclusive"];
/// What a pack is called, and the kind it is: "Deluxe Pack" is another pack
/// than "Basic Pack"; a fatpack, a megapack and a full pack hold it all.
const PACKS: &[(&str, &str)] = &[
    ("basic", "basic"),
    ("essential", "essential"),
    ("essencial", "essential"),
    ("deluxe", "deluxe"),
    ("starter", "starter"),
    ("mini", "mini"),
    ("full", "full"),
    ("fat", "full"),
    ("mega", "full"),
    ("blogger", "full"),
];
/// The fewest words a product's name has for an object named like a folder,
/// with no word of unpacking, to be taken for its box: "Hair" beside a
/// folder "Hair" says nothing.
const NAMED_WORDS: usize = 2;
/// How far below a product's folder its pieces are looked for ("Kira Dress /
/// Legacy / Perky").
const DEPTH: usize = 2;
/// How many items of a folder are read to know what it holds; a product has
/// fewer.
const MAX_CONTENTS: usize = 400;
/// The fewest numbered layers that make a folder a kit's.
const KIT_LAYERS: usize = 4;

/// Why an object is left out as a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Its name says it is a box or an unpacker, and its product is in the
    /// inventory.
    Unpacked,
    /// No word of unpacking, but named like a folder that holds the unpacked
    /// product, outside that folder.
    Named,
}

/// What the words of an object's own name say of unpacking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    None,
    /// "Kira Top Box", "Kira Top - Package": a box when its product is
    /// there, unless that is called a box too ("Lunch Box - Pink").
    Called,
    /// "[BOX]", "(Delivery Box)", "Boxed": a box when its product is there.
    Hint,
    /// "unpacker", "unpack", "wear to unpack": a box in any case.
    Box,
}

/// What an object's name says: its word of unpacking and its product's key.
#[derive(Clone, Debug)]
struct Read {
    word: Word,
    key: Option<Arc<str>>,
    /// It names a pack ("Basic Pack", "Fatpack").
    pack: bool,
}

/// A name in its runs: plain text, and what stands in brackets ("(add)",
/// "[wear]", "{Store}"), each with whether it stood in brackets. A bracket
/// left open is plain text.
fn runs(name: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = name;
    while let Some(at) = rest.find(['(', '[', '{']) {
        let close = match rest.as_bytes()[at] {
            b'(' => ')',
            b'[' => ']',
            _ => '}',
        };
        // the brackets are one byte each
        let inner = &rest[at + 1..];
        let Some(end) = inner.find(close) else {
            break;
        };
        out.push((false, &rest[..at]));
        out.push((true, &inner[..end]));
        rest = &inner[end + 1..];
    }
    out.push((false, rest));
    out
}

/// The words of a text in lower case: runs of letters and digits.
fn split(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn digits(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit())
}

/// A version: "v2", "V1.3", "ver2", "version 1.0", "1.7.1". A number with
/// no dot and no "v" is none: "Outfit 2" may be another product.
fn is_version(text: &str) -> bool {
    if !text.bytes().any(|b| b.is_ascii_digit()) {
        return false;
    }
    let lower = text.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let (marked, number) = match ["version", "ver", "v"].into_iter().find_map(|mark| lower.strip_prefix(mark)) {
        Some(rest) => (true, rest.trim_start_matches([' ', '.'])),
        None => (false, lower.as_str()),
    };
    !number.is_empty() && number.split('.').all(digits) && (marked || number.contains('.'))
}

/// Whether `words` are a tag a box or an unpacked folder adds to its
/// product's name: "add me", "unpacked", "UNPACK ME", "wear to unpack"
/// anywhere; "add", "wear" and "box" only alone in brackets ("(add)",
/// "[wear]", "[BOX]"), so that "Street Wear" keeps its last word.
fn is_tag(words: &[String], bracketed: bool) -> bool {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["add" | "wear" | "box" | "boxed"] => bracketed,
        ["add" | "wear", "me"] | ["unpack" | "unpacked" | "unpacker" | "unpackme" | "unpk"] | ["unpack", "me"] => true,
        [verb, "to", "unpack" | "unpk"] | [verb, "me", "to", "unpack" | "unpk"] => VERBS.contains(verb),
        _ => false,
    }
}

/// Whether a word, before `next`, is the one a box is told by. "Unpacked" is
/// not: a folder or a real piece says so. "Unpacking" is one at the end and
/// before a HUD or a box.
fn unpacks(word: &str, next: Option<&str>) -> bool {
    matches!(word, "unpack" | "unpackme" | "unpacker" | "unpackers" | "unpk")
        || (word == "unpacking" && next.is_none_or(|next| matches!(next, "hud" | "huds") || container(next)))
}

/// Whether a word is what a product is delivered in.
fn container(word: &str) -> bool {
    matches!(word, "box" | "boxed" | "package" | "packaged" | "parcel")
}

/// Whether a name is one a program or a build script gives a file: small
/// ASCII letters and digits joined by single underscores ("kx_lid_left"). No
/// store names a product like that.
pub(super) fn file_name(name: &str) -> bool {
    let name = name.trim();
    let part = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    name.contains('_') && name.split('_').all(part) && name.bytes().filter(u8::is_ascii_lowercase).count() >= 3
}

/// What an object's own name says of unpacking: whole words, in any case,
/// in brackets or not. A file's name says nothing ("kx_unpack_lid" is a part
/// of somebody's build), unless it ends with the word ("gift_unpacker").
fn word_of(name: &str) -> Word {
    // most names have none of them, not even inside a word
    let lower = name.to_lowercase();
    let to_unpack = || {
        let end = lower.trim_end();
        let end = end.strip_suffix("_me").unwrap_or(end);
        end.rsplit('_').next().is_some_and(|last| unpacks(last, Some("")))
    };
    if !["pack", "box", "parcel", "unpk"].iter().any(|word| lower.contains(word)) || (file_name(name) && !to_unpack()) {
        return Word::None;
    }
    let words = split(name);
    if (0..words.len()).any(|at| unpacks(&words[at], words.get(at + 1).map(String::as_str))) {
        return Word::Box;
    }
    let sold = |w: &String| container(w) || w == "delivery" || SOLD.contains(&w.as_str());
    let tag = runs(name).iter().any(|(bracketed, text)| {
        let inner = split(text);
        *bracketed && inner.last().is_some_and(|w| container(w)) && inner.iter().all(sold)
    });
    match words.last().map(String::as_str) {
        _ if tag => Word::Hint,
        Some("boxed" | "packaged") => Word::Hint,
        Some(last) if container(last) && delivers(name, &words) => Word::Called,
        _ => Word::None,
    }
}

/// Whether the "box" or "package" a name ends in is what the product came in
/// rather than the thing itself ("Music Box"): it stands behind a dash, in
/// capitals of its own, or behind clothes or a gift.
fn delivers(name: &str, words: &[String]) -> bool {
    let raw = words_of(name);
    let Some(((gap, last), before)) = raw.split_last() else {
        return false;
    };
    let shouted = |w: &str| w.chars().nth(1).is_some() && !w.chars().any(char::is_lowercase);
    gap.contains(['-', '/', '|', '~', ':', '.'])
        || (shouted(last) && before.iter().any(|(_, w)| w.chars().any(char::is_lowercase)))
        || words.iter().any(|w| SOLD.contains(&w.as_str()) || pieces::clothes(w))
}

/// Whether an object's name ends in "box" or says it in brackets, with no
/// word of unpacking: the box of what lies beside it, or a lunch box.
pub fn called_box(name: &str) -> bool {
    match word_of(name) {
        Word::None => split(name).last().is_some_and(|w| container(w)),
        Word::Called | Word::Hint => true,
        Word::Box => false,
    }
}

/// Whether an object's name says that it is a box or an unpacker, in any
/// way: what a HUD's name is asked before it counts as one
/// (`settle::hud_named`).
pub fn says_box(name: &str) -> bool {
    word_of(name) != Word::None
}

/// The name a box and the folder of its unpacked product share: the words
/// of `name` in lower case, joined by a space, once the tags are off (a
/// bracket of `is_tag` or holding a version anywhere, "UNPACK ME" or "add
/// me" at either end, a version at the end). `None` when no letter is left.
fn product_key(name: &str) -> Option<String> {
    // each word, and whether it comes from a version ("V1.2", "1.7.1")
    let mut words: Vec<String> = Vec::new();
    let mut versions: Vec<bool> = Vec::new();
    for (bracketed, text) in runs(name) {
        if bracketed {
            let inner = split(text);
            if is_tag(&inner, true) || is_version(text) {
                continue;
            }
            versions.extend(inner.iter().map(|_| false));
            words.extend(inner);
        } else {
            for raw in text.split_whitespace() {
                let version = is_version(raw);
                let inner = split(raw);
                versions.extend(inner.iter().map(|_| version));
                words.extend(inner);
            }
        }
    }
    // the tags and versions at the end, in any order, then those at the
    // start, the longest tag first ("rez me to unpack" before "unpack")
    loop {
        let n = words.len();
        if n == 0 {
            break;
        }
        let cut = if versions[n - 1] {
            1
        } else if n >= 2 && digits(&words[n - 1]) && matches!(words[n - 2].as_str(), "v" | "ver" | "version") {
            2
        } else if let Some(len) = (1..=n.min(4)).rev().find(|len| is_tag(&words[n - *len..], false)) {
            len
        } else {
            break;
        };
        words.truncate(n - cut);
        versions.truncate(n - cut);
    }
    while let Some(len) = (1..=words.len().min(4)).rev().find(|len| is_tag(&words[..*len], false)) {
        words = words.split_off(len);
    }
    words.iter().any(|w| w.chars().any(char::is_alphabetic)).then(|| words.join(" "))
}

fn read_name(name: &str) -> Read {
    Read {
        word: word_of(name),
        key: product_key(name).map(Arc::from),
        pack: name.to_lowercase().contains("pack") && !said(name).packs.is_empty(),
    }
}

/// What a name says of its product, for telling whether a box and the
/// things in the inventory are the same one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Said {
    /// Its words, lower case, without a plural's "s", in the order written:
    /// no word for unpacking, none of `EMPTY`, no version, no pack, no body
    /// (unless it names nothing else).
    words: Vec<String>,
    /// The words of `SOLD` it carries.
    sold: BTreeSet<String>,
    /// Its versions ("2", "1.51"), resolutions ("2k") and packs ("basic").
    versions: BTreeSet<String>,
    resolutions: BTreeSet<String>,
    packs: BTreeSet<&'static str>,
    /// The bodies it names (`fit::brands_in`).
    bodies: BTreeSet<fit::Brand>,
    /// It names a body and nothing else ("Legacy Perky"): a piece whose
    /// product only its folder names, or the box of the body itself.
    body_alone: bool,
    demo: bool,
}

/// A word without a plural's "s": "boots" is "boot", "dress" stays.
fn singular(word: &str) -> &str {
    match word.strip_suffix('s') {
        Some(one) if word.len() > 3 && !one.ends_with('s') => one,
        _ => word,
    }
}

/// The words of a name as written, each with what stands before it. A dot
/// between two digits belongs to its word ("1.51").
fn words_of(name: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut gap = 0;
    let mut chars = name.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_alphanumeric() {
            continue;
        }
        let mut end = start + c.len_utf8();
        let mut digit = c.is_ascii_digit();
        while let Some((at, c)) = chars.peek().copied() {
            let dot = c == '.' && digit && name[at + 1..].starts_with(|n: char| n.is_ascii_digit());
            if !c.is_alphanumeric() && !dot {
                break;
            }
            digit = c.is_ascii_digit();
            end = at + c.len_utf8();
            chars.next();
        }
        out.push((&name[gap..start], &name[start..end]));
        gap = end;
    }
    out
}

/// A version's number: "v2" and "V1.51" always, "1.51" by its dot.
fn version_number(lower: &str) -> Option<&str> {
    let bare = lower.strip_prefix('v').unwrap_or(lower);
    let number = !bare.is_empty() && bare.split('.').all(digits);
    (number && (bare.len() < lower.len() || bare.contains('.'))).then_some(bare)
}

fn said(name: &str) -> Said {
    let words = words_of(name);
    let lower: Vec<String> = words.iter().map(|(_, w)| w.to_lowercase()).collect();
    let mut out = Said::default();
    let mut used = vec![false; words.len()];
    // the word for unpacking with the instruction before it, up to a dash
    // or a bracket: "wear & click to unpack", "(HUD.Unpack)"; "Street Wear
    // Unpacker" keeps its name
    for at in 0..words.len() {
        if !unpacks(&lower[at], lower.get(at + 1).map(String::as_str)) {
            continue;
        }
        used[at] = true;
        if let Some(next) = lower.get(at + 1)
            && next == "me"
        {
            used[at + 1] = true;
        }
        let orders = matches!(lower[at].as_str(), "unpack" | "unpackme" | "unpk");
        let mut i = at;
        while i > 0 && !words[i].0.contains(['(', '[', '{', ')', ']', '}', '/', '|', '~', ':']) && !words[i].0.contains(" -") {
            i -= 1;
            let word = lower[i].as_str();
            if !(FILLERS.contains(&word) || (orders && VERBS.contains(&word))) {
                break;
            }
            used[i] = true;
        }
    }
    let mixed = name.chars().any(char::is_lowercase);
    let mut bodies: Vec<String> = Vec::new();
    for (at, word) in lower.iter().enumerate() {
        if used[at] {
            continue;
        }
        let next = lower.get(at + 1).map(String::as_str);
        if let Some(number) = version_number(word) {
            out.versions.insert(number.to_owned());
        } else if matches!(word.as_str(), "v" | "ver" | "vers" | "version") && next.is_some_and(|n| n.split('.').all(digits)) {
            out.versions.extend(next.map(str::to_owned));
            used[at + 1] = true;
        } else if matches!(word.as_str(), "1k" | "2k" | "4k") {
            out.resolutions.insert(word.clone());
        } else if matches!(word.as_str(), "demo" | "demos") {
            out.demo = true;
        } else if let Some(kind) = pack(word, next) {
            out.packs.insert(kind);
        } else if SOLD.contains(&word.as_str()) {
            out.sold.insert(singular(word).to_owned());
        } else if !EMPTY.contains(&word.as_str()) || (word == "wear" && wear_names_it(&words, &lower, at)) {
            let list = if fit::body_word(words[at].1, mixed).is_some() {
                &mut bodies
            } else {
                &mut out.words
            };
            list.push(singular(word).to_owned());
        }
    }
    out.bodies = fit::brands_in(name);
    if out.words.is_empty() && !bodies.is_empty() {
        out.body_alone = true;
        out.words = bodies;
    }
    out
}

/// Whether the "wear" at `at` is part of the product's name ("Street Wear"),
/// not a tag or an instruction ("- WEAR", "(wear)", "wear me").
fn wear_names_it(words: &[(&str, &str)], lower: &[String], at: usize) -> bool {
    let after_a_word = at > 0 && words[at].0.trim().is_empty() && !EMPTY.contains(&lower[at - 1].as_str());
    after_a_word && !lower.get(at + 1).is_some_and(|next| matches!(next.as_str(), "me" | "to"))
}

/// The kind of pack a word names: "fatpack", or "Basic" before "Pack".
fn pack(word: &str, next: Option<&str>) -> Option<&'static str> {
    let name = match word.strip_suffix('s').unwrap_or(word).strip_suffix("pack") {
        Some(name) if !name.is_empty() => name,
        _ if next.is_some_and(|n| matches!(n, "pack" | "packs")) => word,
        _ => return None,
    };
    PACKS.iter().find(|(w, _)| *w == name).map(|(_, kind)| *kind)
}

impl Said {
    /// The same words, whatever their order: the name of one product.
    fn same(&self, other: &Said) -> bool {
        let within = |a: &[String], b: &[String]| a.iter().all(|w| b.contains(w));
        within(&self.words, &other.words) && within(&other.words, &self.words) && (self.words.len() > 1 || self.sold == other.sold)
    }

    /// Takes in what another name of the same product says besides its words.
    fn join(&mut self, other: &Said) {
        self.versions.extend(other.versions.iter().cloned());
        self.resolutions.extend(other.resolutions.iter().cloned());
        self.packs.extend(&other.packs);
        self.bodies.extend(&other.bodies);
    }

    /// Whether both say a version, a resolution, a pack or a body, and not
    /// one they share: two releases, two packs or two bodies of a product.
    fn other_edition(&self, other: &Said) -> bool {
        fn apart<T: Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> bool {
            !a.is_empty() && !b.is_empty() && a.is_disjoint(b)
        }
        let versions = !self.versions.is_empty()
            && !other.versions.is_empty()
            && !self.versions.iter().any(|a| other.versions.iter().any(|b| same_version(a, b)));
        versions || apart(&self.resolutions, &other.resolutions) || apart(&self.packs, &other.packs) || apart(&self.bodies, &other.bodies)
    }
}

/// "1.51" and "1.51", also "1" and "1.51": a folder often says less.
fn same_version(a: &str, b: &str) -> bool {
    let part = |whole: &str, short: &str| whole.strip_prefix(short).is_some_and(|rest| rest.starts_with('.'));
    a == b || (!a.contains('.') && part(b, a)) || (!b.contains('.') && part(a, b))
}

/// Two spellings of a word: the same, or one ends in "ing" or "ed" where the
/// other does not ("Twinkle" on the box, "Twinkling" on the top). No other
/// ending: "Elin" and "Eline" are two names.
fn alike(a: &str, b: &str) -> bool {
    let bent = |long: &str, short: &str| {
        ["ing", "ed"]
            .iter()
            .filter_map(|end| long.strip_suffix(end))
            .any(|stem| stem.chars().count() >= 4 && (short == stem || short.strip_suffix('e') == Some(stem)))
    };
    a == b || bent(a, b) || bent(b, a)
}

/// What two spellings of a word share (`alike`), and a plural with its
/// singular: the key the inventory's names are searched by. Cut in place.
fn cut_to_stem(word: &mut String) {
    word.truncate(singular(word).len());
    for end in ["ing", "ed", "e"] {
        if let Some(stem) = word.strip_suffix(end)
            && stem.chars().count() >= 4
        {
            word.truncate(stem.len());
            break;
        }
    }
}

fn stem(word: &str) -> String {
    let mut out = word.to_owned();
    cut_to_stem(&mut out);
    out
}

/// Calls `found` with the stem of each word of a name, its letters read into
/// `buffer`: every name of the inventory passes here at each build.
fn each_stem(name: &str, buffer: &mut String, mut found: impl FnMut(&str)) {
    for word in name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        buffer.clear();
        if word.is_ascii() {
            buffer.push_str(word);
            buffer.make_ascii_lowercase();
        } else {
            buffer.push_str(&word.to_lowercase());
        }
        cut_to_stem(buffer);
        found(buffer);
    }
}

fn name_hash(name: &str) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    name.hash(&mut hasher);
    hasher.finish()
}

/// What was read from names, by the item or folder, each with a hash of the
/// name it was read from: names seldom change, and reading them word by word
/// is most of a build's work.
type ByName<T> = HashMap<Uuid, (u64, T)>;

/// What a build leaves for the next one.
#[derive(Default)]
struct Memo {
    /// Every object's word of unpacking and key.
    names: ByName<Read>,
    /// The key of each folder's name.
    keys: ByName<Option<Arc<str>>>,
    /// The names compared with a box's.
    said: ByName<Arc<Said>>,
}

/// Every folder at or below `top`, a cycle read once.
fn below(inv: &Inventory, top: Option<Uuid>) -> HashSet<Uuid> {
    let mut out = HashSet::new();
    let mut stack: Vec<Uuid> = top.into_iter().collect();
    while let Some(at) = stack.pop() {
        if !out.insert(at) {
            continue;
        }
        if let Some(f) = inv.folders.get(&at) {
            stack.extend(
                f.children
                    .iter()
                    .copied()
                    .filter(|c| inv.folders.get(c).is_some_and(|child| child.info.parent == at)),
            );
        }
    }
    out
}

/// A folder holds something unpacked: a subfolder, or an item that is no
/// link.
fn holds(inv: &Inventory, f: &Folder) -> bool {
    let id = f.info.id;
    f.children
        .iter()
        .any(|c| inv.folders.get(c).is_some_and(|child| child.info.parent == id))
        || f.items
            .iter()
            .filter_map(|i| inv.items.get(i))
            .any(|it| it.parent == id && !matches!(it.asset_type, AT_LINK | AT_LINK_FOLDER))
}

/// Whether an item may have come out of a box: no link, and neither of what
/// a store lays beside its box (a notecard, a landmark).
fn delivered(it: &InvItem) -> bool {
    !matches!(it.asset_type, AT_LINK | AT_LINK_FOLDER | AT_NOTECARD | AT_LANDMARK)
}

/// The items of a product's folder and of the folders `DEPTH` levels below
/// it that may have come out of a box.
fn contents(inv: &Inventory, folder: Uuid) -> Vec<&InvItem> {
    let mut out: Vec<&InvItem> = Vec::new();
    let mut stack = vec![(folder, DEPTH)];
    while let Some((at, depth)) = stack.pop() {
        let Some(f) = inv.folders.get(&at) else {
            continue;
        };
        out.extend(
            f.items
                .iter()
                .filter_map(|i| inv.items.get(i))
                .filter(|it| it.parent == at && delivered(it)),
        );
        if out.len() >= MAX_CONTENTS {
            out.truncate(MAX_CONTENTS);
            break;
        }
        if depth > 0 {
            let below = f
                .children
                .iter()
                .filter(|c| inv.folders.get(c).is_some_and(|child| child.info.parent == at));
            stack.extend(below.map(|c| (*c, depth - 1)));
        }
    }
    out
}

/// A HUD or an alpha, by its kind, its point or its name: what goes with a
/// piece, never the piece itself.
fn beside_a_piece(it: &InvItem) -> bool {
    let point = (it.flags & 0xff) as u8;
    let named = |list: &[&str]| split(&it.name).iter().any(|w| list.contains(&w.as_str()));
    match it.asset_type {
        AT_OBJECT => is_hud_point(point) || named(&["hud", "huds", "alpha", "alphas"]),
        AT_CLOTHING | AT_BODYPART => point == wt::ALPHA || named(&["alpha", "alphas"]),
        _ => false,
    }
}

/// Where the inventory names what the boxes' names say: for each stem of a
/// box's word, the items and the user's folders with that word in their name.
struct Finder<'a> {
    inv: &'a Inventory,
    places: HashMap<String, (Vec<&'a InvItem>, Vec<&'a Folder>)>,
    /// The names read once, several boxes asking for the same ones, and
    /// those the last build read.
    read: ByName<Arc<Said>>,
    before: ByName<Arc<Said>>,
}

impl<'a> Finder<'a> {
    /// `boxes`: the objects whose own name says "box"; `apart`: the folders
    /// nothing counts in (the Trash, the saved looks); `before`: the names
    /// the last build read.
    fn new(inv: &'a Inventory, boxes: &[(&'a InvItem, Word)], apart: impl Fn(Uuid) -> bool, before: ByName<Arc<Said>>) -> Self {
        let mut out = Self {
            inv,
            places: HashMap::new(),
            read: HashMap::new(),
            before,
        };
        for (it, _) in boxes {
            let name = out.said(it.id, &it.name);
            // a box named by its folder alone
            let named = if name.words.is_empty() { out.title(it.parent) } else { Some(name) };
            for word in named.iter().flat_map(|n| &n.words) {
                out.places.entry(stem(word)).or_default();
            }
        }
        if out.places.is_empty() {
            return out;
        }
        let mut buffer = String::new();
        for f in inv.folders.values() {
            if own_folder(inv, f) && !apart(f.info.id) {
                each_stem(&f.info.name, &mut buffer, |word| {
                    if let Some((_, folders)) = out.places.get_mut(word)
                        && !folders.last().is_some_and(|last| std::ptr::eq(*last, f))
                    {
                        folders.push(f);
                    }
                });
            }
        }
        for it in inv.items.values() {
            if delivered(it) && !apart(it.parent) {
                each_stem(&it.name, &mut buffer, |word| {
                    if let Some((items, _)) = out.places.get_mut(word)
                        && !items.last().is_some_and(|last| std::ptr::eq(*last, it))
                    {
                        items.push(it);
                    }
                });
            }
        }
        out
    }

    fn said(&mut self, id: Uuid, name: &str) -> Arc<Said> {
        let before = &mut self.before;
        let (_, read) = self.read.entry(id).or_insert_with(|| {
            let hash = name_hash(name);
            match before.remove(&id) {
                Some((seen, read)) if seen == hash => (hash, read),
                _ => (hash, Arc::new(said(name))),
            }
        });
        Arc::clone(read)
    }

    /// What the name of a folder of the user's says; `None` for a system
    /// folder ("Objects", "Received Items").
    fn title(&mut self, folder: Uuid) -> Option<Arc<Said>> {
        let f = self.inv.folders.get(&folder).filter(|f| own_folder(self.inv, f))?;
        Some(self.said(folder, &f.info.name))
    }

    /// Whether the product of `it`, a box by its own name, lies in the
    /// inventory: a folder named like it that holds something, an item named
    /// like it, or one that came after it and says all its words. A box
    /// without a name of its own ("[wear to unpack]") has its folder's.
    fn unpacked(&mut self, it: &InvItem, word: Word) -> bool {
        let mut name = self.said(it.id, &it.name);
        if word == Word::Called && (name.words.len() < NAMED_WORDS || worn_on_body(it)) {
            return false;
        }
        if name.words.is_empty() {
            let Some(title) = self.title(it.parent).filter(|t| !t.words.is_empty()) else {
                return false;
            };
            name = title;
        }
        // the word fewest names have: all the names that can say every word
        // of the box are among its own
        let rarest = name
            .words
            .iter()
            .filter_map(|w| self.places.get(&stem(w)))
            .min_by_key(|(items, folders)| items.len() + folders.len());
        let Some((items, folders)) = rarest.cloned() else {
            return false;
        };
        folders.iter().any(|f| self.in_folder(it, word, &name, f))
            || items.iter().any(|other| self.as_item(it, word, &name, other))
            || folders.iter().any(|f| {
                contents(self.inv, f.info.id)
                    .into_iter()
                    .any(|other| self.as_item(it, word, &name, other))
            })
    }

    /// Whether `f` is the folder the box was unpacked into: it has the box's
    /// name and holds something else than that box. Beside the box itself
    /// (a store hands its box over in a folder too) something must be named
    /// like it, or like nothing but a body. Boxes that came out of a box
    /// count too. What came before an unpacker is an older copy or another
    /// version, no proof (`earlier`). A folder of a store's name holds other
    /// products: what lies in a folder below it counts only when it did not
    /// come before the box, and for a name of one word, often the store's,
    /// only what lies in `f` itself, is no box and did not come before.
    fn in_folder(&mut self, it: &InvItem, word: Word, name: &Said, f: &Folder) -> bool {
        let id = f.info.id;
        let title = self.said(id, &f.info.name);
        if !name.same(&title) || (name.words.len() < 2 && f.info.name.trim_start().starts_with('#')) {
            return false;
        }
        if word == Word::Called && boxy(&f.info.name) {
            return false;
        }
        let home = actions::under(self.inv, it.parent, id);
        let one_word = name.words.len() < 2;
        let mut all = Said::clone(&title);
        let mut found = false;
        let mut dates: Vec<i64> = Vec::new();
        for other in contents(self.inv, id) {
            if other.id == it.id || (home && other.asset_type == AT_TEXTURE) {
                continue;
            }
            let below = other.parent != id;
            let before = earlier(other, it) && (one_word || below || word == Word::Box);
            if before || (one_word && below) || (word == Word::Called && boxy(&other.name)) {
                continue;
            }
            let own = self.said(other.id, &other.name);
            let another = !home && !one_word && !own.words.is_empty() && !own.same(name);
            if !another && is_another_box(word, other) {
                continue;
            }
            // a folder "Legacy" may hold whatever is made for that body
            if name.demo != (title.demo || own.demo) || (name.body_alone && !own.body_alone) {
                continue;
            }
            all.join(&own);
            dates.push(other.created_at);
            let shared = own.words.iter().filter(|w| name.words.iter().any(|n| alike(n, w))).count();
            let its_own = own.words.is_empty() || own.body_alone || shared >= name.words.len().min(2);
            // a HUD or an alpha is no proof beside the box of what it goes
            // with, nor for a body it does not name, nor for an unpacker when
            // its date says that the piece should be there too
            let alone = if word == Word::Box { !dated(other, it) } else { !home };
            let speaks = !beside_a_piece(other) || (alone && self.names_body_of(it, &own));
            found |= (its_own || !home) && speaks;
        }
        found && !self.other_release(it, &all, &dates)
    }

    /// Whether `other` came out of the box: it has the box's name and did not
    /// come before an unpacker (`earlier`), or came after the box and says all
    /// its words. Its folders help with words of the box alone ("Oriel Dress"
    /// in "Luma"), never one that names more ("Luma Lace Panties" in "Luma
    /// Lace Panties & Top"). Two words are too few to be found anywhere in a
    /// name: the name must begin with them. A HUD or
    /// an alpha speaks for the product only beside a word of unpacking (with
    /// "Kira Dress [BOX]" it goes on with the dress) and when nobody knows
    /// which came first, and of a box for one body only when it names that
    /// body.
    fn as_item(&mut self, it: &InvItem, word: Word, name: &Said, other: &InvItem) -> bool {
        if other.id == it.id || other.asset_type == AT_TEXTURE || is_another_box(word, other) {
            return false;
        }
        if word == Word::Called && boxy(&other.name) {
            return false;
        }
        let own = self.said(other.id, &other.name);
        if beside_a_piece(other) && (word != Word::Box || dated(other, it) || !self.names_body_of(it, &own)) {
            return false;
        }
        let mut all = Said::clone(&own);
        let mut around: Vec<Arc<Said>> = Vec::new();
        let mut at = other.parent;
        for _ in 0..DEPTH {
            around.extend(self.title(at));
            at = self.inv.folders.get(&at).map_or(Uuid::nil(), |f| f.info.parent);
        }
        for title in &around {
            all.join(title);
        }
        if name.demo != (own.demo || around.iter().any(|t| t.demo)) || self.other_release(it, &all, &[other.created_at]) {
            return false;
        }
        if name.same(&own) {
            // "Legacy" in "Kira Dress" is the dress
            return !(word == Word::Box && earlier(other, it)) && (!own.body_alone || around.iter().all(|t| t.body_alone));
        }
        let says = |said: &Said, w: &String| said.words.iter().any(|o| alike(o, w));
        let begins = own.words.len() >= name.words.len() && own.words.iter().zip(&name.words).all(|(o, w)| alike(o, w));
        around.retain(|title| title.words.iter().all(|t| name.words.iter().any(|w| alike(t, w))));
        name.words.len() > 1
            && it.created_at > 0
            && other.created_at >= it.created_at
            && name.words.iter().any(|w| says(&own, w))
            && name.words.iter().all(|w| says(&own, w) || around.iter().any(|t| says(t, w)))
            && (begins || name.words.len() > 2)
    }

    /// Whether what a HUD or an alpha says (`own`) names a body the box `it`
    /// is for; true for a box that names none.
    fn names_body_of(&mut self, it: &InvItem, own: &Said) -> bool {
        let of = self.said(it.id, &it.name);
        of.bodies.is_empty() || !of.bodies.is_disjoint(&own.bodies)
    }

    /// Whether the box is another release, pack or body than what is there
    /// (`all`): both say so, or the box says a version nobody there names and
    /// came after all of it (`dates`).
    fn other_release(&mut self, it: &InvItem, all: &Said, dates: &[i64]) -> bool {
        let own = self.said(it.id, &it.name);
        let newer = it.created_at > 0 && dates.iter().all(|date| *date > 0 && *date < it.created_at);
        own.other_edition(all) || (newer && !own.versions.is_empty() && all.versions.is_empty())
    }
}

/// Whether it is known when both came into the inventory.
fn dated(other: &InvItem, it: &InvItem) -> bool {
    other.created_at > 0 && it.created_at > 0
}

/// Whether `other` was in the inventory before `it`, as far as it is known:
/// no box holds what was there before the box.
fn earlier(other: &InvItem, it: &InvItem) -> bool {
    dated(other, it) && other.created_at < it.created_at
}

/// Whether a name says "box" or "package" anywhere ("Lunch Box - Pink").
fn boxy(name: &str) -> bool {
    split(name).iter().any(|w| container(w) || w == "boxes")
}

/// Whether `other` is itself a box by its name, and so no proof that the
/// box of `word` was unpacked. "Kira Music Box" is what its unpacker held.
fn is_another_box(word: Word, other: &InvItem) -> bool {
    other.asset_type == AT_OBJECT
        && match word_of(&other.name) {
            Word::None => false,
            Word::Called => word != Word::Box,
            Word::Hint | Word::Box => true,
        }
}

/// Whether the object was worn on the body: a real piece, whatever its name
/// says. The right hand is where a box goes, too.
fn worn_on_body(it: &InvItem) -> bool {
    let point = (it.flags & 0xff) as u8;
    point != 0 && point != RIGHT_HAND && !is_hud_point(point)
}

/// A folder the user named: no system folder, not the root, not the
/// Library's.
fn own_folder(inv: &Inventory, f: &Folder) -> bool {
    !f.library && f.info.type_default == -1 && f.info.id != inv.root
}

/// What the inventory alone says of its boxes, built in one walk: the
/// objects left out, those still to unpack, and what is worn now or in a
/// saved look, which is never left out. What the user chose (a place, "This
/// is wearable") is read at each question, from the Studio's data.
#[derive(Debug, Default)]
pub struct Index {
    boxes: HashMap<Uuid, Why>,
    /// Boxes by their own name whose product is nowhere in the inventory.
    unopened: HashSet<Uuid>,
    /// Originals a saved look holds or links to.
    saved: HashSet<Uuid>,
    /// Originals the Current Outfit links to: worn now.
    worn: HashSet<Uuid>,
}

fn build(inv: &Inventory, memo: &mut Memo) -> Index {
    let looks = below(inv, appearance::system_folder(inv, FT_MY_OUTFITS));
    let thrown = below(inv, appearance::system_folder(inv, FT_TRASH));
    let cof = appearance::cof(inv);
    // the folders that may hold an unpacked product, by their names' key:
    // the user's own (no system folder, saved look, Library nor Trash),
    // holding something
    let mut named: HashMap<Arc<str>, Vec<Uuid>> = HashMap::new();
    let mut keys = HashMap::with_capacity(memo.keys.len());
    for f in inv.folders.values() {
        let id = f.info.id;
        if !own_folder(inv, f) || looks.contains(&id) || thrown.contains(&id) || !holds(inv, f) {
            continue;
        }
        let hash = name_hash(&f.info.name);
        let key = match memo.keys.remove(&id) {
            Some((seen, key)) if seen == hash => key,
            _ => product_key(&f.info.name).map(Arc::from),
        };
        keys.insert(id, (hash, key.clone()));
        if let Some(key) = key {
            named.entry(key).or_default().push(id);
        }
    }
    memo.keys = keys;
    let mut saved = HashSet::new();
    let mut worn = HashSet::new();
    let mut names = HashMap::with_capacity(memo.names.len());
    // the objects that say they are boxes, and those named like a folder
    let mut says: Vec<(&InvItem, Word)> = Vec::new();
    let mut alike: Vec<(&InvItem, Arc<str>)> = Vec::new();
    let mut packs: Vec<&InvItem> = Vec::new();
    // the numbered layers in each folder
    let mut layers: HashMap<Uuid, usize> = HashMap::new();
    for it in inv.items.values() {
        if looks.contains(&it.parent) {
            saved.insert(if it.asset_type == AT_LINK { it.asset_id } else { it.id });
            continue;
        }
        if it.asset_type == AT_LINK {
            if cof == Some(it.parent) {
                worn.insert(it.asset_id);
            } else if inv.folders.get(&it.parent).is_some_and(|f| f.info.type_default == FT_OUTFIT) {
                saved.insert(it.asset_id);
            }
            continue;
        }
        if it.asset_type == AT_CLOTHING && kit::read(&it.name).is_some() {
            *layers.entry(it.parent).or_default() += 1;
        }
        if it.asset_type != AT_OBJECT {
            continue;
        }
        let hash = name_hash(&it.name);
        let read = match memo.names.remove(&it.id) {
            Some((seen, read)) if seen == hash => read,
            _ => read_name(&it.name),
        };
        if read.pack {
            packs.push(it);
        }
        if read.word != Word::None {
            says.push((it, read.word));
        } else if let Some(key) = read.key.as_ref().filter(|key| named.contains_key(&***key)) {
            alike.push((it, Arc::clone(key)));
        }
        names.insert(it.id, (hash, read));
    }
    memo.names = names;
    let library = |id: Uuid| inv.folders.get(&id).is_some_and(|f| f.library);
    let mut finder = Finder::new(
        inv,
        &says,
        |id| looks.contains(&id) || thrown.contains(&id) || library(id),
        std::mem::take(&mut memo.said),
    );
    let mut boxes = HashMap::new();
    let mut unopened = HashSet::new();
    for it in packs {
        if pack_box(&mut finder, it) {
            boxes.insert(it.id, Why::Named);
        }
    }
    for (folder, _) in layers.into_iter().filter(|(_, count)| *count >= KIT_LAYERS) {
        let Some(f) = inv.folders.get(&folder) else {
            continue;
        };
        if !own_folder(inv, f) || thrown.contains(&folder) || !kit::of_legs(&f.info.name) {
            continue;
        }
        let beside = contents(inv, folder)
            .into_iter()
            .filter(|it| it.asset_type == AT_OBJECT && it.parent == folder);
        for it in beside.filter(|it| !worn_on_body(it) && kit::pack(&it.name, &f.info.name)) {
            boxes.insert(it.id, Why::Named);
        }
    }
    for (it, word) in says {
        if finder.unpacked(it, word) {
            boxes.insert(it.id, Why::Unpacked);
        } else if word == Word::Box {
            unopened.insert(it.id);
        }
    }
    for (it, key) in alike {
        let folders = named.get(&*key).map(Vec::as_slice).unwrap_or_default();
        if key.split(' ').count() >= NAMED_WORDS && named_box(&mut finder, it, folders, &boxes) {
            boxes.insert(it.id, Why::Named);
        }
    }
    memo.said = finder.read;
    Index {
        boxes,
        unopened,
        saved,
        worn,
    }
}

/// Whether an object is the box of a pack its folder is called after ("Kira
/// Hair (Basic Pack) V1" in "Kira Hair (Basic Pack)"): beside it lie two
/// pieces of the product or more that name no pack.
fn pack_box(finder: &mut Finder, it: &InvItem) -> bool {
    let inv = finder.inv;
    let folder = inv.folders.get(&it.parent).map_or("", |f| f.info.name.as_str());
    if beside_a_piece(it) || worn_on_body(it) || !names_pack(&it.name, folder) {
        return false;
    }
    let name = finder.said(it.id, &it.name);
    let mut pieces = 0;
    for other in contents(inv, it.parent) {
        if other.id == it.id || other.asset_type != AT_OBJECT || beside_a_piece(other) {
            continue;
        }
        let own = finder.said(other.id, &other.name);
        let more = own.words.len() > name.words.len() || !own.bodies.is_empty();
        if own.packs.is_empty() && more && name.words.iter().all(|w| own.words.contains(w)) {
            pieces += 1;
        }
    }
    pieces > 1
}

/// Whether an object with no word of unpacking, named like `folders`, is the
/// box their product came in: one of them holds a piece of the product (not
/// only its HUD or its alpha), and nothing speaks for a real piece. Among
/// the pieces of its own product it is a box only when another folder has
/// its very name, as its own has not ("Kira Hair V1" in "Kira Hair",
/// unpacked in "Kira Hair V1"). A folder with nothing else in it is how a
/// store hands its box over, and speaks for nothing.
fn named_box(finder: &mut Finder, it: &InvItem, folders: &[Uuid], boxes: &HashMap<Uuid, Why>) -> bool {
    let inv = finder.inv;
    let point = (it.flags & 0xff) as u8;
    let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
    // its twin in the product's folder: the piece this is a copy of, unless
    // it was worn as a HUD, as no copy of a dress is
    let twin = |other: &InvItem| {
        other.id != it.id
            && !boxes.contains_key(&other.id)
            && other.asset_type == AT_OBJECT
            && same(&other.name, &it.name)
            && !(is_hud_point(point) && !is_hud_point((other.flags & 0xff) as u8))
    };
    if worn_on_body(it) || folders.iter().any(|f| contents(inv, *f).into_iter().any(twin)) {
        return false;
    }
    let among = |f: &Uuid| actions::under(inv, it.parent, *f) && contents(inv, *f).into_iter().any(|other| other.id != it.id);
    let home = folders.iter().any(among) || in_its_product(finder, it);
    let own = inv.folders.get(&it.parent).map_or("", |f| f.info.name.as_str());
    folders.iter().any(|f| {
        let named = inv.folders.get(f).is_some_and(|f| same(&f.info.name, &it.name));
        !actions::under(inv, it.parent, *f)
            && (!home || (named && !same(own, &it.name)))
            && contents(inv, *f).into_iter().any(|other| !beside_a_piece(other))
    })
}

/// Whether the object lies among the pieces of its own product: a folder of
/// the user's whose name says all its words ("Kira Boots (Rose & Sage)"
/// around "Kira Boots Rose") and that holds something else.
fn in_its_product(finder: &mut Finder, it: &InvItem) -> bool {
    let name = finder.said(it.id, &it.name);
    finder
        .title(it.parent)
        .is_some_and(|title| !name.words.is_empty() && name.words.iter().all(|w| title.words.contains(w)))
        && contents(finder.inv, it.parent).into_iter().any(|other| other.id != it.id)
}

impl Index {
    /// Reads `inv` whole, keeping nothing: `index` keeps the last build.
    #[cfg(test)]
    pub fn new(inv: &Inventory) -> Index {
        build(inv, &mut Memo::default())
    }

    /// Why the inventory alone leaves the object out as a box, the user's
    /// choices left aside; `None` for anything but an object, for a box
    /// still to unpack, and for an object worn now or in a saved look.
    pub fn why(&self, it: &InvItem) -> Option<Why> {
        if it.asset_type != AT_OBJECT || self.worn.contains(&it.id) || self.saved.contains(&it.id) {
            return None;
        }
        self.boxes.get(&it.id).copied()
    }

    /// Whether the object is a box left out, "This is wearable" left aside:
    /// what the item's menu offers to undo. A place given by hand keeps an
    /// object named like its product, never one whose name says it is a box.
    pub fn boxed(&self, data: &Data, it: &InvItem) -> bool {
        match self.why(it) {
            Some(Why::Named) => !data.items.get(&it.id).is_some_and(|m| m.place.is_some_and(|p| p.on_board())),
            Some(Why::Unpacked) => true,
            None => false,
        }
    }

    /// Whether the wardrobe leaves the object out as a box (`hidden`): its
    /// product is in the inventory.
    pub fn is_box(&self, data: &Data, it: &InvItem) -> bool {
        self.boxed(data, it) && !data.items.get(&it.id).is_some_and(|m| m.wearable)
    }

    /// Whether the object is a box still to unpack by its name, "This is
    /// wearable" left aside.
    pub fn says_unpack(&self, it: &InvItem) -> bool {
        self.unopened.contains(&it.id)
    }

    /// Whether the object is a box still to unpack: its name says so, and
    /// its product is nowhere in the inventory. The wardrobe shows it.
    pub fn unopened(&self, data: &Data, it: &InvItem) -> bool {
        self.says_unpack(it) && !data.items.get(&it.id).is_some_and(|m| m.wearable)
    }

    /// Whether the object is an unpack box or an unpacker, unpacked or still
    /// to unpack: no piece of a product's card, no furniture, not in
    /// Unsorted, skipped by "Wear the whole set" and by a shuffle. The
    /// wardrobe leaves out only the unpacked ones (`hidden`, `is_box`).
    pub fn any_box(&self, data: &Data, it: &InvItem) -> bool {
        self.is_box(data, it) || self.unopened(data, it)
    }

    /// `any_box` from the inventory alone, for what reads no Studio data
    /// ("Goes with it"): the user's place given by hand and "This is
    /// wearable" are not read.
    pub fn looks_like_box(&self, it: &InvItem) -> bool {
        self.why(it).is_some() || self.says_unpack(it)
    }
}

/// The last build and what it was made for: the inventory's root, its
/// generation, its items' write count (unique to one set of items) and its
/// number of folders.
struct Built {
    key: (Uuid, u64, u64, usize),
    index: Arc<Index>,
    memo: Memo,
}

/// Behind a lock: the wardrobe's list, the product cards and the furniture
/// guess ask from shared references, and the viewer reads one inventory.
static BUILT: Mutex<Option<Built>> = Mutex::new(None);

/// The boxes of `inv`, built again only once it changed. The window asks
/// for those last read instead (`store::Store::boxes`).
pub fn index(inv: &Inventory) -> Arc<Index> {
    let key = (inv.root, inv.generation, inv.items.revision(), inv.folders.len());
    let mut memo = match BUILT.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        Some(last) if last.key == key => return Arc::clone(&last.index),
        Some(last) => std::mem::take(&mut last.memo),
        None => Memo::default(),
    };
    // built without the lock held: the thread that reads the inventory for
    // the window (`reading`) must not hold up a frame that asks
    let index = Arc::new(build(inv, &mut memo));
    *BUILT.lock().unwrap_or_else(PoisonError::into_inner) = Some(Built {
        key,
        index: Arc::clone(&index),
        memo,
    });
    index
}

/// Whether an object and the folder it lies in are called like the same pack:
/// "Kira Hair (Basic Pack) V1" in "Kira Hair (Basic Pack)".
pub fn names_pack(name: &str, folder: &str) -> bool {
    // the folder's name begins the object's: read only then
    let begins = |a: &str, b: &str| a.chars().zip(b.chars()).take(3).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()));
    if !begins(name, folder) {
        return false;
    }
    let own = said(name);
    if own.packs.is_empty() {
        return false;
    }
    let place = said(folder);
    own.packs == place.packs && own.same(&place)
}

/// Every box whose product is in the inventory (`Index::is_box`) outside the
/// Library and the Trash, whatever "Show unpackers" says: the wardrobe
/// leaves them out, or shows only them under its quick filter.
pub fn hidden(inv: &Inventory, data: &Data) -> HashSet<Uuid> {
    let index = index(inv);
    let trash = appearance::system_folder(inv, FT_TRASH);
    inv.items
        .values()
        .filter(|it| index.is_box(data, it))
        .filter(|it| !actions::library(inv, it.id) && !trash.is_some_and(|folder| actions::under(inv, it.id, folder)))
        .map(|it| it.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::board::Place;
    use super::super::{AT_CLOTHING, wt};
    use super::*;
    use crate::world::inventory::FetchState;
    use aurora_net::inventory::InvFolder;

    const FT_OBJECTS: i32 = 6;
    const FT_COF: i32 = 46;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn is_box(inv: &Inventory, data: &Data, it: &InvItem) -> bool {
        index(inv).any_box(data, it)
    }

    fn looks_like_box(inv: &Inventory, it: &InvItem) -> bool {
        index(inv).looks_like_box(it)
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

    fn put(inv: &mut Inventory, it: InvItem) {
        let (n, parent) = (it.id, it.parent);
        inv.items.insert(n, it);
        if let Some(f) = inv.folders.get_mut(&parent) {
            f.items.push(n);
        }
    }

    /// `flags`: the wearable type of clothing, the saved point of an object.
    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, flags: u32) {
        put(
            inv,
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type,
                flags,
                ..Default::default()
            },
        );
    }

    fn object(inv: &mut Inventory, n: u128, parent: u128, name: &str) {
        item(inv, n, parent, name, AT_OBJECT, 0);
    }

    fn link(inv: &mut Inventory, n: u128, parent: u128, target: u128) {
        put(
            inv,
            InvItem {
                id: id(n),
                parent: id(parent),
                name: "link".into(),
                asset_type: AT_LINK,
                asset_id: id(target),
                ..Default::default()
            },
        );
    }

    /// The root (1), Objects (2), Trash (3), My Outfits (4) with the saved
    /// look "Date Night" (5), the Current Outfit (6), and the user's
    /// folders "#clothes" (10) and "Opened boxes" (11).
    fn inventory() -> Inventory {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8, "My Inventory");
        inv.root = id(1);
        folder(&mut inv, 2, 1, FT_OBJECTS, "Objects");
        folder(&mut inv, 3, 1, FT_TRASH, "Trash");
        folder(&mut inv, 4, 1, FT_MY_OUTFITS, "My Outfits");
        folder(&mut inv, 5, 4, FT_OUTFIT, "Date Night");
        folder(&mut inv, 6, 1, FT_COF, "Current Outfit");
        folder(&mut inv, 10, 1, -1, "#clothes");
        folder(&mut inv, 11, 1, -1, "Opened boxes");
        inv
    }

    /// When item `n` came into the inventory.
    fn made(inv: &mut Inventory, n: u128, at: i64) {
        inv.items.get_mut(&id(n)).expect("the item").created_at = at;
    }

    fn why(inv: &Inventory, n: u128) -> Option<Why> {
        let it = inv.items.get(&id(n)).expect("the item");
        Index::new(inv).why(it)
    }

    fn boxed(inv: &Inventory, data: &Data, n: u128) -> bool {
        let it = inv.items.get(&id(n)).expect("the item");
        Index::new(inv).is_box(data, it)
    }

    fn unopened(inv: &Inventory, n: u128) -> bool {
        let it = inv.items.get(&id(n)).expect("the item");
        Index::new(inv).unopened(&Data::default(), it)
    }

    /// Checks that a box named `name` in Objects, received at 50, is
    /// unpacked (`there`) or still to unpack beside the items `others`: the
    /// folder they lie in, their name and when they came.
    fn beside(name: &str, there: bool, others: &[(&str, &str, i64)]) {
        let mut inv = inventory();
        object(&mut inv, 20, 2, name);
        made(&mut inv, 20, 50);
        for (n, (place, other, at)) in (0..).zip(others) {
            let known = inv.folders.values().find(|f| f.info.name == *place).map(|f| f.info.id.as_u128());
            let parent = known.unwrap_or_else(|| {
                folder(&mut inv, 100 + n, 10, -1, place);
                100 + n
            });
            object(&mut inv, 200 + n, parent, other);
            made(&mut inv, 200 + n, *at);
        }
        assert_eq!(why(&inv, 20), there.then_some(Why::Unpacked), "{name} beside {others:?}");
        assert_eq!(unopened(&inv, 20), !there, "{name} beside {others:?}");
    }

    /// The rule "show unopened, hide opened": an unpacker by its name
    /// was always left out before, now only once its product is there.
    #[test]
    fn an_unpacker_stays_in_sight_until_its_product_is_there() {
        for (n, name) in (20..).zip([
            "Velvet Gown - Unpacker HUD",
            "Velvet Gown (unpacker)",
            "Velvet Gown (wear to unpack)",
            "Velvet Gown [Add to Unpack]",
            "Velvet Gown - WEAR ME TO UNPACK",
            "Velvet Gown - UNPACK ME",
        ]) {
            let mut inv = inventory();
            object(&mut inv, n, 2, name);
            assert_eq!(why(&inv, n), None, "nothing unpacked yet: the user must find it: {name}");
            assert!(unopened(&inv, n), "{name}");
            folder(&mut inv, 12, 10, -1, "Velvet Gown");
            assert!(unopened(&inv, n), "an empty folder is no product: {name}");
            object(&mut inv, 30, 12, "Velvet Gown - Legacy");
            assert_eq!(why(&inv, n), Some(Why::Unpacked), "{name}");
            assert!(!unopened(&inv, n), "{name}");
            assert_eq!(why(&inv, 30), None, "the gown itself");
        }
        // only an object can be a box, and folder names make none
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Mira Dress (unpacked)");
        item(&mut inv, 26, 2, "Mira Dress - Unpacker", AT_CLOTHING, u32::from(wt::SHIRT));
        object(&mut inv, 27, 12, "Mira Dress - Legacy");
        folder(&mut inv, 13, 10, -1, "Hana. (HUD.Unpack) Bloom / - Essential Pack");
        object(&mut inv, 28, 13, "Hana. / Bloom / Size 1");
        object(&mut inv, 29, 10, "Unpacked Tee");
        for n in 26..=29 {
            assert_eq!(why(&inv, n), None, "{n}");
            assert!(!unopened(&inv, n), "{n}");
        }
    }

    #[test]
    fn a_hint_alone_makes_no_box() {
        // "[BOX]" and "- Box" stand on real things too: a box only once the
        // product is there, and else an item like any other
        for name in [
            "Mira Dress [BOX]",
            "Mira Dress - Boxed",
            "Mira Dress - Box",
            "Mira Dress BOX",
            "Mira Dress Box",
            "Mira Dress (Delivery Box)",
            "Mira Dress Package",
        ] {
            let mut inv = inventory();
            object(&mut inv, 20, 11, name);
            assert_eq!(why(&inv, 20), None, "{name}");
            assert!(!unopened(&inv, 20), "{name}");
            folder(&mut inv, 12, 10, -1, "Mira Dress");
            object(&mut inv, 30, 12, "Mira Dress - Legacy");
            assert_eq!(why(&inv, 20), Some(Why::Unpacked), "{name}");
        }
        // beside nothing but its HUD and its alpha it is the dress
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Mira Dress");
        object(&mut inv, 20, 12, "Mira Dress [BOX]");
        object(&mut inv, 21, 12, "Mira Dress HUD");
        item(&mut inv, 22, 12, "Mira Dress Alpha", AT_CLOTHING, u32::from(wt::ALPHA));
        assert_eq!(why(&inv, 20), None);
        // a thing that is a box: nothing says that something came in it
        for name in ["Kira Music Box", "Lunch Box Bag", "Kira Ring Box", "Mira package"] {
            assert_eq!(word_of(name), Word::None, "{name}");
        }
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Kira Dress Box");
        object(&mut inv, 20, 12, "Kira Dress Box");
        object(&mut inv, 21, 12, "Kira Dress Box - Pink");
        object(&mut inv, 22, 12, "Kira Dress Box HUD");
        assert_eq!(why(&inv, 20), None, "all of them are called a box");
        // worn on the body: a real piece
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Kira Jacket");
        object(&mut inv, 21, 12, "Kira Jacket - Legacy");
        item(&mut inv, 20, 2, "Kira Jacket Box", AT_OBJECT, 1);
        assert_eq!(why(&inv, 20), None);
    }

    #[test]
    fn the_tag_to_wear_a_piece_makes_no_box() {
        for name in ["Mira Gown (wear)", "Mira Gown - [WEAR]"] {
            // among the pieces of its product, and beside others loose
            let mut inv = inventory();
            folder(&mut inv, 12, 10, -1, "Mira Gown");
            object(&mut inv, 20, 12, name);
            object(&mut inv, 21, 12, "Mira Gown Train");
            object(&mut inv, 22, 10, "Oda Hat (wear)");
            object(&mut inv, 23, 10, "Oda Hat Red");
            assert_eq!((why(&inv, 20), why(&inv, 22)), (None, None), "{name}");
            // its product unpacked in a folder of its name elsewhere
            object(&mut inv, 24, 2, name);
            assert_eq!(why(&inv, 24), None, "a copy of the piece there: {name}");
            let mut inv = inventory();
            object(&mut inv, 24, 2, name);
            folder(&mut inv, 12, 10, -1, "Mira Gown");
            object(&mut inv, 21, 12, "Mira Gown - Legacy");
            assert_eq!(why(&inv, 24), Some(Why::Named), "{name}");
        }
    }

    #[test]
    fn a_box_for_another_body_stays_in_sight() {
        let mut inv = inventory();
        object(&mut inv, 20, 2, "Kestrel - Mira Dress - Reborn (unpack me)");
        folder(&mut inv, 12, 10, -1, "Kestrel - Mira Dress");
        object(&mut inv, 21, 12, "Mira Dress - Legacy");
        object(&mut inv, 22, 12, "Mira Dress HUD");
        object(&mut inv, 23, 12, "Kestrel - Mira Dress HUD");
        assert!(unopened(&inv, 20), "the HUD names no body");
        object(&mut inv, 24, 12, "Mira Dress - Reborn");
        assert_eq!(why(&inv, 20), Some(Why::Unpacked));
    }

    #[test]
    fn the_box_of_a_pack_beside_its_pieces_is_left_out() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Steam - Fay (Basic Pack)");
        object(&mut inv, 20, 12, "Steam - Fay (Basic Pack) V1.2");
        object(&mut inv, 21, 2, "Steam - Fay (Basic Pack) V1.2");
        object(&mut inv, 22, 12, "Steam - Fay - Basic Pack [HUD]");
        assert_eq!((why(&inv, 20), why(&inv, 21)), (None, None), "nothing there but its HUD");
        object(&mut inv, 30, 12, "Steam - Fay (S Head)");
        object(&mut inv, 31, 12, "Steam - Fay (M Head)");
        for n in [20, 21] {
            assert_eq!(why(&inv, n), Some(Why::Named), "{n}");
        }
        for n in [22, 30, 31] {
            assert_eq!(why(&inv, n), None, "{n}");
        }
    }

    #[test]
    fn a_box_beside_its_own_product_is_unpacked() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "LUMEN: Soft Liners");
        object(&mut inv, 20, 12, "LUMEN: Soft Liners - UNPACK ME");
        item(&mut inv, 21, 12, "Read me", AT_NOTECARD, 0);
        item(&mut inv, 22, 12, "LUMEN shop", AT_LANDMARK, 0);
        item(&mut inv, 23, 12, "LUMEN: Soft Liners", AT_TEXTURE, 0);
        object(&mut inv, 24, 12, "LUMEN: Soft Liners - UNPACK ME");
        assert!(
            unopened(&inv, 20),
            "the store's delivery: two boxes, a notecard, a landmark and a picture"
        );
        // until now the box stayed in sight here; the rule hides it
        // once its product is there
        item(&mut inv, 30, 12, "LUMEN Soft Liner - Rose", AT_CLOTHING, u32::from(wt::TATTOO));
        assert_eq!(why(&inv, 20), Some(Why::Unpacked));
        assert_eq!(why(&inv, 24), Some(Why::Unpacked));
        // pieces named after nothing but their bodies are its own too
        folder(&mut inv, 13, 10, -1, "Wren Socks");
        object(&mut inv, 25, 13, "Wren Socks (touch to unpack)");
        object(&mut inv, 31, 13, "Legacy");
        assert_eq!(why(&inv, 25), Some(Why::Unpacked));
        // another product that happens to lie there is not
        folder(&mut inv, 14, 10, -1, "Opal Rose Hair");
        object(&mut inv, 26, 14, "Opal Rose Hair - Unpacker");
        object(&mut inv, 32, 14, "Kira Belt");
        assert!(unopened(&inv, 26));
    }

    #[test]
    fn an_unpacked_product_is_known_by_its_words() {
        let there = |name: &str, place: &str| beside(name, true, &[(place, "Item 7", 60)]);
        // tags, the order, the pack, what it was sold as and the body aside
        there("Luma - Oriel Boots - Unpacker HUD", "Luma. Oriel Boots (add me)");
        there("Luma - Oriel Boots - Unpacker HUD", "Oriel Boots Luma ~ Fatpack");
        there("[VIP GIFT] Luma Oriel Boots (wear to unpack)", "Luma Oriel Boot");
        there("Luma Oriel Boots - Maitreya - Unpacker", "Luma Oriel Boots");
        there("Street Wear Unpacker", "Street Wear");
        beside("Street Wear Unpacker", false, &[("Street", "Item 7", 60)]);
        // one word is enough for a folder of that name alone
        there("Kira - UNPACK ME", "Kira");
        beside("Kira - UNPACK ME", false, &[("Kira Dress", "Item 7", 60)]);
        beside("Kira - UNPACK ME", false, &[("#Kira", "Item 7", 60)]);
        beside("Kira Group Gift (unpack)", false, &[("Kira", "Item 7", 60)]);
        // a single word is often the store's: its boxes there are no product,
        // nor is what was there before the box
        beside("Kira Unpacker", false, &[("Kira", "Kira Dress Unpacker", 60)]);
        beside("Kira Bundle Unpacker", true, &[("Kira Bundle", "Kira Dress Unpacker", 60)]);
        beside("Kira Unpacker", false, &[("Kira", "Kira Belt", 40)]);
        beside("Kira Bundle Unpacker", true, &[("Kira Bundle", "Kira Belt", 50)]);
        beside("Kira Bundle Unpacker", false, &[("Kira Bundle", "Kira Belt", 40)]);
        // a body's box is unpacked by the body alone, not by what is made for it
        beside("Maitreya Unpacker", true, &[("Maitreya", "Maitreya", 60)]);
        beside("Maitreya Unpacker", false, &[("Maitreya", "Kira Belt", 60)]);
        beside("Maitreya Unpacker", false, &[("Kira Belt", "Maitreya", 60)]);
        // an item of the box's name, wherever it lies
        beside("Luma Oriel Boots Unpacker", true, &[("Shoes", "Luma Oriel Boots", 0)]);
    }

    #[test]
    fn a_stores_folder_is_no_unpacked_product() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Luma");
        folder(&mut inv, 13, 12, -1, "Luma Oriel Dress");
        object(&mut inv, 30, 13, "Luma Oriel Dress - Legacy");
        object(&mut inv, 20, 2, "Luma Unpacker");
        assert!(unopened(&inv, 20), "one word: only what lies in the folder itself counts");
        folder(&mut inv, 14, 10, -1, "Luma Atelier");
        folder(&mut inv, 15, 14, -1, "Vela Boots");
        object(&mut inv, 31, 15, "Vela Boots - Legacy");
        object(&mut inv, 21, 2, "Luma Atelier - Unpacker");
        made(&mut inv, 31, 40);
        made(&mut inv, 21, 50);
        assert!(unopened(&inv, 21), "older products of the store");
        made(&mut inv, 31, 50);
        assert_eq!(why(&inv, 21), Some(Why::Unpacked));
    }

    #[test]
    fn another_product_leaves_the_box_in_sight() {
        let white = [("Luma Oriel Dress White", "Luma Oriel Dress White - Legacy", 60)];
        beside("Luma Oriel Dress Black - Unpacker", false, &white);
        beside("Luma Oriel Dress White - Unpacker", true, &white);
        beside("Luma Vela Dress - Unpacker", false, &white);
        // a demo is no unpacked product, and the product no unpacked demo
        let demo = [("Luma Oriel Dress DEMO", "Luma Oriel Dress DEMO - Legacy", 60)];
        beside("Luma Oriel Dress - Unpacker", false, &demo);
        beside("Luma Oriel Dress DEMO - Unpacker", true, &demo);
        beside("Luma Oriel Dress White DEMO - Unpacker", false, &white);
        // another body
        let body = [("Luma Oriel Dress - Maitreya", "Luma Oriel Dress - Maitreya", 60)];
        beside("Luma Oriel Dress - Legacy - Unpacker", false, &body);
        beside("Luma Oriel Dress - Maitreya - Unpacker", true, &body);
        // another pack
        let basic = [("Luma Oriel Hair (Basic Pack)", "Luma Oriel Hair - Rose", 60)];
        beside("Luma Oriel Hair (Deluxe Pack) - Unpacker", false, &basic);
        beside("Luma Oriel Hair (Basic Pack) - Unpacker", true, &basic);
        beside("Luma Oriel Hair - Unpacker", true, &basic);
    }

    #[test]
    fn an_update_stays_in_sight_beside_the_older_version() {
        let old = [("Luma Rook Body 1.7", "Luma Rook Body 1.7", 40)];
        beside("Luma Rook Body 2.0 - Unpacker", false, &old);
        let new = [("Luma Rook Body 1.7", "Luma Rook Body 1.7", 60)];
        beside("Luma Rook Body v1.7 (wear to unpack)", true, &new);
        beside("Luma Rook Body - V1 - Unpacker", true, &new);
        // the version said only by the box: another one when all that is
        // there came before it
        beside("Luma Rook Body 2.0 - Unpacker", false, &[("Luma Rook Body", "Luma Rook Body", 40)]);
        beside("Luma Rook Body 2.0 - Unpacker", true, &[("Luma Rook Body", "Luma Rook Body", 60)]);
        beside("Luma Rook Skin 4K - Unpacker", false, &[("Luma Rook Skin 2K", "Rook Skin", 60)]);
    }

    #[test]
    fn a_new_box_stays_in_sight_beside_older_things_of_its_product() {
        let name = "Luma - Oriel Dress - FATPACK (unpack me)";
        let dress = "Luma - Oriel Dress - Legacy";
        let hud = "Luma - Oriel Dress HUD";
        // bought long ago: loose, or in a folder of the product's name
        for place in ["Luma", "Luma - Oriel Dress"] {
            beside(name, false, &[(place, dress, 40)]);
            beside(name, false, &[(place, hud, 40), (place, "Luma - Oriel Dress - Black - Legacy", 40)]);
            // out of the box: with it or later, beside the older one too
            beside(name, true, &[(place, dress, 50)]);
            beside(name, true, &[(place, dress, 40), (place, "Luma - Oriel Dress - Red - Legacy", 60)]);
            // a HUD or an alpha came alone: the dress is still in the box
            beside(name, false, &[(place, hud, 60), (place, "Luma - Oriel Dress Alpha", 60)]);
            beside(name, true, &[(place, hud, 60), (place, dress, 60)]);
            // nobody knows when they came
            beside(name, true, &[(place, dress, 0)]);
            beside(name, true, &[(place, hud, 0)]);
        }
    }

    #[test]
    fn a_loose_piece_that_came_after_the_box_is_its_product() {
        let name = "Luma Oriel Dress - Unpacker";
        beside(name, true, &[("Party", "Luma Oriel Dress - Rose - Legacy", 60)]);
        beside(name, false, &[("Party", "Luma Oriel Dress - Rose - Legacy", 40)]);
        beside(name, false, &[("Party", "Luma Oriel Dress - Rose - Legacy", 0)]);
        // the folder and one item together say the box's words
        beside(name, true, &[("Luma", "Oriel Dress - Legacy", 60)]);
        beside(name, false, &[("Luma", "Vela Dress", 60), ("Luma", "Oriel Boots", 60)]);
        beside(
            "Luma Lace Top - Unpacker",
            false,
            &[("Luma Lace Panties & Top", "Luma Lace Panties", 60)],
        );
        // two words must begin the name
        beside("Oriel Dress - Unpacker", true, &[("Party", "Oriel Dress Rose", 60)]);
        beside("Oriel Dress - Unpacker", false, &[("Party", "Kira Oriel Rose Dress", 60)]);
        // a word bent at its end is the same, another name is not
        beside("Luma Twinkle Top - Unpacker", true, &[("Party", "Luma Twinkling Top", 60)]);
        beside("Luma Elin Top - Unpacker", false, &[("Party", "Luma Eline Top", 60)]);
    }

    #[test]
    fn a_box_without_a_name_has_its_folders() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Mira Dress");
        object(&mut inv, 20, 12, "[wear to unpack]");
        object(&mut inv, 21, 2, "Unpacker HUD");
        assert!(unopened(&inv, 20), "alone in its folder");
        object(&mut inv, 30, 12, "Mira Dress - Legacy");
        assert_eq!(why(&inv, 20), Some(Why::Unpacked));
        assert!(unopened(&inv, 21), "no folder of the user's names it");
    }

    #[test]
    fn a_box_named_like_an_unpacked_folder_is_left_out() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "{Orchid}Daisy Set ~ Megapack");
        item(&mut inv, 30, 12, "{Orchid}Daisy Top ~ Legacy ~ Fatpack", AT_OBJECT, 5);
        object(&mut inv, 20, 2, "{Orchid}Daisy Set ~ Megapack");
        folder(&mut inv, 13, 10, -1, "Juno - Bella Hair");
        item(&mut inv, 31, 13, "Juno - Hair - Bella (Size 1)", AT_OBJECT, 2);
        object(&mut inv, 21, 11, "Juno - Bella Hair");
        folder(&mut inv, 14, 10, -1, "Petal Co. Tote Bag - Black (Upd.) (add) (unpacked)");
        object(&mut inv, 32, 14, "Petal Co. Tote Bag - Black (Full) (Rigged)");
        item(&mut inv, 22, 11, "Petal Co. Tote Bag - Black (Upd.) (add)", AT_OBJECT, 6);
        folder(&mut inv, 15, 10, -1, "Hare Club - Lilia Hair // Solids");
        object(&mut inv, 33, 15, "Hare Club - Lilia Hair // S //");
        object(&mut inv, 23, 11, "(ADD ME)Hare Club - Lilia Hair // Solids");
        for n in 20..=23 {
            assert_eq!(why(&inv, n), Some(Why::Named), "{n}");
        }
        for n in 30..=33 {
            assert_eq!(why(&inv, n), None, "a real piece: {n}");
        }
        // "(add me)" alone makes no box
        object(&mut inv, 24, 11, "(add me) Rosa Earrings");
        object(&mut inv, 34, 15, "(add me) Lilia Clip");
        assert_eq!(why(&inv, 24), None);
        assert_eq!(why(&inv, 34), None);
    }

    #[test]
    fn what_is_worn_saved_placed_or_kept_is_never_left_out() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Juno - Bella Hair");
        object(&mut inv, 30, 12, "Juno - Hair - Bella (Size 1)");
        object(&mut inv, 20, 2, "Juno - Bella Hair - Unpacker HUD");
        object(&mut inv, 21, 2, "Juno - Bella Hair (unpacker)");
        object(&mut inv, 22, 2, "Juno - Bella Hair - [BOX]");
        object(&mut inv, 23, 11, "Juno - Bella Hair");
        object(&mut inv, 24, 2, "Juno - Bella Hair");
        let mut data = Data::default();
        for n in 20..=24 {
            assert!(boxed(&inv, &data, n), "{n}");
        }
        // worn now, and in a saved look
        link(&mut inv, 40, 6, 20);
        link(&mut inv, 41, 5, 21);
        assert!(!boxed(&inv, &data, 20), "worn now");
        assert!(!boxed(&inv, &data, 21), "in a saved look");
        // a place given by hand keeps a box named like its product, never
        // an unpacker
        data.set_place(id(22), Some(Place::Accessories));
        data.set_place(id(23), Some(Place::Accessories));
        assert!(boxed(&inv, &data, 22), "the name says it is an unpacker");
        assert!(!boxed(&inv, &data, 23));
        // "This is wearable" brings one back; the menu still offers to undo it
        data.set_wearable(id(24), true);
        assert!(!boxed(&inv, &data, 24));
        let it = inv.items.get(&id(24)).expect("the box");
        assert!(Index::new(&inv).boxed(&data, it));
        assert!(looks_like_box(&inv, it), "the inventory alone still says so");
        // the same for a box still to unpack, which nothing leaves out
        object(&mut inv, 25, 2, "Velvet Gown - Unpacker HUD");
        let it = inv.items.get(&id(25)).expect("the box");
        assert!(is_box(&inv, &data, it));
        assert!(looks_like_box(&inv, it));
        let index = Index::new(&inv);
        assert!(
            !index.boxed(&data, it) && index.says_unpack(it),
            "the menu says why it is on no card"
        );
        data.set_wearable(id(25), true);
        assert!(!is_box(&inv, &data, it));
    }

    #[test]
    fn a_folder_counts_only_when_it_holds_the_unpacked_product() {
        let mut inv = inventory();
        object(&mut inv, 20, 2, "Nova Boots Pack - Black");
        // thrown away, in a saved look's name, in the Library, or empty
        folder(&mut inv, 12, 3, -1, "Nova Boots Pack - Black");
        object(&mut inv, 30, 12, "Nova Boots - Legacy");
        folder(&mut inv, 13, 4, FT_OUTFIT, "Nova Boots Pack - Black");
        link(&mut inv, 40, 13, 30);
        folder(&mut inv, 14, 0, -1, "Nova Boots Pack - Black");
        if let Some(f) = inv.folders.get_mut(&id(14)) {
            f.library = true;
        }
        object(&mut inv, 31, 14, "Nova Boots - Legacy");
        folder(&mut inv, 15, 10, -1, "Nova Boots Pack - Black");
        assert_eq!(why(&inv, 20), None);
        // a folder of the user's that holds the product
        folder(&mut inv, 16, 10, -1, "Nova Boots Pack - Black");
        object(&mut inv, 32, 16, "Nova Boots - Legacy");
        assert_eq!(why(&inv, 20), Some(Why::Named));
    }

    /// The object in Objects was taken for the box before; the rule
    /// keeps it: an item of its very name lies in the product's folder, so it
    /// is that product's piece, and in doubt a real piece stays in sight.
    #[test]
    fn the_twin_of_a_piece_is_no_box() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Nova Boots");
        object(&mut inv, 30, 12, "Nova Boots");
        folder(&mut inv, 13, 10, -1, "Nova Boots");
        object(&mut inv, 31, 13, "Nova Boots");
        object(&mut inv, 20, 2, "Nova Boots");
        item(&mut inv, 21, 10, "Nova Boots", AT_OBJECT, 7);
        item(&mut inv, 22, 2, "Nova Boots", AT_OBJECT, 31);
        object(&mut inv, 23, 2, "Nova Boots (add me)");
        for n in [30, 31, 20, 21] {
            assert_eq!(why(&inv, n), None, "{n}");
        }
        assert_eq!(why(&inv, 22), Some(Why::Named), "worn as a HUD: the box");
        assert_eq!(why(&inv, 23), Some(Why::Named), "its tag tells it from the piece");
    }

    #[test]
    fn a_piece_in_its_own_products_folder_is_no_box() {
        let mut inv = inventory();
        // each colour also has a folder of its own elsewhere
        folder(&mut inv, 12, 10, -1, "Luma - Oriel Boots (Rose)");
        object(&mut inv, 30, 12, "Oriel Boots Rose - Legacy");
        folder(&mut inv, 13, 10, -1, "Luma - Oriel Boots (Rose & Sage)");
        object(&mut inv, 20, 13, "Luma - Oriel Boots Rose");
        object(&mut inv, 21, 13, "Luma - Oriel Boots Sage");
        assert_eq!(why(&inv, 20), None);
        // the same object in Objects is the box
        object(&mut inv, 22, 2, "Luma - Oriel Boots Rose");
        assert_eq!(why(&inv, 22), Some(Why::Named));
        // and alone in a folder of its name too: the store's delivery
        folder(&mut inv, 14, 2, -1, "Luma - Oriel Boots Rose");
        object(&mut inv, 23, 14, "Luma - Oriel Boots Rose");
        item(&mut inv, 24, 14, "Read me", AT_NOTECARD, 0);
        assert_eq!(why(&inv, 23), Some(Why::Named));
        object(&mut inv, 25, 14, "Luma - Oriel Boots Rose Laces");
        assert_eq!(why(&inv, 23), None, "beside another piece");
    }

    #[test]
    fn a_delivery_not_unpacked_yet_stays_in_sight() {
        let mut inv = inventory();
        folder(&mut inv, 12, 2, -1, "Luma - Oriel Boots");
        object(&mut inv, 20, 12, "Luma - Oriel Boots");
        assert_eq!(why(&inv, 20), None);
        // delivered twice, still nothing unpacked
        folder(&mut inv, 13, 2, -1, "Luma - Oriel Boots");
        object(&mut inv, 21, 13, "Luma - Oriel Boots");
        assert_eq!(why(&inv, 20), None);
        assert_eq!(why(&inv, 21), None);
    }

    #[test]
    fn a_box_inside_the_folder_of_another_release_is_told_by_its_own_folder() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Luma - Oriel Hair");
        object(&mut inv, 20, 12, "Luma - Oriel Hair V1");
        object(&mut inv, 21, 12, "Luma - Oriel Hair - Size 1");
        assert_eq!(why(&inv, 20), None);
        folder(&mut inv, 13, 12, -1, "Luma - Oriel Hair V1");
        object(&mut inv, 30, 13, "Luma - Oriel Hair - Size 2");
        assert_eq!(why(&inv, 20), Some(Why::Named), "unpacked in a folder of its very name");
    }

    #[test]
    fn what_was_worn_on_the_body_is_no_box() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Luma - Oriel Boots");
        object(&mut inv, 30, 12, "Oriel Boots - Legacy");
        for (n, point, expected) in [
            (20, 0, Some(Why::Named)),
            (21, u32::from(RIGHT_HAND), Some(Why::Named)),
            (22, 31, Some(Why::Named)),
            (23, 7, None),
        ] {
            item(&mut inv, n, 2, "Luma - Oriel Boots", AT_OBJECT, point);
            assert_eq!(why(&inv, n), expected, "saved point {point}");
        }
    }

    #[test]
    fn a_folder_of_huds_and_alphas_is_no_unpacked_product() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Luma - Oriel Boots");
        object(&mut inv, 30, 12, "Luma - Oriel Boots HUD");
        item(&mut inv, 31, 12, "Oriel", AT_OBJECT, 33);
        item(&mut inv, 32, 12, "Oriel Alpha", AT_CLOTHING, u32::from(wt::ALPHA));
        object(&mut inv, 20, 2, "Luma - Oriel Boots");
        assert_eq!(why(&inv, 20), None, "the boots themselves, moved out of their folder");
        object(&mut inv, 33, 12, "Oriel Boots - Legacy");
        assert_eq!(why(&inv, 20), Some(Why::Named));
    }

    #[test]
    fn a_name_of_one_word_says_too_little() {
        let mut inv = inventory();
        folder(&mut inv, 12, 10, -1, "Hair");
        object(&mut inv, 30, 12, "Juno - Bella Hair");
        object(&mut inv, 20, 2, "Hair");
        assert_eq!(why(&inv, 20), None);
    }

    #[test]
    fn names_are_compared_without_the_tags() {
        let key = |name: &str| product_key(name);
        let same = |a: &str, b: &str| {
            assert!(key(a).is_some(), "{a}");
            assert_eq!(key(a), key(b), "{a} / {b}");
        };
        same(
            "Petal Co. Tote Bag - Black (Upd.) (add)",
            "Petal Co. Tote Bag - Black (Upd.) (add) (unpacked)",
        );
        assert_eq!(
            key("Petal Co. Tote Bag - Black (Upd.) (add)").as_deref(),
            Some("petal co tote bag black upd")
        );
        same("(ADD ME)Hare Club - Lilia Hair // Solids", "Hare Club - Lilia Hair // Solids");
        same("ADD ME Rosa Earrings", "Rosa Earrings");
        same("LUMEN: Soft Liners - UNPACK ME", "LUMEN: Soft Liners");
        same("Wren Socks (touch to unpack)", "Wren Socks");
        same("Wren Socks - rez me to unpack", "Wren Socks");
        same("Mira Dress - [wear]", "Mira Dress");
        same("Daisy Top [BOX]", "Daisy Top");
        same("Rook - Daybreak (Basic Pack) V1", "Rook - Daybreak (Basic Pack)");
        same("Rook Body (1.7.1)", "Rook Body");
        same("Rook Body 1.7.1", "Rook Body");
        same("Rook Body v2.1 - UNPACK ME", "Rook Body");
        same("Rook Body ver 2", "Rook Body");
        same("Ginger&Violet", "Ginger & Violet");
        same("{Orchid}Daisy Set ~ Megapack", "{ORCHID} Daisy Set - MEGAPACK");
        // what stays
        assert_ne!(key("Outfit 2"), key("Outfit"), "a number alone is no version");
        assert_eq!(key("Street Wear").as_deref(), Some("street wear"), "\"wear\" goes only in brackets");
        assert_eq!(key("Opal (Upd.)").as_deref(), Some("opal upd"));
        assert_eq!(
            key("Opal Hair (Red"),
            Some("opal hair red".to_string()),
            "a bracket left open is text"
        );
        // nothing but tags
        assert_eq!(key("(add) (unpacked)"), None);
        assert_eq!(key("[wear]"), None);
        assert_eq!(key("v2"), None);
        assert_eq!(key("2024"), None);
    }

    #[test]
    fn words_tell_a_box_from_a_piece() {
        for name in [
            "Unpacker HUD",
            "(unpacker)",
            "[UNPACKER]",
            "(wear to unpack)",
            "[Add to Unpack]",
            "Attach me to unpack",
            "UNPACK ME",
            "Liners - unpack",
            "(touch to unpack)",
            "Rez to unpack",
            "UnpackMe",
            "Mira Dress - Unpacking HUD",
            "Mira Dress (Unpacking)",
            "Hana. (HUD.Unpack) Bloom",
            "Mira Dress [UNPK]",
            "Mira Dress - wear to unpk",
        ] {
            assert_eq!(word_of(name), Word::Box, "{name}");
        }
        for name in ["[BOX] Mira Dress", "Mira Dress boxed", "Mira Dress (Gift Box)"] {
            assert_eq!(word_of(name), Word::Hint, "{name}");
        }
        for name in ["Mira Dress Box", "Mira - Box", "Mira BOX", "Mira Group Gift Box"] {
            assert_eq!(word_of(name), Word::Called, "{name}");
        }
        for name in [
            "Unpacked Tee",
            "Street Wear",
            "Mira Dress - [wear]",
            "Mira Dress (WEAR)",
            "Wear Me Dress",
            "(add me) Rosa",
            "Repack Bag",
            "Unpacking Day Tee",
            "Boxed Lunch Bag",
            "kx_unpack_lid",
            "kx_dress_box",
        ] {
            assert_eq!(word_of(name), Word::None, "{name}");
        }
    }

    #[test]
    fn a_file_is_named_in_small_letters_and_single_underscores() {
        for name in ["kx_board_row_a", " kx_lid2 ", "a_1_bc"] {
            assert!(file_name(name), "{name}");
        }
        for name in [
            "KX_Main",
            "kx lid",
            "kx",
            "kx__lid",
            "_kxlid",
            "kxlid_",
            "kx_lid.001",
            "k_1",
            "kx_mütze",
            "",
        ] {
            assert!(!file_name(name), "{name}");
        }
    }

    #[test]
    fn a_short_word_for_unpacking_is_one_too() {
        assert_eq!(product_key("Mira Dress [UNPK]").as_deref(), Some("mira dress"));
        let mut inv = inventory();
        object(&mut inv, 20, 2, "Mira Dress [UNPK]");
        assert_eq!(why(&inv, 20), None, "still to unpack: in sight");
        assert!(looks_like_box(&inv, inv.items.get(&id(20)).expect("the box")));
        folder(&mut inv, 12, 10, -1, "Mira Dress");
        object(&mut inv, 30, 12, "Mira Dress Main");
        assert_eq!(why(&inv, 20), Some(Why::Unpacked));
    }

    #[test]
    fn a_name_says_its_product_apart_from_the_rest() {
        let words = |name: &str| said(name).words.join(" ");
        assert_eq!(words("Luma - Oriel Boots - Unpacker HUD"), "luma oriel boot");
        assert_eq!(words("Luma Oriel (wear & click me to auto-unpack)"), "luma oriel");
        assert_eq!(words("Street Wear Unpacker"), "street wear");
        assert_eq!(words("Street Dress - Wear Me"), "street dress");
        assert_eq!(words("Street Dress [WEAR]"), "street dress");
        assert_eq!(words("Luma - Click Clack Heels - UNPACK ME"), "luma click clack heel");
        assert_eq!(words("Luma Dress FATPACK (Upd.) v1.2"), "luma dress");
        assert_eq!(words("Rook Body 1.51 & 2K"), "rook body");
        let all = said("Rook Body Ver. 2 - 1.51 - 4K - Basic Pack - Maitreya DEMO");
        assert_eq!(all.versions, ["1.51".to_owned(), "2".to_owned()].into_iter().collect());
        assert_eq!(all.resolutions, ["4k".to_owned()].into_iter().collect());
        assert_eq!(all.packs, ["basic"].into_iter().collect());
        assert_eq!(all.bodies.len(), 1);
        assert!(all.demo);
        assert_eq!(words("Outfit 2"), "outfit 2", "a number alone is part of the name");
        assert_eq!(words("Unpacker HUD"), "");
        // a body's own box is named by nothing else
        assert_eq!(words("Maitreya - Unpacker"), "maitreya");
        assert!(said("Maitreya - Unpacker").body_alone);
        assert!(!said("Luma Dress - Maitreya").body_alone);
    }

    #[test]
    fn a_short_version_is_the_longer_one() {
        assert!(same_version("1.51", "1.51"));
        assert!(same_version("1", "1.51"));
        assert!(!same_version("1", "15.1"));
        assert!(!same_version("1.5", "1.51"));
        assert!(!same_version("1", "2"));
    }

    #[test]
    fn only_a_bent_ending_makes_two_words_alike() {
        for (a, b) in [
            ("twinkle", "twinkling"),
            ("twinkling", "twinkle"),
            ("lace", "lace"),
            ("ripp", "ripped"),
        ] {
            assert!(alike(a, b), "{a} / {b}");
            assert_eq!(stem(a), stem(b), "{a} / {b}");
        }
        for (a, b) in [("elin", "eline"), ("ring", "r"), ("red", "r"), ("kiss", "kis")] {
            assert!(!alike(a, b), "{a} / {b}");
        }
    }

    #[test]
    fn versions_need_a_dot_or_a_v() {
        for text in ["v2", "V1.3", "ver2", "version 1.0", "1.7.1", "(1.0)", "v.3"] {
            assert!(is_version(text), "{text}");
        }
        for text in ["2", "velvet", "v", "version", "1.", "Upd."] {
            assert!(!is_version(text), "{text}");
        }
    }

    #[test]
    fn a_box_is_never_furniture() {
        let mut inv = inventory();
        // a folder of objects only, where the furniture guess would skip
        // anything named like nothing to wear
        folder(&mut inv, 12, 1, -1, "Old Boxes");
        object(&mut inv, 20, 12, "{Orchid}Daisy Set ~ Megapack");
        folder(&mut inv, 13, 10, -1, "{Orchid}Daisy Set ~ Megapack");
        object(&mut inv, 30, 13, "{Orchid}Daisy Top ~ Legacy");
        // a box still to unpack, beside a HUD: no furniture either
        object(&mut inv, 21, 2, "LUMEN: Soft Liners - UNPACK ME");
        item(&mut inv, 31, 2, "Gesture HUD", AT_OBJECT, 33);
        let data = Data::default();
        let furniture = super::super::furniture::hidden(&inv, &data, &HashSet::new());
        assert!(!furniture.contains(&id(20)), "the box rule's, not the furniture guess's");
        assert!(!furniture.contains(&id(21)), "\"unpack\" is no furniture word");
        // not even one named like furniture: it stays in sight until unpacked
        object(&mut inv, 22, 12, "Cherry Tree Lamp - UNPACK ME");
        let furniture = super::super::furniture::hidden(&inv, &data, &HashSet::new());
        assert!(!furniture.contains(&id(22)));
        assert!(!super::super::furniture::guessed(
            &inv,
            &data,
            &HashSet::new(),
            &index(&inv),
            id(22)
        ));
        // each is a box for the cards; only the unpacked one is left out
        let left_out = hidden(&inv, &data);
        for n in 20..=22 {
            assert!(is_box(&inv, &data, inv.items.get(&id(n)).expect("the box")), "{n}");
            assert_eq!(left_out.contains(&id(n)), n == 20, "{n}");
        }
    }

    #[test]
    fn the_shared_build_follows_the_inventory() {
        let mut inv = inventory();
        object(&mut inv, 20, 2, "Nova Boots Pack - Black");
        let data = Data::default();
        let ask = |inv: &Inventory| is_box(inv, &data, inv.items.get(&id(20)).expect("the box"));
        assert!(!ask(&inv));
        folder(&mut inv, 12, 10, -1, "Nova Boots Pack - Black");
        object(&mut inv, 30, 12, "Nova Boots - Legacy");
        assert!(ask(&inv), "built again with the new folder");
        // a renamed object is read again
        if let Some(it) = inv.items.get_mut(&id(20)) {
            it.name = "Nova Boots Pack - White".into();
        }
        inv.generation += 1;
        assert!(!ask(&inv));
    }

    #[test]
    fn the_hidden_boxes_leave_out_the_library_and_the_trash() {
        let mut inv = inventory();
        folder(&mut inv, 13, 10, -1, "Velvet Gown");
        object(&mut inv, 30, 13, "Velvet Gown - Legacy");
        object(&mut inv, 20, 2, "Velvet Gown - Unpacker HUD");
        object(&mut inv, 21, 3, "Velvet Gown (unpacker)");
        folder(&mut inv, 12, 0, -1, "Library Boxes");
        if let Some(f) = inv.folders.get_mut(&id(12)) {
            f.library = true;
        }
        object(&mut inv, 22, 12, "Velvet Gown - [box]");
        object(&mut inv, 23, 2, "Kira Boots (unpacker)");
        let data = Data::default();
        let set = hidden(&inv, &data);
        assert_eq!(set, [id(20)].into_iter().collect::<HashSet<Uuid>>());
    }

    #[test]
    fn an_older_box_beside_the_layers_of_a_kit_is_left_out() {
        let mut inv = inventory();
        folder(&mut inv, 20, 10, -1, "Kova - Layered Pantyhose FULL 2.4 2K Update");
        folder(&mut inv, 30, 10, -1, "Mira - Layered Tights FULL 2.4");
        for (n, colour) in [(40, "Black"), (41, "Red"), (42, "Pink"), (43, "White")] {
            item(
                &mut inv,
                n,
                20,
                &format!("2 Kova - Pantyhose {colour}"),
                AT_CLOTHING,
                wt::TATTOO.into(),
            );
        }
        item(&mut inv, 44, 30, "2 Mira - Tights Black", AT_CLOTHING, wt::TATTOO.into());
        object(&mut inv, 50, 20, "Kova - Layered Pantyhose FULL 2.3 1K");
        object(&mut inv, 51, 20, "Kova - Garter Belt");
        object(&mut inv, 52, 30, "Mira - Layered Tights FULL 2.3");
        assert_eq!(why(&inv, 50), Some(Why::Named));
        assert_eq!(why(&inv, 51), None, "a piece of its own");
        assert_eq!(why(&inv, 52), None, "one layer is no kit");
    }

    #[test]
    fn unpackers_are_hidden_by_default_and_the_switch_left_out_of_the_file() {
        let older: Data = serde_json::from_str(r#"{"format":"aurora-outfit-studio","version":1}"#).expect("parse");
        assert!(!older.view.show_unpackers);
        let text = serde_json::to_string(&Data::default()).expect("json");
        assert!(!text.contains("show_unpackers"), "left out of the file at its default");
        let mut shown = Data::default();
        shown.view.show_unpackers = true;
        let back: Data = serde_json::from_str(&serde_json::to_string(&shown).expect("json")).expect("parse");
        assert!(back.view.show_unpackers);
    }

    #[test]
    fn a_file_that_ends_with_unpack_is_a_box() {
        for name in ["unpack_me", "summer_gift_unpacker", "mira_dress_unpk", "mira_unpackme"] {
            assert!(file_name(name), "{name}");
            assert_eq!(word_of(name), Word::Box, "{name}");
        }
        for name in ["kx_unpack_lid", "kx_lid_me", "kx_unpacking", "kx_dress_box"] {
            assert_eq!(word_of(name), Word::None, "{name}");
        }
        let mut inv = inventory();
        object(&mut inv, 20, 2, "summer_gift_unpacker");
        object(&mut inv, 21, 2, "kx_unpack_lid");
        let left_out = super::super::furniture::hidden(&inv, &Data::default(), &HashSet::new());
        assert!(!left_out.contains(&id(20)), "still to unpack: in sight");
        assert!(left_out.contains(&id(21)));
    }
}
