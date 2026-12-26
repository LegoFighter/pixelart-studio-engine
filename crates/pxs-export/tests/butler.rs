//! butler as Share uses it, with a stand-in: a shell script that writes down how it was called and answers in butler's
//! own lines. Its archive comes from a server on this machine. Nothing here asks itch.io.
//!
//! With PXS_BUTLER=<path of a real butler> the last test signs that one in, at a server on this machine too. With
//! PXS_BUTLER=fetch it fetches the official build first, from itch.io, by the code the Engine does it with.
#![cfg(unix)]

use pxs_export::butler::{address, page, Place, Trouble, Wrong};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static NO: AtomicBool = AtomicBool::new(false);

/// What the stand-in does: its version; a sign-in that needs a terminal; a push that says how far it is.
const SCRIPT: &str = r#"#!/bin/sh
echo "$@" >> "$HOME/calls"
keys="$HOME/.config/itch"
[ "$(uname)" = Darwin ] && keys="$HOME/Library/Application Support/itch"
case "$*" in
  -V) echo "v15.32.0, built on a day" ;;
  *logout*) rm "$keys/butler_creds" ;;
  *login*)
    [ -t 0 ] || { echo '{"type":"error","message":"No credentials and stdin is not a terminal - terminating."}'; exit 1; }
    echo "not a line of JSON"
    echo '{"type":"login","uri":"https://elsewhere.example/user/oauth"}'
    echo '{"type":"login","uri":"https://itch.io/user/oauth?client_id=butler"}'
    [ -f "$HOME/never" ] && exec sleep 60
    mkdir -p "$keys"; echo key > "$keys/butler_creds"
    echo '{"type":"result","value":{"status":"success"}}' ;;
  *push*)
    echo "secret=$SECRET" >> "$HOME/calls"
    if [ -f "$HOME/says" ]; then echo "a trace" >&2; printf '{"type":"error","message":"%s"}\n' "$(cat "$HOME/says")"; exit 1; fi
    if [ -f "$HOME/slow" ]; then trap 'echo ended >> "$HOME/calls"; exit 1' TERM; echo '{"type":"progress","progress":0.1}'; while :; do sleep 0.05; done; fi
    echo '{"type":"progress","progress":0.25}'
    echo '{"type":"progress","progress":1}'
    if [ -f "$HOME/same" ]; then echo '{"type":"result","value":{"skipped":true}}'; else echo '{"type":"result","value":{"buildId":1}}'; fi ;;
esac
"#;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pxs-butler-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("home")).unwrap();
    d
}

fn place(d: &Path) -> Place {
    Place { own: d.join("tools/butler"), path: vec![d.join("bin")], home: d.join("home"), source: "http://127.0.0.1:1".into(), server: None }
}

fn put(dir: &Path, script: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join("butler");
    std::fs::write(&p, script).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn calls(p: &Place) -> String {
    std::fs::read_to_string(p.home.join("calls")).unwrap_or_default()
}

/// A server that answers as `f` says; every request's first line and body are kept.
fn server(f: impl Fn(&str) -> (u16, Vec<u8>) + Send + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(vec![]));
    let kept = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let (mut head, mut b) = (vec![], [0u8; 1]);
            while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).is_ok_and(|n| n == 1) {
                head.push(b[0]);
            }
            let head = String::from_utf8_lossy(&head).to_string();
            let line = head.lines().next().unwrap_or("").trim_end_matches(" HTTP/1.1").to_string();
            let long = head.to_lowercase().split("content-length:").nth(1).and_then(|t| t.lines().next()?.trim().parse().ok()).unwrap_or(0);
            let mut body = vec![0u8; long];
            let _ = s.read_exact(&mut body);
            let (status, answer) = f(&line);
            kept.lock().unwrap().push(line);
            let _ = write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
            let _ = s.write_all(&answer);
        }
    });
    (at, asked)
}

fn archive(d: &Path, files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let p = d.join("made.zip");
    pxs_export::zip_of(&p, files).unwrap();
    std::fs::read(p).unwrap()
}

#[test]
fn it_is_fetched_once_checked_and_then_used() {
    let d = dir("fetch");
    let mut p = place(&d);
    let zip = archive(&d, &[("butler", SCRIPT.into()), ("7z.so", vec![1; 9]), ("libc7zip.so", vec![2; 9])]);
    let (at, asked) = server(move |_| (200, zip.clone()));
    p.source = at;
    assert_eq!((p.find(), p.bins()), (None, vec![]));
    let mut last = (0, None);
    let got = p.fetch(&mut |n, of| {
        last = (n, of);
        true
    });
    assert_eq!(got, Ok(d.join("tools/butler/butler")));
    assert!(last.0 > 0 && last.1 == Some(last.0), "{last:?}");
    let asked = asked.lock().unwrap().clone();
    assert!(asked.len() == 1 && asked[0].starts_with("GET /") && asked[0].ends_with("/LATEST/archive/default"), "{asked:?}");
    assert_eq!((p.find(), p.bins()), (Some(d.join("tools/butler/butler")), vec![d.join("tools/butler")]));
    assert_eq!(calls(&p).trim(), "-V", "it ran once, to say its version");
    assert_eq!(std::fs::read_dir(d.join("tools")).unwrap().count(), 1, "nothing is left beside it");

    // the person's own goes first; a program of that name that is no butler does not count
    let own = put(&d.join("bin"), SCRIPT);
    assert_eq!((p.find(), p.bins()), (Some(own), vec![]));
    put(&d.join("bin"), "#!/bin/sh\necho 'butler: at your service'\n");
    assert_eq!(p.find(), Some(d.join("tools/butler/butler")));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn what_is_not_butler_is_not_kept() {
    let d = dir("bad");
    let mut p = place(&d);
    let ok = |n: &'static str| (n, SCRIPT.as_bytes().to_vec());
    for (files, why) in [
        (vec![ok("butler"), ("../out", vec![1])], "unexpected"),
        (vec![ok("butler"), ("bin/x", vec![1])], "unexpected"),
        (vec![("readme", vec![1])], "no butler"),
        (vec![("butler", b"#!/bin/sh\nexit 1\n".to_vec())], "does not start"),
    ] {
        let zip = archive(&d, &files);
        p.source = server(move |_| (200, zip.clone())).0;
        match p.fetch(&mut |_, _| true) {
            Err(Trouble::Other(e)) => assert!(e.contains(why), "{e}"),
            other => panic!("{other:?}"),
        }
        assert!(p.find().is_none() && !d.join("out").exists());
        assert_eq!(std::fs::read_dir(d.join("tools")).unwrap().count(), 0);
    }
    p.source = server(|_| (200, vec![0; 5000])).0;
    assert!(matches!(p.fetch(&mut |_, _| true), Err(Trouble::Other(_))));
    assert_eq!(p.fetch(&mut |_, _| false), Err(Trouble::Stopped));
    p.source = "http://127.0.0.1:1".into();
    assert_eq!(p.fetch(&mut |_, _| true), Err(Trouble::NoNetwork));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn somebody_signs_in_and_the_game_goes_up() {
    let d = dir("push");
    let p = place(&d);
    let prog = put(&d.join("bin"), SCRIPT);
    let game = d.join("moon garden");
    std::fs::create_dir_all(&game).unwrap();
    // not signed in: nothing is begun
    assert_eq!(p.push(&prog, &game, "someone/moon-garden", "html5", "1.0", &NO, &mut |_| {}), Err(Trouble::SignedOut));
    assert_eq!(calls(&p), "");
    // it signs in with a terminal of its own, and only itch.io's page is handed on
    let mut pages = vec![];
    assert_eq!(p.sign_in(&prog, &NO, &mut |u| pages.push(u.to_string())), Ok(()));
    assert_eq!(pages, ["https://itch.io/user/oauth?client_id=butler"]);
    assert!(p.signed_in());
    // (once more: the old one goes first)
    assert_eq!(p.sign_in(&prog, &NO, &mut |_| {}), Ok(()));
    assert_eq!(calls(&p), "--json login\n--json --assume-yes logout\n--json login\n");

    std::fs::remove_file(p.home.join("calls")).unwrap();
    unsafe { std::env::set_var("SECRET", "must-not-pass") };
    let mut far = vec![];
    assert_eq!(p.push(&prog, &game, "someone/moon-garden", "html5", "1.0", &NO, &mut |f| far.push(f)), Ok(true));
    assert_eq!(far, [0.25, 1.0]);
    assert_eq!(calls(&p), format!("--json push --if-changed {} someone/moon-garden:html5 --userversion=1.0\nsecret=\n", game.display()));
    std::fs::write(p.home.join("same"), "").unwrap();
    assert_eq!(p.push(&prog, &game, "someone/moon-garden", "html5", "", &NO, &mut |_| {}), Ok(false));
    assert!(!calls(&p).lines().nth(2).unwrap().contains("userversion"));

    // what itch.io answers, and what it means (its own sentences, as butler passes them on)
    for (says, means) in [
        ("itch.io API error (400): /wharf/builds: invalid target (bad user)", Trouble::NoPage),
        ("itch.io API error (400): /wharf/builds: invalid target (bad game)", Trouble::NoPage),
        ("itch.io API error (403): /wharf/builds: you don't have permission to do that", Trouble::NotYours),
        ("itch.io API error (401): /wharf/status: invalid key", Trouble::SignedOut),
        ("creating build on remote server: itch.io API error (400): /wharf/builds: channel html5's latest build is still processing, try again later", Trouble::Busy),
        ("dial tcp: lookup api.itch.io: no such host", Trouble::NoNetwork),
        ("the sky fell", Trouble::Other("the sky fell".into())),
    ] {
        std::fs::write(p.home.join("says"), says).unwrap();
        assert_eq!(p.push(&prog, &game, "someone/moon-garden", "html5", "1.0", &NO, &mut |_| {}), Err(means), "{says}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn both_can_be_stopped() {
    let d = dir("stop");
    let p = place(&d);
    let prog = put(&d.join("bin"), SCRIPT);
    std::fs::write(p.home.join("never"), "").unwrap();
    let stop = AtomicBool::new(false);
    let t = std::time::Instant::now();
    assert_eq!(p.sign_in(&prog, &stop, &mut |_| stop.store(true, Ordering::Relaxed)), Err(Trouble::Stopped));
    assert!(!p.signed_in());
    std::fs::remove_file(p.home.join("never")).unwrap();
    p.sign_in(&prog, &NO, &mut |_| {}).unwrap();
    // (asked to end: butler tells itch.io then that the rest does not come)
    std::fs::write(p.home.join("slow"), "").unwrap();
    let stop = AtomicBool::new(false);
    assert_eq!(p.push(&prog, &d, "a/b", "html5", "1", &stop, &mut |_| stop.store(true, Ordering::Relaxed)), Err(Trouble::Stopped));
    assert!(calls(&p).ends_with("ended\n"));
    assert!(t.elapsed().as_secs() < 5, "neither had to be ended by force");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn an_address_is_taken_in_every_form_people_copy() {
    for a in [
        "https://someone.itch.io/moon-garden",
        "http://someone.itch.io/moon-garden/",
        "someone.itch.io/moon-garden",
        " https://Someone.itch.io/Moon-Garden?secret=x#files ",
        "<https://someone.itch.io/moon-garden/devlog/12/a-word>",
        "someone/moon-garden",
        "someone/moon-garden:html5",
    ] {
        assert_eq!(page(a), Ok("someone/moon-garden".into()), "{a}");
    }
    for a in ["https://itch.io/game/edit/123", "itch.io/dashboard", "https://www.itch.io/game/new"] {
        assert_eq!(page(a), Err(Wrong::Itchs), "{a}");
    }
    for a in ["https://someone.itch.io", "someone.itch.io/"] {
        assert_eq!(page(a), Err(Wrong::NoGame), "{a}");
    }
    for a in ["", "moon-garden", "https://example.com/a/b", "a/b/c", "-x/y", "x/-y", "x/--help", "a b/c", "x/y;z", "ü/y", "https:///"] {
        assert_eq!(page(a), Err(Wrong::Other), "{a}");
    }
    assert_eq!(address("someone/moon-garden"), "https://someone.itch.io/moon-garden");
}

// The real program, where somebody names one: signed in at a server on this machine that plays itch.io, by a "browser"
// that says yes; then a push that this server refuses.
#[test]
fn a_real_butler_understands_all_that() {
    let Some(real) = std::env::var_os("PXS_BUTLER").map(PathBuf::from) else { return };
    let d = dir("real");
    let mut p = place(&d);
    let real = if real == Path::new("fetch") {
        p.source = pxs_export::butler::SOURCE.into();
        let mut far = vec![];
        let got = p.fetch(&mut |n, of| {
            far.push((n, of));
            true
        });
        println!("{got:?}, told of it {} times, the last {:?}", far.len(), far.last());
        got.unwrap()
    } else {
        p.path = vec![real.parent().unwrap().to_path_buf()];
        real
    };
    assert_eq!(p.find(), Some(real.clone()));
    let (at, asked) = server(|line| {
        if line.contains("/wharf/builds") { (400, br#"{"errors":["invalid target (bad user)"]}"#.to_vec()) } else { (200, br#"{"success":true}"#.to_vec()) }
    });
    p.server = Some(at.clone());
    let say_yes = |uri: &str| {
        assert!(uri.starts_with(&format!("{at}/user/oauth?")), "{uri}");
        let back = uri.split("redirect_uri=http%3A%2F%2F").nth(1).unwrap().split("%2F").next().unwrap().replace("%3A", ":");
        let mut s = std::net::TcpStream::connect(back).unwrap();
        s.write_all(b"POST /oauth/callback/a-made-up-key HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        let _ = s.read_to_end(&mut vec![]);
    };
    for _ in 0..2 {
        assert_eq!(p.sign_in(&real, &NO, &mut |u| say_yes(u)), Ok(()));
        assert!(p.signed_in());
    }
    std::fs::write(d.join("index.html"), "<p>hello").unwrap();
    assert_eq!(p.push(&real, &d, "someone/moon-garden", "html5", "1.0", &NO, &mut |_| {}), Err(Trouble::NoPage));
    println!("{:#?}", asked.lock().unwrap());
    // stopped while it waits
    let stop = AtomicBool::new(false);
    assert_eq!(p.sign_in(&real, &stop, &mut |_| stop.store(true, Ordering::Relaxed)), Err(Trouble::Stopped));
    // nobody answers
    std::fs::create_dir_all(p.home.join(".config/itch")).unwrap();
    std::fs::write(p.home.join(".config/itch/butler_creds"), "x").unwrap();
    p.server = Some("http://127.0.0.1:1".into());
    assert_eq!(p.push(&real, &d, "someone/moon-garden", "html5", "1.0", &NO, &mut |_| {}), Err(Trouble::NoNetwork));
    std::fs::remove_dir_all(&d).unwrap();
}
