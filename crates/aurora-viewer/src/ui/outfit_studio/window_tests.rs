//! The window drawn over an inventory big enough to be read on a thread of
//! its own (`model::reading`): what the user does before a reading is there
//! must come out as if it had been.

use super::*;
use crate::ui::icons::Icons;
use crate::world::inventory::{FetchState, Folder};
use crate::world::outfit_studio::{my_versions as own, reading, store::Store};
use aurora_net::inventory::{InvFolder, InvItem};
use std::sync::LazyLock;

pub(super) const DRESS: &str = "Vela Dress - Legacy Perky - M";
pub(super) const HUD: &str = "Vela Dress - HUD";
pub(super) const ALPHA: &str = "Vela Dress - Alpha";

/// The icons, loaded once for these tests as the viewer does when it starts:
/// without them the menu buttons show the words of their tooltips
/// (`widgets::icon_menu`), and the search row is wider than its column.
static ICONS: LazyLock<Icons> = LazyLock::new(|| Icons::load(&egui::Context::default(), None));

pub(super) struct Studio {
    ctx: egui::Context,
    pub world: World,
    pub st: State,
    /// The modifiers held.
    modifiers: egui::Modifiers,
}

impl Studio {
    /// The demo's outfit and products with `worn` of them on, the top and
    /// the bottom off (a dress takes them off), among more items than a frame
    /// reads by itself.
    pub fn new(worn: &[&str]) -> Self {
        LazyLock::force(&ICONS);
        let ctx = egui::Context::default();
        crate::theme::Theme::default().apply(&ctx, 1.0);
        let mut world = World::new(Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        world.agent_id = crate::demo::DEMO_AGENT;
        let agent = world.agent_id;
        let inv = &mut world.inventory;
        inv.background_idle = true;
        appearance::seed_demo(inv, agent);
        model::demo::seed(inv, agent);
        appearance::seed_demo_many(inv, agent, 1);
        let cof = appearance::cof(inv).expect("the demo's outfit");
        let mut links = appearance::folder_links(inv, cof);
        // (named in the language of the PC the tests run on, where the look
        // they are from may have the jacket's name: `named` finds either)
        let clothes = [
            aurora_i18n::tr!("world-appearance-leather-jacket-2"),
            aurora_i18n::tr!("world-appearance-black-pants"),
        ];
        links.retain(|link| {
            let worn = inv.items.get(&link.target);
            !worn.is_some_and(|it| clothes.iter().any(|name| it.name == *name))
        });
        links.extend(worn.iter().map(|name| appearance::item_link(&inv.items[&named(inv, name)])));
        appearance::demo_replace(inv, agent, cof, &links);
        assert!(inv.items.len() > reading::SMALL, "read on a thread");
        world.outfit_studio = Store::in_memory(Data {
            intro_seen: true,
            ..Default::default()
        });
        Self {
            ctx,
            world,
            st: State::default(),
            modifiers: egui::Modifiers::NONE,
        }
    }

    pub fn id(&self, name: &str) -> Uuid {
        named(&self.world.inventory, name)
    }

    pub fn frame(&mut self) -> Vec<Request> {
        self.frame_with(Vec::new())
    }

    /// A left click at `at`, over the frames it takes.
    fn click(&mut self, at: egui::Pos2) {
        self.click_with(at, egui::Modifiers::NONE);
    }

    fn click_with(&mut self, at: egui::Pos2, modifiers: egui::Modifiers) {
        self.modifiers = modifiers;
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        self.frame_with(vec![egui::Event::PointerMoved(at)]);
        self.frame_with(vec![button(true)]);
        self.frame_with(vec![button(false)]);
        self.modifiers = egui::Modifiers::NONE;
        self.frame();
    }

    fn frame_with(&mut self, mut events: Vec<egui::Event>) -> Vec<Request> {
        events.insert(0, egui::Event::ModifiersChanged(self.modifiers));
        let (images, photos, on_disk) = (HashMap::new(), HashMap::new(), HashSet::new());
        let mut asked = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1600.0, 1000.0))),
            events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| {
            let pics = Pics {
                images: &images,
                photos: &photos,
                on_disk: &on_disk,
                photo_busy: false,
            };
            let palette = crate::theme::Theme::default().palette();
            asked.extend(show(ui.ctx(), &palette, &mut self.world, &mut self.st, &mut true, &pics, false));
        });
        // Headless tests do not submit texture uploads to a renderer.
        output.textures_delta.clear();
        asked
    }

    /// Frames until the window reads the inventory as it is now.
    pub fn read(&mut self) {
        for _ in 0..500 {
            assert!(changes(&self.frame()).is_empty(), "nothing was asked for");
            if self
                .st
                .reading
                .as_ref()
                .is_some_and(|r| r.generation == self.world.inventory.generation)
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the inventory was never read");
    }

    /// Frames until the window asks for a change: what comes off and what
    /// goes on, by name.
    fn change(&mut self) -> (Vec<String>, Vec<String>) {
        for _ in 0..500 {
            if let Some((off, on)) = changes(&self.frame()).pop() {
                let names = |ids: Vec<Uuid>| {
                    let mut names: Vec<String> = ids.iter().map(|id| self.world.inventory.items[id].name.clone()).collect();
                    names.sort();
                    names
                };
                return (names(off), names(on));
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the window asked for no change");
    }

    fn cards(&self) -> Vec<Uuid> {
        self.st.cache.as_ref().map(|(_, list)| list.to_vec()).unwrap_or_default()
    }

    /// A folder with items like `originals`, as a copy or a delivery comes.
    pub fn arrives(&mut self, parent: Uuid, folder: u128, name: &str, pieces: &[(u128, &str, &str)]) {
        let inv = &mut self.world.inventory;
        let info = InvFolder {
            id: Uuid::from_u128(folder),
            parent,
            name: name.into(),
            type_default: -1,
            version: 1,
            ..Default::default()
        };
        let id = info.id;
        inv.folders.insert(
            id,
            Folder {
                info,
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library: false,
            },
        );
        if let Some(parent) = inv.folders.get_mut(&parent) {
            parent.children.push(id);
        }
        let items: Vec<InvItem> = pieces
            .iter()
            .map(|(n, like, name)| InvItem {
                id: Uuid::from_u128(*n),
                parent: id,
                name: (*name).into(),
                ..inv.items[&named(inv, like)].clone()
            })
            .collect();
        inv.add_items(items);
    }
}

fn named(inv: &Inventory, name: &str) -> Uuid {
    let found = inv.items.values().find(|it| it.name == name && it.asset_type != 24);
    found.unwrap_or_else(|| panic!("no {name}")).id
}

fn changes(requests: &[Request]) -> Vec<(Vec<Uuid>, Vec<Uuid>)> {
    requests
        .iter()
        .filter_map(|r| match r {
            Request::Change {
                action: Action::Force { remove, wear },
                ..
            } => Some((remove.clone(), wear.iter().map(|w| w.item).collect())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_version_made_of_a_worn_piece_keeps_the_alpha_and_the_hud_on() {
    let mut studio = Studio::new(&[DRESS, HUD, ALPHA]);
    studio.read();
    let dress = studio.id(DRESS);
    let home = studio.world.inventory.items[&dress].parent;
    studio.arrives(home, 0xAA00, own::FOLDER, &[]);
    studio.arrives(Uuid::from_u128(0xAA00), 0xAA01, "Blue", &[(0xAA02, DRESS, DRESS)]);
    let made = own::made(&studio.world.inventory, Uuid::from_u128(0xAA01), "Blue", &[dress]).expect("the copy has arrived");
    studio.world.outfit_studio.edit(|d| d.version_made(&made));
    studio.st.mine.made = Some(made);
    // the copy has the original's name: one off, one on, nothing else
    assert_eq!(studio.change(), (vec![DRESS.to_owned()], vec![DRESS.to_owned()]));
}

#[test]
fn the_panel_of_a_kit_opens_on_the_users_own_waistband() {
    const HOSE: &str = "2 Tilda - Pantyhose Red";
    const BAND: &str = "1 Tilda - Waistband Red";
    let mut studio = Studio::new(&[HOSE]);
    let (hose, band, own) = (studio.id(HOSE), studio.id(BAND), Uuid::from_u128(0xCC02));
    let kit = studio.world.inventory.items[&hose].parent;
    studio.arrives(kit, 0xCC00, own::FOLDER, &[]);
    studio.arrives(Uuid::from_u128(0xCC00), 0xCC01, "Lace", &[(0xCC02, BAND, BAND)]);
    let inv = &mut studio.world.inventory;
    let cof = appearance::cof(inv).expect("the demo's outfit");
    let mut links = appearance::folder_links(inv, cof);
    links.push(appearance::item_link(&inv.items[&own]));
    appearance::demo_replace(inv, crate::demo::DEMO_AGENT, cof, &links);
    studio.read();
    let (images, photos, on_disk) = (HashMap::new(), HashMap::new(), HashSet::new());
    let pics = Pics {
        images: &images,
        photos: &photos,
        on_disk: &on_disk,
        photo_busy: false,
    };
    let (world, outfit) = (&studio.world, Arc::clone(&studio.st.outfit));
    let data = world.outfit_studio.data().expect("the Studio's data");
    let view = View::kept(world, data, &pics, &outfit, false);
    assert!(view.worn_set.contains(&hose) && view.worn_set.contains(&own));
    let found = world.outfit_studio.variants_now(&world.inventory);
    let card = found.card_of(hose).expect("the kit");
    let body = model::variants::Body::default();
    let begun = model::variants::start(&world.inventory, data, card, &body);
    let picked = product::Picked::new(&view, card, &begun, &body, product::Preset::Plain);
    let items = picked.items(&view, card, &body);
    assert!(
        items.contains(&hose) && items.contains(&own),
        "what is worn, ready to wear: {items:?}"
    );
    assert!(!items.contains(&band), "in place of the original");
}

#[test]
fn a_piece_taken_off_before_the_first_reading_takes_its_alpha_and_hud_along() {
    let mut studio = Studio::new(&[DRESS, HUD, ALPHA]);
    assert!(changes(&studio.frame()).is_empty());
    assert!(
        studio.st.reading.is_none() && studio.cards().is_empty(),
        "the first frame waits for no reading"
    );
    // the click of that frame
    studio.st.queued = Some(Queued {
        what: Carried::Item(studio.id(DRESS)),
        target: None,
        add: false,
    });
    let mut all = vec![DRESS.to_owned(), HUD.to_owned(), ALPHA.to_owned()];
    all.sort();
    assert_eq!(studio.change(), (all, Vec::new()));
}

#[test]
fn a_new_product_is_listed_with_its_card() {
    let mut studio = Studio::new(&[]);
    studio.read();
    let before = studio.cards();
    assert!(!before.is_empty());
    let root = studio.world.inventory.root;
    let pieces = [
        (0xBB01, DRESS, "Mira Gown - Legacy Perky - S"),
        (0xBB02, DRESS, "Mira Gown - Legacy Perky - M"),
        (0xBB03, HUD, "Mira Gown - HUD"),
        (0xBB04, ALPHA, "Mira Gown - Alpha"),
    ];
    studio.arrives(root, 0xBB00, "Mira Gown", &pieces);
    // longer than the list waits between two changes
    std::thread::sleep(model::cache::LIST_GAP);
    let new = |cards: Vec<Uuid>| cards.into_iter().filter(|id| !before.contains(id)).count();
    for _ in 0..500 {
        studio.frame();
        let current = studio
            .st
            .reading
            .as_ref()
            .is_some_and(|r| r.generation == studio.world.inventory.generation);
        assert_eq!(new(studio.cards()), usize::from(current), "one card, never its loose pieces");
        if current {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the inventory was never read");
}

#[test]
fn what_goes_with_a_piece_is_one_picture_a_product_and_never_its_own_versions() {
    let mut studio = Studio::new(&[]);
    let root = studio.world.inventory.root;
    let pieces = [
        (0xBB01, DRESS, "Mira Gown - Legacy Perky - S"),
        (0xBB02, DRESS, "Mira Gown - Legacy Perky - M"),
        (0xBB03, HUD, "Mira Gown - HUD"),
        (0xBB04, ALPHA, "Mira Gown - Alpha"),
        (0xBB05, DRESS, "Mira Cape - Legacy Perky - S"),
        (0xBB06, DRESS, "Mira Cape - Legacy Perky - M"),
    ];
    studio.arrives(root, 0xBB00, "Mira Set", &pieces);
    studio.read();
    let (gown, cape) = (studio.id("Mira Gown - Legacy Perky - M"), studio.id("Mira Cape - Legacy Perky - M"));
    let beside = |studio: &mut Studio, item: Uuid| {
        studio.st.goes_with.follow(item);
        studio.frame();
        let (images, photos, on_disk) = (HashMap::new(), HashMap::new(), HashSet::new());
        let pics = Pics {
            images: &images,
            photos: &photos,
            on_disk: &on_disk,
            photo_busy: false,
        };
        let outfit = Arc::clone(&studio.st.outfit);
        let data = studio.world.outfit_studio.data().expect("the Studio's data");
        let view = View::kept(&studio.world, data, &pics, &outfit, false);
        let (subject, groups) = sets::shown(&view, &mut studio.st).expect("pieces go with it");
        assert_eq!(subject, item);
        let shown = groups.iter().flat_map(|g| g.items.iter());
        shown.map(|id| variants::card_name(&view, *id)).collect::<Vec<_>>()
    };
    assert_eq!(beside(&mut studio, gown), ["Mira Cape"], "one of the two sizes, and no gown");
    assert_eq!(beside(&mut studio, cape), ["Mira Gown"], "without its HUD and its alpha");
}

#[test]
fn a_carried_card_has_the_name_under_it_and_a_worn_piece_its_own() {
    let mut studio = Studio::new(&[]);
    studio.read();
    let mut said = |from_board| {
        let carry = Carry {
            what: Carried::Item(studio.id(DRESS)),
            from_board,
        };
        egui::DragAndDrop::set_payload(&studio.ctx, carry.clone());
        studio.frame();
        drag::ghost_text(&studio.ctx, &carry).0
    };
    assert_eq!(said(false).as_deref(), Some("Vela Dress"), "the whole card goes on");
    assert_eq!(said(true).as_deref(), Some(DRESS), "one piece comes off");
}

#[test]
fn the_previews_name_a_card_and_the_version_it_shows() {
    let named = |worn: &[&str]| {
        let mut studio = Studio::new(worn);
        studio.read();
        let (images, photos, on_disk) = (HashMap::new(), HashMap::new(), HashSet::new());
        let pics = Pics {
            images: &images,
            photos: &photos,
            on_disk: &on_disk,
            photo_busy: false,
        };
        let (world, outfit) = (&studio.world, Arc::clone(&studio.st.outfit));
        let data = world.outfit_studio.data().expect("the Studio's data");
        let view = View::kept(world, data, &pics, &outfit, false);
        variants::names(&view, studio.id(DRESS))
    };
    assert_eq!(named(&[]), ("Vela Dress".to_owned(), Some(DRESS.to_owned())));
    assert_eq!(named(&[DRESS]), (DRESS.to_owned(), None), "a worn piece is itself");
}

#[test]
fn picked_cards_go_on_whole_and_the_one_with_a_size_to_choose_asks() {
    let mut studio = Studio::new(&[]);
    let root = studio.world.inventory.root;
    let pieces = [
        (0xDD01, DRESS, "Mira Gown"),
        (0xDD02, HUD, "Mira Gown - HUD"),
        (0xDD03, ALPHA, "Mira Gown - Alpha"),
    ];
    studio.arrives(root, 0xDD00, "Mira Gown", &pieces);
    studio.read();
    let (gown, sized) = (Uuid::from_u128(0xDD01), studio.id(DRESS));
    let wear = |ids: &[Uuid]| {
        let (images, photos, on_disk) = (HashMap::new(), HashMap::new(), HashSet::new());
        let pics = Pics {
            images: &images,
            photos: &photos,
            on_disk: &on_disk,
            photo_busy: false,
        };
        let (world, outfit) = (&studio.world, Arc::clone(&studio.st.outfit));
        let data = world.outfit_studio.data().expect("the Studio's data");
        let view = View::kept(world, data, &pics, &outfit, false);
        let mut out = Out::default();
        let done = variants::wear_cards(&studio.ctx, &view, &mut out, ids, false, Rect::NOTHING);
        let mut on: Vec<String> = changes(&out.requests)
            .into_iter()
            .flat_map(|(_, on)| on)
            .map(|id| view.name(id))
            .collect();
        on.sort();
        (done, on, variants::picking(&studio.ctx))
    };
    let whole = vec![pieces[0].2.to_owned(), pieces[2].2.to_owned(), pieces[1].2.to_owned()];
    assert_eq!(wear(&[gown]), (true, whole.clone(), false), "with its alpha and its HUD");
    assert_eq!(wear(&[gown, sized]), (true, whole, true), "the size is asked for");
}

#[test]
fn a_shuffled_set_brings_its_alpha_and_its_hud() {
    let mut studio = Studio::new(&[]);
    studio.read();
    let (images, photos, on_disk) = (HashMap::new(), HashMap::new(), HashSet::new());
    let pics = Pics {
        images: &images,
        photos: &photos,
        on_disk: &on_disk,
        photo_busy: false,
    };
    let (world, outfit) = (&studio.world, Arc::clone(&studio.st.outfit));
    let data = world.outfit_studio.data().expect("the Studio's data");
    let view = View::kept(world, data, &pics, &outfit, false);
    let pieces = variants::without_asking(&view, studio.id(DRESS));
    let vela = |id: &Uuid| world.inventory.items[id].name.starts_with("Vela Dress - ");
    assert!(pieces.iter().all(vela), "{pieces:?}");
    for name in [HUD, ALPHA] {
        assert!(pieces.contains(&studio.id(name)), "the size is not asked for: {name}");
    }
    assert_eq!(pieces.len(), 3, "one version of the twelve");
}

#[test]
fn the_filters_the_search_and_the_order_work_together() {
    use filter::{Quick, Wear};
    let mut studio = Studio::new(&[]);
    let (dress, hud) = (studio.id(DRESS), studio.id(HUD));
    studio.world.inventory.items.get_mut(&dress).expect("the dress").created_at = i64::MAX;
    studio.read();
    let vela = |studio: &Studio| {
        let name = |id: &Uuid| studio.world.inventory.items[id].name.starts_with("Vela Dress");
        studio.cards().iter().filter(|id| name(id)).count()
    };
    let all = studio.cards().len();
    // the words in any order, and nothing else left
    studio.st.search = "perky VELA".into();
    studio.frame();
    assert_eq!((studio.cards().len(), vela(&studio)), (1, 1));
    // a favourite, never worn
    studio.world.outfit_studio.edit(|d| d.set_favorite(dress, true));
    studio.st.search.clear();
    studio.st.filter.toggle(Quick::Favorites);
    studio.st.filter.toggle(Quick::Wear(Wear::Never));
    studio.frame();
    assert_eq!((studio.cards().len(), vela(&studio)), (1, 1), "both filters at once");
    // one size of it worn once: the card is no longer one never worn
    studio.st.filter = Filter::wear(Wear::Never);
    studio
        .world
        .outfit_studio
        .edit(|d| d.items.entry(dress).or_default().wear_count = 1);
    studio.frame();
    assert_eq!(vela(&studio), 0, "its other sizes do not bring it back");
    // its HUD alone says nothing of the dress
    studio.world.outfit_studio.edit(|d| {
        d.items.entry(dress).or_default().wear_count = 0;
        d.items.entry(hud).or_default().wear_count = 1;
    });
    studio.frame();
    assert_eq!(vela(&studio), 1);
    studio.st.filter.toggle(Quick::All);
    studio.world.outfit_studio.edit(|d| d.view.newest_first = true);
    studio.frame();
    let cards = studio.cards();
    assert_eq!(cards.len(), all);
    let first = &studio.world.inventory.items[&cards[0]].name;
    assert!(first.starts_with("Vela Dress"), "the newest first: {first}");
}

#[test]
fn a_click_on_a_place_shows_what_goes_there() {
    use filter::{Kind, Wear};
    let mut studio = Studio::new(&[DRESS]);
    studio.read();
    let all = studio.cards();
    let room = |studio: &Studio, place: Place| {
        let id = egui::Id::unique(("outfit_studio_find", &Spot::Place(place)));
        studio.ctx.read_response(id).expect("the free room of the place").rect
    };
    studio.st.tab = 1;
    studio.st.filter = Filter::wear(Wear::Worn);
    studio.frame();
    let top = room(&studio, Place::Top);
    studio.click(top.center());
    assert_eq!(
        (studio.st.tab, studio.st.filter.worn),
        (0, None),
        "the items, not only what is worn"
    );
    assert_eq!(studio.st.filter.kind, Some(Kind::Place(Place::Top)));
    let tops = studio.cards();
    assert!(!tops.is_empty() && tops.len() < all.len());
    // a place that holds something: beside its picture, which keeps its own click
    let combo = room(&studio, Place::Dress);
    studio.click(combo.left_top() + Vec2::splat(4.0));
    assert_eq!(studio.st.filter.kind, Some(Kind::Place(Place::Dress)));
    studio.click(combo.center());
    assert_eq!(studio.st.filter.kind, Some(Kind::Place(Place::Dress)), "the picture's click");
    // the second click on the same place: every place again
    studio.click(combo.left_top() + Vec2::splat(4.0));
    assert_eq!(studio.st.filter.kind, None);
    assert_eq!(studio.cards().len(), all.len());
}

#[test]
fn picking_cards_moves_none_of_them() {
    let mut studio = Studio::new(&[DRESS]);
    studio.read();
    let cards = studio.cards();
    let rects = |studio: &Studio| -> Vec<Rect> {
        let card = |id: &Uuid| studio.ctx.read_response(egui::Id::unique(("outfit_studio_card", *id)));
        cards.iter().take(6).map(|id| card(id).expect("a card in sight").rect).collect()
    };
    let before = rects(&studio);
    let held = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
    studio.click_with(before[1].center(), held);
    assert_eq!(studio.st.selection.ids(), &cards[1..2]);
    assert_eq!(rects(&studio), before, "the bar comes under the cards");
    studio.click_with(before[4].center(), held);
    assert_eq!(studio.st.selection.ids().len(), 2, "the card the pointer was on");
}
