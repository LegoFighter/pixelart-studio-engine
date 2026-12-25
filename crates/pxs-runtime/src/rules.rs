//! The game's rules, checked in the engine itself: `logic/game.machine.json` is the game's states as a state machine
//! (written beside the Lua by whoever writes the game). Loading the game walks it: no state may trap the
//! player, every state must be reachable, and an end must be reachable from every state. While the game runs, each
//! `game.enter("<state>")` is held against it, so the Lua that plays and the model that was checked stay the same
//! thing. Nothing here stops a game: what is found is a line in the log and in `Rules`.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub const FILE: &str = "logic/game.machine.json";

/// `{"initial": "title", "states": {"title": {"start": "play"}, …}, "ends": ["lost"]}`
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Machine {
    pub initial: String,
    pub states: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub ends: Vec<String>,
}

impl Machine {
    /// Every state some path from `from` leads to, with the moves of the shortest one.
    fn walk(&self, from: &str) -> BTreeMap<String, String> {
        let mut seen = BTreeMap::from([(from.to_string(), from.to_string())]);
        let mut next = std::collections::VecDeque::from([from.to_string()]);
        while let Some(s) = next.pop_front() {
            for (event, to) in self.states.get(&s).into_iter().flatten() {
                if self.states.contains_key(to) && !seen.contains_key(to) {
                    let path = format!("{} > [{event}] {to}", seen[&s]);
                    seen.insert(to.clone(), path);
                    next.push_back(to.clone());
                }
            }
        }
        seen
    }

    /// What is wrong with the machine as it is written; empty: nothing.
    pub fn problems(&self) -> Vec<String> {
        if !self.states.contains_key(&self.initial) {
            return vec![format!("the first state “{}” is not among the states", self.initial)];
        }
        let mut out = vec![];
        for (s, moves) in &self.states {
            for (event, to) in moves {
                if !self.states.contains_key(to) {
                    out.push(format!("“{event}” leads from “{s}” to “{to}”, which does not exist"));
                }
            }
        }
        for e in self.ends.iter().filter(|e| !self.states.contains_key(*e)) {
            out.push(format!("the end “{e}” is not among the states"));
        }
        let reached = self.walk(&self.initial);
        for s in self.states.keys() {
            let Some(path) = reached.get(s) else {
                out.push(format!("nothing leads to “{s}”"));
                continue;
            };
            if self.ends.contains(s) {
                continue;
            }
            if self.states[s].is_empty() {
                out.push(format!("“{s}” is a dead end: {path}"));
            } else if !self.ends.is_empty() && !self.walk(s).keys().any(|r| self.ends.contains(r)) {
                out.push(format!("from “{s}” no end can be reached any more: {path}"));
            }
        }
        out
    }

    /// How many moves there are.
    pub fn moves(&self) -> usize {
        self.states.values().map(|m| m.len()).sum()
    }
}

/// The rules of a running game: the machine, what is wrong with it, and what the game did that it does not allow.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub machine: Option<Machine>,
    /// found when the game was loaded
    pub flaws: Vec<String>,
    /// found while it ran, each once
    pub broken: Vec<String>,
    /// the state the game said it is in; None: it has said nothing yet
    pub now: Option<String>,
    /// the moves seen so far: from, to
    pub seen: BTreeSet<(String, String)>,
}

impl Rules {
    /// The rules in the text of `logic/game.machine.json`.
    pub fn read(text: &[u8]) -> Rules {
        match serde_json::from_slice::<Machine>(text) {
            Ok(m) => Rules { flaws: m.problems(), machine: Some(m), ..Rules::default() },
            Err(e) => Rules { flaws: vec![format!("{FILE} cannot be read: {e}")], ..Rules::default() },
        }
    }

    /// Whether the game has rules at all.
    pub fn any(&self) -> bool {
        self.machine.is_some() || !self.flaws.is_empty()
    }

    pub fn ok(&self) -> bool {
        self.flaws.is_empty() && self.broken.is_empty()
    }

    /// How many of the machine's moves the game has made (two events between the same two states count as made together).
    pub fn made(&self) -> usize {
        let Some(m) = &self.machine else { return 0 };
        m.states.iter().map(|(s, moves)| moves.values().filter(|to| self.seen.contains(&(s.clone(), (*to).clone()))).count()).sum()
    }

    /// The game says it is in `state` now. Returns what is wrong with that, the first time it happens. Staying in a
    /// state is no move, unless the machine has one that leads back to it.
    pub fn enter(&mut self, state: &str) -> Option<String> {
        let Some(m) = &self.machine else {
            self.now = Some(state.to_string());
            return None;
        };
        let from = self.now.replace(state.to_string());
        // (the first word of a game is where it begins: the machine's first state, or a move from it)
        let from = match from {
            None if state == m.initial => return None,
            None => m.initial.clone(),
            Some(f) => f,
        };
        let allowed = m.states.get(&from).is_some_and(|moves| moves.values().any(|to| to == state));
        if allowed {
            self.seen.insert((from, state.to_string()));
            return None;
        }
        if from == state {
            return None;
        }
        let what = if m.states.contains_key(state) {
            format!("the game went from “{from}” to “{state}”, a move its rules do not have")
        } else {
            format!("the game went from “{from}” to “{state}”, a state its rules do not know")
        };
        if self.broken.contains(&what) || self.broken.len() >= 50 {
            return None;
        }
        self.broken.push(what.clone());
        Some(what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = r#"{"initial":"title","states":{"title":{"start":"play"},"play":{"hit":"lost","win":"won"},"won":{"again":"play"},"lost":{"again":"play"}},"ends":["won","lost"]}"#;

    #[test]
    fn a_sound_machine_has_no_flaws() {
        let r = Rules::read(GAME.as_bytes());
        assert!(r.ok() && r.any(), "{:?}", r.flaws);
        assert_eq!(r.machine.unwrap().moves(), 5);
    }

    #[test]
    fn flaws_are_found() {
        let r = Rules::read(br#"{"initial":"title","states":{"title":{"start":"play","shop":"shop","x":"nowhere"},"play":{"die":"lost"},"shop":{"look":"shelf"},"shelf":{"back":"shop"},"lost":{},"cellar":{"up":"play"},"trap":{}},"ends":["lost"]}"#);
        let all = r.flaws.join("\n");
        for want in ["“nowhere”, which does not exist", "nothing leads to “cellar”", "from “shop” no end can be reached any more: title > [shop] shop", "from “shelf” no end", "nothing leads to “trap”"] {
            assert!(all.contains(want), "{want} is missing in:\n{all}");
        }
        assert!(!all.contains("“lost”"), "{all}");
        assert!(Rules::read(br#"{"initial":"a","states":{"a":{"go":"b"},"b":{}}}"#).flaws[0].contains("“b” is a dead end: a > [go] b"));
        assert!(Rules::read(br#"{"initial":"z","states":{"a":{}}}"#).flaws[0].contains("“z”"));
        assert!(Rules::read(b"{").flaws[0].contains("cannot be read"));
    }

    #[test]
    fn the_running_game_is_held_against_it() {
        let mut r = Rules::read(GAME.as_bytes());
        for s in ["title", "play", "play", "won", "play", "lost"] {
            assert_eq!(r.enter(s), None, "{s}");
        }
        assert_eq!(r.made(), 4);
        assert!(r.enter("title").unwrap().contains("from “lost” to “title”, a move"));
        assert!(r.enter("shop").unwrap().contains("a state its rules do not know"));
        assert!(!r.ok());
        // (each is told once)
        r.enter("lost");
        let n = r.broken.len();
        assert_eq!((r.enter("title"), r.broken.len()), (None, n));
        // a game without rules says where it is and nothing is held against it
        let mut none = Rules::default();
        assert_eq!((none.enter("play"), none.any(), none.ok()), (None, false, true));
    }
}
