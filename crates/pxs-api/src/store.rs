//! Plugin manifests, and the catalogue of plugins as the server hands it out.
//!
//! A plugin comes from one of two places. From the catalogue: the registry (the folder `plugins/` of this
//! repository, where a plugin arrives by pull request and is checked, `pxs_export::registry`) is what the server
//! serves, sorted into categories; the app asks for one category's page, one plugin's entry and one plugin's file,
//! never for a list of everything. Or from a folder on this machine, loaded by hand by somebody who writes a plugin.
//! `plugins/MANIFEST.md` describes every field for authors.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Setting {
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// a value as somebody would type it: the field's hint, and what the registry's check runs the plugin with
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Permissions {
    #[serde(default)]
    pub exec: Vec<String>,
    #[serde(default)]
    pub env: Vec<String>,
}

impl Permissions {
    /// What `self` may do that `old` could not: the programs and the environment that are new.
    pub fn more_than(&self, old: &Permissions) -> Permissions {
        let new = |now: &[String], was: &[String]| now.iter().filter(|x| !was.contains(x)).cloned().collect();
        Permissions { exec: new(&self.exec, &old.exec), env: new(&self.env, &old.env) }
    }

    pub fn is_empty(&self) -> bool {
        self.exec.is_empty() && self.env.is_empty()
    }
}

/// A plugin's manifest: as its author wrote it (`manifest.json` in the registry), as the catalogue lists it (with
/// `sha256`, `ours` and `withdrawn`), and as the app keeps it beside the installed code (`plugin.json`). Every field
/// but the first three may be missing: a manifest written for an earlier Engine still loads.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub about: String,
    /// who wrote it, as a name to show (never a mail address)
    #[serde(default)]
    pub author: String,
    /// the licence of the plugin's own code
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub homepage: String,
    /// its one category in the catalogue (`plugins/CATEGORIES.json`)
    #[serde(default)]
    pub category: String,
    /// the oldest Engine it runs with, as MAJOR.MINOR.PATCH ("": any)
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub settings: Vec<Setting>,
    #[serde(default = "entry")]
    pub entry: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub stub: bool,
    #[serde(default)]
    pub price_credits: i64,
    /// written by pixelart.studio: said by the catalogue (`plugins/OURS`), never by a plugin's own manifest
    #[serde(default)]
    pub ours: bool,
    /// why the catalogue withdrew it ("": it did not)
    #[serde(default)]
    pub withdrawn: String,
    /// the folder on this machine it was loaded from by hand ("": it came from the catalogue). Nobody tested such a
    /// plugin, and the catalogue never updates it.
    #[serde(default)]
    pub folder: String,
}

fn entry() -> String {
    "plugin.lua".into()
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// A version as three numbers: "1.2.3", and the Engine's own "0.1.0-alpha" (what follows a dash does not count).
pub fn version(v: &str) -> Option<[u32; 3]> {
    let core = v.split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.');
    let mut out = [0u32; 3];
    for n in &mut out {
        let p = parts.next()?;
        if p.is_empty() || p.len() > 6 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = p.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// Whether `a` is a later version than `b`. One that does not read as a version is never later.
pub fn newer(a: &str, b: &str) -> bool {
    match (version(a), version(b)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

impl Manifest {
    /// Whether the plugin's code is what the store says it is.
    pub fn verify(&self, code: &[u8]) -> Result<(), String> {
        let got = sha256_hex(code);
        if self.sha256.is_empty() || !got.eq_ignore_ascii_case(&self.sha256) {
            return Err(format!("{}: the downloaded plugin does not match the store's hash", self.id));
        }
        Ok(())
    }

    /// Whether it was loaded from a folder by hand.
    pub fn from_folder(&self) -> bool {
        !self.folder.is_empty()
    }

    /// Whether this Engine is new enough for it.
    pub fn runs_on(&self, engine: &str) -> bool {
        self.engine.is_empty() || !newer(&self.engine, engine)
    }
}

/// A category of the catalogue: every plugin has exactly one.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Category {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// how many plugins it holds, as the server counts them
    #[serde(default)]
    pub count: u32,
}

/// A plugin as a category's page or a search lists it: enough to choose by, not its manifest.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub ours: bool,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub stub: bool,
}

/// One page of a category or of a search.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Page {
    #[serde(default)]
    pub plugins: Vec<Summary>,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub pages: u32,
    #[serde(default)]
    pub total: u32,
}

/// What the catalogue says of a plugin that is installed here: its newest version and what that may do, that it was
/// withdrawn and why, or that it does not know it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Latest {
    pub id: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub withdrawn: String,
    #[serde(default)]
    pub unknown: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    // A manifest as the Engine wrote and read it before the registry (what the two first plugins have, and what an
    // app of that time kept as plugin.json) still loads; what it does not say is empty.
    #[test]
    fn a_manifest_from_before_the_registry_still_loads() {
        let old = br#"{"id":"itch-butler","name":"itch.io upload","version":"1.0.0","kind":"publish","about":"Uploads.","targets":["web"],
            "permissions":{"exec":["butler"],"env":["BUTLER_API_KEY"]},"settings":[{"key":"target","label":"Project","required":true,"default":null,"secret":false}],
            "entry":"plugin.lua","sha256":"ab","private":false,"stub":false,"price_credits":0}"#;
        let m: Manifest = serde_json::from_slice(old).unwrap();
        assert_eq!((m.id.as_str(), m.entry.as_str(), m.permissions.exec.len(), m.settings[0].required), ("itch-butler", "plugin.lua", 1, true));
        assert!(m.author.is_empty() && m.licence.is_empty() && m.category.is_empty() && !m.ours && m.withdrawn.is_empty() && !m.from_folder());
        assert!(m.runs_on("0.1.0-alpha"));
        // (the least a manifest ever was)
        let least: Manifest = serde_json::from_slice(br#"{"id":"x","name":"X","version":"1.0.0"}"#).unwrap();
        assert_eq!(least.entry, "plugin.lua");
        // (and what the app writes now reads back the same)
        let now = Manifest { author: "Ann".into(), licence: "MIT".into(), category: "stores".into(), ours: true, ..m.clone() };
        assert_eq!(serde_json::from_slice::<Manifest>(&serde_json::to_vec(&now).unwrap()).unwrap(), now);
    }

    #[test]
    fn versions_compare_by_their_numbers() {
        assert_eq!(version("1.2.3"), Some([1, 2, 3]));
        assert_eq!(version("0.1.0-alpha"), Some([0, 1, 0]));
        for bad in ["1.2", "1.2.3.4", "v1.2.3", "1.x.3", "", "1..3", "1.2.3456789"] {
            assert_eq!(version(bad), None, "{bad}");
        }
        assert!(newer("1.10.0", "1.9.9") && newer("2.0.0", "1.99.99") && !newer("1.0.0", "1.0.0") && !newer("1.0.0", "1.0.1"));
        assert!(!newer("soon", "1.0.0") && !newer("1.0.0", "soon"));
        let m = Manifest { engine: "0.2.0".into(), ..Default::default() };
        assert!(!m.runs_on("0.1.0-alpha") && m.runs_on("0.2.0-alpha") && m.runs_on("1.0.0"));
    }

    #[test]
    fn what_a_new_version_may_do_beyond_the_old() {
        let old = Permissions { exec: vec!["butler".into()], env: vec!["A".into()] };
        let new = Permissions { exec: vec!["butler".into(), "zip".into()], env: vec![] };
        assert_eq!(new.more_than(&old), Permissions { exec: vec!["zip".into()], env: vec![] });
        assert!(old.more_than(&old).is_empty() && !old.more_than(&Permissions::default()).is_empty());
    }
}
