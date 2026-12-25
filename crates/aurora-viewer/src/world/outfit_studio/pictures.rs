//! The picture of a wearable item on the Studio's cards: the item's own
//! inventory picture, else a link's (LLViewerInventoryItem::getThumbnailUUID
//! reads the same two), else its product's: the picture of the folder it
//! came in, or the advert its merchant put beside it. A picture the user
//! took in the Studio, kept on this computer only
//! (`store::Store::pictures_dir`), comes before all of them; the app holds
//! those. Aurora's own: the reference viewers show an icon.
//!
//! A product's advert is looked for where merchants put it, nearest first:
//! the item's own folder, the folders inside it ("Ads", "Pics"), the
//! product folder above it, and that folder's other subfolders (the item
//! lies in "Maitreya", the advert beside it in the product folder or in
//! "Ads"). Away from its own folder a picture counts only when the names
//! around it speak of this product, so the folder of a brand or of all of
//! someone's shoes never lends one product's advert to another. Textures
//! named as maps or sheets of the mesh (diffuse, normal, _d, HUD, palette,
//! template…), info cards and colour charts are no product pictures: a card
//! rather shows its icon than a coloured grid or a black page of text. A
//! texture named only for the product is its picture when it stands alone,
//! not beside the maps of the mesh nor in a pack of textures to apply.
//! Pieces of a saved look share the look's picture, and a look without one
//! shows its main piece's (`Pictures::of_look`).
//!
//! An inventory texture is a preview, left out under RLVa's @viewtexture;
//! a thumbnail is not (LLThumbnailCtrl asks nothing of RLVa).

use super::Data;
use super::board::{self, Place};
use super::inventory::{item_info, outfit_contents};
use crate::natural_order::cmp_folded;
use crate::world::appearance::{self, FT_OUTFIT};
use crate::world::inventory::Inventory;
use aurora_net::inventory::InvItem;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use uuid::Uuid;

const AT_TEXTURE: i32 = 0;
const AT_LINK: i32 = 24;
/// A folder with more wearable items than this is a collection, not one
/// product: a texture in it says nothing of each item.
const PRODUCT_ITEMS: usize = 30;
/// A folder with more subfolders than this holds products, not the parts
/// of one (bodies, sizes, "Ads"): its subfolders are not searched.
const PRODUCT_FOLDERS: usize = 16;
/// The textures of a folder kept as candidates, best named first.
const CANDIDATES: usize = 24;
/// A folder with more textures named only for the product than this holds
/// a pack of textures to apply, not pictures (`Scan::of`).
const PLAIN_TEXTURES: usize = 2;
/// The index is built again at most this often while the inventory loads.
const REBUILD_EVERY: Duration = Duration::from_secs(2);

/// What a word of a picture's name weighs: each picture word (at most two
/// count), each info word, the folder's own picture, a folder named for
/// pictures ("Ads"), and the words shared with the item's name (twice) and
/// its folders' (once), up to `SHARED_MAX`. An info word outweighs every
/// shared word: "Dress - Info" beside "Dress" stays out.
const PICTURE_WORD: i32 = 4;
const INFO_WORD: i32 = 5;
const THUMBNAIL: i32 = 10;
const PICTURE_FOLDER: i32 = 2;
const SHARED_MAX: usize = 4;

/// Words of a name that mark a product picture: an advert, a vendor's
/// poster, a photo of the product.
const PICTURE_WORDS: &[&str] = &[
    "ad",
    "ads",
    "advert",
    "adverts",
    "advertisement",
    "advertising",
    "vendor",
    "vendors",
    "poster",
    "posters",
    "pic",
    "pics",
    "picture",
    "pictures",
    "preview",
    "previews",
    "photo",
    "photos",
    "image",
    "images",
    "img",
    "display",
    "promo",
    "promotional",
    "marketplace",
    "mp",
    "product",
    "cover",
    "thumb",
    "thumbnail",
    "box",
    "boxed",
    "showcase",
    "snapshot",
    "snap",
    "flyer",
    "banner",
    "listing",
];

/// Words of a name that mark a map of the mesh: never a product picture,
/// and the textures named plainly beside it are its maps too (`Scan::of`).
const MESH_WORDS: &[&str] = &[
    "diffuse",
    "diff",
    "albedo",
    "basecolor",
    "basecolour",
    "normal",
    "normals",
    "nrm",
    "specular",
    "spec",
    "specmap",
    "roughness",
    "metallic",
    "metalness",
    "glossiness",
    "emissive",
    "emission",
    "ao",
    "occlusion",
    "bake",
    "baked",
    "bakes",
    "bump",
    "bumpmap",
    "displacement",
    "disp",
    "heightmap",
    "opacity",
    "orm",
    "material",
    "materials",
    "uv",
    "uvs",
    "uvmap",
];

/// Words of a name that mark a sheet of many small pictures, a HUD's
/// texture or a texture to apply: never a product picture, whatever else
/// the name says. A folder so named holds no product picture either.
const SHEET_WORDS: &[&str] = &[
    "template",
    "templates",
    "sheet",
    "sheets",
    "spritesheet",
    "sprite",
    "sprites",
    "atlas",
    "swatch",
    "swatches",
    "palette",
    "palettes",
    "chart",
    "charts",
    "icon",
    "icons",
    "hud",
    "huds",
    "button",
    "buttons",
    "tex",
    "texture",
    "textures",
    "seamless",
    "tileable",
    "tile",
    "tiles",
    "etc",
];

/// Words of a name that mark an info card, a colour chart, a logo or a
/// texture that may be a map ("Lip Gloss AD" is an advert, "Gloss" alone is
/// not): they weigh against it (`INFO_WORD`).
const INFO_WORDS: &[&str] = &[
    "info",
    "infos",
    "information",
    "instruction",
    "instructions",
    "readme",
    "read",
    "note",
    "notes",
    "include",
    "includes",
    "included",
    "content",
    "contents",
    "credit",
    "credits",
    "terms",
    "tos",
    "rules",
    "fits",
    "sizes",
    "sizing",
    "guide",
    "howto",
    "tutorial",
    "logo",
    "logos",
    "landmark",
    "lm",
    "color",
    "colors",
    "colour",
    "colours",
    "metal",
    "gloss",
    "mask",
    "alpha",
    "blank",
    "untitled",
    "empty",
    "test",
];

/// Words that tell variants of one product apart (colours, bodies, sizes):
/// they pick the advert of the right variant, but say nothing of which
/// product a picture shows.
const VARIANT_WORDS: &[&str] = &[
    "black",
    "white",
    "red",
    "blue",
    "green",
    "pink",
    "purple",
    "yellow",
    "orange",
    "brown",
    "grey",
    "gray",
    "beige",
    "nude",
    "cream",
    "gold",
    "silver",
    "rose",
    "navy",
    "teal",
    "mint",
    "lilac",
    "lavender",
    "peach",
    "coral",
    "tan",
    "ivory",
    "burgundy",
    "wine",
    "olive",
    "khaki",
    "light",
    "dark",
    "pastel",
    "neon",
    "multi",
    "multicolor",
    "multicolour",
    "maitreya",
    "lara",
    "larax",
    "petite",
    "legacy",
    "perky",
    "reborn",
    "kupra",
    "freya",
    "hourglass",
    "physique",
    "classic",
    "belleza",
    "isis",
    "venus",
    "slink",
    "ebody",
    "inithium",
    "kemono",
    "gianni",
    "jake",
    "aesthetic",
    "signature",
    "evox",
    "lelutka",
    "catwa",
    "genus",
    "bento",
    "fitmesh",
    "fitted",
    "rigged",
    "standard",
    "female",
    "male",
    "unisex",
    "women",
    "men",
    "xxs",
    "xs",
    "small",
    "medium",
    "large",
    "xl",
    "xxl",
];

/// Words that say nothing of a picture nor of a product.
const STOP_WORDS: &[&str] = &[
    "the",
    "and",
    "for",
    "with",
    "from",
    "new",
    "set",
    "pack",
    "fatpack",
    "full",
    "version",
    "gift",
    "group",
    "copy",
    "mod",
    "trans",
    "nocopy",
    "nomod",
    "notrans",
    "png",
    "tga",
    "jpg",
    "jpeg",
    "bmp",
    "edition",
    "exclusive",
    "event",
    "store",
    "shop",
    "free",
    "demo",
    "mesh",
];

/// The end of a texture's name, after an underscore, that marks a map of
/// the mesh ("Boots_d", "boots_N.tga").
const MAP_SUFFIXES: &[&str] = &[
    "d", "n", "s", "a", "e", "m", "r", "h", "ao", "nm", "nrm", "orm", "arm", "bc", "col", "alb", "spc", "rgh", "mtl", "msk",
];
const IMAGE_EXTENSIONS: &[&str] = &[".png", ".tga", ".jpg", ".jpeg", ".bmp", ".j2c", ".tif", ".tiff", ".webp"];

/// The order a saved look's pieces lend it a picture: what shows the look
/// most first. Body parts, alphas and HUDs never do.
const LOOK_ORDER: [Place; 9] = [
    Place::Dress,
    Place::Top,
    Place::Bottom,
    Place::Shoes,
    Place::Hair,
    Place::Underwear,
    Place::Stockings,
    Place::Jewelry,
    Place::Accessories,
];

#[derive(Default)]
pub struct Pictures {
    built: Option<(u64, Instant)>,
    /// An original item and the thumbnail of a link to it.
    links: HashMap<Uuid, Uuid>,
    /// What each folder looked at says of its pictures.
    scans: HashMap<Uuid, Scan>,
    /// An item, whether textures may be read, and its product picture, nil
    /// for none, as it was found.
    items: HashMap<(Uuid, bool), Uuid>,
    /// A saved look, whether textures may be read, and its main piece's
    /// picture (`of_look`), nil for none.
    looks: HashMap<(Uuid, bool), Uuid>,
}

impl Pictures {
    /// Builds the link index again once the inventory changed, at most every
    /// `REBUILD_EVERY` while it keeps changing.
    pub fn update(&mut self, inv: &Inventory, now: Instant) {
        if let Some((generation, at)) = self.built
            && (generation == inv.generation || now.duration_since(at) < REBUILD_EVERY)
        {
            return;
        }
        self.built = Some((inv.generation, now));
        self.scans.clear();
        self.items.clear();
        self.looks.clear();
        self.links = inv
            .items
            .values()
            .filter(|it| it.asset_type == AT_LINK && !it.thumbnail.is_nil())
            .map(|it| (it.asset_id, it.thumbnail))
            .collect();
    }

    /// The picture of an original item, `None` for none; a link's own
    /// picture, else its original's. `textures` is false under RLVa's
    /// @viewtexture: a texture of the inventory is a preview, a thumbnail is
    /// not (LLThumbnailCtrl asks nothing of RLVa).
    pub fn of_item(&mut self, inv: &Inventory, item: Uuid, textures: bool) -> Option<Uuid> {
        let mut it = inv.items.get(&item)?;
        if !it.thumbnail.is_nil() {
            return Some(it.thumbnail);
        }
        if it.asset_type == AT_LINK
            && let Some(original) = inv.items.get(&it.asset_id)
        {
            if !original.thumbnail.is_nil() {
                return Some(original.thumbnail);
            }
            it = original;
        }
        if let Some(thumbnail) = self.links.get(&it.id) {
            return Some(*thumbnail);
        }
        let key = (it.id, textures);
        let found = match self.items.get(&key) {
            Some(found) => *found,
            None => {
                let found = self.product_picture(inv, it, textures);
                self.items.insert(key, found);
                found
            }
        };
        (!found.is_nil()).then_some(found)
    }

    /// The picture of a saved look: its own (its thumbnail, else the first
    /// texture in it, as LLOutfitGallery::refreshOutfit shows it, through
    /// `appearance::outfit_image`), else its main piece's, a dress or a top
    /// before shoes and jewellery (`LOOK_ORDER`), in the look's order within
    /// a place; never a body part's, an alpha's or a HUD's, whose pictures
    /// do not show the look. The texture in it is a preview, left out under
    /// @viewtexture like every inventory texture here.
    pub fn of_look(&mut self, inv: &Inventory, data: &Data, folder: Uuid, textures: bool) -> Option<Uuid> {
        if let Some(found) = self.looks.get(&(folder, textures)) {
            return (!found.is_nil()).then_some(*found);
        }
        let thumbnail = inv.folders.get(&folder).map_or(Uuid::nil(), |f| f.info.thumbnail);
        let own = if thumbnail.is_nil() && textures {
            appearance::outfit_image(inv, folder)
        } else {
            thumbnail
        };
        if !own.is_nil() {
            self.looks.insert((folder, textures), own);
            return Some(own);
        }
        let mut pieces: Vec<(usize, Uuid)> = outfit_contents(inv, folder)
            .into_iter()
            .filter_map(|id| {
                let info = item_info(inv, id)?;
                let (place, _) = board::place_of(data, &info, None);
                LOOK_ORDER.iter().position(|p| *p == place).map(|rank| (rank, id))
            })
            .collect();
        pieces.sort_by_key(|(rank, _)| *rank);
        let found = pieces
            .into_iter()
            .find_map(|(_, id)| self.of_item(inv, id, textures))
            .unwrap_or(Uuid::nil());
        self.looks.insert((folder, textures), found);
        (!found.is_nil()).then_some(found)
    }

    fn scan(&mut self, inv: &Inventory, folder: Uuid) -> &Scan {
        self.scans.entry(folder).or_insert_with(|| Scan::of(inv, folder))
    }

    /// An item's product picture, nil for none: the picture of the saved
    /// look it lies in, else its folder's own, else the best one around it,
    /// nearest first (the module's comment).
    fn product_picture(&mut self, inv: &Inventory, it: &InvItem, textures: bool) -> Uuid {
        let folder = it.parent;
        let parent = inv.folders.get(&folder).map_or(Uuid::nil(), |f| f.info.parent);
        let f = self.scan(inv, folder);
        if f.outfit {
            // an original inside a saved look shares the look's picture
            let thumbnail = f.thumbnail;
            return if thumbnail.is_nil() && textures {
                appearance::outfit_image(inv, folder)
            } else {
                thumbnail
            };
        }
        if !f.user {
            return Uuid::nil();
        }
        if !f.thumbnail.is_nil() {
            return f.thumbnail;
        }
        let (product, few) = (f.product, f.few_folders);
        let up = self.scan(inv, parent);
        let (up_user, up_product, up_few) = (up.user, up.product, up.few_folders);
        let ctx = {
            let names: Vec<&Words> = [Some(folder), up_user.then_some(parent)]
                .into_iter()
                .flatten()
                .filter_map(|id| self.scans.get(&id))
                .map(|s| &s.name)
                .collect();
            Context::new(&it.name, &names)
        };
        let children = |id: Uuid| inv.folders.get(&id).map(|f| f.children.clone()).unwrap_or_default();
        if product && let Some(found) = self.pick(inv, &[folder], &ctx, true, textures) {
            return found;
        }
        if product
            && few
            && let Some(found) = self.pick(inv, &children(folder), &ctx, false, textures)
        {
            return found;
        }
        if !up_user {
            return Uuid::nil();
        }
        if let Some(found) = self.pick(inv, &[parent], &ctx, false, textures) {
            return found;
        }
        if up_product && up_few {
            let siblings: Vec<Uuid> = children(parent).into_iter().filter(|id| *id != folder).collect();
            if let Some(found) = self.pick(inv, &siblings, &ctx, false, textures) {
                return found;
            }
        }
        Uuid::nil()
    }

    /// The best picture among `folders`' own pictures and textures for the
    /// item `ctx` reads. `own` for the item's own folder, which is its
    /// product: its textures need no tie to the item's name, and its own
    /// picture was asked for already. Any other folder's picture must speak
    /// of this product only (`Context::weigh`). Textures only where they
    /// may be read, and only in a folder that is not a collection.
    fn pick(&mut self, inv: &Inventory, folders: &[Uuid], ctx: &Context, own: bool, textures: bool) -> Option<Uuid> {
        for id in folders {
            self.scans.entry(*id).or_insert_with(|| Scan::of(inv, *id));
        }
        let none = Words::default();
        let mut best: Option<Pick> = None;
        for scan in folders.iter().filter_map(|id| self.scans.get(id)).filter(|s| s.user) {
            let holder = (!own).then_some(&scan.name);
            if !own
                && !scan.thumbnail.is_nil()
                && let Some(rank) = ctx.weigh(&none, holder, THUMBNAIL)
            {
                offer(
                    &mut best,
                    Pick {
                        texture: scan.thumbnail,
                        rank,
                        name: &scan.title,
                    },
                );
            }
            if !textures || !scan.product {
                continue;
            }
            for c in &scan.candidates {
                if let Some(rank) = ctx.weigh(&c.words, holder, c.words.score()) {
                    offer(
                        &mut best,
                        Pick {
                            texture: c.texture,
                            rank,
                            name: &c.name,
                        },
                    );
                }
            }
        }
        best.map(|b| b.texture)
    }
}

/// A picture weighed for an item: its score and how many variant words it
/// shares with the item, then its name for the order of equals.
struct Pick<'a> {
    texture: Uuid,
    rank: (i32, usize),
    name: &'a str,
}

/// Keeps the better of `best` and `pick`: the higher rank, else the name
/// that sorts first.
fn offer<'a>(best: &mut Option<Pick<'a>>, pick: Pick<'a>) {
    let better = best
        .as_ref()
        .is_none_or(|b| pick.rank.cmp(&b.rank).then_with(|| cmp_folded(b.name, pick.name)) == Ordering::Greater);
    if better {
        *best = Some(pick);
    }
}

/// What a folder says of the pictures in it, read once per inventory
/// change and shared by every item that looks there.
#[derive(Default)]
struct Scan {
    /// One of the user's own folders: neither a system folder nor a saved
    /// look.
    user: bool,
    /// A saved look (`appearance::FT_OUTFIT`).
    outfit: bool,
    /// At most `PRODUCT_ITEMS` wearables: one product, or a part of one.
    product: bool,
    /// At most `PRODUCT_FOLDERS` subfolders.
    few_folders: bool,
    /// Its own picture, nil for none.
    thumbnail: Uuid,
    title: String,
    name: Words,
    /// Its textures that may be a product picture, best named first; none
    /// in a folder named for maps or HUDs ("Textures", "HUD").
    candidates: Vec<Candidate>,
}

/// A texture of a folder whose name does not rule it out as a picture.
struct Candidate {
    texture: Uuid,
    name: String,
    words: Words,
}

impl Scan {
    fn of(inv: &Inventory, folder: Uuid) -> Scan {
        let Some(f) = inv.folders.get(&folder) else {
            return Scan::default();
        };
        let items: Vec<&InvItem> = f.items.iter().filter_map(|id| inv.items.get(id)).collect();
        let wearables = items.iter().filter(|it| matches!(it.asset_type, 5 | 6 | 13)).count();
        let name = Words::of(&f.info.name);
        let textures: Vec<&InvItem> = items
            .iter()
            .copied()
            .filter(|it| it.asset_type == AT_TEXTURE && !it.asset_id.is_nil())
            .collect();
        let mut candidates: Vec<Candidate> = if name.map {
            Vec::new()
        } else {
            textures
                .iter()
                .filter_map(|it| {
                    texture_words(&it.name).map(|words| Candidate {
                        texture: it.asset_id,
                        name: it.name.clone(),
                        words,
                    })
                })
                .collect()
        };
        // Beside the maps of a mesh ("Boots_n") or among many textures named
        // only for the product ("Boots Black", "Boots White"…, a pack to
        // apply), a texture so named is a map too, a sheet of the mesh: only
        // one named as a picture still counts.
        let plain = candidates.iter().filter(|c| c.words.picture == 0 && c.words.info == 0).count();
        if plain > PLAIN_TEXTURES || textures.iter().any(|it| mesh_map(&it.name)) {
            candidates.retain(|c| c.words.picture > 0);
        }
        candidates.sort_by(|a, b| b.words.score().cmp(&a.words.score()).then_with(|| cmp_folded(&a.name, &b.name)));
        candidates.truncate(CANDIDATES);
        Scan {
            user: f.info.type_default == -1,
            outfit: f.info.type_default == FT_OUTFIT,
            product: wearables <= PRODUCT_ITEMS,
            few_folders: f.children.len() <= PRODUCT_FOLDERS,
            thumbnail: f.info.thumbnail,
            title: f.info.name.clone(),
            name,
            candidates,
        }
    }
}

/// The words of a name, sorted by what they say (the word lists above).
#[derive(Clone, Debug, Default)]
struct Words {
    /// Words that name a product ("garden", "dress"), each once.
    product: Vec<String>,
    /// Words that name a variant of it (`VARIANT_WORDS`), each once.
    variant: Vec<String>,
    picture: usize,
    info: usize,
    /// A word of `MESH_WORDS` or `SHEET_WORDS`.
    map: bool,
    /// A word of `MESH_WORDS`.
    mesh: bool,
    /// The name has a word at all, not only numbers and signs.
    any: bool,
}

impl Words {
    /// Words are cut at every sign, lowercase, with a number at their end
    /// dropped ("ad2" reads "ad"); numbers and sizes in pixels alone
    /// ("1024x1024") are no words.
    fn of(name: &str) -> Words {
        let mut out = Words::default();
        for raw in name.split(|c: char| !c.is_alphanumeric()) {
            let lower = raw.to_lowercase();
            let word = lower.trim_end_matches(|c: char| c.is_ascii_digit());
            if word.is_empty() || word.chars().all(|c| c == 'x' || c.is_ascii_digit()) {
                continue;
            }
            out.any = true;
            if PICTURE_WORDS.contains(&word) {
                out.picture += 1;
            } else if MESH_WORDS.contains(&word) {
                out.map = true;
                out.mesh = true;
            } else if SHEET_WORDS.contains(&word) {
                out.map = true;
            } else if INFO_WORDS.contains(&word) {
                out.info += 1;
            } else if VARIANT_WORDS.contains(&word) {
                push_once(&mut out.variant, word);
            } else if word.chars().count() >= 3 && !STOP_WORDS.contains(&word) {
                push_once(&mut out.product, word);
            }
        }
        out
    }

    /// What the name alone says: picture words for, info words against.
    fn score(&self) -> i32 {
        PICTURE_WORD * self.picture.min(2) as i32 - INFO_WORD * self.info as i32
    }
}

fn push_once(list: &mut Vec<String>, word: &str) {
    if !list.iter().any(|w| w == word) {
        list.push(word.to_string());
    }
}

/// The words of a texture's name, `None` when the name rules it out as a
/// product picture: a map or a sheet (`MESH_WORDS`, `SHEET_WORDS`,
/// `MAP_SUFFIXES`), or a name of numbers only.
fn texture_words(name: &str) -> Option<Words> {
    if map_suffix(name) {
        return None;
    }
    let words = Words::of(name);
    (words.any && !words.map).then_some(words)
}

/// A texture named as a map of the mesh, by its end ("Boots_n") or a word
/// ("Boots normal"); a sheet or a HUD's texture is not one.
fn mesh_map(name: &str) -> bool {
    map_suffix(name) || Words::of(name).mesh
}

/// The name ends in `_` and a map's letter, its file extension aside.
fn map_suffix(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    let stem = IMAGE_EXTENSIONS.iter().find_map(|e| lower.strip_suffix(e)).unwrap_or(&lower);
    stem.rsplit_once('_').is_some_and(|(_, end)| MAP_SUFFIXES.contains(&end))
}

/// What an item's name and the names of its folder and the folder above
/// it say, to weigh the pictures around it.
struct Context {
    /// The product words of the item's own name.
    item: Vec<String>,
    /// Those of the folders' names that the item's name lacks.
    folders: Vec<String>,
    /// The variant words of all of them.
    variant: Vec<String>,
}

impl Context {
    fn new(item: &str, folders: &[&Words]) -> Context {
        let own = Words::of(item);
        let mut ctx = Context {
            item: own.product,
            folders: Vec::new(),
            variant: own.variant,
        };
        for words in folders {
            for w in &words.product {
                if !ctx.item.contains(w) {
                    push_once(&mut ctx.folders, w);
                }
            }
            for w in &words.variant {
                push_once(&mut ctx.variant, w);
            }
        }
        ctx
    }

    /// How a picture fits the item: `base` (what its name says, or
    /// `THUMBNAIL` for a folder's own picture) and the product words of
    /// `words` and of the folder it lies in (`holder`, outside the item's
    /// own folder) that the item's names share. `None` for no picture of
    /// it: a score not above zero, or, away from its own folder, a picture
    /// that names another product: every product word must be the item's
    /// ("Tangerine Lia Dress AD" is no picture of "Tangerine Garden Top"),
    /// or two of three in a folder of pictures ("Ads").
    fn weigh(&self, words: &Words, holder: Option<&Words>, base: i32) -> Option<(i32, usize)> {
        let mut product: Vec<&String> = Vec::new();
        for w in words.product.iter().chain(holder.into_iter().flat_map(|h| &h.product)) {
            if !product.contains(&w) {
                product.push(w);
            }
        }
        let item = product.iter().filter(|w| self.item.contains(w)).count();
        let folders = product.iter().filter(|w| self.folders.contains(w)).count();
        let unrelated = product.len() - item - folders;
        let pictures = holder.is_some_and(|h| h.picture > 0);
        if holder.is_some() {
            let fits = if pictures {
                item + folders >= 2 * unrelated
            } else {
                unrelated == 0
            };
            if !fits {
                return None;
            }
        }
        let shared = (2 * item + folders).min(SHARED_MAX) as i32;
        let score = base + shared + if pictures { PICTURE_FOLDER } else { 0 };
        if score <= 0 {
            return None;
        }
        let mut variants: Vec<&String> = Vec::new();
        for w in words.variant.iter().chain(holder.into_iter().flat_map(|h| &h.variant)) {
            if self.variant.contains(w) && !variants.contains(&w) {
                variants.push(w);
            }
        }
        Some((score, variants.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::{InvFolder, InvItem};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, kind: i32) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent: id(parent),
                    name: format!("folder {n}"),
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

    /// A user folder with a name, as a product's.
    fn named(inv: &mut Inventory, n: u128, parent: u128, name: &str) {
        folder(inv, n, parent, -1);
        inv.folders.get_mut(&id(n)).expect("folder").info.name = name.into();
    }

    fn item(inv: &mut Inventory, n: u128, parent: u128, name: &str, asset_type: i32, asset: u128) {
        inv.items.insert(
            id(n),
            InvItem {
                id: id(n),
                parent: id(parent),
                name: name.into(),
                asset_type,
                asset_id: id(asset),
                ..Default::default()
            },
        );
        if let Some(f) = inv.folders.get_mut(&id(parent)) {
            f.items.push(id(n));
        }
    }

    fn fresh(inv: &Inventory) -> Pictures {
        let mut pictures = Pictures::default();
        pictures.update(inv, Instant::now());
        pictures
    }

    #[test]
    fn the_items_own_picture_then_a_links_then_its_products() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        folder(&mut inv, 2, 1, -1);
        item(&mut inv, 10, 2, "Summer Dress", 6, 100);
        item(&mut inv, 11, 2, "Summer Dress HUD texture", 0, 101);
        item(&mut inv, 12, 2, "Summer Dress AD", 0, 102);
        item(&mut inv, 13, 2, "Summer Dress Vendor", 0, 103);
        let mut pictures = Pictures::default();
        pictures.update(&inv, Instant::now());
        assert_eq!(
            pictures.of_item(&inv, id(10), true),
            Some(id(102)),
            "the advert, first by name of the best"
        );
        assert_eq!(
            pictures.of_item(&inv, id(10), false),
            None,
            "no inventory texture under @viewtexture"
        );
        item(&mut inv, 20, 1, "Summer Dress link", 24, 10);
        inv.items.get_mut(&id(20)).expect("link").thumbnail = id(200);
        inv.generation += 1;
        let mut pictures = Pictures::default();
        pictures.update(&inv, Instant::now());
        assert_eq!(pictures.of_item(&inv, id(10), true), Some(id(200)));
        inv.items.get_mut(&id(10)).expect("item").thumbnail = id(300);
        assert_eq!(pictures.of_item(&inv, id(10), false), Some(id(300)));
    }

    #[test]
    fn a_product_in_a_subfolder_finds_the_advert_one_level_up_but_not_in_a_system_folder() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        folder(&mut inv, 2, 1, -1);
        folder(&mut inv, 3, 2, -1);
        item(&mut inv, 10, 3, "Jeans (Legacy)", 6, 100);
        item(&mut inv, 11, 2, "Jeans poster", 0, 101);
        item(&mut inv, 12, 1, "Loose texture", 0, 102);
        item(&mut inv, 13, 1, "Gloves", 6, 103);
        let mut pictures = Pictures::default();
        pictures.update(&inv, Instant::now());
        assert_eq!(pictures.of_item(&inv, id(10), true), Some(id(101)));
        assert_eq!(
            pictures.of_item(&inv, id(13), true),
            None,
            "the system folder above it is not a product"
        );
    }

    #[test]
    fn mesh_textures_and_collections_give_no_picture() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        folder(&mut inv, 2, 1, -1);
        item(&mut inv, 10, 2, "Boots", 6, 100);
        item(&mut inv, 11, 2, "Boots diffuse", 0, 101);
        item(&mut inv, 12, 2, "Boots normal map", 0, 102);
        folder(&mut inv, 3, 1, -1);
        for n in 0..=PRODUCT_ITEMS as u128 {
            item(&mut inv, 1000 + n, 3, &format!("Shirt {n}"), 6, 2000 + n);
        }
        item(&mut inv, 999, 3, "Shirts ad", 0, 3000);
        let mut pictures = Pictures::default();
        pictures.update(&inv, Instant::now());
        assert_eq!(pictures.of_item(&inv, id(10), true), None);
        assert_eq!(pictures.of_item(&inv, id(1000), true), None);
        inv.folders.get_mut(&id(3)).expect("folder").info.thumbnail = id(4000);
        inv.generation += 1;
        let later = Instant::now() + REBUILD_EVERY;
        pictures.update(&inv, later);
        assert_eq!(
            pictures.of_item(&inv, id(1000), true),
            Some(id(4000)),
            "a folder's own picture still counts"
        );
    }

    #[test]
    fn texture_maps_sheets_and_info_cards_are_not_pictures() {
        for name in [
            "Boots diffuse",
            "Boots_d",
            "boots_N.tga",
            "Boots_s",
            "Boots_a.png",
            "Boots normal map",
            "Boots spec",
            "Boots UV template",
            "Colour chart",
            "Boots palette",
            "Boots swatches",
            "Boots icons",
            "Boots HUD",
            "HUD button 2",
            "Boots texture",
            "Boots tex",
            "Boots baked AO",
            "Boots atlas",
            "Boots roughness",
            "Boots emissive",
            "Boots occlusion",
            "Boots sheet",
            "Boots swatch",
            "1024",
            "002",
            "1024x1024",
            "etc.",
            "Fits Legacy, Maitreya, etc",
        ] {
            assert!(texture_words(name).is_none(), "{name} is no product picture");
        }
        for name in ["Boots AD", "Boots vendor 2", "Boots - Poster", "boots_ad.png", "MP picture"] {
            assert!(texture_words(name).is_some_and(|w| w.score() > 0), "{name} reads as a picture");
        }
        for name in [
            "Boots info",
            "Boots colors",
            "Boots logo",
            "Boots mask",
            "Boots alpha",
            "Boots gloss",
            "Boots metal",
        ] {
            assert!(texture_words(name).is_some_and(|w| w.score() < 0), "{name} weighs against");
        }
        assert_eq!(texture_words("Boots").map(|w| w.score()), Some(0));
        for name in ["Boots_n", "boots_D.png", "Boots normal", "Boots diffuse", "Boots AO"] {
            assert!(mesh_map(name), "{name} is a map of the mesh");
        }
        for name in ["Boots HUD", "Boots AD", "Boots", "Colour chart"] {
            assert!(!mesh_map(name), "{name} is no map of the mesh");
        }
    }

    #[test]
    fn plain_textures_beside_the_maps_of_a_mesh_or_in_a_pack_are_no_pictures() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Sneakers");
        item(&mut inv, 10, 2, "Sneakers", 6, 100);
        item(&mut inv, 11, 2, "Sneakers", 0, 110);
        assert_eq!(
            fresh(&inv).of_item(&inv, id(10), true),
            Some(id(110)),
            "alone, the product's picture"
        );
        item(&mut inv, 12, 2, "Sneakers_n", 0, 120);
        assert_eq!(fresh(&inv).of_item(&inv, id(10), true), None, "beside its normal map, a diffuse");
        item(&mut inv, 13, 2, "Sneakers Vendor", 0, 130);
        assert_eq!(fresh(&inv).of_item(&inv, id(10), true), Some(id(130)), "a picture still counts");
        named(&mut inv, 3, 1, "Tee");
        item(&mut inv, 20, 3, "Tee", 6, 200);
        item(&mut inv, 21, 3, "Tee Black", 0, 210);
        item(&mut inv, 22, 3, "Tee White", 0, 220);
        assert_eq!(fresh(&inv).of_item(&inv, id(20), true), Some(id(210)), "two colours' pictures");
        item(&mut inv, 23, 3, "Tee Red", 0, 230);
        assert_eq!(fresh(&inv).of_item(&inv, id(20), true), None, "a pack of textures to apply");
    }

    #[test]
    fn a_product_finds_its_advert_in_a_folder_of_pictures_inside_it() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Lia Boots");
        named(&mut inv, 3, 2, "Pics");
        item(&mut inv, 10, 2, "Lia Boots", 6, 100);
        item(&mut inv, 11, 3, "Mila Boots AD", 0, 110);
        assert_eq!(fresh(&inv).of_item(&inv, id(10), true), None, "another product's advert");
        item(&mut inv, 12, 3, "Lia Boots AD", 0, 120);
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_item(&inv, id(10), true), Some(id(120)));
        assert_eq!(
            pictures.of_item(&inv, id(10), false),
            None,
            "no inventory texture under @viewtexture"
        );
    }

    #[test]
    fn a_look_shows_its_own_picture_first_and_a_link_its_originals() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Lia");
        item(&mut inv, 10, 2, "Lia Top", 5, 100);
        inv.items.get_mut(&id(10)).expect("item").flags = u32::from(super::super::wt::SHIRT);
        inv.items.get_mut(&id(10)).expect("item").thumbnail = id(300);
        item(&mut inv, 11, 1, "Look snapshot", 0, 110);
        folder(&mut inv, 3, 1, appearance::FT_MY_OUTFITS);
        folder(&mut inv, 4, 3, FT_OUTFIT);
        item(&mut inv, 20, 4, "Lia Top", AT_LINK, 10);
        item(&mut inv, 21, 4, "Look snapshot", AT_LINK, 11);
        let data = Data::default();
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_look(&inv, &data, id(4), true), Some(id(110)), "the look's own texture");
        assert_eq!(
            pictures.of_look(&inv, &data, id(4), false),
            Some(id(300)),
            "under @viewtexture, its top's picture"
        );
        assert_eq!(
            pictures.of_item(&inv, id(20), false),
            Some(id(300)),
            "a link shows its original's picture"
        );
        inv.folders.get_mut(&id(4)).expect("folder").info.thumbnail = id(400);
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_look(&inv, &data, id(4), false), Some(id(400)));
    }

    #[test]
    fn a_texture_named_as_the_product_counts_but_an_info_card_or_a_colour_chart_does_not() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Lia Dress");
        item(&mut inv, 10, 2, "Lia Dress Maitreya", 6, 100);
        item(&mut inv, 11, 2, "Lia Dress - Info", 0, 110);
        item(&mut inv, 12, 2, "Lia Dress - Colours", 0, 120);
        assert_eq!(fresh(&inv).of_item(&inv, id(10), true), None);
        item(&mut inv, 13, 2, "Lia Dress", 0, 130);
        assert_eq!(fresh(&inv).of_item(&inv, id(10), true), Some(id(130)));
    }

    #[test]
    fn each_piece_of_a_product_takes_its_own_advert_else_the_products() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Garden Outfit");
        item(&mut inv, 10, 2, "Garden Top", 6, 100);
        item(&mut inv, 11, 2, "Garden Skirt", 6, 101);
        item(&mut inv, 16, 2, "Garden Belt", 6, 102);
        item(&mut inv, 12, 2, "Garden Top AD", 0, 120);
        item(&mut inv, 13, 2, "Garden Skirt AD", 0, 130);
        item(&mut inv, 14, 2, "Garden Outfit Vendor", 0, 140);
        item(&mut inv, 15, 2, "Garden Outfit Info", 0, 150);
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_item(&inv, id(10), true), Some(id(120)));
        assert_eq!(pictures.of_item(&inv, id(11), true), Some(id(130)));
        assert_eq!(pictures.of_item(&inv, id(16), true), Some(id(140)), "the whole product's advert");
    }

    #[test]
    fn a_body_folder_finds_the_products_picture_beside_it() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Brand Dress");
        named(&mut inv, 3, 2, "Maitreya");
        named(&mut inv, 4, 2, "Legacy");
        named(&mut inv, 5, 2, "Ads");
        item(&mut inv, 10, 3, "Brand Dress Maitreya", 6, 100);
        item(&mut inv, 11, 4, "Brand Dress Legacy", 6, 101);
        item(&mut inv, 20, 5, "Brand Dress AD", 0, 200);
        item(&mut inv, 21, 5, "Brand Dress HUD", 0, 210);
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_item(&inv, id(10), true), Some(id(200)), "the advert in Ads");
        assert_eq!(pictures.of_item(&inv, id(11), true), Some(id(200)));
        assert_eq!(
            pictures.of_item(&inv, id(10), false),
            None,
            "no inventory texture under @viewtexture"
        );
        inv.folders.get_mut(&id(4)).expect("folder").info.thumbnail = id(400);
        let mut pictures = fresh(&inv);
        assert_eq!(
            pictures.of_item(&inv, id(10), false),
            Some(id(400)),
            "a sibling folder's own picture, which is no preview"
        );
        assert_eq!(pictures.of_item(&inv, id(11), false), Some(id(400)));
    }

    #[test]
    fn a_brand_folder_does_not_lend_one_products_picture_to_another() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Tangerine");
        named(&mut inv, 3, 2, "Tangerine Garden Top");
        named(&mut inv, 4, 2, "Tangerine Lia Dress");
        item(&mut inv, 10, 3, "Tangerine Garden Top Maitreya", 6, 100);
        item(&mut inv, 11, 4, "Tangerine Lia Dress", 6, 110);
        item(&mut inv, 12, 4, "Tangerine Lia Dress AD", 0, 120);
        inv.folders.get_mut(&id(4)).expect("folder").info.thumbnail = id(130);
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_item(&inv, id(11), true), Some(id(130)));
        assert_eq!(pictures.of_item(&inv, id(10), true), None, "the dress's pictures are not the top's");
        named(&mut inv, 5, 2, "Ads");
        item(&mut inv, 13, 5, "Garden Top AD", 0, 140);
        let mut pictures = fresh(&inv);
        assert_eq!(
            pictures.of_item(&inv, id(10), true),
            Some(id(140)),
            "its own advert, in the brand's Ads"
        );
        assert_eq!(pictures.of_item(&inv, id(11), true), Some(id(130)));
    }

    #[test]
    fn a_look_without_a_picture_shows_its_main_piece() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        named(&mut inv, 2, 1, "Lia Dress");
        item(&mut inv, 10, 2, "Lia Top", 5, 100);
        inv.items.get_mut(&id(10)).expect("item").flags = u32::from(super::super::wt::SHIRT);
        item(&mut inv, 11, 2, "Lia Top AD", 0, 110);
        item(&mut inv, 12, 2, "Lia Shape", 13, 120);
        inv.items.get_mut(&id(12)).expect("item").thumbnail = id(300);
        folder(&mut inv, 3, 1, appearance::FT_MY_OUTFITS);
        folder(&mut inv, 4, 3, FT_OUTFIT);
        item(&mut inv, 20, 4, "Lia Shape", AT_LINK, 12);
        item(&mut inv, 21, 4, "Lia Top", AT_LINK, 10);
        folder(&mut inv, 5, 3, FT_OUTFIT);
        item(&mut inv, 22, 5, "Lia Shape", AT_LINK, 12);
        let data = Data::default();
        let mut pictures = fresh(&inv);
        assert_eq!(
            pictures.of_look(&inv, &data, id(4), true),
            Some(id(110)),
            "the top's advert, not the shape's picture"
        );
        assert_eq!(pictures.of_look(&inv, &data, id(4), false), None);
        assert_eq!(pictures.of_look(&inv, &data, id(5), true), None, "a body part shows no look");
    }

    #[test]
    fn an_item_inside_a_saved_look_shares_the_looks_picture() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, 8);
        folder(&mut inv, 3, 1, appearance::FT_MY_OUTFITS);
        folder(&mut inv, 4, 3, FT_OUTFIT);
        item(&mut inv, 10, 4, "Jacket", 5, 100);
        item(&mut inv, 11, 1, "Look photo", 0, 110);
        item(&mut inv, 12, 4, "Look photo", AT_LINK, 11);
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_item(&inv, id(10), true), Some(id(110)));
        assert_eq!(pictures.of_item(&inv, id(10), false), None, "the look's texture is a preview");
        inv.folders.get_mut(&id(4)).expect("folder").info.thumbnail = id(400);
        let mut pictures = fresh(&inv);
        assert_eq!(pictures.of_item(&inv, id(10), false), Some(id(400)));
    }
}
