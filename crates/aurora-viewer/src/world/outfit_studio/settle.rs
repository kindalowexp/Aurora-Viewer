//! The one answer the rules give an item: its category and its place on the
//! look, worked out together so that they cannot disagree.
//!
//! Many names match several of the built-in rules ("Skirt & Stockings",
//! "Hair with Hat", a corset "[Legacy]"). They are asked in a fixed order
//! and the first match answers: a HUD by its name, the user's own rules, a
//! garment, underwear and stockings, jewellery and what is worn beside the
//! clothes, makeup and skins, the piece's own words (`place_words`), its
//! folder, and last the name of a mesh body or head, which makers write on
//! clothes too, to say whom they fit. Clothing layers and body parts go by
//! their kind; only the tattoo and universal layers, which are anything,
//! are read by their words.
//!
//! A built-in rule is known by its id: its category may be one of the
//! user's (`Data::own_twin`). A category of the user's own rules, or of a
//! word the user added to a built-in one, always wins, and what the user
//! turned down is passed over for the next answer.

use super::board::{Place, Sure, place_of};
use super::tagging::{self, BODY_WORDS, HEAD_WORDS, HUD_WORDS, STARTS};
use super::{BUILTIN_CATEGORIES, CategoryId, Data, ItemInfo, Rule, is_hud_point, pieces, place_words, rule_update, unpack, wt};
use std::collections::BTreeSet;

/// What the rules settle on for one item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    /// The categories the user's own rules and added words give it.
    pub own: BTreeSet<CategoryId>,
    /// The built-in rules' answer; none beside a category of `own` that
    /// gives a place, which has answered already.
    pub built_in: Option<BuiltIn>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    /// The built-in category's id: "tops", "hats"…
    pub kind: &'static str,
    /// The category that stands for it: `kind`, or the user's of its name.
    pub category: CategoryId,
    /// The heads' category beside the bodies', when a name says both: which
    /// of the two it is `base` weighs.
    pub also: Option<CategoryId>,
    pub place: Place,
}

impl Settled {
    /// The place of the look: that of a category of the user's rules, else
    /// the built-in answer's.
    pub fn place(&self, data: &Data, item: &ItemInfo) -> Option<Place> {
        let hud = self.built_in.as_ref().filter(|b| b.kind == "huds").map(|b| b.place);
        hud.or_else(|| placed(data, &self.own).and_then(|kind| place_for(kind, item)))
            .or(self.built_in.as_ref().map(|b| b.place))
    }

    /// Whether `category`, one of the user's shown as a place of its own,
    /// takes the item. A HUD goes there only as one: no other rule places
    /// it.
    pub fn puts_in(&self, category: &CategoryId) -> bool {
        match &self.built_in {
            Some(b) if b.category == *category || b.also.as_ref() == Some(category) => true,
            Some(b) if b.kind == "huds" => false,
            _ => self.own.contains(category),
        }
    }
}

/// The first built-in category in `own`, in the order of the category list,
/// itself or the user's of its name.
fn placed(data: &Data, own: &BTreeSet<CategoryId>) -> Option<&'static str> {
    if own.is_empty() {
        return None;
    }
    let kinds: BTreeSet<&str> = own.iter().filter_map(|c| data.builtin_of(c)).collect();
    BUILTIN_CATEGORIES.iter().copied().find(|id| kinds.contains(id))
}

/// The place an item of the built-in category `kind` goes on: the
/// category's (`Place::of_category`), but an object of the makeup, tattoos
/// or skins shows with the accessories. On the body it would take off the
/// mesh head or body worn on its point.
pub(super) fn place_for(kind: &str, item: &ItemInfo) -> Option<Place> {
    match kind {
        "makeup" | "tattoos" | "skin" if item.is_attachment() => (!hud_named(&item.name)).then_some(Place::Accessories),
        _ => Place::of_category(kind),
    }
}

/// The place an item counts for in a saved look and a base outfit: that of
/// the look (`place_of`), but ears, makeup, tattoos and skins with the name
/// of a mesh head or body ("Vela Ears [Lelutka]") are a part of the base.
/// They show with the accessories, and still a look with a bag must not take
/// them off, nor a base go on without them. Those the user put on the
/// accessories by hand are accessories.
pub fn base_place(data: &Data, item: &ItemInfo, point: Option<u8>) -> Place {
    let (place, sure) = place_of(data, item, point);
    if place != Place::Accessories || !item.is_attachment() {
        return place;
    }
    let categories: Vec<CategoryId> = match (sure, data.items.get(&item.id)) {
        (Sure::Chosen, Some(meta)) if meta.place.is_none() => meta.categories.iter().cloned().collect(),
        (Sure::Guessed, _) => tagging::suggestions(data, item, point),
        _ => return place,
    };
    let part = |c: &CategoryId| matches!(data.builtin_of(c), Some("ears" | "makeup" | "tattoos" | "skin"));
    if !categories.iter().any(part) {
        return place;
    }
    // a tail, wings and horns are the outfit's, whatever body they fit
    let words = tagging::words(&item.name);
    if words
        .iter()
        .any(|w| matches!(pieces::key(w), "tail" | "wing" | "horn" | "antler" | "antenna"))
    {
        return place;
    }
    let said = ask(data, item, &item.name, point);
    if said.has(BODY_WORDS) || said.has(HEAD_WORDS) {
        Place::Body
    } else {
        place
    }
}

/// The built-in category a place taken from a name or a folder stands for.
fn kind_of(place: Place) -> &'static str {
    match place {
        Place::Hair => "hair",
        Place::Top => "tops",
        Place::Bottom => "bottoms",
        Place::Dress => "dresses",
        Place::Shoes => "shoes",
        Place::Jewelry => "jewelry",
        Place::Underwear => "underwear",
        Place::Stockings => "stockings",
        Place::Body => "body",
        Place::Alpha => "alphas",
        Place::Hud => "huds",
        Place::Accessories => "other",
    }
}

/// What the rules that are on say of one name.
#[derive(Default)]
struct Said {
    /// The built-in rules that match, one bit each (`STARTS`).
    rules: u64,
    own: BTreeSet<CategoryId>,
}

impl Said {
    fn has(&self, rule: &str) -> bool {
        STARTS.at(rule).is_some_and(|at| self.rules & (1 << at) != 0)
    }
}

/// Whether the built-in rule `rule` means the word at `at` of `words`: a
/// "Top Hat" and "Hi Tops" are no tops, an "S Head" is a hair's size, and
/// some words name a thing only alone (`place_words::another_thing`).
fn means(rule: &str, words: &[String], at: usize, shown: bool) -> bool {
    let near = |at: Option<usize>| at.and_then(|at| words.get(at)).map_or("", String::as_str);
    match rule {
        "tops" => {
            !(matches!(words[at].as_str(), "top" | "tops")
                && (matches!(near(Some(at + 1)), "hat" | "hats") || matches!(near(at.checked_sub(1)), "hi" | "high")))
        }
        HEAD_WORDS => !tagging::head_size(words, at),
        "hats-words" | "ears-words" | "weapons-words" | "held-words" => !shown && !place_words::another_thing(words, at),
        "gloves-words" | "stockings-words" => !place_words::another_thing(words, at),
        _ => true,
    }
}

/// Asks every rule that is on about `item` under `name`, its own or a
/// folder's.
fn ask(data: &Data, item: &ItemInfo, name: &str, point: Option<u8>) -> Said {
    let words = tagging::words(name);
    let shown = place_words::shown_on(&words);
    let counts = |rule: &str, at: usize| means(rule, &words, at, shown);
    let start = STARTS.said(&words, counts);
    let mut said = Said::default();
    for rule in data.rules.iter().filter(|r| r.enabled && r.when.is_for(item, point)) {
        let asked = &rule.when.name_words;
        let Some(at) = STARTS.at(&rule.id) else {
            // "S Head" names no head in a rule of the user's either
            let counts = |at: usize| rule.category != "head" || means(HEAD_WORDS, &words, at, shown);
            if asked.is_empty() || asked.iter().any(|w| tagging::word_matches(&words, w, counts)) {
                said.own.insert(rule.category.clone());
            }
            continue;
        };
        let first = &STARTS.rules[at];
        let mut matches = asked.is_empty();
        if *asked == first.when.name_words {
            matches |= start & (1 << at) != 0;
        } else {
            for word in asked {
                if !tagging::word_matches(&words, word, |at| counts(&rule.id, at)) {
                    continue;
                }
                if first.when.name_words.contains(word) || rule_update::was_word(&rule.id, word) {
                    matches = true;
                } else {
                    said.own.insert(rule.category.clone());
                }
            }
        }
        if !matches {
            continue;
        }
        if moved(data, rule, first) {
            said.own.insert(rule.category.clone());
        } else {
            said.rules |= 1 << at;
        }
    }
    let mut off = |rule: &str, wrong: bool| {
        if wrong && let Some(at) = STARTS.at(rule) {
            said.rules &= !(1 << at);
        }
    };
    // the "top" and "bottom" of lashes are the eyelids'
    let lashes = pieces::lashes(name);
    off("tops", lashes);
    off("bottoms", lashes);
    off(HUD_WORDS, !hud_named(name));
    said
}

/// Whether the user gave the built-in rule another category than its own.
fn moved(data: &Data, rule: &Rule, start: &Rule) -> bool {
    rule.category != start.category && data.own_twin(&start.category) != Some(&rule.category)
}

/// The words that say what a HUD beside a "+" does: "Dress + Color HUD".
const HUD_SORTS: &[&str] = &[
    "color", "colors", "colour", "colours", "texture", "textures", "option", "options", "style", "styles", "fatpack", "free", "bonus",
];

/// Whether an object's name says it is a HUD: "Kana Dress [HUD]", not a
/// thing sold with one ("Skirt w/ HUD", "Outfit + Color HUD", "Dress (HUD
/// included)"), nor the hair of an edition called "Deluxe HUD", nor a box or
/// an unpacker.
pub fn hud_named(name: &str) -> bool {
    let mut words: Vec<(&str, String)> = Vec::new();
    let mut rest = name;
    while let Some(from) = rest.find(char::is_alphanumeric) {
        let len = rest[from..].find(|c: char| !c.is_alphanumeric()).unwrap_or(rest.len() - from);
        words.push((&rest[..from], rest[from..from + len].to_lowercase()));
        rest = &rest[from + len..];
    }
    let hud = |w: &String| matches!(w.as_str(), "hud" | "huds");
    // what stands between a "+" and the HUD sold with a piece: not "Top + Skirt HUD"
    let of_a_hud = |w: &String| hud(w) || HUD_SORTS.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit());
    if !words.iter().any(|(_, w)| hud(w)) || unpack::says_box(name) {
        return false;
    }
    let (mut sold_with, mut plus) = (false, false);
    let mut before = "";
    for (at, (gap, word)) in words.iter().enumerate() {
        let next = words.get(at + 1).map_or("", |(_, w)| w.as_str());
        plus = (plus || (at > 0 && gap.ends_with(" + "))) && of_a_hud(word);
        // "HUD included", "HUD driven": the piece's
        let comes_with = matches!(next, "included" | "inside" | "driven" | "controlled" | "compatible" | "ready");
        if hud(word) && !sold_with && !plus && !comes_with && !matches!(gap.trim(), "+" | "&") && before != "deluxe" {
            return true;
        }
        let slash = || words.get(at + 1).is_some_and(|(gap, _)| gap.starts_with('/'));
        sold_with |= match word.as_str() {
            "with" | "incl" | "includes" | "including" | "inkl" | "mit" | "avec" => true,
            // "b&w hud" is one in black and white
            "w" => slash() || (gap.trim() != "&" && matches!(next, "hud" | "huds")),
            // only right before it: "No Rain Dance HUD" is one
            "no" | "without" | "via" | "by" | "has" | "and" | "plus" => matches!(next, "hud" | "huds"),
            _ => false,
        };
        before = word;
    }
    false
}

/// The places the rules that match `name`, a folder's, speak of; without
/// those the user turned down for the item.
pub fn places_named(data: &Data, item: &ItemInfo, name: &str, point: Option<u8>) -> BTreeSet<Place> {
    let said = ask(data, item, name, point);
    let declined = |c: &str| data.items.get(&item.id).is_some_and(|m| m.declined.contains(c));
    let own = said
        .own
        .iter()
        .filter(|c| !declined(c))
        .filter_map(|c| place_for(data.builtin_of(c)?, item));
    let rules = STARTS.rules.iter().enumerate().filter(|(at, _)| said.rules & (1 << at) != 0);
    let built_in = rules
        .filter(|(_, r)| !declined(data.own_twin(&r.category).unwrap_or(&r.category)))
        .filter_map(|(_, r)| place_for(&r.category, item));
    own.chain(built_in).collect()
}

const FROM_FOLDER: [Place; 6] = [Place::Hair, Place::Top, Place::Bottom, Place::Dress, Place::Shoes, Place::Jewelry];

/// The place the name of an item's folder gives, the nearest folder first,
/// for an item whose own name says nothing, and which folder it is: only a
/// piece of clothing, and only when the name gives one place ("Summer
/// Dress", not "Top and Skirt", nor a body brand that names every outfit).
/// A wrong guess would take the right piece off its place. The folder a
/// piece called only after whom it fits lies in is read like a piece's own
/// name ("legacy" in "Kana Flip Flops").
fn folder_place(data: &Data, item: &ItemInfo, point: Option<u8>) -> Option<(Place, usize)> {
    let fits_only = fits_only(&tagging::words(&item.name));
    // the garments' rules have their category's name for an id
    let wanted = |kind: &&str| {
        let declined = |m: &super::ItemMeta| m.declined.contains(data.own_twin(kind).map_or(*kind, |c| c.as_str()));
        data.rules.iter().any(|r| r.enabled && r.id == **kind) && !data.items.get(&item.id).is_some_and(declined)
    };
    for (at, name) in item.folders.iter().enumerate() {
        let places = places_named(data, item, name, point);
        let mut places: Vec<Place> = places.into_iter().filter(|p| FROM_FOLDER.contains(p)).collect();
        // its own folder, not one of all "Outfits"
        if places.is_empty() && fits_only && at == 0 && tagging::words(name).len() > 1 {
            let kind = place_words::kind_named(name).filter(wanted);
            places.extend(kind.and_then(Place::of_category).filter(|p| FROM_FOLDER.contains(p)));
        }
        let mut places = places.into_iter();
        match (places.next(), places.next()) {
            (None, _) => {}
            (Some(place), None) => return Some((place, at)),
            _ => return None,
        }
    }
    None
}

/// Words beside a body's name that say how a garment is cut for it, not
/// what it is.
const FITS: &[&str] = &[
    "perky",
    "petite",
    "pushup",
    "push",
    "up",
    "bombshell",
    "waifu",
    "lara",
    "x",
    "f",
    "m",
    "female",
    "male",
    "demo",
    "fatpack",
];
/// Words of the body itself: such a piece is one, whatever folder it lies in.
const PARTS: &[&str] = &["body", "hands", "feet"];

/// Whether the words of a name say only whom the piece fits ("Legacy
/// Perky", "lara X"): neither what it is nor a part of the body.
fn fits_only(words: &[String]) -> bool {
    let named = |rule: &str, word: &String| STARTS.at(rule).is_some_and(|at| STARTS.rules[at].when.name_words.contains(word));
    let part = |w: &str| PARTS.contains(&w) || matches!(w, "head" | "kopf");
    let fit = |w: &String| !part(w) && (FITS.contains(&w.as_str()) || named(BODY_WORDS, w) || named(HEAD_WORDS, w));
    !words.is_empty() && words.iter().all(fit)
}

/// Whether the folder at `at` that names a garment is the product's own of
/// a piece called after a mesh body ("Legacy" in "Kana Dress", "Kovo - Oslo
/// (Legacy)" in "Kovo - Oslo" in "#shoes"). The body itself, lying in an
/// outfit's folder, would otherwise be a dress, and the next dress take it
/// off.
fn own_folder(item: &ItemInfo, at: usize) -> bool {
    let words = tagging::words(&item.name);
    let named = |rule: &str, word: &String| STARTS.at(rule).is_some_and(|at| STARTS.rules[at].when.name_words.contains(word));
    let maker = |w: &String| named(BODY_WORDS, w) || named(HEAD_WORDS, w) || FITS.contains(&w.as_str());
    let says = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    if says(PARTS) {
        return false;
    }
    if words.iter().all(maker) {
        return !says(&["head", "kopf"]);
    }
    let mine = |w: &&String| !maker(w) && w.chars().nth(2).is_some() && !w.chars().all(char::is_numeric);
    let mine: Vec<&String> = words.iter().filter(mine).collect();
    item.folders.iter().take(at + 1).any(|folder| {
        let folder = tagging::words(folder);
        mine.iter().any(|w| folder.contains(w))
    })
}

/// Whether a layer is what clothes leave on the skin: "Thong Tan Lines",
/// "Sock Marks", not tights in tan with a line at the back.
fn leaves_marks(name: &str) -> bool {
    let words = tagging::words(name);
    let before = |at: usize| at.checked_sub(1).map_or("", |at| pieces::key(&words[at]));
    words.iter().enumerate().any(|(at, word)| match word.as_str() {
        "tanline" | "tanlines" | "marks" | "imprint" | "imprints" => true,
        "line" | "lines" | "mark" => matches!(before(at), "tan" | "bra" | "panty" | "thong" | "sock" | "stocking"),
        _ => false,
    })
}

/// Reads one item: its answers, passing over what the user turned down.
struct Reader<'a> {
    data: &'a Data,
    item: &'a ItemInfo,
    point: Option<u8>,
    said: Said,
}

impl Reader<'_> {
    /// The category that stands for the built-in one `kind`.
    fn category(&self, kind: &str) -> CategoryId {
        self.data.own_twin(kind).cloned().unwrap_or_else(|| kind.into())
    }

    fn declined(&self, kind: &str) -> bool {
        let declined = self.data.items.get(&self.item.id).map(|m| &m.declined).filter(|d| !d.is_empty());
        declined.is_some_and(|d| d.contains(&self.category(kind)))
    }

    /// Whether the rule `rule` gives the item `kind`.
    fn gives(&self, rule: &str, kind: &str) -> bool {
        self.said.has(rule) && !self.declined(kind)
    }

    /// Whether the user does not want `kind` by the piece's own words or by
    /// its size: it was turned down for the item, or no rule that is on puts
    /// objects there any more. The accessories never had a rule.
    fn turned_down(&self, kind: &str) -> bool {
        let gives = |r: &Rule| match STARTS.at(&r.id).map(|at| &STARTS.rules[at]) {
            Some(start) if !moved(self.data, r, start) => start.category == kind,
            _ => r.category == kind,
        };
        let mut rules = self.data.rules.iter().filter(|r| r.enabled && r.when.wearable_types.is_empty());
        self.declined(kind) || (kind != "other" && !rules.any(gives))
    }

    fn answer(&self, kind: &'static str) -> BuiltIn {
        BuiltIn {
            kind,
            category: self.category(kind),
            also: None,
            place: place_for(kind, self.item).unwrap_or(Place::Accessories),
        }
    }

    /// A body part or a clothing layer whose kind says what it is.
    fn by_type(&self) -> Option<BuiltIn> {
        let (rule, kind) = match self.item.flags_type {
            wt::UNDERSHIRT | wt::UNDERPANTS if self.gives("underwear-words", "underwear") => ("underwear-words", "underwear"),
            wt::SHIRT | wt::JACKET | wt::UNDERSHIRT => ("tops-type", "tops"),
            wt::PANTS | wt::UNDERPANTS | wt::SKIRT => ("bottoms-type", "bottoms"),
            wt::SHOES => ("shoes-type", "shoes"),
            // an older rule of the user's may still have them with the shoes
            wt::SOCKS if self.said.has("shoes-type") && !self.said.has("stockings-type") => ("shoes-type", "shoes"),
            wt::SOCKS => ("stockings-type", "stockings"),
            wt::GLOVES => ("gloves-type", "gloves"),
            wt::ALPHA => ("alphas", "alphas"),
            wt::SKIN => ("skin", "skin"),
            wt::SHAPE | wt::PHYSICS => ("body", "body"),
            // no rule asks for the system hair's kind
            wt::HAIR => return (!self.turned_down("hair")).then(|| self.answer("hair")),
            _ => return None,
        };
        self.gives(rule, kind).then(|| self.answer(kind))
    }

    /// A tattoo or universal layer, by its words, then by its folder's. A
    /// garment's words count for none: it never takes one off. The lines a
    /// thong or a sock leaves are the skin's. A layer of a kit of tights is
    /// one of them whatever its own name shows (`kit`: "Swirl Overlay").
    fn by_layer(&self) -> Option<BuiltIn> {
        if !self.declined("stockings") && super::kit::of(self.item).is_some() {
            return Some(self.answer("stockings"));
        }
        const WORDS: [(&str, &str); 6] = [
            ("stockings-words", "stockings"),
            ("stockings-layers", "stockings"),
            ("makeup-words", "makeup"),
            ("makeup-layers", "makeup"),
            ("tattoos-words", "tattoos"),
            ("skin-words", "skin"),
        ];
        let from = |said: &Said, list: &[(&str, &'static str)]| {
            let found = list.iter().find(|(rule, kind)| said.has(rule) && !self.declined(kind));
            found.map(|(_, kind)| *kind)
        };
        let words: &[(&str, &'static str)] = if leaves_marks(&self.item.name) { &WORDS[2..] } else { &WORDS };
        let kind = from(&self.said, &[("underwear-words", "underwear")])
            .filter(|_| words.len() == WORDS.len())
            .or_else(|| from(&self.said, words))
            .or_else(|| from(&self.said, &[("skin-layers", "skin")]))
            .or_else(|| {
                let mut folders = self.item.folders.iter();
                folders.find_map(|name| from(&ask(self.data, self.item, name, self.point), words))
            })
            // an older skin rule the user changed still asks for the layers
            .or_else(|| from(&self.said, &[("skin", "skin"), ("tattoos-type", "tattoos")]))?;
        Some(self.answer(kind))
    }

    /// An object, by its name and its folders.
    fn by_name(&self) -> Option<BuiltIn> {
        const GARMENTS: [&str; 5] = ["tops", "bottoms", "dresses", "shoes", "hair"];
        const BESIDE: [(&str, &str); 9] = [
            ("jewelry-words", "jewelry"),
            ("gloves-words", "gloves"),
            ("hats-words", "hats"),
            ("ears-words", "ears"),
            ("weapons-words", "weapons"),
            ("held-words", "held"),
            ("makeup-words", "makeup"),
            ("tattoos-words", "tattoos"),
            ("skin-words", "skin"),
        ];
        const THINGS: [&str; 7] = [
            "underwear-words",
            "stockings-words",
            "gloves-words",
            "hats-words",
            "ears-words",
            "weapons-words",
            "held-words",
        ];
        // the garments' rules have their category's name for an id
        if let Some(kind) = GARMENTS.into_iter().find(|kind| self.gives(kind, kind)) {
            return Some(self.answer(kind));
        }
        let words = tagging::words(&self.item.name);
        let named = place_words::kind_named(&self.item.name);
        let wanted = named.filter(|kind| !self.turned_down(kind));
        if let Some(kind) = wanted.filter(|kind| GARMENTS.contains(kind)) {
            // "Mila Short" in a hair's folder is a hair
            if place_words::only_a_cut(&self.item.name)
                && !self.turned_down("hair")
                && folder_place(self.data, self.item, self.point).is_some_and(|(place, _)| place == Place::Hair)
            {
                return Some(self.answer("hair"));
            }
            return Some(self.answer(kind));
        }
        // an applier paints a garment on a system body: nothing to wear
        let applier = place_words::applier(&words);
        let spoken = STARTS.said(&words, |_, _| true);
        let speaks = |rule: &str| STARTS.at(rule).is_some_and(|at| spoken & (1 << at) != 0);
        if !applier && self.gives("underwear-words", "underwear") {
            return Some(self.answer("underwear"));
        }
        // "Fishnet Gloves" are gloves
        if !applier && !speaks("gloves-words") && self.gives("stockings-words", "stockings") {
            return Some(self.answer("stockings"));
        }
        if let Some((_, kind)) = BESIDE.into_iter().find(|(rule, kind)| self.gives(rule, kind)) {
            return Some(self.with_the_hair(kind));
        }
        // a bag with an arm's pose is a bag
        if named.is_none() && self.gives("aos-words", "aos") {
            return Some(self.answer("aos"));
        }
        if let Some(kind) = wanted {
            return Some(self.with_the_hair(kind));
        }
        // a hat stays an accessory when the hats are turned down
        if named.is_some_and(|kind| Place::of_category(kind) == Some(Place::Accessories)) && !self.declined("other") {
            return Some(self.with_the_hair("other"));
        }
        let (body, head) = (self.gives(BODY_WORDS, "body"), self.gives(HEAD_WORDS, "head"));
        if let Some((place, at)) = folder_place(self.data, self.item, self.point)
            && (!(self.said.has(BODY_WORDS) || self.said.has(HEAD_WORDS)) || own_folder(self.item, at))
        {
            return Some(self.answer(kind_of(place)));
        }
        // an ear's blush, a tail's deformer, a tights applier "[Legacy]" are
        // none of what they name, and no body either
        if (body || head) && THINGS.into_iter().any(speaks) && !self.declined("other") {
            return Some(self.answer("other"));
        }
        if body {
            let also = head.then(|| self.category("head"));
            return Some(BuiltIn {
                also,
                ..self.answer("body")
            });
        }
        if head {
            return Some(self.answer("head"));
        }
        // "S Head - XL Breast": a hair sold in head sizes
        (tagging::sized_head(&self.item.name) && !self.turned_down("hair")).then(|| self.answer("hair"))
    }

    /// What is worn beside the clothes; in a hair's folder a hat, a bow or a
    /// cat's ears go on with the hair.
    fn with_the_hair(&self, kind: &'static str) -> BuiltIn {
        let mut answer = self.answer(kind);
        if matches!(kind, "gloves" | "hats" | "ears" | "held" | "other")
            && folder_place(self.data, self.item, self.point).is_some_and(|(place, _)| place == Place::Hair)
        {
            if kind == "other" {
                return self.answer("hair");
            }
            answer.place = Place::Hair;
        }
        answer
    }
}

/// Settles what `item` is; `point` is the one it is worn on now, if it is
/// worn. The categories the user turned down for it are left out, those it
/// is in by hand are not.
pub fn settle(data: &Data, item: &ItemInfo, point: Option<u8>) -> Settled {
    let point = point.filter(|p| *p != 0).or(item.saved_point().filter(|p| *p != 0));
    let mut said = ask(data, item, &item.name, point);
    let mut own = std::mem::take(&mut said.own);
    if let Some(meta) = data.items.get(&item.id) {
        own.retain(|c| !meta.declined.contains(c));
    }
    let read = Reader { data, item, point, said };
    if item.is_attachment() {
        let on_screen = point.is_some_and(is_hud_point);
        let hud = read.gives("huds", "huds") || read.gives(HUD_WORDS, "huds");
        if hud || on_screen {
            // "Kana Dress HUD" is no dress, whatever rule names it; an AO is
            // often a HUD
            let beside = |kind: &str| matches!(Place::of_category(kind), Some(Place::Accessories | Place::Hud));
            own.retain(|c| data.builtin_of(c).is_none_or(beside));
            return Settled {
                own,
                built_in: hud.then(|| read.answer("huds")),
            };
        }
    }
    if placed(data, &own).is_some() {
        return Settled { own, built_in: None };
    }
    let built_in = if item.is_attachment() {
        read.by_name()
    } else if item.is_clothing() && matches!(item.flags_type, wt::TATTOO | wt::UNIVERSAL) {
        read.by_layer()
    } else {
        read.by_type()
    };
    Settled { own, built_in }
}

#[cfg(test)]
mod tests {
    use super::super::board::{Sure, Worn, own_place, place_of};
    use super::super::tagging::{Condition, suggestions};
    use super::super::{AT_BODYPART, AT_CLOTHING, AT_OBJECT, WornItem};
    use super::*;
    use std::collections::HashSet;
    use uuid::Uuid;

    fn item(name: &str, asset_type: i32, flags_type: u8, folders: &[&str]) -> ItemInfo {
        ItemInfo {
            id: Uuid::from_u128(1),
            name: name.into(),
            asset_type,
            flags_type,
            copy: true,
            folders: folders.iter().map(|f| (*f).to_string()).collect(),
        }
    }

    fn object(name: &str, folders: &[&str]) -> ItemInfo {
        item(name, AT_OBJECT, 0, folders)
    }

    fn layer(name: &str, folders: &[&str]) -> ItemInfo {
        item(name, AT_CLOTHING, wt::TATTOO, folders)
    }

    fn own_rule(word: &str, category: &str) -> Rule {
        Rule {
            id: "mine".into(),
            enabled: true,
            category: category.into(),
            when: Condition {
                name_words: vec![word.into()],
                ..Default::default()
            },
        }
    }

    /// The item's place, and its categories in one text.
    fn read(data: &Data, item: &ItemInfo) -> (Place, String) {
        (place_of(data, item, None).0, suggestions(data, item, None).join(" "))
    }

    fn check(rows: &[(&str, Place, &str)]) {
        let data = Data::default();
        for (name, place, category) in rows {
            assert_eq!(read(&data, &object(name, &[])), (*place, (*category).to_string()), "{name}");
        }
    }

    #[test]
    fn underwear_and_stockings_are_places_of_their_own() {
        check(&[
            ("Mira Bralette [Legacy]", Place::Underwear, "underwear"),
            ("Tilly G-String (Reborn)", Place::Underwear, "underwear"),
            ("Tilly Garter Belt", Place::Underwear, "underwear"),
            ("Tilly Garter", Place::Accessories, "other"),
            ("Mira Top with Bra", Place::Top, "tops"),
            ("Kana Skirt + Thong", Place::Bottom, "bottoms"),
            ("Vela Dress (with Panties)", Place::Dress, "dresses"),
            ("Runa Thong Sandals", Place::Shoes, "shoes"),
            ("Mira Corset and Panties", Place::Top, "tops"),
            ("Nima Bikini Bottom", Place::Bottom, "bottoms"),
            ("Kana Boxers HUD", Place::Hud, "huds"),
            ("Runa Bra Applier", Place::Accessories, ""),
            ("Ilse Tights [Legacy] 2.0", Place::Stockings, "stockings"),
            ("Kana Skirt & Stockings", Place::Bottom, "bottoms"),
            ("Ilse Fishnet Gloves", Place::Accessories, "gloves"),
            ("Ilse Garden Hose", Place::Accessories, ""),
        ]);
        let data = Data::default();
        let socks = read(&data, &object("Kana Socks", &["Runa Boots"]));
        assert_eq!(socks, (Place::Stockings, "stockings".into()), "its own name before the folder's");
        assert_eq!(place_of(&data, &object("Runa Bra Applier", &[]), None).1, Sure::Unknown);
    }

    #[test]
    fn every_layer_of_a_kit_of_tights_is_one_of_the_stockings() {
        let data = Data::default();
        let kit = ["Kova - Layered Pantyhose FULL 2.4"];
        for name in [
            "1 Kova - Waistband Black",
            "2 Kova - One Leg Red",
            "3 Kova - Swirl Overlay Legs Tintable",
        ] {
            assert_eq!(read(&data, &layer(name, &kit)), (Place::Stockings, "stockings".into()), "{name}");
        }
        let skin = read(&data, &layer("Kova - Swirl Overlay Legs", &["Kova Tattoos"]));
        assert_eq!(skin.0, Place::Body, "no number, no kit");
    }

    #[test]
    fn what_is_worn_beside_the_clothes_has_its_category() {
        check(&[
            ("Juna Top Hat", Place::Accessories, "hats"),
            ("Lorna Elf Ears - Genus", Place::Accessories, "ears"),
            ("Orla Sword", Place::Accessories, "weapons"),
            ("Orla Umbrella", Place::Accessories, "held"),
            ("Vela Female AO", Place::Accessories, "aos"),
            ("Runa Arm Warmers", Place::Accessories, "gloves"),
            ("Orla Backpack (carry pose)", Place::Accessories, "other"),
            ("Runa Lashes - Top", Place::Accessories, "makeup"),
            ("Runa Liner Soft", Place::Accessories, ""),
            ("Vela Collar", Place::Jewelry, "jewelry"),
            ("Vela CatEars", Place::Accessories, "ears"),
            ("Vela Sword Display Stand", Place::Accessories, ""),
            ("Vela Shape A Cup", Place::Accessories, ""),
            ("Vela Ear Blush [Lelutka]", Place::Accessories, "other"),
            ("Vela Tights - Feet Applier", Place::Accessories, "other"),
        ]);
        let data = Data::default();
        let hat = |folder: &str| read(&data, &object("Juna Witch Hat", &[folder]));
        assert_eq!(hat("Juna Hair"), (Place::Hair, "hats".into()), "it goes on with the hair");
        assert_eq!(hat("Juna Dress"), (Place::Accessories, "hats".into()));
    }

    #[test]
    fn a_word_counts_only_whole() {
        check(&[
            ("Nima Pumpkin Hair", Place::Hair, "hair"),
            ("Pumpkin Patch", Place::Accessories, ""),
            ("Fair Booth", Place::Accessories, ""),
            ("Oak Dresser", Place::Accessories, ""),
            ("Slate Rock 5", Place::Accessories, ""),
            ("Orla Booties", Place::Shoes, "shoes"),
            ("Mira Tanktop", Place::Top, "tops"),
            ("Vela Hi Tops (Legacy)", Place::Shoes, "shoes"),
            ("Goldring", Place::Accessories, ""),
            ("Gold Ring", Place::Jewelry, "jewelry"),
        ]);
    }

    #[test]
    fn a_layer_goes_by_its_words_and_never_to_a_garments_place() {
        let data = Data::default();
        for (name, folder, place, category) in [
            ("Ilse Glitter Tights", "", Place::Stockings, "stockings"),
            ("Vela Waistband Red", "Vela Pantyhose", Place::Stockings, "stockings"),
            ("Vela Pasties", "Vela Dress", Place::Underwear, "underwear"),
            ("Runa Liner Soft", "", Place::Body, "makeup"),
            ("Runa Milk Tone", "", Place::Body, "skin"),
            ("Runa Scar", "", Place::Body, "tattoos"),
            ("Zorblax", "Runa Skins", Place::Body, "skin"),
            ("Zorblax", "", Place::Body, "tattoos"),
            ("Vela Shorts", "Vela Dress", Place::Body, "tattoos"),
        ] {
            let folders: &[&str] = if folder.is_empty() { &[] } else { &[folder] };
            assert_eq!(read(&data, &layer(name, folders)), (place, category.to_string()), "{name}");
        }
        assert_eq!(
            place_of(&data, &layer("Ilse Tights", &[]), None).1,
            Sure::Guessed,
            "it can be moved"
        );
        assert_eq!(place_of(&data, &layer("Zorblax", &[]), None).1, Sure::Fixed);
    }

    #[test]
    fn the_other_kinds_of_clothing_and_body_parts_go_by_their_type() {
        let data = Data::default();
        for (name, asset_type, kind, place, category) in [
            ("Kana Skirt", AT_CLOTHING, wt::SOCKS, Place::Stockings, "stockings"),
            ("Kana Dress", AT_CLOTHING, wt::GLOVES, Place::Accessories, "gloves"),
            ("Kana Bra", AT_CLOTHING, wt::UNDERSHIRT, Place::Underwear, "underwear"),
            ("Kana Vest", AT_CLOTHING, wt::UNDERSHIRT, Place::Top, "tops"),
            ("Kana Boxers", AT_CLOTHING, wt::UNDERPANTS, Place::Underwear, "underwear"),
            ("Kana Bra", AT_CLOTHING, wt::ALPHA, Place::Alpha, "alphas"),
            ("Kana Boots", AT_CLOTHING, wt::PANTS, Place::Bottom, "bottoms"),
            ("Kana Lips", AT_BODYPART, wt::SKIN, Place::Body, "skin"),
            ("Kana Dress", AT_BODYPART, wt::SHAPE, Place::Body, "body"),
            ("Kana", AT_BODYPART, wt::HAIR, Place::Body, "hair"),
            ("Genus", AT_BODYPART, wt::EYES, Place::Body, ""),
        ] {
            let it = item(name, asset_type, kind, &[]);
            assert_eq!(read(&data, &it), (place, category.to_string()), "{name} {kind}");
        }
    }

    #[test]
    fn a_hud_is_told_by_its_name_and_what_is_sold_with_one_is_not() {
        check(&[
            ("Pella Skirt HUD", Place::Hud, "huds"),
            ("Pella Skirt w/ HUD", Place::Bottom, "bottoms"),
            ("Pella Skirt with HUD", Place::Bottom, "bottoms"),
            ("Kana Outfit + HUD", Place::Dress, "dresses"),
            ("Pella Hairstyle [DELUXE HUD]", Place::Hair, "hair"),
            ("Pella Hairstyle /DELUXE PACK [HUD]", Place::Hud, "huds"),
            ("Pella Hair [Full HUD]", Place::Hud, "huds"),
            ("Kana Dress [FATPACK HUD]", Place::Hud, "huds"),
            ("Kana Dress : b&w hud", Place::Hud, "huds"),
            ("Pella Mask w/ HUD", Place::Accessories, "other"),
        ]);
        assert!(!hud_named("Pella Unpacker HUD"), "a box");
        assert!(!hud_named("Zorbhud"));
        assert!(hud_named("HUD"));
        let data = Data::default();
        let hud = place_of(&data, &object("Pella Skirt HUD", &[]), None);
        assert_eq!(hud, (Place::Hud, Sure::Guessed), "it can be moved");
    }

    #[test]
    fn a_choice_by_hand_wins_over_a_hud_by_its_name() {
        let skirt = object("Kana Skirt HUD", &[]);
        let mut data = Data::default();
        data.set_place(skirt.id, Some(Place::Bottom));
        assert_eq!(place_of(&data, &skirt, None), (Place::Bottom, Sure::Chosen));
        let mut data = Data::default();
        data.set_category(skirt.id, "bottoms", true);
        assert_eq!(place_of(&data, &skirt, None), (Place::Bottom, Sure::Chosen));
        let mut data = Data::default();
        data.set_category(skirt.id, "huds", false);
        assert_eq!(
            read(&data, &skirt),
            (Place::Bottom, "bottoms".into()),
            "turned down: its other words"
        );
        let mut data = Data::default();
        data.set_category(skirt.id, "huds", true);
        let plain = object("Kana Panel", &[]);
        assert_eq!(place_of(&data, &plain, None), (Place::Hud, Sure::Chosen));
        // no rule of the user's makes a dress of it, nor puts it on a place of their own
        let mut data = Data::default();
        let evening = data.add_category("Evening", None).expect("a category");
        data.set_category_place(&evening, true);
        data.rules.push(own_rule("kana", "dresses"));
        data.rules.push(Rule {
            id: "mine too".into(),
            ..own_rule("kana", &evening)
        });
        assert_eq!(read(&data, &skirt), (Place::Hud, format!("huds {evening}")));
        assert_eq!(own_place(&data, &skirt, None), None);
        assert_eq!(own_place(&data, &object("Kana Skirt", &[]), None), Some(evening));
    }

    #[test]
    fn the_products_folder_counts_before_a_bodys_name() {
        let data = Data::default();
        for (name, folders, place) in [
            ("Legacy", &["Kana Dress"][..], Place::Dress),
            ("Legacy Perky", &["Kana Dress"], Place::Dress),
            ("reborn", &["Kana Hoodie : reborn"], Place::Top),
            ("Kovo - Oslo (Legacy)", &["Kovo - Oslo", "#shoes"], Place::Shoes),
            ("Juna Tessa head 2 Fitted", &["Juna Hair Tessa"], Place::Hair),
            ("[BODY] Legacy (f)", &["Kana Dress"], Place::Body),
            ("Lelutka Evolution Mona", &["Red Dress"], Place::Body),
            ("Kovo - Legacy", &["Top and Skirt"], Place::Body),
            ("Lelutka Head", &["Heads"], Place::Body),
            ("Lelutka Head", &["Red Dress"], Place::Body),
        ] {
            assert_eq!(place_of(&data, &object(name, folders), None), (place, Sure::Guessed), "{name}");
        }
    }

    #[test]
    fn the_category_is_the_places() {
        check(&[
            ("Runa Bodysuit", Place::Dress, "dresses"),
            ("Mira Corset", Place::Top, "tops"),
            ("Tilly Sweatpants", Place::Bottom, "bottoms"),
            ("Runa Belt", Place::Accessories, "other"),
            ("Juna S Head", Place::Hair, "hair"),
            ("Lelutka Body Bridge", Place::Body, "body head"),
        ]);
        let corset = object("Mira Corset", &[]);
        let mut data = Data::default();
        data.set_category(corset.id, "tops", false);
        assert_eq!(read(&data, &corset), (Place::Accessories, String::new()));
        // a category of the user's called like the built-in one is the same
        let mut data = Data::default();
        let tops = data.add_category("Tops", None).expect("a category");
        assert_eq!(read(&data, &corset), (Place::Top, tops.clone()));
        assert_eq!(read(&data, &object("Mira Shirt", &[])), (Place::Top, tops.clone()));
        assert_eq!(read(&data, &object("Legacy", &["Mira Hoodie"])), (Place::Top, tops.clone()));
        data.set_category(corset.id, &tops, false);
        assert_eq!(read(&data, &corset), (Place::Accessories, String::new()));
    }

    #[test]
    fn a_rule_of_the_users_answers_before_the_built_in_ones() {
        let mut data = Data::default();
        let evening = data.add_category("Evening", None).expect("a category");
        let dress = object("Kana Dress", &[]);
        data.rules.push(own_rule("kana", &evening));
        assert_eq!(
            read(&data, &dress),
            (Place::Dress, format!("dresses {evening}")),
            "it gives no place"
        );
        data.rules.pop();
        data.rules.push(own_rule("kana", "tops"));
        assert_eq!(read(&data, &dress), (Place::Top, "tops".into()));
        data.rules.pop();
        // a word added to a built-in rule is the user's too
        let shoes = data.rules.iter_mut().find(|r| r.id == "shoes").expect("a default rule");
        shoes.when.name_words.push("kana".into());
        assert_eq!(read(&data, &dress), (Place::Shoes, "shoes".into()));
        // but a word the rule came with once is the rule's
        let shoes = data.rules.iter_mut().find(|r| r.id == "shoes").expect("a default rule");
        shoes.when.name_words.push("dresses".into());
        shoes.when.name_words.push("pump*".into());
        assert_eq!(read(&data, &object("Mira Dress Pumpkin", &[])).0, Place::Dress);
        assert_eq!(read(&data, &object("Mira Pumpkin", &[])).0, Place::Shoes);
    }

    #[test]
    fn a_bra_put_on_takes_nothing_off() {
        let data = Data::default();
        let id = Uuid::from_u128;
        let named = |n: u128, name: &str| ItemInfo {
            id: id(n),
            ..object(name, &[])
        };
        let items = [
            named(1, "Runa Top"),
            named(2, "Pella Skirt"),
            named(3, "Mira Bralette"),
            named(4, "Ilse Tights"),
        ];
        let worn = [1, 2].map(|n| WornItem {
            item: id(n),
            ..Default::default()
        });
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &HashSet::new(),
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        for (n, place) in [(3, Place::Underwear), (4, Place::Stockings)] {
            let change = board.drop_item(id(n), place, false).expect("it goes on");
            assert!(change.remove.is_empty());
            assert_eq!(change.wear, vec![id(n)]);
        }
    }

    #[test]
    fn a_garment_that_only_speaks_of_its_hud_is_none() {
        for name in [
            "Vela Dress (HUD included)",
            "Vela Dress + Color HUD",
            "Vela Dress [Legacy] + 20 Colors HUD",
            "Vela Dress (w. HUD)",
            "Vela Dress w HUD",
            "Vela Dress [No HUD]",
            "Vela Dress (without HUD)",
            "Vela Dress [HUD Controlled]",
            "Vela Dress (HUD ready)",
            "Vela Dress via HUD",
            "Vela Dress mit HUD",
            "Vela Kleid inkl. HUD",
            "Vela Robe avec HUD",
            "Vela Dress and HUD",
            "Vela Dress plus HUD",
            "Vela Dress HUD driven",
        ] {
            assert_eq!(read(&Data::default(), &object(name, &[])).0, Place::Dress, "{name}");
        }
        for name in [
            "Vela Dress HUD",
            "Vela Top + Skirt HUD",
            "Vela Dress Red + Blue HUD",
            "+Vela+ Color HUD",
            "Vela Thong & Belly Chain - All Colors HUD",
            "No Rain Dance Hud By Vela",
            "V.E.L.W. phone HUD",
            "Vela b&w hud",
        ] {
            assert!(hud_named(name), "{name}");
        }
    }

    #[test]
    fn a_garment_with_a_rarer_word_has_its_place() {
        check(&[
            ("Sword Maiden Outfit", Place::Dress, "dresses"),
            ("Bunny Ears Costume", Place::Dress, "dresses"),
            ("Bow Bikini", Place::Dress, "dresses"),
            ("Fishnet Outfit", Place::Dress, "dresses"),
            ("Vela Bunny Ears", Place::Accessories, "ears"),
            ("Vela - Kana Short - Legacy", Place::Bottom, "bottoms"),
            ("Vela Pella Crop - LEGACY", Place::Top, "tops"),
            ("vela / mira - silk slip / cream (maitreya)", Place::Dress, "dresses"),
            ("Vela Bikini Swimsuit Bottom XS", Place::Bottom, "bottoms"),
            ("Vela's Intimates (M) - Black", Place::Underwear, "underwear"),
            ("Vela Ankle Bootie - Legacy", Place::Shoes, "shoes"),
            ("Vela Kurze Hose", Place::Bottom, "bottoms"),
            ("Vela Hose", Place::Stockings, "stockings"),
            ("Vela Skate Board - add to wear", Place::Accessories, ""),
        ]);
    }

    #[test]
    fn the_lines_clothes_leave_are_the_skins() {
        let data = Data::default();
        for (name, folder, place) in [
            ("Vela Thong Tan Lines", "", Place::Body),
            ("Vela Bra Tanlines", "", Place::Body),
            ("Vela Panty Lines", "", Place::Body),
            ("Vela Sock Marks", "Vela Sock Marks", Place::Body),
            ("Vela Stocking Marks", "", Place::Body),
            ("Vela Fishnet Imprint", "", Place::Body),
            // tan is a colour, a line a seam
            ("Vela Tights - Tan", "", Place::Stockings),
            ("Vela Stockings Back Line", "", Place::Stockings),
            ("Vela Thong Tan", "", Place::Underwear),
        ] {
            let folders: &[&str] = if folder.is_empty() { &[] } else { &[folder] };
            assert_eq!(read(&data, &layer(name, folders)).0, place, "{name}");
        }
    }

    #[test]
    fn a_piece_named_by_its_fit_alone_is_what_its_own_folder_says() {
        let mut data = Data::default();
        for (name, folders, place) in [
            ("legacy", &["vela. kana flip flops", "#shoes"][..], Place::Shoes),
            ("lara X", &["vela. kana flip flops"], Place::Shoes),
            ("perky", &["vela. runa outfit : legacy"], Place::Dress),
            ("legacy", &["vela. runa outfit : legacy"], Place::Dress),
            // a body, a folder of all outfits, a folder further up
            ("Legacy Body", &["vela. runa outfit : legacy"], Place::Body),
            ("Legacy", &["Outfits"], Place::Body),
            ("Legacy", &["Legacy", "vela. runa outfit"], Place::Body),
            // a name with a word of its own
            ("Vela Zorblax", &["vela. runa outfit"], Place::Accessories),
        ] {
            assert_eq!(read(&data, &object(name, folders)).0, place, "{name} {folders:?}");
        }
        let flops = object("legacy", &["vela. kana flip flops"]);
        data.set_category(flops.id, "shoes", false);
        assert_eq!(read(&data, &flops).0, Place::Body, "turned down");
        let mut data = Data::default();
        data.rules.retain(|r| r.id != "shoes");
        assert_eq!(read(&data, &flops).0, Place::Body, "the user deleted the shoes' rule");
    }

    #[test]
    fn makeup_confirmed_on_an_object_takes_no_head_off() {
        let id = Uuid::from_u128;
        let named = |n: u128, name: &str| ItemInfo {
            id: id(n),
            flags_type: 2,
            ..object(name, &[])
        };
        let items = [
            named(1, "Vela Head"),
            named(2, "Vela Lashes"),
            named(3, "Vela Rose Tattoo"),
            named(4, "Vela Face Freckles"),
        ];
        let mut data = Data::default();
        for (it, category) in items[1..].iter().zip(["makeup", "tattoos", "skin"]) {
            assert_eq!(read(&data, it), (Place::Accessories, category.to_string()));
            data.set_category(it.id, category, true);
            assert_eq!(place_of(&data, it, None), (Place::Accessories, Sure::Chosen), "{category}");
        }
        let worn = [WornItem {
            item: id(1),
            point: 2,
            ..Default::default()
        }];
        let board = Worn {
            data: &data,
            worn: &worn,
            pinned: &HashSet::new(),
            info: |u: Uuid| items.iter().find(|i| i.id == u).cloned(),
        };
        for n in 2..=4 {
            let change = board.wear_items(&[id(n)]).expect("it goes on");
            assert!(change.remove.is_empty(), "{n}");
        }
        // a layer of the makeup is on the body as before
        let layer = layer("Vela Blush", &[]);
        data.set_category(layer.id, "makeup", true);
        assert_eq!(place_of(&data, &layer, None), (Place::Body, Sure::Chosen));
    }

    #[test]
    fn a_rule_of_the_users_puts_a_hud_among_the_aos_too() {
        let mut data = Data::default();
        data.rules.push(own_rule("zorblax", "aos"));
        let hud = item("Zorblax Walker", AT_OBJECT, 33, &[]);
        assert_eq!(read(&data, &hud), (Place::Hud, "huds aos".into()));
        // one by its name stays a HUD of the look
        let named = object("Zorblax Walker HUD", &[]);
        assert_eq!(read(&data, &named), (Place::Hud, "huds aos".into()));
        // but it is no garment, under whatever name the category has
        data.rules.push(Rule {
            id: "mine too".into(),
            ..own_rule("zorblax", "tops")
        });
        assert_eq!(read(&data, &named), (Place::Hud, "huds aos".into()));
        data.add_category("Top", None).expect("a category");
        assert_eq!(read(&data, &named), (Place::Hud, "huds aos".into()));
    }

    #[test]
    fn a_users_category_named_like_a_built_in_one_names_its_place() {
        let mut data = Data::default();
        let top = data.add_category("Top", None).expect("a category");
        data.rules.push(own_rule("zorblax", &top));
        let piece = object("Legacy", &["Zorblax"]);
        assert_eq!(places_named(&data, &piece, "Zorblax", None), BTreeSet::from([Place::Top]));
    }

    #[test]
    fn a_hair_called_short_is_the_hair_its_folder_says() {
        let mut data = Data::default();
        for name in ["Vela - Mila Short", "Vela - Mila Crop"] {
            for folders in [&["Vela Mila Hair", "#hair"][..], &["Hair"]] {
                assert_eq!(
                    read(&data, &object(name, folders)),
                    (Place::Hair, "hair".into()),
                    "{name} {folders:?}"
                );
            }
        }
        // a word of its own counts before the folder, and so does the user
        assert_eq!(read(&data, &object("Vela Jeans", &["Vela Mila Hair"])).0, Place::Bottom);
        assert_eq!(read(&data, &object("Vela - Mila Short", &["Vela Mila"])).0, Place::Bottom);
        let short = object("Vela - Mila Short", &["Vela Mila Hair"]);
        data.set_category(short.id, "hair", false);
        assert_eq!(read(&data, &short).0, Place::Bottom);
    }

    #[test]
    fn a_hud_put_in_a_category_by_hand_stays_on_the_hud_place() {
        let mut data = Data::default();
        let own = data.add_category("Makeup", None).expect("a category");
        for (name, place) in [("Vela Lipstick HUD", Place::Hud), ("Vela Lashes", Place::Accessories)] {
            let it = object(name, &[]);
            data.set_category(it.id, &own, true);
            assert_eq!(place_of(&data, &it, None).0, place, "{name}");
        }
    }
}
