//! Brings the rules of a saved wardrobe up to the ones a new wardrobe
//! starts with, once (`RULES_VERSION`). The words the Studio first came
//! with matched too much ("pump*" a pumpkin, "rock" every stone) and knew
//! no underwear, stockings, hats or makeup.
//!
//! Only a rule still as it came is changed, whatever the order of its
//! words; a rule with one word more or less is the user's and stays as it
//! is, and so do a rule turned off, a category given to a rule, and a rule
//! deleted: neither it nor one that took a part of it over comes back.

use super::tagging::{self, HUD_WORDS};
use super::{Data, MAX_RULES, Rule, wt};
use std::collections::BTreeSet;

/// The rules whose words or kinds changed since, as they came first: the
/// id, the wearable types, the words.
const OLD_RULES: &[(&str, &[u8], &str)] = &[
    (
        "jewelry-words",
        &[],
        "ring rings earring* necklace* bracelet* anklet* pendant* choker* piercing* jewel* kette ohrring* armband schmuck halskette",
    ),
    (
        "shoes",
        &[],
        "shoe* boot* heel* sneaker* sandal* pump* schuh* stiefel* slipper* loafer*",
    ),
    ("shoes-type", &[wt::SHOES, wt::SOCKS], ""),
    (
        "tops",
        &[],
        "top shirt* blouse* sweater* hoodie* jacket* coat* tank* tee bra bluse pullover jacke mantel",
    ),
    (
        "bottoms",
        &[],
        "pants jeans shorts skirt* trousers leggings hose rock panties thong*",
    ),
    ("dresses", &[], "dress* gown* kleid* robe* jumpsuit*"),
    ("skin", &[wt::SKIN, wt::TATTOO, wt::UNIVERSAL], ""),
];

/// The new rules that took a part of an old one over: without the old one,
/// which the user deleted, they stay away, and beside one turned off they
/// are off.
const PARTS_OF: &[(&str, &str)] = &[
    (HUD_WORDS, "huds"),
    ("tops-type", "tops"),
    ("bottoms-type", "bottoms"),
    ("stockings-type", "shoes-type"),
    ("skin-words", "skin"),
    ("skin-layers", "skin"),
    ("tattoos-type", "skin"),
];

/// The rules that were there from the first: one that is missing was
/// deleted.
const FIRST: &[&str] = &[
    "huds",
    "jewelry-words",
    "alphas",
    "skin",
    "body",
    tagging::BODY_WORDS,
    tagging::HEAD_WORDS,
    "hair",
    "shoes",
    "shoes-type",
    "tops",
    "bottoms",
    "dresses",
];

/// Whether the rule `id` came with `word` once: in a rule the user changed
/// it is still the Studio's word, not one the user added.
pub fn was_word(id: &str, word: &str) -> bool {
    let word = word.trim();
    let old = OLD_RULES.iter().filter(|(rule, ..)| *rule == id);
    old.flat_map(|(.., words)| words.split_whitespace())
        .any(|w| w.eq_ignore_ascii_case(word))
}

/// Whether `rule` is still as it first came.
fn untouched(data: &Data, rule: &Rule, start: &Rule) -> bool {
    let Some((_, types, words)) = OLD_RULES.iter().find(|(id, ..)| *id == rule.id) else {
        return false;
    };
    let now: BTreeSet<String> = rule.when.name_words.iter().map(|w| w.trim().to_lowercase()).collect();
    let kinds: BTreeSet<u8> = rule.when.wearable_types.iter().copied().collect();
    rule.when.points.is_empty()
        && kinds == types.iter().copied().collect()
        && now == words.split_whitespace().map(str::to_owned).collect()
        && (rule.category == start.category || data.own_twin(&start.category) == Some(&rule.category))
}

/// Brings the rules of a file from before `RULES_VERSION` up to it: the
/// built-in rules it lacks are added, and the words that moved to another
/// built-in category leave the rules the user did not change.
pub fn update_rules(data: &mut Data) {
    for start in tagging::default_rules() {
        if let Some(at) = data.rules.iter().position(|r| r.id == start.id) {
            if untouched(data, &data.rules[at], &start) {
                data.rules[at].when = start.when;
            }
            continue;
        }
        if FIRST.contains(&start.id.as_str()) || data.rules.len() >= MAX_RULES {
            continue;
        }
        let part_of = PARTS_OF.iter().find(|(id, _)| *id == start.id).map(|(_, old)| *old);
        let enabled = match part_of {
            Some(old) => match data.rules.iter().find(|r| r.id == old) {
                Some(old) => old.enabled,
                None => continue,
            },
            None => true,
        };
        let category = data.own_twin(&start.category).cloned().unwrap_or_else(|| start.category.clone());
        data.rules.push(Rule {
            enabled,
            category,
            ..start
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::tagging::Condition;
    use super::*;

    /// The rules of a file from before `RULES_VERSION`.
    fn old_file() -> Data {
        let start = tagging::default_rules();
        let rules = FIRST.iter().map(|id| {
            let mut rule = start.iter().find(|r| r.id == *id).cloned().expect("a rule of the first");
            if let Some((_, types, words)) = OLD_RULES.iter().find(|(old, ..)| old == id) {
                rule.when = Condition {
                    points: Vec::new(),
                    wearable_types: types.to_vec(),
                    name_words: words.split_whitespace().map(str::to_owned).collect(),
                };
            }
            rule
        });
        Data {
            rules: rules.collect(),
            rules_version: 0,
            ..Default::default()
        }
    }

    fn sorted(rules: &[Rule]) -> Vec<Rule> {
        let mut rules = rules.to_vec();
        rules.sort_by(|a, b| a.id.cmp(&b.id));
        rules
    }

    fn rule<'a>(data: &'a mut Data, id: &str) -> &'a mut Rule {
        data.rules.iter_mut().find(|r| r.id == id).expect("a rule")
    }

    fn has(data: &Data, id: &str) -> bool {
        data.rules.iter().any(|r| r.id == id)
    }

    #[test]
    fn an_untouched_file_gets_the_rules_a_new_one_has() {
        let mut data = old_file();
        // the order of the words is nobody's choice
        rule(&mut data, "tops").when.name_words.reverse();
        data.sanitize();
        assert_eq!(sorted(&data.rules), sorted(&tagging::default_rules()));
        let once = data.clone();
        data.sanitize();
        assert_eq!(data, once);
        update_rules(&mut data);
        assert_eq!(data, once, "twice is once");
        // a file without rules has them already
        let mut empty: Data = serde_json::from_str("{}").expect("parse");
        assert_eq!(empty.rules_version, 0);
        empty.sanitize();
        assert_eq!(empty.rules, tagging::default_rules());
    }

    #[test]
    fn a_rule_the_user_changed_stays_as_it_is() {
        let mut data = old_file();
        rule(&mut data, "tops").when.name_words.push("kimono".into());
        rule(&mut data, "shoes").when.name_words.pop();
        rule(&mut data, "dresses").category = "tops".into();
        rule(&mut data, "bottoms").enabled = false;
        data.rules.push(Rule {
            id: "mine".into(),
            enabled: false,
            category: "shoes".into(),
            when: Condition {
                name_words: vec!["pump*".into()],
                ..Default::default()
            },
        });
        let before = data.clone();
        data.sanitize();
        let was = |id: &str| before.rules.iter().find(|r| r.id == id);
        for id in ["tops", "shoes", "dresses", "mine"] {
            assert_eq!(data.rules.iter().find(|r| r.id == id), was(id), "{id}");
        }
        let start = tagging::default_rules();
        let bottoms = rule(&mut data, "bottoms").clone();
        assert!(!bottoms.enabled, "off stays off");
        assert_eq!(Some(&bottoms.when), start.iter().find(|r| r.id == "bottoms").map(|r| &r.when));
        assert!(!rule(&mut data, "bottoms-type").enabled, "a part of a rule turned off");
        assert!(rule(&mut data, "tops-type").enabled && rule(&mut data, "underwear-words").enabled);
    }

    #[test]
    fn a_rule_the_user_deleted_stays_away_with_its_parts() {
        let mut data = old_file();
        data.rules.retain(|r| !matches!(r.id.as_str(), "dresses" | "skin" | "shoes-type"));
        data.sanitize();
        for id in [
            "dresses",
            "skin",
            "skin-words",
            "skin-layers",
            "tattoos-type",
            "shoes-type",
            "stockings-type",
        ] {
            assert!(!has(&data, id), "{id}");
        }
        assert!(has(&data, "tattoos-words") && has(&data, "stockings-words"), "new ones, no parts");
        // and a new rule deleted after the update does not come back
        data.rules.retain(|r| r.id != "hats-words");
        data.sanitize();
        assert!(!has(&data, "hats-words"));
    }

    #[test]
    fn a_category_of_the_users_gets_the_rules_of_its_name() {
        let mut data = old_file();
        // written before the Studio had one of that name
        data.categories.push(super::super::Category {
            id: "own".into(),
            name: Some("Make-up".into()),
            ..Default::default()
        });
        let item = uuid::Uuid::from_u128(1);
        data.set_category(item, "own", true);
        data.sanitize();
        assert_eq!(rule(&mut data, "makeup-words").category, "own");
        assert_eq!(rule(&mut data, "makeup-layers").category, "own");
        assert_eq!(rule(&mut data, "tattoos-words").category, "tattoos");
        assert!(data.items[&item].categories.contains("own"), "what was put in it by hand stays");
        let once = data.clone();
        data.sanitize();
        assert_eq!(data, once);
        // one called like a rule's category that moved its words
        let mut data = old_file();
        data.categories.push(super::super::Category {
            id: "own".into(),
            name: Some("Tops".into()),
            ..Default::default()
        });
        data.sanitize();
        assert_eq!(rule(&mut data, "tops").category, "own");
        assert!(!rule(&mut data, "tops").when.name_words.contains(&"bra".to_string()));
    }

    #[test]
    fn the_list_of_rules_stays_within_its_limit() {
        let mut data = old_file();
        let mine = |n: usize| Rule {
            id: format!("mine {n}"),
            category: "tops".into(),
            when: Condition {
                name_words: vec!["kana".into()],
                ..Default::default()
            },
            ..Default::default()
        };
        data.rules.extend((data.rules.len()..MAX_RULES - 1).map(mine));
        data.sanitize();
        assert_eq!(data.rules.len(), MAX_RULES);
        assert!(has(&data, &format!("mine {}", MAX_RULES - 2)), "no rule of the user's makes room");
    }

    #[test]
    fn a_file_of_a_build_without_the_new_rules_gets_them() {
        // it wrote version 1 beside the first rules
        let mut data = old_file();
        data.rules_version = 1;
        data.sanitize();
        assert_eq!(sorted(&data.rules), sorted(&tagging::default_rules()));
        assert_eq!(data.rules_version, super::super::RULES_VERSION);
    }
}
