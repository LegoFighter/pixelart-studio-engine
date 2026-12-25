//! A dialogue that plays itself on a slide, by the rules `recipes.story` plays it by in the game: its lines come letter
//! by letter, its answers lead on, open a quest or finish one.

use crate::facts::{Answer, Dialogue, Story, When};
use std::collections::BTreeMap;

/// Letters a second, as in the game.
const PACE: f64 = 34.0;
/// How long a whole line stands before the next one.
const REST: f64 = 1.5;
/// How long the end of a talk stands before it begins again.
const END: f64 = 4.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// the dialogue the slide begins with
    first: String,
    /// the one that is spoken now
    pub now: String,
    pub line: usize,
    /// since when this line is spoken
    since: f64,
    /// the quests as they would be in the game by now
    quests: BTreeMap<String, String>,
    /// nothing is left to say
    pub over: bool,
}

/// The dialogues a talk can begin with: those no answer leads to, and all of them where every one is led to.
pub fn first(s: &Story) -> Vec<&Dialogue> {
    let led = |d: &Dialogue| s.dialogues.iter().any(|o| o.id != d.id && o.answers.iter().any(|a| a.to == d.id));
    let said = |d: &&Dialogue| d.lines.iter().any(|l| !l.text.trim().is_empty());
    let free: Vec<&Dialogue> = s.dialogues.iter().filter(said).filter(|d| !led(d)).collect();
    if free.is_empty() { s.dialogues.iter().filter(said).take(1).collect() } else { free }
}

impl Talk {
    pub fn begin(id: &str, t: f64) -> Talk {
        Talk { first: id.into(), now: id.into(), since: t, ..Default::default() }
    }

    pub fn of(&self, id: &str) -> bool {
        self.first == id
    }

    fn dialogue<'a>(&self, s: &'a Story) -> Option<&'a Dialogue> {
        s.dialogues.iter().find(|d| d.id == self.now)
    }

    /// Who speaks now, what they say, and how much of it is out.
    pub fn line<'a>(&self, s: &'a Story, t: f64) -> Option<(&'a str, &'a str, usize)> {
        let d = self.dialogue(s)?;
        let l = d.lines.get(self.line)?;
        let who = if l.by.is_empty() { d.who.as_str() } else { l.by.as_str() };
        let n = l.text.chars().count();
        Some((who, l.text.as_str(), (((t - self.since).max(0.0) * PACE) as usize).min(n)))
    }

    /// The answers, once the last line is out.
    pub fn answers<'a>(&self, s: &'a Story, t: f64) -> &'a [Answer] {
        match (self.dialogue(s), self.line(s, t)) {
            (Some(d), Some((_, text, out))) if self.line + 1 == d.lines.len() && out == text.chars().count() => &d.answers,
            _ => &[],
        }
    }

    /// Goes on by itself; true when another line begins.
    pub fn run(&mut self, s: &Story, t: f64) -> bool {
        let Some(d) = self.dialogue(s) else { return false };
        let Some((_, text, _)) = self.line(s, t) else { return false };
        let whole = text.chars().count() as f64 / PACE;
        let since = t - self.since;
        if self.line + 1 < d.lines.len() {
            if since > whole + REST {
                (self.line, self.since) = (self.line + 1, t);
                return true;
            }
        } else if d.answers.is_empty() && since > whole + END || self.over && since > whole + END {
            *self = Talk::begin(&self.first.clone(), t);
            return true;
        }
        false
    }

    /// Whether a condition holds after the answers so far. (As the game has it: a quest nobody touched is new.)
    fn holds(&self, w: &Option<When>) -> bool {
        w.as_ref().is_none_or(|w| {
            let is = if w.is.is_empty() { "done" } else { w.is.as_str() };
            w.quest.is_empty() || self.quests.get(&w.quest).map_or("new", String::as_str) == is
        })
    }

    /// The player gives this answer: quests open and end, and the talk goes on where it leads.
    pub fn answer(&mut self, s: &Story, a: &Answer, t: f64) {
        let state = |q: &BTreeMap<String, String>, id: &str| q.get(id).cloned().unwrap_or_else(|| "new".into());
        if let Some(q) = s.quests.iter().find(|q| q.id == a.opens && !a.opens.is_empty()) {
            let ready = q.after.iter().all(|b| !s.quests.iter().any(|o| o.id == *b) || state(&self.quests, b) == "done");
            if ready && state(&self.quests, &q.id) == "new" {
                self.quests.insert(q.id.clone(), "open".into());
            }
        }
        if s.quests.iter().any(|q| q.id == a.finishes) {
            self.quests.insert(a.finishes.clone(), "done".into());
        }
        match s.dialogues.iter().find(|d| d.id == a.to && !a.to.is_empty() && !d.lines.is_empty()).filter(|d| self.holds(&d.when)) {
            Some(d) => (self.now, self.line, self.since) = (d.id.clone(), 0, t),
            None => self.over = true,
        }
    }
}
