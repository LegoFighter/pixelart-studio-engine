//! On the Share page: how new the maker's AI finds the game, why, and which games it is closest to, as the idea card says
//! it (`pxs_runtime::Unique`). The game's page on pixelart.studio shows the same, and what the server finds beside it. And
//! the quiet way to how the list of games works.

use crate::app::Editor;
use crate::i18n::tr;
use crate::share::Step;
use crate::theme::{self, muted};
use egui::{RichText, Ui};

impl Editor {
    /// Once there is a game that could be shared: the score, or how to get one.
    pub fn how_new(&mut self, ui: &mut Ui) {
        if !matches!(self.next_step(), Step::Rules) {
            return;
        }
        let Some(Ok(idea)) = pxs_deck::facts::def(&self.work.files).and_then(|d| d.idea()) else { return };
        match &idea.unique {
            Some(u) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("How new your AI finds it"));
                    ui.label(RichText::new(format!("{} / {}", u.score, pxs_runtime::Unique::MOST)).size(20.0).strong());
                });
                if !u.why.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&u.why).color(theme::SECOND)).wrap());
                }
            }
            None => {
                ui.add(egui::Label::new(muted("Your AI has not said yet how new this game is. Tell it: “Compare our game with the others.”")).wrap());
            }
        }
        let names = closest(&idea);
        if !names.is_empty() {
            ui.add(egui::Label::new(RichText::new(format!("{} {}", tr("Closest games:"), names.join(", "))).color(theme::SECOND)).wrap());
        }
        ui.add_space(14.0);
    }

    pub fn how_the_list_works(&mut self, ui: &mut Ui) {
        if matches!(self.next_step(), Step::Rules) && self.client.key.is_some() {
            ui.add_space(8.0);
            if theme::link(ui, "What your game gets from standing on the list").clicked() {
                crate::bridge::web(&format!("{}{}", self.client.base, pxs_api::posting::HOW_PATH));
            }
        }
    }
}

/// The games an idea card names as close, each once: those of the score, then those it is like.
fn closest(idea: &pxs_runtime::Idea) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for n in idea.unique.iter().flat_map(|u| &u.closest).chain(&idea.like) {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
            out.push(n.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closest_game_is_named_once() {
        let of = |v: serde_json::Value| closest(&pxs_runtime::Idea::read(&v).unwrap());
        let parts = serde_json::json!({ "action": 5, "rules": 5, "twist": 5, "world": 5, "look": 5 });
        assert_eq!(of(serde_json::json!({ "like": ["noonless", "Lunar Lander"], "unique": { "score": 25, "parts": parts, "closest": ["Noonless"] } })), ["Noonless", "Lunar Lander"]);
        assert!(of(serde_json::json!({ "like": [] })).is_empty());
    }
}
