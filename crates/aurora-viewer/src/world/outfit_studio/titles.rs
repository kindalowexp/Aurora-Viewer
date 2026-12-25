//! Titles that tell things apart, for the product cards of the Studio's
//! wardrobe (`variants`; Aurora's own: none of the reference viewers has
//! it). A card's title is the product's name without the store, the values
//! its rows show and the word of its piece (`variants::title_of`). For most
//! cards that is the best name; for some it leaves "Lipstick", "Demo" or
//! "Top", or two products stand side by side under one title.
//!
//! Once every card is found, `clear` goes over the titles: it drops words
//! that only led to something taken out ("Earrings for"), puts back what the
//! thing is where nothing else says it, gives a title of everyday words only
//! a word of its own, and gives cards of one title the words they differ by:
//! those of their names first, then their product folders'.
//!
//! Every word added stands in the names of all the card's versions, or in
//! the name of the folder the product lies in, so a title never says
//! something the names do not. Titles still alike at the end stay alike: as
//! far as the names say, the cards are the same product. Only cards with a
//! title are touched; a single item keeps its own name, and nothing is
//! written anywhere.

use super::pieces::Word;
use super::variants::Group;
use super::{fit, pieces, product};
use crate::world::inventory::Inventory;
use aurora_net::inventory::InvItem;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Words that only join others: a part of a title made of them says nothing.
const SMALL: &[&str] = &["for", "too", "and", "with", "of", "the", "x", "a", "n", "by", "to", "on", "in"];
/// Those that lead to a word behind them: at the end of a title that word
/// was taken out ("Vela Earrings for"). "Strap On" and "Mound A" end so by
/// themselves.
const LEADS: &[&str] = &["for", "and", "with", "of", "the", "x", "by", "from"];
/// Everyday words that are no piece, colour nor noise, and still say little
/// alone.
const BARE: &[&str] = &[
    "demo", "shape", "ear", "eye", "lip", "head", "hair", "bonus", "gift", "teeth", "logo", "add", "tattoo", "bom", "top", "makeup",
    "mesh", "hd", "2k", "4k", "body", "skin", "alpha", "hud", "bodies",
];
/// Words about a thing's colours and its pack that say nothing of it.
const FILL: &[&str] = &["tint", "tintable", "tinted", "fullpack", "wear", "unpacked"];
/// Makers of heads, and of the add-ons and the shared skin layouts.
const HEADS: &[&str] = &[
    "lelutka",
    "lelu",
    "lel",
    "evo",
    "evox",
    "lelutkaevox",
    "genus",
    "catwa",
    "hdpro",
    "laq",
    "akeruka",
    "omega",
    "logo",
    "sluv",
];
/// Words beside a body that say whom it is cut for.
const WHOM: &[&str] = &[
    "body", "bodies", "female", "male", "f", "m", "w", "only", "version", "regular", "original",
];
const SIDES: &[&str] = &["left", "right", "l", "r"];
/// Words of a folder that say how it came into the inventory.
const FOLDER_WORDS: &[&str] = &[
    "unpack",
    "unpacker",
    "unpacked",
    "box",
    "boxed",
    "demo",
    "group",
    "edition",
    "dump",
    "vip",
    "objects",
    "inventory",
    "copy",
    "folder",
    "new",
];
/// Words of a body's length or height that belong to a product's name.
const LENGTHS: &[&str] = &["short", "tall", "long"];
/// The most words two titles are told apart by at a time.
const MOST: usize = 4;

/// One word of a name as written, with its place in it.
#[derive(Clone, Debug)]
struct Named<'a> {
    text: &'a str,
    lower: String,
    start: usize,
    end: usize,
}

/// The words of a name: letters and digits, an apostrophe inside a word and
/// a dot inside a number with them ("Vela's", "v3.05").
fn words(name: &str) -> Vec<Named<'_>> {
    let mut out = Vec::new();
    let chars: Vec<(usize, char)> = name.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].1.is_alphanumeric() {
            i += 1;
            continue;
        }
        let from = i;
        while let Some((_, c)) = chars.get(i) {
            let next = chars.get(i + 1).map(|(_, c)| *c);
            let inner = i > from
                && match c {
                    '\'' | '\u{2019}' => next.is_some_and(char::is_alphanumeric),
                    '.' => chars[i - 1].1.is_ascii_digit() && next.is_some_and(|n| n.is_ascii_digit()),
                    _ => false,
                };
            if !c.is_alphanumeric() && !inner {
                break;
            }
            i += 1;
        }
        let (start, end) = (chars[from].0, chars.get(i).map_or(name.len(), |(at, _)| *at));
        // the chest add-on is one word: "V-Tech"
        if name[start..end].eq_ignore_ascii_case("tech")
            && let Some(last) = out.last_mut().filter(|w: &&mut Named| w.lower == "v" && w.end + 1 == start)
        {
            last.text = &name[last.start..end];
            last.lower = "vtech".into();
            last.end = end;
            continue;
        }
        out.push(Named {
            text: &name[start..end],
            lower: name[start..end].to_lowercase(),
            start,
            end,
        });
    }
    out
}

impl Named<'_> {
    fn word(&self) -> Word {
        Word::read(&self.lower)
    }

    fn body(&self) -> bool {
        WHOM.contains(&self.lower.as_str())
            || fit::body_word(self.text, true).is_some()
            || fit::code_word(self.text).is_some()
            // "Flat" is the height of a foot or of a chest as often
            || (self.lower != "flat" && fit::shape(&self.lower).is_some())
            || fit::model(&self.lower).is_some()
    }

    fn head(&self) -> bool {
        HEADS.contains(&self.lower.as_str())
    }

    /// A number or a version: "2", "v3.05", "014".
    fn number(&self) -> bool {
        let digits = self.lower.strip_prefix('v').unwrap_or(&self.lower);
        let digits = digits.strip_suffix(|c: char| c.is_ascii_lowercase()).unwrap_or(digits);
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
    }

    /// A plain colour. One that is a name too ("Iris", "Cranberry") is a
    /// word of the product here.
    fn colour(&self) -> bool {
        let word = self.word();
        word.colour() || word.shade() || word.tone()
    }

    /// A word of the product: no body, head, size, side, number, colour nor
    /// a word that tells nothing.
    fn own(&self) -> bool {
        let l = self.lower.as_str();
        !SMALL.contains(&l)
            && !FILL.contains(&l)
            && !SIDES.contains(&l)
            && !self.head()
            && !self.number()
            && !product::size_like(l)
            && !self.body()
            && !self.word().noise()
            && !self.colour()
    }

    /// An everyday word: it says what kind of thing it is, not which. A
    /// piece's word written to others ("Kirapants") says more.
    fn bare(&self) -> bool {
        let word = self.word();
        let listed = |l: &str| BARE.contains(&l) || FILL.contains(&l);
        !word.glued() && (!word.telling() || word.colour() || listed(&word.key) || listed(&self.lower))
    }

    /// A word that names the product or the piece.
    fn says(&self) -> bool {
        let word = self.word();
        !SMALL.contains(&self.lower.as_str()) && (word.telling() || word.piece.is_some())
    }
}

fn has(list: &[Named], lower: &str) -> bool {
    list.iter().any(|w| w.lower == lower)
}

/// What stands between two words of a title taken from a name: as the name
/// has it, " - " where a bracket or another separator parts them.
fn gap(between: &str) -> &str {
    let dropped = between.contains(char::is_alphanumeric);
    let dash = between.contains(['-', '–', '—']) && (dropped || between.contains(char::is_whitespace));
    if dash || between.contains(" .") || between.contains(['/', '|', '~', ':', '•', '[', ']', '(', ')', '{', '}']) {
        " - "
    } else if between.chars().all(|c| " -_&+.,'\u{2019}".contains(c)) {
        between
    } else {
        " "
    }
}

/// The title with `extra` words of `name` put back where the name has them;
/// behind the title when that is not all from this name.
fn put_back(title: &str, name: &str, extra: &[Named]) -> String {
    let all = words(name);
    let mut kept: Vec<(usize, usize)> = extra.iter().map(|w| (w.start, w.end)).collect();
    // from the end: a store at the front may be called like the product
    let mut before = all.len();
    for word in words(title).iter().rev() {
        let Some(at) = all[..before].iter().rposition(|w| w.lower == word.lower) else {
            let texts: Vec<&str> = extra.iter().map(|w| w.text).collect();
            return format!("{title} - {}", texts.join(" "));
        };
        kept.push((all[at].start, all[at].end));
        before = at;
    }
    kept.sort_unstable();
    kept.dedup();
    let mut out = String::new();
    let mut last: Option<usize> = None;
    for (start, end) in kept {
        if let Some(last) = last {
            out.push_str(gap(&name[last..start]));
        }
        out.push_str(&name[start..end]);
        last = Some(end);
    }
    out
}

/// A title or a part of it without the words at its end that led to
/// something taken out ("Earrings for").
fn unled(text: &str) -> &str {
    let mut out = text;
    while let Some((before, last)) = out.rsplit_once(' ') {
        let lead = LEADS.contains(&last) || last.len() > 1 && LEADS.contains(&last.to_lowercase().as_str());
        if !lead || !before.contains(char::is_alphanumeric) {
            break;
        }
        out = before.trim_end_matches([' ', '-', '&', '+', ',']);
    }
    out
}

/// The title without the words that only led to something taken out, and
/// without the inches of a height (6'2").
fn cleaned(title: &str, name: &str) -> String {
    let small = |part: &str| {
        let own = words(part);
        !own.is_empty()
            && own
                .iter()
                .all(|w| SMALL.contains(&w.text) || w.text.len() > 1 && SMALL.contains(&w.lower.as_str()))
    };
    let mut parts: Vec<&str> = title.split(" - ").filter(|part| !small(part)).collect();
    let feet = |digit: &str| {
        digit.len() == 1
            && digit.bytes().all(|b| b.is_ascii_digit())
            && name.match_indices(digit).any(|(at, _)| {
                let behind = name[at + 1..].trim_start();
                let inches = |rest: &str| rest.trim_start().starts_with(|c: char| c.is_ascii_digit());
                behind.strip_prefix(['\'', '\u{2019}']).is_some_and(inches)
            })
    };
    if parts.len() > 1 && parts.last().is_some_and(|last| feet(last)) {
        parts.pop();
    }
    // "Mira Contouring for - Light Skin" too
    let parts: Vec<&str> = parts.into_iter().map(unled).collect();
    let joined = parts.join(" - ");
    let out = unled(&joined);
    if out.is_empty() { title.to_string() } else { out.to_string() }
}

/// The words of a product folder's name that may tell two products apart,
/// lower case beside each; a number with the word before it ("Pack 1").
fn folder_words(name: &str) -> Vec<(String, String)> {
    let list = words(name);
    let mut out = Vec::new();
    for (at, w) in list.iter().enumerate() {
        if w.number() {
            let label = at.checked_sub(1).map(|b| &list[b]);
            let label = label.filter(|l| !w.lower.starts_with('v') && l.lower.chars().all(char::is_alphabetic));
            out.push(match label {
                Some(l) => (format!("{} {}", l.text, w.text), format!("{} {}", l.lower, w.lower)),
                None => (w.text.to_string(), w.lower.clone()),
            });
        } else if w.own() && !FOLDER_WORDS.contains(&w.lower.as_str()) {
            out.push((w.text.to_string(), w.lower.clone()));
        }
    }
    out
}

/// A card while its title is made. What few titles need is read when they
/// ask for it.
struct Card<'a> {
    /// Its place among the groups.
    at: usize,
    title: String,
    /// The versions' names.
    names: Vec<&'a str>,
    first: Uuid,
    folder: Option<Uuid>,
    /// An extra's own card (`Group::alone`).
    alone: bool,
    /// The words on the buttons of its rows, lower case: what the user picks
    /// there ("Brows", "No Brows") is no part of the title.
    picked: HashSet<String>,
}

/// What the cards' names are looked up in.
struct Known<'a> {
    inv: &'a Inventory,
    /// The words of the store at the front of an item's name.
    store: &'a dyn Fn(Uuid) -> Vec<String>,
}

impl<'a> Card<'a> {
    fn of(inv: &'a Inventory, at: usize, group: &Group) -> Option<Self> {
        let names: Vec<&str> = group
            .members
            .iter()
            .filter_map(|id| inv.items.get(id))
            .map(|it| it.name.as_str())
            .collect();
        Some(Self {
            at,
            title: group.title.clone()?,
            first: *group.members.first().filter(|_| names.len() == group.members.len())?,
            names,
            folder: group.folder,
            alone: group.alone,
            picked: group
                .rows
                .iter()
                .flat_map(|row| &row.values)
                .flat_map(|value| words(value))
                .map(|w| w.lower)
                .collect(),
        })
    }

    /// The first version's name.
    fn name(&self) -> &'a str {
        self.names.first().copied().unwrap_or_default()
    }

    /// The store's words at the front of the first version's name.
    fn store(&self, known: &Known) -> Vec<String> {
        let own = (known.store)(self.first);
        if own.is_empty() {
            return own;
        }
        let name = self.name();
        // a tag in brackets is the store's whole, else its words in front
        let tag = name
            .trim_start()
            .starts_with(['[', '(', '{'])
            .then(|| name.find([']', ')', '}']))
            .flatten();
        let list = words(name).into_iter();
        match tag {
            Some(end) => list.take_while(|w| w.end <= end).map(|w| w.lower).collect(),
            None => list.take_while(|w| own.contains(&w.lower)).map(|w| w.lower).collect(),
        }
    }

    /// The words `wanted` takes that stand in the names of all the versions
    /// and neither in the title nor on a row, in the order of the first one's.
    fn missing(&self, wanted: impl Fn(&Named) -> bool) -> Vec<Named<'a>> {
        let title = words(&self.title);
        let mut seen: HashSet<String> = HashSet::new();
        let mut out = words(self.name());
        out.retain(|w| !has(&title, &w.lower) && !self.picked.contains(&w.lower) && wanted(w) && seen.insert(w.lower.clone()));
        for name in self.names.iter().skip(1) {
            if out.is_empty() {
                break;
            }
            let own = words(name);
            out.retain(|w| has(&own, &w.lower));
        }
        out
    }

    /// Makes the title say enough by itself, before it is set beside the
    /// others.
    fn alone_enough(&mut self, known: &Known) {
        self.title = cleaned(&self.title, self.name());
        if self.names.len() == 1 {
            self.length();
        }
        let title = words(&self.title);
        let mut pieces: Vec<&'static str> = title.iter().filter_map(|w| w.word().piece).collect();
        pieces.sort_unstable();
        pieces.dedup();
        if pieces.is_empty() && !title.iter().any(|w| w.word().makeup()) {
            let piece = |w: &Named| {
                let l = w.lower.as_str();
                // "Human Ear" is what a jewel is made for, on a row
                w.word().piece.is_some()
                    && !matches!(l, "set" | "ring" | "ear" | "ears")
                    && !w.body()
                    && !w.head()
                    && !product::size_like(l)
            };
            let back = self.missing(piece);
            if !back.is_empty() {
                self.title = put_back(&self.title, self.name(), &back);
                return;
            }
        }
        if title.is_empty() || title.len() > 2 || pieces.len() > 1 || !title.iter().all(Named::bare) {
            self.called_whole(known);
            return;
        }
        let store = self.store(known);
        let own = self.missing(|w| w.own() && !w.bare() && !store.contains(&w.lower));
        if !own.is_empty() {
            let mut back = self.missing(|w| w.word().colour() && !store.contains(&w.lower));
            back.extend(own);
            self.title = put_back(&self.title, self.name(), &back);
            return;
        }
        let maker = self.missing(|w| w.own() && store.contains(&w.lower));
        if !maker.is_empty() {
            self.title = put_back(&self.title, self.name(), &maker);
            return;
        }
        let bare = |text: &str| words(text).iter().all(Named::bare);
        let folder: Vec<String> = self
            .folder_words(known.inv)
            .into_iter()
            .filter(|(text, lower)| !bare(text) && !has(&title, lower))
            .map(|(text, _)| text)
            .take(MOST)
            .collect();
        if !folder.is_empty() {
            self.title = format!("{} - {}", folder.join(" "), self.title);
        }
    }

    /// The words all names of a folder begin with count as the store's. Two
    /// or more that stand in no brackets are the product's where the folder
    /// is called so and the title is one word that says nothing of it:
    /// "Innie" of "Nela Skin - Fair (Innie)" is the "Nela Skin - Innie".
    fn called_whole(&mut self, known: &Known) {
        let folder = words(self.folder_name(known.inv).unwrap_or_default());
        let title = words(&self.title);
        let store = self.store(known);
        if store.len() < 2
            || title.len() > 2
            || title.iter().filter(|w| !w.bare()).count() != 1
            || self.name().trim_start().starts_with(['[', '(', '{'])
            || title.iter().any(|w| w.word().telling() && has(&folder, &w.lower))
        {
            return;
        }
        let front = self.missing(|w| store.contains(&w.lower) && has(&folder, &w.lower));
        if front.iter().any(Named::own) {
            self.title = put_back(&self.title, self.name(), &front);
        }
    }

    /// A card of nothing but demos says so, as each of their names does.
    fn says_demo(&mut self) {
        if !pieces::demo(&self.title) && self.names.iter().all(|name| pieces::demo(name)) {
            self.title.push_str(" - DEMO");
        }
    }

    /// "Moss Short" is called so: the length right behind a word of the
    /// title, outside brackets, goes back to it.
    fn length(&mut self) {
        let name = self.name();
        let lower = name.to_lowercase();
        if !LENGTHS.iter().any(|l| lower.contains(l)) {
            return;
        }
        let title = words(&self.title);
        let all = words(name);
        let behind = all.windows(2).find(|two| {
            let between = &name[two[0].end..two[1].start];
            LENGTHS.contains(&two[1].lower.as_str())
                && has(&title, &two[0].lower)
                && !has(&title, &two[1].lower)
                && between.chars().all(char::is_whitespace)
                && !in_brackets(name, two[1].start)
        });
        if let Some([_, length]) = behind {
            self.title = put_back(&self.title, name, std::slice::from_ref(length));
        }
    }

    /// The name of the product's folder; nothing for a system folder or one
    /// the user sorts things into.
    fn folder_name<'b>(&self, inv: &'b Inventory) -> Option<&'b str> {
        let info = &inv.folders.get(&self.folder?)?.info;
        (info.type_default < 0 && !product::sorting_folder(&info.name)).then_some(info.name.as_str())
    }

    fn folder_words(&self, inv: &Inventory) -> Vec<(String, String)> {
        self.folder_name(inv).map(folder_words).unwrap_or_default()
    }

    /// Whether the folder is the product's by its name, its parent's or its
    /// grandparent's: one of them shares a word with the title.
    /// How many folders up that is.
    fn belongs(&self, inv: &Inventory) -> Option<usize> {
        if self.alone {
            return Some(0);
        }
        let key = |w: &Named| w.word().key;
        let title = words(&self.title);
        let mut said: Vec<String> = title.iter().filter(|w| w.says()).map(key).collect();
        // the first of several may be the store, which has other folders
        if said.len() > 2 {
            said.remove(0);
        }
        let mut at = self.folder;
        for up in 0..3 {
            let folder = at.and_then(|at| inv.folders.get(&at)).filter(|f| f.info.type_default < 0)?;
            if words(&folder.info.name).iter().any(|w| w.says() && said.contains(&key(w))) {
                return Some(up);
            }
            at = Some(folder.info.parent);
        }
        None
    }

    /// What may tell the card from others of its title at a level, as
    /// written and in lower case.
    /// `twins`: the versions of all these cards have one name, so their
    /// folders alone tell them apart.
    fn telling(&self, known: &Known, level: Level, twins: bool) -> Vec<(String, String)> {
        let inv = known.inv;
        let title = words(&self.title);
        let store = self.store(known);
        let pairs = |list: Vec<Named>| list.into_iter().map(|w| (w.text.to_string(), w.lower)).collect();
        match level {
            Level::Own => pairs(self.missing(|w| w.own() && !store.contains(&w.lower))),
            Level::Values => {
                let value = |w: &Named| w.number() || w.head() || w.colour() || (w.body() && !WHOM.contains(&w.lower.as_str()));
                let mut out: Vec<(String, String)> = pairs(self.missing(value));
                for (text, lower) in &mut out {
                    if let Some(label) = label_before(self.name(), lower) {
                        *text = format!("{label} {text}");
                    }
                }
                out
            }
            Level::Store => pairs(self.missing(|w| store.contains(&w.lower) && !SMALL.contains(&w.lower.as_str()))),
            Level::Folder => {
                let Some(up) = self.belongs(inv) else {
                    return Vec::new();
                };
                let starts = |word: &str| title.iter().any(|w| w.lower.starts_with(word));
                // a folder that is not called like the product may be
                // anything ("old files"): only its number counts, "Pack 1"
                let of_store = |lower: &str| store.iter().any(|w| w == lower);
                let tells = |lower: &str| (up == 0 || lower.contains(' ')) && !lower.split(' ').all(starts) && !of_store(lower);
                let list = self.folder_words(inv);
                list.into_iter().filter(|(_, lower)| tells(lower)).collect()
            }
            Level::FolderBody if !twins && self.belongs(inv).is_none() => Vec::new(),
            Level::FolderBody => {
                let list = words(self.folder_name(inv).unwrap_or_default());
                let body = |w: &Named| w.body() && !WHOM.contains(&w.lower.as_str()) && !has(&title, &w.lower);
                pairs(list.into_iter().filter(body).collect())
            }
        }
    }
}

/// The word before a plain number that says what it counts: "Style 1".
fn label_before(name: &str, number: &str) -> Option<String> {
    let list = words(name);
    let at = list.iter().position(|w| w.lower == number)?;
    let label = &list[at.checked_sub(1)?];
    let joined = name[label.end..list[at].start].chars().all(char::is_whitespace);
    let counts = matches!(
        label.lower.as_str(),
        "style" | "pack" | "set" | "vol" | "part" | "type" | "design" | "option" | "no" | "number" | "pose" | "size"
    );
    (joined && counts && list[at].number()).then(|| label.text.to_string())
}

fn in_brackets(name: &str, at: usize) -> bool {
    let before = &name[..at];
    let count = |signs: [char; 3]| before.matches(signs).count();
    count(['(', '[', '{']) > count([')', ']', '}'])
}

/// Where the words that tell equal titles apart come from, the best first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    /// The product's own words in the versions' names.
    Own,
    /// Their bodies, heads, colours, numbers and versions.
    Values,
    /// The store's name, put in front.
    Store,
    /// The product folder's own words.
    Folder,
    /// The bodies the product folder names.
    FolderBody,
}

/// Goes over the titles of the cards `groups` (module comment). `store`
/// gives the words of the store at the front of an item's name; `shown`
/// whether an item on no card may stand in the wardrobe by itself: its name
/// counts as a title that is taken.
pub fn clear(inv: &Inventory, store: &dyn Fn(Uuid) -> Vec<String>, shown: &dyn Fn(&InvItem) -> bool, groups: &mut [Group]) {
    let mut cards: Vec<Card> = groups
        .iter()
        .enumerate()
        .filter_map(|(at, group)| Card::of(inv, at, group))
        .collect();
    let known = Known { inv, store };
    for card in &mut cards {
        card.alone_enough(&known);
        card.says_demo();
    }
    let mut keys: Vec<String> = cards.iter().map(|c| title_key(&c.title)).collect();
    let titles: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let on_cards: HashSet<Uuid> = groups.iter().flat_map(super::variants::items_of).collect();
    let mut single: HashMap<String, usize> = HashMap::new();
    for it in inv.items.values() {
        let key = title_key(&it.name);
        if titles.contains(key.as_str()) && !on_cards.contains(&it.id) && shown(it) {
            *single.entry(key).or_default() += 1;
        }
    }
    for level in [Level::Own, Level::Values, Level::Store, Level::Folder, Level::FolderBody] {
        let mut times: HashMap<&str, usize> = HashMap::with_capacity(keys.len());
        for key in &keys {
            *times.entry(key).or_default() += 1;
        }
        let mut sets: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, key) in keys.iter().enumerate() {
            if times.get(key.as_str()).is_some_and(|n| *n > 1) || single.contains_key(key) {
                sets.entry(key.clone()).or_default().push(at);
            }
        }
        for (title, set) in sets {
            let others = single.get(&title).copied().unwrap_or_default();
            for (at, longer) in told_apart(&cards, &title, &set, others, &known, level) {
                keys[at] = title_key(&longer);
                cards[at].title = longer;
            }
        }
    }
    let made: Vec<(usize, String)> = cards.into_iter().map(|c| (c.at, c.title)).collect();
    for (at, title) in made {
        if let Some(group) = groups.get_mut(at) {
            group.title = Some(title);
        }
    }
}

/// The longer titles of the cards `set`, which are all called `title`, as a
/// number of `others` is: the words of a level that not all of them have.
fn told_apart(cards: &[Card], title: &str, set: &[usize], others: usize, known: &Known, level: Level) -> Vec<(usize, String)> {
    let named = |at: usize| title_key(cards[at].name());
    // an item called like the title has no word the title lacks, and beside
    // one card of that very name it is a loose copy of its version
    let copies = matches!(set, [one] if named(*one) == title);
    let all = set.len() + others;
    if all < 2 || copies {
        return Vec::new();
    }
    let twins = others == 0 && set.windows(2).all(|two| named(two[0]) == named(two[1]));
    let telling: Vec<Vec<(String, String)>> = set.iter().map(|at| cards[*at].telling(known, level, twins)).collect();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for list in &telling {
        let own: HashSet<&str> = list.iter().map(|(_, lower)| lower.as_str()).collect();
        for lower in own {
            *count.entry(lower).or_default() += 1;
        }
    }
    let most = if level == Level::Values { 2 } else { MOST };
    let mut out = Vec::new();
    for (at, list) in set.iter().zip(&telling) {
        let mut seen: HashSet<&str> = HashSet::new();
        let texts: Vec<&str> = list
            .iter()
            .filter(|(_, lower)| count.get(lower.as_str()).is_some_and(|n| *n < all) && seen.insert(lower))
            .map(|(text, _)| text.as_str())
            .take(most)
            .collect();
        let own = &cards[*at].title;
        if !texts.is_empty() {
            let more = texts.join(" ");
            let front = level == Level::Store;
            out.push((
                *at,
                if front {
                    format!("{more} - {own}")
                } else {
                    format!("{own} - {more}")
                },
            ));
        }
    }
    out
}

fn title_key(title: &str) -> String {
    title.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::super::store::Store;
    use super::super::variants::Groups;
    use super::super::{AT_CLOTHING, AT_OBJECT, Data, wt};
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::InvFolder;
    use std::sync::Arc;

    const ROOT: u128 = 1;
    const CLOTHING: u128 = 2;
    const OBJECTS: u128 = 3;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32, name: &str) {
        let info = InvFolder {
            id: id(n),
            parent: id(parent),
            name: name.into(),
            type_default: kind,
            ..Default::default()
        };
        let own = Folder {
            info,
            children: Vec::new(),
            items: Vec::new(),
            state: FetchState::Fetched,
            library: false,
        };
        inv.folders.insert(id(n), own);
        if let Some(above) = inv.folders.get_mut(&id(parent)) {
            above.children.push(id(n));
        }
    }

    /// The titles of the cards of `lines`, "folder / folder | name | type",
    /// below Clothing or below the system folder "Objects", in order; an
    /// item on no card by its name.
    fn titles(lines: &[&str]) -> Vec<String> {
        let mut inv = Inventory::default();
        folder(&mut inv, ROOT, 0, 8, "My Inventory");
        inv.root = id(ROOT);
        folder(&mut inv, CLOTHING, ROOT, 5, "Clothing");
        folder(&mut inv, OBJECTS, ROOT, 6, "Objects");
        let mut folders: HashMap<String, u128> = HashMap::from([("/Objects".to_string(), OBJECTS)]);
        let mut next = 1000;
        for line in lines {
            let mut parts = line.split(" | ");
            let (way, name) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            let (asset_type, flags) = match parts.next() {
                Some("tattoo") => (AT_CLOTHING, u32::from(wt::TATTOO)),
                Some("hud") => (AT_OBJECT, 33),
                _ => (AT_OBJECT, 2),
            };
            let (mut parent, mut path) = (CLOTHING, String::new());
            for name in way.split(" / ") {
                path = format!("{path}/{name}");
                if !folders.contains_key(&path) {
                    next += 1;
                    folder(&mut inv, next, parent, -1, name);
                    folders.insert(path.clone(), next);
                }
                parent = folders[&path];
            }
            next += 1;
            let item = InvItem {
                id: id(next),
                parent: id(parent),
                name: name.into(),
                asset_type,
                flags,
                creator: id(900),
                ..Default::default()
            };
            inv.items.insert(id(next), item);
            if let Some(own) = inv.folders.get_mut(&id(parent)) {
                own.items.push(id(next));
            }
        }
        let found: Arc<Groups> = Store::in_memory(Data::default()).variants_now(&inv);
        let cards = found.all().iter().filter_map(|g| g.title.clone());
        let single = inv
            .items
            .values()
            .filter(|it| found.card_of(it.id).is_none())
            .map(|it| it.name.clone());
        let mut all: Vec<String> = cards.chain(single).collect();
        all.sort();
        all
    }

    #[test]
    fn a_title_of_everyday_words_gets_a_word_of_its_own() {
        assert_eq!(
            titles(&[
                "Loom Glam Pack | Loom Glam - Top - Iris - Legacy",
                "Loom Glam Pack | Loom Glam - Top - Iris - Reborn",
                "Loom Glam Pack | Loom Glam - Top - Cranberry - Legacy",
                "Loom Glam Pack | Loom Glam - Top - Cranberry - Reborn",
            ]),
            ["Top - Cranberry", "Top - Iris"]
        );
        // no word of its own: the folder's
        assert_eq!(
            titles(&["Tavi Birthday | Top / Legacy 1", "Tavi Birthday | Top / Reborn 1"]),
            ["Tavi Birthday - Top"]
        );
    }

    #[test]
    fn a_length_and_a_piece_that_belong_to_the_name_are_put_back() {
        assert_eq!(
            titles(&["Vix Hunt | Vix // Moss Short // Perky", "Vix Hunt | Vix // Moss HUD | hud"]),
            ["Moss Short"]
        );
        assert_eq!(
            titles(&[
                "Oban Harness | OBAN ~ Legacy Harness Top",
                "Oban Harness | OBAN ~ Reborn Harness Top"
            ]),
            ["OBAN - Harness Top"]
        );
    }

    #[test]
    fn equal_titles_get_the_words_they_differ_by() {
        assert_eq!(
            titles(&[
                "Tavi Pack 1 | Tavi Sweater [Legacy]",
                "Tavi Pack 1 | Tavi Sweater [Reborn]",
                "Tavi Pack 2 | Tavi Sweater [Legacy]",
                "Tavi Pack 2 | Tavi Sweater [Reborn]",
            ]),
            ["Tavi Sweater - Pack 1", "Tavi Sweater - Pack 2"]
        );
        let tables = titles(&[
            "Zorb Table v3.05 | Zorb Table v3.05 (Legacy)",
            "Zorb Table v3.05 | Zorb Table v3.05 (Reborn)",
            "Zorb Table v3.10 | Zorb Table v3.10 (Legacy)",
            "Zorb Table v3.10 | Zorb Table v3.10 (Reborn)",
        ]);
        assert!(tables[0].ends_with("v3.05") && tables[1].ends_with("v3.10"), "{tables:?}");
        // a loose copy of the same thing is on its card (`copies`)
        assert_eq!(
            titles(&[
                "Kira Core Things | Kira Clutch",
                "Kira Core Things | Kira Clutch HUD | hud",
                "Kira Core Things | Kira Scarf",
                "Objects | Kira Clutch",
            ]),
            ["Kira Clutch", "Kira Scarf"]
        );
        // nor does a folder that only names the store
        assert_eq!(
            titles(&[
                "Kira Lane Board | Kira Arcade Lane Board (Legacy)",
                "Kira Lane Board | Kira Arcade Lane Board (Reborn)",
                "kira_old_files | Kira Arcade Lane Board (Legacy)",
                "kira_old_files | Kira Arcade Lane Board (Reborn)",
                "kira_old_files | Kira Arcade Sign",
            ])
            .iter()
            .filter(|t| t.contains("old"))
            .count(),
            0
        );
    }

    #[test]
    fn a_title_that_says_enough_stays() {
        for (lines, title) in [
            (
                ["Kira Boots | Kira Boots - Legacy", "Kira Boots | Kira Boots - Reborn"],
                "Kira Boots",
            ),
            (
                ["Moss Strap-On | Moss Strap-On S", "Moss Strap-On | Moss Strap-On M"],
                "Moss Strap On",
            ),
            (
                [
                    "Vela Ribbon Pumps | Ribbon Pumps (Legacy)",
                    "Vela Ribbon Pumps | Ribbon Pumps (Reborn)",
                ],
                "Ribbon Pumps",
            ),
        ] {
            assert_eq!(titles(&lines), [title]);
        }
    }

    #[test]
    fn words_that_led_to_something_taken_out_go() {
        assert_eq!(
            cleaned("Vela Mara Earrings for", "Vela Mara Earrings for lel"),
            "Vela Mara Earrings"
        );
        assert_eq!(cleaned("Vela Brow 1 - too - LL", "Vela Brow 1 / add too! (LL)"), "Vela Brow 1 - LL");
        assert_eq!(cleaned("B Cup - 5", "Slim (B Cup)(5'9\" 12%)"), "B Cup");
        assert_eq!(cleaned("Vela Mound - 6", "Vela Mound - 6"), "Vela Mound - 6", "no height");
        assert_eq!(cleaned("Moss Strap-On", "Moss Strap-On S"), "Moss Strap-On");
        assert_eq!(cleaned("Freckles A", "Freckles A"), "Freckles A");
        assert_eq!(cleaned("for", "for"), "for", "never empty");
    }

    #[test]
    fn a_word_goes_back_where_the_name_has_it() {
        let name = "[Moss] Moss ~ Legacy Lace & Bow Dress - Red";
        let all = words(name);
        let dress: Vec<Named> = all.iter().filter(|w| w.lower == "dress").cloned().collect();
        assert_eq!(put_back("Moss - Lace & Bow - Red", name, &dress), "Moss - Lace & Bow Dress - Red");
        assert_eq!(put_back("Other", name, &dress), "Other - Dress", "a title from elsewhere");
        let texts: Vec<&str> = words("[V-Tech] Vela's Mod v3.05 (0.5m)").iter().map(|w| w.text).collect();
        assert_eq!(texts, ["V-Tech", "Vela's", "Mod", "v3.05", "0.5m"]);
        assert_eq!(
            folder_words("Tavi Pack 1 - Unpacked (Legacy)"),
            [
                ("Tavi".to_string(), "tavi".to_string()),
                ("Pack 1".to_string(), "pack 1".to_string())
            ]
        );
    }

    #[test]
    fn a_word_that_led_to_something_goes_from_every_part_of_a_title() {
        assert_eq!(
            cleaned("Mira Contouring for - Light Skin", "Mira Contouring for Genus - Light Skin"),
            "Mira Contouring - Light Skin"
        );
        assert_eq!(cleaned("Mira Model X - Red", "Mira Model X - Red"), "Mira Model X - Red");
        assert_eq!(cleaned("Moss Strap On - Red", "Moss Strap On - Red"), "Moss Strap On - Red");
    }

    #[test]
    fn a_title_of_one_word_gets_the_products_name() {
        assert_eq!(
            titles(&[
                "Nela Body Skin | Nela Body Skin - Fair (Innie) | tattoo",
                "Nela Body Skin | Nela Body Skin - Tan (Innie) | tattoo",
                "Nela Body Skin | Nela Body Skin - Fair (Outie) | tattoo",
                "Nela Body Skin | Nela Body Skin - Tan (Outie) | tattoo",
            ]),
            ["Nela Body Skin - Innie", "Nela Body Skin - Outie"]
        );
        assert_eq!(
            titles(&[
                "Ink Raven | Ink Raven - Back - Faded | tattoo",
                "Ink Raven | Ink Raven - Back - Fresh | tattoo",
                "Ink Raven | Ink Raven - Arm - Faded | tattoo",
                "Ink Raven | Ink Raven - Arm - Fresh | tattoo",
            ]),
            ["Ink Raven - Arm", "Ink Raven - Back"]
        );
        // a store's name in brackets or of one word stays off the title
        for store in ["[Quiet Moth]", "Quiet ~"] {
            let lines = ["Thistle Lantern - Legacy", "Thistle Lantern - Reborn", "Mask"];
            let lines = lines.map(|name| format!("Quiet Moth Gift | {store} {name}"));
            let titles = titles(&[&lines[0], &lines[1], &lines[2]]);
            assert!(titles.contains(&"Thistle Lantern".to_string()), "{titles:?}");
        }
    }

    #[test]
    fn a_card_of_demos_says_so() {
        assert_eq!(
            titles(&[
                "Mira Skin DEMO | DEMO - Tarn - Skin - Mira - Snow - 2K BOM | tattoo",
                "Mira Skin DEMO | DEMO - Tarn - Skin - Mira - Blush - 2K BOM | tattoo",
                "Mira Skin DEMO | DEMO - Tarn - Skin - Mira - Frost - 2K BOM | tattoo",
            ])
            .iter()
            .filter(|t| pieces::demo(t))
            .count(),
            1
        );
        // one of them is the bought one
        let bought = titles(&["Vela Dress | Vela Dress - Legacy", "Vela Dress | Vela Dress - Reborn DEMO"]);
        assert!(bought.iter().all(|t| !pieces::demo(t) || t.contains("Reborn")), "{bought:?}");
    }
}
