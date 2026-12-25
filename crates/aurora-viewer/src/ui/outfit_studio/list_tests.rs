//! The wardrobe's list as it is looked up in what was read ahead
//! (`reading::Ahead`), against the same list with every rule asked for every
//! piece: the same cards in the same order, whatever is searched, filtered
//! and sorted.

use super::window_tests::{ALPHA, DRESS, HUD, Studio};
use super::*;
use crate::world::outfit_studio::{my_versions as own, roles, variants::Change};
use filter::{Kind, LeftOut, Quick, Wear};
use product::{Role, Slot};
use std::time::Duration;

/// The wardrobe's items, each asked about on its own.
fn asked(view: &View, st: &State) -> Vec<Uuid> {
    let (inv, data, worn) = (view.inv(), view.data, view.worn_set);
    let words = search::Search::new(&st.search);
    let mut folders = search::Folders::new(inv);
    let trash = appearance::system_folder(inv, FT_TRASH);
    let tree = model::hidden::hidden_tree(inv, &data.hidden_folders);
    let (skipped, boxes) = (furniture::skipped(inv, data, st, worn), unpack::skipped(inv, data, st));
    let hidden = data.hidden_card_items();
    let f = &st.filter;
    let mut list = Vec::new();
    for it in inv.items.values() {
        if !matches!(it.asset_type, model::AT_CLOTHING | model::AT_OBJECT | model::AT_BODYPART) {
            continue;
        }
        let point = view.points.get(&it.id).copied();
        let info = view.info(it.id).expect("a piece of the inventory");
        let meta = data.items.get(&it.id).cloned().unwrap_or_default();
        let kind = f.kind.as_ref().is_none_or(|kind| match kind {
            Kind::Place(place) => board::place_of(data, &info, point).0 == *place,
            Kind::Category(c) => tagging::effective(data, &info, point).contains(c),
        });
        let kept = kind
            && (!f.favorites || meta.favorite)
            && f.fits.is_none_or(|body| model::fit::fits(&info, body))
            && f.worn.is_none_or(|wear| match wear {
                Wear::Worn => worn.contains(&it.id),
                Wear::Never => !worn.contains(&it.id) && meta.wear_count == 0,
            });
        if !kept
            || actions::library(inv, it.id)
            || trash.is_some_and(|trash| actions::under(inv, it.id, trash))
            || tree.contains(&it.parent)
            || hidden.contains(&it.id)
            || appearance::is_bridge(inv, it.id)
            || !furniture::shows(&skipped, f, it.id)
            || !unpack::shows(&boxes, f, data.view.show_unpackers, it.id)
        {
            continue;
        }
        let Some(found) = words.look(&it.name, it.parent, &mut folders) else {
            continue;
        };
        let kind = (it.flags & 0xff) as u8;
        let saved = (it.asset_type == model::AT_OBJECT).then_some(kind);
        let order = match data.view.sort {
            _ if data.view.newest_first => (-it.created_at, 0),
            Sort::Name => (0, 0),
            Sort::Kind => (i64::from(it.asset_type), i64::from(kind)),
            Sort::Point => (i64::from(point.or(saved).unwrap_or(u8::MAX)), 0),
            Sort::FavoritesFirst => (i64::from(!meta.favorite), 0),
            Sort::LastWorn => (meta.last_worn.map_or(i64::MAX, |at| -at), 0),
            Sort::MostWorn => (-i64::from(meta.wear_count), 0),
        };
        list.push(((found, order, crate::natural_order::key(&it.name), it.id), it.id));
    }
    list.sort();
    list.into_iter().map(|(_, id)| id).collect()
}

/// The cards of `items`, piece by piece: where each stands (the place of its
/// first piece in the list, a version of the user's own right after the
/// product's card), and which piece it shows.
fn asked_cards(view: &View, st: &State, items: &[Uuid]) -> Vec<Uuid> {
    let found = variants::groups(view);
    let pieces = matches!(st.filter.kind, Some(Kind::Place(Place::Hud | Place::Alpha)));
    // the card a piece goes on: its first version, whose own card it is
    // within, and the version of the user's own
    type Card = (Uuid, Option<usize>, Option<usize>);
    let card_of = |id: Uuid| -> Option<Card> {
        let group = found.card_of(id)?;
        let main = group.members[0];
        if let Some(own) = my_versions::own_card(view, group, id) {
            return Some((main, None, Some(own)));
        }
        match product::slot(group, product::role(group, id)?) {
            Slot::Card => Some((main, None, None)),
            Slot::Alone(at) => Some((main, Some(at), None)),
            Slot::Piece => None,
        }
    };
    let on: Vec<Option<Card>> = items.iter().map(|id| card_of(*id)).collect();
    let body = product::body_seen(view, st);
    let mut cards: Vec<((usize, usize), Uuid)> = Vec::new();
    for (at, id) in items.iter().enumerate() {
        let Some(card) = on[at] else {
            let piece = found.card_of(*id).and_then(|group| product::role(group, *id));
            let shown = pieces && piece.is_some_and(|role| matches!(role, Role::Hud | Role::ExtraHud(_) | Role::Alpha));
            if shown || !found.hidden(*id) {
                cards.push(((at, 0), *id));
            }
            continue;
        };
        if on.iter().position(|other| *other == Some(card)) != Some(at) {
            continue;
        }
        let on_it: Vec<Uuid> = (items.iter().zip(&on))
            .filter(|(_, on)| **on == Some(card))
            .map(|(id, _)| *id)
            .collect();
        let (main, alone, own) = card;
        if own.is_some() {
            let product = on.iter().position(|other| *other == Some((main, None, None)));
            cards.push((product.map_or((at, 0), |product| (product, 1 + at)), *id));
            continue;
        }
        let group = found.card_of(*id).expect("its card");
        let versions = alone.map_or(&group.members, |at| &group.extras[at].members);
        let never = |id: &Uuid| !view.worn_set.contains(id) && view.data.items.get(id).is_none_or(|m| m.wear_count == 0);
        if st.filter.worn == Some(Wear::Never) && !versions.iter().all(never) {
            continue;
        }
        let made = roles::body_versions(view.inv(), view.data, group, &body);
        let is_version = |id: &Uuid| alone.is_none() && group.members.contains(id);
        let several = on_it.iter().filter(|id| is_version(id)).count() > 1;
        // the first of the best
        let rank = |id: &Uuid| match (view.worn_set.contains(id), is_version(id)) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) if several && made.contains(id) => 2,
            (false, true) => 3,
            (false, false) => 4,
        };
        cards.push(((at, 0), *on_it.iter().min_by_key(|id| rank(id)).expect("a piece")));
    }
    cards.sort();
    cards.into_iter().map(|(_, id)| id).collect()
}

/// Compares the list for the search, the filter and the order set, and says
/// its items and its cards.
fn compare(studio: &mut Studio) -> (Vec<Uuid>, Vec<Uuid>) {
    let (images, photos, on_disk) = (HashMap::new(), HashMap::new(), HashSet::new());
    let pics = Pics {
        images: &images,
        photos: &photos,
        on_disk: &on_disk,
        photo_busy: false,
    };
    let reading = studio.st.reading.clone().expect("a reading");
    assert!(reading.ahead.is_some(), "read for the window");
    let (world, outfit) = (&studio.world, Arc::clone(&studio.st.outfit));
    let data = world.outfit_studio.data().expect("the Studio's data");
    let view = View::kept(world, data, &pics, &outfit, false);
    let what = format!(
        "search {:?}, {:?}, {:?}, newest first {}",
        studio.st.search, studio.st.filter, data.view.sort, data.view.newest_first
    );
    let items = wardrobe_items(view.inv(), data, &studio.st, view.worn_set, view.points);
    let cards = variants::cards(&view, &studio.st, items.clone());
    assert_eq!(items, asked(&view, &studio.st), "{what}");
    assert_eq!(cards, asked_cards(&view, &studio.st, &items), "{what}");
    // without a reading, all is asked on the spot
    studio.st.reading = None;
    assert_eq!(
        items,
        wardrobe_items(view.inv(), data, &studio.st, view.worn_set, view.points),
        "{what}"
    );
    assert_eq!(cards, variants::cards(&view, &studio.st, items.clone()), "{what}");
    studio.st.reading = Some(reading);
    (items, cards)
}

/// A wardrobe with something for every filter: pieces worn, favourites,
/// places and categories given by hand, a hidden folder, pieces in the
/// Trash, in the Library and in no folder, names that differ in their
/// capital letters only, and a version of the user's own.
fn studio() -> Studio {
    let mut studio = Studio::new(&[DRESS, HUD]);
    let (dress, alpha) = (studio.id(DRESS), studio.id(ALPHA));
    let root = studio.world.inventory.root;
    let pieces = [
        (0xDD01, DRESS, "kana TOP 10"),
        (0xDD02, DRESS, "Kana Top 2"),
        (0xDD03, DRESS, "kana top 2"),
        (0xDD04, DRESS, "Kána Skirt"),
    ];
    studio.arrives(root, 0xDD00, "Kana Set", &pieces);
    studio.arrives(root, 0xEE00, "Stored Away", &[(0xEE01, DRESS, "Old Dress")]);
    let trash = appearance::system_folder(&studio.world.inventory, FT_TRASH).expect("the Trash");
    let gone = [(0xF101, DRESS, "Kana Rag"), (0xF102, DRESS, "Kana Tatter")];
    studio.arrives(trash, 0xF100, "Kana Leftovers", &gone);
    let rest = [(0xF201, DRESS, "Kana Sample"), (0xF202, DRESS, "Kana Orphan")];
    studio.arrives(root, 0xF200, "Kana Library", &rest);
    let inv = &mut studio.world.inventory;
    inv.folders.get_mut(&Uuid::from_u128(0xF200)).expect("the folder").library = true;
    for (id, parent) in [(0xF102, trash), (0xF202, Uuid::from_u128(0xF300))] {
        inv.items.get_mut(&Uuid::from_u128(id)).expect("the piece").parent = parent;
    }
    let home = studio.world.inventory.items[&dress].parent;
    studio.arrives(home, 0xAA00, own::FOLDER, &[]);
    studio.arrives(Uuid::from_u128(0xAA00), 0xAA01, "Blue", &[(0xAA02, DRESS, DRESS)]);
    let mut ids: Vec<Uuid> = studio.world.inventory.items.keys().copied().collect();
    ids.sort_unstable();
    for (n, id) in ids.iter().enumerate() {
        let made = i64::try_from(n * 7919 % 1000).expect("a small number");
        studio.world.inventory.items.get_mut(id).expect("an item").created_at = made;
    }
    studio.world.outfit_studio.edit(|d| {
        for (n, id) in ids.iter().enumerate() {
            let small = u32::try_from(n % 5).expect("a small number");
            match n % 11 {
                0 => d.set_favorite(*id, true),
                1 => d.set_place(*id, Some(Place::ALL[n % Place::ALL.len()])),
                2 => {
                    let meta = d.items.entry(*id).or_default();
                    (meta.wear_count, meta.last_worn) = (small, Some(i64::from(small) * 100));
                }
                _ => {}
            }
        }
        d.set_favorite(dress, true);
        d.set_place(alpha, Some(Place::Accessories));
        d.set_folder_hidden(Uuid::from_u128(0xEE00), true);
    });
    studio.read();
    studio
}

#[test]
fn every_filter_and_search_lists_what_the_rules_say() {
    let mut studio = studio();
    let (all, cards) = compare(&mut studio);
    let listed = |id: u128| all.contains(&Uuid::from_u128(id));
    assert!(!listed(0xEE01) && !listed(0xF101) && !listed(0xF102) && !listed(0xF201));
    assert!(listed(0xF202) && listed(0xDD01), "in no folder, and in one that shows");
    let (all, cards) = (all.len(), cards.len());
    assert!(cards > 20 && cards < all, "{cards} cards of {all} items");
    let mut kinds: Vec<Option<Kind>> = Place::ALL.into_iter().map(|p| Some(Kind::Place(p))).collect();
    let data = studio.world.outfit_studio.data().expect("the Studio's data");
    kinds.extend(data.categories.iter().map(|c| Some(Kind::Category(c.id.clone()))));
    kinds.push(None);
    let quick = [
        None,
        Some(Quick::Favorites),
        Some(Quick::Wear(Wear::Worn)),
        Some(Quick::Wear(Wear::Never)),
        Some(Quick::Fits(model::fit::Brand::Legacy)),
    ];
    let mut listed = 0;
    for kind in kinds {
        for quick in quick {
            for search in ["", "vela", "legacy top"] {
                studio.st.search = search.into();
                studio.st.filter = Filter::default();
                studio.st.filter.choose(kind.clone());
                if let Some(quick) = quick {
                    studio.st.filter.toggle(quick);
                }
                listed += usize::from(!compare(&mut studio).0.is_empty());
            }
        }
    }
    assert!(listed > 60, "{listed} of the lists have something in them");
    studio.st.search.clear();
    for what in [LeftOut::Furniture, LeftOut::Unpackers] {
        studio.st.filter = Filter::left_out(what);
        compare(&mut studio);
    }
}

#[test]
fn every_order_is_the_one_of_the_rules() {
    let mut studio = studio();
    let sorts = [
        Sort::Name,
        Sort::Kind,
        Sort::Point,
        Sort::FavoritesFirst,
        Sort::LastWorn,
        Sort::MostWorn,
    ];
    for (sort, newest) in sorts.into_iter().map(|s| (s, false)).chain([(Sort::Name, true)]) {
        studio
            .world
            .outfit_studio
            .edit(|d| (d.view.sort, d.view.newest_first) = (sort, newest));
        studio.frame();
        for search in ["", "kana", "KÁNA top", "e"] {
            studio.st.search = search.into();
            compare(&mut studio);
        }
    }
    // capital letters make no difference to the order of the names
    studio.world.outfit_studio.edit(|d| d.view.newest_first = false);
    studio.frame();
    studio.st.search = "kana top".into();
    let (items, _) = compare(&mut studio);
    let names: Vec<&str> = items.iter().map(|id| studio.world.inventory.items[id].name.as_str()).collect();
    assert_eq!(names, ["Kana Top 2", "kana top 2", "kana TOP 10"]);
}

/// What the user changes is listed at once, before the next reading.
#[test]
fn a_change_shows_before_it_is_read() {
    let mut studio = studio();
    let skirt = Uuid::from_u128(0xDD04);
    let reading = studio.st.reading.clone().expect("a reading");
    studio.world.outfit_studio.edit(|d| d.set_place(skirt, Some(Place::Jewelry)));
    studio.st.filter.choose(Some(Kind::Place(Place::Jewelry)));
    studio.st.search = "kana".into();
    compare(&mut studio);
    studio.frame();
    assert!(
        Arc::ptr_eq(&reading, studio.st.reading.as_ref().expect("a reading")),
        "not read again yet"
    );
    let listed = studio.st.cache.as_ref().map(|(_, list)| list.to_vec());
    assert_eq!(listed, Some(vec![skirt]));
}

/// What a card starts with: looked up while it is the same, asked at once
/// when the user has just changed it.
#[test]
fn the_version_of_a_card_follows_the_body_and_the_switches() {
    let mut studio = Studio::new(&[]);
    studio.read();
    let reading = studio.st.reading.clone().expect("a reading");
    let ahead = reading.ahead.as_ref().expect("read for the window");
    let data = Arc::new(studio.world.outfit_studio.data().expect("the Studio's data").clone());
    let body = product::body_of(&studio.world.inventory, &studio.st.outfit);
    assert!(body.brand.is_some(), "the demo wears a body");
    let made = ahead.cards.made_for(&data, &body).expect("found ahead");
    assert!(made.iter().any(|versions| !versions.is_empty()), "for some card");
    assert!(
        ahead.cards.made_for(&data, &model::variants::Body::default()).is_none(),
        "another body"
    );
    let with_body = compare(&mut studio);
    for on in [false, true] {
        studio.world.outfit_studio.edit(|d| Change::Auto(on).apply(d));
        let data = studio.world.outfit_studio.data().expect("the Studio's data");
        assert_eq!(ahead.cards.made_for(data, &body).is_some(), on, "found with the switch on");
        compare(&mut studio);
    }
    assert_eq!(compare(&mut studio), with_body);
}

/// Frames until the window has read what changed.
fn read_again(studio: &mut Studio, last: &Arc<Reading>) {
    for _ in 0..500 {
        studio.frame();
        let reading = studio.st.reading.as_ref().expect("a reading");
        let revision = studio.world.outfit_studio.revision();
        if !Arc::ptr_eq(reading, last) && reading.revision == revision && reading.ahead.is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never read again");
}

#[test]
fn a_changed_rule_and_a_reading_without_the_window_are_caught_up_with() {
    let mut studio = studio();
    studio.st.filter.choose(Some(Kind::Category("jewelry".into())));
    studio.st.search = "kana".into();
    studio.frame();
    assert!(compare(&mut studio).0.is_empty());
    let last = studio.st.reading.clone().expect("a reading");
    studio.world.outfit_studio.edit(|d| {
        d.rules.push(model::Rule {
            id: "kana".into(),
            enabled: true,
            category: "jewelry".into(),
            when: tagging::Condition {
                name_words: vec!["kana".into()],
                ..Default::default()
            },
        });
    });
    read_again(&mut studio, &last);
    let (items, cards) = compare(&mut studio);
    assert!(!items.is_empty());
    assert_eq!(studio.st.cache.as_ref().map(|(_, list)| list.to_vec()), Some(cards));
    // someone else asks before the window reads a change
    let last = studio.st.reading.clone().expect("a reading");
    studio.world.outfit_studio.edit(|d| d.set_favorite(Uuid::from_u128(0xDD01), true));
    studio.world.outfit_studio.variants_now(&studio.world.inventory);
    read_again(&mut studio, &last);
    compare(&mut studio);
}
