//! The language of whoever plays, as a game reads it in `game.language`: two or three small letters, "en" when nobody
//! says. The page of the web player says it (`pxs_language`), the editor says its own, else the system is asked.
use std::sync::RwLock;

static SAID: RwLock<Option<String>> = RwLock::new(None);

/// "de-AT", "de_DE.UTF-8", "DE" → "de"; `None` for what names no language ("C", "", "4711").
fn code(s: &str) -> Option<String> {
    let c = s.split(['-', '_', '.', ':', '@']).next()?.to_ascii_lowercase();
    ((2..=3).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_lowercase())).then_some(c)
}

/// Whoever plays speaks this. A word that names no language changes nothing.
pub fn set(language: &str) {
    if let (Some(c), Ok(mut said)) = (code(language), SAID.write()) {
        *said = Some(c);
    }
}

pub fn now() -> String {
    if let Some(c) = SAID.read().ok().and_then(|s| s.clone()) {
        return c;
    }
    ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find_map(|v| code(&v))
        .unwrap_or_else(|| "en".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_its_first_letters() {
        for (said, is) in [("de-AT", Some("de")), ("de_DE.UTF-8", Some("de")), ("EN", Some("en")), ("gsw", Some("gsw")), ("C", None), ("", None), ("C.UTF-8", None), ("47", None)] {
            assert_eq!(code(said).as_deref(), is, "{said:?}");
        }
    }

    #[test]
    fn what_was_said_counts_and_nonsense_does_not() {
        set("fr-CA");
        assert_eq!(now(), "fr");
        set("");
        set("../..");
        assert_eq!(now(), "fr");
    }
}
