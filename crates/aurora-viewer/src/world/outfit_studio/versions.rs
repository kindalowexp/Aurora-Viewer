//! The words that only say which version of a thing a name means, for the
//! product cards of the Studio's wardrobe (`variants`; Aurora's own: none of
//! the reference viewers has it): a skin's tone, with or without brows, a
//! tattoo's strength, the number of a brow, a release, a date, a part that
//! several names have at their end ("Lips +").
//!
//! `variants::cluster` finds the pieces of a product from the words before
//! and behind the one that says what a thing is, and is careful: what it
//! does not know stays a card of its own. This module takes the version's
//! words out of a name (`read`), and `variants::rejoin` puts the cards on
//! one whose names are the same without them. It only knows words; an
//! unknown one always stays part of the name, and so do the colours of
//! clothes and tattoos.
//!
//! A PART of a name is what stands between two separators (`Term::hard`).

use super::pieces::{self, From, Term};
use super::product::{self, Form, Key, Value};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

/// What the words of a name are read as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// A tattoo or universal layer, a skin.
    Paint,
    /// Another layer: an alpha, a brow shape.
    Layer,
    Object,
}

/// The row a version's word goes in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// One the values of a name have too (`product::Key`).
    Value(Key),
    Style,
    /// A row of its own without a name, by the family of its words.
    Word(&'static str),
}

/// One version's word, or several that say one thing.
#[derive(Clone, Debug)]
pub struct Found {
    pub row: Row,
    /// The row's name, empty for one that has none.
    pub label: String,
    /// As the button shows it.
    pub text: String,
    /// The places of the words (`Said::terms`).
    pub words: Vec<usize>,
}

/// A name without the words that only say which version it is.
#[derive(Clone, Debug, Default)]
pub struct Cut {
    /// The places of the words that are left: the thing's name.
    pub rest: Vec<usize>,
    pub found: Vec<Found>,
    /// The words that say nothing ("test").
    pub gone: Vec<usize>,
    /// The values of the reading that `found` shows in their place.
    pub over: Vec<usize>,
    /// The release the name gives ("v1.2").
    pub release: Option<String>,
}

/// The tones of a skin. Many are colours of clothes too, or no colour at
/// all, so they count only among each other and only on a layer; that is why
/// they are no words of `pieces`.
static TONES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| TONE_WORDS.split_whitespace().map(pieces::key).collect());
const TONE_WORDS: &str = "\
    snow snowy frost frosted ice icy ghost pale porcelain alabaster ivory milk milky fair vanilla chantilly blush rose peach nude sand honey \
    golden olive tan tanned bronze bronzed sunkiss sunkissed amber almond hazelnut caramel toffee praline cinnamon sienna mocha cocoa coffee \
    latte brownie chocolate cacao espresso ebony umber chestnut walnut medium cream butterscotch";
/// "Skin Tone" and "Two Tone" name no tone.
const NO_TONES: &[&str] = &[
    "skin", "two", "all", "2", "duo", "mono", "multi", "half", "one", "any", "color", "colour",
];
/// How strong a tattoo is drawn, and the words that raise it.
const STRENGTHS: &[&str] = &["faded", "fresh", "worn", "strong", "subtle", "healed", "aged"];
const MORE: &[&str] = &["ultra", "very", "extra", "super"];
/// What a shop puts on every name: "(add me)".
const PACKAGING: &[&str] = &["add", "me", "wear"];
/// Clothes and what goes with them that `pieces::clothes` does not list,
/// because they cover neither the body nor the legs.
const CLOTHES: &[&str] = &["glove", "mitten", "sleeve", "waistband", "garter", "pastie", "ph"];
/// Makeup sold in numbered shades, and what is sold in colours only.
const SHADED: &[&str] = &[
    "nail",
    "eyeshadow",
    "eyeliner",
    "liner",
    "lipstick",
    "lip",
    "lipgloss",
    "gloss",
    "blush",
    "makeup",
    "concealer",
    "contour",
    "freckle",
];
const COLOURED: &[&str] = &["brow", "eyebrow", "lash", "eyelash"];
/// Shapes that are a thing of their own ("Eye Shape"), no version of one.
const NO_SHAPES: &[&str] = &[
    "eye", "brow", "ear", "face", "body", "nose", "lip", "my", "new", "default", "female", "male",
];
/// What stands at the end of many names and is no version of the thing.
const NO_OPTIONS: &[&str] = &["demo", "hud", "alpha", "box", "applier", "gift", "moving"];
/// In how many names a last part stands that is an option: two are chance.
const OPTION_NAMES: usize = 3;

/// Whether a word is a skin's tone.
pub fn tone(word: &str) -> bool {
    TONES.contains(pieces::key(word))
}

/// Whether a word is the number of a release: "v1.2", "1.7.1", "v3.12b",
/// "v7b". "1.5" alone may be a length.
pub fn release(lower: &str) -> bool {
    let bare = lower.strip_prefix('v');
    let digits = bare.unwrap_or(lower);
    let number = digits.strip_suffix(|c: char| c.is_ascii_lowercase()).unwrap_or(digits);
    let dots = number.bytes().filter(|b| *b == b'.').count();
    let plain = !number.is_empty()
        && number.starts_with(|c: char| c.is_ascii_digit())
        && number.ends_with(|c: char| c.is_ascii_digit())
        && number.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let small = number.len() < 3 && number.len() < digits.len();
    plain && if bare.is_some() { dots > 0 || small } else { dots > 1 }
}

/// Whether a word is the day a thing was made: "20260131".
fn date(word: &str) -> bool {
    let part = |range: Range<usize>| word.get(range).and_then(|n| n.parse::<u8>().ok()).unwrap_or(0);
    word.len() == 8
        && word.starts_with("20")
        && word.bytes().all(|b| b.is_ascii_digit())
        && (1..=12).contains(&part(4..6))
        && (1..=31).contains(&part(6..8))
}

/// A number of one or two digits.
fn small(word: &str) -> bool {
    matches!(word.len(), 1 | 2) && word.bytes().all(|b| b.is_ascii_digit())
}

/// The digits glued behind one of `words`: "3" of "priority3".
fn glued<'a>(word: &'a str, words: &[&str]) -> Option<&'a str> {
    let at = word.find(|c: char| c.is_ascii_digit())?;
    let (front, digits) = word.split_at(at);
    (words.contains(&front) && small(digits)).then_some(digits)
}

/// A name's words for telling at little cost whether two loose items may be
/// versions of one thing: none with a digit, none that `read` may take out.
pub fn rough(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let lower = name.to_lowercase();
    for word in lower.split(|c: char| !c.is_alphanumeric()) {
        let word = pieces::key(word);
        let skip = word.is_empty()
            || word.bytes().any(|b| b.is_ascii_digit())
            || STRENGTHS.contains(&word)
            || MORE.contains(&word)
            || matches!(word, "test" | "complete" | "tone" | "brow" | "browless" | "nobrow" | "v")
            || matches!(word, "w" | "o" | "wo" | "with" | "without" | "no" | "chat" | "on" | "off")
            || matches!(word, "sheer" | "flat" | "fit" | "flex" | "clear" | "make" | "makeup")
            || tone(word);
        if !skip {
            out.push_str(word);
            out.push(' ');
        }
    }
    out
}

/// The parts of a name, as ranges of its words.
fn parts(terms: &[Term]) -> Vec<Range<usize>> {
    let mut starts: Vec<usize> = (0..terms.len())
        .filter(|i| *i == 0 || terms.get(*i).is_some_and(|t| t.hard))
        .collect();
    starts.push(terms.len());
    starts.windows(2).filter_map(|w| Some(*w.first()?..*w.last()?)).collect()
}

/// A name's last part as `Said::name` writes it, with its signs, and the
/// name before it.
fn last_part<'a>(name: &'a str, terms: &[Term]) -> Option<(&'a str, &'a str)> {
    let first = terms.iter().rposition(|t| t.hard).filter(|at| *at > 0)?;
    let word = terms.get(first)?.text.to_lowercase();
    let at = name.rfind(&format!(" {word}"))?;
    let (front, last) = (name.get(..at)?, name.get(at + 1..)?);
    // the whole word
    let ends = last.get(word.len()..).is_some_and(|more| more.is_empty() || more.starts_with(' '));
    ends.then_some((front, last))
}

/// Whether the words of a last part may name an option of a thing: a colour
/// is a card of its own, another piece another thing.
fn optional(terms: &[Term], last: &str) -> bool {
    let from = terms.iter().rposition(|t| t.hard).unwrap_or(0);
    let own = terms.get(from..).unwrap_or_default();
    let fits = |t: &Term| {
        let w = &t.word;
        !w.hue() && (w.piece.is_none() || w.makeup()) && !w.hair() && !NO_OPTIONS.contains(&t.key())
    };
    let version = |w: &str| {
        w.strip_prefix('v')
            .unwrap_or(w)
            .trim_end_matches('%')
            .bytes()
            .all(|b| b.is_ascii_digit())
    };
    own.iter().any(Term::own) && own.iter().all(fits) && !last.split(' ').all(version)
}

/// What the names of one maker's things of one kind in a folder say
/// together: some words mean a version only beside others.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// The last parts that are options (`last_part`).
    options: HashSet<String>,
    /// "Oval Shape", "Moon Shape", "Star Shape".
    shapes: bool,
    /// What things come with and without ("shirt").
    with: HashSet<String>,
    /// One says that it has no brows, so "Brows" says that another has.
    browless: bool,
}

impl Known {
    /// `names`: each name as copies share it (`Said::name`) and its words.
    pub fn of(names: &[(&str, &[Term])]) -> Self {
        let mut out = Self::default();
        let all: HashSet<&str> = names.iter().map(|(name, _)| *name).collect();
        let mut ends: HashMap<&str, HashSet<&str>> = HashMap::new();
        let mut shapes: HashSet<&str> = HashSet::new();
        let (mut with, mut without): (HashSet<&str>, HashSet<&str>) = (HashSet::new(), HashSet::new());
        for (name, terms) in names.iter().copied() {
            if let Some((front, last)) = last_part(name, terms).filter(|(front, last)| all.contains(front) && optional(terms, last)) {
                ends.entry(last).or_default().insert(front);
            }
            for part in parts(terms) {
                if let Some([one, shape]) = terms.get(part)
                    && shape.key() == "shape"
                    && !NO_SHAPES.contains(&one.key())
                {
                    shapes.insert(one.key());
                }
            }
            for at in 0..terms.len() {
                match beside(terms, at) {
                    Some((true, what)) => with.insert(what),
                    Some((false, what)) => without.insert(what),
                    None => false,
                };
            }
            out.browless |= terms
                .windows(2)
                .any(|w| matches!(w, [no, brow] if brow.key() == "brow" && bare(no.key())))
                || terms.iter().any(|t| matches!(t.key(), "browless" | "nobrow"));
        }
        out.options = ends
            .into_iter()
            .filter(|(_, fronts)| fronts.len() >= OPTION_NAMES)
            .map(|(last, _)| last.to_string())
            .collect();
        out.shapes = shapes.len() > 2;
        out.with = with.intersection(&without).map(|w| (*w).to_string()).collect();
        out
    }
}

/// "no", "without".
fn bare(key: &str) -> bool {
    matches!(key, "no" | "without" | "wo")
}

/// What a "with" (`true`) or "without" at `at` stands before: "Shirt" of
/// "w/ Shirt" and of "W.O Shirt".
fn beside(terms: &[Term], at: usize) -> Option<(bool, &str)> {
    let key = |i: usize| terms.get(i).filter(|t| t.own()).map(Term::key);
    let (with, next) = match (key(at)?, key(at + 1)) {
        ("w", Some("o")) => (false, at + 2),
        ("w" | "with", _) => (true, at + 1),
        ("wo" | "without" | "w.o", _) => (false, at + 1),
        _ => return None,
    };
    key(next).filter(|w| *w != "hud").map(|what| (with, what))
}

/// Whether a name is that of clothing, whose tones, numbers and shades are
/// other things.
pub fn clothing(terms: &[Term]) -> bool {
    terms
        .iter()
        .any(|t| t.word.footwear() || pieces::clothes(t.key()) || CLOTHES.contains(&t.key()))
}

/// One name while its words are taken out.
struct Reader<'a> {
    terms: &'a [Term],
    values: &'a [Value],
    /// The words of the thing's name still there.
    free: Vec<bool>,
    cut: Cut,
}

/// Takes the words that say the version out of a name: `terms` its words
/// (`Said::terms`), `values` those of its reading, `skip` the words a row
/// of its card shows already, `name` as in `Known::of`.
pub fn read(name: &str, terms: &[Term], values: &[Value], skip: &[usize], sort: Sort, known: &Known) -> Cut {
    let mut r = Reader {
        terms,
        values,
        free: terms.iter().enumerate().map(|(at, t)| t.own() && !skip.contains(&at)).collect(),
        cut: Cut::default(),
    };
    r.cut.release = name.split(' ').find(|w| release(w)).map(str::to_string);
    let says = |word: &str| terms.iter().any(|t| t.key() == word);
    let (paint, layer, skin) = (sort == Sort::Paint, sort != Sort::Object, says("skin"));
    let clothing = clothing(terms);
    let parts = parts(terms);
    for part in &parts {
        if part.clone().all(|at| r.is(at, |w| PACKAGING.contains(&w))) {
            part.clone().for_each(|at| r.drop(at));
        }
    }
    let mut left = parts.len();
    if paint || skin {
        r.brows(&parts, skin, known);
    }
    if let (Some(last), Some((_, text))) = (parts.last(), last_part(name, terms))
        && known.options.contains(text)
        && r.option(last.clone(), text)
    {
        left -= 1;
    }
    let parts = parts.get(..left).unwrap_or_default();
    if paint && !clothing {
        r.tones(parts);
    }
    let dressed = r.cut.found.iter().any(|f| !matches!(f.row, Row::Word("option")));
    if let (true, Some(first)) = (skin && dressed, parts.first())
        && r.counts(first, 0, small)
    {
        // the maker's own numbers: "09 Mira - Skin - Snow"
        r.cut.over.extend(r.number_at(0));
        r.drop(0);
    }
    if layer {
        r.tests(parts);
        if !clothing {
            r.shade(parts);
            r.number(name);
            r.colour(parts);
        }
    } else {
        r.objects(parts, known);
    }
    r.cut.rest = (0..terms.len())
        .filter(|i| r.free.get(*i) == Some(&true) && !terms.get(*i).is_some_and(Term::joins))
        .collect();
    r.cut
}

impl Reader<'_> {
    fn key(&self, at: usize) -> &str {
        self.terms.get(at).map_or("", Term::key)
    }

    fn free(&self, at: usize) -> bool {
        self.free.get(at) == Some(&true)
    }

    /// Whether the word at `at` is one of the name's own and `fits`.
    fn is(&self, at: usize, fits: impl Fn(&str) -> bool) -> bool {
        self.free(at) && fits(self.key(at))
    }

    fn drop(&mut self, at: usize) {
        if let Some(free) = self.free.get_mut(at) {
            *free = false;
        }
        self.cut.gone.push(at);
    }

    /// The words of a part still there.
    fn own(&self, part: &Range<usize>) -> Vec<usize> {
        part.clone().filter(|i| self.free(*i)).collect()
    }

    /// The value of the reading behind a word nothing else of the name makes
    /// (`Key::Named(NUMBER)`): the "3" of "Tone 3".
    fn number_at(&self, at: usize) -> Option<usize> {
        match self.terms.get(at)?.from {
            From::Value(v) => self
                .values
                .get(v)
                .filter(|value| value.key == Key::Named(product::NUMBER))
                .map(|_| v),
            _ => None,
        }
    }

    /// Whether `at` is a word of the part that is the name's own or its
    /// number, and `fits`.
    fn counts(&self, part: &Range<usize>, at: usize, fits: impl Fn(&str) -> bool) -> bool {
        part.contains(&at) && (self.free(at) || self.number_at(at).is_some()) && fits(self.key(at))
    }

    /// Words as the maker wrote them: "Tall Stand", "w/make".
    fn written(&self, words: &[usize]) -> String {
        let mut out = String::new();
        for t in words.iter().filter_map(|i| self.terms.get(*i)) {
            if !out.is_empty() {
                out.push(t.gap);
            }
            out.push_str(&t.text);
        }
        out
    }

    /// Takes `words` out as the value `text` of a row, one per name.
    fn take(&mut self, row: Row, label: &str, text: String, words: Vec<usize>) -> bool {
        if self.cut.found.iter().any(|f| f.row == row) {
            return false;
        }
        for at in &words {
            if let Some(v) = self.number_at(*at) {
                self.cut.over.push(v);
            }
            if let Some(free) = self.free.get_mut(*at) {
                *free = false;
            }
        }
        self.cut.found.push(Found {
            row,
            label: label.to_string(),
            text,
            words,
        });
        true
    }

    /// The last part several names have: "Lips +", "Tall Stand".
    fn option(&mut self, part: Range<usize>, last: &str) -> bool {
        let own = self.own(&part);
        if own.is_empty() {
            return false;
        }
        // the "+" of "Lips +" is no word
        let sign = last.rsplit(' ').next().filter(|w| w.chars().all(|c| matches!(c, '+' | '-')));
        let text = format!("{} {}", self.written(&own), sign.unwrap_or_default());
        for at in &own {
            let sign = self
                .values
                .iter()
                .position(|v| v.form == Form::LabelFirst && v.words.first().is_some_and(|w| pieces::key(w) == self.key(*at)));
            self.cut.over.extend(sign);
        }
        self.take(Row::Word("option"), "", text.trim().to_string(), own)
    }

    fn tone(&mut self, text: String, words: Vec<usize>) -> bool {
        self.take(Row::Value(Key::Named(product::TONE)), product::TONE, text, words)
    }

    /// A tone that says so ("Tone 3", "Misty Tone") or has a code ("K004").
    fn tones(&mut self, parts: &[Range<usize>]) {
        for (n, part) in parts.iter().enumerate() {
            for at in part.clone().filter(|at| self.free(*at)).collect::<Vec<_>>() {
                let key = self.key(at);
                if key == "tone" {
                    if self.counts(part, at + 1, small) {
                        self.tone(self.written(&[at + 1]), vec![at, at + 1]);
                        return;
                    }
                    let own: Vec<usize> = (part.start..at).collect();
                    let named = |i: &usize| self.is(*i, |w| !NO_TONES.contains(&w));
                    if n > 0 && matches!(own.len(), 1 | 2) && own.iter().all(named) {
                        self.tone(self.written(&own), own.into_iter().chain([at]).collect());
                        return;
                    }
                }
                let mut letters = key.chars();
                let code = letters.next().is_some_and(|c| c.is_ascii_lowercase() && c != 'v')
                    && key.len() == 4
                    && letters.all(|c| c.is_ascii_digit());
                if code {
                    self.tone(self.written(&[at]), vec![at]);
                    if self.counts(part, at + 1, |w| matches!(w, "a" | "b" | "c" | "d")) {
                        self.take(Row::Word("letter"), "", self.written(&[at + 1]), vec![at + 1]);
                    }
                    return;
                }
            }
        }
    }

    /// With or without brows, with or without makeup, in a part of its own.
    fn brows(&mut self, parts: &[Range<usize>], skin: bool, known: &Known) {
        if parts.len() < 2 {
            return;
        }
        for part in parts {
            let own = self.own(part);
            // a value beside them says something else
            if own.is_empty() || own.len() != part.len() {
                continue;
            }
            let keys: Vec<&str> = own.iter().map(|i| self.key(*i)).collect();
            let brows = match keys[..] {
                ["browless" | "nobrow"] => true,
                [no, "brow"] if bare(no) => true,
                // alone it may be the brows themselves
                ["brow"] | ["with" | "w", "brow"] => skin || known.browless,
                _ => false,
            };
            let make = match keys[..] {
                ["clear"] => true,
                [with, "make" | "makeup"] => matches!(with, "w" | "with") || bare(with),
                _ => false,
            };
            if brows || (skin && make) {
                self.take(Row::Value(Key::Pair("with")), "", self.written(&own), own);
            }
        }
    }

    /// "(test)" says nothing, "(test 2)" is a version, and so are the
    /// strengths of a tattoo ("(ultra faded)").
    fn tests(&mut self, parts: &[Range<usize>]) {
        for part in parts {
            let own = self.own(part);
            if self.is(part.start, |w| w == "test") {
                let next = part.start + 1;
                if self.counts(part, next, small) {
                    let words = vec![part.start, next];
                    self.take(
                        Row::Value(Key::Named(product::VERSION)),
                        product::VERSION,
                        self.written(&words),
                        words,
                    );
                } else if own.len() == 1 || self.is(next, |w| w == "complete") {
                    self.drop(part.start);
                }
                continue;
            }
            let strong = match own[..] {
                [one] => self.is(one, |w| STRENGTHS.contains(&w)),
                [more, one] => self.is(more, |w| MORE.contains(&w)) && self.is(one, |w| STRENGTHS.contains(&w)),
                _ => false,
            };
            if strong {
                // beside a percentage it is something else
                let percent = self.values.iter().any(|v| v.key == Key::Named(product::STRENGTH));
                let (row, label) = if percent {
                    (Row::Style, "")
                } else {
                    (Row::Value(Key::Named(product::STRENGTH)), product::STRENGTH)
                };
                self.take(row, label, self.written(&own), own);
            }
        }
    }

    /// The shade of a makeup by its number and its name: "7 Moss Extra".
    fn shade(&mut self, parts: &[Range<usize>]) {
        let made = |t: &Term| SHADED.contains(&t.key());
        let Some(makeup) = parts
            .iter()
            .position(|p| self.terms.get(p.clone()).is_some_and(|t| t.iter().any(made)))
        else {
            return;
        };
        for part in parts.iter().skip(makeup + 1) {
            let own = self.own(part);
            if (2..=5).contains(&own.len()) && own.len() == part.len() && self.is(part.start, small) {
                self.take(Row::Value(Key::Colour), "", self.written(&own), own);
                return;
            }
        }
    }

    /// The number that counts a layer among others where it does not stand
    /// at the end of its part ("Brows 01 White"); `product` reads those that
    /// do.
    fn number(&mut self, name: &str) {
        if self.values.iter().any(|v| v.key == Key::Named(product::NUMBER)) {
            return;
        }
        let counted = |w: &str| small(w) || (w.len() > 1 && w.strip_suffix(['a', 'b', 'c']).is_some_and(small));
        // "Set 3" is a set of its own; the word is none of the terms
        let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let packed = |word: &str| {
            words
                .windows(2)
                .any(|w| matches!(w, [pack, n] if *n == word && product::NUMBERED.contains(pack)))
        };
        let own = |at: &usize| self.is(*at, |w| counted(w) && !packed(w));
        if let Some(at) = (0..self.terms.len()).find(own) {
            self.take(
                Row::Value(Key::Named(product::NUMBER)),
                product::NUMBER,
                self.written(&[at]),
                vec![at],
            );
        }
    }

    /// The colour of a makeup at the end of a part: "Brows 01 White".
    fn colour(&mut self, parts: &[Range<usize>]) {
        let made = |t: &Term| SHADED.contains(&t.key()) || COLOURED.contains(&t.key());
        if !self.terms.iter().any(made) {
            return;
        }
        for part in parts {
            let coloured = |at: &usize| self.free(*at) && self.terms.get(*at).is_some_and(|t| t.word.colour() && !made(t));
            if let Some(at) = part.end.checked_sub(1).filter(coloured) {
                self.take(Row::Value(Key::Colour), "", self.written(&[at]), vec![at]);
            }
        }
    }

    /// What tells the versions of an object apart.
    fn objects(&mut self, parts: &[Range<usize>], known: &Known) {
        for part in parts {
            let own = self.own(part);
            let whole = own.len() == part.len();
            match own.iter().map(|i| self.key(*i)).collect::<Vec<_>>()[..] {
                ["chat", "on" | "off"] if whole => {
                    self.take(Row::Word("chat"), "", self.written(&own), own);
                    continue;
                }
                [one, "shape"] if whole && known.shapes && !NO_SHAPES.contains(&one) => {
                    let label = own.last().map(|i| self.written(&[*i])).unwrap_or_default();
                    self.take(Row::Word("shape"), &label, self.written(&own[..1]), own);
                    continue;
                }
                _ => {}
            }
            for (n, at) in own.iter().copied().enumerate() {
                let key = self.key(at);
                let last = at + 1 == part.end;
                if date(key) {
                    let mut words = vec![at];
                    words.extend(Some(at + 1).filter(|next| self.counts(part, *next, |w| w.len() == 2 && small(w))));
                    let text = self.written(&words);
                    self.take(Row::Value(Key::Named(product::VERSION)), product::VERSION, text, words);
                } else if release(key) {
                    self.drop(at);
                } else if glued(key, &["pr", "prio", "priority"]).is_some_and(|digits| digits.len() == 1) {
                    self.take(Row::Word("priority"), "", self.written(&[at]), vec![at]);
                } else if glued(key, &["style", "type", "option", "version"]).is_some() {
                    self.take(Row::Style, "", self.written(&[at]), vec![at]);
                } else if last && key == "sheer" {
                    let more = at.checked_sub(1).filter(|m| part.contains(m) && self.is(*m, |w| MORE.contains(&w)));
                    let words: Vec<usize> = more.into_iter().chain([at]).collect();
                    self.take(Row::Word("finish"), "", self.written(&words), words);
                } else if last && n > 0 && matches!(key, "flat" | "fit" | "flex") {
                    self.take(Row::Word("fit"), "", self.written(&[at]), vec![at]);
                }
            }
        }
        for at in 0..self.terms.len() {
            let Some((with, what)) = beside(self.terms, at).filter(|(_, what)| known.with.contains(*what)) else {
                continue;
            };
            let words: Vec<usize> = (at..self.terms.len()).take_while(|i| self.key(*i) != what).collect();
            let named = words.last().map_or(at, |i| i + 1);
            if self.free(at) {
                let text = format!("{} {}", if with { "with" } else { "without" }, self.written(&[named]));
                self.take(Row::Word("with"), "", text, words);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::outfit_studio::pieces::Said;

    fn said(name: &str) -> (Said, Vec<Value>) {
        let reading = product::read(name);
        (Said::of(name, &reading), reading.values)
    }

    /// The rest of the first name and what is taken out of it, beside the
    /// others.
    fn cut(names: &[&str], sort: Sort) -> (String, Vec<String>) {
        let all: Vec<(Said, Vec<Value>)> = names.iter().map(|name| said(name)).collect();
        let known: Vec<(&str, &[Term])> = all.iter().map(|(s, _)| (s.name.as_str(), s.terms.as_slice())).collect();
        let (one, values) = all.first().expect("a name");
        let cut = read(&one.name, &one.terms, values, &[], sort, &Known::of(&known));
        let rest: Vec<&str> = cut.rest.iter().filter_map(|i| one.terms.get(*i)).map(Term::key).collect();
        (rest.join(" "), cut.found.into_iter().map(|f| f.text).collect())
    }

    #[test]
    fn a_word_says_a_version_only_where_it_can() {
        for (name, sort, rest, found) in [
            ("Kira Lid - Rosy Glow Tone", Sort::Paint, "kira lid", vec!["Rosy Glow"]),
            ("Kira Lid - Tone 3", Sort::Paint, "kira lid", vec!["3"]),
            ("Kira Skin Tone - Lid", Sort::Paint, "kira skin tone lid", vec![]),
            ("Kira Lid - Rosy Tone", Sort::Object, "kira lid rosy tone", vec![]),
            ("Kira Ink (very faded)", Sort::Paint, "kira ink", vec!["very faded"]),
            ("Kira Faded Ink", Sort::Paint, "kira faded ink", vec![]),
            ("Kira Ink (test, complete)", Sort::Paint, "kira ink complete", vec![]),
            ("Kira Test Ink", Sort::Paint, "kira test ink", vec![]),
            ("Kira Patch 01a Moss", Sort::Paint, "kira patch moss", vec!["01a"]),
            ("Kira Patch Set 3 Moss", Sort::Paint, "kira patch 3 moss", vec![]),
            ("Kira Socks 01 Moss", Sort::Paint, "kira sock 01 moss", vec![]),
            ("Kira Dance - pr4 (chat off)", Sort::Object, "kira dance", vec!["pr4", "chat off"]),
            ("Kira Dance - Style2", Sort::Object, "kira dance", vec!["Style2"]),
            ("Kira Oval Shape", Sort::Object, "kira oval shape", vec![]),
            ("20260131-02 Kira Dance", Sort::Object, "kira dance", vec!["20260131-02"]),
            ("20261331 Kira Dance", Sort::Object, "20261331 kira dance", vec![]),
        ] {
            assert_eq!(
                cut(&[name], sort),
                (rest.to_string(), found.iter().map(|f| (*f).to_string()).collect()),
                "{name}"
            );
        }
    }

    #[test]
    fn some_words_need_the_other_names() {
        // "Brows" alone may be the brows
        assert_eq!(cut(&["Kira Kit - Brows", "Kira Kit"], Sort::Paint).0, "kira kit brow");
        assert_eq!(cut(&["Kira Kit - Brows", "Kira Kit - Browless"], Sort::Paint).0, "kira kit");
        let with = ["Kira Overall W. Vest", "Kira Overall W.O Vest"];
        assert_eq!(cut(&with, Sort::Object), ("kira overall vest".into(), vec!["with Vest".into()]));
        assert_eq!(cut(&with[..1], Sort::Object).0, "kira overall w vest");
    }

    #[test]
    fn a_last_part_of_three_names_is_an_option() {
        let names = |end: &str| -> Vec<String> {
            let own = ["Oak", "Elm", "Ash"].iter();
            own.flat_map(|name| [format!("Kira {name} - {end}"), format!("Kira {name}")])
                .collect()
        };
        let read = |end: &str, count: usize| {
            let names = names(end);
            cut(&names.iter().take(count).map(String::as_str).collect::<Vec<_>>(), Sort::Object)
        };
        assert_eq!(read("Big Knots", 6), ("kira oak".into(), vec!["Big Knots".into()]));
        assert_eq!(read("Big Knots", 4).0, "kira oak big knot", "two are chance");
        // a colour, another piece, a demo
        for end in ["Red", "Gloves", "Demo"] {
            assert_eq!(read(end, 6).1, Vec::<String>::new(), "{end}");
        }
    }

    #[test]
    fn releases_and_rough_names() {
        for word in ["v1.2", "1.7.1", "v3.12b", "v7b"] {
            assert!(release(word), "{word}");
        }
        for word in ["1.5", "v2", "12", "vol", "v", "2026", "b"] {
            assert!(!release(word), "{word}");
        }
        assert_eq!(rough("Kira Brows 01 (test)"), rough("Kira Brows - 02b"));
        assert_ne!(rough("Kira Brows 01"), rough("Kira Lashes 01"));
        assert!(tone("Snow".to_lowercase().as_str()) && !tone("lace"));
    }
}
