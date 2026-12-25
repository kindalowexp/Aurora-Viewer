//! `AURORA_DEMO_OUTFIT_STUDIO=products` and the modes built on it: product
//! folders for the demo's inventory, every name made up. A dress in several
//! bodies and sizes, a hair with extras, boots in halves, a makeup, a kit of
//! tights in layers, a box still to unpack and two whose product is there.
//! In memory only.

use super::{AT_CLOTHING, AT_OBJECT, wt};
use crate::world::appearance;
use crate::world::inventory::{FetchState, Folder, Inventory};
use aurora_net::inventory::{InvFolder, InvItem};
use uuid::Uuid;

/// The cards the modes open their panel or menu on.
pub const DRESS: &str = "Vela Dress";
pub const HAIR: &str = "Juna Hair";
pub const KIT: &str = "Tilda - Layered Pantyhose";

const BODY_NAME: &str = "[BODY] Legacy (f) Perky";
/// The asset type and the flags: the wearable's type, an object's point.
type Kind = (i32, u32);
const WORN: Kind = (AT_OBJECT, 5);
const HUD: Kind = (AT_OBJECT, 35);
/// An object never worn, as a box comes.
const BOX: Kind = (AT_OBJECT, 0);
const ALPHA: Kind = (AT_CLOTHING, wt::ALPHA as u32);
const TATTOO: Kind = (AT_CLOTHING, wt::TATTOO as u32);

/// The outfits of `pictures`: each one folder whose pieces all show the
/// picture of the whole outfit, and of the first what is worn.
fn outfits() -> Vec<(&'static str, Vec<(String, Kind)>)> {
    let pieces = |of: &str, names: &[&str]| names.iter().map(|name| (format!("{of} {name}"), WORN)).collect::<Vec<_>>();
    let mut mira = pieces("Mira", &["Top", "Skirt", "Boots", "Choker", "Bag", "Harness"]);
    mira.extend([
        ("Mira Stockings".to_owned(), TATTOO),
        ("Mira Alpha".to_owned(), ALPHA),
        ("Mira HUD".to_owned(), HUD),
    ]);
    vec![
        ("Mira Outfit", mira),
        ("Nola Outfit", pieces("Nola", &["Jacket", "Pants", "Heels", "Hat", "Gloves"])),
    ]
}

const OUTFIT_WORN: [&str; 5] = ["Mira Top", "Mira Skirt", "Mira Boots", "Mira Choker", "Mira Bag"];

/// The folders under the inventory's root, each with its items.
fn products() -> Vec<(&'static str, Vec<(String, Kind)>)> {
    let named = |name: &str, kind: Kind| (name.to_owned(), kind);
    let mut dress = Vec::new();
    for body in ["Legacy", "Legacy Perky", "Reborn", "Maitreya"] {
        dress.extend(["S", "M", "L"].map(|size| (format!("{DRESS} - {body} - {size}"), WORN)));
    }
    dress.extend([named("Vela Dress - HUD", HUD), named("Vela Dress - Alpha", ALPHA)]);
    let mut hair = Vec::new();
    for size in ["Size 1", "Size 2"] {
        hair.extend(["-", "+", "++"].map(|chest| (format!("{HAIR} / {size} / Boobs {chest}"), WORN)));
        hair.push((format!("Juna Hat ({size})"), WORN));
    }
    hair.extend([named("Juna Hair / Bangs", WORN), named("Juna Hair / HUD", HUD)]);
    let mut boots = vec![named("Orla Boots - HUD", HUD)];
    let mut blush = Vec::new();
    for feet in ["Flat", "Mid", "High"] {
        boots.extend(["Left", "Right"].map(|side| (format!("Orla Boots - {feet} - {side}"), WORN)));
    }
    for colour in ["Rose", "Coral", "Plum"] {
        blush.extend(["40%", "70%", "100%"].map(|strength| (format!("Runa Blush - {colour} - {strength}"), TATTOO)));
    }
    let mut kit = vec![named("Tilda - Layered Pantyhose FULL 2.3 1K", BOX)];
    for colour in ["Black", "Brown", "Pink", "Red", "White Tintable"] {
        kit.extend(["1 Tilda - Waistband", "1 Tilda - Scallop Waistband"].map(|cut| (format!("{cut} {colour}"), TATTOO)));
        let cuts = ["Pantyhose", "Ribbed Pantyhose", "One Leg", "One Leg Open", "Shorts"];
        kit.extend(cuts.map(|cut| (format!("2 Tilda - {cut} {colour}"), TATTOO)));
    }
    kit.extend(
        [
            "Sock Overlay Tintable V2",
            "Swirl Overlay Legs Tintable",
            "Swirl Overlay Arms Tintable",
        ]
        .map(|over| (format!("3 Tilda - {over}"), TATTOO)),
    );
    vec![
        ("Vela Dress", dress),
        ("Juna Hair", hair),
        ("Orla Boots", boots),
        ("Runa Blush", blush),
        ("Tilda - Layered Pantyhose FULL 2.4 2K Update", kit),
        ("Legacy Body", vec![named(BODY_NAME, WORN)]),
        (
            "Boxes",
            vec![named("Sena Skirt Unpacker", WORN), named("Vela Dress Unpacker", WORN)],
        ),
    ]
}

/// Adds the products to the demo's inventory, the mesh body worn, so that
/// the cards have a body to pick for.
pub fn seed(inv: &mut Inventory, agent: Uuid) {
    add(inv, agent, 0x0F17_0000, products(), &[BODY_NAME]);
}

/// Adds the outfits of `pictures`, the first worn: each item with the
/// number of its outfit, whose picture it is to show.
pub fn seed_outfits(inv: &mut Inventory, agent: Uuid) -> Vec<(Uuid, usize)> {
    add(inv, agent, 0x0F18_0000, outfits(), &OUTFIT_WORN)
}

/// Adds folders of made-up items, their ids from `base` on, those of the
/// names in `worn` put on: each item with the number of its folder.
fn add(
    inv: &mut Inventory,
    agent: Uuid,
    base: u128,
    folders: Vec<(&'static str, Vec<(String, Kind)>)>,
    worn: &[&str],
) -> Vec<(Uuid, usize)> {
    let id = |n: u128| Uuid::from_u128(base + n);
    let maker = id(0xFFFF);
    let root = inv.root;
    let mut n = 0;
    let mut next = || {
        n += 1;
        id(n)
    };
    let (mut items, mut of) = (Vec::new(), Vec::new());
    for (number, (name, pieces)) in folders.into_iter().enumerate() {
        let folder = next();
        let info = InvFolder {
            id: folder,
            parent: root,
            name: name.into(),
            type_default: -1,
            version: 1,
            ..Default::default()
        };
        inv.folders.insert(
            folder,
            Folder {
                info,
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library: false,
            },
        );
        if let Some(root) = inv.folders.get_mut(&root) {
            root.children.push(folder);
        }
        items.extend(pieces.into_iter().map(|(name, (asset_type, flags))| InvItem {
            id: next(),
            parent: folder,
            name,
            asset_type,
            inv_type: if asset_type == AT_OBJECT { 6 } else { 18 },
            flags,
            creator: maker,
            owner: agent,
            base_mask: 0x7fff_ffff,
            owner_mask: 0x7fff_ffff,
            ..Default::default()
        }));
        of.resize(items.len(), number);
    }
    inv.add_items(items.clone());
    if let Some(cof) = appearance::cof(inv) {
        let mut links = appearance::folder_links(inv, cof);
        links.extend(
            items
                .iter()
                .filter(|it| worn.contains(&it.name.as_str()))
                .map(appearance::item_link),
        );
        appearance::demo_replace(inv, agent, cof, &links);
    }
    items.iter().map(|it| it.id).zip(of).collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Data, store::Store, unpack};
    use super::*;

    #[test]
    fn the_demo_products_are_the_cards_its_pictures_show() {
        let mut inv = Inventory::default();
        let root = Uuid::from_u128(1);
        let info = InvFolder {
            id: root,
            name: "My Inventory".into(),
            type_default: 8,
            ..Default::default()
        };
        inv.folders.insert(
            root,
            Folder {
                info,
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library: false,
            },
        );
        inv.root = root;
        seed(&mut inv, Uuid::from_u128(2));
        let found = Store::in_memory(Data::default()).variants_now(&inv);
        let mut cards: Vec<String> = found
            .all()
            .iter()
            .map(|g| {
                let rows: Vec<String> = g.rows.iter().map(|r| format!("{}={}", r.label, r.values.join(","))).collect();
                let extras: Vec<&str> = g.extras.iter().map(|e| e.label.as_str()).collect();
                let title = g.title.as_deref().unwrap_or_default();
                format!(
                    "{title} | {} | {} | huds {} | alphas {} | halves {}",
                    rows.join(" "),
                    extras.join(","),
                    g.huds.len(),
                    g.alphas.len(),
                    g.together.len()
                )
            })
            .collect();
        cards.sort();
        assert_eq!(
            cards,
            [
                "Juna Hair | Size=1,2 Chest=-,+,++ | Bangs,Hat | huds 1 | alphas 0 | halves 0",
                "Juna Hat | Size=1,2 |  | huds 0 | alphas 0 | halves 0",
                "Orla Boots | Feet=Flat,Mid,High |  | huds 1 | alphas 0 | halves 3",
                "Runa Blush | Strength=40%,70%,100% =Coral,Plum,Rose |  | huds 0 | alphas 0 | halves 0",
                "Tilda - Layered Pantyhose | Style=Pantyhose,One Leg,One Leg Open,Ribbed Pantyhose,Shorts =Black,Brown,Pink,Red,White Tintable | Waistband,Swirl Arms,Swirl Legs,Sock | huds 0 | alphas 0 | halves 0",
                "Vela Dress | =Legacy,Legacy Perky,Maitreya,Reborn Size=S,M,L |  | huds 1 | alphas 1 | halves 0",
            ]
        );
        let mut hidden: Vec<&str> = unpack::hidden(&inv, &Data::default())
            .iter()
            .filter_map(|id| inv.items.get(id))
            .map(|it| it.name.as_str())
            .collect();
        hidden.sort_unstable();
        assert_eq!(
            hidden,
            ["Tilda - Layered Pantyhose FULL 2.3 1K", "Vela Dress Unpacker"],
            "their product is there"
        );
    }
}
