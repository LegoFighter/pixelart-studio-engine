//! What a new game is before anything was asked: empty. Its size and an empty script; what it becomes, its maker says.
//! The Play page says so instead of showing a black picture (`Editor::empty_game`).

/// game.json of a new game: the size of our own pixel games, a plain dark ground, no palette.
pub fn game(name: &str) -> pxs_runtime::GameDef {
    let mut def: pxs_runtime::GameDef = serde_json::from_value(serde_json::json!({ "name": name })).unwrap();
    def.width = 384;
    def.height = 216;
    def.background = "#14161f".into();
    def
}

pub const MAIN: &str = r##"-- main.lua: the game begins here. It is empty: tell your AI what it should be, or write it yourself.

function init()
end

function update(dt)
end

function draw()
end
"##;

/// The first lines `MAIN` had in earlier Engines. A game that begins with one of them and is `MAIN` otherwise is as empty
/// as a new one.
const FIRST_BEFORE: [&str; 2] = [
    "-- main.lua: the game begins here. It is empty: say in the AI box what it should be, or write it yourself.",
    "-- main.lua: the game begins here. It is empty: tell your coding agent what it should be, or write it yourself.",
];

/// Whether a main.lua is still the empty one a new game began with.
pub fn empty(main: &[u8]) -> bool {
    let rest = MAIN.split_once('\n').map_or("", |(_, r)| r);
    main == MAIN.as_bytes() || FIRST_BEFORE.iter().any(|first| main == format!("{first}\n{rest}").as_bytes())
}

/// The scripts new games began with in the first Engines (a small space scene), by their SHA-256: a game without assets that
/// still holds one as it was written was never worked on, and becomes empty.
const SHOWROOMS: &[&str] = &[
    "4cb8702591b1b797145a0f06ca6e3f3e8def0bfdf57b66ba9f10b4d150a1e2c4",
    "e2ed1af78dc0560964b016012847f43bd4068695757a59ec09427368e72f781d",
    "15a91309923a4ab866fb5e371e086b79b9220376eb09699acd29910550e4bc38",
    "05e3a05d047d71862b74692ee0f970e728f0b2d9332e0c39be1d740568af06cd",
    "4db718b22e19058fa2d28d4cb387299118dd720460c68eb88376a6b69a3011f4",
];

pub fn untouched(main: &[u8]) -> bool {
    SHOWROOMS.contains(&pxs_api::store::sha256_hex(main).as_str())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_new_game_is_empty_and_runs() {
        let mut m = pxs_runtime::MemSource::default();
        m.0.insert("game.json".into(), serde_json::to_vec(&super::game("New")).unwrap());
        m.0.insert("scripts/main.lua".into(), super::MAIN.as_bytes().to_vec());
        let mut rt = pxs_runtime::Runtime::load(std::rc::Rc::new(m)).expect("loads");
        rt.frame(1.0 / 60.0, &mut pxs_runtime::Input::default());
        let mut f = pxs_runtime::Frame::new(384, 216);
        rt.render(&mut f);
        assert!(rt.error.is_none(), "{:?}", rt.error);
        let img = f.image();
        assert!(img.rgba.chunks(4).all(|p| p == &img.rgba[..4]), "something is drawn");
        assert!(!super::untouched(super::MAIN.as_bytes()));
        // (a game of an earlier Engine began with another first line, and is as empty)
        assert!(super::empty(super::MAIN.as_bytes()));
        for before in ["say in the AI box", "tell your coding agent"] {
            assert!(super::empty(super::MAIN.replace("tell your AI", before).as_bytes()));
        }
        assert!(!super::empty(super::MAIN.replace("function draw()", "function draw() gfx.clear()").as_bytes()));
    }
}
