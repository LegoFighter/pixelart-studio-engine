//! The editor's state and what happens when messages come back.

use crate::jobs::Jobs;
use crate::theme;
use pxs_api::cache::{self, Cache};
use pxs_api::secrets::Secrets;
use pxs_api::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

/// The pages of the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// "Your games": what one sees first (wall.rs)
    Games,
    /// three cards for a new one (newgame.rs)
    New,
    /// the way to the maker's own AI (ai.rs)
    Connect,
    SignIn,
    Play,
    ArtDirection,
    CoreMechanic,
    Story,
    Share,
    /// the gear, and the pages behind it (gear.rs)
    Settings,
    Assets,
    Scripts,
    Export,
    Store,
    Log,
    Help,
}

impl View {
    /// The five words of a game, in the head of every page of one.
    pub const WORDS: [(View, &'static str); 5] = [(View::Play, "Play"), (View::ArtDirection, "Art Direction"), (View::CoreMechanic, "Core Mechanic"), (View::Story, "Story"), (View::Share, "Share")];

    /// "For those who like to look inside", at the end of the gear's page.
    pub const INSIDE: [(View, &'static str); 6] = [(View::Assets, "Assets"), (View::Scripts, "Scripts"), (View::Export, "Export"), (View::Store, "Plugins"), (View::Log, "Log"), (View::Help, "How the Engine works")];

    /// The others, by name.
    const REST: [(View, &'static str); 5] = [(View::Games, "games"), (View::New, "new"), (View::Connect, "connect"), (View::SignIn, "sign-in"), (View::Settings, "settings")];

    pub fn all() -> impl Iterator<Item = (View, &'static str)> {
        View::WORDS.into_iter().chain(View::INSIDE).chain(View::REST)
    }

    /// What it is called in English: for the maker's AI, and for a picture of it (PXS_VIEW).
    pub fn name(self) -> &'static str {
        View::all().find(|(v, _)| *v == self).map_or("", |(_, n)| n)
    }

    /// Pages that show the open game, and nothing without one.
    pub fn of_a_game(self) -> bool {
        matches!(self, View::Play | View::ArtDirection | View::CoreMechanic | View::Story | View::Share | View::Assets | View::Scripts | View::Export | View::Log)
    }

    pub fn behind_the_gear(self) -> bool {
        self == View::Settings || View::INSIDE.iter().any(|(v, _)| *v == self)
    }

    pub fn from_name(s: &str) -> Option<View> {
        View::all().find(|(_, n)| n.eq_ignore_ascii_case(s)).map(|(v, _)| v)
    }
}

/// Whether the desktop asks for less motion. (Linux: KDE's own file, else GNOME's setting. Other systems are not asked.)
fn less_motion() -> bool {
    if cfg!(test) || !cfg!(target_os = "linux") {
        return false;
    }
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let kde = config.and_then(|c| std::fs::read_to_string(c.join("kdeglobals")).ok()).unwrap_or_default();
    if let Some(n) = kde.lines().find_map(|l| l.strip_prefix("AnimationDurationFactor=")) {
        return n.trim().parse::<f32>() == Ok(0.0);
    }
    let gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_ascii_uppercase().contains("GNOME"));
    gnome && std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "enable-animations"]).output().is_ok_and(|o| o.stdout.starts_with(b"false"))
}

/// What the app keeps between runs (never a secret: those are in the keychain).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Prefs {
    pub server: String,
    /// the way for the maker's AI into the open game is on (mcp.rs): from the moment they connect one
    pub mcp: bool,
    /// what the AI that was here last calls itself ("claude-ai"; "": there was none yet)
    pub ai: String,
    /// when each game was played last, in seconds: a project's number or a save file's place (wall.rs)
    pub played: BTreeMap<String, u64>,
    /// the save files of games made here, and how each ended when this app wrote it (savefile.rs): such a game need
    /// not wait for Play when it is opened
    pub sealed: BTreeMap<String, String>,
    pub plugin_settings: BTreeMap<String, BTreeMap<String, String>>,
    pub targets: BTreeSet<String>,
    pub plugin: Option<String>,
    /// the games play without their sounds
    pub mute: bool,
    /// clips and slides stand still (the maker pressed Pause on one: `Show::paused`)
    pub still: bool,
    /// the language of the editor ("": the system's)
    pub lang: String,
    /// the games posted on pixelart.studio from here: project id → the game's id there (a new post replaces it).
    pub posted: BTreeMap<String, String>,
    /// their pages, as the server named them: project id → address
    pub posted_url: BTreeMap<String, String>,
    /// the name a posted game carries as its maker's ("": the server takes the account's); the alias is its name in the
    /// settings of the first Engines
    #[serde(alias = "minigames_by")]
    pub posted_by: String,
    /// the save files opened or written last, the latest first (savefile.rs)
    pub files: Vec<String>,
    /// what the catalogue said of installed plugins that has to outlast this run: one that was withdrawn, and what
    /// its owner decided (plugins.rs)
    pub plugin_notes: BTreeMap<String, crate::plugins::Note>,
    /// where the games live on itch.io (itch.rs), by `game_id`
    pub itch: BTreeMap<String, crate::itch::Page>,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            server: std::env::var("PXS_SERVER").unwrap_or_else(|_| DEFAULT_SERVER.into()),
            mcp: false,
            ai: String::new(),
            played: BTreeMap::new(),
            sealed: BTreeMap::new(),
            plugin_settings: BTreeMap::new(),
            targets: pxs_export::Target::host().map(|t| t.key().to_string()).into_iter().collect(),
            plugin: None,
            mute: false,
            still: false,
            lang: String::new(),
            posted: BTreeMap::new(),
            posted_url: BTreeMap::new(),
            posted_by: String::new(),
            files: vec![],
            plugin_notes: BTreeMap::new(),
            itch: BTreeMap::new(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(d) = crate::own_dir() {
        return d;
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/pixelart.studio Engine")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or(home).join("pixelart.studio Engine")
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("pixelart-studio-engine")
    }
}

pub enum Msg {
    /// a game that lived in its file got a project, or did not (share.rs): which, and the files that were sent
    Moved { from: String, files: BTreeMap<String, Vec<u8>>, result: Result<(ProjectRow, BTreeMap<String, String>), String> },
    /// a picture or a clip for "Your games"
    Wall(crate::wall::Read),
    /// our own games (ours.rs)
    Ours(crate::ours::Came),
    /// the open game packed for one system, to be taken along (share.rs)
    Taken(Result<PathBuf, String>),
    /// from the way to itch.io (itch.rs): the number of the job, and what it says
    Itch { n: u64, news: crate::itch::News },
    /// the earlier versions of a game, as they lie on this computer (versions.rs)
    Versions { game: String, all: Vec<crate::versions::Version> },
    /// a state of a game was written as a version, or was not and why, and those there are now
    Kept { game: String, print: [u8; 32], failed: Option<String>, all: Vec<crate::versions::Version> },
    /// a link from the studio named this project, or a second start of the app this save file, while the app runs
    /// (link.rs)
    Linked(crate::link::Wanted),
    /// a save file was written, or was not (savefile.rs)
    FileSaved { path: PathBuf, result: Result<crate::savefile::Written, crate::savefile::Stop> },
    /// the save files to choose from, as they were read just now
    Files(Vec<crate::savefile::Seen>),
    /// the system's file chooser is back: what it was asked for, the path chosen, and whether it was there at all
    Picked { save: bool, path: Option<PathBuf>, none_here: bool },
    ConnectStarted(Result<Connect, String>),
    Approved(Result<Option<Connected>, String>),
    Me(Result<Me, String>),
    /// the list, and the number of its request (`Editor::asked_n`): one asked for before a later one or before a new
    /// name was given does not take that back
    Projects(u64, Result<Projects, String>),
    Project(u64, Result<ProjectDetail, String>),
    /// the open project was changed on the server, or could not be
    Changed(Result<(), String>),
    /// the open project looked at again in the background: nothing is said when it could not be
    Looked { at: u64, project: String, projects: Result<Projects, String>, detail: Result<ProjectDetail, String> },
    /// a project has its new name, or not: what it was called before, and what was tried
    Renamed { project: String, was: String, tried: String, result: Result<ProjectRow, String> },
    /// `rev`: the drawing it was asked for
    Sheet { asset: String, anim: String, rev: String, result: Result<(Vec<u8>, Vec<u8>), String> },
    /// an asset's compiled model; none: it has none (or it could not be had: its sheets are drawn)
    Model { asset: String, rev: String, result: Result<Option<Vec<u8>>, String> },
    Library(Result<Vec<LibraryItem>, String>),
    Picture { key: String, result: Result<Vec<u8>, String> },
    Recipes(Result<Vec<Recipe>, String>),
    PlayLoaded { project: String, result: Result<crate::together::Loaded, String> },
    /// a save to the cloud is back: its project, the files that reached it with their hashes, those it deleted, what
    /// stopped the rest, and the files somebody else changed meanwhile, as they are there now
    Saved { project: String, saved: Vec<(String, String)>, deleted: Vec<String>, failed: Option<String>, theirs: Vec<(String, crate::together::Theirs)> },
    /// the open game's cloud save was looked at: what is newer there (together.rs)
    Newer { project: String, result: Result<crate::together::Looked, String> },
    /// news of the catalogue of plugins and of what is installed (plugins.rs)
    Plugins(crate::plugins::News),
    Exported(Result<Vec<String>, String>),
    Cover { project: String, png: Option<Vec<u8>> },
    /// a clip of the open game (preview.rs)
    Preview(Box<crate::preview::Made>),
    Published { project: String, result: Result<pxs_api::posting::Posted, pxs_api::posting::Refused> },
    /// the rules for posted games, as read from the server just now
    Rules(Result<pxs_api::posting::Rules, String>),
    /// what players told the maker of a project's posted game
    /// what players told, and how the game stands there (none: the server did not say)
    Feedback { project: String, stands: Option<pxs_api::posting::Posted>, result: Result<pxs_api::posting::Feedback, pxs_api::posting::Refused> },
    /// the maker marked it as read, or reported one text of it (`text`: its id) to the operator
    FeedbackDone { project: String, text: Option<String>, result: Result<(), pxs_api::posting::Refused> },
    /// a project's posted game was taken down
    Unposted { project: String, result: Result<(), pxs_api::posting::Refused> },
}

/// What the server said to the last post of a project: why it refused it, or what it says of the game it took.
pub struct Said {
    pub project: String,
    pub lines: Vec<String>,
    pub refused: bool,
    /// the server took the new version of a game its operator took down: the lines say so, under no heading
    pub down: bool,
    /// the Engine's own words (shown in the chosen language); else the site's, which are shown as it said them
    pub own: bool,
}

/// A picture on the GPU, and how to cut it into frames when it is a sheet.
pub struct Tex {
    pub handle: egui::TextureHandle,
    pub size: [u32; 2],
    pub cell: [u32; 2],
    pub frames: u32,
    pub fps: f32,
}

/// The game being made: game.json and the scripts, as in the cloud save.
#[derive(Default)]
pub struct Work {
    pub project: String,
    pub files: BTreeMap<String, Vec<u8>>,
    pub server: BTreeMap<String, String>,
    pub dirty: BTreeSet<String>,
    pub loaded: bool,
    /// a save to the cloud is on its way: the next waits for it (two at once would send the same server copy, and the
    /// second would be refused as a change from elsewhere; the MCP writes file after file)
    pub saving: bool,
    /// something was saved while one was on its way: save again when it is back
    pub again: bool,
    /// the name in game.json as the Engine knows it: another one there was written by the maker
    pub named: String,
    /// a game.json with a name of the maker's was saved: the server's next answer says what the project is called now
    pub settle: bool,
    /// game.json as the cloud save has it
    pub cloud_game: Vec<u8>,
    /// what somebody else changed in it (together.rs)
    pub with: crate::together::Together,
    /// what the game's save file laid over the cloud save, as it lies in the file
    pub laid: BTreeMap<String, Vec<u8>>,
    /// the maker said that these may replace the project's own
    pub laid_ok: bool,
    /// sound files the maker took out of the game (takeout.rs): until the next save of theirs, only here
    pub taken: BTreeSet<String>,
    /// files the cloud save deletes with the next save that reaches it
    pub delete: BTreeSet<String>,
}

/// Where the cache holds the names of a project's sound files that are kept on this computer alone.
pub fn sounds_kept_in(project: &str) -> String {
    project.to_string() + "/play-sounds"
}

/// The sound files of a project that are kept on this computer alone, by name (pixelart.studio takes none). Their data
/// lies in the encrypted cache beside the game's other files.
pub fn kept_sounds(cache: &Cache, project: &str) -> BTreeSet<String> {
    cache.get(&sounds_kept_in(project)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The cover of a game: the picture its maker took in Play, else one the Engine takes by running the game.
pub struct Cover {
    pub project: String,
    /// none while it is being taken
    pub png: Option<Vec<u8>>,
    pub tex: Option<egui::TextureHandle>,
    pub chosen: bool,
    pub busy: bool,
    /// nothing but one colour: the game drew nothing yet
    pub blank: bool,
    /// the game it was taken of (`glance`): one the Engine took is taken anew once the game is another
    pub of: u64,
}

pub struct PlaySession {
    pub rt: pxs_runtime::Runtime,
    /// what runs, and its short name (play.rs)
    pub src: std::rc::Rc<pxs_runtime::MemSource>,
    pub state: String,
    /// what is wrong with its story, every way through it (pxs_deck::plot)
    pub plot: Vec<String>,
    /// the picture on whole pixels, and as the screen shows it (`camera.glide`), `fine` of the screen's to a pixel
    pub frame: pxs_runtime::Frame,
    pub glide: pxs_runtime::Glide,
    pub fine: u32,
    pub tex: Option<egui::TextureHandle>,
    pub input: pxs_runtime::Input,
    /// the keys that are down, and the name each went down with
    pub keys: std::collections::HashMap<egui::Key, String>,
    /// the game's sounds: they stop with the session
    pub sound: pxs_sound::Sound,
    /// what the game saves: in the app's data folder for this project, never in the game's own files (those go to
    /// the cloud save and into exports); written last when the session ends
    pub save: pxs_runtime::saves::SaveFile,
    /// whether the window had the focus last frame (none yet: a game started while the window had none, by a change
    /// from outside, runs until the window has the focus and loses it)
    pub focused: Option<bool>,
    /// the picture shown has the pause veil on it
    pub veiled: bool,
    /// it pauses because another page is up
    pub left: bool,
    /// where its picture stands in the window
    pub at: egui::Rect,
}

impl PlaySession {
    /// Pauses the game (the window lost the focus, the maker pressed Pause) or lets it go on. Pausing lets go of what
    /// is held, holds the sounds and writes a save that waits.
    pub fn pause(&mut self, on: bool) -> Result<(), String> {
        if on == self.rt.paused() {
            return Ok(());
        }
        self.rt.set_paused(on);
        self.sound.pause(on);
        if on {
            self.input.release_all();
            return self.save.flush();
        }
        Ok(())
    }
}

impl Drop for PlaySession {
    // (stopped, restarted, left for another game: what the game saved last is written)
    fn drop(&mut self) {
        let _ = self.save.offer(self.rt.take_save());
        let _ = self.save.flush();
    }
}

/// Where a project's game keeps its save while it is played in the editor.
pub fn save_path(project: &str) -> PathBuf {
    data_dir().join("saves").join(format!("{}.json", pxs_runtime::saves::safe_name(project)))
}

pub struct Editor {
    pub view: View,
    pub prefs: Prefs,
    pub secrets: Box<dyn Secrets>,
    pub cache: Option<Arc<Cache>>,
    pub client: Client,
    pub jobs: Jobs<Msg>,
    /// held while this app runs (link.rs)
    running: Option<std::fs::File>,
    pub me: Option<Me>,
    pub signin: Option<Connect>,
    pub paste_key: String,
    pub projects: Vec<ProjectRow>,
    pub project: Option<ProjectDetail>,
    pub sheets: HashMap<(String, String), (Vec<u8>, Vec<u8>)>,
    /// each asset's compiled model by id, once asked for (none: it has none); the game draws it from its math
    pub models: HashMap<String, Option<Vec<u8>>>,
    /// which drawing of an asset (its `rev`) each sheet and model kept here is, and which one is on its way; by asset
    /// and movement, a model under MODEL. A kept one is shown until the new one is here.
    have: HashMap<(String, String), String>,
    coming: HashMap<(String, String), String>,
    /// what could not be had, and when it was tried
    failed: HashMap<(String, String), std::time::Instant>,
    /// pictures asked for, and when
    pictures: HashMap<String, std::time::Instant>,
    pub tex: HashMap<String, Tex>,
    pub library: Vec<LibraryItem>,
    pub recipes: Vec<Recipe>,
    pub work: Work,
    pub script: String,
    pub script_text: String,
    /// how the page Scripts looks at them (files.rs)
    pub tree: crate::files::Files,
    /// requests for projects are numbered: the last one, the last one shown of the list and of the open project, and
    /// the one from which on names count again after one was given here
    asked_n: u64,
    list_at: u64,
    detail_at: u64,
    names_at: u64,
    renaming: u32,
    /// the title being edited
    pub title_edit: Option<TitleEdit>,
    /// a page has shown the title this frame
    pub title_seen: bool,
    /// the maker types in game.json: the Engine writes nothing into it until they are done
    pub typing_game: bool,
    /// when the project was last looked at again, whether that is on its way, and whether the window had the focus
    looked: std::time::Instant,
    pub looking: bool,
    had_focus: bool,
    pub play: Option<PlaySession>,
    pub console: Vec<String>,
    /// a game that was opened from a file ran since the console was last empty
    pub console_foreign: bool,
    /// "Take them out…" is open (takeout.rs)
    pub taking_out: bool,
    /// the catalogue of plugins as far as it was asked for, and what is being installed (plugins.rs)
    pub plugins: crate::plugins::Plugins,
    pub export_log: Vec<String>,
    pub export_ask: String,
    pub exporting: bool,
    /// the rules for posted games as read from the server (never a copy kept here), why they could not be read, and
    /// whether they are on their way
    pub post_rules: Option<pxs_api::posting::Rules>,
    pub post_rules_error: Option<String>,
    pub post_rules_busy: bool,
    /// the version of the rules the maker said yes to, 0 for none: the yes holds for the text it was given to
    pub post_yes: u32,
    /// what the server said to the last post
    pub post_said: Option<Said>,
    /// the project whose posted game is up but not on the list of games, and the server's sentence that says why
    pub post_off: Option<(String, String)>,
    /// it was taken down there: why, in the operator's words
    pub post_down: Option<(String, String)>,
    /// where its maker can say that they see a decision about it differently
    pub post_object: Option<(String, String)>,
    /// what players told the maker of a project's posted game, by project, as read last; why it could not be read
    pub post_feedback: Option<(String, pxs_api::posting::Feedback)>,
    pub post_feedback_error: Option<pxs_api::posting::Refused>,
    pub post_feedback_busy: bool,
    pub publishing: bool,
    /// the project whose game is posted once it is saved
    pub post_waits: Option<String>,
    /// the project whose posted game the maker asked to take down, until they say yes or no; and while it goes
    pub unpost_asked: Option<String>,
    pub unposting: bool,
    /// the picture the game is shown with on its page
    pub cover: Option<Cover>,
    /// the way for the maker's AI on this computer (mcp.rs), the page that connects one, and when the open game was
    /// opened (ai.rs)
    pub mcp: crate::mcp::Mcp,
    pub connect: crate::ai::Connect,
    pub begun: Option<std::time::Instant>,
    /// the game it was told is open: it writes into no other
    pub ai_knows: Option<String>,
    /// what it has seen of the game's files (together.rs)
    pub agent: crate::together::Agent,
    /// what it was told last of what the maker said to the slides (play.rs)
    pub slides_told: Option<serde_json::Value>,
    /// the slides of Art Direction, Core Mechanic and Story (decks.rs)
    pub decks: crate::decks::Decks,
    pub status: String,
    /// since when these words stand there: they go by themselves
    pub said: Option<(String, std::time::Instant)>,
    pub error: Option<String>,
    pub help: usize,
    pub frames: u64,
    pub autoplay: bool,
    /// the player of the open game's clip, and where the clip comes from (clip.rs, preview.rs)
    pub show: crate::clip::Show,
    pub preview: crate::preview::Making,
    /// how much larger everything is drawn on a large window (main.rs)
    pub step: f32,
    /// "Your games", and the cards of a new one
    pub wall: crate::wall::Wall,
    pub ours: crate::ours::Ours,
    pub hand: crate::newgame::Hand,
    /// the project to open once the list of them is here
    wants: Option<String>,
    pub shot: Option<(PathBuf, u64)>,
    pub shot_work: f32,
    /// the grids of references and ready-made things show all, not two rows
    pub refs_all: bool,
    pub recipes_all: bool,
    /// what the Assets page shows: 0 the project's, 1 ready-made things, 2 references (None: the project's when it has any)
    pub shelf: Option<u8>,
    /// the sound output, open while the Play page is, so the first sound of a game is heard
    pub speaker: Option<std::rc::Rc<pxs_sound::Output>>,
    /// the gamepads, for as long
    pub pads: Option<pxs_pad::Pads>,
    /// what was written last against what runs, and what the maker shows their AI in the game (play.rs)
    pub newest: crate::play::Newest,
    pub showing: Option<crate::play::Showing>,
    /// the AI's own run of the game, as it stands beside theirs
    pub beside: crate::play::Beside,
    pub notes: Vec<crate::play::Note>,
    pub note_n: u32,
    /// Share waits for a picture out of the game
    pub wants_cover: bool,
    /// "All the rules" is open on Share, and what is being packed to be taken along
    pub rules_open: bool,
    /// a game that is out: the maker wants to share it as it is now, and the rules stand there for it
    pub share_again: bool,
    pub taking: Option<String>,
    /// the way to itch.io (itch.rs)
    pub itch: crate::itch::Itch,
    /// the earlier versions of the open game (versions.rs)
    pub versions: crate::versions::Versions,
    /// the games a version is being written of just now, open or not, and what waits to be written after it
    pub keeping: BTreeMap<String, std::collections::VecDeque<crate::versions::Keep>>,
    pub all_versions: bool,
    /// where the maker was when they were sent to sign in
    pub after_signin: Option<View>,
    /// the asset open on the stage (Assets page), and how it is shown
    pub open_asset: Option<String>,
    pub stage: Stage,
    /// the open game's save file, where it has one, and what goes with it (savefile.rs)
    pub file: Option<crate::savefile::GameFile>,
    pub files: crate::savefile::Files,
    /// the maker goes elsewhere, and something of the open game is not saved yet (leaving.rs)
    pub leaving: Option<crate::leaving::Leaving>,
    /// since when the window is to close
    pub closes: Option<std::time::Instant>,
    /// the list of projects was here at least once since the sign-in
    pub listed: bool,
}

/// The title while it is edited: whose, what it was and what stands there now.
#[derive(Clone, Debug)]
pub struct TitleEdit {
    pub id: String,
    pub was: String,
    pub text: String,
}

/// The place of an asset's model among its movements (none is called so).
const MODEL: &str = "model.pxm";
/// How long after a look at the project the next one comes, and how long a failed picture rests.
const LOOK: std::time::Duration = std::time::Duration::from_secs(30);
const REST: std::time::Duration = std::time::Duration::from_secs(10);

/// How the stage shows the open asset.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    pub anim: String,
    pub dir: u32,
    pub zoom: u32,
    pub paused: bool,
    pub frame: u32,
    pub bg: u8,
}

/// Where the texture of an asset's movement is kept: the asset's id for its first sheet, `id#move` for the others.
pub fn tex_key(asset: &str, anim: &str) -> String {
    if anim == "default" || anim.is_empty() { asset.to_string() } else { format!("{asset}#{anim}") }
}

fn s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Where the cache holds the list of projects: "Your games" are there before the server has answered, and without it.
const LISTED: &str = "projects";
const KEY: &str = "team-key";
const CACHE_KEY: &str = "cache-key";
/// Where the first Engines kept a second key, for the site games were posted to then. Posting goes to pixelart.studio
/// with the sign-in: an entry found under this name is removed at the start, and nothing reads it.
const OLD_POSTING_KEY: &str = "minigames-key";
/// Where earlier Engines kept the key of a model of the maker's own. The app asks no model for anything, so an entry
/// found under this name is removed at the start as well.
const OLD_MODEL_KEY: &str = "own-ai-key";

impl Editor {
    pub fn new(cc: &eframe::CreationContext<'_>, wanted: Option<crate::link::Wanted>, running: Option<std::fs::File>) -> Editor {
        let dir = data_dir();
        let kept: Option<Prefs> = std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        // (the first start: where the system asks for less motion, the pictures begin paused)
        let prefs = kept.unwrap_or_else(|| Prefs { still: less_motion(), ..Default::default() });
        let (mut wanted_file, mut wants) = (None, None);
        match wanted {
            Some(crate::link::Wanted::Project(id)) => wants = Some(id), // (opened once the list of projects is here)
            Some(crate::link::Wanted::File(path)) => wanted_file = Some(path),
            None => {}
        }
        // (the language first: the theme loads a font for it where its own lack the script)
        crate::i18n::set(&prefs.lang);
        theme::apply(&cc.egui_ctx);
        // (a test with a data folder of its own keeps its keys there, and never asks this machine's keychain)
        let secrets: Box<dyn Secrets> = if crate::own_secrets() { Box::new(pxs_api::secrets::FileSecrets::new(dir.join("secrets.json"))) } else { pxs_api::secrets::best(dir.join("secrets.json")) };
        let ck = secrets.get(CACHE_KEY).and_then(|h| hex32(&h)).unwrap_or_else(|| {
            let k = cache::new_key();
            let _ = secrets.set(CACHE_KEY, &k.iter().map(|b| format!("{b:02x}")).collect::<String>());
            k
        });
        let cache = Cache::open(dir.join("cache"), &ck).ok().map(Arc::new);
        let key = std::env::var("PXS_KEY").ok().or_else(|| secrets.get(KEY));
        let client = Client::new(&prefs.server, key);
        for old in [OLD_POSTING_KEY, OLD_MODEL_KEY] {
            if secrets.get(old).is_some() {
                secrets.delete(old);
            }
        }
        let mut e = Editor {
            view: View::Games,
            show: crate::clip::Show::begin(prefs.still),
            prefs,
            secrets,
            cache,
            client,
            jobs: Jobs::new(cc.egui_ctx.clone()),
            running,
            me: None,
            signin: None,
            paste_key: String::new(),
            projects: vec![],
            project: None,
            sheets: HashMap::new(),
            models: HashMap::new(),
            have: HashMap::new(),
            coming: HashMap::new(),
            failed: HashMap::new(),
            pictures: HashMap::new(),
            tex: HashMap::new(),
            library: vec![],
            recipes: vec![],
            work: Work::default(),
            script: "scripts/main.lua".into(),
            script_text: String::new(),
            tree: Default::default(),
            asked_n: 0,
            list_at: 0,
            detail_at: 0,
            names_at: 0,
            renaming: 0,
            title_edit: None,
            title_seen: false,
            typing_game: false,
            looked: std::time::Instant::now(),
            looking: false,
            had_focus: true,
            shelf: None,
            speaker: None,
            pads: None,
            refs_all: false,
            recipes_all: false,
            newest: Default::default(),
            showing: None,
            beside: Default::default(),
            notes: vec![],
            note_n: 0,
            wants_cover: false,
            rules_open: false,
            share_again: false,
            taking: None,
            itch: Default::default(),
            versions: Default::default(),
            keeping: Default::default(),
            all_versions: false,
            after_signin: None,
            open_asset: None,
            stage: Stage::default(),
            file: None,
            files: Default::default(),
            leaving: None,
            closes: None,
            listed: false,
            play: None,
            console: vec![],
            console_foreign: false,
            taking_out: false,
            plugins: Default::default(),
            export_log: vec![],
            export_ask: String::new(),
            exporting: false,
            post_rules: None,
            post_rules_error: None,
            post_rules_busy: false,
            post_yes: 0,
            post_said: None,
            post_off: None,
            post_down: None,
            post_object: None,
            post_feedback: None,
            post_feedback_error: None,
            post_feedback_busy: false,
            unpost_asked: None,
            unposting: false,
            cover: None,
            publishing: false,
            post_waits: None,
            mcp: Default::default(),
            connect: Default::default(),
            begun: None,
            ai_knows: None,
            agent: Default::default(),
            slides_told: None,
            decks: Default::default(),
            status: String::new(),
            said: None,
            error: None,
            help: 0,
            frames: 0,
            autoplay: false,
            preview: Default::default(),
            step: 1.0,
            wall: Default::default(),
            ours: Default::default(),
            hand: Default::default(),
            wants,
            shot_work: 0.0,
            shot: std::env::var("PXS_SHOT").ok().map(|p| (PathBuf::from(p), std::env::var("PXS_SHOT_FRAMES").ok().and_then(|f| f.parse().ok()).unwrap_or(90))),
        };
        // PXS_SHELF=<n>: the shelf the Assets page opens on (pictures)
        if let Ok(v) = std::env::var("PXS_SHELF") {
            e.shelf = v.parse().ok();
        }
        // (nobody signed in: the app asks no server anything, not at its start, not later by itself. Only what a
        // person presses that says it goes online does. The proof: plugins.rs,
        // `signed_out_the_app_asks_no_server_anything`.)
        if e.signed_in() {
            // (the games as they were when the list was last here)
            e.projects = e.cache.as_ref().and_then(|c| c.get(LISTED)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            e.refresh();
            e.check_plugins(false);
        }
        e.plugins.shot = std::env::var("PXS_PLUGIN").ok();
        if e.running.is_some() {
            e.wait_for_links();
        }
        if e.prefs.mcp {
            e.start_mcp();
        }
        e.list_files();
        if let Some(path) = wanted_file {
            e.open_file(path);
        }
        // PXS_VIEW: the page it begins on (pictures)
        if let Some(v) = std::env::var("PXS_VIEW").ok().and_then(|v| View::from_name(&v)) {
            e.view = v;
        }
        // PXS_SAVE_TO: the page begins with "Save to file" open, once the game is there (pictures)
        e.files.shot = std::env::var("PXS_SAVE_TO").is_ok();
        e
    }

    /// Listens for a project or a save file a second start of the app leaves here (link.rs).
    fn wait_for_links(&mut self) {
        // (the folder is named here: a thread of a test would not know the test's own)
        let (tx, ctx, dir) = (self.jobs.sender().0, self.jobs.sender().1, data_dir());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Linked(crate::link::wait(&dir)));
            ctx.request_repaint();
        });
    }

    pub fn signed_in(&self) -> bool {
        self.client.key.is_some()
    }

    pub fn save_prefs(&self) {
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("settings.json"), serde_json::to_vec_pretty(&self.prefs).unwrap());
    }

    // --- starting work

    pub fn refresh(&mut self) {
        if !self.signed_in() {
            return;
        }
        self.fetch_me();
        self.fetch_projects();
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Library(c.library().map_err(s)));
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Recipes(c.recipes().map_err(s)));
    }

    pub fn fetch_me(&mut self) {
        if !self.signed_in() {
            return;
        }
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Me(c.me().map_err(s)));
    }

    fn number(&mut self) -> u64 {
        self.asked_n += 1;
        self.asked_n
    }

    pub fn fetch_projects(&mut self) {
        if !self.signed_in() {
            return;
        }
        let (c, at) = (self.client.clone(), self.number());
        self.jobs.spawn(move || Msg::Projects(at, c.projects().map_err(s)));
    }

    /// The open project as the server has it now.
    pub fn fetch_project(&mut self) {
        if self.file_only() || !self.signed_in() {
            return;
        }
        let (c, at, id) = (self.client.clone(), self.number(), self.work.project.clone());
        self.jobs.spawn(move || Msg::Project(at, c.project(&id).map_err(s)));
    }

    /// Looks at the list and the open project again every half minute and when the window gets the focus back: names
    /// given on the site, assets the maker's agent wrote there.
    pub fn look_again(&mut self, ctx: &egui::Context) {
        let focus = ctx.input(|i| i.focused);
        let back = focus && !self.had_focus;
        self.had_focus = focus;
        if !self.signed_in() || self.project.is_none() || self.looking || self.file_only() {
            return;
        }
        let since = self.looked.elapsed();
        if since < LOOK && !(back && since.as_secs() >= 2) {
            ctx.request_repaint_after(LOOK - since);
            return;
        }
        self.look();
    }

    pub fn look(&mut self) {
        if !self.signed_in() {
            return;
        }
        self.looking = true;
        self.fetch_me();
        let (c, at, project) = (self.client.clone(), self.number(), self.work.project.clone());
        self.jobs.spawn(move || {
            let (projects, detail) = (c.projects().map_err(s), c.project(&project).map_err(s));
            Msg::Looked { at, project, projects, detail }
        });
    }

    fn take_projects(&mut self, at: u64, p: Projects) {
        if at < self.list_at {
            return;
        }
        self.list_at = at;
        let before = std::mem::replace(&mut self.projects, p.projects);
        if let Ok(only) = std::env::var("PXS_ONLY") { // (a picture for the site shows no other project)
            self.projects.retain(|p| p.name == only);
        }
        for i in 0..self.projects.len() {
            if self.name_stays(at, &self.projects[i].id) {
                if let Some(b) = before.iter().find(|b| b.id == self.projects[i].id) {
                    self.projects[i].name = b.name.clone();
                }
            }
        }
        if let Some(me) = &mut self.me {
            me.team.credits = p.credits;
        }
        // (a save file that waited for this list: now it is known whether its project is the maker's)
        self.listed = true;
        if let Some((path, _)) = self.files.wanted.take() {
            self.open_file(path);
        }
        if let Some(c) = &self.cache {
            let _ = c.put(LISTED, &serde_json::to_vec(&self.projects).unwrap());
        }
        // (nothing opens by itself but what a link asked for)
        if self.project.is_none() && self.file.is_none() && let Some(id) = self.wants.take() {
            if self.projects.iter().any(|p| p.id == id) {
                self.open_project(id);
            }
        }
    }

    /// Whether an answer's name for a project is not taken: it was asked for before a new name was given here, or the
    /// title is being edited.
    fn name_stays(&self, at: u64, id: &str) -> bool {
        self.renaming > 0 || at < self.names_at || self.title_edit.as_ref().is_some_and(|t| t.id == id)
    }

    /// The open project as the server says it is now. What is shown of it stays until something newer is here.
    fn take_project(&mut self, at: u64, mut p: ProjectDetail) {
        if !self.work.project.is_empty() && p.id != self.work.project || at < self.detail_at {
            return; // (an answer for a project opened before, or older than what is shown)
        }
        self.detail_at = at;
        let settled = !self.name_stays(at, &p.id);
        if let Some(old) = self.project.as_ref().filter(|o| o.id == p.id) {
            if !settled {
                p.name = old.name.clone();
            }
            // (the first assets do not take the maker away from the shelf they stand at)
            if self.shelf.is_none() && old.assets.is_empty() && !p.assets.is_empty() && !self.recipes.is_empty() {
                self.shelf = Some(1);
            }
        }
        if let Some(row) = self.projects.iter_mut().find(|r| r.id == p.id) {
            row.name = p.name.clone();
            row.assets = p.assets.len();
        }
        if self.open_asset.as_ref().is_some_and(|o| !p.assets.iter().any(|a| &a.id == o)) {
            self.open_asset = None;
        }
        // (PXS_STAGE=<asset name>: open it on the stage at once; for screenshots)
        let wanted = std::env::var("PXS_STAGE").ok().filter(|_| self.project.is_none()).and_then(|n| p.assets.iter().find(|a| a.name.eq_ignore_ascii_case(&n)).map(|a| a.id.clone()));
        for a in p.assets.clone() {
            self.forget_cached(&a);
            self.fetch_sheet(&a, "default");
            for m in &a.moves {
                self.fetch_sheet(&a, m);
            }
            if a.model {
                self.fetch_model(&a);
            } else {
                self.models.remove(&a.id);
            }
        }
        self.project = Some(p);
        if let Some(id) = wanted {
            self.open_on_stage(id);
        }
        if settled && std::mem::take(&mut self.work.settle) {
            self.adopt_name();
        }
        self.sync_game();
    }

    /// Gives a project another name: here at once, on the server, and in its game.json. Refused, it has its old one.
    pub fn rename(&mut self, id: String, name: String) {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let was = self.projects.iter().find(|p| p.id == id).map(|p| p.name.clone()).or_else(|| self.project.as_ref().filter(|p| p.id == id).map(|p| p.name.clone()));
        let Some(was) = was.filter(|w| *w != name && !name.is_empty()) else { return };
        self.show_name(&id, &name);
        // (a game in its file alone is called so in its file: there is no server to ask)
        if self.file_only() {
            return self.save();
        }
        self.renaming += 1;
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Renamed { result: c.rename(&id, &name).map_err(|e| if e.said { e.message } else { e.to_string() }), project: id, was, tried: name });
    }

    fn show_name(&mut self, id: &str, name: &str) {
        for p in self.projects.iter_mut().filter(|p| p.id == id) {
            p.name = name.to_string();
        }
        if let Some(p) = self.project.as_mut().filter(|p| p.id == id) {
            p.name = name.to_string();
            // (a name given in the title counts, whatever game.json says)
            self.adopt_name();
            self.sync_game();
        }
    }

    /// The title is no longer edited: `save` gives the project what stands there.
    pub fn title_done(&mut self, save: bool) {
        let Some(t) = self.title_edit.take() else { return };
        if save && t.text != t.was {
            self.rename(t.id, t.text);
        }
    }

    /// Takes the name in game.json as known, so that sync_game may write the project's over it.
    pub fn adopt_name(&mut self) {
        self.work.named = self.name_in_game().unwrap_or_default();
    }

    pub fn name_in_game(&self) -> Option<String> {
        let v: serde_json::Value = serde_json::from_slice(self.work.files.get("game.json")?).ok()?;
        Some(v.get("name")?.as_str()?.to_string())
    }

    pub fn start_signin(&mut self) {
        let c = Client::new(&self.prefs.server, None);
        let device = std::env::var("HOSTNAME").or_else(|_| std::env::var("COMPUTERNAME")).unwrap_or_else(|_| std::env::consts::OS.into());
        self.jobs.spawn(move || Msg::ConnectStarted(c.connect_start(&device).map_err(s)));
    }

    pub fn poll_signin(&mut self) {
        let Some(sc) = &self.signin else { return };
        let (c, token, wait) = (Client::new(&self.prefs.server, None), sc.poll_token.clone(), sc.interval.max(2));
        self.jobs.spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            Msg::Approved(c.connect_poll(&token).map_err(s))
        });
    }

    pub fn use_key(&mut self, key: String) {
        let _ = self.secrets.set(KEY, &key);
        self.client = Client::new(&self.prefs.server, Some(key));
        self.signin = None;
        self.forget_posting();
        self.refresh();
        self.check_plugins(false);
        if self.view == View::SignIn {
            self.view = self.after_signin.take().unwrap_or(View::Games);
        }
    }

    /// A project a link named is still to be opened.
    pub fn waits_for_a_link(&self) -> bool {
        self.wants.is_some()
    }

    /// Sends the maker to sign in, and back here after it.
    pub fn sign_in_for(&mut self, back: View) {
        self.after_signin = Some(back);
        self.view = View::SignIn;
    }

    pub fn sign_out(&mut self) {
        self.secrets.delete(KEY);
        self.client = Client::new(&self.prefs.server, None);
        self.me = None;
        self.projects.clear();
        self.listed = false;
        if let Some(c) = &self.cache {
            c.remove(LISTED);
        }
        // (the catalogue goes with the account; what is installed stays, it is this machine's)
        self.plugins.forget();
        // (and so does what the server said about posted games)
        self.forget_posting();
        // (a game that lives in its file alone stays open: nothing of it was the account's)
        if self.file_only() {
            return;
        }
        self.leave();
        self.project = None;
        self.work = Work::default();
        self.title_edit = None;
        self.view = View::Games;
    }

    /// Whether the open project is a game (not a project of assets).
    pub fn game_open(&self) -> bool {
        self.project.as_ref().is_some_and(|p| p.kind == "game")
    }

    /// Whether the open game is still as it was made: nobody has said yet what it should be.
    pub fn empty_game(&self) -> bool {
        self.game_open() && self.work.loaded && self.work.files.get("scripts/main.lua").is_some_and(|m| crate::starter::empty(m))
            && !self.work.files.keys().any(|k| k.starts_with("scripts/") && k != "scripts/main.lua")
    }

    /// Puts down the game that is open, for another one: its marks, its stage, its run, its save file.
    pub fn leave(&mut self) {
        self.decks.leave();
        if self.project.is_some() {
            self.shelf = None;
        }
        // (marks belong to the game they were made in, and so does what runs)
        self.notes.clear();
        (self.showing, self.newest, self.slides_told) = (None, Default::default(), None);
        (self.wants_cover, self.rules_open, self.share_again) = (false, false, false);
        self.itch_left();
        self.begun = Some(std::time::Instant::now());
        (self.versions, self.all_versions) = (Default::default(), false);
        self.open_asset = None;
        // (every game opens with its title page: title_view.rs; the player begins anew, for this one opened again too)
        self.preview.forget();
        self.view = View::Play;
        self.autoplay = false;
        self.play = None;
        self.drop_file();
    }

    pub fn open_project(&mut self, id: String) {
        // (a project is the account's: nobody signed in, there is none to open and no server to ask)
        if !self.signed_in() {
            return;
        }
        self.leave();
        self.work = Work { project: id.clone(), ..Default::default() };
        self.fetch_project();
        self.load_play(id);
    }

    /// Asks for the list of projects, which opens this one: it may have been made since the last list.
    pub fn open_linked(&mut self, id: String) {
        self.list_at = self.number();
        self.detail_at = self.list_at;
        self.wants = Some(id);
        self.refresh();
    }

    fn load_play(&mut self, project: String) {
        let (c, cache) = (self.client.clone(), self.cache.clone());
        self.jobs.spawn(move || {
            let kept = cache.as_ref().map(|ca| kept_sounds(ca, &project)).unwrap_or_default();
            let result = crate::together::load(&c, cache.as_deref(), &project, kept);
            Msg::PlayLoaded { project, result }
        });
    }

    /// Forgets the kept files of an asset drawn anew since (the server's `rev`), so that they are fetched again. What
    /// is on the screen stays until then.
    fn forget_cached(&mut self, a: &AssetRow) {
        let Some(ca) = self.cache.as_ref().filter(|_| !a.rev.is_empty()) else { return };
        let base = format!("{}/{}", self.work.project, a.id);
        if ca.get(&format!("{base}/rev")).is_some_and(|r| r == a.rev.as_bytes()) {
            return;
        }
        for anim in std::iter::once("default").chain(a.moves.iter().map(String::as_str)) {
            ca.remove(&format!("{base}/{anim}.png"));
            ca.remove(&format!("{base}/{anim}.json"));
        }
        ca.remove(&format!("{base}/{MODEL}"));
        let _ = ca.put(&format!("{base}/rev"), a.rev.as_bytes());
    }

    /// Whether a sheet or model has to be fetched: the drawing the asset is now, unless it is here, on its way, or
    /// failed a moment ago.
    fn wants(&mut self, asset: &AssetRow, part: &str, here: bool) -> Option<String> {
        let key = (asset.id.clone(), part.to_string());
        let rev = if asset.rev.is_empty() { "#".to_string() } else { asset.rev.clone() };
        if here && self.have.get(&key) == Some(&rev) || self.coming.get(&key) == Some(&rev) || self.failed.get(&key).is_some_and(|t| t.elapsed() < REST) {
            return None;
        }
        self.coming.insert(key, rev.clone());
        Some(rev)
    }

    /// Whether what arrived is what was asked for last (something newer may be on its way).
    fn arrived(&mut self, asset: &str, part: &str, rev: &str, ok: bool) -> bool {
        let key = (asset.to_string(), part.to_string());
        if self.coming.get(&key).is_none_or(|r| r != rev) {
            return false;
        }
        self.coming.remove(&key);
        if ok {
            self.failed.remove(&key);
            self.have.insert(key, rev.to_string());
        } else {
            self.failed.insert(key, std::time::Instant::now());
        }
        true
    }

    pub fn fetch_sheet(&mut self, asset: &AssetRow, anim: &str) {
        // (a game in its file alone has its sheets and models from the file)
        if self.file_only() || !self.signed_in() {
            return;
        }
        let here = self.sheets.contains_key(&(asset.id.clone(), anim.to_string()));
        let Some(rev) = self.wants(asset, anim, here) else { return };
        let (c, cache, project, id, anim) = (self.client.clone(), self.cache.clone(), self.work.project.clone(), asset.id.clone(), anim.to_string());
        self.jobs.spawn(move || {
            let ck = format!("{project}/{id}/{anim}");
            let cached = cache.as_ref().and_then(|ca| Some((ca.get(&format!("{ck}.png"))?, ca.get(&format!("{ck}.json"))?)));
            let result = match cached {
                Some(r) => Ok(r),
                None => {
                    let r = if anim == "default" { c.sheet(&project, &id) } else { c.move_sheet(&project, &id, &anim) };
                    r.map(|(p, j)| {
                        if let Some(ca) = cache.as_ref().filter(|ca| current(ca, &format!("{project}/{id}"), &rev)) {
                            let _ = ca.put(&format!("{ck}.png"), &p);
                            let _ = ca.put(&format!("{ck}.json"), &j);
                        }
                        (p, j)
                    })
                    .map_err(s)
                }
            };
            Msg::Sheet { asset: id, anim, rev, result }
        });
    }

    /// The asset's compiled model, when the server says it has one (side-view models): beside its sheets in the game,
    /// which the runtime then draws from the model's math, in the game's light and palette.
    pub fn fetch_model(&mut self, asset: &AssetRow) {
        if !asset.model || self.file_only() || !self.signed_in() {
            return;
        }
        let here = self.models.contains_key(&asset.id);
        let Some(rev) = self.wants(asset, MODEL, here) else { return };
        let (c, cache, project, id) = (self.client.clone(), self.cache.clone(), self.work.project.clone(), asset.id.clone());
        self.jobs.spawn(move || {
            let ck = format!("{project}/{id}/{MODEL}");
            let result = match cache.as_ref().and_then(|ca| ca.get(&ck)) {
                Some(m) => Ok(Some(m)),
                None => c.model(&project, &id).map_err(s).inspect(|m| {
                    if let (Some(ca), Some(m)) = (cache.as_ref().filter(|ca| current(ca, &format!("{project}/{id}"), &rev)), m) {
                        let _ = ca.put(&ck, m);
                    }
                }),
            };
            Msg::Model { asset: id, rev, result }
        });
    }

    pub fn fetch_picture(&mut self, key: String, url: String) {
        // (the pages ask every frame until it is here: one request, and another only after a rest)
        if !self.signed_in() || self.tex.contains_key(&key) || self.pictures.get(&key).is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(120)) {
            return;
        }
        self.pictures.insert(key.clone(), std::time::Instant::now());
        let c = self.client.clone();
        let cache = self.cache.clone();
        self.jobs.spawn(move || {
            if let Some(d) = cache.as_ref().and_then(|ca| ca.get(&key)) {
                return Msg::Picture { key, result: Ok(d) };
            }
            let r = c.get_bytes(&url).map_err(s);
            if let (Ok(d), Some(ca)) = (&r, &cache) {
                let _ = ca.put(&key, d);
            }
            Msg::Picture { key, result: r }
        });
    }

    /// Opens an asset on the stage and fetches every movement it has.
    pub fn open_on_stage(&mut self, id: String) {
        let Some(a) = self.project.as_ref().and_then(|p| p.assets.iter().find(|a| a.id == id).cloned()) else { return };
        for m in &a.moves {
            self.fetch_sheet(&a, m);
        }
        self.fetch_sheet(&a, "default");
        self.stage = Stage { anim: "default".into(), zoom: 0, ..Stage::default() };
        self.open_asset = Some(id);
        self.view = View::Assets;
    }

    /// Saves what changed: into the encrypted cache at once, then to the cloud save; and into the game's save file,
    /// where it has one (savefile.rs writes it). A sound file stays in the cache: pixelart.studio takes none.
    pub fn save(&mut self) {
        if self.only_look() {
            return;
        }
        self.work.with.pressed = true;
        self.files.pressed = true;
        if !self.asks_first() {
            self.let_go_of_taken();
            self.save_changes();
        }
        self.work.with.pressed &= self.work.saving;
    }

    /// Whether anything of the open game waits for a save.
    pub fn to_save(&self) -> bool {
        !self.work.dirty.is_empty() || !self.work.taken.is_empty() || !self.work.delete.is_empty()
    }

    /// What a save file brought along goes over the project only after a yes: the file may be somebody else's, or
    /// older. Then the question is on the screen, and nothing is saved yet.
    fn asks_first(&mut self) -> bool {
        self.files.send |= !self.work.laid_ok && !self.laid_unsaved().is_empty();
        self.files.send
    }

    /// A save the maker did not press (the local MCP wrote a file, a project got its name): what they took out of the
    /// game still waits for theirs.
    pub fn save_written(&mut self) {
        if !self.asks_first() {
            self.save_changes();
        }
    }

    /// A save of what the maker said to a slide. It never asks anything: where a save has a question first, their words
    /// wait for one they press, and leaving asks for them.
    /// (Somebody else changed the page as well: the foot of the window says so, together.rs.)
    pub fn save_by_itself(&mut self) {
        if self.work.laid_ok || self.laid_unsaved().is_empty() {
            self.save_changes();
        }
    }

    fn save_changes(&mut self) {
        if !self.to_save() {
            return;
        }
        // (the game's save file follows what is saved; a game that lives in its file alone has no cloud save)
        if let Some(f) = &mut self.file {
            f.wanted = !f.copy;
            if f.local {
                return;
            }
        }
        let project = self.work.project.clone();
        // (what each file was when it was read: the server writes over nothing else. "": not known, loaded without a
        // connection)
        let was = |p: &String| self.work.server.get(p).map_or(Some(pxs_api::client::NEW.to_string()), |h| Some(h.clone()).filter(|h| !h.is_empty()));
        let files: Vec<(String, Vec<u8>, Option<String>)> = self.work.dirty.iter().filter_map(|p| Some((p.clone(), self.work.files.get(p)?.clone(), was(p)))).collect();
        let (sounds, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|(p, ..)| pxs_api::is_sound(p));
        if let Some(ca) = &self.cache {
            for (p, d, _) in &files {
                let _ = ca.put(&format!("{project}/play/{p}"), d);
            }
            // (what is kept here is saved; without a cache a sound file stays to be saved, and is still never sent. A
            // name is only ever added: a game whose files did not load has none of them here, and this is their one copy)
            let mut kept = kept_sounds(ca, &project);
            for (p, d, _) in &sounds {
                if ca.put(&format!("{project}/play/{p}"), d).is_ok() {
                    kept.insert(p.clone());
                    self.work.dirty.remove(p);
                }
            }
            let _ = ca.put(&sounds_kept_in(&project), &serde_json::to_vec(&kept).unwrap());
            self.note_was();
        }
        // (a file changed on both sides is kept here, and waits for the maker's word)
        let files: Vec<_> = files.into_iter().filter(|(p, ..)| !self.work.with.clash.contains_key(p)).collect();
        if files.is_empty() {
            self.ask_pressed();
        }
        if !self.signed_in() {
            return; // (kept in the cache on this machine; the cloud save is the account's)
        }
        let delete: Vec<(String, String)> = self.work.delete.iter().map(|p| (p.clone(), self.work.server.get(p).cloned().unwrap_or_default())).collect();
        if files.is_empty() && delete.is_empty() {
            if !sounds.is_empty() {
                self.status = crate::i18n::tr(pxs_api::client::NO_SOUNDS);
            }
            return;
        }
        if self.work.saving {
            self.work.again = true;
            return;
        }
        self.work.saving = true;
        let c = self.client.clone();
        self.jobs.spawn(move || {
            let (mut saved, mut deleted, mut refused, mut failed) = (vec![], vec![], vec![], None);
            let delete = match crate::together::known(&c, &project, delete) {
                Ok(d) => d,
                Err(e) => return Msg::Saved { project, saved, deleted, failed: Some(e), theirs: vec![] },
            };
            for (p, was) in delete {
                match was.map(|h| c.play_delete(&project, &p, Some(&h))) {
                    Some(Err(e)) if e.status != 404 => return Msg::Saved { project, saved, deleted, failed: Some(format!("{p}: {e}")), theirs: vec![] },
                    _ => deleted.push(p),
                }
            }
            for (p, d, was) in files {
                match c.play_put(&project, &p, &d, was.as_deref()) {
                    Ok(()) => saved.push((p, pxs_api::store::sha256_hex(&d))),
                    // (somebody else changed it since: the others are saved all the same)
                    Err(e) if e.status == 409 => refused.push(p),
                    Err(e) => {
                        failed = Some(format!("{p}: {e} (kept on this machine)"));
                        break;
                    }
                }
            }
            let theirs = crate::together::others(&c, &project, &refused).unwrap_or_else(|e| {
                failed.get_or_insert(format!("{}: {e} (kept on this machine)", refused.join(", ")));
                vec![]
            });
            Msg::Saved { project, saved, deleted, failed, theirs }
        });
    }

    pub fn set_file(&mut self, path: &str, data: Vec<u8>) {
        if !self.only_look() && self.work.files.get(path) != Some(&data) {
            self.work.files.insert(path.to_string(), data);
            self.work.dirty.insert(path.to_string());
            self.work.taken.remove(path);
            self.work.delete.remove(path);
        }
    }

    /// A file of the game goes, here and with the next save in the cloud save.
    pub fn delete_file(&mut self, path: &str) {
        if self.only_look() || self.work.files.remove(path).is_none() {
            return;
        }
        // (a save that is under way may be bringing it there just now)
        let there = self.work.dirty.remove(path) && self.work.saving || self.work.server.contains_key(path);
        self.work.laid.remove(path);
        if let Some(ca) = &self.cache {
            ca.remove(&format!("{}/play/{path}", self.work.project));
        }
        if there {
            self.work.delete.insert(path.to_string());
        }
        self.note_was();
    }

    /// game.json lists every asset of the project with its sheets, and its model where it has one; a new project's
    /// game gets a first script.
    pub fn sync_game(&mut self) {
        let Some(p) = &self.project else { return };
        if !self.work.loaded || self.work.project != p.id {
            return;
        }
        // (never under the hands of somebody typing in it: once they are done)
        if self.typing_game {
            return;
        }
        if self.file_only() {
            return self.sync_file_game();
        }
        let name = p.name.clone();
        // (a game nobody worked on, made while new games began with a space showroom, becomes empty as well)
        let unused = p.kind == "game" && p.assets.is_empty();
        if unused && self.work.files.get("scripts/main.lua").is_some_and(|m| crate::starter::untouched(m)) {
            self.set_file("scripts/main.lua", crate::starter::MAIN.as_bytes().to_vec());
            self.set_file("game.json", serde_json::to_vec_pretty(&crate::starter::game(&name)).unwrap());
            self.script_text.clear();
        }
        let Some(p) = &self.project else { return };
        // (a new game starts as the starter says: 384 × 216 and nothing in it; one the maker left half written stays)
        let read = self.work.files.get("game.json").map(|b| serde_json::from_slice::<pxs_runtime::GameDef>(b));
        if matches!(read, Some(Err(_))) && self.work.dirty.contains("game.json") {
            return;
        }
        let mut def = read.and_then(Result::ok).unwrap_or_else(|| crate::starter::game(&name));
        let mut assets = vec![];
        for a in &p.assets {
            let n = pxs_export::assets::game_name(a);
            let mut anims = vec![pxs_runtime::AnimDef { name: "default".into(), image: format!("atlas/{n}.png"), meta: format!("atlas/{n}.json") }];
            for m in &a.moves {
                anims.push(pxs_runtime::AnimDef { name: m.clone(), image: format!("atlas/{n}--{m}.png"), meta: format!("atlas/{n}--{m}.json") });
            }
            let model = self.models.get(&a.id).is_some_and(|m| m.is_some()).then(|| format!("models/{n}.pxm"));
            assets.push(pxs_runtime::AssetDef { name: n, anims, model });
        }
        // (only a real change is a change: the server may have written the same game.json with other spacing)
        let before = serde_json::to_value(&def).ok();
        def.assets = assets;
        // (the game is called what its project is called, unless the maker has just written another name here: saving
        // that renames the project)
        if self.name_in_game().is_none_or(|n| n == self.work.named) {
            def.name = name.clone();
            self.work.named = name;
        }
        let starting = !self.work.files.keys().any(|k| k.starts_with("scripts/"));
        if before != serde_json::to_value(&def).ok() || !self.work.files.contains_key("game.json") {
            let data = serde_json::to_vec_pretty(&def).unwrap();
            self.set_file("game.json", data);
            if self.script == "game.json" {
                self.open_script("game.json".into()); // (the Scripts page shows it as it is now)
            }
        }
        if starting {
            self.set_file("scripts/main.lua", crate::starter::MAIN.as_bytes().to_vec());
        }
        if self.script_text.is_empty() {
            self.open_script("scripts/main.lua".into());
        }
    }

    pub fn open_script(&mut self, path: String) {
        self.script_text = self.work.files.get(&path).map(|b| String::from_utf8_lossy(b).to_string()).unwrap_or_default();
        self.script = path;
    }

    /// The game as the runtime reads it, from what is in memory: a copy, for a run or for another thread.
    pub fn game_source(&self) -> pxs_runtime::MemSource {
        pxs_runtime::MemSource(self.game_files().into_iter().map(|(k, v)| (k, v.to_vec())).collect())
    }

    /// The files of the game, its sheets and models with them, as they lie in memory: a game's sheets may be many
    /// megabytes, and whoever only looks something up needs no copy of them.
    pub fn game_files(&self) -> BTreeMap<String, &[u8]> {
        let mut m: BTreeMap<String, &[u8]> = self.work.files.iter().map(|(k, v)| (k.clone(), v.as_slice())).collect();
        // (a game in its file alone: its sheets and models as the file holds them, under the names it gave them)
        if let Some(f) = self.file.as_ref().filter(|f| f.local) {
            m.extend(f.assets.iter().map(|(k, v)| (k.clone(), v.as_slice())));
            return m;
        }
        if let Some(p) = &self.project {
            for a in &p.assets {
                let n = pxs_export::assets::game_name(a);
                for anim in std::iter::once("default".to_string()).chain(a.moves.iter().cloned()) {
                    if let Some((png, json)) = self.sheets.get(&(a.id.clone(), anim.clone())) {
                        let f = if anim == "default" { n.clone() } else { format!("{n}--{anim}") };
                        m.insert(format!("atlas/{f}.png"), png);
                        m.insert(format!("atlas/{f}.json"), json);
                    }
                }
                if let Some(Some(model)) = self.models.get(&a.id) {
                    m.insert(format!("models/{n}.pxm"), model);
                }
            }
        }
        m
    }

    /// Every sheet the open project's game needs: one per asset and one per extra movement, and the model of each
    /// asset that has one (so that a game starts drawn from its models, not from the sheets that came first).
    pub fn sheets_total(&self) -> usize {
        self.project.as_ref().map(|p| p.assets.iter().map(|a| 1 + a.moves.len() + a.model as usize).sum()).unwrap_or(0)
    }

    /// How many of them are not here at all. (One that is being replaced by a newer drawing is here.)
    pub fn missing_sheets(&self) -> usize {
        if self.file_only() {
            return 0; // (what the file holds is all there is)
        }
        let Some(p) = &self.project else { return 0 };
        let has = |a: &AssetRow, anim: &str| self.sheets.contains_key(&(a.id.clone(), anim.to_string()));
        p.assets
            .iter()
            .map(|a| !has(a, "default") as usize + a.moves.iter().filter(|m| !has(a, m)).count() + (a.model && !self.models.contains_key(&a.id)) as usize)
            .sum()
    }

    pub fn speaker(&mut self) -> std::rc::Rc<pxs_sound::Output> {
        self.speaker.get_or_insert_with(|| std::rc::Rc::new(pxs_sound::Output::open())).clone()
    }

    pub fn save_script_text(&mut self) {
        if !self.script.is_empty() && self.work.files.contains_key(&self.script) || !self.script_text.is_empty() {
            let (p, t) = (self.script.clone(), self.script_text.clone().into_bytes());
            self.set_file(&p, t);
        }
    }

    pub fn players() -> Vec<PathBuf> {
        let mut out = vec![];
        if let Ok(p) = std::env::var("PXS_PLAYERS") {
            out.push(PathBuf::from(p));
        }
        if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
            out.push(d.join("players"));
            out.push(d.join("../Resources/players"));
            out.push(d.join("../../dist/players"));
        }
        out
    }

    pub fn export(&mut self) {
        // (an export loads the game, which runs its scripts)
        if self.waits_for_play() {
            self.export_log = vec![crate::i18n::tr(crate::savefile::WAITS)];
            return;
        }
        self.save_script_text();
        let src = self.game_source();
        let targets: Vec<pxs_export::Target> = self.prefs.targets.iter().filter_map(|k| pxs_export::Target::from_key(k)).collect();
        let plugin = self.prefs.plugin.clone();
        let settings = plugin.as_ref().and_then(|p| self.prefs.plugin_settings.get(p).cloned()).unwrap_or_default();
        let env: BTreeMap<String, String> = plugin
            .as_ref()
            .and_then(|p| pxs_export::plugin::installed(&crate::plugins::plugins_dir(), p))
            .map(|(m, _)| self.plugin_env(&m))
            .unwrap_or_default();
        let out = crate::savefile::exports_dir();
        self.exporting = true;
        self.export_log = vec!["Exporting…".into()];
        // (a plugin the catalogue withdrew does not run until its owner has decided: the export is built without it,
        // and its log says why)
        let held = plugin.as_ref().filter(|id| self.plugin_held(id)).map(|id| self.installed_plugins().iter().find(|m| &m.id == id).map_or_else(|| id.clone(), |m| m.name.clone()));
        let plugin = if held.is_some() { None } else { plugin };
        let (plugins, bins) = (crate::plugins::plugins_dir(), crate::itch::place().bins());
        let game = self.game_id();
        self.jobs.spawn(move || {
            let mut result = crate::exporting::run(src, &game, targets, plugin, settings, env, out, plugins, bins);
            if let (Ok(log), Some(name)) = (&mut result, held) {
                log.push(crate::plugins::held_words(&name));
            }
            Msg::Exported(result)
        });
    }

    /// The open game's cover, for the Share page: what the maker chose before, else taken now.
    pub fn need_cover(&mut self) {
        let project = self.work.project.clone();
        let of = self.glance();
        if self.cover.as_ref().is_some_and(|c| c.project == project && (c.chosen || c.busy || c.of == of)) || !self.work.loaded || self.missing_sheets() > 0 {
            return;
        }
        let kept = self.cache.as_ref().and_then(|ca| ca.get(&format!("{project}/cover")));
        let chosen = kept.is_some();
        // (a cover is taken by running the game)
        if !chosen && self.waits_for_play() {
            return;
        }
        // (the one before stays until the new one is there)
        let before = self.cover.take().filter(|c| c.project == project && !chosen);
        let (png, tex, blank) = before.map_or((kept, None, false), |c| (c.png, c.tex, c.blank));
        self.cover = Some(Cover { project: project.clone(), png, tex, chosen, busy: !chosen, blank, of });
        if !chosen {
            let src = self.game_source();
            self.jobs.spawn(move || Msg::Cover { project, png: crate::exporting::cover(&src) });
        }
    }

    /// Posts the open game on pixelart.studio, the server the app is signed in to (a new version when it was posted from
    /// here before). What is posted is what is saved: the game is saved first, as with the button, and goes once that is
    /// done (`post_once_saved`).
    pub fn publish(&mut self) {
        let Some(project) = self.project.as_ref().map(|p| p.id.clone()) else { return };
        // (somebody else's game: its own team posts it, and the page offers nothing to press)
        if self.theirs().is_some() {
            return;
        }
        // (it would run for its cover)
        if self.waits_for_play() {
            self.error = Some(crate::i18n::tr(crate::savefile::WAITS));
            return;
        }
        self.save_script_text();
        self.save_prefs();
        self.post_said = None;
        self.unpost_asked = None;
        // (a game that was made here has no project yet: it gets one, and is posted from that)
        if self.file.as_ref().is_some_and(|f| f.local && !f.opened && f.assets.is_empty()) && self.signed_in() {
            return match self.to_post().stands(&self.client) {
                Ok(_) => self.move_up(),
                Err(why) => self.not_posted(project, why),
            };
        }
        let stands = if self.file_only() { Err(crate::savefile::NO_PROJECT.to_string()) } else { self.to_post().stands(&self.client).map(|_| ()) };
        if let Err(why) = stands {
            return self.not_posted(project, why);
        }
        self.publishing = true;
        self.post_waits = Some(project);
        self.save();
    }

    /// The open game with what its maker says about it, as it is posted.
    fn to_post(&self) -> crate::exporting::Post {
        let project = self.work.project.clone();
        crate::exporting::Post {
            src: self.game_source(),
            assets: self.project.iter().flat_map(|p| &p.assets).map(|a| pxs_api::PlayAsset { id: a.id.clone(), name: pxs_export::assets::game_name(a), rev: a.rev.clone() }).collect(),
            id: self.prefs.posted.get(&project).cloned(),
            cover: self.cover.as_ref().filter(|c| c.chosen && c.project == project).and_then(|c| c.png.clone()),
            by: self.prefs.posted_by.clone(),
            about: String::new(),
            // (the yes holds for the rules as they are shown: their version goes along, never a plain "on")
            rules: self.post_rules.as_ref().map(|r| r.version).filter(|v| *v == self.post_yes).unwrap_or(0),
            project,
        }
    }

    fn not_posted(&mut self, project: String, why: String) {
        self.publishing = false;
        self.post_said = Some(Said { project, own: true, lines: vec![why], refused: true, down: false });
    }

    /// Every frame: once the game that is to be posted is saved, it goes. Where it is not (no network, a file changed
    /// elsewhere, a "Cancel"), nothing is posted; another game open since, and the post is forgotten.
    pub fn post_once_saved(&mut self) {
        if self.post_waits.is_none() || self.saving_now() {
            return;
        }
        let Some(project) = self.post_waits.take() else { return };
        if self.work.project != project {
            self.publishing = false;
        } else if self.to_save() {
            self.not_posted(project, "The game is not saved on pixelart.studio, and what is posted is what is saved there.".into());
        } else {
            let (client, post) = (self.client.clone(), self.to_post());
            self.jobs.spawn(move || Msg::Published { project, result: post.send(&client) });
        }
    }

    /// Reads the rules for posted games from the server, to show them as they are. Signed out nothing is asked.
    pub fn fetch_rules(&mut self) {
        if self.post_rules_busy || !self.signed_in() {
            return;
        }
        self.post_rules_busy = true;
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Rules(c.rules()));
    }

    /// Whether the maker said yes to the rules as they are shown now.
    pub fn rules_accepted(&self) -> bool {
        self.post_yes > 0 && self.post_rules.as_ref().is_some_and(|r| r.version == self.post_yes)
    }

    /// What the open game's idea card still lacks before the game can be posted: nothing where it is whole, every
    /// part where there is no card. A card that does not hold lacks nothing here: it is said in its own words
    /// (`idea_holds`).
    pub fn idea_lacks(&self) -> Vec<&'static str> {
        let def: Option<pxs_runtime::GameDef> = self.work.files.get("game.json").and_then(|b| serde_json::from_slice(b).ok());
        match def.map(|d| d.idea()) {
            Some(None) => pxs_runtime::Idea::default().missing(),
            Some(Some(Ok(idea))) => idea.missing(),
            _ => vec![],
        }
    }

    /// Whether the open game's idea card can be read as one (no card at all holds: it only lacks everything). The
    /// Share page says what is wrong with one that does not, and posts nothing until it is mended.
    pub fn idea_holds(&self) -> bool {
        let def: Option<pxs_runtime::GameDef> = self.work.files.get("game.json").and_then(|b| serde_json::from_slice(b).ok());
        !matches!(def.and_then(|d| d.idea()), Some(Err(_)))
    }

    /// Whether the open game has sound files.
    pub fn has_sounds(&self) -> bool {
        !self.sound_files().is_empty()
    }

    /// What stands in the way of posting the open game because of its sound files, in the Engine's words (English);
    /// none where it has none.
    pub fn sounds_in_the_way(&self) -> Option<String> {
        crate::exporting::sounds_said(self.sound_files().iter())
    }

    /// The open project's game on pixelart.studio, when it was posted from here.
    pub fn posted(&self) -> Option<String> {
        self.project.as_ref().and_then(|p| self.prefs.posted.get(&p.id)).cloned()
    }

    /// Its page there, as the server named it.
    pub fn posted_page(&self) -> Option<String> {
        let url = self.project.as_ref().and_then(|p| self.prefs.posted_url.get(&p.id))?;
        pxs_api::posting::page(url).map(String::from)
    }

    /// Says something in passing, in the language spoken: it goes by itself.
    pub fn say_once(&mut self, words: &str) {
        self.status = crate::i18n::tr(words);
        self.said = None;
    }

    /// Forgets what the server said about posted games: the rules as read, the yes to them, its answer to a post and
    /// what players told. (Somebody else may sign in, or another server be named.)
    pub fn forget_posting(&mut self) {
        self.post_rules = None;
        self.post_rules_error = None;
        self.post_yes = 0;
        self.post_said = None;
        (self.post_off, self.post_down, self.post_object) = (None, None, None);
        self.post_feedback = None;
        self.post_feedback_error = None;
        self.unpost_asked = None;
    }

    /// How a posted game stands there, as the server says.
    fn stands(&mut self, project: &str, g: &pxs_api::posting::Posted) {
        let of = |words: Option<String>| words.map(|w| (project.to_string(), w));
        (self.post_off, self.post_down, self.post_object) = (of(g.off_the_list()), of(g.down()), of(g.objection().map(String::from)));
    }

    /// A project's posted game is gone from pixelart.studio (`now`: taken down just now, else it was gone before):
    /// nothing of it is kept here either.
    fn unposted(&mut self, project: &str, now: bool) {
        self.prefs.posted.remove(project);
        self.prefs.posted_url.remove(project);
        self.save_prefs();
        self.post_said = None;
        (self.post_off, self.post_down, self.post_object) = (None, None, None);
        self.post_feedback_error = None;
        if self.post_feedback.as_ref().is_some_and(|(p, _)| p == project) {
            self.post_feedback = None;
        }
        self.status = crate::i18n::tr(if now { "The game was taken down from pixelart.studio." } else { "The game was gone from pixelart.studio already." });
    }

    /// Reads what players told the maker of the open project's posted game.
    pub fn fetch_feedback(&mut self) {
        let (Some(project), Some(game)) = (self.project.as_ref().map(|p| p.id.clone()), self.posted()) else { return };
        if self.post_feedback_busy {
            return;
        }
        self.post_feedback_busy = true;
        self.post_feedback_error = None;
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Feedback { project, stands: c.posted_game(&game).ok().flatten(), result: c.feedback(&game, None) });
    }

    /// The maker has read what players told about the open project's posted game (`text`: None), or reports one
    /// player's text to the operator (`text`: its id).
    pub fn feedback_done(&mut self, text: Option<String>) {
        let (Some(project), Some(game)) = (self.project.as_ref().map(|p| p.id.clone()), self.posted()) else { return };
        if self.post_feedback_busy {
            return;
        }
        self.post_feedback_busy = true;
        self.post_feedback_error = None;
        let c = self.client.clone();
        self.jobs.spawn(move || {
            let result = match &text {
                Some(t) => c.feedback_report(&game, t),
                None => c.feedback_seen(&game),
            };
            Msg::FeedbackDone { project, text, result }
        });
    }

    /// Takes the open project's posted game down: it is gone for good there, with what players told.
    pub fn unpost(&mut self) {
        let (Some(project), Some(game)) = (self.project.as_ref().map(|p| p.id.clone()), self.posted()) else { return };
        if self.unposting {
            return;
        }
        self.unposting = true;
        self.unpost_asked = None;
        let c = self.client.clone();
        self.jobs.spawn(move || Msg::Unposted { project, result: c.unpost(&game) });
    }

    // --- what comes back

    pub fn take(&mut self, ctx: &egui::Context) {
        for m in self.jobs.poll() {
            self.on(ctx, m);
        }
        self.meet_the_ai();
        self.look_again(ctx);
        self.plugins_page(ctx);
        self.keep_file(ctx);
        self.leave_once_saved();
        self.post_once_saved();
        self.answer_mcp();
    }

    fn on(&mut self, ctx: &egui::Context, m: Msg) {
        match m {
            Msg::Linked(crate::link::Wanted::File(path)) => {
                self.wait_for_links();
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.open_file(path);
            }
            Msg::FileSaved { path, result } => self.file_saved(path, result),
            Msg::Files(seen) => self.files_seen(seen),
            Msg::Picked { save, path, none_here } => self.picked(save, path, none_here),
            Msg::Linked(crate::link::Wanted::Project(id)) => {
                self.wait_for_links();
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                // (a page of the web can send this at any time: the project that is open stays as it is)
                if self.project.is_some() && !self.file_only() && self.work.project == id {
                    self.view = View::Play;
                    self.look();
                } else {
                    self.go(crate::leaving::Way::Linked(id));
                }
            }
            // (a browser opens web pages only here, whatever address the answer names)
            Msg::ConnectStarted(Ok(c)) if pxs_api::posting::page(&c.verify_url).is_none() => {
                self.error = Some(crate::i18n::tr("The server named an address for the sign-in that is no web page, so it was not opened. Try again later, or paste a key."));
            }
            Msg::ConnectStarted(Ok(c)) => {
                crate::bridge::web(&c.verify_url);
                self.signin = Some(c);
                self.poll_signin();
            }
            Msg::ConnectStarted(Err(e)) => self.error = Some(e),
            Msg::Approved(Ok(Some(c))) => self.use_key(c.key),
            Msg::Approved(Ok(None)) => self.poll_signin(),
            Msg::Approved(Err(e)) => {
                self.signin = None;
                self.error = Some(e);
            }
            Msg::Me(Ok(me)) => self.me = Some(me),
            Msg::Me(Err(e)) => {
                if self.me.is_none() {
                    self.error = Some(e);
                }
            }
            Msg::Projects(at, Ok(p)) => self.take_projects(at, p),
            Msg::Projects(_, Err(e)) => {
                self.error = Some(e);
                // (no list: a save file that waited for it opens as it is)
                self.open_waiting();
            }
            Msg::Project(at, Ok(p)) => self.take_project(at, p),
            Msg::Project(_, Err(e)) => {
                // (one that is shown already is looked at again soon: no need to say anything)
                if self.project.is_none() {
                    self.error = Some(e);
                }
            }
            Msg::Changed(Ok(())) => {
                self.fetch_project();
                self.fetch_projects();
            }
            Msg::Changed(Err(e)) => self.error = Some(e),
            Msg::Looked { at, project, projects, detail } => {
                self.looking = false;
                self.looked = std::time::Instant::now();
                // (neither in the list nor to be had: it was deleted, or its owner took this person off it)
                let gone = detail.is_err() && projects.as_ref().is_ok_and(|l| !l.projects.iter().any(|p| p.id == project));
                if let Ok(p) = projects {
                    self.take_projects(at, p);
                }
                if let Ok(p) = detail {
                    self.take_project(at, p);
                }
                if gone {
                    self.gone(&project);
                } else {
                    self.look_at_files();
                }
            }
            Msg::Renamed { project, was, tried, result } => {
                self.renaming -= 1;
                self.names_at = self.number();
                // (another name given meanwhile stands)
                let now = self.projects.iter().find(|p| p.id == project).map(|p| p.name.clone());
                match result {
                    Ok(row) => {
                        if now.is_none_or(|n| n == tried) {
                            self.show_name(&project, &row.name);
                        }
                        // (game.json follows into the cloud at once, unless the maker has something of their own to save)
                        let ours = self.work.files.get("game.json").and_then(|d| crate::builds::by_hand(d)).is_some_and(|d| Some(d) == crate::builds::by_hand(&self.work.cloud_game));
                        if ours && self.work.project == project && self.work.dirty.iter().eq(["game.json"]) {
                            self.save_written();
                        }
                    }
                    Err(e) => {
                        if now.is_none_or(|n| n == tried) {
                            self.show_name(&project, &was);
                        }
                        self.error = Some(e);
                    }
                }
            }
            Msg::Moved { from, files, result } => self.moved_up(from, files, result),
            Msg::Wall(read) => self.wall_read(read),
            Msg::Ours(came) => self.ours_came(came),
            Msg::Taken(r) => self.taken_along(r),
            Msg::Itch { n, news } => self.itch_news(n, news),
            Msg::Versions { game, all } => self.versions_seen(game, all),
            Msg::Kept { game, print, failed, all } => self.version_kept(game, print, failed, all),
            Msg::Sheet { asset, anim, rev, result } => {
                if !self.arrived(&asset, &anim, &rev, result.is_ok()) {
                    return;
                }
                let (png, json) = match result {
                    Ok(r) => r,
                    Err(e) => return self.console.push(format!("{asset}: {e}")),
                };
                let key = tex_key(&asset, &anim);
                if let Some(t) = texture(ctx, &key, &png, Some(&json)) {
                    self.tex.insert(key, t);
                }
                self.sheets.insert((asset, anim), (png, json));
            }
            Msg::Model { asset, rev, result } => {
                if !self.arrived(&asset, MODEL, &rev, result.is_ok()) {
                    return;
                }
                match result {
                    Ok(m) => {
                        self.models.insert(asset, m);
                    }
                    // (one that cannot be had is none, and the game draws that asset from its sheets, or the one before)
                    Err(e) => {
                        self.console.push(format!("{asset}: model: {e}"));
                        self.models.entry(asset).or_insert(None);
                    }
                }
                self.sync_game();
            }
            Msg::Library(Ok(l)) => self.library = l,
            Msg::Library(Err(e)) => self.console.push(format!("library: {e}")),
            Msg::Recipes(Ok(r)) => self.recipes = r,
            Msg::Recipes(Err(e)) => self.console.push(format!("recipes: {e}")),
            Msg::Picture { key, result: Ok(b) } => {
                if let Some(t) = texture(ctx, &key, &b, None) {
                    self.tex.insert(key, t);
                }
            }
            Msg::Picture { .. } => {}
            Msg::PlayLoaded { project, result } => {
                if project != self.work.project {
                    return;
                }
                match result {
                    Ok(l) => {
                        for (p, (d, h)) in l.files {
                            if let Some(h) = h {
                                self.work.server.insert(p.clone(), h);
                            }
                            self.work.files.insert(p, d);
                        }
                        self.work.loaded = true;
                        self.script_text.clear();
                        self.work.cloud_game = l.cloud_game;
                        self.unsent(l.unsent, l.last, l.clash);
                        self.adopt_name();
                        self.lay_file_over();
                        self.sync_game();
                        // (what was saved here and never sent: it asks nothing of its own while a game opens)
                        if std::mem::take(&mut self.work.with.send) {
                            self.save_by_itself();
                        }
                        if std::env::var("PXS_AUTOPLAY").is_ok() {
                            self.autoplay = true;
                        }
                    }
                    Err(e) => {
                        self.work.loaded = true;
                        self.console.push(format!("cloud save: {e}"));
                        self.lay_file_over();
                        self.sync_game();
                    }
                }
            }
            Msg::Newer { project, result } => self.files_looked_at(project, result),
            Msg::Saved { project, saved, deleted, failed, theirs } => {
                // (the answer for the game open before this one changes nothing of this one)
                let here = project == self.work.project;
                let pressed = self.work.with.pressed;
                if here {
                    self.work.saving = false;
                    // (game.json was saved with a name of the maker's: the server gives it to the project)
                    if saved.iter().any(|(p, _)| p == "game.json") && self.name_in_game().is_some_and(|n| n != self.work.named) {
                        self.work.settle = true;
                        self.names_at = self.number();
                        self.fetch_projects();
                        self.fetch_project();
                    }
                    for p in deleted {
                        self.work.delete.remove(&p);
                        self.work.server.remove(&p);
                    }
                    for (p, h) in saved {
                        // (what reached the cloud counts, also when a later file failed; changed again while it was on
                        // its way, a file is still to save)
                        if self.work.files.get(&p).is_some_and(|d| pxs_api::store::sha256_hex(d) == h) {
                            self.work.dirty.remove(&p);
                            if p == "game.json" {
                                self.work.cloud_game = self.work.files[&p].clone();
                            }
                        }
                        self.work.with.last.remove(&p);
                        self.work.server.insert(p, h);
                    }
                    self.refused_files(theirs);
                    self.note_was();
                    self.work.with.pressed &= self.work.again && failed.is_none();
                }
                match failed {
                    Some(e) => {
                        if here {
                            self.work.again = false;
                        }
                        self.error = Some(e);
                    }
                    None => {
                        // (what saves itself is not talked about; a save the maker pressed is)
                        if here && pressed && self.work.with.clash.is_empty() {
                            self.status = crate::i18n::tr("Saved.");
                        }
                        if here && std::mem::take(&mut self.work.again) {
                            self.save_written();
                        } else if here {
                            self.look_at_files(); // (what somebody else saved meanwhile)
                            self.share_cover();
                        }
                    }
                }
            }
            Msg::Plugins(news) => self.on_plugins(news),
            Msg::Preview(made) => self.preview_made(*made),
            Msg::Cover { project, png } => {
                if let Some(c) = self.cover.as_mut().filter(|c| c.project == project && c.busy) {
                    c.blank = png.as_deref().is_none_or(crate::exporting::blank);
                    (c.png, c.tex, c.busy) = (png, None, false);
                }
            }
            Msg::Published { project, result } => {
                self.publishing = false;
                match result {
                    Ok(g) => {
                        self.stands(&project, &g);
                        self.share_again = false;
                        match g.down() {
                            // (the operator took this game down: the server keeps the new version, and the game
                            // stays down until the operator puts it back. The page says so, with the operator's
                            // words for why, and does not say the game is on pixelart.studio)
                            Some(why) => {
                                self.status.clear();
                                // (that it is down, and why, stands on the page: `post_down`)
                                let _ = why;
                                let lines = vec!["Your new version is kept there. Nobody sees the game until pixelart.studio puts it back.".to_string()];
                                self.post_said = Some(Said { project: project.clone(), lines, refused: true, down: true, own: true });
                            }
                            None => {
                                self.status = crate::i18n::tr(&format!("{} is on pixelart.studio.", g.title));
                                // (what the server says of the game it took: of its idea card, of known games near it)
                                let lines = g.notes();
                                self.post_said = (!lines.is_empty()).then(|| Said { project: project.clone(), lines, refused: false, down: false, own: false });
                            }
                        }
                        // (its page is where the server says it is: the app builds no address of its own)
                        match g.page() {
                            Some(url) => self.prefs.posted_url.insert(project.clone(), url.to_string()),
                            None => self.prefs.posted_url.remove(&project),
                        };
                        // (no name was given: the game carries the account's, and the page shows which that is)
                        if self.prefs.posted_by.trim().is_empty() {
                            self.prefs.posted_by = g.by.trim().to_string();
                        }
                        self.prefs.posted.insert(project, g.id);
                        self.save_prefs();
                    }
                    Err(e) => {
                        // (the rules changed since they were read: they are read again, and the yes is asked anew)
                        if e.kind == "rules" {
                            self.post_yes = 0;
                            self.fetch_rules();
                        }
                        self.post_said = Some(Said { project, own: !e.said, lines: vec![e.words], refused: true, down: false });
                    }
                }
            }
            Msg::Rules(r) => {
                self.post_rules_busy = false;
                match r {
                    Ok(r) => {
                        // (a yes to another version is none to this one)
                        if self.post_yes != r.version {
                            self.post_yes = 0;
                        }
                        self.post_rules = Some(r);
                        self.post_rules_error = None;
                    }
                    Err(e) => {
                        self.post_rules = None;
                        self.post_yes = 0;
                        self.post_rules_error = Some(e);
                    }
                }
            }
            Msg::Feedback { project, stands, result } => {
                self.post_feedback_busy = false;
                if let Some(g) = stands {
                    self.stands(&project, &g);
                }
                match result {
                    Ok(f) => {
                        if let Some(url) = pxs_api::posting::page(&f.game.url) {
                            self.prefs.posted_url.insert(project.clone(), url.to_string());
                        }
                        self.post_feedback = Some((project, f));
                    }
                    Err(e) => self.post_feedback_error = Some(e),
                }
            }
            Msg::FeedbackDone { project, text, result } => {
                self.post_feedback_busy = false;
                match result {
                    // (what the server now holds is said here without asking it again)
                    Ok(()) => {
                        if let Some((_, f)) = self.post_feedback.as_mut().filter(|(p, _)| *p == project) {
                            match text {
                                Some(id) => f.items.iter_mut().filter(|t| t.id == id).for_each(|t| t.reported = true),
                                None => {
                                    f.counts.unread = 0;
                                    f.items.iter_mut().for_each(|t| t.unread = false);
                                }
                            }
                        }
                    }
                    Err(e) => self.post_feedback_error = Some(e),
                }
            }
            Msg::Unposted { project, result } => {
                self.unposting = false;
                match result {
                    // (gone, or gone before: nothing of it is kept here either)
                    Ok(()) => self.unposted(&project, true),
                    Err(e) if e.kind == "missing" => self.unposted(&project, false),
                    // (the server's words as it said them; the Engine's own in the chosen language)
                    Err(e) => self.error = Some(if e.said { e.words } else { crate::i18n::tr(&e.words) }),
                }
            }
            Msg::Exported(r) => {
                self.exporting = false;
                match r {
                    Ok(log) => self.export_log = log,
                    Err(e) => self.export_log = vec![format!("The export stopped: {e}")],
                }
            }
        }
    }
}

/// Whether the cache keeps this drawing of an asset (one drawn anew meanwhile is not written over by the old).
fn current(ca: &Cache, base: &str, rev: &str) -> bool {
    rev.starts_with('#') || ca.get(&format!("{base}/rev")).is_some_and(|r| r == rev.as_bytes())
}

fn hex32(h: &str) -> Option<[u8; 32]> {
    if h.len() != 64 {
        return None;
    }
    let mut k = [0u8; 32];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(k)
}

/// A PNG on the GPU; with sheet JSON, it knows its frames.
pub fn texture(ctx: &egui::Context, name: &str, png: &[u8], json: Option<&[u8]>) -> Option<Tex> {
    let (handle, size) = upload(ctx, name, png)?;
    Some(framed(handle, size, json))
}

/// A PNG on the GPU, and its size in its own pixels.
pub fn upload(ctx: &egui::Context, name: &str, png: &[u8]) -> Option<(egui::TextureHandle, [u32; 2])> {
    let img = pxs_runtime::sheet::Image::from_png(png).ok()?;
    // (a sheet wider or higher than the graphics card takes is shown at a whole fraction of its pixels: the editor
    // only previews it; `size` and `cell` stay in the sheet's own pixels, so every place in it is found the same)
    let most = ctx.input(|i| i.max_texture_side).max(256) as u32;
    let k = img.w.max(img.h).div_ceil(most).max(1);
    let ci = if k == 1 {
        egui::ColorImage::from_rgba_unmultiplied([img.w as usize, img.h as usize], &img.rgba)
    } else {
        let (w, h) = (img.w / k, img.h / k);
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let i = (((y * k) * img.w + x * k) * 4) as usize;
                px.extend_from_slice(&img.rgba[i..i + 4]);
            }
        }
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px)
    };
    Some((ctx.load_texture(name, ci, egui::TextureOptions::NEAREST), [img.w, img.h]))
}

/// A picture on the GPU with the frames its sheet JSON tells of.
pub fn framed(handle: egui::TextureHandle, [w, h]: [u32; 2], json: Option<&[u8]>) -> Tex {
    let meta: Option<pxs_runtime::sheet::SheetMeta> = json.and_then(|j| serde_json::from_slice(j).ok());
    let (cell, frames, fps) = match meta {
        Some(m) if m.cell[0] > 0 && m.cell[1] > 0 => (m.cell, m.frames.clamp(1, (w / m.cell[0]).max(1)), m.fps.max(1) as f32),
        _ => ([w, h], 1, 1.0),
    };
    Tex { handle, size: [w, h], cell, frames, fps }
}

#[cfg(test)]
impl Editor {
    /// Lets every timer of the app tick at once: what waits for half a minute, for a rest or for a moment is due.
    pub(crate) fn age(&mut self) {
        let long = std::time::Duration::from_secs(3600);
        let then = std::time::Instant::now().checked_sub(long).expect("the clock is older than an hour");
        self.looked = then;
        for t in self.pictures.values_mut().chain(self.failed.values_mut()) {
            *t = then;
        }
        self.plugins.age(then);
    }
}
