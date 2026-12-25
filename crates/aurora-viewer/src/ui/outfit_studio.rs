//! The Outfit Studio window (`world/outfit_studio/`), Aurora's own: the
//! wardrobe of items and saved looks as pictures on the left, the worn
//! outfit laid out on its places in the middle (hair, top, shoes, the body
//! as the base…), the alphas, HUDs and history on the right. A card dropped
//! on a place, or clicked, is worn at once: the avatar in the world is the
//! preview, and the line under the board says in plain words what changed.

mod looks;

use super::appearance::items::point_name;
use super::{icons, inventory, menu, widgets};
use crate::theme::Palette;
use crate::world::World;
use crate::world::appearance::{self, Action, FT_MY_OUTFITS, FT_OUTFIT};
use crate::world::inventory::{Inventory, actions};
use crate::world::outfit_studio::board::{self, Place, Refusal, Worn};
use crate::world::outfit_studio::reading::Reading;
use crate::world::outfit_studio::{
    self as model, CategoryId, Data, ItemInfo, Sort, WornItem, diff, inventory as studio_inv, pictures::Pictures, tagging, wt,
};
use crate::world::outfit_studio::{search, shelf};
use egui::{Rect, RichText, Sense, Vec2, pos2};
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

mod along;
mod bases;
mod board_layout;
mod body_tile;
mod cards;
mod categories;
mod clash;
mod columns;
mod demo;
mod demos;
mod drag;
mod extra_icons;
mod filter;
mod filters;
mod footer;
mod frame;
mod furniture;
mod hidden;
mod history;
mod inbox;
mod intro;
mod keys;
#[cfg(test)]
mod list_tests;
mod look_edit;
mod menus;
mod my_versions;
mod paint;
mod photo;
mod photos;
mod place_lock;
mod place_view;
mod placeholder;
mod preview;
mod product;
mod select;
mod sets;
mod settings;
mod shuffle;
mod side;
mod side_big;
mod spotlight;
mod tile_grid;
mod tools;
mod top_bar;
mod unpack;
mod variants;
#[cfg(test)]
mod window_tests;
mod worn_look;
use filter::Filter;
use looks::look_wardrobe;

pub use keys::takes_key;
pub use paint::{PaintAction, PaintPanel, ring as paint_ring, show as paint_panel, takes_key as paint_takes_key};
pub use tools::DrawFor;

pub const WINDOW: &str = "outfit_studio";
/// The wardrobe's least width: it takes about a quarter of the window
/// (`columns`).
const WARDROBE_WIDTH: f32 = 320.0;
/// The side panel's least width: it takes about a sixth of the window, and
/// folds into a rail in a narrow one (`columns`).
const SIDE_WIDTH: f32 = 210.0;
/// The width a Medium card aims at (`cards::layout`); the grid stretches
/// cards to fill its row.
const CARD: f32 = 112.0;
const CARD_GAP: f32 = 8.0;
/// Room for two lines of the name under a card's picture.
const CARD_NAME: f32 = 32.0;
/// The least side of a picture on a place of the look: the pictures grow
/// from it to fill their tile (`tile_grid::fit`), and only a place whose
/// pieces do not all fit at this side shows a "+N" cell.
const THUMB: f32 = 40.0;
const ROW: f32 = 26.0;
const FT_TRASH: i32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraView {
    Front,
    Side,
    Back,
}

/// What the app does for the window.
#[derive(Debug)]
pub enum Request {
    /// A change of the board: what it leads to is a moment of the history
    /// named `label`, after the one it was made from.
    Change {
        action: Action,
        label: String,
    },
    /// A step in the history, back or forward: the moment `to` is worn
    /// again, and every other one stays in the list. No `action`: it is
    /// worn already.
    Back {
        action: Option<Action>,
        to: model::history::Step,
    },
    /// An outfit change that keeps no history: alphas, HUDs, save, show.
    Plain(Action),
    /// Ask again for the objects of the last wear that never arrived.
    RetryMissing,
    Camera(CameraView),
    /// A picture of a worn item, the camera framed on its place, kept on
    /// this computer as the item's picture.
    Photo {
        item: Uuid,
        place: Place,
    },
    ForgetPhoto(Uuid),
    /// Play the AO set of this name, as the AO window's "Use" button does:
    /// the one a base brings along (`bases`).
    AoSet(String),
    /// Photos in one go (`photos`): each worn piece without a picture
    /// framed on its place and photographed in turn, in one photo mode,
    /// each kept like a `Photo`.
    PhotoAll(Vec<(Uuid, Place)>),
    /// A version of the user's own to make, rename or throw away
    /// (`my_versions`).
    MyVersion(model::my_versions::Task),
    /// Draw an alpha layer on the avatar, for a card or by itself
    /// (`tools`, `app::alpha_paint`).
    DrawAlpha(Option<DrawFor>),
}

/// What a dragged card carries.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Carried {
    Item(Uuid),
    Look(Uuid),
    /// Items or folders dragged from the inventory, or the wardrobe's
    /// selection: loose items each go on their own place (`Worn::wear_items`),
    /// a folder is worn whole as a look.
    Items(Vec<Uuid>),
}

/// The payload of a card dragged in the Studio: never dropped anywhere
/// else, so a card let go over the world rezzes nothing.
#[derive(Clone, Debug)]
struct Carry {
    what: Carried,
    from_board: bool,
}

/// A drop made while the last wear was still on its way: worn once it is done.
struct Queued {
    what: Carried,
    target: Option<Spot>,
    add: bool,
}

/// A place of the look: a fixed one, or a category of the user's shown as
/// a place of its own (`board::own_place`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Spot {
    Place(Place),
    Own(CategoryId),
}

/// The pictures the app holds for the window.
pub struct Pics<'a> {
    /// Textures by asset id: inventory pictures and product pictures.
    pub images: &'a HashMap<Uuid, egui::TextureHandle>,
    /// The pictures taken in the Studio, by item id.
    pub photos: &'a HashMap<Uuid, egui::TextureHandle>,
    /// The items whose picture taken in the Studio is on disk.
    pub on_disk: &'a HashSet<Uuid>,
    /// A picture is being taken.
    pub photo_busy: bool,
}

#[derive(Default)]
pub struct State {
    tab: usize,
    search: String,
    filter: Filter,
    save_name: String,
    pub message: String,
    pub warn: bool,
    /// Objects of the last wear still missing after it asked for them again
    /// (`world::outfit_studio::follow`).
    pub missing: Vec<Uuid>,
    /// The objects of the last changes that the avatar does not show yet:
    /// those on their way are worn already, those taken off are not.
    pub moving: crate::world::outfit_studio::follow::Moving,
    /// Alpha layers the side panel took off, to put back on.
    alphas_off: Vec<Uuid>,
    /// HUDs the side panel took off, with their points.
    huds_off: Vec<(Uuid, u8)>,
    queued: Option<Queued>,
    /// The place opened over the whole look, every item it holds shown.
    open_place: Option<Spot>,
    /// The places the Shuffle leaves as they are, for this session.
    locked: std::collections::BTreeSet<Place>,
    /// The item whose matching pieces the side panel shows (`sets`).
    goes_with: sets::GoesWith,
    /// The item an alpha was asked for before it was worn, on its place,
    /// since when (`tools::once_worn`).
    draw_next: Option<(Uuid, Place, std::time::Instant)>,
    /// The worn piece under the pointer that can come off, for Delete
    /// (`keys`); set by `board_thumb` each frame.
    hovered_thumb: Option<Uuid>,
    /// The first-run help asked for again from the top bar (`intro`).
    intro_open: bool,
    pictures: Pictures,
    /// Saved looks' pictures (`look_picture`), for one inventory generation.
    look_pictures: Option<(u64, HashMap<Uuid, Uuid>)>,
    /// The Looks tab: the opened look, the looks' contents, its dialogs.
    looks: looks::Looks,
    /// The data as last read, for one store revision.
    data: Option<(u64, Arc<Data>)>,
    /// The wardrobe's items: (inventory generation read, data revision, filter key),
    /// shared with each frame that shows them (`frame::wardrobe_list`).
    cache: Option<((u64, u64, String), Arc<[Uuid]>)>,
    /// The wardrobe's cards picked with Ctrl+click and Shift+click.
    selection: select::Selection,
    /// The worn body (`fit::worn_body`), for one inventory generation.
    body: Option<(u64, Option<model::fit::Brand>)>,
    pub wanted_images: HashSet<Uuid>,
    /// Pictures taken in the Studio to read from disk.
    pub wanted_photos: HashSet<Uuid>,
    /// The opened place shows its pieces by name rather than in the order
    /// they were put on (`place_view`), for this session.
    open_place_by_name: bool,
    /// The footer's message as last shown, since when, and the missing
    /// objects the user hid (`footer`).
    status: footer::Status,
    /// What the middle of the look shows: the piece the pointer rests on or
    /// that just came on, else the whole look (`spotlight`).
    spotlight: spotlight::Focus,
    /// The Categories tab: the chosen category, the rule being written.
    categories: categories::Tab,
    /// The wardrobe column's width, which the tabs keep over the categories
    /// too (`top_bar::tabs`).
    tabs_width: f32,
    /// The side panel folded into its rail is open over the look
    /// (`columns::rail`).
    side_open: bool,
    /// The worn outfit, its places and where items show, kept from frame to
    /// frame until the inventory, a worn point or the data changes
    /// (`frame::outfit`).
    outfit: Arc<model::cache::Outfit>,
    /// What the wardrobe's list was last built for, and when
    /// (`frame::wardrobe_list`).
    listed: Option<frame::Listed>,
    /// The list of folders hidden from the Studio is open over the window
    /// (`hidden::dialog`), from the settings menu.
    hidden_list: bool,
    /// What the wardrobe shows of the whole inventory, as last read for the
    /// window (`frame::reading`): the cards, the furniture and the boxes left
    /// out. None before the first reading ends, and in a state made for one
    /// list, which reads for itself.
    reading: Option<Arc<Reading>>,
    /// The base outfits the Body place's picker lists, and a switch
    /// waiting for the wear on its way (`bases`).
    bases: bases::Picker,
    /// The AO sets' names, as the AO window lists them: the app gives them
    /// for the AO set a base brings along (`bases`).
    pub ao_sets: Vec<String>,
    /// The "Unsorted" inbox shown instead of the wardrobe while it is open:
    /// the pieces it goes through and the one it shows (`inbox`).
    inbox: inbox::Inbox,
    /// The worn body and its shapes as the product cards pick for it
    /// (`fit::worn_shape`), for one inventory generation (`product::body`).
    card_body: Option<(u64, model::variants::Body)>,
    /// What the demo's mode opens over the wardrobe (`demo`).
    demo_open: Option<demo::Open>,
    /// The data and the cards the places were last shared for
    /// (`variants::share`).
    shared: Option<(u64, Arc<model::variants::Groups>)>,
    /// Asked to clear the history: `history::dialog` is open.
    history_ask: bool,
    /// What is worn is on its way to the moment of the history the user is
    /// at (the app says so each frame): until it is there, the difference
    /// is no change made elsewhere (`history::here`).
    pub history_on_way: bool,
    /// The side panel: its form, its chosen tab, the section open large over
    /// the look (`side`, `side_big`).
    side: side::Panel,
    /// The user's own versions: the one just made, what their menus ask
    /// (`my_versions`).
    pub mine: my_versions::Mine,
    /// What the wardrobe's cards were last shown for (`Seen`).
    seen: Seen,
}

impl State {
    /// The footer's message (`footer`): it comes in again even when the
    /// words are the same as the last ones.
    fn say(&mut self, text: String, warn: bool) {
        self.message = text;
        self.warn = warn;
        self.status.said();
    }

    /// The demo's starting view: the looks tab, the categories, a product
    /// card's panel or menu, the unpacked boxes; with `locked` the Shuffle's
    /// lock on the hair.
    pub fn demo(&mut self, mode: &str) {
        self.demo_open = demo::of(mode);
        // the worn demo items left out: every product's card in sight
        match mode {
            "products" | "product" | "product-hair" | "product-kit" | "locked" | "menu" | "detached" | "version" => {
                self.filter = Filter::wear(filter::Wear::Never)
            }
            "pictures" => self.search = "mira".into(),
            "unpackers" => self.filter = Filter::left_out(filter::LeftOut::Unpackers),
            _ => {}
        }
        if mode == "locked" {
            self.locked.insert(Place::Hair);
        }
        if mode == "history" {
            self.side.big = Some(side::Section::History);
        }
        if mode == "icons" {
            self.categories.icons.show();
        }
        self.tab = match mode {
            "looks" | "outfits" => 1,
            "categories" | "icons" => 2,
            _ => 0,
        };
    }
}

/// What a frame of the window reads. The worn outfit is the one kept in
/// `State` (`frame::outfit`), read again only when it changed.
struct View<'a> {
    world: &'a World,
    data: &'a Data,
    worn: &'a [WornItem],
    worn_set: &'a HashSet<Uuid>,
    pinned: &'a HashSet<Uuid>,
    points: &'a HashMap<Uuid, u8>,
    pics: &'a Pics<'a>,
    /// A change is on its way, or the cards are not read yet: what is put on
    /// or taken off now waits (`Queued`) or cannot be asked for.
    busy: bool,
    /// A change is on its way: all that holds back the history's moments,
    /// which are worn as they were, without the cards.
    changing: bool,
    /// RLVa's @viewtexture leaves inventory textures out of the pictures.
    textures: bool,
    /// The worn outfit as read for this frame: its places, the side panel's
    /// lists, the history's recalls, where items show.
    outfit: &'a model::cache::Outfit,
}

impl View<'_> {
    fn inv(&self) -> &Inventory {
        &self.world.inventory
    }

    /// What the inventory says of its unpack boxes, as last read for the
    /// window (`Store::boxes`).
    fn boxes(&self) -> Arc<model::unpack::Index> {
        self.world.outfit_studio.boxes(self.inv())
    }

    /// What the Studio knows of an item: a worn one's as read with the
    /// outfit, any other's from the inventory.
    fn info(&self, id: Uuid) -> Option<ItemInfo> {
        match self.outfit.info(id) {
            Some(it) => Some(it.clone()),
            None => studio_inv::item_info(&self.world.inventory, id),
        }
    }

    fn worn_board(&self) -> Worn<'_, impl Fn(Uuid) -> Option<ItemInfo> + '_> {
        Worn {
            data: self.data,
            worn: self.worn,
            pinned: self.pinned,
            info: move |id| self.info(id),
        }
    }

    fn name(&self, id: Uuid) -> String {
        self.name_ref(id).to_owned()
    }

    /// "Boots, Ring, Hat, +2"
    fn names(&self, ids: &[Uuid]) -> String {
        listed(&ids.iter().map(|id| self.name_ref(*id)).collect::<Vec<_>>())
    }

    /// The place of the look that shows an item (`placed`).
    fn spot(&self, id: Uuid) -> Option<Spot> {
        self.placed(id).map(|at| match at.own {
            Some(own) => Spot::Own(own),
            None => Spot::Place(at.place),
        })
    }

    /// The icon a card without a picture shows (`item_glyph`), an object's
    /// box replaced by the icon of the place it goes on: a mesh hair whose
    /// name says no word of the extra icons is still a hair.
    fn glyph(&self, id: Uuid, p: &Palette) -> (&'static str, egui::Color32) {
        let (icon, color) = item_glyph(self.inv(), id, p);
        if !matches!(icon, "Inv_Object" | "Inv_Object_Multi") {
            return (icon, color);
        }
        (self.spot(id).as_ref().map_or(icon, spot_icon), color)
    }

    fn spot_label(&self, spot: &Spot) -> String {
        match spot {
            Spot::Place(place) => place_label(*place),
            Spot::Own(id) => category_label(self.data, id),
        }
    }

    fn label(&self, what: &Carried) -> String {
        match what {
            Carried::Item(id) | Carried::Look(id) => self.name(*id),
            Carried::Items(ids) => self.names(ids),
        }
    }
}

/// The first three of `names`, and how many more: "Boots, Ring, Hat, +2".
fn listed(names: &[&str]) -> String {
    let mut out = names[..names.len().min(3)].join(", ");
    if names.len() > 3 {
        out.push_str(", +");
        out.push_str(&(names.len() - 3).to_string());
    }
    out
}

/// What a frame decided, done once the view is no longer borrowed.
#[derive(Default)]
struct Out {
    requests: Vec<Request>,
    edits: Vec<Edit>,
    message: Option<(String, bool)>,
    queue: Option<Queued>,
    /// The item a change put on or that was dropped on the look: the
    /// side panel shows its matching pieces.
    goes_with: Option<Uuid>,
    /// The item whose card an alpha is drawn for once it is on (`tools`).
    draw: Option<(Uuid, Place)>,
}

enum Edit {
    Sort(Sort),
    /// The newest pieces first, until another order is chosen.
    NewestFirst,
    Favorite(Uuid, bool),
    Category(Uuid, CategoryId, bool),
    Place(Uuid, Option<Place>),
    IntroSeen,
    CardSize(model::CardSize),
    /// Always add on or off (`clash`), kept until turned the other way.
    AlwaysAdd(bool),
    /// A folder hidden from the Studio, or shown again (`hidden`).
    HiddenFolder(Uuid, bool),
    /// "This is wearable" on an object, or off again (`furniture`).
    Wearable(Uuid, bool),
    /// "Skip furniture by itself" on or off (`furniture::settings`).
    SkipFurniture(bool),
    /// The cards of versions: grouped, ungrouped, the switches
    /// (`variants`).
    Variants(model::variants::Change),
    /// Marks a saved look as a base outfit, or no longer (`bases`).
    Base(Uuid, bool),
    /// The AO set a base brings along, by name; none leaves the AO alone.
    BaseAo(Uuid, Option<String>),
    /// A place locked to add, or swapping again (`place_lock`), kept until
    /// turned the other way.
    AddPlace(Place, bool),
    /// "Show unpackers" on or off (`unpack::settings`).
    ShowUnpackers(bool),
    /// The history emptied, the state Undo leads to kept apart
    /// (`history::dialog`).
    ClearHistory(Option<model::history::Step>),
    /// One moment removed from the history.
    ForgetMoment(usize),
    /// The pieces a change puts on, and those of them that are alphas or
    /// HUDs put on by hand, without the piece they go with (`along`).
    PutOn(Vec<Uuid>, Vec<Uuid>),
    /// "Hide this card": the items a card stands for, the one it shows
    /// first (`hidden`).
    HideCard(Vec<Uuid>),
    /// The hidden card that holds this item, shown again (`hidden`).
    ShowCard(Uuid),
    /// "Hide demos" on or off (`demos::settings`).
    HideDemos(bool),
    /// The dot of a version of the user's own, or a card of its own for it
    /// (`my_versions`).
    MyVersion(model::my_versions::Change),
}

impl Edit {
    /// The item a choice is about that holds for its whole card.
    fn item(&self) -> Option<Uuid> {
        match self {
            Edit::Favorite(id, _) | Edit::Category(id, _, _) | Edit::Place(id, _) => Some(*id),
            _ => None,
        }
    }

    /// The same choice for another version of the card (`item`).
    fn for_item(&self, id: Uuid) -> Option<Edit> {
        match self {
            Edit::Favorite(_, on) => Some(Edit::Favorite(id, *on)),
            Edit::Category(_, c, on) => Some(Edit::Category(id, c.clone(), *on)),
            Edit::Place(_, place) => Some(Edit::Place(id, *place)),
            _ => None,
        }
    }

    /// What a drop teaches the Studio of its item: the place it was put on,
    /// or the category whose own place it was put on.
    fn learnt(change: &board::Change) -> Vec<Edit> {
        let mut edits = Vec::new();
        if let Some((item, place)) = change.learn {
            edits.push(Edit::Place(item, Some(place)));
        }
        if let Some((item, category)) = &change.tag {
            edits.push(Edit::Place(*item, None));
            edits.push(Edit::Category(*item, category.clone(), true));
        }
        edits
    }

    fn apply(self, d: &mut Data) {
        match self {
            Edit::Sort(sort) => {
                d.view.sort = sort;
                d.view.newest_first = false;
            }
            Edit::NewestFirst => d.view.newest_first = true,
            Edit::Favorite(id, on) => d.set_favorite(id, on),
            Edit::Category(id, c, on) => d.set_category(id, &c, on),
            Edit::Place(id, place) => d.set_place(id, place),
            Edit::IntroSeen => d.intro_seen = true,
            Edit::CardSize(size) => d.view.card_size = size,
            Edit::AlwaysAdd(on) => d.view.always_add = on,
            Edit::HiddenFolder(folder, on) => d.set_folder_hidden(folder, on),
            Edit::Wearable(id, on) => d.set_wearable(id, on),
            Edit::SkipFurniture(on) => d.view.show_furniture = !on,
            Edit::Variants(change) => change.apply(d),
            Edit::Base(look, on) => d.set_base(look, on),
            Edit::BaseAo(look, ao) => d.set_base_ao(look, ao),
            Edit::AddPlace(place, on) => {
                if on {
                    d.view.add_places.insert(place);
                } else {
                    d.view.add_places.remove(&place);
                }
            }
            Edit::ShowUnpackers(on) => d.view.show_unpackers = on,
            Edit::ClearHistory(undo) => d.clear_history(undo),
            Edit::ForgetMoment(index) => d.forget_moment(index),
            Edit::PutOn(wear, apart) => d.note_by_hand(&wear, &apart),
            Edit::HideCard(items) => d.hide_card(&items),
            Edit::ShowCard(item) => d.show_card(item),
            Edit::HideDemos(on) => d.view.hide_demos = on,
            Edit::MyVersion(change) => change.apply(d),
        }
    }
}

pub fn place_label(place: Place) -> String {
    match place {
        Place::Body => aurora_i18n::tr!("outfit-studio-place-body"),
        Place::Hair => aurora_i18n::tr!("outfit-studio-place-hair"),
        Place::Top => aurora_i18n::tr!("outfit-studio-place-top"),
        Place::Bottom => aurora_i18n::tr!("outfit-studio-place-bottom"),
        Place::Dress => aurora_i18n::tr!("outfit-studio-place-combo"),
        Place::Underwear => aurora_i18n::tr!("outfit-studio-place-underwear"),
        Place::Stockings => aurora_i18n::tr!("outfit-studio-place-stockings"),
        Place::Shoes => aurora_i18n::tr!("outfit-studio-place-shoes"),
        Place::Jewelry => aurora_i18n::tr!("outfit-studio-place-jewelry"),
        Place::Accessories => aurora_i18n::tr!("outfit-studio-place-accessories"),
        Place::Alpha => aurora_i18n::tr!("outfit-studio-place-alpha"),
        Place::Hud => aurora_i18n::tr!("outfit-studio-place-hud"),
    }
    .to_string()
}

/// The inventory's own icon for the kind of item a place holds. Jewelry,
/// which the inventory has no icon for, takes the diamond, and a combo, the
/// underwear and the stockings Aurora's own drawings: icons the viewer
/// embeds (`icons`), where a name it lacks draws nothing.
fn place_icon(place: Place) -> &'static str {
    match place {
        Place::Body => "Inv_BodyShape",
        Place::Hair => "Inv_Hair",
        Place::Top => "Inv_Shirt",
        Place::Bottom => "Inv_Pants",
        Place::Dress => "studio-dress",
        Place::Underwear => "studio-bra",
        Place::Stockings => "studio-stockings",
        Place::Shoes => "Inv_Shoe",
        Place::Jewelry => "diamond-filled",
        Place::Accessories => "Inv_Object",
        Place::Alpha => "Inv_Alpha",
        Place::Hud => "device-gamepad-2-filled",
    }
}

fn spot_icon(spot: &Spot) -> &'static str {
    match spot {
        Spot::Place(place) => place_icon(*place),
        Spot::Own(_) => "tag-filled",
    }
}

fn category_label(data: &Data, id: &str) -> String {
    if let Some(c) = data.categories.iter().find(|c| c.id == id) {
        return c.name.clone().unwrap_or_else(|| id.to_string());
    }
    match id {
        "tops" => aurora_i18n::tr!("outfit-studio-cat-tops"),
        "bottoms" => aurora_i18n::tr!("outfit-studio-cat-bottoms"),
        "dresses" => aurora_i18n::tr!("outfit-studio-cat-combos"),
        "underwear" => aurora_i18n::tr!("outfit-studio-cat-underwear"),
        "stockings" => aurora_i18n::tr!("outfit-studio-cat-stockings"),
        "hats" => aurora_i18n::tr!("outfit-studio-cat-hats"),
        "gloves" => aurora_i18n::tr!("outfit-studio-cat-gloves"),
        "ears" => aurora_i18n::tr!("outfit-studio-cat-ears"),
        "held" => aurora_i18n::tr!("outfit-studio-cat-held"),
        "weapons" => aurora_i18n::tr!("outfit-studio-cat-weapons"),
        "makeup" => aurora_i18n::tr!("outfit-studio-cat-makeup"),
        "tattoos" => aurora_i18n::tr!("outfit-studio-cat-tattoos"),
        "aos" => aurora_i18n::tr!("outfit-studio-cat-aos"),
        "shoes" => aurora_i18n::tr!("outfit-studio-cat-shoes"),
        "hair" => aurora_i18n::tr!("outfit-studio-cat-hair"),
        "jewelry" => aurora_i18n::tr!("outfit-studio-cat-jewelry"),
        "huds" => aurora_i18n::tr!("outfit-studio-cat-huds"),
        "body" => aurora_i18n::tr!("outfit-studio-cat-body"),
        "head" => aurora_i18n::tr!("outfit-studio-cat-head"),
        "skin" => aurora_i18n::tr!("outfit-studio-cat-skins"),
        "alphas" => aurora_i18n::tr!("outfit-studio-cat-alphas"),
        "other" => aurora_i18n::tr!("outfit-studio-cat-other"),
        other => other,
    }
    .to_string()
}

fn point_label(world: &World, point: u8) -> String {
    if point == 0 {
        return String::new();
    }
    world
        .avatar_lib
        .attach_names
        .get(&point)
        .map(|n| point_name(n).to_string())
        .unwrap_or_else(|| point.to_string())
}

/// "5 min", "3 h", "2 d": how long ago a history state was left.
fn age_label(at: i64, now: i64) -> String {
    let secs = now.saturating_sub(at).max(0);
    if secs < 60 {
        aurora_i18n::tr!("outfit-studio-age-now").to_string()
    } else if secs < 3600 {
        aurora_i18n::tr!("outfit-studio-age-minutes", count = secs / 60)
    } else if secs < 86_400 {
        aurora_i18n::tr!("outfit-studio-age-hours", count = secs / 3600)
    } else {
        aurora_i18n::tr!("outfit-studio-age-days", count = secs / 86_400)
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The outfit folders of My Outfits at every depth, by name.
fn looks(inv: &Inventory) -> Vec<(Uuid, String)> {
    let Some(my) = appearance::system_folder(inv, FT_MY_OUTFITS) else {
        return Vec::new();
    };
    let mut out: Vec<(Uuid, String)> = inv
        .folders
        .values()
        .filter(|f| f.info.type_default == FT_OUTFIT && !f.library && actions::under(inv, f.info.id, my))
        .map(|f| (f.info.id, f.info.name.clone()))
        .collect();
    out.sort_by_cached_key(|(id, name)| (crate::natural_order::key(name), *id));
    out
}

fn filter_key(st: &State, data: &Data) -> String {
    format!(
        "{}|{:?}|{:?}|{}",
        st.search.to_lowercase(),
        st.filter,
        data.view.sort,
        data.view.newest_first
    )
}

/// The wardrobe's items: wearable originals outside the Library and the
/// Trash, the viewer's bridge left out, filtered and sorted. Built at each
/// new search or filter: what takes long is read ahead (`reading::Ahead`),
/// the order of the names, the names as a search reads them and what the
/// rules say of each piece, and is looked up here. Whether a piece shows at
/// all is asked once per folder. Like a new piece (`frame::wardrobe_list`),
/// a new name waits for its reading. Without a reading all of it is asked on
/// the spot, the rules only for the filters that need them.
fn wardrobe_items(inv: &Inventory, data: &Data, st: &State, worn: &HashSet<Uuid>, points: &HashMap<Uuid, u8>) -> Vec<Uuid> {
    type Item = aurora_net::inventory::InvItem;
    let shelf = st.reading.as_ref().and_then(|r| r.ahead.as_ref()).map(|a| &a.shelf);
    let by_name = shelf.map_or_else(|| Cow::Owned(shelf::by_name(inv)), |shelf| Cow::Borrowed(shelf.by_name()));
    let fact = |id: Uuid| {
        let point = points.get(&id).copied();
        shelf.map_or_else(|| shelf::ask(inv, data, id, point), |shelf| shelf.fact(inv, data, id, point))
    };
    let search = search::Search::new(&st.search);
    let mut above = search::Folders::new(inv);
    let mut look = |it: &Item| match shelf.and_then(|shelf| shelf.names(it.id)) {
        Some((name, folders)) => search.look_in(name, || folders),
        None => search.look(&it.name, it.parent, &mut above),
    };
    let trash = appearance::system_folder(inv, FT_TRASH);
    let hidden_folders = model::hidden::hidden_tree(inv, &data.hidden_folders);
    let mut folders: HashMap<Uuid, bool> = HashMap::new();
    let mut shows = |folder: Uuid| {
        *folders.entry(folder).or_insert_with(|| {
            !inv.folders.get(&folder).is_some_and(|f| f.library)
                && !hidden_folders.contains(&folder)
                && !trash.is_some_and(|trash| actions::under(inv, folder, trash))
        })
    };
    let meta = |id: &Uuid| data.items.get(id);
    let skipped = furniture::skipped(inv, data, st, worn);
    let boxes = unpack::skipped(inv, data, st);
    let hidden_cards = data.hidden_card_items();
    let filter = &st.filter;
    let mut list: Vec<(&Item, Option<&model::ItemMeta>, search::Found)> = by_name
        .iter()
        .filter_map(|id| inv.items.get(id))
        .filter(|it| !filter.favorites || meta(&it.id).is_some_and(|m| m.favorite))
        .filter(|it| match filter.worn {
            Some(filter::Wear::Worn) => worn.contains(&it.id),
            Some(filter::Wear::Never) => never_worn(data, worn, it.id),
            None => true,
        })
        .filter_map(|it| look(it).map(|found| (it, found)))
        .filter(|(it, _)| shows(it.parent))
        .filter(|(it, _)| !hidden_cards.contains(&it.id))
        .filter(|(it, _)| !appearance::is_bridge(inv, it.id))
        .filter(|(it, _)| furniture::shows(&skipped, filter, it.id))
        .filter(|(it, _)| unpack::shows(&boxes, filter, data.view.show_unpackers, it.id))
        .filter(|(it, _)| {
            if filter.fits.is_none() && filter.kind.is_none() {
                return true;
            }
            let Some(fact) = fact(it.id) else {
                return false;
            };
            filter.fits.is_none_or(|body| fact.fits(body))
                && match &filter.kind {
                    Some(filter::Kind::Place(place)) => fact.place == *place,
                    Some(filter::Kind::Category(c)) => fact.categories.contains(c),
                    None => true,
                }
        })
        .map(|(it, found)| (it, meta(&it.id), found))
        .collect();
    // the kind and the saved point as `inventory::item_info` reads them
    let flags_type = |it: &Item| (it.flags & 0xff) as u8;
    let point = |it: &Item| {
        points
            .get(&it.id)
            .copied()
            .or((it.asset_type == model::AT_OBJECT).then_some(flags_type(it)))
            .unwrap_or(u8::MAX)
    };
    // each order is stable: equal ones stay in the order of the names. What
    // only its folder names comes after what the search names
    match data.view.sort {
        _ if data.view.newest_first => list.sort_by_key(|(it, _, found)| (*found, Reverse(it.created_at))),
        Sort::Name => list.sort_by_key(|(_, _, found)| *found),
        Sort::Kind => list.sort_by_key(|(it, _, found)| (*found, it.asset_type, flags_type(it))),
        Sort::Point => list.sort_by_key(|(it, _, found)| (*found, point(it))),
        Sort::FavoritesFirst => list.sort_by_key(|(_, m, found)| (*found, !m.is_some_and(|m| m.favorite))),
        Sort::LastWorn => list.sort_by_key(|(_, m, found)| (*found, Reverse(m.and_then(|m| m.last_worn)))),
        Sort::MostWorn => list.sort_by_key(|(_, m, found)| (*found, Reverse(m.map_or(0, |m| m.wear_count)))),
    }
    list.into_iter().map(|(it, ..)| it.id).collect()
}

/// Whether an item was never seen coming on since Aurora counts what is
/// worn, and is not worn now ("Not worn yet").
fn never_worn(data: &Data, worn: &HashSet<Uuid>, id: Uuid) -> bool {
    !worn.contains(&id) && data.items.get(&id).is_none_or(|m| m.wear_count == 0)
}

pub fn show(ctx: &egui::Context, p: &Palette, world: &mut World, st: &mut State, open: &mut bool, pics: &Pics, busy: bool) -> Vec<Request> {
    world.outfit_studio.refresh();
    if !*open {
        world.outfit_studio.unfollow();
        st.queued = None;
        st.side_open = false;
        st.side.big = None;
        st.looks.closed();
        st.mine.forget();
        return Vec::new();
    }
    let mut out = Out::default();
    let mut floater = widgets::Floater::new(
        WINDOW,
        aurora_i18n::tr!("outfit-studio-title"),
        pos2(60.0, 60.0),
        columns::DEFAULT_SIZE,
    )
    .help(aurora_i18n::tr!("outfit-studio-help"));
    floater.min_size = columns::MIN_SIZE;
    let hidden = world.rlva.has("showinv");
    let revision = world.outfit_studio.revision();
    if st.data.as_ref().is_none_or(|(r, _)| *r != revision) {
        st.data = world.outfit_studio.shared().map(|d| (revision, d));
    }
    let data = st.data.as_ref().map(|(_, d)| d.clone());
    if let Some(data) = data.as_deref() {
        extra_icons::prepare(&data.extra_icons);
    }
    st.pictures.update(&world.inventory, std::time::Instant::now());
    // before the window, which draws nothing while it is minimized: what the
    // frame does after it reads the cards too
    let outfit = data.as_deref().map(|data| {
        let outfit = frame::outfit(world, data, revision, st);
        frame::reading(ctx, world, &outfit, st);
        outfit
    });
    // nothing is worn before the cards are known: what goes along with a
    // piece would be missed
    let changing = busy;
    let busy = changing || st.reading.is_none();
    floater.show(ctx, p, open, |ui| {
        if hidden {
            ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-restricted")).color(p.muted));
            return;
        }
        let (Some(data), Some(outfit)) = (data.as_deref(), outfit.as_ref()) else {
            ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-loading")).color(p.muted));
            return;
        };
        if st.tab == 2 {
            top_bar_tabs(ui, p, st);
            category_editor(ui, p, world, st, data, pics);
            return;
        }
        let view = View {
            world,
            data,
            worn: &outfit.worn,
            worn_set: &outfit.set,
            pinned: &outfit.pinned,
            points: outfit.points(),
            pics,
            busy,
            changing,
            textures: world.inventory.can_preview(0),
            outfit,
        };
        if !busy && let Some(q) = st.queued.take() {
            act(&view, &mut out, q.what, q.target, q.add);
        }
        top_bar(ui, p, &view, st, &mut out);
        // the columns on rects of their own (`columns`): their widths follow
        // the window's, and nothing one of them draws can widen it
        let footer = footer::footer_height(st);
        let height = (ui.available_height() - footer).max(200.0).floor();
        let row = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width().floor(), height));
        ui.advance_cursor_after_rect(row);
        let split = columns::Split::of(row, ui.spacing().item_spacing.x);
        wardrobe(
            &mut columns::column(ui, "outfit_studio_wardrobe", split.wardrobe, egui::Align::Min),
            p,
            &view,
            st,
            &mut out,
        );
        columns::divider(ui, p, split.dividers[0]);
        let mut look = columns::column(ui, "outfit_studio_look", split.look, egui::Align::Min);
        // the first-run card takes its own row above the board (`intro::card`)
        intro::card(&mut look, p, view.data, st, &mut out);
        // a side section opened large takes the look's room (`side_big`)
        if side_big::covers(&look, &view, st) {
            side_big::show(&mut look, p, &view, st, &mut out);
        } else {
            board_panel(&mut look, p, &view, st, &mut out);
        }
        columns::divider(ui, p, split.dividers[1]);
        if split.folded {
            columns::rail(ui, p, &view, st, &mut out, split.side);
        } else {
            st.side_open = false;
            side_panel(
                &mut columns::column(ui, "outfit_studio_side", split.side, egui::Align::Min),
                p,
                &view,
                st,
                &mut out,
            );
        }
        footer_line(ui, p, &view, st, &mut out);
        keys::run(ui, &view, st, &mut out);
        tools::once_worn(ui.ctx(), &view, st, &mut out);
        variants::picker(ui, p, &view, st, &mut out);
    });
    if hidden || !*open {
        st.looks.closed();
        st.hidden_list = false;
        st.history_ask = false;
        st.mine.forget();
    } else {
        looks::dialogs(ctx, p, world, busy, st, &mut out);
        hidden::dialog(ctx, p, world, data.as_deref(), st, &mut out);
        history::dialog(ctx, p, &world.inventory, data.as_deref(), st, &mut out);
        if let Some(data) = data.as_deref() {
            my_versions::run(ctx, p, world, data, busy, pics, st, &mut out);
        }
    }
    if let Some(data) = data.as_deref() {
        carried_ghost(ctx, p, world, data, st, pics);
    }
    if let Some(data) = data.as_deref() {
        variants::share(world, data, revision, st, &mut out.edits);
    }
    if !out.edits.is_empty() {
        // one save for the frame: a bulk action of the wardrobe edits many items
        world.outfit_studio.edit(|d| out.edits.into_iter().for_each(|edit| edit.apply(d)));
    }
    if let Some((text, warn)) = out.message {
        st.say(text, warn);
    }
    if out.queue.is_some() {
        st.queued = out.queue;
    }
    if let Some(item) = out.goes_with {
        st.goes_with.follow(item);
    }
    if let Some((item, place)) = out.draw {
        st.draw_next = Some((item, place, std::time::Instant::now()));
    }
    out.requests
}

/// The wardrobe's tabs (Items, Looks, Categories), as wide as the wardrobe
/// column (`top_bar::tabs`).
fn top_bar_tabs(ui: &mut egui::Ui, p: &Palette, st: &mut State) {
    top_bar::tabs(ui, p, st);
}

/// Undo and Shuffle on the left, the name to save the look under joined to
/// its button in the middle, the camera's views and the help on the right,
/// laid out from the bar's own width (`top_bar`).
fn top_bar(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    top_bar::show(ui, p, view, st, out);
}

/// Wears a moment of the history again, an older or a newer one: a step in
/// the list, which keeps every moment (`model::history`).
fn back_to(view: &View, out: &mut Out, to: model::history::Step) {
    let Some(entry) = view.data.moment(to) else {
        return;
    };
    let worn: Vec<Uuid> = view.worn.iter().map(|w| w.item).collect();
    let back = studio_inv::staged_from_history(entry);
    let d = diff::diff(&worn, &back, |id| view.info(id), view.pinned);
    out.requests.push(Request::Back {
        action: studio_inv::force_action(&d),
        to,
    });
    out.message = Some((history::step_text(view, to), false));
}

/// Wears what a drop or a click asks for, or says why not; `target` none:
/// the card went back to the wardrobe, which takes it off. `add`: Shift was
/// held, or a menu row asks for the other way than a click; Always add
/// turns it around (`clash::adds`).
fn act(view: &View, out: &mut Out, what: Carried, target: Option<Spot>, add: bool) {
    // what does not go on is named as the card the user has in hand, not by
    // the version its picture shows
    let card = match &what {
        Carried::Item(id) if !view.worn_set.contains(id) => variants::card_name(view, *id),
        _ => view.label(&what),
    };
    if view.busy {
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-queued", name = card), false));
        out.queue = Some(Queued { what, target, add });
        return;
    }
    let add = clash::adds(view, add);
    let label = view.label(&what);
    match drag::plan(view, &what, target.as_ref(), add) {
        Ok(change) => {
            let taken_off = target.is_none() && matches!(what, Carried::Item(_));
            let mut text = change_text(view, &change, &label, taken_off);
            if let Some(more) = clash::after(view, &what, target.as_ref(), add, &change) {
                text.push(' ');
                text.push_str(&more);
            }
            out.edits.extend(Edit::learnt(&change));
            out.edits.extend(along::put_on(view, &change, &drag::asked(view, &what).0));
            if let Some(action) = studio_inv::board_action(&change) {
                out.requests.push(Request::Change { action, label });
            }
            out.message = Some((text, false));
            if let (Carried::Item(item), Some(_)) = (&what, &target) {
                out.goes_with = Some(*item);
            }
        }
        Err(refusal) => out.message = Some((refusal_text(&card, refusal), true)),
    }
}

/// The line under the board after a change, in plain words.
fn change_text(view: &View, change: &board::Change, label: &str, taken_off: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    if taken_off {
        if !change.remove.is_empty() {
            parts.push(aurora_i18n::tr!("outfit-studio-msg-taken-off", name = view.names(&change.remove)).to_string());
        }
        return parts.join(" ");
    }
    if change.changes_outfit() {
        parts.push(aurora_i18n::tr!("outfit-studio-msg-on", name = label.to_string()).to_string());
        if !change.remove.is_empty() {
            parts.push(along::off_text(view, change));
        }
        if change.kept_body {
            parts.push(aurora_i18n::tr!("outfit-studio-msg-body-stays").to_string());
        } else {
            parts.push(aurora_i18n::tr!("outfit-studio-msg-rest").to_string());
        }
    }
    if let Some((item, place)) = change.learn {
        parts.push(aurora_i18n::tr!("outfit-studio-msg-moved", name = view.name(item), place = place_label(place)).to_string());
    }
    if let Some((item, category)) = &change.tag {
        parts.push(
            aurora_i18n::tr!(
                "outfit-studio-msg-moved",
                name = view.name(*item),
                place = category_label(view.data, category)
            )
            .to_string(),
        );
    }
    parts.join(" ")
}

fn refusal_text(label: &str, refusal: Refusal) -> String {
    match refusal {
        Refusal::WrongPlace { belongs } => aurora_i18n::tr!(
            "outfit-studio-msg-wrong-place",
            name = label.to_string(),
            place = place_label(belongs)
        ),
        Refusal::AlreadyOn => aurora_i18n::tr!("outfit-studio-msg-already-on", name = label.to_string()),
        Refusal::NotWearable => aurora_i18n::tr!("outfit-studio-msg-not-wearable").to_string(),
        Refusal::TooManyAttachments { limit } => aurora_i18n::tr!("outfit-studio-msg-too-many", limit = limit),
        Refusal::TooMuchClothing { limit } => aurora_i18n::tr!("outfit-studio-msg-too-much-clothing", limit = limit),
    }
}

/// Paints `texture` over `rect`, cut to the square's proportions from its middle.
fn paint_cover(ui: &egui::Ui, rect: Rect, texture: &egui::TextureHandle) {
    let [w, h] = texture.size();
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let uv = if w > h {
        let m = (1.0 - h / w) / 2.0;
        Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
    } else {
        let m = (1.0 - w / h) / 2.0;
        Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
    };
    egui::Image::new(texture)
        .uv(uv)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .tint(widgets::PICTURE_TINT)
        .paint_at(ui, rect);
}

fn paint_glyph(ui: &egui::Ui, name: &str, rect: Rect, color: egui::Color32) {
    if let Some(t) = icons::global(name) {
        ui.painter()
            .image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
    }
}

/// The picture of an item: the one taken in the Studio, else its
/// inventory or product picture (`pictures::Pictures`); asked for when it
/// is not loaded yet.
fn item_picture<'a>(st: &mut State, view: &View<'a>, item: Uuid) -> Option<&'a egui::TextureHandle> {
    if let Some(t) = view.pics.photos.get(&item) {
        return Some(t);
    }
    if view.pics.on_disk.contains(&item) {
        st.wanted_photos.insert(item);
    }
    let texture = st.pictures.of_item(view.inv(), item, view.textures)?;
    match view.pics.images.get(&texture) {
        Some(t) => Some(t),
        None => {
            st.wanted_images.insert(texture);
            None
        }
    }
}

/// The picture of a saved look: its own, else its main piece's
/// (`pictures::Pictures::of_look`); kept in `look_pictures` for the dragged
/// look's card (`carried_ghost`).
fn look_picture<'a>(st: &mut State, view: &View<'a>, folder: Uuid) -> Option<&'a egui::TextureHandle> {
    let inv = view.inv();
    if st.look_pictures.as_ref().is_none_or(|(g, _)| *g != inv.generation) {
        st.look_pictures = Some((inv.generation, HashMap::new()));
    }
    let texture = st.pictures.of_look(inv, view.data, folder, view.textures).unwrap_or(Uuid::nil());
    if let Some((_, map)) = st.look_pictures.as_mut() {
        map.insert(folder, texture);
    }
    if texture.is_nil() {
        return None;
    }
    match view.pics.images.get(&texture) {
        Some(t) => Some(t),
        None => {
            st.wanted_images.insert(texture);
            None
        }
    }
}

/// The icon a card without a picture shows, in the inventory's colours: the
/// one a word of its name gives it (`extra_icons`), else the one of its
/// kind; a HUD shows the HUDs' own (`cards::hud`), not the box of any object.
fn item_glyph(inv: &Inventory, id: Uuid, p: &Palette) -> (&'static str, egui::Color32) {
    let Some(it) = inv.items.get(&id) else {
        return ("Inv_Invalid", p.muted);
    };
    let (kind, color) = if cards::hud(it, None) {
        (cards::HUD_ICON, p.violet_light)
    } else {
        (
            inventory::item_icon(it.asset_type, it.inv_type, it.flags),
            inventory::item_icon_color(it.asset_type, it.inv_type, p),
        )
    };
    (extra_icons::of(it).unwrap_or(kind), color)
}

/// The square a card's picture takes: the whole top of the card, edge to
/// edge; the name goes under it.
fn card_picture(rect: Rect) -> Rect {
    Rect::from_min_size(rect.min, Vec2::splat(rect.width()))
}

/// A card of the wardrobe: its picture over the whole top of the card (a
/// placeholder without one), its name under it on two lines broken at its
/// spaces (`cards::paint_name`), the picture's badges in its top-left
/// corner (`cards::badges`: HUD, alpha, versions, favourite, rights); worn,
/// an accent along the picture's foot and a round check at its top right.
/// Under the pointer it lifts (the raised face, a soft outline); pressed,
/// it settles under a light veil; carried away, it stays dimmed where it
/// was. Picked in the wardrobe's selection (`select`): an accent face, a
/// light outline and a square check, apart from the worn mark's round one.
#[allow(clippy::too_many_arguments)]
fn paint_card(
    ui: &egui::Ui,
    p: &Palette,
    view: &View,
    rect: Rect,
    id: Uuid,
    picture: Option<&egui::TextureHandle>,
    name: &str,
    worn: bool,
    selected: bool,
    resp: &egui::Response,
) {
    let painter = ui.painter_at(rect);
    let radius = ui.visuals().window_corner_radius;
    let hovered = resp.hovered();
    let face = match (selected, hovered) {
        (true, true) => p.violet.gamma_multiply(0.4),
        (true, false) => p.violet.gamma_multiply(0.28),
        (false, true) => p.raised,
        (false, false) => p.field,
    };
    painter.rect_filled(rect, radius, face);
    let pic = card_picture(rect);
    match picture {
        Some(t) => cards::paint_picture(ui, pic, t),
        None => placeholder::paint(ui, p, pic, name, view.glyph(id, p)),
    }
    cards::paint_name(&painter, p, rect, pic, name);
    cards::badges(ui, p, view, id, pic);
    cards::contents(ui, p, view, id, pic, worn);
    if picture.is_some() && !selected {
        extra_icons::corner(ui, p, view, id, pic, worn);
    }
    let side = cards::badge_side(rect.width());
    let inset = 5.0 + side / 2.0;
    if worn {
        // as under an active tab
        let bar = Rect::from_min_max(pos2(pic.left(), pic.bottom() - cards::WORN_BAR), pic.max);
        painter.rect_filled(bar, 0.0, p.violet);
        let center = pos2(pic.right() - inset, pic.top() + inset);
        painter.circle_filled(center, side / 2.0 + 1.5, p.panel);
        painter.circle_filled(center, side / 2.0, p.violet);
        paint_glyph(ui, "check", Rect::from_center_size(center, Vec2::splat(side * 0.66)), p.on_accent);
    }
    if selected {
        painter.rect_stroke(rect, radius, egui::Stroke::new(2.0, p.violet_light), egui::StrokeKind::Inside);
        let foot = if worn { cards::WORN_BAR } else { 0.0 };
        let badge = Rect::from_center_size(pos2(pic.right() - inset, pic.bottom() - foot - inset), Vec2::splat(side));
        painter.rect_filled(badge, widgets::inner_radius(ui.visuals()), p.panel);
        paint_glyph(ui, "square-check-filled", badge.shrink(1.0), p.violet_light);
    } else if hovered {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
    }
    // the veil goes over everything, the marks included: the whole card
    // settles under the press, and the one carried away stays a shadow
    if resp.dragged() {
        painter.rect_filled(rect, radius, p.panel.gamma_multiply(0.55));
    } else if resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, radius, p.panel.gamma_multiply(0.18));
    }
}

/// What the wardrobe's cards were last shown for: a new search, filter or
/// order starts them at the top again, wherever the last list was scrolled.
#[derive(Default)]
struct Seen {
    search: Option<String>,
    filter: Option<Filter>,
    sort: Option<(Sort, bool)>,
}

impl Seen {
    fn changed(&mut self, search: &String, filter: &Filter, sort: (Sort, bool)) -> bool {
        turned(&mut self.search, search) | turned(&mut self.filter, filter) | turned(&mut self.sort, &sort)
    }
}

/// Whether `now` is another than `last`, which it takes the place of; not
/// the first time.
fn turned<T: Clone + PartialEq>(last: &mut Option<T>, now: &T) -> bool {
    if last.as_ref() == Some(now) {
        return false;
    }
    last.replace(now.clone()).is_some()
}

/// Lays `count` cards of `size` out in rows that fill the width to its edge
/// (`cards::layout`), as much room between rows as between cards; only the
/// rows in sight drawn. A cell is a card's square picture and the room of
/// its name below it. `top` shows the first row: another list than the one
/// it was scrolled in (`Seen`).
fn grid_sized(
    ui: &mut egui::Ui,
    salt: &str,
    count: usize,
    size: model::CardSize,
    top: bool,
    mut cell: impl FnMut(&mut egui::Ui, Rect, usize),
) {
    let (lay, height) = {
        let ui: &egui::Ui = ui;
        let lay = cards::layout(
            ui.available_width(),
            ui.available_height(),
            widgets::scroll_strip(ui),
            count,
            size,
            |card| cards::name_height(ui, card),
        );
        (lay, lay.card + cards::name_height(ui, lay.card))
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let mut area = crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false]);
        if top {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show_rows(ui, height, lay.rows, |ui, range| {
            for row in range {
                let (row_rect, _) = ui.allocate_exact_size(Vec2::new(lay.width, height), Sense::hover());
                for col in 0..lay.columns {
                    let index = row * lay.columns + col;
                    if index >= count {
                        break;
                    }
                    let rect = Rect::from_min_size(
                        row_rect.min + Vec2::new(col as f32 * (lay.card + CARD_GAP), 0.0),
                        Vec2::new(lay.card, height),
                    );
                    cell(ui, rect, index);
                }
            }
        });
    });
}

fn wardrobe(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    // the inbox takes the whole column while it is open (`inbox`)
    if inbox::show(ui, p, view, st, out) {
        return;
    }
    top_bar_tabs(ui, p, st);
    let rect = ui.available_rect_before_wrap();
    if st.tab == 1 {
        look_wardrobe(ui, p, view, st, out);
    } else {
        item_wardrobe(ui, p, view, st, out);
    }
    // a worn item carried from the board comes off here: the wardrobe shows
    // a Take off zone for as long as it is carried, unless a look opened
    // there takes it in (`look_edit`)
    if !looks::takes_drops(st) {
        drag::take_off_zone(ui, p, view, out, rect);
    }
}

fn item_wardrobe(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let data = view.data;
    let area = ui.available_rect_before_wrap();
    filters::bar(ui, p, view, st, out);
    ui.add_space(4.0);
    if st.reading.is_none() {
        ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-loading")).color(p.muted));
        return;
    }
    let list = frame::wardrobe_list(ui.ctx(), view, st);
    if list.is_empty() {
        filters::nothing_found(ui, p, view, st);
        return;
    }
    select::escape(ui, st, area);
    let size = data.view.card_size;
    // the bar of the picked cards sits under them, so that picking the
    // first one moves no card away from the pointer
    let room = ui.available_rect_before_wrap();
    let (cards_area, picked) = select::split(st, room);
    let top = st.seen.changed(&st.search, &st.filter, (data.view.sort, data.view.newest_first));
    let mut cards_ui = ui.new_child(egui::UiBuilder::new().id_salt("outfit_studio_cards").max_rect(cards_area));
    grid_sized(&mut cards_ui, "outfit_studio_items", list.len(), size, top, |ui, rect, index| {
        let id = list[index];
        let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_card", id)), Sense::click_and_drag());
        let worn = view.worn_set.contains(&id);
        let selected = st.selection.contains(id);
        let picture = item_picture(st, view, id);
        let name = variants::card_name(view, id);
        paint_card(ui, p, view, rect, id, picture, &name, worn, selected, &resp);
        let tip = if worn {
            aurora_i18n::tr!("outfit-studio-worn-tip")
        } else {
            clash::card_tip(view)
        };
        let resp = preview::item_tooltip(resp, p, view, st, id, tip);
        if resp.drag_started() {
            egui::DragAndDrop::set_payload(
                ui.ctx(),
                Carry {
                    what: select::carried(&st.selection, id),
                    from_board: false,
                },
            );
        }
        // Ctrl and Shift pick cards; a plain click wears the card
        if resp.clicked() && !st.selection.click(&list, id, ui.input(|i| i.modifiers)) && !variants::click(ui, view, st, out, id, rect) {
            if worn {
                let text = aurora_i18n::tr!("outfit-studio-msg-already-on", name = view.name(id));
                out.message = Some((text, false));
            } else if let Some(spot) = view.spot(id) {
                act(view, out, Carried::Item(id), Some(spot), false);
            }
        }
        item_menu(&resp, p, view, st, out, id);
        demo::on_card(ui, p, view, st, out, id, &name, rect);
    });
    cards::zoom(ui, size, out, cards_area);
    if let Some(rect) = picked {
        select::bar(ui, p, view, st, out, rect);
    }
    ui.advance_cursor_after_rect(room);
}

/// The menu of an item, on its card or on the board (`menus::item`); it
/// reads no window state.
fn item_menu(resp: &egui::Response, p: &Palette, view: &View, st: &mut State, out: &mut Out, id: Uuid) {
    let _ = st;
    menus::item(resp, p, view, out, id);
}

/// The worn outfit on its places: hair, top, bottom and dress on the left,
/// the body, shoes, jewellery and accessories on the right, the user's own
/// places taking turns under them, and the spotlight between the columns
/// on a wide board. Each place is as tall as what it holds asks
/// (`board_layout`); when even the compact heights do not fit, the board
/// scrolls rather than leave a place out of sight.
fn board_panel(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let places = view.places();
    let own = view.own();
    let pieces = places
        .iter()
        .filter(|(place, _)| place.on_board())
        .map(|(_, items)| items.len())
        .sum::<usize>()
        + own.iter().map(|(_, items)| items.len()).sum::<usize>();
    board_layout::header(ui, p, pieces);
    ui.add_space(4.0);
    let items_of = |spot: &Spot| match spot {
        Spot::Place(place) => places.get(place).cloned().unwrap_or_default(),
        Spot::Own(id) => own
            .iter()
            .find(|(c, _)| c == id)
            .map(|(_, items)| items.clone())
            .unwrap_or_default(),
    };
    if let Some(spot) = st.open_place.clone() {
        if matches!(&spot, Spot::Own(id) if !own.iter().any(|(c, _)| c == id)) {
            st.open_place = None;
        } else {
            let items = items_of(&spot);
            open_place(ui, p, view, st, out, &spot, &items);
            return;
        }
    }
    let area = ui.available_rect_before_wrap();
    // the fixed places of each column, then the own ones taking turns under
    // them, left first: a place keeps its column whatever is worn
    let mut columns: [Vec<(Spot, Vec<Uuid>)>; 2] = [Vec::new(), Vec::new()];
    for (column, list) in columns.iter_mut().zip([Place::LEFT, Place::RIGHT]) {
        for place in list {
            let spot = Spot::Place(place);
            let items = items_of(&spot);
            column.push((spot, items));
        }
    }
    for (i, (id, items)) in own.iter().enumerate() {
        columns[i % 2].push((Spot::Own(id.clone()), items.clone()));
    }
    // one scroll area in every case: it shows no bar while the places fit
    let shown = crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_board")
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            let width = ui.available_width();
            let across = board_layout::Columns::across(width);
            let landing = drag::carried(ui.ctx(), view).map(|carry| drag::of(ui.ctx(), view, &carry, letting_go(ui, view).add));
            let open = |spot: &Spot| {
                let takes = landing.as_ref().is_some_and(|l| l.takes(spot));
                board_layout::opening(ui.ctx(), spot, takes)
            };
            let needs = |list: &[(Spot, Vec<Uuid>)]| {
                list.iter()
                    .map(|(spot, items)| {
                        board_layout::need_of(
                            spot,
                            items.len(),
                            across.column,
                            if board_layout::slim(spot) { open(spot) } else { 0.0 },
                        )
                    })
                    .collect::<Vec<_>>()
            };
            let (heights, total) = board_layout::heights(&needs(columns[0].as_slice()), &needs(columns[1].as_slice()), area.height());
            let (content, _) = ui.allocate_exact_size(Vec2::new(width, total), Sense::hover());
            // the scroll area clips only up and down: the board's sides bound the rest
            let visible = ui.clip_rect().intersect(area);
            let mut shown: Vec<Rect> = Vec::new();
            for (side, (list, sizes)) in columns.iter().zip(&heights).enumerate() {
                let left = content.left() + if side == 0 { 0.0 } else { across.right() };
                let mut top = content.top();
                for ((spot, items), height) in list.iter().zip(sizes) {
                    let rect = Rect::from_min_size(pos2(left, top), Vec2::new(across.column, *height));
                    top += height + board_layout::GAP;
                    // a place scrolled out of sight is not drawn
                    if rect.intersects(visible) {
                        tile(ui, p, view, st, out, rect, spot, items);
                        shown.push(rect.intersect(visible));
                    }
                }
            }
            if across.middle > 0.0 {
                // the middle stays in sight while the places scroll
                let rect = Rect::from_min_size(
                    pos2(content.left() + across.middle_left(), content.top() + viewport.top()),
                    Vec2::new(across.middle, viewport.height()),
                );
                spotlight::panel(ui, p, view, st, out, rect);
            }
            board_layout::carry_scroll(ui, visible, content);
            shown
        })
        .inner;
    if ui
        .ctx()
        .pointer_latest_pos()
        .is_some_and(|pos| !shown.iter().any(|rect| rect.contains(pos)))
    {
        drop_target(ui, p, view, out, area, None);
    }
}

/// One place of the board: its header (`board_layout::tile_header`), the
/// pictures of what it holds as large as lets every one of them show
/// (`tile_grid::fit`), each with a cross to take it off and its name under
/// it once the pictures are big enough; on a tile too low for that, the
/// names beside the pictures when the width allows (`board_layout::Beside`),
/// else in a band over a picture-less piece's foot. An empty place says
/// what to drop on it. A drop target for cards. The body has a tile of its
/// own (`body_tile`).
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, spot: &Spot, items: &[Uuid]) {
    if *spot == Spot::Place(Place::Body) {
        return body_tile::tile(ui, p, view, st, out, rect, items);
    }
    let line = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(tile_grid::NAME_SIZE)));
    let painter = ui.painter_at(rect.expand(2.0));
    let radius = ui.visuals().window_corner_radius;
    painter.rect_filled(rect, radius, p.field);
    let label = view.spot_label(spot);
    let reserve = board_layout::header_reserve(spot);
    let (header, cut) = board_layout::tile_header(ui, &painter, p, rect, spot_icon(spot), &label, items.len(), reserve);
    let body = Rect::from_min_max(pos2(rect.left() + 8.0, header.bottom() + 6.0), rect.max - Vec2::splat(8.0));
    filters::from_place(ui, p, st, spot, if items.is_empty() { rect } else { body }, rect);
    if items.is_empty() {
        let hint = board_layout::empty_hint(view, spot);
        board_layout::empty_place(ui, &painter, p, body, spot_icon(spot), &hint);
        board_layout::slim_hint(ui, &painter, p, header, body, reserve, &label, &hint);
    }
    let mut fit = tile_grid::fit(body.width(), body.height(), items.len(), line);
    let cut_name = |id: &Uuid| board_layout::cut_under(&painter, p, view.name_ref(*id), fit.side, fit.name_lines);
    if fit.name_lines > 0 && items.iter().any(cut_name) {
        fit = fit.spread(body.width());
    }
    let beside = if fit.name_lines == 0 && !items.is_empty() {
        board_layout::beside(body.width(), body.height(), items.len(), fit.side)
    } else {
        None
    };
    let origin = fit.origin(body, fit.cells(items.len()));
    let shown = match beside {
        Some(beside) => {
            for (i, id) in items.iter().enumerate() {
                let (pic, room) = beside.cell(body, i);
                board_thumb(ui, p, view, st, out, pic, *id);
                board_layout::piece_label(ui, &painter, p, view, room, *id);
            }
            items.len()
        }
        None => {
            for (i, id) in items.iter().take(fit.shown).enumerate() {
                let r = fit.cell(origin, i);
                board_thumb_band(ui, p, view, st, out, r, *id, fit.name_lines == 0);
                if fit.name_lines > 0 {
                    let width = fit.name_width(body.width(), items.len());
                    board_layout::name_under(&painter, p, r, width, &view.name(*id), fit.name_lines);
                }
            }
            fit.shown
        }
    };
    if shown < items.len() {
        let r = fit.cell(origin, shown);
        let more = ui
            .interact(r, egui::Id::unique(("outfit_studio_more", spot)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        painter.rect_filled(
            r,
            ui.visuals().widgets.inactive.corner_radius,
            if more.hovered() { p.violet } else { p.raised },
        );
        painter.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            format!("+{}", items.len() - shown),
            egui::FontId::proportional((r.width() * 0.3).clamp(13.0, 22.0)),
            if more.hovered() { p.on_accent } else { p.ink },
        );
        let tip = format!(
            "{}\n{}",
            aurora_i18n::tr!("outfit-studio-show-all", count = items.len()),
            view.names(&items[shown..])
        );
        if more.on_hover_text(tip).clicked() {
            st.open_place = Some(spot.clone());
        }
    }
    shuffle::lock(ui, p, st, spot, header);
    place_lock::on_tile(ui, p, view, out, spot, header);
    board_layout::opener(ui, st, spot, header, reserve, &label, cut, items.len());
    drop_target(ui, p, view, out, rect, Some(spot.clone()));
}

/// A place opened over the whole look: every item it holds as a large card
/// (`place_view`), taken off, dragged or worn elsewhere like on the small
/// place; still a drop target for that place.
#[allow(clippy::too_many_arguments)]
fn open_place(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, spot: &Spot, items: &[Uuid]) {
    place_view::show(ui, p, view, st, out, spot, items);
}

/// A worn piece on the look: its picture (or its placeholder) with the
/// badges of the wardrobe's cards (`cards::badges`: a HUD is marked
/// everywhere), dimmed with a small mark while an object of the outfit is
/// not on the avatar yet, the cross to take it off on hover, dragged back
/// to the wardrobe, its preview as tooltip and its menu.
fn board_thumb(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, id: Uuid) {
    board_thumb_band(ui, p, view, st, out, rect, id, false);
}

/// `board_thumb`; `band`: the piece's name shows nowhere around the picture
/// (a small picture of a crowded place), so a band over its foot carries
/// it, always on a small placeholder, under the pointer on the rest
/// (`board_layout::wants_band`).
#[allow(clippy::too_many_arguments)]
fn board_thumb_band(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, id: Uuid, band: bool) {
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_thumb", id)), Sense::click_and_drag());
    if resp.hovered() {
        st.goes_with.hover(id);
    }
    let painter = ui.painter_at(rect.expand(1.0));
    let radius = ui.visuals().widgets.inactive.corner_radius;
    painter.rect_filled(rect, radius, if resp.hovered() { p.raised } else { p.panel });
    let name = view.name(id);
    let pic = rect.shrink(2.0);
    let pictured = board_layout::paint_piece(ui, p, view, st, pic, id, &name);
    cards::badges(ui, p, view, id, pic);
    let banded = band && board_layout::wants_band(pictured, resp.hovered(), pic.width());
    if banded {
        board_layout::name_band(ui, p, pic, &name);
    } else if pictured {
        extra_icons::corner(ui, p, view, id, pic, false);
    }
    if resp.hovered() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        // as on the wardrobe's cards
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
    }
    let info = view.info(id);
    // an object linked in the outfit that is not on the avatar: still on its
    // way, or given up on after it was asked for again (`State::missing`)
    let missing = st.missing.contains(&id);
    let arriving = !missing && info.as_ref().is_some_and(|it| it.is_attachment()) && !view.points.contains_key(&id);
    if missing || arriving {
        painter.rect_filled(rect.shrink(2.0), radius, p.panel.gamma_multiply(0.55));
        let r = (rect.width() * 0.09).clamp(7.0, 11.0);
        // over the band that names a small piece, not on it
        let foot = if banded { board_layout::BAND } else { 0.0 };
        let center = pos2(rect.left() + r + 4.0, rect.bottom() - foot - r - 4.0);
        painter.circle_filled(center, r, p.panel);
        let (icon, color) = if missing {
            ("alert-triangle-filled", p.warn)
        } else {
            ("hourglass-filled", p.muted)
        };
        paint_glyph(ui, icon, Rect::from_center_size(center, Vec2::splat(r * 1.3)), color);
    }
    let removable = info.is_some_and(|it| !it.is_bodypart()) && !view.pinned.contains(&id);
    if removable && resp.contains_pointer() {
        st.hovered_thumb = Some(id);
    }
    if removable && resp.hovered() {
        // a little larger on a large picture, kept clear of its corner
        let side = (rect.width() * 0.15).clamp(16.0, 22.0);
        let inset = side / 2.0 + (side - 16.0) / 2.0;
        let cross = Rect::from_center_size(pos2(rect.right() - inset, rect.top() + inset), Vec2::splat(side));
        let x = ui.interact(cross, egui::Id::unique(("outfit_studio_off", id)), Sense::click());
        painter.circle_filled(cross.center(), side / 2.0, if x.hovered() { p.danger } else { p.panel });
        paint_glyph(ui, "x", cross.shrink(side * 0.19), p.ink);
        let off = keys::tip(ui.ctx(), aurora_i18n::tr!("outfit-studio-take-off"), keys::Command::TakeOff);
        if x.on_hover_text(off).clicked() {
            act(view, out, Carried::Item(id), None, false);
        }
    }
    let state = if missing {
        aurora_i18n::tr!("outfit-studio-thumb-missing")
    } else if arriving {
        aurora_i18n::tr!("outfit-studio-thumb-arriving")
    } else {
        ""
    };
    let tip = if removable {
        aurora_i18n::tr!("outfit-studio-preview-board-tip")
    } else {
        ""
    };
    let hint = [state, tip].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    let resp = preview::item_tooltip(resp, p, view, st, id, &hint);
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            Carry {
                what: Carried::Item(id),
                from_board: true,
            },
        );
    }
    item_menu(&resp, p, view, st, out, id);
}

/// How letting go now would wear what is carried.
struct LettingGo {
    /// The place a picture of the history goes back to (`history::adding`).
    adding: Option<Spot>,
    /// Shift held, or what stands for it with that picture.
    shift: bool,
    /// The piece goes on beside what the place holds.
    add: bool,
}

fn letting_go(ui: &egui::Ui, view: &View) -> LettingGo {
    let adding = history::adding(ui.ctx(), view);
    let shift = match &adding {
        Some(spot) => history::adds_with(view, spot),
        None => ui.input(|i| i.modifiers.shift),
    };
    let add = clash::adds(view, shift);
    LettingGo { adding, shift, add }
}

/// A place under a dragged card, look, selection or inventory item: the
/// strong accent when the drop works, red with the reason in a pill when it
/// does not; worn on release. Out of the pointer's way, the place the carried
/// thing lands on by itself (an item's own place; the board for a look or a
/// selection) is outlined softly (`drag`), so where it goes shows from the
/// first moment of the drag. A place that letting go would take a piece off
/// besides the swap of the place under the pointer shows it in the warning
/// colour (`clash`). `place` none is the board around the places: an item
/// goes to its own place, a look or a folder is worn whole. A picture of the
/// history goes to its own place too, wherever it is let go of, and always
/// beside what is worn (`history::adding`). The marks are painted over
/// `rect`, after what the place shows.
fn drop_target(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, rect: Rect, place: Option<Spot>) {
    if !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        return;
    }
    let Some(carry) = drag::carried(ui.ctx(), view) else {
        return;
    };
    let LettingGo { adding, shift, add } = letting_go(ui, view);
    if !ui.rect_contains_pointer(rect) {
        let landing = drag::of(ui.ctx(), view, &carry, add);
        landing.hint(ui, p, rect, place.as_ref());
        clash::mark(ui, p, view, rect, place.as_ref(), &landing.off);
        return;
    }
    let around = place.is_none() || (adding.is_some() && adding != place);
    // a worn piece let go of between the places stays where it is
    if carry.from_board && around {
        return;
    }
    let place = match (&carry.what, adding.clone().or(place)) {
        (_, Some(place)) => place,
        (Carried::Item(id), None) => match view.spot(*id) {
            Some(place) => place,
            None => return,
        },
        (_, None) => Spot::Place(Place::Top),
    };
    let released = ui.input(|i| i.pointer.any_released());
    // a piece of the board back on its own place: nothing to wear, nothing to say
    if carry.from_board && matches!(&carry.what, Carried::Item(id) if view.spot(*id).as_ref() == Some(&place)) {
        drag::say(ui.ctx(), None);
        clash::tell(ui.ctx(), &clash::Off::default());
        if released {
            egui::DragAndDrop::clear_payload(ui.ctx());
        }
        return;
    }
    // the ghost reads the carried thing's name from the landing
    // (`drag::ghost_text`), even where this is the only place drawn
    drag::of(ui.ctx(), view, &carry, add);
    let under = drag::under(ui.ctx(), view, &carry, add, &place);
    drag::say_warned(ui.ctx(), under.line.clone(), &under.off);
    let ok = under.planned.is_ok();
    let strength = if !around && (!ok || under.changes()) {
        drag::Strength::Strong
    } else {
        drag::Strength::Outline
    };
    drag::paint(ui, p, rect, strength, ok);
    inventory::drag::feedback(ui.ctx(), if ok { egui::CursorIcon::Copy } else { egui::CursorIcon::NotAllowed });
    if !around && let Err(refusal) = &under.planned {
        drag::refusal_pill(ui, p, rect, &drag::short_refusal(*refusal));
    }
    clash::hovered(ui, p, rect, &under.off, !around);
    if released {
        // the wardrobe's picked cards go on whole too, a selection of the
        // inventory window piece by piece
        let cards = drag::ghost_says(ui.ctx()) || matches!(&carry.what, Carried::Item(_));
        egui::DragAndDrop::clear_payload(ui.ctx());
        // `act` turns Shift around under Always add, as `add` was above; a
        // product's card goes on whole (`variants::dropped`), a piece of the
        // history alone
        let alone = match &carry.what {
            Carried::Item(id) if adding.is_some() => Some(*id),
            _ => None,
        };
        if let Some(id) = alone.filter(|_| !view.busy) {
            history::add(view, out, &[id]);
        } else if alone.is_some() || carry.from_board || !cards || !variants::dropped(ui.ctx(), view, out, &carry.what, &place, shift, rect)
        {
            act(view, out, carry.what, Some(place), shift);
        }
    }
}

/// The carried card under the pointer: its picture (or its placeholder) with
/// a badge counting the selection, its name, and what letting go does where
/// the pointer is ("Put on Top", "Replaces Boots"), from the plan the places
/// made this frame (`drag`).
fn carried_ghost(ctx: &egui::Context, p: &Palette, world: &World, data: &Data, st: &mut State, pics: &Pics) {
    let Some(carry) = egui::DragAndDrop::payload::<Carry>(ctx) else {
        return;
    };
    let Some(pointer) = ctx.pointer_latest_pos() else {
        return;
    };
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    let inv = &world.inventory;
    let (picture, name, glyph, count) = match &carry.what {
        Carried::Item(id) => {
            let texture = pics
                .photos
                .get(id)
                .or_else(|| st.pictures.of_item(inv, *id, inv.can_preview(0)).and_then(|t| pics.images.get(&t)));
            (
                texture,
                inv.items.get(id).map(|i| i.name.clone()).unwrap_or_default(),
                item_glyph(inv, *id, p),
                1,
            )
        }
        Carried::Look(folder) => (
            st.look_pictures
                .as_ref()
                .and_then(|(_, m)| m.get(folder))
                .and_then(|t| pics.images.get(t)),
            inv.folders.get(folder).map(|f| f.info.name.clone()).unwrap_or_default(),
            ("Inv_LookFolderClosed", p.violet_light),
            1,
        ),
        Carried::Items(ids) => {
            // the wardrobe's selection: its first card, and how many come along
            let Some(first) = ids.first() else {
                return;
            };
            let texture = pics.photos.get(first).or_else(|| {
                st.pictures
                    .of_item(inv, *first, inv.can_preview(0))
                    .and_then(|t| pics.images.get(&t))
            });
            (
                texture,
                aurora_i18n::tr!("outfit-studio-selected", count = ids.len()),
                item_glyph(inv, *first, p),
                ids.len(),
            )
        }
    };
    let outfit = Arc::clone(&st.outfit);
    let corner = match &carry.what {
        Carried::Item(id) => extra_icons::corner_icon(&View::kept(world, data, pics, &outfit, false), *id),
        _ => None,
    };
    let (label, line) = drag::ghost_text(ctx, &carry);
    let (warn, along) = drag::ghost_warn(ctx, &carry);
    let card = drag::Ghost {
        picture,
        corner,
        glyph,
        name: label.filter(|l| !l.is_empty()).unwrap_or(name),
        count,
        warn,
        along,
    };
    drag::ghost(ctx, p, pointer + Vec2::new(16.0, 14.0), &card, line.as_ref());
}

/// The worn alpha layers, each with a switch; the worn HUDs, each with a
/// button to take it off, and all of them at once; the pieces that go with
/// the last one put on (`sets`); the history, in the height left: one under
/// the other, or as tabs in a low window (`side::panel`).
fn side_panel(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    sets::update(ui, view, st);
    side::panel(ui, p, view, st, out);
}

/// The line under the board: what the last change did or why a drop did
/// nothing, as a pill that fades once read; a spinner while a wear is on its
/// way; the objects that never arrived, with Try again (`footer`).
fn footer_line(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    footer::line(ui, p, view, st, out);
}

/// The Categories tab (`categories`): the user's categories and the
/// built-in ones, and the chosen one's name, own place, rules and items.
fn category_editor(ui: &mut egui::Ui, p: &Palette, world: &mut World, st: &mut State, data: &Data, pics: &Pics) {
    categories::tab(ui, p, world, st, data, pics);
}

/// The rules that sort items into `category`, as sentences, and the rule
/// builder (`categories`).
fn rules(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, changes: &mut Vec<categories::Change>, category: &str) {
    categories::rule_list(ui, p, view, st, changes, category);
}

/// What the photo mode asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoAction {
    Take,
    Reframe,
    Cancel,
    /// Photos in one go: on to the next piece without a photo of this one.
    Skip,
    /// Photos in one go: the run ends here (Stop, or Escape).
    Stop,
}

/// The photo mode of an item, the Studio set aside, like a camera's
/// viewfinder (`photo.rs`): the square the photo takes clear over the
/// world (a square photo keeps the window's height of view,
/// `Camera::photo_proj`) with the rule of thirds and corner marks, the rest
/// veiled, the item's name over it, and beside it how to move the camera,
/// why the last photo failed and the shutter. The user frames the photo;
/// nothing is taken before Take (or Enter). `taking`: the photo is being
/// drawn or saved. `run`: the photos in one go (`photos`), whose photos
/// are taken by themselves once the camera rests: the bar then counts the
/// pieces, with Skip and Stop.
pub fn photo_mode(
    ctx: &egui::Context,
    p: &Palette,
    name: &str,
    taking: bool,
    error: &str,
    run: Option<&model::photo_batch::Batch>,
) -> Option<PhotoAction> {
    photo::show(ctx, p, name, taking, error, run)
}

/// Whether the photo mode takes this press (Enter takes, Escape cancels),
/// asked by the app while the photo mode is up, before the world's
/// bindings and the nearby chat see it. `mods` is the viewer's shortcut
/// mask.
pub fn photo_takes_key(ctx: &egui::Context, code: winit::keyboard::KeyCode, mods: crate::keybinds::Mods) -> bool {
    photo::takes_key(ctx, code, mods)
}
