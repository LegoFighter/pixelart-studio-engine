use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Team {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub credits: i64,
}

/// What the server says of its offer. (Its answer has more fields than these; the app reads no others.)
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Features {
    /// Nothing is sold: the Engine needs no plan and no credits.
    #[serde(default)]
    pub free: bool,
    #[serde(default)]
    pub engine_open: bool,
    /// A game that is new on the site is said on its Discord server too, with its maker's name: who posts reads it before.
    #[serde(default)]
    pub on_discord: bool,
}

/// The team's cloud storage: what is used of what the plan and add-ons give.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Storage {
    #[serde(default)]
    pub used: u64,
    #[serde(default)]
    pub quota: u64,
    #[serde(default)]
    pub projects_used: u32,
    #[serde(default)]
    pub projects_max: u32,
    #[serde(default)]
    pub per_project_max: u64,
    #[serde(default)]
    pub warn: bool,
    #[serde(default)]
    pub addons: u32,
    #[serde(default)]
    pub addons_max: u32,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub read_only_until: Option<String>,
}

/// `GET /api/app/me`
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Me {
    #[serde(default)]
    pub storage: Storage,
    #[serde(default)]
    pub team: Team,
    #[serde(default)]
    pub features: Features,
}

/// One of our own games, to look at (`GET /api/app/ours`).
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct OurGame {
    pub id: String,
    pub name: String,
    /// what one does in it, in one sentence
    #[serde(default)]
    pub line: String,
    /// another word, another game file
    #[serde(default)]
    pub version: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub assets: usize,
    /// "game": an engine project (a game that takes its assets from packages); otherwise a project of assets
    #[serde(default)]
    pub kind: String,
    /// a game's own package, where what it asks for is built; it is listed under the game, not on its own
    #[serde(default)]
    pub shared: String,
    /// "collaborator": somebody else's project, shared with this person alone (empty: the team's own)
    #[serde(default)]
    pub role: String,
    /// whose it is then: the name they gave (empty: none)
    #[serde(default)]
    pub owner: String,
    /// a word for the game's picture in the account: another picture, another word (empty: there is none)
    #[serde(default)]
    pub cover: String,
}

/// The role on a project that belongs to somebody else's team (`crates/pxs-editor/src/together.rs`).
pub const COLLABORATOR: &str = "collaborator";

impl ProjectRow {
    /// Whether it is somebody else's: posting, its packages and its name on the bill stay with their team.
    pub fn is_theirs(&self) -> bool {
        self.role == COLLABORATOR
    }

    pub fn is_game(&self) -> bool {
        self.kind == "game"
    }
}

/// A package of a game: a project of assets it takes its pictures from.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct PackageRow {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub assets: usize,
    #[serde(default)]
    pub shared: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Projects {
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub credits: i64,
    #[serde(default)]
    pub projects: Vec<ProjectRow>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct AssetRow {
    pub id: String,
    #[serde(default)]
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub cell: [u32; 2],
    #[serde(default)]
    pub sides: u32,
    #[serde(default)]
    pub frames: u32,
    #[serde(default)]
    pub moves: Vec<String>,
    /// in a game: the package (project of assets) that holds it
    #[serde(default)]
    pub package: String,
    /// it has a compiled model (`Client::model`), which the game draws instead of its sheets
    #[serde(default)]
    pub model: bool,
    /// changes when the asset would be drawn differently (empty: a server that does not say)
    #[serde(default)]
    pub rev: String,
    /// who changed it last, by the name they gave, and when ("2026-12-24 01:00 UTC"); `mine`: it was this person
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub mine: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct ProjectDetail {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub packages: Vec<PackageRow>,
    #[serde(default)]
    pub credits: i64,
    #[serde(default)]
    pub assets: Vec<AssetRow>,
    /// as in `ProjectRow`
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub owner: String,
}

impl ProjectDetail {
    pub fn is_theirs(&self) -> bool {
        self.role == COLLABORATOR
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct LibraryItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub picture_url: String,
    #[serde(default)]
    pub w: u32,
    #[serde(default)]
    pub h: u32,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Recipe {
    pub name: String,
    #[serde(default)]
    pub picture_url: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub about: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
pub struct PlayFile {
    pub path: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
    /// who changed it last, by the name they gave, and when; `mine`: it was this person
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub mine: bool,
}

/// An asset of a game in its state; `rev`: which drawing of it the server has (`AssetRow::rev`).
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayAsset {
    pub id: String,
    /// the name the game knows it by (`AssetRow::slug`)
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub rev: String,
}

/// `GET /api/projects/<p>/play`: what a post of the game would be made of, and the hash over all of it.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
pub struct PlayState {
    #[serde(default)]
    pub files: Vec<PlayFile>,
    /// empty: a server that does not say
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub assets: Vec<PlayAsset>,
}

/// Whether a file of a game, by its name inside the game's folder, is a sound file: anything under sounds/, and any
/// .wav, .ogg or .mp3. pixelart.studio takes none, neither in a posted game nor in a project's cloud save, since nobody
/// there could tell whose recording it is: they stay on the maker's computer, and a posted game makes its sounds in code.
pub fn is_sound(file: &str) -> bool {
    let low = file.to_ascii_lowercase();
    low.starts_with("sounds/") || [".wav", ".ogg", ".mp3"].iter().any(|e| low.ends_with(e))
}

/// `POST /api/app/connect`
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Connect {
    pub code: String,
    pub verify_url: String,
    pub poll_token: String,
    #[serde(default = "five")]
    pub interval: u64,
    #[serde(default)]
    pub expires_in: u64,
}

fn five() -> u64 {
    5
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Connected {
    pub key: String,
    #[serde(default)]
    pub team: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_server_says_of_its_offer() {
        // (the answer of GET /api/app/me)
        let me: Me = serde_json::from_str(
            r#"{"team":{"name":"T","credits":0},"licences":{"own_ai":true,"held":[],"own_ai_forever":false},
                "features":{"transcribe":false,"own_model_fee_per_10_assets":0,"tiers":[],"qualities":[],"default_quality":"own","free":true,"engine_open":true}}"#,
        )
        .unwrap();
        assert!(me.features.free && me.features.engine_open);
        // (what it says beyond that is not the app's to read)
        let f: Features = serde_json::from_str(r#"{"tiers":[],"qualities":[{"key":"x","name":"X","note":"beta"}],"default_quality":"x"}"#).unwrap();
        assert!(!f.free);
    }
}
