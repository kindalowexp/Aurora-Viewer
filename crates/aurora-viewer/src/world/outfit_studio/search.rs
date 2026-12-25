//! The words of a search (Outfit Studio, Aurora's own): each is looked for
//! on its own, in any order, in the name and then in the folders an item
//! lies in, whatever the case, the accents and the lettering. Shops write
//! their names in the fancy letters of Unicode ("𝓥𝓮𝓵𝓪", "Ｖｅｌａ"), which
//! nobody types into a search: they read as the plain ones.

use crate::world::inventory::Inventory;
use std::collections::HashMap;
use uuid::Uuid;

/// How far up the folders of an item are read: the product's folder, and
/// the one it lies in.
const FOLDERS: usize = 2;

/// What is typed into a search field, ready to be looked for; empty, it
/// finds everything.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    words: Vec<String>,
}

/// Where the words of a search are: the items named by them come before
/// those only their folder names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Found {
    Name,
    Folder,
}

impl Search {
    pub fn new(typed: &str) -> Self {
        Self {
            words: plain(typed).split_whitespace().map(str::to_owned).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Whether a name holds every word.
    pub fn finds(&self, name: &str) -> bool {
        self.is_empty() || {
            let name = plain(name);
            self.words.iter().all(|w| name.contains(w.as_str()))
        }
    }

    /// Whether an item's name holds every word, or its name and its folders
    /// between them.
    pub fn look(&self, name: &str, parent: Uuid, folders: &mut Folders) -> Option<Found> {
        if self.is_empty() {
            return Some(Found::Name);
        }
        self.look_in(&plain(name), move || folders.names(parent))
    }

    /// `look` in a name and the names of its folders (`Folders::names`) that
    /// are in plain letters already.
    pub fn look_in<'a>(&self, name: &str, folders: impl FnOnce() -> &'a str) -> Option<Found> {
        let mut missing = self.words.iter().filter(|w| !name.contains(w.as_str())).peekable();
        if missing.peek().is_none() {
            return Some(Found::Name);
        }
        let above = folders();
        missing.all(|w| above.contains(w.as_str())).then_some(Found::Folder)
    }
}

/// The names of the user's own folders as a search reads them, each folder
/// read once however many items lie in it.
pub struct Folders<'a> {
    inv: &'a Inventory,
    names: HashMap<Uuid, String>,
}

impl<'a> Folders<'a> {
    pub fn new(inv: &'a Inventory) -> Self {
        Self {
            inv,
            names: HashMap::new(),
        }
    }

    /// The names of a folder and of the one it lies in, on a line each so
    /// that no word is found across two; the system's folders (Clothing,
    /// Objects) say nothing of an item.
    pub fn names(&mut self, folder: Uuid) -> &str {
        let inv = self.inv;
        self.names.entry(folder).or_insert_with(|| {
            let mut out = String::new();
            let mut at = folder;
            for _ in 0..FOLDERS {
                let Some(f) = inv.folders.get(&at) else {
                    break;
                };
                if f.info.type_default == -1 {
                    out.push_str(&plain(&f.info.name));
                    out.push('\n');
                }
                at = f.info.parent;
            }
            out
        })
    }
}

/// A text in lower case and plain letters: without accents, the lettered
/// alphabets of Unicode read as the letters they draw.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
            continue;
        }
        for c in letter(c).to_lowercase() {
            match c {
                'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => out.push('a'),
                'æ' => out.push_str("ae"),
                'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => out.push('c'),
                'ď' | 'đ' | 'ð' => out.push('d'),
                'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => out.push('e'),
                'ĝ' | 'ğ' | 'ġ' | 'ģ' => out.push('g'),
                'ĥ' | 'ħ' => out.push('h'),
                'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' => out.push('i'),
                'ĵ' => out.push('j'),
                'ķ' => out.push('k'),
                'ĺ' | 'ļ' | 'ľ' | 'ł' => out.push('l'),
                'ñ' | 'ń' | 'ņ' | 'ň' => out.push('n'),
                'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ǒ' => out.push('o'),
                'œ' => out.push_str("oe"),
                'ŕ' | 'ŗ' | 'ř' => out.push('r'),
                'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => out.push('s'),
                'ß' => out.push_str("ss"),
                'ţ' | 'ť' | 'ŧ' | 'ț' => out.push('t'),
                'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ǔ' => out.push('u'),
                'ŵ' => out.push('w'),
                'ý' | 'ÿ' | 'ŷ' => out.push('y'),
                'ź' | 'ż' | 'ž' => out.push('z'),
                // the accents written after their letter, the joiners and
                // the variation selectors: nothing of their own
                '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200d}' | '\u{fe00}'..='\u{fe0f}' => {}
                // the spaces a name is spread with
                c if c.is_whitespace() => out.push(' '),
                c => out.push(c),
            }
        }
    }
    out
}

/// The plain letter or digit a character of Unicode's lettered alphabets
/// draws (bold, script, double-struck, full width, circled…); any other as
/// it is.
fn letter(c: char) -> char {
    let at = c as u32;
    // `n` letters after `from`, in an alphabet of 26
    let nth = |from: char, n: u32| char::from_u32(from as u32 + n).unwrap_or(c);
    match at {
        // the thirteen alphabets of mathematics, the capitals then the small
        // letters of each
        0x1d400..=0x1d6a3 => match (at - 0x1d400) % 52 {
            n @ 0..=25 => nth('a', n),
            n => nth('a', n - 26),
        },
        0x1d7ce..=0x1d7ff => nth('0', (at - 0x1d7ce) % 10),
        // full width
        0xff01..=0xff5e => nth('!', at - 0xff01),
        // circled, in brackets, in a square
        0x249c..=0x24b5 => nth('a', at - 0x249c),
        0x24b6..=0x24cf => nth('a', at - 0x24b6),
        0x24d0..=0x24e9 => nth('a', at - 0x24d0),
        0x1f130..=0x1f149 => nth('a', at - 0x1f130),
        0x1f150..=0x1f169 => nth('a', at - 0x1f150),
        0x1f170..=0x1f189 => nth('a', at - 0x1f170),
        _ => match c {
            // the letters mathematics had before its alphabets
            'ℬ' => 'b',
            'ℂ' | 'ℭ' => 'c',
            'ℰ' | 'ℯ' => 'e',
            'ℱ' => 'f',
            'ℊ' => 'g',
            'ℋ' | 'ℌ' | 'ℍ' | 'ℎ' => 'h',
            'ℐ' | 'ℑ' => 'i',
            'ℒ' | 'ℓ' => 'l',
            'ℳ' => 'm',
            'ℕ' => 'n',
            'ℴ' => 'o',
            'ℙ' => 'p',
            'ℚ' => 'q',
            'ℛ' | 'ℜ' | 'ℝ' => 'r',
            'ℤ' | 'ℨ' => 'z',
            // small capitals
            'ᴀ' => 'a',
            'ʙ' => 'b',
            'ᴄ' => 'c',
            'ᴅ' => 'd',
            'ᴇ' => 'e',
            'ꜰ' => 'f',
            'ɢ' => 'g',
            'ʜ' => 'h',
            'ɪ' => 'i',
            'ᴊ' => 'j',
            'ᴋ' => 'k',
            'ʟ' => 'l',
            'ᴍ' => 'm',
            'ɴ' => 'n',
            'ᴏ' => 'o',
            'ᴘ' => 'p',
            'ʀ' => 'r',
            'ꜱ' => 's',
            'ᴛ' => 't',
            'ᴜ' => 'u',
            'ᴠ' => 'v',
            'ᴡ' => 'w',
            'ʏ' => 'y',
            'ᴢ' => 'z',
            other => other,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::{FetchState, Folder};
    use aurora_net::inventory::InvFolder;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: u128, name: &str, kind: i32) {
        let info = InvFolder {
            id: id(n),
            parent: id(parent),
            name: name.into(),
            type_default: kind,
            version: 1,
            ..Default::default()
        };
        inv.folders.insert(
            id(n),
            Folder {
                info,
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library: false,
            },
        );
    }

    #[test]
    fn every_word_in_any_order() {
        let s = Search::new("  red VELA ");
        assert!(s.finds("[Shop] Vela Dress - Red"));
        assert!(s.finds("red vela"));
        assert!(!s.finds("Vela Dress - Blue"));
        // a part of a word, as before
        assert!(Search::new("dress").finds("Vela Minidress"));
        assert!(Search::new("[shop] ve").finds("[Shop] Vela Dress"));
        assert!(Search::new("   ").is_empty() && Search::new("").finds("anything"));
    }

    #[test]
    fn fancy_letters_and_accents_read_as_plain_ones() {
        for name in [
            "𝓥𝓮𝓵𝓪 Dress",
            "𝐕𝐞𝐥𝐚 Dress",
            "𝚅𝚎𝚕𝚊 Dress",
            "Ｖｅｌａ　Dress",
            "Ⓥⓔⓛⓐ Dress",
            "ᴠᴇʟᴀ dress",
            "Véla Dress",
            "Ve\u{301}la Dress",
            "🅅🄴🄻🄰 Dress",
        ] {
            assert!(Search::new("vela dress").finds(name), "{name} as {}", plain(name));
        }
        assert!(Search::new("ＶＥＬＡ").finds("vela"), "typed fancy too");
        assert!(Search::new("strasse 2").finds("Straße 𝟐"));
        assert!(Search::new("ドレス").finds("赤いドレス"));
    }

    #[test]
    fn the_folders_help_to_find_an_item() {
        let mut inv = Inventory::default();
        folder(&mut inv, 1, 0, "Clothing", 5);
        folder(&mut inv, 2, 1, "Noëlla Dress", -1);
        folder(&mut inv, 3, 2, "Reborn", -1);
        let mut folders = Folders::new(&inv);
        let s = Search::new("noella hud");
        assert_eq!(s.look("Noella HUD", id(3), &mut folders), Some(Found::Name));
        assert_eq!(s.look("HUD", id(3), &mut folders), Some(Found::Folder));
        assert_eq!(s.look("Alpha", id(3), &mut folders), None);
        // the system's folder is no name of an item's
        assert_eq!(Search::new("clothing").look("HUD", id(2), &mut folders), None);
        assert_eq!(Search::new("clothing").look("HUD", id(1), &mut folders), None);
        assert!(Found::Name < Found::Folder, "what is named so comes first");
    }
}
