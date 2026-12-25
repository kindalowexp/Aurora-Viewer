//! "Fits my body": the mesh body the avatar wears, read from the words of
//! the worn items' names and folders, and whether a wardrobe item is made
//! for it. Aurora's own: the reference viewers have no such filter.
//!
//! Clothing for mesh bodies names the body it is cut for ("Top - Maitreya",
//! "Dress [LEG]", a store folder "Jeans (Legacy Perky)"). An item fits when
//! it names the worn body, or names no body at all (hair, jewellery, a
//! system layer); it does not fit when it names only other bodies. When in
//! doubt the item is shown: a word that is also plain English ("leg",
//! "flat", "signature") counts only when it is written in capitals in a
//! name that is not all capitals ("Leggings LEG", not "LEG WARMERS"), and
//! an unknown word never hides anything. Makers also join or shorten the
//! names ("LegacyPerky", "LPerky", "L. PERKY", "MaitreyaPetite", "Lara X",
//! "LG", "EB"), and a body's shape alone names its body ("Perky" is Legacy,
//! "Waifu" is Reborn). A body named like a woman or a plain word ("Freya",
//! "Hourglass", "Prima") counts only where nothing else can be meant: in a
//! part of body words only. So do the makers' codes of two or three letters
//! ("MT", "RB", "KP"), which mean other things too: in capitals, among body
//! words. Only names are read: nothing is written anywhere.
//!
//! The product cards read a name's bodies word by word with the same tables
//! (`product`). They also read the worn body's shape: the shape words of the
//! body and its add-ons ("[+] Perky Petite (Add-On)"), the LaraX and a man's
//! body, so that a card wears the version cut for that shape
//! (`worn_shape`).

use super::ItemInfo;
use super::pieces::Word as Piece;
use super::variants::Body;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// A maker of mesh bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Brand {
    Maitreya,
    Legacy,
    Reborn,
    Kupra,
    Belleza,
    GenX,
    Signature,
    Slink,
    Inithium,
    Kemono,
    Altamura,
    Ocacin,
    Nhuma,
    Prima,
    Selina,
    Anatomy,
    /// A man's body by the maker of the Kupra.
    Kario,
    /// The Mesh Project, an old body.
    Tmp,
}

impl Brand {
    /// The brand as its maker writes it: a name, never translated.
    pub fn name(self) -> &'static str {
        match self {
            Brand::Maitreya => "Maitreya",
            Brand::Legacy => "Legacy",
            Brand::Reborn => "Reborn",
            Brand::Kupra => "Kupra",
            Brand::Belleza => "Belleza",
            Brand::GenX => "Gen.X",
            Brand::Signature => "Signature",
            Brand::Slink => "Slink",
            Brand::Inithium => "Inithium",
            Brand::Kemono => "Kemono",
            Brand::Altamura => "Altamura",
            Brand::Ocacin => "Ocacin",
            Brand::Nhuma => "Nhuma",
            Brand::Prima => "Prima",
            Brand::Selina => "Selina",
            Brand::Anatomy => "Anatomy",
            Brand::Kario => "Kario",
            Brand::Tmp => "TMP",
        }
    }

    /// Whether the maker also has a body for men: an "M" behind its name is
    /// that body. Behind the others it is a size.
    pub fn for_men(self) -> bool {
        !matches!(
            self,
            Brand::Maitreya | Brand::Reborn | Brand::Kupra | Brand::GenX | Brand::Prima | Brand::Selina
        )
    }
}

/// How a word must be written to name a body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    /// In any case: a word nobody uses for anything else.
    AnyCase,
    /// In capitals, in a name that has small letters too: a short code or a
    /// plain English word ("LEG" for Legacy, never "leg" or "Leg Warmers").
    Capitals,
    /// Like `Capitals`, or in any case behind the product's name in a part
    /// of body words only ("Vela Dress [Hourglass]", "[Freya Left]"): a
    /// woman's name or a plain word that is also a body.
    Apart,
    /// A code of two or three letters that also means other things ("MT",
    /// "RB"): in capitals, and only where the words around it are body words
    /// too (`brands_of`). One word alone never says it is one (`code_word`).
    Code,
}

/// The words that name each body: the brand, its bodies and the codes
/// clothing makers use, lower case. A word that is a body's variant and
/// plain English ("petite") needs capitals or a part of its own; it adds
/// nothing beside the brand's own word anyway ("Lara Petite"). "Flat" is not
/// here: it is the height of a foot as often. "Perky", "Waifu", "Bombshell",
/// "Juicy Boobs" and the V-Tech add-on name only their body, in any case.
const WORDS: &[(&str, Brand, Written)] = &[
    ("maitreya", Brand::Maitreya, Written::AnyCase),
    ("lara", Brand::Maitreya, Written::AnyCase),
    ("larax", Brand::Maitreya, Written::AnyCase),
    ("mait", Brand::Maitreya, Written::Capitals),
    ("petite", Brand::Maitreya, Written::Apart),
    ("petitex", Brand::Maitreya, Written::AnyCase),
    ("petitx", Brand::Maitreya, Written::AnyCase),
    ("mpetite", Brand::Maitreya, Written::AnyCase),
    ("lxpetite", Brand::Maitreya, Written::AnyCase),
    ("mt", Brand::Maitreya, Written::Code),
    ("lx", Brand::Maitreya, Written::Code),
    ("mlx", Brand::Maitreya, Written::Code),
    ("vtech", Brand::Maitreya, Written::AnyCase),
    ("legacy", Brand::Legacy, Written::AnyCase),
    ("meshbody", Brand::Legacy, Written::AnyCase),
    ("leg", Brand::Legacy, Written::Capitals),
    ("lg", Brand::Legacy, Written::Capitals),
    ("perky", Brand::Legacy, Written::AnyCase),
    ("bombshell", Brand::Legacy, Written::AnyCase),
    ("perkypetite", Brand::Legacy, Written::AnyCase),
    // a store is called so too
    ("nerido", Brand::Legacy, Written::Apart),
    ("reborn", Brand::Reborn, Written::AnyCase),
    ("ebody", Brand::Reborn, Written::AnyCase),
    ("reb", Brand::Reborn, Written::Capitals),
    ("eb", Brand::Reborn, Written::Capitals),
    ("rb", Brand::Reborn, Written::Code),
    ("waifu", Brand::Reborn, Written::AnyCase),
    ("waifus", Brand::Reborn, Written::AnyCase),
    ("juicyboobs", Brand::Reborn, Written::AnyCase),
    ("juicyrolls", Brand::Reborn, Written::AnyCase),
    ("juicy", Brand::Reborn, Written::Apart),
    ("mounds", Brand::Reborn, Written::Apart),
    ("teacups", Brand::Reborn, Written::Apart),
    ("kupra", Brand::Kupra, Written::AnyCase),
    ("kups", Brand::Kupra, Written::AnyCase),
    ("kup", Brand::Kupra, Written::Capitals),
    ("kp", Brand::Kupra, Written::Code),
    ("belleza", Brand::Belleza, Written::AnyCase),
    ("freya", Brand::Belleza, Written::Apart),
    ("isis", Brand::Belleza, Written::Apart),
    ("venus", Brand::Belleza, Written::Apart),
    ("jake", Brand::Belleza, Written::Apart),
    ("genx", Brand::GenX, Written::AnyCase),
    ("signature", Brand::Signature, Written::Apart),
    ("gianni", Brand::Signature, Written::Apart),
    ("geralt", Brand::Signature, Written::Apart),
    ("slink", Brand::Slink, Written::AnyCase),
    ("hourglass", Brand::Slink, Written::Apart),
    ("hg", Brand::Slink, Written::Capitals),
    ("physique", Brand::Slink, Written::Apart),
    ("inithium", Brand::Inithium, Written::AnyCase),
    ("kemono", Brand::Kemono, Written::AnyCase),
    ("altamura", Brand::Altamura, Written::AnyCase),
    ("ocacin", Brand::Ocacin, Written::AnyCase),
    ("nhuma", Brand::Nhuma, Written::AnyCase),
    ("prima", Brand::Prima, Written::Apart),
    ("selina", Brand::Selina, Written::Apart),
    ("anatomy", Brand::Anatomy, Written::Apart),
    ("kario", Brand::Kario, Written::AnyCase),
    ("meshproject", Brand::Tmp, Written::AnyCase),
    ("tmp", Brand::Tmp, Written::Code),
];

/// What makers write onto a body's name without a space besides its shapes
/// ("LegacyF", "MaitreyaOG").
const TAILS: &[&str] = &["f", "m", "og", "female", "male", "reborn"];

/// Words that say nothing against a body in the part they share with it: a
/// letter, a size, a side, whom it is cut for, how it is worn.
const BESIDE: &[&str] = &[
    "f",
    "m",
    "l",
    "r",
    "k",
    "p",
    "og",
    "female",
    "male",
    "women",
    "men",
    "only",
    "fit",
    "fits",
    "fitted",
    "for",
    "and",
    "or",
    "demo",
    "demos",
    "version",
    "ver",
    "left",
    "right",
    "rigged",
    "unrigged",
    "nonrigged",
    "bom",
    "mesh",
    "body",
    "xxs",
    "xs",
    "s",
    "xl",
    "xxl",
    "xsmall",
    "small",
    "medium",
    "large",
    "size",
    "classic",
    "curvy",
    "regular",
    "original",
    "no",
    "not",
];

/// Things sold small and large: beside one of them "LG" is large.
const SIZED: &[&str] = &[
    "eye",
    "eyes",
    "ear",
    "ears",
    "horn",
    "horns",
    "tail",
    "tails",
    "wing",
    "wings",
    "lash",
    "lashes",
    "eyelash",
    "eyelashes",
    "antler",
    "antlers",
];

/// Hair is sold for small and large heads and chests: "petite" in brackets
/// is a size of it.
const HAIR: &[&str] = &["hair", "hairstyle", "wig", "ponytail", "pigtail", "braid", "bun", "updo"];

/// Words behind "Legacy" that say it is the old kind of something, no body.
const OLD_KIND: &[&str] = &["material", "materials", "particle", "particles", "texture", "textures"];

/// The shapes of a body the makers cut versions for, by their key
/// (`shape_key`), with the body each names alone (`None`: only beside a
/// brand's name, "Legacy Push Up") and the name it is shown by. A version
/// in brackets beside a body's name ("(Reborn Sculpted)") needs no entry
/// here: these are the words read without brackets, joined to a brand
/// ("LegacyPerky") or on a worn body.
const SHAPES: &[(&str, Option<Brand>, &str)] = &[
    ("perky", Some(Brand::Legacy), "Perky"),
    ("bombshell", Some(Brand::Legacy), "Bombshell"),
    ("nerido", Some(Brand::Legacy), "Nerido"),
    ("pushup", None, "Push Up"),
    ("petite", Some(Brand::Maitreya), "Petite"),
    ("flat", Some(Brand::Maitreya), "Flat"),
    ("vtech", Some(Brand::Maitreya), "V-Tech"),
    ("waifu", Some(Brand::Reborn), "Waifu"),
    ("juicyboob", Some(Brand::Reborn), "Juicy"),
    ("juicyroll", Some(Brand::Reborn), "Juicy Rolls"),
    ("mound", Some(Brand::Reborn), "Mounds"),
    ("teacup", Some(Brand::Reborn), "Teacups"),
    ("kups", Some(Brand::Kupra), "Kups"),
    ("curvy", None, "Curvy"),
    ("busty", None, "Busty"),
    ("thicc", None, "Thicc"),
];

/// The bodies of a maker of several, by the word that names each alone;
/// the shape a version cut for one has (empty: the maker's only body).
const MODELS: &[(&str, Brand, &str)] = &[
    ("freya", Brand::Belleza, "freya"),
    ("isis", Brand::Belleza, "isis"),
    ("venus", Brand::Belleza, "venus"),
    ("jake", Brand::Belleza, "jake"),
    ("hourglass", Brand::Slink, "hourglass"),
    ("hg", Brand::Slink, "hourglass"),
    ("physique", Brand::Slink, "physique"),
    ("signature", Brand::Signature, ""),
    ("gianni", Brand::Signature, "gianni"),
    ("geralt", Brand::Signature, "geralt"),
    ("prima", Brand::Prima, ""),
    ("selina", Brand::Selina, ""),
    ("anatomy", Brand::Anatomy, ""),
];

/// The LaraX, Maitreya's newer body: a shape of its own here, since what is
/// cut for it does not fit the Lara. Its own shapes begin with it
/// ("laraxpetite").
pub const LARA_X: &str = "larax";

/// A body as the cards show it, however a maker writes it ("LegacyPerky",
/// "LG", "Maitreya Lara"): "Legacy", "Legacy Perky", "LaraX Petite", "Legacy
/// M", the bodies of a maker of several by their own name ("Freya", "Slink
/// Hourglass"). `None`: a shape not known here, shown as it is written.
pub fn shown(brand: Option<Brand>, shape: &str) -> Option<String> {
    let (body, rest) = match shape.strip_prefix(LARA_X) {
        Some(rest) => ("LaraX", rest),
        None => (brand.map(Brand::name).unwrap_or_default(), shape),
    };
    if rest.is_empty() {
        return (!body.is_empty()).then(|| body.to_string());
    }
    if rest == MALE {
        return Some(format!("{body} M"));
    }
    if rest == CLASSIC && brand == Some(Brand::GenX) {
        return Some(format!("{body} Classic"));
    }
    if MODELS.iter().any(|(_, maker, own)| Some(*maker) == brand && *own == rest) {
        let mut chars = rest.chars();
        let own: String = chars.next().map(|c| c.to_ascii_uppercase()).into_iter().chain(chars).collect();
        // Slink's bodies are plain words
        return Some(if brand == Some(Brand::Slink) {
            format!("{body} {own}")
        } else {
            own
        });
    }
    let (_, _, own) = SHAPES.iter().find(|(key, ..)| *key == rest)?;
    // the add-on that makes the Legacy's flat chest
    let own = if brand == Some(Brand::Legacy) && rest == "petite" {
        "Perky Petite"
    } else {
        own
    };
    Some(if body.is_empty() {
        own.to_string()
    } else {
        format!("{body} {own}")
    })
}

/// A body for men, written behind the maker's name ("Legacy M"): a shape a
/// woman's body never wears.
pub const MALE: &str = "male";

/// Whether a shape is a man's: `MALE` or a body made for men only.
pub fn mens(shape: &str) -> bool {
    matches!(shape, MALE | "jake" | "gianni" | "geralt")
}

/// The Gen.X that is not the Curvy. The word is a body only right behind the
/// maker's name.
pub const CLASSIC: &str = "classic";

/// Two words makers write apart for one name ("V-Tech", "Juicy Boobs",
/// "Lara X", "L. PERKY", "Push Up"), joined before they are read.
const SPLIT: &[(&str, &str, &str)] = &[
    ("v", "tech", "vtech"),
    ("juicy", "boobs", "juicyboobs"),
    ("juicy", "rolls", "juicyrolls"),
    ("lara", "x", "larax"),
    ("maitreya", "x", "larax"),
    ("l", "perky", "lperky"),
    ("push", "up", "pushup"),
    ("gen", "x", "genx"),
    ("e", "body", "ebody"),
    // the maker of the Kupra, not a body beside it
    ("inithium", "kupra", "kupra"),
    ("inithium", "kups", "kups"),
    ("inithium", "kario", "kario"),
    ("petite", "x", "petitex"),
    ("ml", "x", "mlx"),
];

/// Spelling mistakes the makers sell, put right as a name is read.
const MISSPELLED: &[(&str, &str)] = &[
    ("petitte", "petite"),
    ("pettite", "petite"),
    ("pettitte", "petite"),
    ("patite", "petite"),
    ("petitie", "petite"),
    ("pettitex", "petitex"),
    ("petittex", "petitex"),
    ("reboirn", "reborn"),
    ("legcy", "legacy"),
    ("matreya", "maitreya"),
    ("maitrea", "maitreya"),
    ("maitreyax", "larax"),
    ("waifuboobs", "waifu"),
];

/// A word of a body's name spelt as its maker does: "Pettite" is "petite",
/// "MaitreyaX" the "larax" (lower case).
pub fn spelt(lower: &str) -> &str {
    MISSPELLED
        .iter()
        .find(|(wrong, _)| *wrong == lower)
        .map_or(lower, |(_, right)| right)
}

/// One word of a name (`joined_words`).
struct Word {
    written: String,
    lower: String,
    /// A bracket, a dash or another separator stands before it.
    parted: bool,
    /// Where it stands in the name.
    start: usize,
    end: usize,
}

/// The words of a name, split on everything that is not a letter or a
/// digit like the rules' words (`tagging`), each with the version digits
/// after it dropped ("Lara5" is "Lara"), and the names makers write in two
/// words joined (`SPLIT`).
fn joined_words(text: &str) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut parted = false;
    let mut rest = text;
    while let Some(found) = rest.find(char::is_alphanumeric) {
        let (gap, from) = rest.split_at(found);
        let start = text.len() - from.len();
        let (whole, after) = from.split_at(from.find(|c: char| !c.is_alphanumeric()).unwrap_or(from.len()));
        rest = after;
        parted |= separates(gap);
        let word = whole.trim_end_matches(|c: char| c.is_ascii_digit());
        if word.is_empty() {
            continue;
        }
        let low = word.to_lowercase();
        let lower = spelt(&low);
        let end = start + whole.len();
        // "m.petite": only with the dot, "M/ petite" are two sizes
        if let Some(last) = out.last_mut()
            && lower == "petite"
            && matches!(last.lower.as_str(), "m" | "lx")
            && matches!(gap, "." | ". ")
        {
            last.written.push_str(word);
            last.lower.push_str(lower);
            last.end = end;
            continue;
        }
        if let Some(last) = out.last_mut()
            && let Some((_, _, both)) = SPLIT.iter().find(|(a, b, _)| last.lower == *a && lower == *b)
        {
            // the maker's name before its body goes ("Inithium Kupra")
            if *both == lower {
                last.written.clear();
            }
            last.written.push_str(word);
            last.lower = (*both).to_string();
            last.end = end;
            continue;
        }
        out.push(Word {
            written: word.to_string(),
            lower: lower.to_string(),
            parted,
            start,
            end,
        });
        parted = false;
    }
    out
}

/// Whether what stands between two words parts a name: a bracket, a bar, an
/// underscore, a dash or a colon beside a space.
fn separates(gap: &str) -> bool {
    gap.contains(['(', ')', '[', ']', '{', '}', '|', '~', ',', '/', '_']) || (gap.contains(['-', ':']) && gap.contains(' '))
}

/// The key a shape is compared by: lower case, letters and digits only, a
/// plural "s" dropped ("Push Up" is "pushup", "Waifus" is "waifu").
pub fn shape_key(text: &str) -> String {
    let mut key: String = text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if key.chars().count() > 4 && key.ends_with('s') && !key.ends_with("ss") {
        key.pop();
    }
    key
}

/// A shape makers cut versions for (`SHAPES`), by its key: "Perky",
/// "petite", "Juicy Boobs" (joined first) and "Juicy" alone, "waifus".
pub fn shape(word: &str) -> Option<&'static str> {
    // most words asked are already as the keys are, and no shape
    let plain = word.bytes().all(|b| b.is_ascii_lowercase());
    let key = match plain {
        true if word.len() < 4 => return None,
        true if word.len() > 4 && word.ends_with('s') && !word.ends_with("ss") => Cow::Borrowed(&word[..word.len() - 1]),
        true => Cow::Borrowed(word),
        false => Cow::Owned(shape_key(word)),
    };
    let key = if key == "juicy" { "juicyboob" } else { &*key };
    SHAPES.iter().find(|(k, ..)| *k == key).map(|(k, ..)| *k)
}

/// The body of a maker of several that a word names alone (`MODELS`):
/// "Freya" is Belleza's, "Hourglass" Slink's; with its shape.
pub fn model(lower: &str) -> Option<(Brand, &'static str)> {
    MODELS
        .iter()
        .find(|(word, _, _)| *word == lower)
        .map(|(_, brand, shape)| (*brand, *shape))
}

/// The body a shape names when no brand stands beside it.
pub fn shape_brand(key: &str) -> Option<Brand> {
    SHAPES.iter().find(|(k, ..)| *k == key).and_then(|(_, brand, _)| *brand)
}

/// A brand's name and a shape written as one word ("LegacyPerky",
/// "MaitreyaPetite", "LaraXPetite", "LPerky"): the brand, the shape's key
/// and where the shape starts in the word (lower case, ASCII). "L" stands
/// for Legacy only before one of its own shapes.
pub fn joined_body(word: &str) -> Option<(Brand, &'static str, usize)> {
    let lower = word.to_lowercase();
    let mut best: Option<(Brand, &'static str, usize)> = None;
    for (wanted, brand, written) in WORDS {
        if *written != Written::AnyCase || wanted.len() < 4 || !lower.starts_with(wanted) || lower.len() <= wanted.len() {
            continue;
        }
        if shape(wanted).is_some() || best.is_some_and(|(_, _, at)| at >= wanted.len()) {
            continue;
        }
        if let Some(key) = lower.get(wanted.len()..).and_then(shape) {
            best = Some((*brand, key, wanted.len()));
        }
    }
    if best.is_none()
        && let Some(rest) = lower.strip_prefix('l')
        && let Some(key) = shape(rest)
        && matches!(key, "perky" | "bombshell" | "pushup")
    {
        best = Some((Brand::Legacy, key, 1));
    }
    best
}

/// The bodies one name or folder name names.
pub fn brands_in(text: &str) -> BTreeSet<Brand> {
    brands_of(text, &joined_words(text))
}

/// What one word of a name says of a body by itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Says {
    Nothing,
    /// It names this body wherever it stands.
    Plain(Brand),
    /// It names this body only among other body words (`Written::Apart`).
    Apart(Brand),
    /// A maker's code (`code_word`).
    Code(Brand),
}

impl Says {
    fn of(word: &Word, mixed: bool) -> Self {
        if let Some(brand) = body_word(&word.written, mixed) {
            return Says::Plain(brand);
        }
        // "eB": as its maker writes it, but two letters
        if word.written == "eB" {
            return Says::Apart(Brand::Reborn);
        }
        let beside = |(wanted, _, how): &&(&str, Brand, Written)| matches!(how, Written::Apart | Written::Code) && *wanted == word.lower;
        match WORDS.iter().find(beside) {
            Some((_, brand, Written::Apart)) => Says::Apart(*brand),
            Some(_) => code_word(&word.written).map_or(Says::Nothing, Says::Code),
            None => Says::Nothing,
        }
    }
}

/// The bodies the words of a name name. A word that is plain English or a
/// code is read by the words of its part: body words and small words like a
/// size or a side ("[Freya Left]", "(MT, RB, LG)"), else it is part of what
/// the thing is called ("Freya Velvet Dress", "Rocky MT Skybox").
fn brands_of(text: &str, words: &[Word]) -> BTreeSet<Brand> {
    // capitals mean something only beside small letters: in a name all in
    // capitals, "LEG" is the plain word
    let mixed = text.chars().any(char::is_lowercase);
    let says: Vec<Says> = words.iter().map(|w| Says::of(w, mixed)).collect();
    if says.iter().all(|s| *s == Says::Nothing) {
        return BTreeSet::new();
    }
    let lower = |at: usize| words.get(at).map_or("", |w| w.lower.as_str());
    let any = |list: &[&str]| words.iter().any(|w| list.contains(&w.lower.as_str()));
    let plain = |at: usize| matches!(says.get(at), Some(Says::Plain(_)));
    // the words of the part of `at`
    let part = |at: usize| {
        let from = (0..=at).rev().find(|i| words[*i].parted).unwrap_or(0);
        let to = (at + 1..words.len()).find(|i| words[*i].parted).unwrap_or(words.len());
        from..to
    };
    let body_part = |at: usize| {
        part(at).all(|i| {
            let l = lower(i);
            says[i] != Says::Nothing || matches!(l, "lg" | "eb") || BESIDE.contains(&l) || shape(l).is_some()
        })
    };
    // "Nails LX, L & RB": the next part goes on with the list
    let goes_on = |at: usize| {
        words.get(at + 1).is_some_and(|w| w.parted)
            && body_part(at + 1)
            && part(at + 1).any(|i| matches!(says[i], Says::Plain(_) | Says::Code(_)))
    };
    let mut found: Vec<(usize, Brand)> = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let next = words.get(at + 1);
        let brand = match (word.lower.as_str(), says[at]) {
            (_, Says::Nothing) => None,
            ("lg", _) if any(SIZED) => None,
            ("legacy", _) if OLD_KIND.contains(&lower(at + 1)) => None,
            // "Waifu Top": what the product is called
            ("waifu" | "waifus", _)
                if next.is_some_and(|n| !n.parted && Piece::read(&n.lower).piece.is_some()) && !(at > 0 && plain(at - 1)) =>
            {
                None
            }
            (_, Says::Plain(brand)) => Some(brand),
            // the first word is the store or the product
            _ if at == 0 => None,
            (l, Says::Apart(brand)) => {
                let quoted = text[..word.start].ends_with(['"', '\u{201c}', '\u{201d}']);
                (body_part(at) && !quoted && !(l == "petite" && any(HAIR))).then_some(brand)
            }
            (_, Says::Code(brand)) => (body_part(at) || plain(at - 1) || plain(at + 1) || goes_on(at)).then_some(brand),
        };
        found.extend(brand.map(|b| (at, b)));
    }
    // a letter beside a code is a body too ("LX, L & RB"). It only adds one,
    // so a size read wrongly hides nothing
    let codes: Vec<std::ops::Range<usize>> = found
        .iter()
        .filter(|(at, _)| matches!(says[*at], Says::Code(_)))
        .map(|(at, _)| {
            let own = part(*at);
            let from = if own.start > 0 { part(own.start - 1).start } else { own.start };
            let to = if own.end < words.len() { part(own.end).end } else { own.end };
            from..to
        })
        .collect();
    for (at, word) in words.iter().enumerate() {
        let brand = match word.written.as_str() {
            "L" => Brand::Legacy,
            "M" => Brand::Maitreya,
            "R" => Brand::Reborn,
            "K" => Brand::Kupra,
            _ => continue,
        };
        if codes.iter().any(|near| near.contains(&at)) && body_part(at) {
            found.push((at, brand));
        }
    }
    // "Legacy Petite" is a Legacy, "(Legacy, Petite)" are two bodies
    let listed = |at: usize| at > 0 && text[words[at - 1].end..words[at].start].contains(['/', ',', '&']);
    let small = |at: usize| lower(at) == "petite";
    let vtech = |at: usize| lower(at) == "vtech";
    if found.iter().any(|(at, _)| !small(*at) && !vtech(*at)) {
        // the V-Tech is a chest for several bodies: beside a body it is that
        // body's
        found.retain(|(at, _)| !vtech(*at) && (!small(*at) || listed(*at)));
    }
    found.into_iter().map(|(_, brand)| brand).collect()
}

/// The body one word of a name names, read as `brands_in` reads it (the
/// version digits after it dropped); `mixed`: the name it comes from has
/// small letters, without which a code in capitals is the plain word. The
/// product cards take such words out of the names (`product`).
pub fn body_word(word: &str, mixed: bool) -> Option<Brand> {
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit());
    if word.is_empty() {
        return None;
    }
    let lower = word.to_lowercase();
    brand_word(&lower, word, mixed)
        .or_else(|| joined_body(spelt(&lower)).map(|(brand, _, _)| brand))
        .or_else(|| tailed(&lower))
}

/// A body's name with one of `TAILS` on it: "LegacyF", "MaitreyaOG".
fn tailed(lower: &str) -> Option<Brand> {
    if !TAILS.iter().any(|tail| lower.ends_with(tail)) {
        return None;
    }
    WORDS
        .iter()
        .filter(|(name, _, written)| *written == Written::AnyCase && name.len() >= 4)
        .find(|(name, ..)| lower.strip_prefix(name).is_some_and(|rest| TAILS.contains(&rest)) && shape(name).is_none())
        .map(|(_, brand, _)| *brand)
}

/// The body a maker's code stands for ("MT", "RB1"), written all in
/// capitals. It means other things as well: only the words around it tell
/// (`brands_of`, and the product cards' own reading).
pub fn code_word(written: &str) -> Option<Brand> {
    let word = written.trim_end_matches(|c: char| c.is_ascii_digit());
    let code = |(wanted, _, how): &&(&str, Brand, Written)| *how == Written::Code && wanted.eq_ignore_ascii_case(word);
    (matches!(word.len(), 2..=3) && word.bytes().all(|b| b.is_ascii_uppercase()))
        .then(|| WORDS.iter().find(code))
        .flatten()
        .map(|(_, brand, _)| *brand)
}

/// The body one word names, in lower case and as written: `body_word` for a
/// word whose shape is already apart ("LegacyPerky" is two words here). A
/// code is none (`code_word`).
pub fn brand_word(lower: &str, written: &str, mixed: bool) -> Option<Brand> {
    let lower = spelt(lower);
    let capitals = || mixed && written.chars().all(|c| !c.is_alphabetic() || c.is_uppercase());
    WORDS
        .iter()
        .find(|(wanted, _, how)| {
            *wanted == lower
                && match how {
                    Written::AnyCase => true,
                    Written::Capitals | Written::Apart => capitals(),
                    Written::Code => false,
                }
        })
        .map(|(_, brand, _)| *brand)
}

/// The bodies an item is made for: those its name names, else those of its
/// own folder, else of the folder above (`ItemInfo::folders`, the nearest
/// first). A store's "Top [Legacy]" in a folder "Top - Maitreya, Legacy" is
/// the Legacy size only.
pub fn item_brands(item: &ItemInfo) -> BTreeSet<Brand> {
    std::iter::once(item.name.as_str())
        .chain(item.folders.iter().map(String::as_str))
        .map(brands_in)
        .find(|brands| !brands.is_empty())
        .unwrap_or_default()
}

/// Whether `item` fits the body `body`: it names that body, or no body. The
/// wardrobe asks what was read ahead (`shelf::Fact::fits`).
#[cfg(test)]
pub fn fits(item: &ItemInfo, body: Brand) -> bool {
    let brands = item_brands(item);
    brands.is_empty() || brands.contains(&body)
}

/// The body the worn items say the avatar wears. Every worn item that names
/// one body only votes for it, twice when it calls itself a body ("Maitreya
/// Mesh Body"); an item made for several bodies says nothing. `None` when
/// nothing votes, or when two bodies tie: the filter only shows when it is
/// sure.
pub fn worn_body(worn: &[ItemInfo]) -> Option<Brand> {
    let mut votes: BTreeMap<Brand, u32> = BTreeMap::new();
    for item in worn {
        let brands = item_brands(item);
        let mut only = brands.iter();
        if let (Some(brand), None) = (only.next(), only.next()) {
            let body = joined_words(&item.name)
                .iter()
                .any(|w| matches!(w.lower.as_str(), "body" | "meshbody"));
            *votes.entry(*brand).or_default() += if body { 2 } else { 1 };
        }
    }
    let best = votes.values().copied().max()?;
    let mut leaders = votes.into_iter().filter(|(_, n)| *n == best).map(|(brand, _)| brand);
    let brand = leaders.next()?;
    leaders.next().is_none().then_some(brand)
}

/// The worn body as the product cards pick for it: its brand
/// (`worn_body`) and the shapes of the body and of its add-ons, the
/// add-ons' own first ("[BODY] Legacy (f) Perky" with "[+] Perky Petite
/// (Add-On)" is Legacy, petite then perky). A LaraX, a body of a maker of
/// several ("Belleza Freya") and a man's body ("Legacy (m)") are shapes
/// too. Only the body and its add-ons speak: a worn top "PETITE" says
/// nothing of the body's shape. The body is an item that calls itself one
/// ("Body", "Mesh Body") or whose name is only body and shape words
/// ("LaraX Petite"); an add-on says so ("Add-On", "[+]") and names the worn
/// brand or none. The mesh head is told by its maker (`base::worn_heads`).
pub fn worn_shape(worn: &[ItemInfo]) -> Body {
    let heads = super::base::worn_heads(worn);
    let Some(brand) = worn_body(worn) else {
        return Body { heads, ..Body::default() };
    };
    let mut own: Vec<String> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    for item in worn {
        let name = item.name.as_str();
        let lower = name.to_lowercase();
        let addon = lower.contains("add-on") || lower.contains("addon") || lower.contains("add on") || name.trim_start().starts_with("[+]");
        let list = joined_words(name);
        let brands = brands_of(name, &list);
        let named = brands.contains(&brand);
        let body = !addon
            && named
            && (list.iter().any(|w| w.lower == "body" || w.lower == "meshbody")
                || list.iter().all(|w| {
                    body_word(&w.written, true).is_some()
                        || shape(&w.lower).is_some()
                        || model(&w.lower).is_some()
                        || (brand == Brand::GenX && w.lower == CLASSIC)
                        || w.lower.chars().count() <= 1
                }));
        if !(body || (addon && (brands.is_empty() || named))) {
            continue;
        }
        let into = if addon { &mut added } else { &mut own };
        for w in &list {
            let found = match w.lower.as_str() {
                LARA_X => Some(LARA_X),
                "m" | "male" if !addon && brand.for_men() => Some(MALE),
                CLASSIC if brand == Brand::GenX => Some(CLASSIC),
                "fit" if brand == Brand::Kario => Some("fit"),
                "flex" if brand == Brand::Kario => Some("flex"),
                l => shape(l)
                    .or_else(|| joined_body(l).map(|(_, key, _)| key))
                    .or_else(|| model(l).filter(|(of, key)| *of == brand && !key.is_empty()).map(|(_, key)| key)),
            };
            if let Some(key) = found
                && !into.iter().any(|s| s == key)
            {
                into.push(key.to_string());
            }
        }
    }
    // Slink's second body is called after the first ("Physique Hourglass")
    if own.iter().any(|s| s == "hourglass") {
        own.retain(|s| s != "physique");
    }
    let mut shapes: Vec<String> = added.into_iter().filter(|s| !own.contains(s)).collect();
    shapes.extend(own);
    // on a LaraX its own version of a shape comes before the Lara's
    if shapes.iter().any(|s| s == LARA_X) {
        let mut all: Vec<String> = shapes.iter().filter(|s| *s != LARA_X).map(|s| format!("{LARA_X}{s}")).collect();
        all.push(LARA_X.to_string());
        all.extend(shapes.into_iter().filter(|s| s != LARA_X));
        shapes = all;
    }
    Body {
        brand: Some(brand),
        shapes,
        heads,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AT_CLOTHING, AT_OBJECT, wt};
    use super::*;
    use uuid::Uuid;

    fn object(n: u128, name: &str) -> ItemInfo {
        ItemInfo {
            id: Uuid::from_u128(n),
            name: name.into(),
            asset_type: AT_OBJECT,
            flags_type: 1,
            copy: true,
            folders: Vec::new(),
        }
    }

    fn in_folders(mut item: ItemInfo, folders: &[&str]) -> ItemInfo {
        item.folders = folders.iter().map(|f| (*f).to_string()).collect();
        item
    }

    #[test]
    fn the_worn_body_is_read_from_the_worn_names() {
        let worn = [
            object(1, "Maitreya Mesh Body - Lara V5.3"),
            object(2, "Lelutka Head EVO X"),
            object(3, "Long Hair"),
            object(4, "Maitreya HUD"),
        ];
        assert_eq!(worn_body(&worn), Some(Brand::Maitreya));
        assert_eq!(worn_body(&[object(1, "LaraX Petite")]), Some(Brand::Maitreya));
        assert_eq!(worn_body(&[object(1, "eBody Reborn - Waifu")]), Some(Brand::Reborn));
        assert_eq!(
            worn_body(&[object(1, "Long Hair"), object(2, "Silk Blouse")]),
            None,
            "no body named"
        );
    }

    #[test]
    fn a_folder_name_carries_the_brand_of_an_item_that_names_none() {
        let body = in_folders(object(1, "Mesh Body v6"), &["Legacy Perky", "Bodies"]);
        assert_eq!(worn_body(&[body]), Some(Brand::Legacy));
        let top = in_folders(object(2, "Ribbed Top"), &["Ribbed Top [Legacy]", "Store"]);
        assert!(!fits(&top, Brand::Maitreya));
        assert!(fits(&top, Brand::Legacy));
        // the parent folder speaks when the item's own folder says nothing
        let jeans = in_folders(object(3, "Jeans"), &["Jeans", "Kupra Fits"]);
        assert_eq!(item_brands(&jeans), [Brand::Kupra].into_iter().collect());
        // the item's own name wins over a folder listing every body
        let sized = in_folders(object(4, "Ribbed Top - Maitreya"), &["Ribbed Top (Maitreya, Legacy, Reborn)"]);
        assert_eq!(item_brands(&sized), [Brand::Maitreya].into_iter().collect());
    }

    #[test]
    fn an_item_for_several_bodies_does_not_vote_and_a_tie_is_not_sure() {
        assert_eq!(worn_body(&[object(1, "Top (Maitreya, Legacy)")]), None);
        assert_eq!(
            worn_body(&[object(1, "Slink Feet"), object(2, "Kupra Body")]),
            Some(Brand::Kupra),
            "the body itself counts twice"
        );
        assert_eq!(worn_body(&[object(1, "Slink Hands"), object(2, "Kupra Feet")]), None);
    }

    #[test]
    fn an_item_fits_its_body_or_no_body_and_not_only_others() {
        let body = Brand::Maitreya;
        assert!(fits(&object(1, "Satin Dress [Maitreya]"), body));
        assert!(fits(&object(2, "Satin Dress (MAIT, LEG)"), body), "made for both");
        assert!(fits(&object(3, "Satin Dress"), body), "names no body");
        assert!(fits(&object(4, "Pearl Necklace"), body));
        assert!(!fits(&object(5, "Satin Dress - Legacy"), body));
        assert!(!fits(&object(6, "Satin Dress LEG"), body));
        assert!(!fits(&object(7, "Satin Dress (Reborn, Kupra)"), body));
        assert!(fits(&object(8, "Satin Dress Lara5"), body), "a version number after the body");
        let shirt = ItemInfo {
            asset_type: AT_CLOTHING,
            flags_type: wt::SHIRT,
            ..object(9, "Old Shirt")
        };
        assert!(fits(&shirt, Brand::Legacy), "a system layer names no body");
    }

    #[test]
    fn leg_is_legacy_only_as_a_code_in_capitals() {
        assert!(brands_in("Leggings").is_empty());
        assert!(brands_in("Leg Warmers").is_empty());
        assert!(brands_in("leg tattoo").is_empty());
        assert!(brands_in("LEG WARMERS").is_empty(), "a name all in capitals");
        assert_eq!(brands_in("Leggings - LEG"), [Brand::Legacy].into_iter().collect());
        assert_eq!(brands_in("Leggings Legacy"), [Brand::Legacy].into_iter().collect());
        assert!(brands_in("Flat Sandals").is_empty());
        assert!(brands_in("Signature Perfume").is_empty());
        assert!(brands_in("Petite Rose Earrings").is_empty());
        assert_eq!(brands_in("Rose Top PETITE"), [Brand::Maitreya].into_iter().collect());
        assert_eq!(brands_in("Shorts HG"), [Brand::Slink].into_iter().collect());
    }

    #[test]
    fn joined_and_short_body_names_and_the_shape_words() {
        let legacy = [Brand::Legacy].into_iter().collect::<BTreeSet<_>>();
        let maitreya = [Brand::Maitreya].into_iter().collect::<BTreeSet<_>>();
        let reborn = [Brand::Reborn].into_iter().collect::<BTreeSet<_>>();
        assert_eq!(brands_in("Velvet Dress LegacyPerky"), legacy);
        assert_eq!(brands_in("Velvet Dress - LPerky"), legacy);
        assert_eq!(brands_in("Velvet Dress L. PERKY"), legacy);
        assert_eq!(brands_in("Velvet Dress LG"), legacy);
        assert_eq!(brands_in("Velvet Dress perky"), legacy, "a body's shape names its body");
        assert_eq!(brands_in("Velvet Dress Bombshell"), legacy);
        assert_eq!(brands_in("Velvet Dress MaitreyaPetite"), maitreya);
        assert_eq!(brands_in("Velvet Dress Lara X"), maitreya);
        assert_eq!(brands_in("Velvet Dress V-Tech"), maitreya);
        assert_eq!(brands_in("Velvet Dress EB"), reborn);
        assert_eq!(brands_in("Velvet Dress Waifus"), reborn);
        assert_eq!(brands_in("Velvet Dress Juicy Boobs"), reborn);
        assert!(brands_in("Velvet Dress eb").is_empty(), "a short code needs capitals");
        assert!(brands_in("Glass Bowl").is_empty());
        assert_eq!(joined_body("LegacyPushUp"), Some((Brand::Legacy, "pushup", 6)));
        assert_eq!(joined_body("LaraXPetite"), Some((Brand::Maitreya, "petite", 5)));
        assert_eq!(joined_body("Legacy"), None);
        assert_eq!(joined_body("Lpetite"), None, "L stands for Legacy only before its own shapes");
        assert_eq!(shape("Push Up"), Some("pushup"));
        assert_eq!(shape("waifus"), Some("waifu"));
        assert_eq!(shape("Dress"), None);
        assert_eq!(shape_brand("perky"), Some(Brand::Legacy));
        assert_eq!(shape_brand("curvy"), None);
        assert_eq!(shape("Juicy"), Some("juicyboob"));
        assert_eq!(shape("Mounds"), Some("mound"));
        assert_eq!(shape("Juicy Rolls"), Some("juicyroll"));
        assert_eq!(brands_in("Velvet Dress MaitreyaX"), maitreya);
        assert_eq!(brands_in("Velvet Dress Reboirn"), reborn, "a spelling mistake");
        assert_eq!(brands_in("Velvet Dress - Kups"), [Brand::Kupra].into_iter().collect());
    }

    #[test]
    fn a_woman_s_name_is_a_body_only_in_a_part_of_its_own() {
        let belleza = [Brand::Belleza].into_iter().collect::<BTreeSet<_>>();
        assert_eq!(brands_in("Velvet Dress [Freya]"), belleza);
        assert_eq!(brands_in("Velvet Dress - Isis - Red"), belleza);
        assert_eq!(brands_in("Velvet Dress [Hourglass]"), [Brand::Slink].into_iter().collect());
        assert_eq!(brands_in("Velvet Dress (Gen.X)"), [Brand::GenX].into_iter().collect());
        assert_eq!(brands_in("Velvet Dress (Mounds)"), [Brand::Reborn].into_iter().collect());
        assert!(brands_in("Freya Velvet Dress").is_empty());
        assert!(brands_in("[Venus] Velvet Dress").is_empty(), "a store may be called so");
        assert!(brands_in("Juicy Lip Gloss").is_empty());
        assert_eq!(model("hourglass"), Some((Brand::Slink, "hourglass")));
        assert!(Brand::Legacy.for_men() && !Brand::Maitreya.for_men());
    }

    #[test]
    fn a_code_or_a_plain_word_is_a_body_only_among_body_words() {
        let none = BTreeSet::new();
        let set = |brands: &[Brand]| brands.iter().copied().collect::<BTreeSet<_>>();
        let (maitreya, legacy, reborn) = (Brand::Maitreya, Brand::Legacy, Brand::Reborn);
        for (name, wanted) in [
            ("Vela Heels (RB)", set(&[reborn])),
            ("Vela Heels (MT, RB, LG)", set(&[maitreya, reborn, legacy])),
            ("Vela Heels (eB, KP, Legacy, ML-X)", set(&[reborn, Brand::Kupra, legacy, maitreya])),
            ("Vela_Jacket_MT_DEMO", set(&[maitreya])),
            ("Vela_Jacket_Freya_DEMO", set(&[Brand::Belleza])),
            ("Vela Bandage [Freya Left]", set(&[Brand::Belleza])),
            ("Vela Nails LX, L & RB", set(&[maitreya, legacy, reborn])),
            ("Vela Boots TMP - Legacy", set(&[Brand::Tmp, legacy])),
            ("Vela Top - LegacyF", set(&[legacy])),
            ("Vela Top MaitreyaOG", set(&[maitreya])),
            ("Vela Top - PetiteX", set(&[maitreya])),
            ("Vela Top (petite X)", set(&[maitreya])),
            ("Vela Top PETTITE X", set(&[maitreya])),
            ("vela top : m.petite", set(&[maitreya])),
            ("Vela Top [Legacy V-Tech]", set(&[legacy])),
            ("Vela Top (Lara+V-Tech)", set(&[maitreya])),
            ("Vela Top (Legacy, Petite)", set(&[legacy, maitreya])),
            ("Perky Petite (Add-On)", set(&[legacy])),
            ("~Nerido~ Vela Dress Lara", set(&[maitreya])),
            ("[INITHIUM] Kario Flex", set(&[Brand::Kario])),
            ("Rocky MT Skybox", none.clone()),
            ("Rocky MT, Skybox", none.clone()),
            ("Syrup 250 ml x 2", none.clone()),
            ("TMP upload 3", none.clone()),
            ("Vela Eyes - LG - 1 Gray", none.clone()),
            ("Vela Hair (S/ petite)", none.clone()),
            ("Vela Anklets (Legacy Materials)", none.clone()),
            ("Vela Waifu Top", none.clone()),
            ("Vela Shape \"Hourglass\"", none.clone()),
            ("Vela Eyes - Omega", none.clone()),
            ("Vela Boots - FLAT", none.clone()),
        ] {
            assert_eq!(brands_in(name), wanted, "{name}");
        }
        // one word alone does not say that it is a code
        assert_eq!(body_word("MT", true), None);
        assert_eq!(code_word("MT2"), Some(maitreya));
        assert_eq!(code_word("Mt"), None);
        assert!(Brand::Kario.for_men() && shown(Some(Brand::Kario), "").as_deref() == Some("Kario"));
    }

    #[test]
    fn a_body_is_shown_by_one_name() {
        let name = |brand, shape| shown(Some(brand), shape).unwrap_or_default();
        assert_eq!(name(Brand::Maitreya, ""), "Maitreya");
        assert_eq!(name(Brand::Maitreya, LARA_X), "LaraX");
        assert_eq!(name(Brand::Maitreya, "laraxpetite"), "LaraX Petite");
        assert_eq!(name(Brand::Legacy, "pushup"), "Legacy Push Up");
        assert_eq!(name(Brand::Legacy, "petite"), "Legacy Perky Petite");
        assert_eq!(name(Brand::Legacy, MALE), "Legacy M");
        assert_eq!(name(Brand::GenX, CLASSIC), "Gen.X Classic");
        assert_eq!(name(Brand::Belleza, "freya"), "Freya");
        assert_eq!(name(Brand::Slink, "hourglass"), "Slink Hourglass");
        assert_eq!(shown(None, "curvy").as_deref(), Some("Curvy"));
        assert_eq!(shown(Some(Brand::Reborn), "sculpted"), None, "shown as it is written");
        assert_eq!(shown(None, ""), None);
    }

    #[test]
    fn the_worn_shape_comes_from_the_body_and_its_add_ons() {
        let worn = [
            object(1, "[BODY] Legacy (f) Perky (1.7.1)"),
            object(2, "[+] Perky Petite (Add-On) (1.7.1)"),
            object(3, "Velvet Top PETITE"),
            object(4, "Long Hair"),
        ];
        assert_eq!(
            worn_shape(&worn),
            Body {
                brand: Some(Brand::Legacy),
                shapes: vec!["petite".into(), "perky".into()],
                heads: Vec::new(),
            }
        );
        let plain = [object(1, "Maitreya Mesh Body - Lara V5.3")];
        assert_eq!(
            worn_shape(&plain),
            Body {
                brand: Some(Brand::Maitreya),
                shapes: Vec::new(),
                heads: Vec::new(),
            }
        );
        assert_eq!(
            worn_shape(&[object(1, "LaraX Petite")]).shapes,
            ["laraxpetite", "larax", "petite"],
            "the LaraX is another body than the Lara"
        );
        assert_eq!(worn_shape(&[object(1, "[BODY] Legacy (m) (1.7.1)")]).shapes, ["male"]);
        assert_eq!(worn_shape(&[object(1, "Slink Physique Hourglass Body")]).shapes, ["hourglass"]);
        assert_eq!(worn_shape(&[object(1, "Gen.X Classic Body v3")]).shapes, ["classic"]);
        assert!(worn_shape(&[object(1, "Legacy Classic Body")]).shapes.is_empty());
        assert_eq!(worn_shape(&[object(1, "Kario Flex Body v3")]).shapes, ["flex"]);
        assert_eq!(
            worn_shape(&[object(1, "[INITHIUM] Kupra Body v2.0")]).brand,
            Some(Brand::Kupra),
            "the maker is no body"
        );
        assert_eq!(worn_shape(&[object(1, "Long Hair")]), Body::default(), "no body worn");
        let other = [object(1, "Legacy Mesh Body"), object(2, "Waifu Add-On Reborn")];
        assert!(worn_shape(&other).shapes.is_empty(), "an add-on for another body says nothing");
    }
}
