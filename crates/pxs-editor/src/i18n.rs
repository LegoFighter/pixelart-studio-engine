//! The editor in other languages:
//! what it shows is written in English and swapped at the moment it is shown, from a catalog per language
//! (i18n/<code>.json: English → the language), with its numbers as {1}, {2} so the same words with other numbers need
//! one entry. What a catalog lacks stays English; the guides (help/*.md) stay English.
//!
//! Arabic and Hindi, which the site has, are not here: egui cannot shape their scripts yet. Czech and Danish are.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, RwLock};

/// The languages: code, own name.
pub const LANGS: &[(&str, &str)] = &[
    ("en", "English"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("pt-br", "Português (Brasil)"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("sv", "Svenska"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("tr", "Türkçe"),
    ("id", "Bahasa Indonesia"),
    ("vi", "Tiếng Việt"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("zh-cn", "简体中文"),
    ("zh-tw", "繁體中文"),
];

macro_rules! catalogs {
    ($($code:literal),*) => {
        fn raw(code: &str) -> &'static str {
            match code {
                $($code => include_str!(concat!("../i18n/", $code, ".json")),)*
                _ => "{}",
            }
        }
    };
}
catalogs!("de", "fr", "es", "pt-br", "it", "nl", "pl", "cs", "da", "sv", "ru", "uk", "tr", "id", "vi", "ja", "ko", "zh-cn", "zh-tw");

/// A language's words.
struct Catalog {
    words: HashMap<String, String>,
    /// the keys with places in them, the one with the most words of its own first: "Changed by {1}, {2} minutes ago" is
    /// asked before "{1} minutes ago", which would fit the same sentence
    places: Vec<String>,
}

impl Catalog {
    fn new(words: HashMap<String, String>) -> Catalog {
        let mut places: Vec<String> = words.keys().filter(|k| k.contains("{1}")).cloned().collect();
        places.sort_by_key(|k| (std::cmp::Reverse(k.len()), k.clone()));
        Catalog { words, places }
    }

    fn read(code: &str) -> Catalog {
        Catalog::new(serde_json::from_str(raw(code)).unwrap_or_default())
    }
}

static NOW: RwLock<(&str, Option<&'static Catalog>)> = RwLock::new(("en", None));
static LOADED: OnceLock<RwLock<HashMap<&'static str, &'static Catalog>>> = OnceLock::new();

/// The language the system asks for (LANG, LC_ALL, LC_MESSAGES), if the editor has it; else English.
pub fn system() -> &'static str {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(v) = std::env::var(var) {
            let v = v.to_ascii_lowercase().replace('_', "-");
            let v = v.split(['.', ':', '@']).next().unwrap_or("").to_string();
            if v.is_empty() || v == "c" || v == "posix" {
                continue;
            }
            if let Some((c, _)) = LANGS.iter().find(|(c, _)| *c == v) {
                return c;
            }
            if v.starts_with("pt") {
                return "pt-br";
            }
            if v.starts_with("zh") {
                return if v.contains("tw") || v.contains("hk") || v.contains("hant") { "zh-tw" } else { "zh-cn" };
            }
            let short = v.split('-').next().unwrap_or("");
            if let Some((c, _)) = LANGS.iter().find(|(c, _)| *c == short) {
                return c;
            }
        }
    }
    "en"
}

/// Speaks this language from now on ("" or an unknown code: the system's).
pub fn set(code: &str) {
    let code: &'static str = LANGS.iter().map(|(c, _)| *c).find(|c| *c == code).unwrap_or_else(system);
    // (a game played in here speaks as the editor does: `game.language`)
    pxs_runtime::tongue::set(code);
    let cat = if code == "en" {
        None
    } else {
        let loaded = LOADED.get_or_init(Default::default);
        let have = loaded.read().unwrap().get(code).copied();
        Some(have.unwrap_or_else(|| {
            let m: &'static Catalog = Box::leak(Box::new(Catalog::read(code)));
            loaded.write().unwrap().insert(code, m);
            m
        }))
    };
    *NOW.write().unwrap() = (code, cat);
}

/// The language spoken now.
pub fn now() -> &'static str {
    NOW.read().unwrap().0
}

/// Words in the language spoken now (as they are, where the catalog lacks them).
pub fn tr(text: &str) -> String {
    let Some(cat) = NOW.read().unwrap().1 else { return text.to_string() };
    if let Some(t) = cat.words.get(text) {
        return t.clone();
    }
    // (numbers: {1}, {2} in the key, put back in the translation)
    let mut key = String::with_capacity(text.len());
    let mut nums: Vec<&str> = vec![];
    let mut i = 0;
    let b = text.as_bytes();
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let s = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            nums.push(&text[s..i]);
            key.push_str(&format!("{{{}}}", nums.len()));
        } else {
            let ch = text[i..].chars().next().unwrap();
            key.push(ch);
            i += ch.len_utf8();
        }
    }
    let Some(t) = cat.words.get(&key).filter(|_| !nums.is_empty()) else { return by_template(cat, text).unwrap_or_else(|| text.to_string()) };
    let mut out = t.clone();
    for (n, v) in nums.iter().enumerate().rev() {
        out = out.replace(&format!("{{{}}}", n + 1), v);
    }
    out
}

/// The words with names or other words in them ("What should {1} have?"): the catalog's keys with placeholders,
/// matched against the text, what stands in each place put into the translation as it is.
fn by_template(cat: &Catalog, text: &str) -> Option<String> {
    for key in &cat.places {
        if let Some(vals) = fit(key, text) {
            let mut out = cat.words[key].clone();
            for (n, v) in vals.iter().enumerate().rev() {
                out = out.replace(&format!("{{{}}}", n + 1), v);
            }
            return Some(out);
        }
    }
    None
}

/// What stands in the places {1}, {2} … of a key, if the text is the key with something in each.
fn fit<'a>(key: &str, text: &'a str) -> Option<Vec<&'a str>> {
    // (the key as words between places, in order)
    let mut lits = vec![];
    let mut rest = key;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}') else { break };
        if !rest[i + 1..i + j].chars().all(|c| c.is_ascii_digit()) || j == 1 {
            break;
        }
        lits.push(&rest[..i]);
        rest = &rest[i + j + 1..];
    }
    lits.push(rest);
    // (a key with hardly any words of its own, "{1} {2}", would fit nearly anything)
    if lits.iter().map(|l| l.chars().filter(|c| c.is_alphabetic()).count()).sum::<usize>() < 4 {
        return None;
    }
    if lits.len() < 2 || !text.starts_with(lits[0]) || !text.ends_with(lits[lits.len() - 1]) || text.len() < lits.iter().map(|l| l.len()).sum::<usize>() {
        return None;
    }
    let mut at = lits[0].len();
    let end = text.len() - lits[lits.len() - 1].len();
    let mut vals = vec![];
    for lit in &lits[1..lits.len() - 1] {
        let i = text.get(at..end)?.find(lit)?;
        if i == 0 {
            return None;
        }
        vals.push(&text[at..at + i]);
        at += i + lit.len();
    }
    if at >= end {
        return None;
    }
    vals.push(&text[at..end]);
    Some(vals)
}

/// A font of the system for the scripts the editor's own fonts lack (Japanese, Korean, Chinese), with its index in a
/// collection; none when the system has none (the words then show as boxes, which is why the language menu names
/// itself in English too).
pub fn cjk_font() -> Option<(&'static [u8], u32)> {
    // (read once each: the app asks again with every change of its colours, and such a file is some thirty megabytes)
    static READ: Mutex<Vec<(&str, &[u8])>> = Mutex::new(Vec::new());
    let wanted: &[(&str, u32)] = match now() {
        "ja" => &[("/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc", 0), ("/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc", 0), ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0), ("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", 0), ("C:\\Windows\\Fonts\\YuGothR.ttc", 0), ("C:\\Windows\\Fonts\\meiryo.ttc", 0)],
        "ko" => &[("/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc", 1), ("/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc", 1), ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 1), ("/System/Library/Fonts/AppleSDGothicNeo.ttc", 0), ("C:\\Windows\\Fonts\\malgun.ttf", 0)],
        "zh-cn" => &[("/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc", 2), ("/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc", 2), ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2), ("/System/Library/Fonts/PingFang.ttc", 0), ("C:\\Windows\\Fonts\\msyh.ttc", 0)],
        "zh-tw" => &[("/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc", 3), ("/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc", 3), ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 3), ("/System/Library/Fonts/PingFang.ttc", 0), ("C:\\Windows\\Fonts\\msjh.ttc", 0)],
        _ => return None,
    };
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    wanted.iter().find_map(|&(path, index)| {
        if let Some((_, bytes)) = read.iter().find(|(p, _)| *p == path) {
            return Some((*bytes, index));
        }
        let bytes: &'static [u8] = Vec::leak(std::fs::read(path).ok()?);
        read.push((path, bytes));
        Some((bytes, index))
    })
}

/// The words of every language, for the tests of what shows them.
#[cfg(test)]
pub fn all() -> impl Iterator<Item = (&'static str, HashMap<String, String>)> {
    LANGS.iter().map(|(code, _)| (*code, serde_json::from_str(raw(code)).unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Numbers are taken out of the words and put back; what the catalog lacks stays as it is.
    #[test]
    fn words_and_numbers() {
        let m: &'static Catalog = Box::leak(Box::new(Catalog::new(HashMap::from([
            ("Save".to_string(), "Speichern".to_string()),
            ("{1} of {2} done".to_string(), "{2} gesamt, {1} fertig".to_string()),
        ]))));
        *NOW.write().unwrap() = ("de", Some(m));
        assert_eq!(tr("Save"), "Speichern");
        assert_eq!(tr("3 of 12 done"), "12 gesamt, 3 fertig");
        assert_eq!(tr("Not here 5"), "Not here 5");
        assert_eq!(fit("What should {1} have?", "What should Hold the Hub have?"), Some(vec!["Hold the Hub"]));
        assert_eq!(fit("{1} · {2} credits", "Team · 12 credits"), Some(vec!["Team", "12"]));
        assert_eq!(fit("What should {1} have?", "What should have?"), None);
        assert_eq!(fit("{1} {2}", "Hold the Hub"), None);
        *NOW.write().unwrap() = ("en", None);
        assert_eq!(tr("Save"), "Save");
    }

    /// The sentence has one entry in the catalog that says it best: of two that fit, one has more words of its own.
    fn one_entry(cat: &Catalog, text: &str, german: &str) {
        let fitting: Vec<&String> = cat.places.iter().filter(|k| fit(k, text).is_some()).collect();
        assert!(!fitting.is_empty() && fitting.get(1).is_none_or(|k| k.len() + 4 < fitting[0].len() && fitting[0].contains(k.trim_start_matches("{1}"))), "{text}: {fitting:?}");
        assert_eq!(by_template(cat, text).as_deref(), Some(german));
    }

    // The sentences about save files carry paths and names. Each fits one entry of the German catalog and no other
    // (two that fit would be taken by chance), also when the path has numbers in it. (The catalog is read here; the
    // language spoken is not changed.)
    #[test]
    fn the_words_about_save_files_fit_one_entry_each() {
        let cat = Catalog::read("de");
        for (text, german) in [
            ("Saved to /home/x/Games 2/Moon 3.pxge", "Gespeichert in /home/x/Games 2/Moon 3.pxge"),
            ("Folder: /home/x/Documents/pixelart.studio", "Ordner: /home/x/Documents/pixelart.studio"),
            ("Moon 2.pxge is not a save file of this game.", "Moon 2.pxge ist keine Speicherdatei dieses Spiels."),
            ("Moon.pxge is the save file of another game: Sun 2", "Moon.pxge ist die Speicherdatei eines anderen Spiels: Sun 2"),
            ("Moon.pxge was changed since this game was opened from it or saved to it.", "Moon.pxge wurde geändert, seit dieses Spiel daraus geöffnet oder darin gespeichert wurde."),
            ("Moon 2.pxge holds another save of this game, last saved on 2026-12-22.", "Moon 2.pxge enthält einen anderen Stand dieses Spiels, zuletzt gespeichert am 2026-12-22."),
            ("sounds/long.wav is larger than a save file takes.", "sounds/long.wav ist größer, als eine Speicherdatei aufnimmt."),
            ("con.lua cannot be in a save file: rename it.", "con.lua kann nicht in einer Speicherdatei stehen: Benenne die Datei um."),
        ] {
            one_entry(&cat, text, german);
        }
        // (and what is said without a name is there word for word)
        for text in ["This save file is damaged or incomplete.", "This file was saved with a newer Engine. Update the Engine to open it.", "Save to file…", "Open a file", "Replace it"] {
            assert!(cat.words.get(text).is_some_and(|t| !t.is_empty() && t != text), "{text}");
        }
    }

    // The sentences about posted games that carry a name, a file or somebody's words: each fits one entry of the
    // German catalog and no other. What the server says itself is never looked up; the Engine's own words for each
    // kind of refusal (pxs_api::posting) are there word for word. No German sentence says "beta", and none names
    // the site games were posted on before.
    #[test]
    fn the_words_about_posted_games_fit_one_entry_each() {
        let cat = Catalog::read("de");
        for (text, german) in [
            ("Moon 2 is on pixelart.studio.", "Moon 2 ist auf pixelart.studio."),
            ("A game is posted with a whole idea card. Still missing: Ziel, Das Eigene.", "Posten geht erst mit einer vollständigen Ideenkarte. Es fehlt noch: Ziel, Das Eigene."),
            ("This file is too big for a posted game: atlas/page 2.png", "Diese Datei ist für ein gepostetes Spiel zu groß: atlas/page 2.png"),
            ("This file cannot be posted as it is: scripts/page 2.lua", "Diese Datei kannst du so nicht posten: scripts/page 2.lua"),
            ("pixelart.studio could not draw this asset just now: lamp-2", "pixelart.studio konnte dieses Asset gerade nicht zeichnen: lamp-2"),
            (
                "This game has sound files (sounds/hit.wav). A posted game makes its sounds in code with the synthesizer: take the files out before posting.",
                "Dieses Spiel hat Sounddateien (sounds/hit.wav). Ein gepostetes Spiel macht seine Sounds im Code mit dem Synthesizer: Nimm die Dateien vor dem Posten heraus.",
            ),
            (
                "This game has sound files (sounds/1.ogg, sounds/2.ogg und 3 weitere). A posted game makes its sounds in code with the synthesizer: take the files out before posting.",
                "Dieses Spiel hat Sounddateien (sounds/1.ogg, sounds/2.ogg und 3 weitere). Ein gepostetes Spiel macht seine Sounds im Code mit dem Synthesizer: Nimm die Dateien vor dem Posten heraus.",
            ),
            ("and 3 more", "und 3 weitere"),
            ("3 MB of 100 MB are used on pixelart.studio.", "Auf pixelart.studio sind 3 MB von 100 MB belegt."),
            ("pixelart.studio refused the request (teapot).", "pixelart.studio hat die Anfrage abgelehnt (teapot)."),
            ("12 players told you something.", "12 Spieler haben dir etwas geschrieben."),
        ] {
            one_entry(&cat, text, german);
        }
        for text in [
            "Posting games on pixelart.studio is not open yet.",
            "pixelart.studio does not know this sign-in any more. Disconnect under Settings and sign in again.",
            "This team cannot post games.",
            "The rules have changed. Read them again, then post.",
            "A game is posted with a whole idea card (goal, action, resistance, twist).",
            "You have 20 games up, the most there may be.",
            "That was a lot at once. Try again in an hour.",
            "A posted game holds no sound files: it makes its sounds in code with the synthesizer.",
            "Sound files stay on this computer: pixelart.studio takes none.",
            "That game is gone from pixelart.studio.",
            "To share it you sign in once. It costs nothing.",
            "I have read the rules, and that is how it is.",
            "It stays your game. Nobody gets its files.",
            crate::exporting::MOVED,
            crate::savefile::NO_PROJECT,
            "The game is not saved on pixelart.studio, and what is posted is what is saved there.",
            "Take the game down…",
            "I have read it",
            "Report this text",
            // (one player is not "1 players", in neither language; and the answers of the sheet are words too)
            "1 player told you something.",
            "Your new version is kept there. Nobody sees the game until pixelart.studio puts it back.",
            "just right",
            "not really",
        ] {
            assert!(cat.words.get(text).is_some_and(|t| !t.is_empty() && t != text), "{text}");
        }
        assert_eq!((cat.words["Share"].as_str(), cat.words["Everybody can play it."].as_str()), ("Teilen", "Jeder kann es spielen."));
        assert_eq!(cat.words["1 player told you something."], "1 Spieler hat dir etwas geschrieben.");
        for (key, german) in &cat.words {
            let low = german.to_lowercase();
            assert!(!low.contains("minigames") && !key.to_lowercase().contains("minigames"), "{key}");
            // (the one place for the word is the small mark beside Story)
            assert!(key == "Beta" || !low.split(|c: char| !c.is_alphabetic()).any(|w| w == "beta"), "{key}: {german}");
        }
    }

    // The sentences about two people at one game carry a name, a file and a number: each fits one entry of the German
    // catalog and no other, also when the name has spaces in it.
    #[test]
    fn the_words_about_two_people_fit_one_entry_each() {
        let cat = Catalog::read("de");
        for (text, german) in [
            ("From Bo of the Hills", "Von Bo of the Hills"),
            ("Bo Hill changed page 2.lua: you have the new version.", "Bo Hill hat page 2.lua geändert: Du hast die neue Fassung."),
            ("Bo Hill changed 12 files: you have the new versions.", "Bo Hill hat 12 Dateien geändert: Du hast die neuen Fassungen."),
            ("Bo Hill changed main.lua too.", "Bo Hill hat main.lua auch geändert."),
            ("Bo Hill changed main.lua too. Which one stays?", "Bo Hill hat main.lua auch geändert. Welche Fassung bleibt?"),
            ("Another version of main.lua is in the cloud save.", "Im Cloud-Speicher liegt eine andere Fassung von main.lua."),
            ("Another version of main.lua is in the cloud save. Which one stays?", "Im Cloud-Speicher liegt eine andere Fassung von main.lua. Welche bleibt?"),
            ("main.lua was deleted while you changed it. Does yours stay?", "main.lua wurde gelöscht, während du daran gearbeitet hast. Soll deine Fassung bleiben?"),
            ("Take the one from Bo Hill", "Die von Bo Hill nehmen"),
            ("Changed by Bo Hill, 5 minutes ago", "Vor 5 Minuten von Bo Hill geändert"),
            ("Changed by Bo 2, 3 days ago", "Vor 3 Tagen von Bo 2 geändert"),
            ("Changed by Bo Hill, yesterday", "Gestern von Bo Hill geändert"),
            ("Last changed by Bo Hill", "Zuletzt geändert von Bo Hill"),
            ("You cannot open “Moon 2” any more.", "Du kannst „Moon 2“ nicht mehr öffnen."),
        ] {
            one_entry(&cat, text, german);
        }
    }
}
