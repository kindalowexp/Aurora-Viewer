//! The words a product's name is made of, for the product cards of the
//! Studio's wardrobe (`variants`; Aurora's own: none of the reference
//! viewers has it): which word says what a thing is ("top", "boots"), which
//! is a colour, a tone, a way of making it, makeup, an accessory, or tells
//! nothing about the product ("fatpack", "texture", "gift").
//!
//! `product` reads what a whole name says; this module only knows single
//! words. The lists hold everyday words, never a store's or a product's
//! name, and are compared in the singular (`key`): "boots" and "Boot" are
//! one word. A word that is on no list stays part of the product's name:
//! when in doubt two pieces keep two cards.

use super::product::{Form, Key, Reading, Tok};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

/// What a thing is, the parts sold beside one too ("Kira Boots Spurs"): two
/// names that end in different ones are two pieces.
const PIECES: &str = "\
    top tee tshirt tank tanktop shirt blouse sweater sweatshirt jumper pullover turtleneck hoodie hood cardigan jacket coat parka blazer \
    bomber vest waistcoat poncho cape cloak shrug bolero kimono yukata robe bathrobe tunic apron corset bustier bodice camisole cami bra \
    bralette bikini swimsuit swimwear trunks bodysuit bodystocking bodyskin catsuit leotard romper playsuit jumpsuit overalls onesie \
    pajamas pyjamas nightgown babydoll negligee lingerie chemise dress gown skirt sarong miniskirt shorts hotpants pants trousers jeans \
    joggers sweatpants sweatpant capris culottes leggings legging jegging bottom panty brief thong gstring underwear waistband suit outfit \
    set costume uniform \
    stocking tights pantyhose hose fishnet sock legwarmer warmer garter \
    boot heel shoe sneaker sandal platform pumps flats flops slipper loafer stomper plateau jane mule clog wedges stiletto trainers \
    moccasin skate \
    glove mitten sleeve cuff belt harness holster scarf shawl stole bandana bandage embroidery strap fur \
    necklace choker collar chain earring stud anklet bracelet bangle armlet ring piercing septum brooch pin watch pendant \
    glasses shades goggles frame monocle mask blindfold eyepatch gag \
    hat cap beret beanie helmet crown tiara diadem halo headband headdress headpiece hairclip hairpin clip ribbon bow tie veil horn antler \
    antenna wing tail ear teeth fang tongue claw \
    bag handbag backpack purse clutch tote pouch wallet \
    hair hairstyle hairbase wig ponytail pigtail braid bang fringe \
    nail lash eyelash eye brow eyebrow freckle eyeshadow shadow eyeliner liner lipstick lip lipgloss gloss blush fold glitter makeup tattoo \
    vein overlay pastie \
    cup axe knife sword gun staff broom fan umbrella phone cigarette plush plushie poster target leash \
    spur petals laces bustle tassel clasp zipper buckle petticoat train \
    arm hip leg";
/// Short pieces that count at the end of a longer word too ("hardhat"),
/// which the others do from five letters on ("ankleboots", "bodychain").
const PIECE_ENDS: &[&str] = &["hat", "sock", "boot", "vein"];
/// Words with a piece at one end that are none.
const NO_PIECES: &[&str] = &[
    "swatch",
    "address",
    "strapless",
    "sleeveless",
    "backless",
    "topless",
    "laptop",
    "earth",
    "flatscreen",
];
/// The shortest piece or colour that also counts at an end of a longer word.
const PART_OF_WORD: usize = 5;

/// Pieces with positions of the foot, and those of them worn as shoes.
pub(super) const FOOTWEAR: &str = "\
    boot heel shoe sneaker sandal platform pumps flats flops slipper loafer stomper plateau jane mule clog wedges stiletto trainers \
    moccasin skate";
const MAKEUP: &str = "\
    nail lash eyelash brow eyebrow freckle eyeshadow shadow eyeliner liner lipstick lip lipgloss gloss blush blusher fold glitter makeup \
    concealer contour foundation highlighter mascara polish eye cosmetic";
/// Behind a garment these say how it looks ("Top Glitter" is a top).
const TINTS: &str = "blush fold glitter liner shadow vein";
const COLOURS: &str = "\
    black white red blue green pink purple brown grey gray yellow orange teal navy sky beige ivory cream gold silver copper bronze khaki \
    nude natural amber chocolate blonde blond brunette redhead ginger auburn platinum hazel indigo lavender lila lilac violet mint plum \
    camel camo mud rose rosegold turquoise onyx milk peach peachy multi ash ashen soot bone cherry bubblegum cyan magenta aqua burgundy \
    maroon crimson scarlet wine olive tan charcoal coral champagne caramel honey sand ruby emerald sapphire jade rainbow ombre taupe rust \
    mustard fuchsia mauve lime cobalt pearl latte mocha espresso";
/// Colours that are names and other things too: only where all the versions
/// of one piece say a colour or one of these.
const HUES: &str = "\
    almond apricot aubergine azure berry blackberry blueberry blossom brick buttercream buttercup canary cappuccino cerise cerulean chestnut \
    cinnamon citrus claret clay cocoa coffee cornflower cranberry daffodil daisy dusk ebony ecru eggplant eggshell fawn flamingo forest garnet \
    grape graphite greige heather ink iris kiwi lemon lichen linen mahogany malachite mango marigold marsala merlot midnight mink moss \
    mulberry nutmeg oat oatmeal obsidian ochre opal orchid papaya periwinkle persimmon petrol pewter pine pistachio pomegranate poppy pumpkin \
    raspberry raven russet saffron sage salmon sangria sepia sienna slate smoke snow spruce steel storm strawberry sunflower sunset \
    tangerine terracotta thistle toffee tomato topaz truffle tulip vanilla vermilion walnut watermelon wheat wisteria";
/// What a piece is made of, how it is cut, worn or drawn, and whom it is
/// for: a version of one piece, as `MANNERS` are.
const CUTS: &str = "\
    lace sheer satin silk velvet leather latex vinyl denim knit knitted mesh cotton wool plaid plain ripped torn distressed frayed zipped \
    unzipped buttoned unbuttoned tied untied laced unlaced rolled cuffed tucked untucked sleeved sleeveless strapless strappy cropped crop \
    fitted baggy oversized cinched padded studded spiked pleated ruffled layered double triple left right front back inner outer upper lower \
    up down side off hang hold sit lay stand worn broken clean dirty bloody wet dry modified modesty safe nsfw sfw tintable tinted \
    crystal skin floral striped checkered tall maxi midi cut alt alternative simple fancy male female men women";
/// Words for whom a thing is made, which fits no mesh body.
const AVATARS: &str = "bom classic default fitmesh flexi original regular standard system unisex";
/// Shades sold beside colours, which mean something else elsewhere.
const SHADES: &str = "blush clear holo";
const TONES: &str = "bright cool dark darker deep light lighter medium mid pale pastel neon soft warm";
/// How one thing is made.
const MANNERS: &str = "\
    animated animesh bento big closed empty full high long loose low moving narrow open short small spinning static still thick thin tight \
    wide";
/// Words that tell nothing about a product.
const NOISE: &str = "\
    a accessory add added all alpha and applier appliers april august by bom change changer clothe clothing color colour control custom customisation \
    customise customization customize customizer december ed edit edition edt exclusive fatpack february fix for free full gift group hud \
    huds in installer it january july june main march material materials may me menu mesh mini neu new no november october of on one only pack \
    resized recolor recolour retexture retexturer september single solo solos swatch texture the to universal update version vip wear with x your";
/// Pieces that mean the whole product.
const WHOLE: &[&str] = &["complete", "full", "outfit", "set", "suit", "costume", "uniform"];
/// Words of an alpha made for everything at once.
const EVERYTHING: &[&str] = &["all", "complete", "full", "outfit", "set", "suit", "whole"];
pub(super) const ACCESSORIES: &str = "\
    anklet antenna antler armlet backpack bag bandana bangle beanie beret blindfold bow bracelet brooch cap chain choker clip clutch collar \
    crown diadem earring eyepatch frame glasses goggles hairclip hairpin halo handbag hat headband headdress headpiece helmet horn mask \
    monocle necklace pendant piercing pin purse ribbon ring shades stud tiara tie tote veil watch";
/// Clothes and accessories alike.
pub(super) const EITHER: &str = "belt garter glove harness scarf shawl";
/// Pieces that are often only a part of another one.
const TRIMS: &str = "arm belt bow chain clip collar cuff embroidery frame fur hip hood leg pin ribbon ring sleeve strap stud waistband";
/// A small number or a letter beside them is theirs, not a copy's.
pub(super) const HAIRS: &str = "hair hairstyle wig ponytail pigtail braid";

/// Pieces that are one thing under several names.
const ALIKE: &[&str] = &[
    "bikini bottom brief panty gstring thong underwear",
    "bra bralette",
    "top tee tshirt tank tanktop shirt blouse",
    "hair hairstyle wig",
    "fishnet hose legging pantyhose stocking tights",
    "choker collar necklace",
    "beanie cap crown hat headdress headpiece tiara",
    "boot flats heel loafer platform pumps sandal shoe slipper sneaker stomper mule clog wedges stiletto trainers",
    "bow ribbon tie",
    "earring stud",
    "pants trousers jeans sweatpant jogger",
    "sweater jumper pullover sweatshirt hoodie",
    "jacket coat blazer bomber",
    "dress gown",
    "bag handbag purse",
    "glasses shades goggles",
    "eyelash lash",
    "eyeshadow shadow",
    "eyeliner liner",
    "lip lipstick lipgloss",
];
/// The parts of the body an alpha names, and those a piece covers. Words
/// that also say how a piece is cut ("off-shoulder", "high waist", "ankle
/// boots") are left out.
const FEET: u8 = 1;
pub(super) const LEGS: u8 = 1 << 1;
pub(super) const TORSO: u8 = 1 << 2;
pub(super) const ARMS: u8 = 1 << 3;
const HANDS: u8 = 1 << 4;
const HEAD: u8 = 1 << 5;
const AREAS: &[(u8, &str)] = &[
    (FEET, "feet foot"),
    (LEGS, "leg lower hip butt"),
    (TORSO, "torso upper chest breast boob belly"),
    (ARMS, "arm forearm"),
    (HANDS, "hand finger"),
    (HEAD, "head ear"),
];
/// What a piece covers; one on no list may cover anything.
pub(super) const COVERS: &[(u8, &str)] = &[
    (
        TORSO | ARMS,
        "top tee tshirt tank tanktop shirt blouse sweater sweatshirt jumper pullover turtleneck hoodie cardigan jacket blazer bomber \
         vest waistcoat bolero shrug camisole cami bra bralette corset bustier bodice harness",
    ),
    (
        LEGS,
        "skirt sarong miniskirt shorts hotpants pants trousers jeans jogger sweatpant capris culottes legging jegging bottom panty brief \
         thong gstring trunks",
    ),
    (LEGS | FEET, "stocking tights pantyhose hose fishnet sock legwarmer"),
    (
        TORSO | ARMS | LEGS,
        "dress gown coat parka robe bathrobe kimono yukata tunic romper playsuit jumpsuit overalls onesie bodysuit catsuit leotard \
         swimsuit swimwear bikini lingerie nightgown babydoll negligee chemise pajamas pyjamas",
    ),
    (HANDS | ARMS, "glove mitten"),
    (ARMS | HANDS, "sleeve"),
    (HEAD, "hat cap beret beanie helmet hood hair hairstyle wig mask balaclava veil"),
];
/// Two ways of making a thing that shut each other out.
const OPPOSITES: &[[&str; 2]] = &[
    ["long", "short"],
    ["high", "low"],
    ["open", "closed"],
    ["big", "small"],
    ["thick", "thin"],
    ["loose", "tight"],
    ["wide", "narrow"],
];
/// "Lingerie" names a bra and a panty.
const LINGERIE: &[&str] = &["bra", "panty"];

/// Words whose singular is not the word without its "s": a pair of pants,
/// or one whose singular is another word ("a short dress").
const SINGULARS: &[(&str, &str)] = &[
    ("tights", "tights"),
    ("shorts", "shorts"),
    ("hotpants", "hotpants"),
    ("pants", "pants"),
    ("trousers", "trousers"),
    ("jeans", "jeans"),
    ("capris", "capris"),
    ("culottes", "culottes"),
    ("overalls", "overalls"),
    ("pajamas", "pajamas"),
    ("pyjamas", "pyjamas"),
    ("trunks", "trunks"),
    ("glasses", "glasses"),
    ("goggles", "goggles"),
    ("sunglasses", "sunglasses"),
    ("eyeglasses", "eyeglasses"),
    ("undies", "undies"),
    ("boxers", "boxers"),
    ("nylons", "nylons"),
    ("shades", "shades"),
    ("flats", "flats"),
    ("pumps", "pumps"),
    ("flops", "flops"),
    ("wedges", "wedges"),
    ("laces", "laces"),
    ("petals", "petals"),
    ("trainers", "trainers"),
    ("pastie", "pastie"),
    ("pasties", "pastie"),
    ("panties", "panty"),
    ("sweatpants", "sweatpant"),
    ("joggers", "jogger"),
    ("teeth", "teeth"),
    ("pouches", "pouch"),
    ("watches", "watch"),
    ("patches", "patch"),
    ("lashes", "lash"),
    ("eyelashes", "eyelash"),
    ("brooches", "brooch"),
    ("clutches", "clutch"),
    ("dresses", "dress"),
    ("headdresses", "headdress"),
    ("brushes", "brush"),
    ("blushes", "blush"),
    ("glosses", "gloss"),
    ("scarves", "scarf"),
    ("knives", "knife"),
    ("axes", "axe"),
];

const PIECE: u32 = 1;
const FOOT: u32 = 1 << 1;
const FACE: u32 = 1 << 2;
const TINT: u32 = 1 << 3;
const COLOUR: u32 = 1 << 4;
const SHADE: u32 = 1 << 5;
const TONE: u32 = 1 << 6;
const MANNER: u32 = 1 << 7;
const NO_WORD: u32 = 1 << 8;
const WHOLE_THING: u32 = 1 << 9;
const ACCESSORY: u32 = 1 << 10;
const BOTH: u32 = 1 << 11;
const TRIM: u32 = 1 << 12;
const HAIR: u32 = 1 << 13;
const LASH: u32 = 1 << 14;
const HUE: u32 = 1 << 15;
const CUT: u32 = 1 << 16;
const ANYONE: u32 = 1 << 17;

/// Every listed word in the singular with what it is, and as the lists
/// write it.
static WORDS: LazyLock<HashMap<&'static str, u32>> = LazyLock::new(|| {
    let mut out: HashMap<&'static str, u32> = HashMap::new();
    for (list, flag) in [
        (PIECES, PIECE),
        (FOOTWEAR, FOOT),
        (MAKEUP, FACE),
        (TINTS, TINT),
        (COLOURS, COLOUR),
        (SHADES, SHADE),
        (TONES, TONE),
        (MANNERS, MANNER),
        (NOISE, NO_WORD),
        (ACCESSORIES, ACCESSORY),
        (EITHER, BOTH),
        (TRIMS, TRIM),
        (HAIRS, HAIR),
        ("lash eyelash", LASH),
        (HUES, HUE),
        (CUTS, CUT),
        (AVATARS, CUT | ANYONE),
    ] {
        for word in list.split_whitespace() {
            *out.entry(singular(word)).or_default() |= flag;
        }
    }
    for word in WHOLE {
        *out.entry(word).or_default() |= WHOLE_THING;
    }
    // "full" and "complete" name no piece by themselves
    for word in ["full", "complete"] {
        out.entry(word).and_modify(|flags| *flags &= !PIECE);
    }
    out
});

/// A lower-case word without its plural s: "boots" is "boot", "dress" stays.
fn singular(word: &str) -> &str {
    // no plural of the list ends in another letter
    if !word.ends_with('s') {
        return word;
    }
    if let Some((_, one)) = SINGULARS.iter().find(|(many, _)| *many == word) {
        return one;
    }
    match word.strip_suffix('s') {
        Some(one) if one.len() > 2 && !one.ends_with('s') => one,
        _ => word,
    }
}

/// A word as names are compared: the lower-case word in the singular.
pub fn key(lower: &str) -> &str {
    singular(lower)
}

/// The listed words long enough to be found inside another (`glued`), by
/// their first and by their last two letters, the longest first.
type Ends = HashMap<[u8; 2], Vec<(&'static str, u32)>>;

static ENDS: LazyLock<(Ends, Ends)> = LazyLock::new(|| {
    let (mut heads, mut tails) = (Ends::new(), Ends::new());
    for (word, flags) in WORDS.iter().filter(|(w, _)| w.len() >= PART_OF_WORD) {
        if let ([a, b, ..], [.., y, z]) = (word.as_bytes(), word.as_bytes()) {
            heads.entry([*a, *b]).or_default().push((word, *flags));
            tails.entry([*y, *z]).or_default().push((word, *flags));
        }
    }
    for list in heads.values_mut().chain(tails.values_mut()) {
        list.sort_unstable_by_key(|(word, _)| (std::cmp::Reverse(word.len()), *word));
    }
    (heads, tails)
});

/// The longest listed word with `flag` a longer word begins or ends with.
fn glued(key: &str, flag: u32, begins: bool) -> Option<&'static str> {
    let bytes = key.as_bytes();
    let ([a, b, ..], [.., y, z]) = (bytes, bytes) else {
        return None;
    };
    let longest = |ends: &Ends, at: [u8; 2], fits: fn(&str, &str) -> bool| {
        let own = |(word, flags): &&(&'static str, u32)| flags & flag != 0 && word.len() < key.len() && fits(key, word);
        ends.get(&at)?.iter().find(own).map(|(word, _)| *word)
    };
    let (heads, tails) = &*ENDS;
    let head = if begins {
        longest(heads, [*a, *b], |key, word| key.starts_with(word))
    } else {
        None
    };
    let tail = longest(tails, [*y, *z], |key, word| key.ends_with(word));
    match (head, tail) {
        (Some(head), Some(tail)) if tail.len() > head.len() => Some(tail),
        (head, tail) => head.or(tail),
    }
}

/// What one word is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// As names are compared (`key`).
    pub key: String,
    /// The piece it names, as the list writes it: "boot" for "Ankleboots".
    pub piece: Option<&'static str>,
    flags: u32,
}

impl Word {
    pub fn read(lower: &str) -> Self {
        let key = key(lower);
        let mut flags = 0;
        let mut piece = None;
        if let Some((word, own)) = WORDS.get_key_value(key) {
            flags = *own;
            piece = (own & PIECE != 0).then_some(*word);
        }
        if piece.is_none() && flags == 0 && !NO_PIECES.contains(&key) && key.is_ascii() {
            piece = glued(key, PIECE, true).or_else(|| {
                let end = PIECE_ENDS.iter().find(|end| key.len() > end.len() + 2 && key.ends_with(**end));
                end.copied()
            });
            if let Some(own) = piece.and_then(|word| WORDS.get(word)) {
                flags = *own;
            } else if glued(key, COLOUR, false).is_some() {
                flags = COLOUR;
            }
        }
        Self {
            key: key.to_string(),
            piece,
            flags,
        }
    }

    fn is(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    /// A shoe, a boot, a sandal.
    pub fn footwear(&self) -> bool {
        self.is(FOOT)
    }

    pub fn makeup(&self) -> bool {
        self.is(FACE)
    }

    /// Behind a garment only how it looks (`TINTS`).
    pub fn tint(&self) -> bool {
        self.is(TINT)
    }

    pub fn colour(&self) -> bool {
        self.is(COLOUR)
    }

    /// A shade only beside other colours (`SHADES`).
    pub fn shade(&self) -> bool {
        self.is(SHADE)
    }

    /// A colour, or a word that is one among colours (`HUES`).
    pub fn hue(&self) -> bool {
        self.is(COLOUR | SHADE | HUE)
    }

    /// It says that a thing is for no mesh body ("Classic", "System").
    pub fn for_anyone(&self) -> bool {
        self.is(ANYONE)
    }

    /// How a thing is made, cut or worn (`MANNERS`, `CUTS`).
    pub fn cut(&self) -> bool {
        self.is(MANNER | CUT)
    }

    pub fn tone(&self) -> bool {
        self.is(TONE)
    }

    pub fn manner(&self) -> bool {
        self.is(MANNER)
    }

    /// Tells nothing about the product (`NOISE`), a number or a single
    /// letter neither.
    pub fn noise(&self) -> bool {
        self.is(NO_WORD)
    }

    /// A word for the whole product ("outfit", "set").
    pub fn whole(&self) -> bool {
        self.is(WHOLE_THING)
    }

    /// A piece's word written to others ("Skirtset2"), which tell more
    /// about the product than the piece does.
    pub fn glued(&self) -> bool {
        self.piece.is_some_and(|piece| piece != self.key)
    }

    pub fn accessory(&self) -> bool {
        self.is(ACCESSORY)
    }

    /// Clothing and accessory alike ("belt", "gloves").
    pub fn either(&self) -> bool {
        self.is(BOTH)
    }

    /// Often only a part of another piece ("sleeves", "bow").
    pub fn trim(&self) -> bool {
        self.is(TRIM)
    }

    pub fn hair(&self) -> bool {
        self.is(HAIR)
    }

    /// Lashes: "Top" and "Bottom" beside them are the two halves of a pair.
    pub fn lash(&self) -> bool {
        self.is(LASH)
    }

    /// A number, with the sign a maker wrote before it ("-15").
    pub fn number(&self) -> bool {
        let digits = self.key.trim_start_matches(['-', '+']);
        !digits.is_empty() && digits.len() <= 3 && digits.bytes().all(|b| b.is_ascii_digit())
    }

    /// Whether the word tells one product from another: no piece, colour,
    /// tone, number, single letter nor a word of `NOISE`.
    pub fn telling(&self) -> bool {
        // one letter says nothing, one kanji is a word
        let long = || self.key.chars().nth(1).is_some() || self.key.chars().any(|c| c >= '\u{2e80}');
        self.piece.is_none() && !self.is(COLOUR | TONE | NO_WORD | SHADE) && long() && !self.key.chars().all(|c| !c.is_alphabetic())
    }
}

/// Whether two pieces are one thing under two names ("shoes" and "heels").
pub fn alike(a: &str, b: &str) -> bool {
    a == b
        || ALIKE
            .iter()
            .any(|group| group.split(' ').any(|w| w == a) && group.split(' ').any(|w| w == b))
}

/// The pieces the pieces' words of a name mean: "lingerie" is a bra and a
/// panty, unless another word says which ("Lingerie Bra").
pub fn meant(pieces: impl Iterator<Item = &'static str>) -> BTreeSet<&'static str> {
    let mut all: BTreeSet<&'static str> = pieces.collect();
    if all.remove("lingerie") && !all.iter().any(|p| LINGERIE.iter().any(|own| alike(own, p))) {
        all.extend(LINGERIE);
    }
    all
}

/// The parts of the body a word names ("feet", "upper"), 0 for none.
pub fn area(key: &str) -> u8 {
    let named = AREAS.iter().filter(|(_, words)| words.split(' ').any(|w| w == key));
    named.fold(0, |all, (area, _)| all | area)
}

/// Whether a word is a piece that covers the body or the legs ("jacket",
/// "jeans"): what comes in a box, where a ring or a hat may be sold with one
/// to hold.
pub fn clothes(word: &str) -> bool {
    let piece = Word::read(word).piece;
    piece.is_some_and(|piece| {
        let of = |(areas, words): &&(u8, &str)| areas & (TORSO | LEGS) != 0 && words.split_whitespace().any(|w| w == piece);
        COVERS.iter().any(|entry| of(&entry))
    })
}

/// The parts of the body the pieces cover; all of them when one is not
/// known to cover only some.
pub fn covers<'a>(pieces: impl Iterator<Item = &'a str>) -> u8 {
    let one = |piece: &str| {
        let worn = COVERS.iter().find(|(_, words)| words.split_whitespace().any(|w| w == piece));
        worn.map(|(areas, _)| *areas)
            .or_else(|| Word::read(piece).footwear().then_some(FEET))
    };
    pieces
        .map(one)
        .try_fold(0, |all, own| own.map(|own| all | own))
        .filter(|all| *all != 0)
        .unwrap_or(u8::MAX)
}

/// Whether the parts `hidden` are all of `covered`: bare arms need no alpha
/// of their own.
pub fn hides(hidden: u8, covered: u8) -> bool {
    let needed = if covered & !ARMS == 0 { covered } else { covered & !ARMS };
    needed & !hidden == 0
}

/// Whether one name says a way of making the thing that shuts out what the
/// other says ("Long" and "Short").
pub fn opposed(one: impl Fn(&str) -> bool, other: impl Fn(&str) -> bool) -> bool {
    let apart = |a: &str, b: &str| one(a) && !one(b) && other(b) && !other(a);
    OPPOSITES.iter().any(|[a, b]| apart(a, b) || apart(b, a))
}

/// A folder as Second Life names a new one, in the languages of its viewers.
const NEW_FOLDERS: &[&str] = &[
    "new folder",
    "neuer ordner",
    "nouveau dossier",
    "nueva carpeta",
    "nuova cartella",
    "nova pasta",
    "новая папка",
    "yeni klasör",
    "nowy folder",
    "新しいフォルダ",
    "新しいフォルダー",
    "新規フォルダ",
    "新文件夹",
];

/// Whether a folder still has the name it was made with ("New Folder"),
/// which says nothing about what it holds.
pub fn new_folder(name: &str) -> bool {
    NEW_FOLDERS.contains(&name.trim().to_lowercase().as_str())
}

/// Words that only join others: they tell no two names apart.
const JOINERS: &[&str] = &["a", "an", "and", "by", "for", "of", "on", "the", "to"];

/// Labels of a value that say what the value measures ("Size 2", "Style
/// A"). Any other word before one is the product's own ("Kira 2").
const MEASURES: &[&str] = &[
    "area", "back", "belly", "boob", "boobie", "breast", "bulge", "bust", "butt", "chest", "ears", "feet", "fit", "foot", "head", "heel",
    "height", "hip", "layer", "length", "look", "opacity", "option", "shape", "size", "strength", "style", "thigh", "type", "version",
    "waist",
];

/// Where a word of a name comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// The product's own words.
    Name,
    /// The store's name at the front.
    Store,
    /// A value of the reading, by its place there.
    Value(usize),
    /// The extra's word ("Bangs").
    Extra,
}

/// One word of a name as the cards compare it.
#[derive(Clone, Debug)]
pub struct Term {
    pub word: Word,
    /// As the maker wrote it.
    pub text: String,
    pub from: From,
    /// What parts it from the word before: a sign that joins two words
    /// ("T-Shirt", "Lace & Bow", "D.Rose"), a space otherwise.
    pub gap: char,
    /// A separator or a bracket stands before it.
    pub hard: bool,
    /// The "A" of "Pack A" or "Freckles A - Light": it counts, and is no
    /// article.
    letter: bool,
    /// It names a pack: "Dark Pack", "Pack A".
    pub pack: bool,
}

impl Term {
    pub fn key(&self) -> &str {
        &self.word.key
    }

    /// "and", "the": nothing two names are compared by.
    pub fn joins(&self) -> bool {
        !self.letter && JOINERS.contains(&self.key())
    }

    /// One of the name's own words, not a value nor an extra's.
    pub fn own(&self) -> bool {
        matches!(self.from, From::Name | From::Store)
    }
}

/// A name taken apart for the grouping, beside its `Reading`.
#[derive(Clone, Debug, Default)]
pub struct Said {
    /// The whole name as copies of one item share it: lower case, without
    /// the signs around the words and without packaging ("(add me)"); packs,
    /// releases and a sign before a number ("-15") stay.
    pub name: String,
    pub terms: Vec<Term>,
    /// Says "outfit", "set", "suit", "full": the whole product.
    pub whole: bool,
    /// Says "all" or a word of `whole`.
    pub everything: bool,
}

impl Said {
    pub fn of(name: &str, reading: &Reading) -> Self {
        let mut taker = Taker::new(name);
        let store = reading.store_words();
        for (at, tok) in reading.tokens.iter().enumerate() {
            match tok {
                Tok::Word(w) => {
                    let from = if store.get(at).is_some_and(|s| s == w) {
                        From::Store
                    } else {
                        From::Name
                    };
                    taker.take(w, from);
                }
                Tok::Value(v) => {
                    let Some(value) = reading.values.get(*v) else {
                        continue;
                    };
                    // a makeup's colour is found from the words of all its
                    // versions; a label that measures nothing is a name
                    let colour = value.key == Key::Colour;
                    let named = value.form == Form::LabelFirst && !value.words.iter().any(|w| MEASURES.contains(&key(w)));
                    for (n, w) in value.words.iter().enumerate() {
                        let from = if colour || (named && n == 0) { From::Name } else { From::Value(*v) };
                        taker.take(w, from);
                    }
                }
                Tok::Extra => {
                    for w in reading.extra.iter().flat_map(|e| &e.words) {
                        taker.take(w, From::Extra);
                    }
                }
            }
        }
        // an article stands before its word
        for at in 0..taker.terms.len() {
            let last = taker.terms.get(at + 1).is_none_or(|next| next.hard);
            if let Some(t) = taker.terms.get_mut(at).filter(|t| last && t.text == "A" && at > 0) {
                t.letter = true;
                t.word.flags &= !NO_WORD;
            }
        }
        let (mut whole, mut everything) = (false, false);
        for w in name.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2) {
            let one = w.strip_suffix(['s', 'S']).unwrap_or(w);
            whole |= WHOLE.iter().any(|word| word.eq_ignore_ascii_case(one));
            everything |= EVERYTHING.iter().any(|word| word.eq_ignore_ascii_case(one));
        }
        Self {
            name: copy_name(&taker.chars),
            terms: taker.terms,
            whole,
            everything,
        }
    }

    /// The words that tell this product from others, in the singular.
    pub fn telling(&self) -> impl Iterator<Item = &str> {
        self.terms
            .iter()
            .filter(|t| t.from == From::Name && t.word.telling())
            .map(Term::key)
    }

    /// Whether the name says what the thing is: a piece or a telling word.
    pub fn names_it(&self) -> bool {
        self.terms
            .iter()
            .any(|t| !matches!(t.from, From::Value(_) | From::Store) && (t.word.piece.is_some() || t.word.telling()))
    }
}

/// Finds the words of a reading again in the name they were read from.
struct Taker {
    chars: Vec<char>,
    /// Behind the last word found.
    at: usize,
    terms: Vec<Term>,
}

impl Taker {
    fn new(name: &str) -> Self {
        Self {
            chars: name.chars().collect(),
            at: 0,
            terms: Vec::with_capacity(8),
        }
    }

    fn take(&mut self, lower: &str, from: From) {
        if !lower.chars().any(char::is_alphanumeric) {
            return;
        }
        let found = self.find(lower);
        let (text, gap, hard) = match found {
            Some((start, end)) => {
                let between = &self.chars[self.at.min(start)..start];
                let (gap, hard) = gap_of(between, self.terms.is_empty());
                self.at = end;
                (self.chars[start..end].iter().collect(), gap, hard)
            }
            None => (lower.to_string(), ' ', false),
        };
        let mut word = Word::read(lower);
        let pack = found.is_some_and(|(start, end)| self.by_pack(start, end, &word));
        // "[-15]" beside "[15]"
        if let Some((start, _)) = found
            && word.number()
            && let Some(sign @ ('-' | '+')) = start.checked_sub(1).and_then(|p| self.chars.get(p))
            && start
                .checked_sub(2)
                .and_then(|p| self.chars.get(p))
                .is_none_or(|c| "([{".contains(*c))
        {
            word.key.insert(0, *sign);
            let text = format!("{sign}{text}");
            self.terms.push(Term {
                word,
                text,
                from,
                gap: ' ',
                hard,
                letter: false,
                pack,
            });
            return;
        }
        self.terms.push(Term {
            word,
            text,
            from,
            gap,
            hard,
            letter: false,
            pack,
        });
    }

    /// Whether the word between `start` and `end` names a pack.
    fn by_pack(&self, start: usize, end: usize, word: &Word) -> bool {
        let is_pack = |w: String| w == "pack" || w == "packs";
        let next = self.chars.get(end..).unwrap_or_default();
        if next.first().is_some_and(|c| *c == ' ') {
            let behind = next.iter().skip(1).take_while(|c| c.is_alphanumeric());
            if is_pack(behind.flat_map(|c| c.to_lowercase()).collect()) {
                return true;
            }
        }
        let counts = word.number() || word.key.chars().nth(1).is_none();
        let before = self.chars.get(..start).unwrap_or_default();
        counts && before.last().is_some_and(|c| *c == ' ') && {
            let back = before.iter().rev().skip(1).take_while(|c| c.is_alphanumeric());
            let mut chars: Vec<char> = back.copied().collect();
            chars.reverse();
            is_pack(chars.into_iter().flat_map(char::to_lowercase).collect())
        }
    }

    /// The next place of a word, behind the last one found; signs inside it
    /// ("Non-Rigged" for "nonrigged") are passed over.
    fn find(&self, lower: &str) -> Option<(usize, usize)> {
        let wanted = lower.chars().filter(|c| c.is_alphanumeric());
        (self.at..self.chars.len()).find_map(|start| {
            let c = self.chars[start];
            let begins = c.is_alphanumeric() && (start == 0 || !self.chars[start - 1].is_alphanumeric());
            if !begins {
                return None;
            }
            let mut at = start;
            for w in wanted.clone() {
                while self.chars.get(at).is_some_and(|c| !c.is_alphanumeric()) {
                    at += 1;
                }
                if !self.chars.get(at)?.to_lowercase().eq(std::iter::once(w)) {
                    return None;
                }
                at += 1;
            }
            Some((start, at))
        })
    }
}

/// What stands between two words: the sign that joins them, and whether it
/// parts them (a bracket, " - ", "/").
fn gap_of(between: &[char], first: bool) -> (char, bool) {
    if first {
        return (' ', false);
    }
    let spaced = between.iter().any(|c| c.is_whitespace());
    let hard = between
        .iter()
        .any(|c| "()[]{}<>|~•*:;,_".contains(*c) || (spaced && "-–—/".contains(*c)));
    let sign = between.iter().copied().find(|c| "&+/-".contains(*c));
    let gap = sign.or_else(|| (between == ['.']).then_some('.')).filter(|_| !hard).unwrap_or(' ');
    (gap, hard)
}

/// The words of a whole name as written, each with the signs that belong to
/// it: "Boobs+", "-15", "1.21".
pub fn units(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_alphanumeric() {
            i += 1;
            continue;
        }
        let mut start = i;
        let sign = start.checked_sub(1).and_then(at).is_some_and(|c| matches!(c, '-' | '+'));
        if sign && chars[i].is_ascii_digit() && start.checked_sub(2).and_then(at).is_none_or(|c| !c.is_alphanumeric()) {
            start -= 1;
        }
        while at(i).is_some_and(|c| {
            let inner = at(i + 1).is_some_and(char::is_alphanumeric);
            c.is_alphanumeric() || (inner && (c == '\'' || (c == '.' && chars[i - 1].is_ascii_digit())))
        }) {
            i += 1;
        }
        while at(i).is_some_and(|c| matches!(c, '-' | '+')) && !at(i + 1).is_some_and(char::is_alphanumeric) {
            i += 1;
        }
        out.push(chars[start..i].iter().collect());
    }
    out
}

/// Words of packaging: a part of a name that has only these says nothing.
const PACKAGING: &[&str] = &["add", "me", "wear", "worn", "unpacked", "unpack", "rez", "to", "copy"];

/// See `Said::name`.
fn copy_name(chars: &[char]) -> String {
    let mut out = String::with_capacity(chars.len());
    // where the part being read begins, and whether it says anything
    let (mut from, mut says) = (0, false);
    let begin = |out: &mut String| {
        if !out.is_empty() {
            out.push(' ');
        }
        out.len()
    };
    let flush = |out: &mut String, from: &mut usize, says: &mut bool| {
        if !*says {
            out.truncate(*from);
        }
        (*from, *says) = (out.len(), false);
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_alphanumeric() {
            let start = i;
            while chars.get(i).is_some_and(|c| c.is_alphanumeric())
                || (chars.get(i) == Some(&'.') && chars[i - 1].is_ascii_digit() && chars.get(i + 1).is_some_and(char::is_ascii_digit))
            {
                i += 1;
            }
            let word = begin(&mut out);
            out.extend(chars[start..i].iter().flat_map(|c| c.to_lowercase()));
            says |= !PACKAGING.contains(&&out[word..]);
            continue;
        }
        let before = i.checked_sub(1).and_then(|p| chars.get(p));
        let after = chars.get(i + 1);
        match c {
            '(' | '[' | '{' | ')' | ']' | '}' | '|' | '~' => flush(&mut out, &mut from, &mut says),
            '+' => {
                begin(&mut out);
                out.push('+');
                // "(+)", not "( + HUD)"
                says |= before.is_some_and(|c| "([{/+".contains(*c)) && after.is_none_or(|c| ")]}/+".contains(*c));
            }
            '-' => {
                let spaced = before.is_none_or(|c| c.is_whitespace());
                let signs = before.is_some_and(|c| "([{/-".contains(*c));
                if spaced && after.is_some_and(|c| c.is_whitespace()) {
                    flush(&mut out, &mut from, &mut says);
                } else if signs || after.is_none_or(|c| ")]}/-".contains(*c)) {
                    begin(&mut out);
                    out.push('-');
                    says = true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    flush(&mut out, &mut from, &mut says);
    out
}

/// Whether a name speaks of lashes, whose "top" and "bottom" are the
/// eyelids', no clothes.
pub fn lashes(name: &str) -> bool {
    name.split(|c: char| !c.is_alphanumeric())
        .any(|w| matches!(key(&w.to_lowercase()), "lash" | "eyelash"))
}

/// Whether the words of an object's name say that it is a box or a pack of
/// the product; a "Fatpack" is on the pieces too.
pub(super) fn to_unpack(name: &str, words: &[String]) -> bool {
    words.iter().any(|w| {
        matches!(
            w.as_str(),
            "unpack" | "unpackme" | "unpacker" | "unpackers" | "unpacking" | "megapack"
        )
    }) || words
        .windows(2)
        .any(|w| matches!(w[0].as_str(), "basic" | "blogger" | "mega") && w[1] == "pack")
        || super::unpack::called_box(name)
}

/// Whether an item is the maker's demo, by its whole name: "demo" or
/// "demos" as a word of its own ("Vela Dress_DEMO", "DEMO2") or joined to
/// another by its capitals ("VelaDressDEMO", "DemoDress"), unless the name
/// says it is none ("no demo"). Never inside another word ("Demon").
pub fn demo(name: &str) -> bool {
    let mut before = String::new();
    for word in name.split(|c: char| !c.is_alphanumeric()) {
        let word = word.trim_matches(|c: char| c.is_ascii_digit());
        if word.is_empty() {
            continue;
        }
        let lower = word.to_lowercase();
        if matches!(lower.as_str(), "demo" | "demos") {
            if !matches!(before.as_str(), "no" | "not" | "non" | "without") {
                return true;
            }
        } else {
            let behind = ["Demo", "DEMO"].iter().find_map(|demo| word.strip_suffix(demo));
            let ahead = word.strip_prefix("Demo");
            if behind.is_some_and(|start| start.ends_with(char::is_lowercase))
                || ahead.is_some_and(|end| end.starts_with(char::is_uppercase))
            {
                return true;
            }
        }
        before = lower;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_a_piece_a_colour_or_neither() {
        let piece = |w: &str| Word::read(w).piece;
        assert_eq!(piece("boots"), Some("boot"));
        assert_eq!(piece("ankleboots"), Some("boot"));
        assert_eq!(piece("panties"), Some("panty"));
        assert_eq!(piece("shorts"), Some("shorts"));
        assert_eq!(piece("short"), None, "a length");
        assert_eq!(piece("hardhat"), Some("hat"));
        assert_eq!(piece("strapless"), None);
        assert_eq!(piece("velvet"), None);
        assert!(Word::read("darkgreen").colour());
        assert!(!Word::read("greenhouse").colour());
        assert!(Word::read("velvet").telling());
        for word in ["boots", "red", "dark", "fatpack", "12", "-15", "b", "gift"] {
            assert!(!Word::read(word).telling(), "{word}");
        }
        assert!(Word::read("-15").number() && Word::read("007").number());
        assert!(!Word::read("2025").number(), "a year");
    }

    #[test]
    fn copies_have_one_name_but_for_its_packaging() {
        let name = |text: &str| copy_name(&text.chars().collect::<Vec<_>>());
        assert_eq!(name("Juna Hair (add me)"), name("Juna - Hair"));
        assert_ne!(name("Juna Hair (+)"), name("Juna Hair"), "a sign alone says something");
        assert_ne!(name("Juna Hair (-)"), name("Juna Hair (+)"));
        assert_eq!(name("Juna Hair (+ add me)"), name("Juna Hair"));
    }

    #[test]
    fn pieces_under_two_names_and_new_folders() {
        assert!(alike("shoe", "heel") && alike("top", "top") && !alike("top", "skirt"));
        let meant = |words: &[&'static str]| super::meant(words.iter().copied()).into_iter().collect::<Vec<_>>();
        assert_eq!(meant(&["lingerie"]), ["bra", "panty"]);
        assert_eq!(meant(&["lingerie", "panty"]), ["panty"]);
        assert_eq!(meant(&["lingerie", "top"]), ["bra", "panty", "top"]);
        assert!(new_folder("New Folder") && new_folder(" Neuer Ordner ") && !new_folder("New Shoes"));
    }

    #[test]
    fn a_demo_says_so_as_a_word_of_its_own() {
        for name in [
            "Vela Dress_DEMO",
            "DEMO: Vela Dress",
            "[Demo] Vela Dress",
            "Vela Boots Demos",
            "VelaDressDEMO",
            "DemoDress Vela",
            "Vela Dress DEMO2",
        ] {
            assert!(demo(name), "{name}");
        }
        for name in [
            "Demon Horns",
            "Vela Democracy Tee",
            "tulaDEMONix Tattoo",
            "DEMONS Tee",
            "Vela Dress (no demo)",
            "Mademoiselle Hat",
        ] {
            assert!(!demo(name), "{name}");
        }
    }
}
