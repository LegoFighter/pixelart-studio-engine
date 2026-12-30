//! The story, walked: `data/story.json` as `recipes.story` plays it, every way through its quests and dialogues. Found
//! are quests that never open or never end, dialogues nobody ever hears, and the answer after which a quest is lost for
//! good. Quests and dialogues are few and each is one of three things, so all ways can be tried, and nothing has to be
//! proven. What the Lua does is taken from its calls (`story.finish("bell")`); where one does not name its quest, it may
//! be any: the check would rather miss something than say what is not so.
//!
//! The states of the game itself (title, play, lost) are the runtime's to check, `logic/game.machine.json` (rules.rs).

use crate::facts::{Loose, Place, Story};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// So many moments of a story are looked at. With more of them the names and the order are checked, and that is said.
const MOMENTS: usize = 20_000;
/// And so much is looked up on the way: a stranger's file may be anything.
const LOOKS: usize = 40_000_000;
/// A story beyond these is not looked at (docs/decks.md has the limits of the Story page, far below them).
const QUESTS: usize = 64;
const DIALOGUES: usize = 1_000;
/// So many findings are told, the rest is counted.
const TOLD: usize = 6;
const NEW: u8 = 0;
const OPEN: u8 = 1;
const DONE: u8 = 2;

/// What is wrong with the story of a game, by its files; empty: nothing, or it has none.
pub fn of(files: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let Some(Ok(story)) = files.get("data/story.json").map(|b| serde_json::from_slice::<Story>(b)) else { return vec![] };
    let scripts: Vec<String> =
        files.iter().filter(|(p, _)| p.starts_with("scripts/") && p.ends_with(".lua")).map(|(_, b)| String::from_utf8_lossy(b).into_owned()).collect();
    check(&story, &scripts)
}

/// The same with the scripts of the game. Without `recipes.story` in them the game plays its story its own way, and only
/// what holds for every way is looked at: the names, and quests that wait for each other.
pub fn check(story: &Story, scripts: &[String]) -> Vec<String> {
    if story.quests.len() > QUESTS || story.dialogues.len() > DIALOGUES || story.characters.len() > DIALOGUES {
        return vec![format!("more than {QUESTS} quests or {DIALOGUES} dialogues: it was not checked")];
    }
    let mut out: Vec<String> = story.loose().iter().map(gone).collect();
    let waiting = circles(story);
    out.extend(waiting.iter().map(|ids| match &ids[..] {
        [one] => format!("the quest “{one}” waits for itself (after): it never opens"),
        many => format!("the quests {} wait for each other (after): none of them ever opens", many.iter().map(|q| format!("“{q}”")).collect::<Vec<_>>().join(", ")),
    }));
    if let Some(calls) = Calls::of(scripts) {
        let known: BTreeSet<&str> = waiting.iter().flatten().map(String::as_str).collect();
        match Walk::through(story, &calls) {
            Some(walk) => out.extend(walk.flaws(&known)),
            None => out.push("it has too many ways to try them all: only the names and what waits for what were checked".into()),
        }
    }
    if out.len() > TOLD {
        let more = out.len() - TOLD;
        out.truncate(TOLD);
        out.push(format!("and {more} more like these"));
    }
    out
}

fn gone(l: &Loose) -> String {
    let (kind, id, gone) = (l.list.kind(), &l.id, &l.gone);
    match l.place {
        Place::Giver => format!("the {kind} “{id}” is given by “{gone}”, who is not among the characters"),
        Place::After => format!("the {kind} “{id}” waits for the quest “{gone}”, which does not exist"),
        Place::Speaker => format!("in the {kind} “{id}” speaks “{gone}”, who is not among the characters"),
        Place::When => format!("the {kind} “{id}” asks for the quest “{gone}”, which does not exist"),
        Place::Leads => format!("an answer in “{id}” leads to the dialogue “{gone}”, which does not exist"),
        Place::Opens => format!("an answer in “{id}” opens the quest “{gone}”, which does not exist"),
        Place::Finishes => format!("an answer in “{id}” finishes the quest “{gone}”, which does not exist"),
    }
}

/// The quests that wait for each other in a circle, each circle once.
fn circles(story: &Story) -> Vec<Vec<String>> {
    let after: BTreeMap<&str, Vec<&str>> = story.quests.iter().map(|q| (q.id.as_str(), q.after.iter().map(String::as_str).collect())).collect();
    let behind = |q: &str| {
        let (mut seen, mut next) = (BTreeSet::new(), after.get(q).cloned().unwrap_or_default());
        while let Some(a) = next.pop() {
            if after.contains_key(a) && seen.insert(a) {
                next.extend(&after[a]);
            }
        }
        seen
    };
    let all: BTreeMap<&str, BTreeSet<&str>> = after.keys().map(|q| (*q, behind(q))).collect();
    let (mut out, mut told) = (vec![], BTreeSet::new());
    for q in all.keys().filter(|q| all[*q].contains(*q)) {
        if told.insert(*q) {
            let circle: Vec<&str> = all.keys().copied().filter(|o| o == q || all[q].contains(o) && all[o].contains(q)).collect();
            told.extend(&circle);
            out.push(circle.into_iter().map(String::from).collect());
        }
    }
    out
}

/// What the game's Lua does with its story: the things it names, and `any` where a call does not say which.
#[derive(Default, Debug)]
struct Called {
    named: BTreeSet<String>,
    any: bool,
}

impl Called {
    fn has(&self, id: &str) -> bool {
        self.any || self.named.contains(id)
    }
}

#[derive(Default, Debug)]
struct Calls {
    talk: Called,
    with: Called,
    open: Called,
    finish: Called,
}

impl Calls {
    /// None: no script plays the story with `recipes.story`.
    fn of(scripts: &[String]) -> Option<Calls> {
        let scripts: Vec<String> = scripts.iter().map(|s| s.lines().map(|l| l.split("--").next().unwrap_or("")).collect::<Vec<_>>().join("\n")).collect();
        let (mut names, mut plays) = (BTreeSet::new(), false);
        for s in &scripts {
            for (at, _) in s.match_indices("recipes.story") {
                plays = true;
                // `local story = require("recipes.story")`: the word before the =
                let line = &s[s[..at].rfind('\n').map_or(0, |n| n + 1)..at];
                let before = line.rfind("require").map(|r| line[..r].trim_end()).and_then(|l| l.strip_suffix('=')).map(str::trim_end);
                let name: String = before.unwrap_or("").chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                names.insert(name.chars().rev().collect::<String>());
            }
        }
        if !plays {
            return None;
        }
        let nameless = names.contains("");
        let read = |function: &str| {
            let mut called = Called { any: nameless, ..Called::default() };
            for (s, name) in scripts.iter().flat_map(|s| names.iter().filter(|n| !n.is_empty()).map(move |n| (s, n))) {
                let call = format!("{name}.{function}");
                for (at, _) in s.match_indices(&call) {
                    let word = |c: char| c.is_alphanumeric() || c == '_';
                    let rest = &s[at + call.len()..];
                    if s[..at].chars().next_back().is_some_and(word) || rest.starts_with(word) {
                        continue;
                    }
                    let rest = rest.trim_start();
                    let rest = rest.strip_prefix('(').unwrap_or(rest).trim_start();
                    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'');
                    let text = quote.and_then(|q| rest[1..].split_once(q));
                    match text {
                        // ("bell_" .. n names none)
                        Some((id, then)) if !then.trim_start().starts_with("..") => called.named.insert(id.to_string()),
                        _ => {
                            called.any = true;
                            false
                        }
                    };
                }
            }
            called
        };
        Some(Calls { talk: read("talk"), with: read("with"), open: read("open"), finish: read("finish") })
    }
}

/// A moment: how every quest stands, and the dialogue that is open.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Moment {
    quests: Vec<u8>,
    on: Option<usize>,
}

/// What leads from one moment to another: a dialogue begins or ends, an answer (of a dialogue, by its place), or the Lua
/// opens or finishes a quest.
#[derive(Clone, Copy)]
enum Move {
    Begin(usize),
    End(usize),
    Answer(usize, usize),
    Open(usize),
    Finish(usize),
}

/// Every moment the story can come to, how it got there first, and where each leads.
struct Walk<'a> {
    story: &'a Story,
    calls: &'a Calls,
    moments: Vec<Moment>,
    from: Vec<Option<(usize, Move)>>,
    leads: Vec<Vec<(usize, Move)>>,
}

impl<'a> Walk<'a> {
    /// None: there are too many moments to look at each.
    fn through(story: &'a Story, calls: &'a Calls) -> Option<Walk<'a>> {
        let first = Moment { quests: vec![NEW; story.quests.len()], on: None };
        let mut w = Walk { story, calls, moments: vec![first.clone()], from: vec![None], leads: vec![] };
        let (mut known, mut next) = (HashMap::from([(first, 0)]), VecDeque::from([0]));
        let answers: usize = story.dialogues.iter().map(|d| d.answers.len()).sum();
        let each = story.quests.len() + answers / story.dialogues.len().max(1) + story.dialogues.len() * (w.speakers().len() + 1);
        while let Some(at) = next.pop_front() {
            if at * each > LOOKS {
                return None;
            }
            let mut leads = vec![];
            for (to, how) in w.moves(&w.moments[at]) {
                let i = match known.get(&to) {
                    Some(i) => *i,
                    None if w.moments.len() == MOMENTS => return None,
                    None => {
                        let i = w.moments.len();
                        known.insert(to.clone(), i);
                        w.moments.push(to);
                        w.from.push(Some((at, how)));
                        next.push_back(i);
                        i
                    }
                };
                leads.push((i, how));
            }
            w.leads.push(leads);
        }
        Some(w)
    }

    fn quest(&self, id: &str) -> Option<usize> {
        self.story.quests.iter().position(|q| q.id == id)
    }

    /// Whether a dialogue can be opened as the quests stand.
    fn holds(&self, d: usize, quests: &[u8]) -> bool {
        let d = &self.story.dialogues[d];
        let when = d.when.as_ref().filter(|w| !w.quest.is_empty());
        let is = |w: &crate::facts::When| self.quest(&w.quest).map_or(NEW, |q| quests[q]) == if w.is == "new" { NEW } else if w.is == "open" { OPEN } else { DONE };
        !d.lines.is_empty() && when.is_none_or(is)
    }

    fn may_open(&self, q: usize, quests: &[u8]) -> bool {
        quests[q] == NEW && self.story.quests[q].after.iter().all(|a| self.quest(a).is_none_or(|a| quests[a] == DONE))
    }

    /// The dialogue `story.with(who)` opens now: the last one in the list whose condition holds.
    fn now(&self, who: &str, quests: &[u8]) -> Option<usize> {
        (0..self.story.dialogues.len()).rev().find(|d| self.story.dialogues[*d].who == who && self.holds(*d, quests))
    }

    fn speakers(&self) -> BTreeSet<&str> {
        self.story.dialogues.iter().map(|d| d.who.as_str()).filter(|w| !w.is_empty() && self.calls.with.has(w)).collect()
    }

    fn opened(&self, q: &str) -> bool {
        self.calls.open.has(q) || self.story.dialogues.iter().any(|d| d.answers.iter().any(|a| a.opens == q))
    }

    fn finished(&self, q: &str) -> bool {
        self.calls.finish.has(q) || self.story.dialogues.iter().any(|d| d.answers.iter().any(|a| a.finishes == q))
    }

    fn said(&self, m: Move) -> String {
        let (dialogue, quest) = (|d: usize| &self.story.dialogues[d], |q: usize| &self.story.quests[q].id);
        match m {
            Move::Begin(d) => format!("the beginning of “{}”", dialogue(d).id),
            Move::End(d) => format!("the end of “{}”", dialogue(d).id),
            Move::Answer(d, a) => format!("“{}” in “{}”", short(&dialogue(d).answers[a].text), dialogue(d).id),
            Move::Open(q) => format!("the game opens “{}”", quest(q)),
            Move::Finish(q) => format!("the game finishes “{}”", quest(q)),
        }
    }

    fn moves(&self, m: &Moment) -> Vec<(Moment, Move)> {
        let mut out = vec![];
        let with = |q: usize, to: u8| {
            let mut quests = m.quests.clone();
            quests[q] = to;
            quests
        };
        if let Some(at) = m.on {
            let d = &self.story.dialogues[at];
            if d.answers.is_empty() {
                out.push((Moment { quests: m.quests.clone(), on: None }, Move::End(at)));
            }
            for (i, a) in d.answers.iter().enumerate() {
                let mut quests = m.quests.clone();
                if let Some(q) = self.quest(&a.opens).filter(|q| self.may_open(*q, &quests)) {
                    quests[q] = OPEN;
                }
                if let Some(q) = self.quest(&a.finishes) {
                    quests[q] = DONE;
                }
                let on = self.story.dialogues.iter().position(|d| !a.to.is_empty() && d.id == a.to).filter(|d| self.holds(*d, &quests));
                out.push((Moment { quests, on }, Move::Answer(at, i)));
            }
            return out;
        }
        let heard = |d: usize| (Moment { quests: m.quests.clone(), on: Some(d) }, Move::Begin(d));
        out.extend(self.speakers().into_iter().filter_map(|w| self.now(w, &m.quests)).map(heard));
        for d in (0..self.story.dialogues.len()).filter(|d| self.calls.talk.has(&self.story.dialogues[*d].id) && self.holds(*d, &m.quests)) {
            out.push(heard(d));
        }
        for (q, quest) in self.story.quests.iter().enumerate() {
            if self.calls.open.has(&quest.id) && self.may_open(q, &m.quests) {
                out.push((Moment { quests: with(q, OPEN), on: None }, Move::Open(q)));
            }
            // (a game finishes what is open. One that nothing opens is done at once)
            let ready = m.quests[q] == OPEN || m.quests[q] == NEW && !self.opened(&quest.id);
            if self.calls.finish.has(&quest.id) && ready {
                out.push((Moment { quests: with(q, DONE), on: None }, Move::Finish(q)));
            }
        }
        out
    }

    /// The way to a moment: the answers and calls that led there, the last four of them.
    fn way(&self, mut at: usize) -> String {
        let mut out = vec![];
        while let Some((before, how)) = self.from[at] {
            if self.moments[before].quests != self.moments[at].quests {
                out.push(self.said(how));
            }
            at = before;
        }
        let cut = out.len() > 4;
        out.truncate(4);
        out.reverse();
        format!("{}{}", if cut { "… > " } else { "" }, out.join(" > "))
    }

    fn flaws(&self, known: &BTreeSet<&str>) -> Vec<String> {
        let mut out = vec![];
        let quests = &self.story.quests;
        let ever = |q: usize, is: u8| self.moments.iter().any(|m| m.quests[q] == is);
        let mut never: BTreeSet<&str> = known.clone();
        for (q, quest) in quests.iter().enumerate().filter(|(_, q)| !known.contains(q.id.as_str())) {
            let id = &quest.id;
            if !ever(q, OPEN) && !ever(q, DONE) {
                never.insert(id);
                let waits = quest.after.iter().find(|a| never.contains(a.as_str()) || self.quest(a).is_some_and(|a| !ever(a, DONE)));
                out.push(match waits {
                    _ if !self.opened(id) && !self.finished(id) => format!("nothing opens the quest “{id}”: no answer does (opens), and no script calls story.open(\"{id}\")"),
                    Some(a) => format!("the quest “{id}” never opens: it waits for “{a}”, which is never done"),
                    None => format!("the quest “{id}” never opens: what opens it is never reached"),
                });
            } else if !ever(q, DONE) {
                out.push(if self.finished(id) {
                    format!("the quest “{id}” opens and never ends: the dialogue that finishes it is never heard while it is open")
                } else {
                    format!("the quest “{id}” opens and never ends: no answer finishes it (finishes), and no script calls story.finish(\"{id}\")")
                });
            }
        }
        for (i, d) in self.story.dialogues.iter().enumerate().filter(|(_, d)| !d.lines.is_empty()) {
            if self.moments.iter().any(|m| m.on == Some(i)) {
                continue;
            }
            // (the one a character says instead, whenever this one could be said)
            let could: Vec<usize> = self.moments.iter().filter(|m| self.holds(i, &m.quests)).filter_map(|m| self.now(&d.who, &m.quests)).collect();
            let asks = d.when.as_ref().is_some_and(|w| never.contains(w.quest.as_str()));
            if asks {
                continue; // (it is said of the quest)
            }
            let id = &d.id;
            out.push(match could.first() {
                None => format!("the dialogue “{id}” is never heard: its condition (when) never holds"),
                Some(o) if self.speakers().contains(d.who.as_str()) && *o != i => {
                    let o = &self.story.dialogues[*o].id;
                    format!("the dialogue “{id}” is never heard: “{o}” stands behind it in the list and is said instead (of a character's dialogues the last one whose condition holds comes)")
                }
                Some(_) => format!("the dialogue “{id}” is never heard: no answer leads to it (to), and no script opens it (story.talk, story.with)"),
            });
        }
        out.extend(self.lost());
        out
    }

    /// The first move after which a quest that could be done can never be done any more. One with `"optional": true` may
    /// be missed, but once it is open it has to have an end.
    fn lost(&self) -> Vec<String> {
        let done = |m: &Moment| m.quests.iter().enumerate().filter(|(_, s)| **s == DONE).fold(0u64, |a, (q, _)| a | 1 << q);
        // what can still be done from each moment, handed back along the moves until nothing changes
        let mut can: Vec<u64> = self.moments.iter().map(done).collect();
        let mut before: Vec<Vec<usize>> = vec![vec![]; can.len()];
        for (i, leads) in self.leads.iter().enumerate() {
            leads.iter().for_each(|(to, _)| before[*to].push(i));
        }
        let mut next: VecDeque<usize> = (0..can.len()).rev().collect();
        while let Some(i) = next.pop_front() {
            for b in &before[i] {
                if can[*b] | can[i] != can[*b] {
                    can[*b] |= can[i];
                    next.push_back(*b);
                }
            }
        }
        let mut out = vec![];
        for (q, quest) in self.story.quests.iter().enumerate() {
            let optional = quest.more.get("optional").and_then(|o| o.as_bool()).unwrap_or(false);
            let lost = |i: usize, to: usize| can[i] >> q & 1 == 1 && can[to] >> q & 1 == 0 && !(optional && self.moments[to].quests[q] == NEW);
            let first = (0..self.moments.len()).find_map(|i| self.leads[i].iter().find(|(to, _)| lost(i, *to)).map(|(to, how)| (i, *to, self.said(*how))));
            let Some((i, to, how)) = first else { continue };
            let (way, id) = (self.way(i), &quest.id);
            let way = if way.is_empty() { how } else { format!("{way} > {how}") };
            out.push(if self.moments[to].quests[q] == OPEN {
                format!("the quest “{id}” is open and can never be finished any more after {way}")
            } else {
                format!("the quest “{id}” can never be done any more after {way}. If that is meant, write \"optional\": true into the quest")
            });
        }
        out
    }
}

fn short(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > 40 { s.chars().take(38).collect::<String>() + "…" } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYS: &str = r#"local story = require("recipes.story")
        function update(dt) if near then story.with(who) end if rung then story.finish("bell") end end"#;

    fn found(story: &str, lua: &str) -> Vec<String> {
        serde_json::from_str::<Story>(story).expect("a story");
        of(&BTreeMap::from([("data/story.json".to_string(), story.as_bytes().to_vec()), ("scripts/main.lua".to_string(), lua.as_bytes().to_vec())]))
    }

    /// (the one in docs/lua.md, "The story, and data")
    const SOUND: &str = r#"{ "characters": [ { "id": "runa", "name": "Runa" } ],
        "quests": [ { "id": "bell", "title": "The first bell", "giver": "runa", "after": [] } ],
        "dialogues": [
          { "id": "hello", "who": "runa", "lines": [ { "text": "The bell is silent." } ],
            "answers": [ { "text": "I will look", "opens": "bell", "to": "thanks" }, { "text": "Not now" } ] },
          { "id": "thanks", "who": "runa", "when": { "quest": "bell", "is": "open" }, "lines": [ { "text": "Take my lamp." } ] } ] }"#;

    #[test]
    fn a_sound_story_has_no_flaws() {
        assert_eq!(found(SOUND, PLAYS), Vec::<String>::new());
        assert_eq!(found("{}", PLAYS), Vec::<String>::new());
        assert_eq!(of(&BTreeMap::new()), Vec::<String>::new());
    }

    /// A game that plays its story with its own Lua is not told what holds for the recipe alone.
    #[test]
    fn a_story_played_another_way() {
        let story = r#"{"quests":[{"id":"a","after":["b"]},{"id":"b","after":["a"]},{"id":"c","after":["x"]},{"id":"d"}]}"#;
        assert_eq!(found(story, "function update() end"), ["the quest “c” waits for the quest “x”, which does not exist", "the quests “a”, “b” wait for each other (after): none of them ever opens"]);
        let all = found(story, PLAYS);
        assert!(all.iter().any(|f| f.starts_with("nothing opens the quest “d”")) && all.iter().filter(|f| f.contains("“a”")).count() == 1, "{all:#?}");
    }

    #[test]
    fn a_quest_without_an_end() {
        let lua = PLAYS.replace("story.finish(\"bell\")", "x = 1");
        assert_eq!(found(SOUND, &lua), ["the quest “bell” opens and never ends: no answer finishes it (finishes), and no script calls story.finish(\"bell\")"]);
        // a call that does not say which may be any, also under another name and without a bracket
        for call in ["story.finish(q.id)", "story.finish('be' .. 'll')", "story.finish 'bell'", "done = story.finish"] {
            assert_eq!(found(SOUND, &PLAYS.replace("story.finish(\"bell\")", call)), Vec::<String>::new(), "{call}");
        }
        assert_eq!(found(SOUND, r#"G.tale = require "recipes.story" G.tale.with("runa") G.tale.finish("bell")"#), Vec::<String>::new());
        assert_eq!(found(SOUND, &PLAYS.replace("story.finish(\"bell\")", "story.finish(\"bel\") -- story.finish(\"bell\")")).len(), 1, "a comment does nothing");
    }

    #[test]
    fn a_dialogue_that_hides_another() {
        let story = r#"{"dialogues":[{"id":"first","who":"runa","lines":[{"text":"A"}]},{"id":"later","who":"runa","lines":[{"text":"B"}]},{"id":"alone","lines":[{"text":"C"}]}]}"#;
        let all = found(story, PLAYS);
        assert!(all[0].starts_with("in the dialogue “first” speaks “runa”"), "{all:#?}");
        assert!(all.iter().any(|f| f.starts_with("the dialogue “first” is never heard: “later” stands behind it")), "{all:#?}");
        assert!(all.iter().any(|f| f.starts_with("the dialogue “alone” is never heard: no answer leads to it")), "{all:#?}");
    }

    /// An answer that closes a way for good is said with how one gets there (the smith leaves no choice: with the first word
    /// it is done); a quest that may be missed says so itself.
    #[test]
    fn what_is_lost_for_good() {
        let story = |more: &str| {
            format!(
                r#"{{"characters":[{{"id":"smith"}},{{"id":"thief"}}],
                "quests":[{{"id":"sword"}},{{"id":"theft"{more}}}],
                "dialogues":[
                  {{"id":"iron","who":"smith","when":{{"quest":"theft","is":"new"}},"lines":[{{"text":"Work?"}}],"answers":[{{"text":"Yes","opens":"sword"}}]}},
                  {{"id":"steel","who":"smith","when":{{"quest":"sword","is":"open"}},"lines":[{{"text":"Done?"}}],"answers":[{{"text":"Here it is","finishes":"sword"}}]}},
                  {{"id":"psst","who":"thief","when":{{"quest":"sword","is":"new"}},"lines":[{{"text":"Steal it"}}],"answers":[{{"text":"I am in","opens":"theft","finishes":"theft"}},{{"text":"Never"}}]}}]}}"#
            )
        };
        let all = found(&story(""), PLAYS);
        assert_eq!(
            all,
            [
                "the quest “sword” can never be done any more after “I am in” in “psst”. If that is meant, write \"optional\": true into the quest",
                "the quest “theft” can never be done any more after the beginning of “iron”. If that is meant, write \"optional\": true into the quest",
            ]
        );
        assert_eq!(found(&story(r#","optional":true"#), PLAYS).len(), 1);
    }

    /// An open quest that has lost its end is a trap, whether it may be missed or not.
    #[test]
    fn a_quest_that_stays_open() {
        let story = r#"{"characters":[{"id":"runa"}],"quests":[{"id":"a","optional":true},{"id":"b"}],
            "dialogues":[{"id":"both","who":"runa","when":{"quest":"b","is":"new"},"lines":[{"text":"?"}],
              "answers":[{"text":"Take a","opens":"a"},{"text":"Give a","finishes":"a"},{"text":"Take b","opens":"b","finishes":"b"}]}]}"#;
        assert_eq!(found(story, PLAYS), ["the quest “a” is open and can never be finished any more after “Take a” in “both” > “Take b” in “both”"]);
    }

    /// Many quests that have nothing to do with each other are more ways than anybody walks: that is said, and it is quick.
    #[test]
    fn too_many_ways() {
        let quests: Vec<String> = (0..40).map(|i| format!(r#"{{"id":"q{i}"}}"#)).collect();
        let begun = std::time::Instant::now();
        let all = found(&format!(r#"{{"quests":[{}]}}"#, quests.join(",")), "local s = require('recipes.story') s.open(a) s.finish(a)");
        assert!(all.len() == 1 && all[0].starts_with("it has too many ways"), "{all:?}");
        // (a stranger's file, as large as one may be)
        let dialogue = |i: usize| format!(r#"{{"id":"d{i}","who":"c{}","when":{{"quest":"q{}","is":"open"}},"lines":[{{}}],"answers":[{{"opens":"q{}"}},{{"to":"d{}"}}]}}"#, i % 500, i % 40, i % 37, i + 1);
        let many: Vec<String> = (0..DIALOGUES).map(dialogue).collect();
        found(&format!(r#"{{"quests":[{}],"dialogues":[{}]}}"#, quests.join(","), many.join(",")), PLAYS);
        assert!(found(&format!(r#"{{"quests":[{}]}}"#, vec![r#"{"id":"q"}"#; 65].join(",")), PLAYS)[0].contains("not checked"));
        assert!(begun.elapsed().as_secs() < 20, "{:?}", begun.elapsed());
    }
}
