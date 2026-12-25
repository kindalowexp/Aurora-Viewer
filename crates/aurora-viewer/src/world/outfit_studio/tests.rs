use super::board::{Change, Place, Refusal, Sure, Worn, place_of};
use super::diff::{diff, wear_requests};
use super::tagging::{Condition, effective, suggestions, valid};
use super::*;
use std::collections::HashSet;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn object(n: u128, name: &str, point: u8) -> ItemInfo {
    ItemInfo {
        id: id(n),
        name: name.into(),
        asset_type: AT_OBJECT,
        flags_type: point,
        copy: true,
        folders: Vec::new(),
    }
}

fn clothing(n: u128, name: &str, kind: u8) -> ItemInfo {
    ItemInfo {
        id: id(n),
        name: name.into(),
        asset_type: AT_CLOTHING,
        flags_type: kind,
        copy: true,
        folders: Vec::new(),
    }
}

fn bodypart(n: u128, name: &str, kind: u8) -> ItemInfo {
    ItemInfo {
        id: id(n),
        name: name.into(),
        asset_type: AT_BODYPART,
        flags_type: kind,
        copy: true,
        folders: Vec::new(),
    }
}

fn at(n: u128, point: u8) -> DraftItem {
    DraftItem { item: id(n), point }
}

fn lookup(items: &[ItemInfo]) -> impl Fn(Uuid) -> Option<ItemInfo> + '_ {
    move |u| items.iter().find(|i| i.id == u).cloned()
}

fn worn(items: &[(u128, u8)]) -> Vec<WornItem> {
    items
        .iter()
        .map(|(n, point)| WornItem {
            item: id(*n),
            point: *point,
            layer: 0,
        })
        .collect()
}

#[test]
fn the_word_ring_suggests_jewelry_and_a_ring_finger_is_only_a_last_guess() {
    let mut data = Data::default();
    let on_finger = object(1, "Simple Band", 41);
    let named = object(2, "Gold Ring (R)", 6);
    let earrings = object(3, "Pearl Earrings", 13);
    let shirt = clothing(4, "Gold Shirt", wt::SHIRT);
    assert!(!suggestions(&data, &on_finger, None).contains(&"jewelry".to_string()));
    assert_eq!(place_of(&data, &on_finger, None), (Place::Jewelry, Sure::Guessed));
    assert_eq!(
        place_of(&data, &object(5, "anime head", 41), None),
        (Place::Body, Sure::Guessed),
        "a rigged piece worn on a ring finger goes by its name"
    );
    // a file written before still holds the ring fingers' rule
    data.rules.push(Rule {
        id: "ring-points".into(),
        enabled: true,
        category: "jewelry".into(),
        when: Condition {
            points: vec![41, 42],
            ..Default::default()
        },
    });
    assert_eq!(place_of(&data, &object(5, "anime head", 41), None).0, Place::Jewelry);
    data.sanitize();
    assert!(!data.rules.iter().any(|r| r.id == "ring-points"));
    assert!(suggestions(&data, &named, None).contains(&"jewelry".to_string()));
    assert!(suggestions(&data, &earrings, None).contains(&"jewelry".to_string()));
    assert!(!suggestions(&data, &shirt, None).contains(&"jewelry".to_string()));
    assert!(suggestions(&data, &shirt, None).contains(&"tops".to_string()));
}

#[test]
fn a_hud_point_suggests_huds_and_the_worn_point_wins_over_the_saved_one() {
    let data = Data::default();
    let hud = object(1, "Gadget HUD", 35);
    assert_eq!(suggestions(&data, &hud, None), vec!["huds".to_string()]);
    // a body's HUD is a HUD, no body
    let body_hud = object(3, "Body HUD", 35);
    assert_eq!(suggestions(&data, &body_hud, None), vec!["huds".to_string()]);
    let moved = object(2, "Thing", 6);
    assert!(suggestions(&data, &moved, Some(33)).contains(&"huds".to_string()));
}

#[test]
fn whole_words_only_unless_the_rule_asks_for_a_prefix() {
    let cond = Condition {
        name_words: vec!["ring".into()],
        ..Default::default()
    };
    assert!(cond.matches(&object(1, "Gold-Ring", 0), None));
    assert!(!cond.matches(&object(2, "Earrings", 0), None));
    assert!(!cond.matches(&object(3, "Ringlets", 0), None));
    let prefix = Condition {
        name_words: vec!["ring*".into()],
        ..Default::default()
    };
    assert!(prefix.matches(&object(3, "Ringlets", 0), None));
    // two words count one directly behind the other
    let both = Condition {
        name_words: vec!["garter belt".into()],
        ..Default::default()
    };
    assert!(both.matches(&object(5, "Vela Garter-Belt", 0), None));
    assert!(!both.matches(&object(6, "Vela Belt Garter", 0), None));
    assert!(!both.matches(&object(7, "Vela Garter Lace Belt", 0), None));
    assert!(!Condition::default().matches(&object(4, "anything", 0), None));
}

#[test]
fn a_category_taken_out_by_hand_is_never_suggested_again() {
    let mut data = Data::default();
    let ring = object(1, "Gold Ring", 41);
    data.set_category(ring.id, "jewelry", false);
    assert!(!suggestions(&data, &ring, None).contains(&"jewelry".to_string()));
    data.set_category(ring.id, "jewelry", true);
    assert_eq!(effective(&data, &ring, None), ["jewelry".to_string()].into_iter().collect());
    assert!(suggestions(&data, &ring, None).is_empty());
}

#[test]
fn a_hand_category_wins_over_every_rule() {
    let mut data = Data::default();
    let id_ = data.add_category("Evening", None).expect("category");
    let ring = object(1, "Gold Ring", 41);
    data.set_category(ring.id, &id_, true);
    assert_eq!(effective(&data, &ring, None), [id_].into_iter().collect());
}

#[test]
fn rules_need_a_known_category_and_a_condition() {
    let data = Data::default();
    let ok = Rule {
        id: "x".into(),
        enabled: true,
        category: "shoes".into(),
        when: Condition {
            points: vec![7],
            ..Default::default()
        },
    };
    assert!(valid(&data, &ok));
    assert!(!valid(
        &data,
        &Rule {
            category: "nope".into(),
            ..ok.clone()
        }
    ));
    assert!(!valid(
        &data,
        &Rule {
            when: Condition::default(),
            ..ok.clone()
        }
    ));
    assert!(!valid(
        &data,
        &Rule {
            when: Condition {
                name_words: vec!["*".into()],
                ..Default::default()
            },
            ..ok
        }
    ));
}

/// A worn outfit for the board tests: a body, a head, mesh hair, a blouse,
/// jeans, sneakers, a ring, an alpha, a HUD and the bridge (pinned); and in
/// the wardrobe a second hair, boots, a dress, a necklace, a second head
/// and an item no rule knows.
fn closet() -> Vec<ItemInfo> {
    vec![
        bodypart(1, "Shape", wt::SHAPE),
        object(2, "Maitreya Body", 1),
        object(3, "Lelutka Head", 2),
        object(4, "Long Hair", 2),
        object(5, "Silk Blouse", 6),
        object(6, "Skinny Jeans", 1),
        object(7, "Sneakers", 7),
        object(8, "Gold Ring", 41),
        clothing(9, "Body Alpha", wt::ALPHA),
        object(10, "Body HUD", 32),
        object(11, "Bridge", 40),
        object(20, "Short Hair", 2),
        object(21, "Leather Boots", 7),
        object(22, "Summer Dress", 1),
        object(23, "Pearl Necklace", 3),
        object(24, "Genus Head", 2),
        object(25, "Zorblax", 6),
        bodypart(26, "Other Shape", wt::SHAPE),
    ]
}

fn worn_closet() -> Vec<WornItem> {
    worn(&[
        (1, 0),
        (2, 1),
        (3, 2),
        (4, 2),
        (5, 6),
        (6, 1),
        (7, 7),
        (8, 41),
        (9, 0),
        (10, 32),
        (11, 40),
    ])
}

#[test]
fn every_item_finds_its_place_by_kind_choice_or_rule() {
    let data = Data::default();
    let items = closet();
    let place = |n: u128| {
        let it = items.iter().find(|i| i.id == id(n)).expect("item");
        place_of(&data, it, None)
    };
    assert_eq!(place(1), (Place::Body, Sure::Fixed));
    assert_eq!(place(2), (Place::Body, Sure::Guessed));
    assert_eq!(place(3), (Place::Body, Sure::Guessed));
    assert_eq!(place(4), (Place::Hair, Sure::Guessed));
    assert_eq!(place(5), (Place::Top, Sure::Guessed));
    assert_eq!(place(6), (Place::Bottom, Sure::Guessed));
    assert_eq!(place(7), (Place::Shoes, Sure::Guessed));
    assert_eq!(place(8), (Place::Jewelry, Sure::Guessed));
    assert_eq!(place(9), (Place::Alpha, Sure::Fixed));
    assert_eq!(place(10), (Place::Hud, Sure::Fixed));
    assert_eq!(place(22), (Place::Dress, Sure::Guessed));
    assert_eq!(place(25), (Place::Accessories, Sure::Unknown));
    assert_eq!(
        place_of(&data, &clothing(30, "Old Shirt", wt::SHIRT), None),
        (Place::Top, Sure::Fixed)
    );
    let mut data = Data::default();
    data.set_place(id(25), Some(Place::Jewelry));
    let it = items.iter().find(|i| i.id == id(25)).expect("item");
    assert_eq!(place_of(&data, it, None), (Place::Jewelry, Sure::Chosen));
    data.set_place(id(25), Some(Place::Hud));
    assert_eq!(
        place_of(&data, it, None),
        (Place::Accessories, Sure::Unknown),
        "a HUD place is never chosen"
    );
}

#[test]
fn a_drop_swaps_only_its_place_and_a_dress_swaps_top_and_bottom() {
    let data = Data::default();
    let items = closet();
    let worn = worn_closet();
    let pinned: HashSet<Uuid> = [id(11)].into_iter().collect();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    let hair = board.drop_item(id(20), Place::Hair, false).expect("hair");
    assert_eq!(hair.remove, vec![id(4)]);
    assert_eq!(hair.wear, vec![id(20)]);
    assert_eq!(hair.replaced, vec![Place::Hair]);
    let both = board.drop_item(id(20), Place::Hair, true).expect("hair added");
    assert!(both.remove.is_empty(), "shift keeps the old hair");
    let dress = board.drop_item(id(22), Place::Dress, false).expect("dress");
    assert_eq!(dress.remove, vec![id(5), id(6)]);
    assert_eq!(dress.replaced, vec![Place::Top, Place::Bottom]);
    let necklace = board.drop_item(id(23), Place::Jewelry, false).expect("necklace");
    assert!(necklace.remove.is_empty(), "jewellery only adds");
    assert_eq!(
        board.drop_item(id(21), Place::Hair, false),
        Err(Refusal::WrongPlace { belongs: Place::Shoes })
    );
    assert_eq!(board.drop_item(id(7), Place::Shoes, false), Err(Refusal::AlreadyOn));
    assert_eq!(board.drop_item(id(99), Place::Shoes, false), Err(Refusal::NotWearable));
}

#[test]
fn an_unknown_item_learns_its_place_and_a_worn_one_only_moves() {
    let data = Data::default();
    let items = closet();
    let worn = worn_closet();
    let pinned = HashSet::new();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    let unknown = board.drop_item(id(25), Place::Shoes, false).expect("an unknown piece");
    assert_eq!(unknown.learn, Some((id(25), Place::Shoes)));
    assert_eq!(unknown.remove, vec![id(7)]);
    let moved = board.drop_item(id(8), Place::Accessories, false).expect("ring moved");
    assert_eq!(
        moved,
        Change {
            learn: Some((id(8), Place::Accessories)),
            ..Default::default()
        }
    );
    assert!(!moved.changes_outfit());
    assert_eq!(
        board.drop_item(id(1), Place::Top, false),
        Err(Refusal::WrongPlace { belongs: Place::Body })
    );
}

#[test]
fn a_new_head_replaces_the_head_on_its_point_but_not_the_hair_there() {
    let data = Data::default();
    let items = closet();
    let worn = worn_closet();
    let pinned = HashSet::new();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    let head = board.drop_item(id(24), Place::Body, false).expect("head");
    assert_eq!(head.remove, vec![id(3)]);
    let shape = board.drop_item(id(26), Place::Body, false).expect("shape");
    assert!(shape.remove.is_empty(), "a body part replaces its type by itself");
}

#[test]
fn a_look_swaps_the_places_it_fills_and_keeps_the_body() {
    let data = Data::default();
    let items = closet();
    let worn = worn_closet();
    let pinned: HashSet<Uuid> = [id(11)].into_iter().collect();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    let look = [id(24), id(26), id(22), id(21), id(8)];
    let change = board.wear_look(&look, false).expect("look");
    assert_eq!(change.wear, vec![id(22), id(21)], "the look's body items stay out");
    assert!(change.kept_body);
    let off: HashSet<Uuid> = change.remove.iter().copied().collect();
    assert_eq!(
        off,
        [id(5), id(6), id(7)].into_iter().collect::<HashSet<Uuid>>(),
        "top, bottom and shoes; the ring is in the look"
    );
    assert!(!off.contains(&id(4)), "the hair stays: the look has none");
    let body = board.wear_look(&look, true).expect("body");
    assert_eq!(body.wear, vec![id(24), id(26)]);
    assert_eq!(body.remove, vec![id(3)]);
    let base = board.wear_look(&[id(24), id(10)], false).expect("a body-only look");
    assert_eq!(base.wear, vec![id(24)], "a look of body items only wears its body");
}

#[test]
fn taking_off_leaves_body_parts_and_pinned_items_on() {
    let data = Data::default();
    let items = closet();
    let worn = worn_closet();
    let pinned: HashSet<Uuid> = [id(11)].into_iter().collect();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    assert_eq!(board.take_off(&[id(1), id(11), id(4), id(20)]).remove, vec![id(4)]);
}

#[test]
fn the_attachment_limit_holds() {
    let data = Data::default();
    let mut items: Vec<ItemInfo> = (0..board::MAX_ATTACHMENTS as u128).map(|n| object(100 + n, "Thing", 6)).collect();
    items.push(object(500, "One more", 6));
    let worn: Vec<WornItem> = (0..board::MAX_ATTACHMENTS as u128)
        .map(|n| WornItem {
            item: id(100 + n),
            point: 6,
            layer: 0,
        })
        .collect();
    let pinned = HashSet::new();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    assert_eq!(
        board.drop_item(id(500), Place::Accessories, false),
        Err(Refusal::TooManyAttachments {
            limit: board::MAX_ATTACHMENTS
        })
    );
}

#[test]
fn going_back_takes_off_what_came_later_but_keeps_pinned_items_and_body_parts() {
    let items = [
        bodypart(1, "Shape", wt::SHAPE),
        bodypart(2, "Skin", wt::SKIN),
        object(3, "Old Hair", 2),
        object(4, "Bridge", 40),
        object(5, "New Hair", 2),
        bodypart(6, "New Skin", wt::SKIN),
    ];
    let worn = [id(1), id(2), id(3), id(4)];
    let pinned: HashSet<Uuid> = [id(4)].into_iter().collect();
    let d = diff(&worn, &[at(5, 2), at(6, 0)], lookup(&items), &pinned);
    assert_eq!(d.take_off, vec![id(2), id(3)]);
    assert_eq!(d.keep, vec![id(1)]);
    assert_eq!(d.pinned, vec![id(4)]);
    assert_eq!(d.put_on, vec![at(5, 2), at(6, 0)]);
    let wears = wear_requests(&d);
    assert!(!wears[0].replace && wears[0].point == 2);
    let same = diff(&[id(1), id(3)], &[at(1, 0), at(3, 2)], lookup(&items), &HashSet::new());
    assert!(same.is_empty());
}

#[test]
fn history_keeps_its_newest_states_and_skips_a_repeat() {
    let mut data = Data::default();
    let state = |n: u128| HistoryEntry {
        at: n as i64,
        items: vec![WornItem {
            item: id(n),
            ..Default::default()
        }],
        ..Default::default()
    };
    for n in 1..=45 {
        data.push_history(state(n));
    }
    assert_eq!(data.history.len(), HISTORY_LEN);
    assert_eq!(data.history[0].items[0].item, id(6));
    data.push_history(HistoryEntry { at: 99, ..state(45) });
    assert_eq!(data.history.len(), HISTORY_LEN);
    assert_eq!(data.history.pop().map(|h| h.at), Some(45));
    data.push_history(HistoryEntry::default());
    assert_eq!(data.history.len(), HISTORY_LEN - 1);
}

#[test]
fn wearing_counts_and_dates_the_item() {
    let mut data = Data::default();
    data.note_worn([id(1), id(1)], 100);
    let meta = &data.items[&id(1)];
    assert_eq!((meta.wear_count, meta.last_worn), (2, Some(100)));
    data.note_worn([Uuid::nil()], 100);
    assert!(!data.items.contains_key(&Uuid::nil()));
}

#[test]
fn missing_items_are_forgotten_after_thirty_days() {
    let mut data = Data::default();
    data.set_favorite(id(1), true);
    data.forget_missing(|_| false, 0);
    assert!(data.items.contains_key(&id(1)));
    data.forget_missing(|_| false, FORGET_AFTER_SECS - 1);
    assert!(data.items.contains_key(&id(1)));
    data.forget_missing(|_| false, FORGET_AFTER_SECS);
    assert!(data.items.is_empty());
}

#[test]
fn an_item_found_again_is_no_longer_missing() {
    let mut data = Data::default();
    data.set_favorite(id(1), true);
    data.forget_missing(|_| false, 0);
    data.forget_missing(|_| true, 10);
    assert_eq!(data.items[&id(1)].missing_since, None);
}

#[test]
fn custom_categories_come_and_go_with_what_uses_them() {
    let mut data = Data::default();
    let category = data.add_category("Evening", Some("violet".into())).expect("category");
    data.set_category(id(5), &category, true);
    data.rules.push(Rule {
        id: "r".into(),
        enabled: true,
        category: category.clone(),
        when: Condition {
            points: vec![2],
            ..Default::default()
        },
    });
    data.remove_category(&category);
    assert!(data.items.is_empty());
    assert!(data.rules.iter().all(|r| r.category != category));
    data.remove_category("jewelry");
    assert!(data.category_ids().contains(&"jewelry".to_string()));
    data.set_place(id(6), Some(Place::Shoes));
    data.set_place(id(6), None);
    assert!(data.items.is_empty(), "an item back on its own place is forgotten");
}

#[test]
fn sanitize_bounds_a_file_whatever_wrote_it() {
    let mut data = Data {
        version: 99,
        ..Default::default()
    };
    data.items.insert(
        id(2),
        ItemMeta {
            categories: ["unknown".into()].into_iter().collect(),
            ..Default::default()
        },
    );
    data.items.insert(
        Uuid::nil(),
        ItemMeta {
            favorite: true,
            ..Default::default()
        },
    );
    data.history = (0..60)
        .map(|n| HistoryEntry {
            at: n,
            items: vec![WornItem::default()],
            ..Default::default()
        })
        .collect();
    data.sanitize();
    assert_eq!(data.version, VERSION);
    assert!(data.items.is_empty());
    assert_eq!(data.history.len(), HISTORY_LEN);
    assert_eq!(data.history[0].at, 20);
}

#[test]
fn the_file_round_trips_and_a_broken_one_starts_empty() {
    let dir = std::env::temp_dir().join(format!("aurora-outfit-studio-{}", Uuid::new_v4()));
    let path = store::path(&dir);
    let mut data = Data::default();
    data.set_favorite(id(3), true);
    data.set_place(id(4), Some(Place::Hair));
    data.push_history(HistoryEntry {
        at: 5,
        label: "Evening".into(),
        items: worn(&[(6, 2)]),
    });
    store::write(&path, &data).expect("write");
    assert_eq!(store::read(&path), data);
    std::fs::write(&path, b"not json").expect("write");
    assert_eq!(store::read(&path), Data::default());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_older_or_newer_file_keeps_what_this_build_understands() {
    let dir = std::env::temp_dir().join(format!("aurora-outfit-studio-{}", Uuid::new_v4()));
    let path = store::path(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let item = id(1);
    let text = format!(
        r#"{{"format":"aurora-outfit-studio","version":2,"future":[1,2],
            "outfits":{{"{item}":{{"role":"base"}}}},
            "items":{{"{item}":{{"favorite":true,"place":"shoes"}}}},
            "view":{{"sort":"something_new","quick_panel":false}}}}"#
    );
    std::fs::write(&path, text).expect("write");
    let data = store::read(&path);
    assert!(data.items[&item].favorite);
    assert_eq!(data.items[&item].place, Some(Place::Shoes));
    assert_eq!(data.view.sort, Sort::Name);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn objects_that_never_arrive_are_asked_again_twice_then_shown() {
    use super::follow::{FIRST_CHECK, Follow, QUIET, Step};
    use std::cell::RefCell;
    use std::time::Duration;
    let t0 = std::time::Instant::now();
    let (a, b) = (id(1), id(2));
    assert!(Follow::new(Vec::new(), t0).is_none(), "a wear with no object has nothing to follow");
    let mut f = Follow::new(vec![(a, 0), (b, 5)], t0).expect("objects");
    let on = RefCell::new(HashSet::new());
    let attached = |x: Uuid| on.borrow().contains(&x);
    // the outfit write is acknowledged late: the clocks start then
    f.hold(t0 + Duration::from_secs(5));
    assert_eq!(f.step(attached, t0 + FIRST_CHECK), Step::Wait);
    on.borrow_mut().insert(a);
    let t1 = t0 + FIRST_CHECK + Duration::from_secs(10);
    assert_eq!(f.step(attached, t1), Step::Wait, "an object just arrived");
    // nothing more for QUIET: b again on its point; a was taken off since,
    // and is not asked for
    on.borrow_mut().remove(&a);
    assert_eq!(f.step(attached, t1 + QUIET), Step::Retry(vec![(b, 5)]));
    let t2 = t1 + QUIET;
    assert_eq!(
        f.step(attached, t2 + Duration::from_secs(10)),
        Step::Wait,
        "a retry is given its time"
    );
    assert_eq!(f.step(attached, t2 + FIRST_CHECK), Step::Retry(vec![(b, 5)]));
    let t3 = t2 + FIRST_CHECK;
    assert_eq!(f.step(attached, t3 + FIRST_CHECK), Step::GiveUp(vec![b]));
    let t4 = t3 + FIRST_CHECK;
    f.again(t4);
    assert_eq!(f.step(attached, t4), Step::Retry(vec![(b, 5)]), "asked again at once");
    on.borrow_mut().insert(b);
    assert_eq!(f.step(attached, t4 + Duration::from_secs(1)), Step::Done);
}

#[test]
fn a_folder_or_the_feet_tell_a_nameless_pieces_place() {
    let data = Data::default();
    let piece = |folders: &[&str], point: u8| ItemInfo {
        folders: folders.iter().map(|f| (*f).to_string()).collect(),
        ..object(1, "ANIME 018 part 3", point)
    };
    assert_eq!(place_of(&data, &piece(&[], 10), None), (Place::Accessories, Sure::Unknown));
    assert_eq!(
        place_of(&data, &piece(&["ANIME Summer Dress"], 10), None),
        (Place::Dress, Sure::Guessed)
    );
    assert_eq!(
        place_of(&data, &piece(&["Maitreya", "Leather Boots"], 10), None),
        (Place::Shoes, Sure::Guessed),
        "a body brand alone says nothing, the next folder up does"
    );
    assert_eq!(
        place_of(&data, &piece(&["Outfit top and skirt", "Hair"], 10), None),
        (Place::Accessories, Sure::Unknown),
        "two places in one name: no guess, and none from further up"
    );
    assert_eq!(place_of(&data, &piece(&[], 8), None), (Place::Shoes, Sure::Guessed));
    assert_eq!(
        place_of(
            &data,
            &ItemInfo {
                folders: vec!["Summer Dress".into()],
                ..object(2, "Gold Earrings", 13)
            },
            None
        ),
        (Place::Jewelry, Sure::Guessed),
        "the item's own name first"
    );
}

#[test]
fn a_category_with_its_own_place_holds_its_items() {
    use super::board::{board, own_board, own_place};
    let mut data = Data::default();
    let makeup = data.add_category("Makeup", None).expect("category");
    data.set_category_place(&makeup, true);
    let lipstick = clothing(1, "Zorblax Red", wt::TATTOO);
    let shirt = object(2, "Silk shirt", 1);
    let skin = bodypart(3, "Skin", wt::SKIN);
    let infos = [lipstick.clone(), shirt.clone(), skin.clone()];
    let lookup = |id: Uuid| infos.iter().find(|i| i.id == id).cloned();
    let worn: Vec<WornItem> = [(1, 0), (2, 1), (3, 0)]
        .into_iter()
        .map(|(n, point)| WornItem {
            item: id(n),
            point,
            ..Default::default()
        })
        .collect();
    let pinned = HashSet::new();
    let w = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup,
    };
    let change = w.drop_own(id(1), &makeup).expect("a worn tattoo layer goes in");
    assert!(!change.changes_outfit());
    assert_eq!(change.tag, Some((id(1), makeup.clone())));
    assert_eq!(w.drop_own(id(3), &makeup), Err(Refusal::WrongPlace { belongs: Place::Body }));
    data.set_category(id(1), &makeup, true);
    assert_eq!(own_place(&data, &lipstick, None), Some(makeup.clone()));
    assert_eq!(own_place(&data, &skin, None), None);
    let places = board(&data, &worn, &pinned, lookup);
    assert!(!places.values().flatten().any(|i| *i == id(1)), "not on Body any more");
    assert_eq!(own_board(&data, &worn, &pinned, lookup), vec![(makeup.clone(), vec![id(1)])]);
    let w = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup,
    };
    let back = w.drop_item(id(1), Place::Body, false).expect("back on its own place");
    assert_eq!(back.learn, Some((id(1), Place::Body)));
    data.set_place(id(1), Some(Place::Body));
    assert_eq!(own_place(&data, &lipstick, None), None, "a fixed place chosen by hand wins");
    // the makeup's rules put a layer they know there by themselves
    assert_eq!(own_place(&data, &clothing(4, "Red Lips", wt::TATTOO), None), Some(makeup));
}

#[test]
fn wearing_a_selection_puts_every_piece_on_and_swaps_only_the_places_holding_one_thing() {
    let data = Data::default();
    let items = closet();
    let worn = worn_closet();
    let pinned: HashSet<Uuid> = [id(11)].into_iter().collect();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    // boots, a necklace, a head and the worn blouse
    let picked = [id(21), id(23), id(24), id(5)];
    let change = board.wear_items(&picked).expect("selection");
    assert_eq!(change.wear, vec![id(21), id(23), id(24)], "the head goes on too");
    let off: HashSet<Uuid> = change.remove.iter().copied().collect();
    assert_eq!(
        off,
        [id(7), id(3)].into_iter().collect::<HashSet<Uuid>>(),
        "the sneakers, and the head on the new head's point; the ring stays"
    );
    // worn as a saved look, the same pieces would swap the jewellery and keep the body
    let look = board.wear_look(&picked, false).expect("look");
    assert!(look.remove.contains(&id(8)));
    assert!(!look.wear.contains(&id(24)));
}

#[test]
fn a_selected_piece_never_comes_off_for_another_and_a_worn_selection_is_already_on() {
    let data = Data::default();
    let items = closet();
    let worn = worn_closet();
    let pinned: HashSet<Uuid> = [id(11)].into_iter().collect();
    let board = Worn {
        data: &data,
        worn: &worn,
        pinned: &pinned,
        info: lookup(&items),
    };
    let both = board.wear_items(&[id(4), id(20)]).expect("hair");
    assert_eq!(both.wear, vec![id(20)]);
    assert!(both.remove.is_empty(), "the long hair is picked too");
    let alone = board.wear_items(&[id(20)]).expect("hair");
    assert_eq!(alone.remove, vec![id(4)]);
    assert_eq!(board.wear_items(&[id(5), id(8)]), Err(Refusal::AlreadyOn));
}

#[test]
fn the_first_run_help_is_remembered_and_an_older_file_shows_it() {
    let older: Data = serde_json::from_str(r#"{"format":"aurora-outfit-studio","version":1}"#).expect("parse");
    assert!(!older.intro_seen, "a file from before the help shows it once");
    let text = serde_json::to_string(&Data::default()).expect("json");
    assert!(!text.contains("intro_seen"), "left out of the file while false");
    let seen = Data {
        intro_seen: true,
        ..Default::default()
    };
    let back: Data = serde_json::from_str(&serde_json::to_string(&seen).expect("json")).expect("parse");
    assert!(back.intro_seen);
}

#[test]
fn a_head_shows_on_the_body_from_any_point_and_older_files_learn_it() {
    let mut data = Data::default();
    let head = object(1, "anime head", 6);
    assert_eq!(place_of(&data, &head, None), (Place::Body, Sure::Guessed), "worn on the right hand");
    assert_eq!(place_of(&data, &object(2, "Soft Smiler [FEMALE HEAD]", 12), None).0, Place::Body);
    // a file written before: the head rule still asks for the skull
    for rule in &mut data.rules {
        if rule.id == tagging::HEAD_WORDS {
            rule.when.points = vec![2];
        }
    }
    assert_eq!(place_of(&data, &head, None), (Place::Accessories, Sure::Unknown));
    data.sanitize();
    assert_eq!(place_of(&data, &head, None), (Place::Body, Sure::Guessed));
    // a rule the user set to other points stays as it is
    for rule in &mut data.rules {
        if rule.id == tagging::HEAD_WORDS {
            rule.when.points = vec![2, 12];
        }
    }
    data.sanitize();
    let kept = data.rules.iter().find(|r| r.id == tagging::HEAD_WORDS).expect("head rule");
    assert_eq!(kept.when.points, vec![2, 12]);
}

#[test]
fn a_category_of_the_users_takes_over_the_built_in_one_of_its_name() {
    let mut data = Data::default();
    data.rules.push(Rule {
        id: "own".into(),
        enabled: true,
        category: "makeup".into(),
        when: super::tagging::Condition {
            name_words: vec!["lipstick".into()],
            ..Default::default()
        },
    });
    data.set_category(id(1), "makeup", true);
    let own = data.add_category("Make-Up", None).expect("a category");
    assert_eq!(data.own_twin("makeup"), Some(&own));
    assert!(!data.category_ids().contains(&"makeup".to_string()), "one of the two in the list");
    assert!(data.rules.iter().any(|r| r.id == "own" && r.category == own));
    assert!(data.items.get(&id(1)).is_some_and(|m| m.categories.contains(&own)));
    assert!(data.own_twin("tops").is_none());
    data.remove_category(&own);
    assert!(data.category_ids().contains(&"makeup".to_string()));
}

#[test]
fn a_rule_the_user_deleted_does_not_come_back() {
    let mut data = Data::default();
    assert_eq!(data.rules_version, super::RULES_VERSION);
    data.rules.retain(|r| r.id != "hair");
    data.sanitize();
    assert!(!data.rules.iter().any(|r| r.id == "hair"));
}

#[test]
fn a_category_of_the_users_named_like_a_built_in_one_gives_its_place() {
    let mut data = Data::default();
    let (top, under) = (object(1, "Zorblax", 0), object(2, "Zorblax two", 0));
    data.set_category(top.id, "tops", true);
    data.set_category(under.id, "underwear", true);
    let own = data.add_category("Top", None).expect("a category");
    data.add_category("Underwear", None).expect("a category");
    data.add_category("Tops", None).expect("a second one");
    let plain = data.add_category("Zorblaxes", None).expect("a category");
    assert_eq!(data.builtin_of(&own), Some("tops"));
    assert_eq!(data.builtin_of("shoes"), Some("shoes"));
    assert_eq!(data.builtin_of(&plain), None);
    assert_eq!(data.categories.iter().filter(|c| data.builtin_of(&c.id) == Some("tops")).count(), 1);
    assert_eq!(place_of(&data, &top, None), (Place::Top, Sure::Chosen));
    assert_eq!(place_of(&data, &under, None), (Place::Underwear, Sure::Chosen));
    // and so does a rule of the user's for it
    data.rules.push(Rule {
        id: "own".into(),
        enabled: true,
        category: own,
        when: super::tagging::Condition {
            name_words: vec!["zorblax".into()],
            ..Default::default()
        },
    });
    assert_eq!(place_of(&data, &object(3, "Zorblax Pants", 0), None), (Place::Top, Sure::Guessed));
    // one that has no built-in name places nothing
    data.set_category(id(4), &plain, true);
    assert_eq!(place_of(&data, &object(4, "Quibble", 0), None), (Place::Accessories, Sure::Unknown));
}

#[test]
fn a_category_deleted_gives_back_what_it_had_taken_over() {
    let mut data = Data::default();
    data.set_category(id(1), "tops", true);
    data.set_category(id(2), "tops", false);
    let own = data.add_category("Top", None).expect("a category");
    let plain = data.add_category("Beach", None).expect("a category");
    data.set_category(id(3), &plain, true);
    assert!(data.items[&id(1)].categories.contains(&own));
    data.remove_category(&own);
    assert!(data.items.get(&id(1)).is_some_and(|m| m.categories.contains("tops")));
    assert!(data.items.get(&id(2)).is_some_and(|m| m.declined.contains("tops")));
    data.remove_category(&plain);
    assert!(!data.items.contains_key(&id(3)), "one of the user's alone is gone");
    // a second one of that name takes it over in turn
    let first = data.add_category("Top", None).expect("a category");
    let second = data.add_category("Tops", None).expect("a category");
    data.remove_category(&first);
    assert!(data.items[&id(1)].categories.contains(&second));
}

#[test]
fn a_newer_file_s_rules_can_come_again() {
    let mut data = Data {
        rules_version: super::RULES_VERSION + 1,
        ..Default::default()
    };
    data.rules.push(Rule {
        id: "masks-words".into(),
        enabled: true,
        category: "masks".into(),
        when: super::tagging::Condition {
            name_words: vec!["mask*".into()],
            ..Default::default()
        },
    });
    data.sanitize();
    assert!(!data.rules.iter().any(|r| r.id == "masks-words"));
    assert_eq!(data.rules_version, super::RULES_VERSION, "the newer build adds it again");
}

#[test]
fn suggestions_come_in_the_order_of_the_category_list() {
    let mut data = Data::default();
    let hats = data.add_category("Hats", None).expect("a category");
    let party = data.add_category("Party", None).expect("a category");
    for (n, category) in [(1, party.as_str()), (2, "shoes"), (3, "tops"), (4, hats.as_str())] {
        data.rules.push(Rule {
            id: format!("own {n}"),
            enabled: true,
            category: category.into(),
            when: super::tagging::Condition {
                name_words: vec!["zorblax".into()],
                ..Default::default()
            },
        });
    }
    let list = super::tagging::suggestions(&data, &object(1, "Zorblax", 0), None);
    assert_eq!(list, ["tops", "shoes", &hats, &party]);
}
