//! The words the furniture guess (`furniture`) reads names by: what sounds
//! like something to wear, like furniture, a machine or a vehicle, like a
//! tool of a builder, or like a part of a build. Aurora's own.
//!
//! Many words say both. A "Hand Mirror" is no hand, and a "Hand" alone is
//! worn. So the words come in four lists, and a word stands in one only:
//! - strong words of wearables ("dress", "glove"): the name is one, whatever
//!   else it says ("Garden Heels");
//! - weak words of wearables ("top", "hand", "ring"): they speak for it,
//!   but not against a hard furniture word, nor in a folder of decoration;
//! - hard furniture words ("mirror", "shelf");
//! - soft furniture words ("garden", "arcade"), the names of colours and
//!   styles too: any wearable word beats them.
//!
//! English first, then a few German and French words, languages many
//! residents name their things in. Only whole words count ("Comfortable" is
//! no table), lower case, singular or plural.

use super::fit;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Something to wear whatever stands beside it; a body's brand counts too
/// (`fit::brands_in`).
const STRONG_WORDS: &str = "\
    akeruka amulet anklet antler applier armband babydoll backpack bangle bangs beanie belt bikini bindi blazer \
    blindfold blouse bluse blush bodychain bodysuit bolero bom boot bootie bowtie bra bracelet braid bralette briefs \
    brille brooch brow bun bustier cape cardigan catsuit catwa choker cloak clogs clutch coat collar corset costume \
    crown cuff culottes cutoff dress ear earmuff earring elbowpad epaulette eye eyebrow eyeglasses eyelash eyeliner \
    eyeshadow fitmesh fitted flops freckle frisur garter genus glasses glove goggle gown gürtel haare hair hairbase \
    hairstyle halskette halter handbag handheld handschuhe hardhat harness hat headband headphone headpiece headset \
    heel held helmet hemd hold holdable hood hoodie horn hose hut intimate jacke jacket jeans jockstrap jumper \
    jumpsuit kette keychain kimono kleid kneepad knickers lash lashes leggings legwarmer lelutka leotard lingerie \
    lipliner lipstick loafer mantel mask monocle moustache mütze nail necklace negligee nightgown ohrring outfit \
    override overrider panties pants panty pantyhose parka pendant piercing pigtail poncho ponytail pouch pullover \
    pump purse rigged robe romper sandal sarong scarf schuh schuhe shawl shirt shoe shorts shrug skin skirt sleeve \
    slipper sneaker sock socken stiefel stocking stomper strümpfe sunglasses sweater swimsuit swimwear tail talisman \
    tanktop tasche tattoo tee teeth thigh thong tiara tights tophat trousers tshirt tutu underwear undies vest visor \
    wearable wig wing wristwatch yukata";

/// Something to wear unless a hard furniture word or a folder of decoration
/// says otherwise.
const WEAK_WORDS: &str = "\
    ao arm attach axe bag bento blunt body boob bow boxers breast buckle cap carry cigar cigarette cock companion \
    dagger dildo feet female fishnet foot gun halo hand head holster hook hud katana knife leg liner makeup male \
    mustache pasties penis phone pin pistol plush plushie resize resizer rifle ring shade shape short spellbook staff \
    strap suit sword tie tongue top trunks unisex unrigged vagina veil wand watch weapon wear";

/// Two words that are a weak one together.
const WEAK_PAIRS: &[(&str, &str)] = &[
    ("back", "pack"),
    ("elbow", "pad"),
    ("eye", "brow"),
    ("eye", "liner"),
    ("hair", "base"),
    ("knee", "pad"),
    ("shoulder", "pad"),
    ("strap", "on"),
];

/// Ends of a joined word that still read like something to wear:
/// "swimwear", "miniskirt", "Lederjacke", "Sonnenbrille". Never "hair",
/// which ends "armchair", nor "top", which ends "desktop".
const WEARABLE_ENDS: &[&str] = &[
    "shirt", "skirt", "dress", "pants", "jacket", "coat", "boots", "shoes", "suit", "wear", "hose", "jacke", "kleid", "kette", "schuhe",
    "brille", "tasche",
];
/// Words that end like that and are no garment.
const NOT_ENDS: &[&str] = &[
    "lawsuit",
    "address",
    "readdress",
    "swear",
    "forswear",
    "those",
    "whose",
    "chose",
    "occupant",
    "participant",
    "plakette",
    "etikette",
];

/// Furniture, decoration, buildings, vehicles, machines and what builders
/// need: no weak word of a wearable stands against them.
const HARD_WORDS: &str = "\
    aquarium arcademachine arch armchair backdrop balcony barge bathroom bathtub bbq beanbag bed bedroom bench bett \
    bike billboard birdcage board boardwalk boat bonfire bookcase bookshelf bookstack bookstand booth boulder boxwood \
    building bunk cabin cabinet cacti cactus camper campfire canapé candelabra candle candlestick car carpet cartridge \
    catalog cattail cauldron chair chaise chandelier chassis cliff clock closet clutter column conifer console corpse \
    cottage couch cradle crib cupboard curtain cushion daybed deko dekoration desk dinghy dining dock dollhouse door \
    drawer dresser driftwood dropbox easel emitter engine fauteuil fence firepit fireplace floor fountain fridge furni \
    furniture gametable gate gazebo gearbox gramophone grass grill grotto hammock haus heater hedge hideaway hideout \
    house hoverbike installer jukebox kamin kiosk kissen kitchen kommode ladder lamp lampe landscape landscaping \
    lantern leaderboard lectern livingroom loveseat machine megaprim meuble mirror motor motorcycle möbel nightstand \
    ottoman oven painting particle patio pergola pflanze phonograph piano pillar pillow plante planter plaque \
    playground playset podium pond pool poseball posestand poster pouf prim radiator regal rezzable rezzer rezzor roof \
    room rug schrank sconce scoreboard sculpture sessel shack shed shelf shelves ship shower shrub sideboard signboard \
    sink skybox skydome sofa speeder spiegel stair staircase statue stool stove stuhl table tapestry tapis television \
    tent teppich terminal terrace terrain terrarium tisch toilet trail tree trellis truck tub tv updater vase vehicle \
    vendor vine vorhang wagon wall waterfall window yacht";

/// Furniture words that name styles, colours and shops of clothes too.
const SOFT_WORDS: &str = "\
    arcade bush counter deco decor decoration decorative garden plant platform pose rez rezz wardrobe";

/// What stands before a "board" one rides or wears: "Skate Board".
const RIDDEN: &[&str] = &["skate", "surf", "snow", "hover", "body"];

/// Tools of builders and sellers: rezzed or worn once to set something up,
/// whatever they set up ("Head Updater" is no head).
const TOOL_WORDS: &[&str] = &[
    "devkit",
    "installer",
    "inviter",
    "joiner",
    "leaderboard",
    "rezzer",
    "scoreboard",
    "skybox",
    "updater",
];
const TOOL_PAIRS: &[(&str, &str)] = &[
    ("creator", "kit"),
    ("dev", "kit"),
    ("display", "board"),
    ("high", "score"),
    ("link", "helper"),
    ("rez", "to"),
    ("rezz", "to"),
    ("score", "board"),
    ("teams", "board"),
    ("update", "my"),
    ("winners", "board"),
];

/// What a build program or the viewer itself calls a new thing: a name of
/// nothing else is no product's.
const PART_WORDS: &[&str] = &[
    "background",
    "bg",
    "cube",
    "cylinder",
    "mesh",
    "object",
    "plane",
    "prim",
    "primitive",
    "prism",
    "slot",
    "sound",
    "sphere",
    "text",
    "texture",
    "torus",
    "tube",
    "untitled",
];

/// Names of folders for what stands on land, two of them as people misspell
/// them.
const DECOR_FOLDERS: &[&str] = &[
    "boat",
    "building",
    "car",
    "deco",
    "decor",
    "decoration",
    "decore",
    "funiture",
    "furni",
    "furniture",
    "garden",
    "landscape",
    "landscaping",
    "plant",
    "vehicle",
    "worldobject",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Strong,
    Weak,
    Hard,
    Soft,
}

const LISTS: [(&str, Kind); 4] = [
    (STRONG_WORDS, Kind::Strong),
    (WEAK_WORDS, Kind::Weak),
    (HARD_WORDS, Kind::Hard),
    (SOFT_WORDS, Kind::Soft),
];

static KINDS: LazyLock<HashMap<&'static str, Kind>> = LazyLock::new(|| {
    LISTS
        .into_iter()
        .flat_map(|(list, kind)| list.split_whitespace().map(move |word| (word, kind)))
        .collect()
});
static PARTS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| PART_WORDS.iter().copied().collect());

/// How much a name reads like something to wear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wearable {
    #[default]
    No,
    /// By an ordinary word only ("top", "hand").
    Weak,
    Strong,
}

/// What the words of a name say, read once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Says {
    pub wearable: Wearable,
    /// It has a hard furniture word, or the land impact a store writes in
    /// capitals ("Sofa LI 3").
    pub hard: bool,
    /// It has a soft furniture word.
    pub soft: bool,
    /// It is a tool ("Head Updater", "Link Helper").
    pub tool: bool,
    /// Every word is one a build program gives ("Object", "prim2-mesh").
    pub part: bool,
}

/// The words of a name, split on everything that is not a letter or a
/// digit like the rules' words (`tagging`), the digits around each dropped
/// ("Chair01" is "Chair", "2LI" is "LI").
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(|w| w.trim_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
}

/// A lower-case word and its singulars: "benches" is also "benche" and
/// "bench".
fn forms(word: &str) -> impl Iterator<Item = &str> {
    [Some(word), word.strip_suffix('s'), word.strip_suffix("es")].into_iter().flatten()
}

/// Whether a lower-case word is a joined one that ends like a garment. A
/// "pursuit" is none, not even joined to another word.
fn garment_end(word: &str) -> bool {
    !forms(word).any(|form| form.ends_with("pursuit") || NOT_ENDS.contains(&form))
        && forms(word).any(|form| WEARABLE_ENDS.iter().any(|end| form.len() > end.len() && form.ends_with(end)))
}

/// Whether two neighbouring words are one of `pairs`, the second in the
/// singular or the plural.
fn paired(words: &[String], pairs: &[(&str, &str)]) -> bool {
    words.windows(2).any(|two| {
        pairs
            .iter()
            .any(|(first, second)| two[0] == *first && forms(&two[1]).any(|form| form == *second))
    })
}

/// What an object's name or a folder's name says.
pub fn says(text: &str) -> Says {
    let mut out = Says::default();
    let mut lower: Vec<String> = Vec::new();
    let (mut strong, mut weak) = (false, false);
    for word in words(text) {
        out.hard |= word == "LI";
        let ridden = lower.last().is_some_and(|before| RIDDEN.contains(&before.as_str()));
        let word = word.to_lowercase();
        for form in forms(&word) {
            match KINDS.get(form) {
                Some(Kind::Strong) => strong = true,
                Some(Kind::Weak) => weak = true,
                Some(Kind::Hard) => out.hard |= !(ridden && form == "board"),
                Some(Kind::Soft) => out.soft = true,
                None => {}
            }
        }
        strong = strong || garment_end(&word);
        out.tool |= TOOL_WORDS.contains(&word.as_str());
        lower.push(word);
    }
    out.tool |= paired(&lower, TOOL_PAIRS);
    out.part = !lower.is_empty() && lower.iter().all(|word| forms(word).any(|form| PARTS.contains(form)));
    out.wearable = if strong || !fit::brands_in(text).is_empty() {
        Wearable::Strong
    } else if weak || paired(&lower, WEAK_PAIRS) {
        Wearable::Weak
    } else {
        Wearable::No
    };
    out
}

/// Whether a folder's name is one for decoration, furniture or vehicles
/// ("#decor", "World Objects") and says nothing of wearing: "Hair Deco" is a
/// folder of hair.
pub fn names_decor(folder: &str) -> bool {
    let lower: Vec<String> = words(folder).map(str::to_lowercase).collect();
    let decor = lower.iter().any(|word| forms(word).any(|form| DECOR_FOLDERS.contains(&form))) || paired(&lower, &[("world", "object")]);
    decor && says(folder).wearable == Wearable::No
}

#[cfg(test)]
mod tests {
    use super::*;

    fn furniture(name: &str) -> bool {
        let says = says(name);
        says.hard || says.soft
    }

    fn wearable(name: &str) -> Wearable {
        says(name).wearable
    }

    #[test]
    fn names_read_like_furniture_or_like_something_to_wear() {
        for name in ["Wooden Chairs", "Garden benches", "Sofa LI 3", "Couch 2LI", "Lampe01"] {
            assert!(furniture(name), "{name}");
        }
        assert!(!furniture("Comfortable Hoodie"), "whole words only");
        assert!(!furniture("Li Bun"), "land impact is written in capitals");
        assert_eq!(wearable("Lederjacke"), Wearable::Strong, "a joined word ending like a garment");
        for name in [
            "Swimwear Set",
            "Leggings LEG",
            "Lelutka Head",
            "Vela Hardhat - Plain",
            "Mina Bindis",
        ] {
            assert_eq!(wearable(name), Wearable::Strong, "{name}");
        }
        for name in ["Party HUD", "Skeleton Hand", "Ribbed Top", "Canvas Back Packs", "Lace Strap-On"] {
            assert_eq!(wearable(name), Wearable::Weak, "{name}");
        }
        assert_eq!(wearable("Armchair"), Wearable::No, "ends like hair, still a chair");
        for name in ["Desktop Computer", "Oak Chair", "Packs of Wolves"] {
            assert_eq!(wearable(name), Wearable::No, "{name}");
        }
    }

    #[test]
    fn some_words_only_end_like_a_garment() {
        for name in ["Neon Pursuit", "Nightpursuits", "Car Occupants", "Whose Address", "Etikette"] {
            assert_eq!(wearable(name), Wearable::No, "{name}");
        }
        for name in ["Neon Bunnysuit", "Velvet Headdress", "Fleece Sweatpants"] {
            assert_eq!(wearable(name), Wearable::Strong, "{name}");
        }
    }

    #[test]
    fn a_board_to_ride_is_no_board() {
        assert!(says("Notice Boards").hard);
        assert!(says("Winter Skate, Notice Board").hard);
        assert!(!says("Skate Board Deluxe").hard);
        assert!(!says("Surf Boards").hard);
    }

    #[test]
    fn tools_and_parts_are_told_by_their_names() {
        for name in [
            "Head Tool - Updater",
            "Update My Vela",
            "Vela Link Helper (rezz)",
            "Hex Top Winners Board",
            "Group Inviter",
        ] {
            assert!(says(name).tool, "{name}");
        }
        for name in ["Vela Head", "Skirt - rez me", "Up to Date Dress", "Kit Boots"] {
            assert!(!says(name).tool, "{name}");
        }
        for name in ["Object", "prim2-mesh", "bg7", "Textures", "Untitled Mesh 2"] {
            assert!(says(name).part, "{name}");
        }
        for name in ["Mesh Lace Harness", "BG Sling", "Object of Desire", "123", ""] {
            assert!(!says(name).part, "{name}");
        }
    }

    #[test]
    fn folders_of_decoration_are_told_by_their_names() {
        for name in [
            "#decor #garden",
            "Home Decor",
            "My Funiture",
            "World Objects",
            "worldobjects",
            "Boats & Cars",
        ] {
            assert!(names_decor(name), "{name}");
        }
        for name in [
            "Hair Deco",
            "Garden Dress [Legacy]",
            "Body Decor",
            "World Tour",
            "Objects",
            "Velvet Set",
        ] {
            assert!(!names_decor(name), "{name}");
        }
    }

    #[test]
    fn no_word_reads_both_ways() {
        let count: usize = LISTS.iter().map(|(list, _)| list.split_whitespace().count()).sum();
        let words: HashSet<&str> = LISTS.iter().flat_map(|(list, _)| list.split_whitespace()).collect();
        assert_eq!(words.len(), count, "each word stands in one list, once");
        let others = [WEARABLE_ENDS, NOT_ENDS, TOOL_WORDS, PART_WORDS, DECOR_FOLDERS, RIDDEN];
        let pairs = [WEAK_PAIRS, TOOL_PAIRS].into_iter().flatten().flat_map(|(a, b)| [*a, *b]);
        for word in words.into_iter().chain(others.into_iter().flatten().copied()).chain(pairs) {
            assert_eq!(word, word.to_lowercase(), "lower case");
        }
    }
}
