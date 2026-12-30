//! Recipes for how a game feels, taken from what our own pixel games do well:
//! Lua modules built into the engine, `require("recipes.<name>")` in any game. A game's own scripts/recipes/<name>.lua
//! wins, so a game can change one. Their numbers are those of our games.

/// The recipes: name, what it is for, its code.
pub const ALL: &[(&str, &str, &str)] = &[
    ("juice", "hit-stop, trauma shake, screen flash, white blink of a hit", include_str!("../recipes/juice.lua")),
    ("particles", "pixel bursts, shock rings and shards of armour without randomness", include_str!("../recipes/particles.lua")),
    ("beams", "rays with a white core that fade, and shots with a streak and a halo", include_str!("../recipes/beams.lua")),
    ("popups", "rising score and words that stack", include_str!("../recipes/popups.lua")),
    ("telegraph", "an attack warns with a pulsing line or band, then fires", include_str!("../recipes/telegraph.lua")),
    ("combo", "a chain of hits within a window multiplies points", include_str!("../recipes/combo.lua")),
    ("screens", "panels, titles, blinking prompts, dimmed end screens, bars with marks", include_str!("../recipes/screens.lua")),
    ("backdrop", "a sky drawn once and flying by: dithered gradient, nebula, a ringed planet, stars, debris", include_str!("../recipes/backdrop.lua")),
    ("tween", "easings, and tweens of any field of any table or sprite", include_str!("../recipes/tween.lua")),
    ("camera", "a camera that follows smoothly, with a dead zone, looking ahead, held in the level", include_str!("../recipes/camera.lua")),
    ("hud", "the game's own screen: panels, bars, shards or hearts, a score with its best, a boss bar, banners", include_str!("../recipes/hud.lua")),
    ("story", "the dialogues of data/story.json with their answers, and which quests are open and done", include_str!("../recipes/story.lua")),
    ("grid", "drawing on the pixel grid, so that a figure is clean from near: shapes, rows of colours, one outline", include_str!("../recipes/grid.lua")),
    ("figure", "what a drawn figure is built of: limbs and bodies with light and shade, knees, steps, the trail of a blade", include_str!("../recipes/figure.lua")),
    ("write", "a field for a name or a word: typed, or with letters to tap", include_str!("../recipes/write.lua")),
];

/// The code of `recipes.<name>`.
pub fn get(module: &str) -> Option<&'static str> {
    let name = module.strip_prefix("recipes.")?;
    ALL.iter().find(|(n, _, _)| *n == name).map(|(_, _, c)| *c)
}
