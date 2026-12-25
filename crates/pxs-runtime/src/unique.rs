//! How new a game is, judged by the AI that wrote it: the part `unique` of the idea card in game.json. The words of the
//! scale stand in docs/lua.md, and pixelart.studio checks the same when a game is saved and posted (`internal/uniqueness`
//! there): who changes one side changes the other. No list is ordered by the number.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The five things that are judged, each from 0 to `Unique::PART_MOST`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub action: u32,
    pub rules: u32,
    pub twist: u32,
    pub world: u32,
    pub look: u32,
}

impl Parts {
    pub const NAMES: [&'static str; 5] = ["action", "rules", "twist", "world", "look"];

    pub fn sum(&self) -> u32 {
        self.action + self.rules + self.twist + self.world + self.look
    }

    fn of(&mut self, name: &str) -> &mut u32 {
        match name {
            "action" => &mut self.action,
            "rules" => &mut self.rules,
            "twist" => &mut self.twist,
            "world" => &mut self.world,
            _ => &mut self.look,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Unique {
    /// the sum of the parts
    pub score: u32,
    pub parts: Parts,
    /// the games it is closest to, by name
    pub closest: Vec<String>,
    pub why: String,
}

impl Unique {
    pub const PART_MOST: u32 = 20;
    pub const MOST: u32 = 5 * Unique::PART_MOST;
    pub const CLOSEST_MOST: usize = 3;
    pub const NAME_MOST: usize = 60;
    pub const WHY_MOST: usize = 300;
    /// Below this the AI is asked to change the twist before it builds on.
    pub const CHANGE_BELOW: u32 = 40;

    /// Reads the part as game.json holds it; what does not hold is said in words that name the field.
    pub fn read(v: &Value) -> Result<Unique, String> {
        let o = v.as_object().ok_or("unique is an object: score, parts, closest, why")?;
        let number = |v: Option<&Value>, name: &str, most: u32| {
            // (3.0 is a 3, as it is on the server)
            v.and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && (0.0..=f64::from(most)).contains(n)).map(|n| n as u32).ok_or_else(|| format!("unique.{name} is a whole number from 0 to {most}"))
        };
        let text = |v: &Value, name: &str, most: usize| {
            let t = v.as_str().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "));
            t.filter(|t| t.chars().count() <= most && !t.contains(['<', '>'])).ok_or_else(|| format!("unique.{name} is plain text of at most {most} characters, without markup"))
        };
        let given = o.get("parts").and_then(Value::as_object).ok_or("unique.parts holds action, rules, twist, world and look, each a whole number from 0 to 20")?;
        let mut parts = Parts::default();
        for name in Parts::NAMES {
            *parts.of(name) = number(given.get(name), &format!("parts.{name}"), Unique::PART_MOST)?;
        }
        let score = number(o.get("score"), "score", Unique::MOST)?;
        if score != parts.sum() {
            return Err(format!("unique.score is {score}, and its parts are {} together: the score is their sum", parts.sum()));
        }
        let mut closest = vec![];
        match o.get("closest") {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) if a.len() <= Unique::CLOSEST_MOST => {
                for n in a {
                    closest.push(text(n, "closest", Unique::NAME_MOST)?);
                }
                closest.retain(|n| !n.is_empty());
            }
            Some(_) => return Err(format!("unique.closest is a list of at most {} names of games", Unique::CLOSEST_MOST)),
        }
        let why = match o.get("why") {
            None | Some(Value::Null) => String::new(),
            Some(v) => text(v, "why", Unique::WHY_MOST)?,
        };
        Ok(Unique { score, parts, closest, why })
    }

    /// What to say to the AI whose idea card is whole: that there is no score yet, or that it is low.
    pub fn hint(of: Option<&Unique>) -> Option<String> {
        match of {
            None => Some("How new is this game? compare_game names the closest games on pixelart.studio. Then write unique into the idea card (the scale: guide, topic game.json).".into()),
            Some(u) if u.score < Unique::CHANGE_BELOW => Some(format!("You gave this game {} of {} for being new. Change the twist before you build on, then compare_game again.", u.score, Unique::MOST)),
            Some(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_score_is_the_sum_of_its_parts() {
        let of = |score: Value, twist: Value| json!({ "score": score, "parts": { "action": 5, "rules": 10, "twist": twist, "world": 5, "look": 10 }, "closest": ["Noonless", " "], "why": "Rowing is known,\n a sinking speed is not." });
        let u = Unique::read(&of(json!(45), json!(15.0))).unwrap();
        assert_eq!((u.score, u.parts.twist, u.closest.len(), u.why.as_str()), (45, 15, 1, "Rowing is known, a sinking speed is not."));
        assert_eq!(Unique::read(&serde_json::to_value(&u).unwrap()).unwrap(), u);
        assert_eq!(Unique::hint(Some(&u)), None);
        assert!(Unique::hint(None).unwrap().contains("compare_game") && Unique::hint(Some(&Unique { score: 39, ..u })).unwrap().contains("39 of 100"));
        for (bad, why) in [
            (json!(45), "is an object"),
            (json!({ "score": 45 }), "unique.parts holds"),
            (of(json!(60), json!(15)), "is 60, and its parts are 45 together"),
            (of(json!("45"), json!(15)), "unique.score is a whole number from 0 to 100"),
            (of(json!(51), json!(21)), "unique.parts.twist is a whole number from 0 to 20"),
            (of(json!(45), json!(null)), "unique.parts.twist"),
            (of(json!(45), json!(14.5)), "unique.parts.twist"),
        ] {
            let said = Unique::read(&bad).unwrap_err();
            assert!(said.contains(why), "{bad}: {said}");
        }
        for (key, bad, why) in [("closest", json!(["a", "b", "c", "d"]), "at most 3 names"), ("closest", json!("a"), "is a list"), ("closest", json!(["<b>"]), "unique.closest"), ("why", json!("x".repeat(301)), "at most 300")] {
            let mut v = of(json!(45), json!(15));
            v[key] = bad;
            assert!(Unique::read(&v).unwrap_err().contains(why), "{key}");
        }
    }
}
