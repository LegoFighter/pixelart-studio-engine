//! The HTTP client. Every call carries the team key; every answer that is not 2xx becomes an ApiError with the
//! server's own words.
//!
//! While nobody is signed in there is no key, and then nothing is sent: every call but the two of the sign-in itself
//! goes through `Client::auth`, which refuses without a key before anything leaves the machine.

use crate::types::*;
use serde::de::DeserializeOwned;
use std::time::Duration;
use ureq::http::Uri;
use ureq::Agent;

#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
    /// the server said this itself; otherwise it comes from the way there (no connection, a gateway's page)
    pub said: bool,
}

/// What `play_put` says it read of a file that was not there.
pub const NEW: &str = "new";

/// What the client says of a sound file nobody may send.
pub const NO_SOUNDS: &str = "Sound files stay on this computer: pixelart.studio takes none.";

impl ApiError {
    fn local(message: String) -> ApiError {
        ApiError { status: 0, message, said: false }
    }

    /// What a status and a body make of a refusal: the server's own words where it gave some (`error`).
    fn of(status: u16, body: &[u8]) -> ApiError {
        let v = serde_json::from_slice::<serde_json::Value>(body).ok();
        let words = v.as_ref().and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from));
        let said = words.is_some();
        let message = words.unwrap_or_else(|| String::from_utf8_lossy(body).trim().chars().take(300).collect());
        ApiError { status, message, said }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.status == 0 { write!(f, "{}", self.message) } else { write!(f, "{} ({})", self.message, self.status) }
    }
}

impl std::error::Error for ApiError {}

pub type Result<T> = std::result::Result<T, ApiError>;

/// What a call answers while nobody is signed in: it was not sent.
pub const SIGNED_OUT: &str = "Nobody is signed in: nothing was asked of pixelart.studio.";

fn net(e: ureq::Error) -> ApiError {
    ApiError::local(format!("pixelart.studio cannot be reached: {e}"))
}

#[derive(Clone)]
pub struct Client {
    pub base: String,
    pub key: Option<String>,
    pub(crate) agent: Agent,
}

/// Where an address leads: scheme, host and port, in one spelling.
fn origin(u: &Uri) -> Option<(String, String, u16)> {
    let scheme = u.scheme_str()?.to_ascii_lowercase();
    let port = u.port_u16().or(match scheme.as_str() {
        "https" => Some(443),
        "http" => Some(80),
        _ => None,
    })?;
    Some((scheme, u.host()?.to_ascii_lowercase(), port))
}

/// Percent-encodes a path segment.
pub fn seg(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl Client {
    pub fn new(base: &str, key: Option<String>) -> Client {
        let agent: Agent = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(120)))
            .http_status_as_error(false)
            .user_agent(format!("pixelart-studio-engine/{}", crate::VERSION))
            .build()
            .into();
        Client { base: base.trim_end_matches('/').to_string(), key, agent }
    }

    /// A path on the server the app is signed in at; a whole address (an answer names one, for a picture) as it is. A
    /// path without its slash gets one: it must not run into the host's name.
    pub(crate) fn url(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            return path.to_string();
        }
        format!("{}{}{path}", self.base, if path.starts_with('/') { "" } else { "/" })
    }

    /// Whether an address is the server the app is signed in at: the same scheme, host and port.
    fn at_home(&self, to: &Uri) -> bool {
        origin(to).is_some_and(|o| self.base.parse::<Uri>().ok().as_ref().and_then(origin) == Some(o))
    }

    /// The request with the team key on it: only on its way to the server the app is signed in at. An address on
    /// another host (whatever answer named it) is asked without the key. Without a key it is not sent at all: nobody is signed in, and a signed-out
    /// app asks the server nothing (only `connect_start` and `connect_poll`, the sign-in a person pressed, go without).
    pub(crate) fn auth<B>(&self, r: ureq::RequestBuilder<B>) -> Result<ureq::RequestBuilder<B>> {
        match &self.key {
            Some(k) if r.uri_ref().is_some_and(|to| self.at_home(to)) => Ok(r.header("Authorization", &format!("Bearer {k}"))),
            Some(_) => Ok(r),
            None => Err(ApiError::local(SIGNED_OUT.into())),
        }
    }

    /// The same refusal for the one call that needs no key on it (the rules for posted games, which are public): it
    /// is not sent either while nobody is signed in.
    pub(crate) fn signed_in(&self) -> Result<()> {
        match &self.key {
            Some(_) => Ok(()),
            None => Err(ApiError::local(SIGNED_OUT.into())),
        }
    }

    fn answer(mut res: ureq::http::Response<ureq::Body>) -> Result<(u16, Vec<u8>)> {
        let status = res.status().as_u16();
        let body = res.body_mut().with_config().limit(64 << 20).read_to_vec().map_err(net)?;
        if status >= 400 {
            return Err(ApiError::of(status, &body));
        }
        Ok((status, body))
    }

    fn json<T: DeserializeOwned>(body: &[u8]) -> Result<T> {
        serde_json::from_slice(body).map_err(|e| ApiError::local(format!("unexpected answer: {e}")))
    }

    pub fn get_bytes(&self, path: &str) -> Result<Vec<u8>> {
        let res = self.auth(self.agent.get(&self.url(path)))?.call().map_err(net)?;
        Ok(Self::answer(res)?.1)
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        Self::json(&self.get_bytes(path)?)
    }

    fn post_status<T: DeserializeOwned, B: serde::Serialize>(&self, path: &str, body: &B) -> Result<(u16, T)> {
        let res = self.auth(self.agent.post(&self.url(path)))?.send_json(body).map_err(net)?;
        let (s, b) = Self::answer(res)?;
        Ok((s, Self::json(&b)?))
    }

    pub fn post<T: DeserializeOwned, B: serde::Serialize>(&self, path: &str, body: &B) -> Result<T> {
        Ok(self.post_status(path, body)?.1)
    }

    pub fn put_json<T: DeserializeOwned, B: serde::Serialize>(&self, path: &str, body: &B) -> Result<T> {
        let res = self.auth(self.agent.put(&self.url(path)))?.send_json(body).map_err(net)?;
        Self::json(&Self::answer(res)?.1)
    }

    // --- sign-in

    // (the two calls that go without a key: the person pressed "Connect with pixelart.studio")

    pub fn connect_start(&self, device: &str) -> Result<Connect> {
        let res = self.agent.post(&self.url("/api/app/connect")).send_json(serde_json::json!({ "device": device })).map_err(net)?;
        Self::json(&Self::answer(res)?.1)
    }

    /// None while the person has not yet approved in the browser.
    pub fn connect_poll(&self, poll_token: &str) -> Result<Option<Connected>> {
        let res = self.agent.post(&self.url("/api/app/connect/poll")).send_json(serde_json::json!({ "poll_token": poll_token })).map_err(net)?;
        let (s, b) = Self::answer(res)?;
        if s == 202 {
            return Ok(None);
        }
        Ok(Some(Self::json(&b)?))
    }

    // --- account and projects

    pub fn me(&self) -> Result<Me> {
        self.get("/api/app/me")
    }

    pub fn projects(&self) -> Result<Projects> {
        self.get("/api/projects")
    }

    pub fn create_project(&self, name: &str) -> Result<ProjectRow> {
        self.post("/api/projects", &serde_json::json!({ "name": name }))
    }

    /// A new game (engine project) with its own package for new assets, taking assets from `packages` too.
    pub fn create_game(&self, name: &str, packages: &[String]) -> Result<ProjectRow> {
        self.post("/api/projects", &serde_json::json!({ "name": name, "kind": "game", "packages": packages }))
    }

    /// Sets which projects of assets a game takes its assets from (its own package always stays).
    pub fn set_packages(&self, game: &str, packages: &[String]) -> Result<ProjectDetail> {
        self.put_json(&format!("/api/projects/{}/packages", seg(game)), &serde_json::json!({ "packages": packages }))
    }

    /// Gives a project another name everywhere it stands (a game's own package follows); the name as the server keeps it.
    pub fn rename(&self, project: &str, name: &str) -> Result<ProjectRow> {
        self.post(&format!("/api/projects/{}/name", seg(project)), &serde_json::json!({ "name": name }))
    }

    pub fn project(&self, id: &str) -> Result<ProjectDetail> {
        self.get(&format!("/api/projects/{}", seg(id)))
    }

    /// An asset's sheet: the PNG and its JSON.
    pub fn sheet(&self, project: &str, asset: &str) -> Result<(Vec<u8>, Vec<u8>)> {
        let p = format!("/api/projects/{}/assets/{}", seg(project), seg(asset));
        Ok((self.get_bytes(&format!("{p}/sheet.png"))?, self.get_bytes(&format!("{p}/sheet.json"))?))
    }

    /// An asset as a compiled model (`.pxm`: numbers, no source), which the runtime draws from its math in the game's
    /// light and palette. None: it has none (only side-view models do; `AssetRow::model` says which).
    pub fn model(&self, project: &str, asset: &str) -> Result<Option<Vec<u8>>> {
        match self.get_bytes(&format!("/api/projects/{}/assets/{}/model.pxm", seg(project), seg(asset))) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.status == 404 => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// An extra movement of an asset.
    pub fn move_sheet(&self, project: &str, asset: &str, name: &str) -> Result<(Vec<u8>, Vec<u8>)> {
        let p = format!("/api/projects/{}/assets/{}/moves/{}", seg(project), seg(asset), seg(name));
        Ok((self.get_bytes(&format!("{p}.png"))?, self.get_bytes(&format!("{p}.json"))?))
    }

    // --- what one can pick

    pub fn library(&self) -> Result<Vec<LibraryItem>> {
        let v: serde_json::Value = self.get("/api/app/library")?;
        let list = v.get("library").or_else(|| v.get("items")).cloned().unwrap_or(v);
        serde_json::from_value(list).map_err(|e| ApiError::local(format!("unexpected answer: {e}")))
    }

    pub fn recipes(&self) -> Result<Vec<Recipe>> {
        let v: serde_json::Value = self.get("/api/app/recipes")?;
        let list = v.get("recipes").cloned().unwrap_or(v);
        serde_json::from_value(list).map_err(|e| ApiError::local(format!("unexpected answer: {e}")))
    }

    pub fn recipe_png(&self, name: &str) -> Result<Vec<u8>> {
        self.get_bytes(&format!("/api/app/recipes/{}.png", seg(name)))
    }

    // --- the game in the cloud save

    pub fn play_list(&self, project: &str) -> Result<Vec<PlayFile>> {
        Ok(self.play_state(project)?.files)
    }

    /// The saved files with the state of the project they are of: what a post names (posting.rs).
    pub fn play_state(&self, project: &str) -> Result<PlayState> {
        let v: serde_json::Value = self.get(&format!("/api/projects/{}/play", seg(project)))?;
        let v = if v.is_array() { serde_json::json!({ "files": v }) } else { v };
        serde_json::from_value(v).map_err(|e| ApiError::local(format!("unexpected answer: {e}")))
    }

    fn play_path(project: &str, file: &str) -> String {
        let parts: Vec<String> = file.split('/').map(seg).collect();
        format!("/api/projects/{}/play/{}", seg(project), parts.join("/"))
    }

    pub fn play_get(&self, project: &str, file: &str) -> Result<Vec<u8>> {
        self.get_bytes(&Self::play_path(project, file))
    }

    /// Saves a file; `was` is the hash the copy was taken at, or `NEW` for a file that is not there yet (409 when the
    /// server's file is not so any more; without it, when somebody else wrote it last). A sound file is never sent,
    /// whoever asks: pixelart.studio takes none.
    pub fn play_put(&self, project: &str, file: &str, data: &[u8], was: Option<&str>) -> Result<()> {
        if is_sound(file) {
            return Err(ApiError::local(NO_SOUNDS.into()));
        }
        let mut r = self.auth(self.agent.put(&self.url(&Self::play_path(project, file))))?;
        if let Some(h) = was {
            r = r.header("If-Match", h);
        }
        Self::answer(r.send(data).map_err(net)?)?;
        Ok(())
    }

    /// Our own games, to look at: open to everybody, so no key goes with it.
    pub fn ours(&self) -> Result<Vec<crate::OurGame>> {
        #[derive(serde::Deserialize)]
        struct List {
            games: Vec<crate::OurGame>,
        }
        Ok(Self::json::<List>(&Self::answer(self.agent.get(&self.url("/api/app/ours")).call().map_err(net)?)?.1)?.games)
    }

    /// `cover.png` or `game.pxge` of one of them.
    pub fn our_file(&self, id: &str, name: &str) -> Result<Vec<u8>> {
        Ok(Self::answer(self.agent.get(&self.url(&format!("/api/app/ours/{}/{name}", seg(id)))).call().map_err(net)?)?.1)
    }

    /// The picture that stands for a game, for everybody who works on it.
    pub fn cover(&self, project: &str) -> Result<Vec<u8>> {
        self.get_bytes(&format!("/api/projects/{}/cover", seg(project)))
    }

    /// Keeps a picture of a game in the account: `chosen` by its maker, else the moment its card names. The word the
    /// list of projects has for the game's picture from now on.
    pub fn set_cover(&self, project: &str, chosen: bool, png: &[u8]) -> Result<String> {
        let kind = if chosen { "chosen" } else { "game" };
        let r = self.auth(self.agent.put(&self.url(&format!("/api/projects/{}/cover?kind={kind}", seg(project)))))?;
        let v: serde_json::Value = Self::json(&Self::answer(r.send(png).map_err(net)?)?.1)?;
        Ok(v["cover"].as_str().unwrap_or_default().to_string())
    }

    /// Takes a file away; `was` as for `play_put`.
    pub fn play_delete(&self, project: &str, file: &str, was: Option<&str>) -> Result<()> {
        let mut r = self.auth(self.agent.delete(&self.url(&Self::play_path(project, file))))?;
        if let Some(h) = was {
            r = r.header("If-Match", h);
        }
        Self::answer(r.call().map_err(net)?)?;
        Ok(())
    }

    // --- the catalogue of plugins
    //
    // The app never asks for a list of everything: the categories with their counts, one category's page, a search's
    // page, one plugin's entry, one plugin's file, and what the catalogue says of the plugins installed here.

    fn listed<T: DeserializeOwned>(&self, path: &str, under: &str) -> Result<T> {
        let v: serde_json::Value = self.get(path)?;
        let part = v.get(under).cloned().unwrap_or(v);
        serde_json::from_value(part).map_err(|e| ApiError::local(format!("unexpected answer: {e}")))
    }

    /// The categories, each with the number of plugins in it.
    pub fn store_categories(&self) -> Result<Vec<crate::store::Category>> {
        self.listed("/api/app/store/categories", "categories")
    }

    /// One page of a category (pages count from 1).
    pub fn store_category(&self, id: &str, page: u32) -> Result<crate::store::Page> {
        self.get(&format!("/api/app/store/categories/{}?page={}", seg(id), page.max(1)))
    }

    /// One page of what a search over names and summaries finds.
    pub fn store_search(&self, words: &str, page: u32) -> Result<crate::store::Page> {
        self.get(&format!("/api/app/store/search?q={}&page={}", seg(words), page.max(1)))
    }

    /// One plugin's entry: its manifest as the catalogue lists it, with the hash of its code.
    pub fn store_plugin(&self, id: &str) -> Result<crate::store::Manifest> {
        self.listed(&format!("/api/app/store/plugins/{}", seg(id)), "plugin")
    }

    /// What the catalogue says of these installed plugins (id, version): only they are named, nothing else is listed.
    pub fn store_check(&self, installed: &[(String, String)]) -> Result<Vec<crate::store::Latest>> {
        let list: Vec<serde_json::Value> = installed.iter().map(|(id, version)| serde_json::json!({ "id": id, "version": version })).collect();
        let v: serde_json::Value = self.post("/api/app/store/check", &serde_json::json!({ "installed": list }))?;
        serde_json::from_value(v.get("plugins").cloned().unwrap_or_default()).map_err(|e| ApiError::local(format!("unexpected answer: {e}")))
    }

    pub fn store_file(&self, id: &str, file: &str) -> Result<Vec<u8>> {
        self.get_bytes(&format!("/api/app/store/{}/{}", seg(id), seg(file)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_keeps_the_servers_words() {
        let said = ApiError::of(422, br#"{"error":"That name cannot be had."}"#);
        assert!(said.said && said.message == "That name cannot be had." && said.status == 422);
        // (a gateway's page or no answer at all is nobody's sentence)
        for other in [ApiError::of(422, b"<html>Bad gateway</html>"), ApiError::of(410, b""), ApiError::local("no way".into()), ApiError::of(502, b"<html>")] {
            assert!(!other.said, "{other:?}");
        }
    }

    // The key goes to the server the app is signed in at (its scheme, host and port) and nowhere else, whatever
    // address an answer names: a picture on another host is fetched without it, and no path runs into the host's name.
    #[test]
    fn the_key_goes_only_where_the_app_is_signed_in() {
        use std::io::{Read, Write};
        let c = Client::new("https://pixelart.studio", Some("pxs_test".into()));
        let with_key = |c: &Client, path: &str| c.auth(c.agent.get(&c.url(path))).unwrap().headers_ref().is_some_and(|h| h.contains_key("Authorization"));
        for own in ["/api/app/me", "https://pixelart.studio/a.png", "https://PIXELART.studio:443/a.png", "a.png"] {
            assert!(with_key(&c, own), "{own}");
        }
        for other in [
            "https://other.example/a.png", "http://pixelart.studio/a.png", "https://pixelart.studio:8443/a.png", "https://pixelart.studio.other.example/a.png",
            "https://pixelart.studio@other.example/a.png", "https://a.pixelart.studio/a.png", "http://127.0.0.1/a.png",
        ] {
            assert!(!with_key(&c, other), "{other} would get the key");
        }
        assert_eq!(c.url("@other.example/a.png"), "https://pixelart.studio/@other.example/a.png");
        assert_eq!(c.url(".other.example/a.png"), "https://pixelart.studio/.other.example/a.png");
        // (over the wire, against two servers on this machine: another port is another server)
        let serve = || {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let at = l.local_addr().unwrap();
            let got = std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let (mut b, mut text) = ([0u8; 4096], String::new());
                while !text.contains("\r\n\r\n") {
                    let n = s.read(&mut b).unwrap();
                    text += &String::from_utf8_lossy(&b[..n]);
                }
                s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap();
                text.to_ascii_lowercase()
            });
            (at, got)
        };
        let ((home, got_home), (other, got_other)) = (serve(), serve());
        let c = Client::new(&format!("http://{home}"), Some("pxs_test".into()));
        assert_eq!(c.get_bytes("/a.png").unwrap(), b"ok");
        assert_eq!(c.get_bytes(&format!("http://{other}/a.png")).unwrap(), b"ok", "the picture itself is fetched");
        assert!(got_home.join().unwrap().contains("authorization: bearer pxs_test"));
        assert!(!got_other.join().unwrap().contains("pxs_test"));
    }

    // A sound file is never sent to a project's cloud save, by any name, and with a key as well.
    #[test]
    fn a_sound_file_is_never_sent() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let c = Client::new(&format!("http://{}", l.local_addr().unwrap()), Some("pxs_test".into()));
        for f in ["sounds/hit.wav", "sounds/hit.json", "Sounds/HIT.WAV", "scripts/theme.ogg", "loop.mp3"] {
            let e = c.play_put("p", f, b"RIFF", None).unwrap_err();
            assert_eq!((e.status, e.message.as_str(), is_sound(f)), (0, NO_SOUNDS, true), "{f}");
        }
        assert!(l.accept().is_err(), "a sound file opened a connection");
        for f in ["game.json", "scripts/sounds.lua", "scripts/main.lua", "data/sounds.json", "data/wav.json"] {
            assert!(!is_sound(f), "{f} is no sound file");
        }
    }

    // Without a key nothing is sent: a listener on this machine sees no connection, whatever is called. Only the
    // sign-in itself goes without a key.
    #[test]
    fn without_a_key_nothing_is_sent() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let out = Client::new(&base, None);
        let none = |e: ApiError| assert_eq!((e.status, e.message.as_str()), (0, SIGNED_OUT));
        none(out.me().unwrap_err());
        none(out.projects().unwrap_err());
        none(out.library().unwrap_err());
        none(out.recipes().unwrap_err());
        none(out.store_categories().unwrap_err());
        none(out.store_category("stores", 1).unwrap_err());
        none(out.store_search("itch", 1).unwrap_err());
        none(out.store_plugin("itch-butler").unwrap_err());
        none(out.store_check(&[("itch-butler".into(), "1.0.0".into())]).unwrap_err());
        none(out.store_file("itch-butler", "plugin.lua").unwrap_err());
        none(out.get_bytes(&format!("{base}/media/picture.png")).unwrap_err());
        none(out.play_put("p", "game.json", b"{}", None).unwrap_err());
        none(out.play_delete("p", "game.json", None).unwrap_err());
        none(out.play_list("p").unwrap_err());
        none(out.rename("p", "x").unwrap_err());
        none(out.create_project("x").unwrap_err());
        none(out.set_packages("g", &[]).unwrap_err());
        assert!(l.accept().is_err(), "a signed-out client opened a connection");
        // (the sign-in a person pressed is the one thing that goes without a key)
        l.set_nonblocking(false).unwrap();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            // (the whole request is read before the answer: its head, then as many bytes as it says follow)
            let (mut got, mut buf) = (Vec::new(), [0u8; 2048]);
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_ascii_lowercase();
                let Some(head) = text.find("\r\n\r\n") else { continue };
                let len: usize = text.split("content-length:").nth(1).and_then(|l| l.lines().next()).and_then(|l| l.trim().parse().ok()).unwrap_or(0);
                if n == 0 || got.len() >= head + 4 + len {
                    break;
                }
            }
            let body = r#"{"code":"AB-12","verify_url":"http://127.0.0.1/app/connect/AB-12","poll_token":"t","interval":2,"expires_in":600}"#;
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&got).to_string()
        });
        assert_eq!(out.connect_start("test").unwrap().code, "AB-12");
        let asked = t.join().unwrap();
        assert!(asked.starts_with("POST /api/app/connect ") && !asked.to_ascii_lowercase().contains("authorization"), "{asked}");
    }
}
