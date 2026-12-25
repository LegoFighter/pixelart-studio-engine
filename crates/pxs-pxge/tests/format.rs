//! The save file's format, from the outside: what is saved comes back byte for byte, and a file that is cut off,
//! changed, lying or from a stranger is refused in words, never with a panic.

use pxs_pxge::clip::{Clip, Writer};
use pxs_pxge::{check_name, fingerprint, limits, peek, read, seal, write, Error, Game, Header, MAGIC, VERSION};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// A PNG of two by two pixels.
const PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x02\x00\x00\x00\x02\x08\x06\x00\x00\x00\x72\xb6\x0d\x24\x00\x00\x00\x14\x49\x44\x41\x54\x78\xda\x63\xf8\x7f\x3d\xee\x7f\xce\xb6\xff\xff\x19\x60\x0c\x00\x70\xab\x0c\xa7\x26\xa9\x39\xe4\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

/// A small game with a file of every kind: some that pack well, some that do not, an empty one.
fn game() -> Game {
    let mut files = BTreeMap::new();
    files.insert("game.json".to_string(), br#"{"name":"Moon Garden","width":64,"height":36}"#.to_vec());
    files.insert("scripts/main.lua".into(), "function init() end\nfunction update(dt) end\nfunction draw() gfx.clear() end\n".repeat(8).into_bytes());
    files.insert("scripts/util/math.lua".into(), b"return {}".to_vec());
    files.insert("scripts/empty.lua".into(), vec![]);
    files.insert("logic/game.machine.json".into(), br#"{"initial":"title","states":{"title":{}}}"#.to_vec());
    files.insert("sounds/jump.wav".into(), (0..600u32).map(|i| (i * 7 % 251) as u8).collect());
    files.insert("sounds/tune.ogg".into(), vec![9; 300]);
    files.insert("atlas/moth.png".into(), PNG.to_vec());
    files.insert("atlas/moth.json".into(), br#"{"cell":[2,2],"anchor":[0,0],"frames":1}"#.to_vec());
    files.insert("models/moth.pxm".into(), b"PXSM\x01\x03\x00".to_vec());
    let header = Header { engine: "0.1.0-alpha".into(), name: "Moon Garden".into(), project: "86fbecb524e0".into(), maker: "Team Lantern".into(), created: 1_798_000_000, saved: 1_798_034_400, ..Default::default() };
    Game { header, picture: PNG.to_vec(), clip: clip().bytes().to_vec(), files }
}

/// A picture of a tiny game at a step: a sky that stands, ground that moves by a pixel, a light that walks.
fn scene(step: usize) -> Vec<u32> {
    let (w, h) = (20, 12);
    let mut px = vec![0x102040; w * h];
    for y in 8..h {
        for x in 0..w {
            px[y * w + x] = if (x + step + y).is_multiple_of(5) { 0x406020 } else { 0x305010 };
        }
    }
    px[(step / 3 % 8) * w + step * 2 % w] = 0xffee88;
    px
}

/// Two cuts of it with two keys and the mouse.
fn clip() -> Clip {
    let mut w = Writer::new(20, 12, 1).unwrap();
    for (from, n) in [(0, 6), (40, 5)] {
        w.cut();
        for i in from..from + n {
            let held: &[&str] = if i % 2 == 0 { &["right"] } else { &["right", "mouse:left"] };
            w.picture(&scene(i), held.iter().copied(), (from > 0).then_some((i as u16, 3)));
        }
    }
    w.done().unwrap()
}

/// A save file put together by hand from any entries (name, method, the size it claims, the bytes as stored), with
/// the header of `game()`, the fingerprint over `real` and a seal that matches: what somebody who knows the format
/// can make.
fn forged(version: u32, entries: &[(&[u8], u8, u32, Vec<u8>)], real: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let h = game().header;
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&version.to_le_bytes());
    for text in [&h.engine, &h.name, &h.project, &h.maker] {
        out.extend_from_slice(&(text.len() as u16).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    out.extend_from_slice(&h.created.to_le_bytes());
    out.extend_from_slice(&h.saved.to_le_bytes());
    out.extend_from_slice(&fingerprint(real));
    out.extend_from_slice(&0u32.to_le_bytes());
    if version >= 2 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (name, method, size, stored) in entries {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name);
        out.push(*method);
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(stored.len() as u32).to_le_bytes());
    }
    for (_, _, _, stored) in entries {
        out.extend_from_slice(stored);
    }
    reseal(out)
}

/// The bytes with the seal that fits them.
fn reseal(mut body: Vec<u8>) -> Vec<u8> {
    let seal: [u8; 32] = Sha256::digest(&body).into();
    body.extend_from_slice(&seal);
    body
}

/// A file holding game.json and one more file under `name`, both stored as they are.
fn with_name(name: &[u8]) -> Vec<u8> {
    with_file(name, if name.ends_with(b".png") { PNG.to_vec() } else { b"--".to_vec() })
}

fn with_file(name: &[u8], data: Vec<u8>) -> Vec<u8> {
    let json = br#"{"name":"T"}"#.to_vec();
    let mut real = BTreeMap::new();
    real.insert("game.json".to_string(), json.clone());
    let mut entries = vec![(b"game.json".as_slice(), 0u8, json.len() as u32, json), (name, 0, data.len() as u32, data.clone())];
    entries.sort_by(|a, b| a.0.cmp(b.0));
    if let Ok(n) = std::str::from_utf8(name) {
        real.insert(n.to_string(), data);
    }
    forged(VERSION, &entries, &real)
}

/// The head of a PNG that says it is `w` by `h` pixels, and nothing behind it.
fn png_of(w: u32, h: u32) -> Vec<u8> {
    let mut p = PNG[..33].to_vec();
    p[16..20].copy_from_slice(&w.to_be_bytes());
    p[20..24].copy_from_slice(&h.to_be_bytes());
    p
}

#[test]
fn what_is_saved_comes_back_byte_for_byte() {
    let g = game();
    let bytes = write(&g).unwrap();
    assert_eq!(&bytes[..8], b"PXGE\r\n\x1a\n");
    assert_eq!(bytes[8..12], 2u32.to_le_bytes());
    let back = read(&bytes).unwrap();
    assert_eq!(back.files, g.files, "the same files, byte for byte");
    assert_eq!((&back.picture, &back.clip), (&g.picture, &g.clip));
    assert_eq!(back.header, Header { fingerprint: fingerprint(&g.files), ..g.header.clone() });
    // it is packed: the script that repeats itself takes less room than it has bytes
    assert!(bytes.len() < g.files.values().map(Vec::len).sum::<usize>() + g.picture.len() + g.clip.len(), "{} bytes", bytes.len());
    // the head alone gives the header and the picture, and needs only the file's start
    let head_end = bytes.windows(PNG.len()).position(|w| w == PNG).unwrap() + PNG.len();
    assert_eq!(peek(&bytes[..head_end]).unwrap(), (back.header.clone(), PNG.to_vec()));
    assert!(peek(&bytes[..head_end - 1]).is_err());
    // the seal is the SHA-256 over all before it
    let end = bytes.len() - 32;
    assert_eq!(seal(&bytes).unwrap().as_slice(), Sha256::digest(&bytes[..end]).as_slice());
}

#[test]
fn the_same_game_and_clock_give_the_same_bytes() {
    let g = game();
    let a = write(&g).unwrap();
    assert_eq!(a, write(&g).unwrap());
    // (read and written again as well: nothing in the file depends on when or where it is written)
    assert_eq!(a, write(&read(&a).unwrap()).unwrap());
    // another time of saving: other bytes, the same fingerprint
    let mut later = g.clone();
    later.header.saved += 60;
    let b = write(&later).unwrap();
    assert_ne!(a, b);
    assert_eq!(read(&a).unwrap().header.fingerprint, read(&b).unwrap().header.fingerprint);
    // another byte in a file: another fingerprint
    later.files.get_mut("scripts/util/math.lua").unwrap().push(b' ');
    assert_ne!(read(&write(&later).unwrap()).unwrap().header.fingerprint, read(&a).unwrap().header.fingerprint);
}

#[test]
fn a_file_cut_off_anywhere_is_refused() {
    let bytes = write(&game()).unwrap();
    for len in 0..bytes.len() {
        match read(&bytes[..len]) {
            Err(Error::Damaged { .. }) => {}
            other => panic!("cut to {len} of {}: {other:?}", bytes.len()),
        }
        // (the head alone may still read, where the cut is behind it; it never panics)
        let _ = peek(&bytes[..len]);
    }
    // (and one cut by somebody who then seals it again: the rest does not add up)
    for len in 12..bytes.len() - 32 {
        let r = read(&reseal(bytes[..len].to_vec()));
        assert!(matches!(r, Err(Error::Damaged { .. } | Error::TooLarge { .. } | Error::Name { .. })), "cut to {len} and sealed: {r:?}");
    }
}

#[test]
fn a_single_changed_byte_is_refused() {
    let bytes = write(&game()).unwrap();
    for i in 0..bytes.len() {
        for bit in [0x01u8, 0x80, 0xff] {
            let mut b = bytes.clone();
            b[i] ^= bit;
            match read(&b) {
                Err(Error::NotASaveFile) if i < 8 => {}
                Err(Error::Damaged { .. }) if i >= 8 => {}
                other => panic!("byte {i} xor {bit:#x}: {other:?}"),
            }
            let _ = peek(&b);
        }
    }
}

// Somebody who changes a byte and seals the file again gets past the seal and no further: every other check holds
// by itself. What still reads is a file that is whole in itself (a letter of the name, a second of the time).
#[test]
fn a_changed_byte_under_a_new_seal_never_gives_a_wrong_game() {
    let bytes = write(&game()).unwrap();
    let body = &bytes[..bytes.len() - 32];
    let mut read_ok = 0;
    for i in 8..body.len() {
        for bit in [0x01u8, 0x20, 0x80, 0xff] {
            let mut b = body.to_vec();
            b[i] ^= bit;
            match read(&reseal(b)) {
                Ok(g) => {
                    read_ok += 1;
                    assert_eq!(g.header.fingerprint, fingerprint(&g.files));
                    assert_eq!(g.files, game().files, "byte {i}: other files under the old fingerprint");
                }
                Err(Error::NotASaveFile) => panic!("byte {i}"),
                Err(_) => {}
            }
        }
    }
    assert!(read_ok > 0, "a changed letter of the name is another whole file");
}

// Many bytes changed at once, bytes put in and taken out, each time under a seal that fits: whatever comes of it is
// an answer, a game whose files are the ones its fingerprint names or an error, and never a panic.
#[test]
fn any_bytes_under_a_good_seal_are_answered() {
    let bytes = write(&game()).unwrap();
    let body = &bytes[..bytes.len() - 32];
    let mut x = 0x2545_f491_4f6c_dd1du64;
    let mut next = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    for round in 0..4000 {
        let mut b = body.to_vec();
        for _ in 0..1 + next(6) {
            let at = 8 + next(b.len() - 8);
            match next(4) {
                0 => b[at] = next(256) as u8,
                1 => b.insert(at, next(256) as u8),
                2 => {
                    b.remove(at);
                }
                _ => b[at..].iter_mut().take(4).for_each(|v| *v = 0xff),
            }
        }
        if let Ok(g) = read(&reseal(b)) {
            assert_eq!(g.header.fingerprint, fingerprint(&g.files), "round {round}");
            assert!(g.files.contains_key("game.json") && g.files.keys().all(|n| check_name(n).is_ok()), "round {round}");
        }
    }
}

#[test]
fn names_that_lead_out_of_the_game_are_refused() {
    let bad: &[&[u8]] = &[
        b"../evil.lua",
        b"scripts/../../evil.lua",
        b"scripts/..",
        b"..",
        b"/etc/evil.lua",
        b"/evil.lua",
        b"c:/evil.lua",
        b"C:\\evil.lua",
        b"c:evil.lua",
        b"\\\\server\\share\\evil.lua",
        b"scripts\\main.lua",
        b"..\\evil.lua",
        b"scripts/./main.lua",
        b"./main.lua",
        b"scripts//main.lua",
        b"scripts/main.lua/",
        b"scripts/.hidden.lua",
        b".config/evil.json",
        b"scripts/main.lua.",
        b"scripts./main.lua",
        b"%2e%2e/evil.lua",
        b"~/evil.lua",
        b"scripts/Main.lua",
        b"scripts/a b.lua",
        b"scripts/\xc3\xa4.lua",
        b"scripts/\xff.lua",
        b"scripts/main.lua\0.png",
        b"scripts/main\n.lua",
        b"con.lua",
        b"scripts/nul.json",
        b"sounds/com1.wav",
        b"aux/main.lua",
        b"game/main.lua",
        b"scripts/game/main.lua",
        b"model.px",
        b"scripts/hero.px",
        b"scripts/run.exe",
        b"scripts/run.sh",
        b"scripts/main.lua.exe",
        b"scripts/main",
        b"link.lnk",
        b"evil.desktop",
        b"",
    ];
    for name in bad {
        let shown = String::from_utf8_lossy(name).to_string();
        let r = read(&with_name(name));
        assert!(matches!(r, Err(Error::Name { .. })), "{shown:?} was read: {r:?}");
        // the words name it without handing on what could steer a terminal
        let said = r.unwrap_err().to_string();
        assert!(said.chars().all(|c| !c.is_control()), "{said:?}");
        if let Ok(n) = std::str::from_utf8(name) {
            assert!(check_name(n).is_err(), "{shown:?}");
            // (and no Engine writes such a file)
            let mut g = game();
            g.files.insert(n.to_string(), b"--".to_vec());
            assert!(matches!(write(&g), Err(Error::Name { .. })), "{shown:?} was written");
        }
    }
    // a name of 200 bytes holds, one of 201 does not
    let long = format!("scripts/{}.lua", "a".repeat(200 - 12));
    assert_eq!(long.len(), 200);
    assert!(read(&with_name(long.as_bytes())).is_ok());
    assert!(matches!(read(&with_name(format!("scripts/{}.lua", "a".repeat(200 - 11)).as_bytes())), Err(Error::Name { .. })));
    // what a game has reads
    for good in ["scripts/main.lua", "scripts/ui/menu-2.lua", "data/levels_1.json", "sounds/a.wav", "sounds/a.ogg", "sounds/a.mp3", "atlas/moth--fly.png", "models/moth.pxm", "cover.png"] {
        assert!(read(&with_name(good.as_bytes())).is_ok(), "{good}");
    }
}

#[test]
fn a_file_is_a_file_and_nothing_else() {
    let json = br#"{"name":"T"}"#.to_vec();
    let real: BTreeMap<String, Vec<u8>> = [("game.json".to_string(), json.clone()), ("scripts/a.lua".to_string(), b"--".to_vec())].into();
    let entry = |name: &'static [u8], method: u8| (name, method, 2u32, b"--".to_vec());
    let game_json = (b"game.json".as_slice(), 0u8, json.len() as u32, json.clone());
    // there is no kind of entry but a file, stored or packed: no folder, no link
    for method in 2..=255u8 {
        assert!(matches!(read(&forged(VERSION, &[game_json.clone(), entry(b"scripts/a.lua", method)], &real)), Err(Error::Damaged { .. })), "method {method}");
    }
    // the same name twice, and names out of their order
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), entry(b"scripts/a.lua", 0), entry(b"scripts/a.lua", 0)], &real)), Err(Error::Damaged { .. })));
    assert!(matches!(read(&forged(VERSION, &[entry(b"scripts/a.lua", 0), game_json.clone()], &real)), Err(Error::Damaged { .. })));
    // a file that is also a folder
    let both: BTreeMap<String, Vec<u8>> = [("game.json".to_string(), json.clone()), ("scripts/a.lua".to_string(), b"--".to_vec()), ("scripts/a.lua/b.lua".to_string(), b"--".to_vec())].into();
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), entry(b"scripts/a.lua", 0), entry(b"scripts/a.lua/b.lua", 0)], &both)), Err(Error::Name { .. })));
    assert!(matches!(write(&Game { files: both, ..game() }), Err(Error::Name { .. })));
    // no game.json: no game
    let none: BTreeMap<String, Vec<u8>> = [("scripts/a.lua".to_string(), b"--".to_vec())].into();
    assert!(matches!(read(&forged(VERSION, &[entry(b"scripts/a.lua", 0)], &none)), Err(Error::Damaged { .. })));
    assert!(matches!(write(&Game { files: none, ..game() }), Err(Error::Header { .. })));
    // files that are whole but not the ones the fingerprint was taken of
    let other: BTreeMap<String, Vec<u8>> = [("game.json".to_string(), json.clone()), ("scripts/a.lua".to_string(), b"++".to_vec())].into();
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), entry(b"scripts/a.lua", 0)], &other)), Err(Error::Damaged { .. })));
    // bytes behind the last file
    let mut more = forged(VERSION, &[game_json.clone(), entry(b"scripts/a.lua", 0)], &real);
    assert!(read(&more).is_ok());
    more.truncate(more.len() - 32);
    more.extend_from_slice(b"hidden");
    assert!(matches!(read(&reseal(more)), Err(Error::Damaged { .. })));
}

#[test]
fn a_bomb_is_refused_before_it_is_unpacked() {
    let json = br#"{"name":"T"}"#.to_vec();
    let game_json = (b"game.json".as_slice(), 0u8, json.len() as u32, json.clone());
    let real: BTreeMap<String, Vec<u8>> = [("game.json".to_string(), json.clone())].into();
    let zeros = |n: usize| miniz_oxide::deflate::compress_to_vec(&vec![0u8; n], 9);
    let started = std::time::Instant::now();

    // a tiny file that claims 25 MB of music behind 40 bytes: nothing can pack that well
    let tiny = forged(VERSION, &[game_json.clone(), (b"sounds/a.ogg", 1, 25 << 20, vec![0; 40])], &real);
    assert!(tiny.len() < 400);
    assert!(matches!(read(&tiny), Err(Error::Damaged { .. })), "{:?}", read(&tiny));
    // a claim of 4 GB
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), (b"sounds/a.ogg", 1, u32::MAX, vec![0; 40])], &real)), Err(Error::TooLarge { .. })));
    // a megabyte of zeros packed into a kilobyte, said to be a script: over a script's limit
    let z = zeros(1 << 20);
    assert!(z.len() < 2000, "{}", z.len());
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), (b"scripts/a.lua", 1, 1 << 20, z.clone())], &real)), Err(Error::TooLarge { .. })));
    // packed bytes that unpack to more than they say: stopped at what they say
    let z = zeros(400 << 10);
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), (b"scripts/a.lua", 1, 300 << 10, z.clone())], &real)), Err(Error::Damaged { .. })));
    // and to less
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), (b"scripts/a.lua", 1, 500 << 10, z)], &real)), Err(Error::Damaged { .. })));
    // packed bytes that are no packed bytes
    assert!(matches!(read(&forged(VERSION, &[game_json.clone(), (b"scripts/a.lua", 1, 100, vec![0xff; 30])], &real)), Err(Error::Damaged { .. })));
    // many files that each keep their kind's limit and together do not: refused at the directory
    let part = zeros(25 << 20);
    let names: Vec<String> = (0..30).map(|i| format!("sounds/s{i:02}.ogg")).collect();
    let mut many = vec![game_json.clone()];
    many.extend(names.iter().map(|n| (n.as_bytes(), 1u8, 25u32 << 20, part.clone())));
    let file = forged(VERSION, &many, &real);
    assert!(file.len() < 1 << 20, "{} bytes claim 750 MB", file.len());
    assert!(matches!(read(&file), Err(Error::TooLarge { .. })));
    // more files than a game has, and a count the bytes cannot hold
    let lots: Vec<String> = (0..limits::ENTRIES + 1).map(|i| format!("scripts/s{i:05}.lua")).collect();
    let mut entries = vec![game_json.clone()];
    entries.extend(lots.iter().map(|n| (n.as_bytes(), 0u8, 0u32, vec![])));
    assert!(matches!(read(&forged(VERSION, &entries, &real)), Err(Error::TooLarge { .. })));
    let mut lie = forged(VERSION, &[game_json.clone()], &real);
    let count_at = lie.len() - 32 - json.len() - (2 + 9 + 1 + 4 + 4) - 4;
    assert_eq!(lie[count_at..count_at + 4], 1u32.to_le_bytes());
    lie[count_at..count_at + 4].copy_from_slice(&4000u32.to_le_bytes());
    lie.truncate(lie.len() - 32);
    assert!(matches!(read(&reseal(lie)), Err(Error::Damaged { .. })));
    // a picture that says it is larger than the limit
    let mut g = game();
    g.picture = vec![0; limits::PICTURE + 1];
    assert!(write(&g).is_err());
    assert!(started.elapsed().as_secs() < 20, "refusing took {:?}", started.elapsed());
}

// A PNG of a few bytes can name a picture of gigabytes, which whoever shows it would have to make room for: the
// size a picture names is within limits, for each and for all of them, and a `.png` is a PNG.
#[test]
fn a_picture_that_names_a_huge_size_is_refused() {
    assert!(read(&with_file(b"atlas/a.png", png_of(4096, 4096))).is_ok());
    assert!(read(&with_file(b"atlas/a.png", png_of(limits::SIDE, 3000))).is_ok());
    for (w, h) in [(60_000, 60_000), (limits::SIDE + 1, 1), (1, limits::SIDE + 1), (16_000, 16_000), (u32::MAX, u32::MAX)] {
        let r = read(&with_file(b"atlas/a.png", png_of(w, h)));
        assert!(matches!(r, Err(Error::TooLarge { .. })), "{w} by {h}: {r:?}");
        let mut g = game();
        g.files.insert("atlas/a.png".into(), png_of(w, h));
        assert!(matches!(write(&g), Err(Error::TooLarge { .. })), "{w} by {h} was written");
    }
    // what is no PNG, or names no size
    for bad in [b"--".to_vec(), b"GIF89a and so on, long enough to hold a head of a picture".to_vec(), png_of(0, 10), PNG[..20].to_vec()] {
        let r = read(&with_file(b"atlas/a.png", bad.clone()));
        assert!(matches!(r, Err(Error::Name { .. })), "{r:?}");
        let mut g = game();
        g.files.insert("atlas/a.png".into(), bad);
        assert!(matches!(write(&g), Err(Error::Name { .. })));
    }
    // each within its limit, all together not
    let mut g = game();
    for i in 0..5 {
        g.files.insert(format!("atlas/big{i}.png"), png_of(8000, 8000));
    }
    assert!(matches!(write(&g), Err(Error::TooLarge { .. })));
    // (four of 64 million pixels are 256 million; the game's own small sheet beside them is over that)
    g.files.remove("atlas/big4.png");
    assert!(matches!(write(&g), Err(Error::TooLarge { .. })));
    g.files.remove("atlas/moth.png");
    assert!(read(&write(&g).unwrap()).is_ok(), "256 million pixels are within the limit");
    let json = br#"{"name":"T"}"#.to_vec();
    let names: Vec<String> = (0..5).map(|i| format!("atlas/big{i}.png")).collect();
    let mut entries = vec![];
    let mut real: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for n in &names {
        entries.push((n.as_bytes(), 0u8, 33u32, png_of(8000, 8000)));
        real.insert(n.clone(), png_of(8000, 8000));
    }
    entries.push((b"game.json".as_slice(), 0, json.len() as u32, json.clone()));
    real.insert("game.json".into(), json);
    assert!(matches!(read(&forged(VERSION, &entries, &real)), Err(Error::TooLarge { .. })));
}

#[test]
fn a_newer_version_and_other_files_say_what_they_are() {
    let bytes = write(&game()).unwrap();
    // version 3 under a good seal: saved by a newer Engine
    let mut newer = bytes[..bytes.len() - 32].to_vec();
    newer[8..12].copy_from_slice(&3u32.to_le_bytes());
    let newer = reseal(newer);
    assert_eq!(read(&newer), Err(Error::Newer { version: 3 }));
    assert!(read(&newer).unwrap_err().to_string().contains("saved with a newer Engine"));
    assert_eq!(peek(&newer), Err(Error::Newer { version: 3 }));
    // a later format of any shape, as long as it begins and ends as every version does
    let mut far = MAGIC.to_vec();
    far.extend_from_slice(&7u32.to_le_bytes());
    far.extend_from_slice(b"whatever a later Engine writes here");
    assert_eq!(read(&reseal(far)), Err(Error::Newer { version: 7 }));
    // the version changed without the seal, or version 0: damaged, not newer
    let mut changed = bytes.clone();
    changed[8] = 3;
    assert!(matches!(read(&changed), Err(Error::Damaged { .. })));
    let mut zero = bytes[..bytes.len() - 32].to_vec();
    zero[8..12].copy_from_slice(&0u32.to_le_bytes());
    assert!(matches!(read(&reseal(zero)), Err(Error::Damaged { .. })));
    // other kinds of files
    for other in [PNG, b"PK\x03\x04 a zip archive".as_slice(), b"{\"name\":\"a game.json\"}", b"PXGE and then text, as a file renamed to .pxge", b"PXSM\x01", &[0u8; 64]] {
        assert_eq!(read(other), Err(Error::NotASaveFile), "{:?}", &other[..4]);
        assert_eq!(peek(other), Err(Error::NotASaveFile));
    }
    assert!(Error::NotASaveFile.to_string().contains("not a save file"));
    // nothing at all, or only the first bytes of the magic: a file cut off
    assert!(matches!(read(b""), Err(Error::Damaged { .. })));
    assert!(matches!(read(b"PXGE\r"), Err(Error::Damaged { .. })));
}

#[test]
fn the_limits_hold_when_writing_too() {
    let over = |name: &str, n: usize| {
        let mut g = game();
        let mut data = if name.ends_with(".png") { PNG.to_vec() } else { vec![] };
        data.resize(n, b' ');
        g.files.insert(name.to_string(), data);
        write(&g)
    };
    for (end, most) in limits::KINDS {
        let name = format!("x/file{end}");
        assert!(over(&name, most as usize).is_ok(), "{name} at its limit");
        assert!(matches!(over(&name, most as usize + 1), Err(Error::TooLarge { .. })), "{name} over its limit");
    }
    let mut g = game();
    for i in 0..limits::ENTRIES {
        g.files.insert(format!("scripts/s{i:05}.lua"), vec![]);
    }
    assert!(matches!(write(&g), Err(Error::TooLarge { .. })));
    // the header's texts and times
    let with = |f: &dyn Fn(&mut Header)| {
        let mut g = game();
        f(&mut g.header);
        write(&g)
    };
    assert!(with(&|h| h.name = "x".repeat(200)).is_ok());
    assert!(matches!(with(&|h| h.name = "x".repeat(201)), Err(Error::Header { .. })));
    assert!(matches!(with(&|h| h.name = "two\nlines".into()), Err(Error::Header { .. })));
    assert!(matches!(with(&|h| h.name = "turned \u{202e}dnuora".into()), Err(Error::Header { .. })));
    assert!(matches!(with(&|h| h.project = "../86fbecb524e0".into()), Err(Error::Header { .. })));
    assert!(matches!(with(&|h| h.engine = "0.1.0 alpha".into()), Err(Error::Header { .. })));
    assert!(matches!(with(&|h| h.saved = -1), Err(Error::Header { .. })));
    assert!(matches!(with(&|h| h.created = i64::MAX), Err(Error::Header { .. })));
    assert!(with(&|h| h.project.clear()).is_ok(), "a game without a project");
    // a picture that is no PNG, or a large one
    let mut g = game();
    g.picture = b"GIF89a, not a PNG, and long enough to be looked at".to_vec();
    assert!(matches!(write(&g), Err(Error::Header { .. })));
    g.picture = PNG.to_vec();
    g.picture[16..20].copy_from_slice(&5000u32.to_be_bytes());
    assert!(matches!(write(&g), Err(Error::Header { .. })));
    g.picture.clear();
    assert!(read(&write(&g).unwrap()).unwrap().picture.is_empty(), "a game without a picture");
}

#[test]
fn a_mail_address_is_never_written_or_handed_on() {
    let mut g = game();
    g.header.maker = "maker@example.org".into();
    let bytes = write(&g).unwrap();
    assert!(!bytes.windows(11).any(|w| w == b"example.org"), "the address is in the file");
    assert_eq!(read(&bytes).unwrap().header.maker, "");
    // (and one a stranger's file names is not handed on)
    let at = bytes.windows(12).position(|w| w == b"Team Lantern");
    assert!(at.is_none());
    let honest = write(&game()).unwrap();
    let at = honest.windows(12).position(|w| w == b"Team Lantern").unwrap();
    let mut forged = honest[..honest.len() - 32].to_vec();
    forged[at..at + 12].copy_from_slice(b"me@x.example");
    assert_eq!(read(&reseal(forged)).unwrap().header.maker, "");
    assert_eq!(pxs_pxge::maker_name("  Team Lantern "), "Team Lantern");
}

#[test]
fn a_file_is_written_whole_or_not_at_all() {
    let dir = std::env::temp_dir().join(format!("pxs-pxge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("moon-garden.pxge");
    assert_eq!(pxs_pxge::on_disk(&path), pxs_pxge::OnDisk::Nothing);
    let g = game();
    let bytes = write(&g).unwrap();
    pxs_pxge::write_file(&path, &bytes).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(pxs_pxge::read_file(&path).unwrap().files, g.files);
    assert_eq!(pxs_pxge::peek_file(&path).unwrap().0.name, "Moon Garden");
    assert_eq!(pxs_pxge::on_disk(&path), pxs_pxge::OnDisk::Sealed(seal(&bytes).unwrap()));
    // written again over itself, nothing is left beside it
    let mut later = g.clone();
    later.header.saved += 5;
    pxs_pxge::write_file(&path, &write(&later).unwrap()).unwrap();
    assert_eq!(pxs_pxge::read_file(&path).unwrap().header.saved, g.header.saved + 5);
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert_eq!(names, ["moon-garden.pxge"]);
    // where it cannot be written, the file that was there stays and nothing is left
    let gone = dir.join("no-such-folder").join("x.pxge");
    assert!(matches!(pxs_pxge::write_file(&gone, &bytes), Err(Error::Io(_))));
    assert!(!dir.join("no-such-folder").exists());
    // a folder, a text and nothing are not save files; reading them changes nothing
    assert_eq!(pxs_pxge::read_file(&dir), Err(Error::NotASaveFile));
    assert!(matches!(pxs_pxge::read_file(&dir.join("none.pxge")), Err(Error::Io(_))));
    assert_eq!(pxs_pxge::on_disk(&dir), pxs_pxge::OnDisk::Other);
    std::fs::write(dir.join("note.pxge"), b"hello").unwrap();
    assert_eq!(pxs_pxge::read_file(&dir.join("note.pxge")), Err(Error::NotASaveFile));
    assert_eq!(pxs_pxge::on_disk(&dir.join("note.pxge")), pxs_pxge::OnDisk::Other);
    std::fs::write(dir.join("empty.pxge"), b"").unwrap();
    assert_eq!(pxs_pxge::on_disk(&dir.join("empty.pxge")), pxs_pxge::OnDisk::Nothing);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A file saved before games had a story and a design opens as it always did, and one that has them
/// comes back whole: they are JSON like the game's other data, so the format did not change and neither did its number.
#[test]
fn a_file_of_before_opens_and_a_story_comes_back() {
    let old = read(include_bytes!("data/before-the-story.pxge")).unwrap();
    assert_eq!((old.header.name.as_str(), old.header.maker.as_str()), ("Moon Garden", "Team Lantern"));
    assert_eq!(old.files.keys().collect::<Vec<_>>(), ["game.json", "logic/game.machine.json", "scripts/main.lua"]);
    let mut new = old;
    for (name, text) in [
        ("data/story.json", r#"{"characters":[{"id":"runa","name":"Runa"}]}"#),
        ("design/art.json", r#"{"mood":"fog over a moor, brass in the light"}"#),
        ("design/mechanic.json", r#"{"loop":["listen","walk","ring"]}"#),
    ] {
        new.files.insert(name.into(), text.as_bytes().to_vec());
    }
    let bytes = write(&new).unwrap();
    assert_eq!(bytes[MAGIC.len()..][..4], VERSION.to_le_bytes());
    assert_eq!(read(&bytes).unwrap().files, new.files);
}

// --- the clip

/// The clip's pictures, played to the end or to where its bytes do not hold.
fn played(c: &Clip) -> Result<Vec<(Vec<u32>, pxs_pxge::clip::Held)>, Error> {
    let mut all = vec![];
    for i in 0..c.lengths().len() {
        let mut cut = c.cut(i).unwrap();
        while cut.next()? {
            let mut px = vec![];
            cut.paint(&mut px);
            all.push((px, cut.held()));
        }
        assert!(!cut.next()?, "a cut that is over stays over");
    }
    Ok(all)
}

#[test]
fn a_clip_plays_what_was_put_in() {
    let c = clip();
    assert_eq!((c.size(), c.every(), c.lengths()), ((20, 12), 1, vec![6, 5]));
    assert_eq!(c.keys(), ["right", "mouse:left"]);
    let all = played(&c).unwrap();
    for (n, i) in (0..6).chain(40..45).enumerate() {
        assert_eq!(all[n].0, scene(i), "picture {n}");
        assert_eq!(all[n].1.keys, if i % 2 == 0 { 1 } else { 3 });
        assert_eq!(all[n].1.pointer, (i >= 40).then_some((i as u16, 3)));
    }
    // the same pictures give the same bytes; what is read again plays again
    assert_eq!(c.bytes(), clip().bytes());
    assert_eq!(played(&Clip::read(c.bytes()).unwrap()).unwrap().len(), 11);
    // a moving picture takes far less than its pixels: these are 240 a picture
    let mut w = Writer::new(20, 12, 2).unwrap();
    (0..240).for_each(|i| w.picture(&scene(i), std::iter::empty(), None));
    let long = w.done().unwrap();
    assert!(long.bytes().len() < 120 * 240 / 16, "{} bytes", long.bytes().len());
    // (at 30 pictures a second each second step is left out)
    assert_eq!(played(&long).unwrap().iter().map(|p| p.0.clone()).collect::<Vec<_>>(), (0..240).step_by(2).map(scene).collect::<Vec<_>>());
}

// A run that is over the limit at 60 pictures a second is taken at 30, and then without its last cuts.
#[test]
fn a_film_is_made_to_fit() {
    let mut x = 1u32;
    let mut noise = |n: usize| (0..n).map(|_| { x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); x >> 8 & 0xf0f0f0 }).collect::<Vec<u32>>();
    let mut run = |cuts: u32| pxs_pxge::clip::film(200, 200, |w| {
        for _ in 0..cuts {
            w.cut();
            (0..60).for_each(|_| w.picture(&noise(40_000), std::iter::empty(), None));
        }
    });
    let two = run(1).unwrap();
    assert_eq!((two.every(), two.lengths()), (2, vec![30]), "{} bytes", two.bytes().len());
    let fits = run(3).unwrap();
    assert!(fits.every() == 2 && fits.lengths().len() < 3 && fits.bytes().len() <= limits::CLIP);
    assert!(pxs_pxge::clip::film(8, 8, |_| {}).is_none() && pxs_pxge::clip::film(4000, 8, |w| w.picture(&[], std::iter::empty(), None)).is_none());
}

// Pictures that are nothing but noise, and more colours than the table takes: every pixel is near what it was.
#[test]
fn a_clip_of_noise_stays_near_what_it_was() {
    let mut x = 7u32;
    let mut noise = || {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        x >> 8
    };
    let pictures: Vec<Vec<u32>> = (0..4).map(|_| (0..64 * 40).map(|_| noise()).collect()).collect();
    let mut w = Writer::new(64, 40, 1).unwrap();
    pictures.iter().for_each(|p| w.picture(p, std::iter::empty(), None));
    let c = w.done().unwrap();
    let most = played(&c).unwrap().iter().zip(&pictures).flat_map(|(a, b)| a.0.iter().zip(b)).map(|(a, b)| [16, 8, 0].iter().map(|s| (a >> s & 255).abs_diff(b >> s & 255)).max().unwrap()).max().unwrap();
    assert!(most < 48, "a pixel is {most} of 255 away");
}

#[test]
fn a_clip_is_checked_before_anything_is_made_of_it() {
    // head: layout, width, height, every, colours, keys, cuts (each its pictures and its bytes)
    let head = |layout: u8, w: u16, h: u16, every: u8, colours: u16, keys: &[&str], cuts: &[(u16, u32)]| {
        let mut b = vec![layout];
        b.extend_from_slice(&w.to_le_bytes());
        b.extend_from_slice(&h.to_le_bytes());
        b.push(every);
        b.extend_from_slice(&colours.to_le_bytes());
        b.extend(std::iter::repeat_n(9u8, colours as usize * 3));
        b.push(keys.len() as u8);
        for k in keys {
            b.push(k.len() as u8);
            b.extend_from_slice(k.as_bytes());
        }
        b.push(cuts.len() as u8);
        for (n, bytes) in cuts {
            b.extend_from_slice(&n.to_le_bytes());
            b.extend_from_slice(&bytes.to_le_bytes());
        }
        b.extend(std::iter::repeat_n(0u8, cuts.iter().map(|c| c.1.min(64) as usize).sum()));
        b
    };
    let good = head(1, 32, 32, 1, 2, &["x"], &[(3, 9)]);
    assert!(Clip::read(good.as_slice()).is_ok());
    let many: Vec<String> = (0..17).map(|i| format!("k{i}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    for (what, bad) in [
        ("another layout", head(2, 32, 32, 1, 2, &[], &[(3, 9)])),
        ("no width", head(1, 0, 32, 1, 2, &[], &[(3, 9)])),
        ("too wide", head(1, 1025, 32, 1, 2, &[], &[(3, 9)])),
        ("too many pixels", head(1, 1024, 1024, 1, 2, &[], &[(3, 9)])),
        ("no speed", head(1, 32, 32, 0, 2, &[], &[(3, 9)])),
        ("slower than 30 a second", head(1, 32, 32, 3, 2, &[], &[(3, 9)])),
        ("no colours", head(1, 32, 32, 1, 0, &[], &[(3, 9)])),
        ("too many colours", head(1, 32, 32, 1, 4097, &[], &[(3, 9)])),
        ("too many keys", head(1, 32, 32, 1, 2, &many, &[(3, 9)])),
        ("a key twice", head(1, 32, 32, 1, 2, &["x", "x"], &[(3, 9)])),
        ("a key without a name", head(1, 32, 32, 1, 2, &[""], &[(3, 9)])),
        ("a name too long", head(1, 32, 32, 1, 2, &["abcdefghijklmnopq"], &[(3, 9)])),
        ("a name that is none", head(1, 32, 32, 1, 2, &["a b"], &[(3, 9)])),
        ("a name that steers a terminal", head(1, 32, 32, 1, 2, &["\x1b[2J"], &[(3, 9)])),
        ("no cuts", head(1, 32, 32, 1, 2, &[], &[])),
        ("six cuts", head(1, 32, 32, 1, 2, &[], &[(3, 9); 6])),
        ("a cut without a picture", head(1, 32, 32, 1, 2, &[], &[(0, 9)])),
        ("a cut too long", head(1, 32, 32, 1, 2, &[], &[(241, 9)])),
        ("a cut too long at 30 a second", head(1, 32, 32, 2, 2, &[], &[(121, 9)])),
        ("too long together", head(1, 32, 32, 1, 2, &[], &[(200, 9); 5])),
        ("a cut larger than the clip", head(1, 32, 32, 1, 2, &[], &[(3, u32::MAX)])),
        ("bytes behind the last cut", [good.clone(), vec![0]].concat()),
        ("cut off", good[..good.len() - 1].to_vec()),
        ("nothing", vec![]),
    ] {
        assert!(matches!(Clip::read(bad.as_slice()), Err(Error::Damaged { .. })), "{what}");
        // and a save file that holds it is none, neither written nor read
        assert!(bad.is_empty() || write(&Game { clip: bad, ..game() }).is_err(), "{what}");
    }
    assert!(matches!(Clip::read(vec![1u8; limits::CLIP + 1]), Err(Error::TooLarge { .. })));
    // what a writer cannot take is said before the first picture
    assert!(Writer::new(1025, 8, 1).is_none() && Writer::new(1024, 1024, 1).is_none() && Writer::new(0, 8, 1).is_none() && Writer::new(8, 8, 3).is_none());
    let mut long = Writer::new(4, 4, 1).unwrap();
    (0..242).for_each(|_| long.picture(&[0; 16], std::iter::empty(), None));
    assert!(long.done().is_err());
}

// The bytes of a cut may say anything: it plays pictures of the size the head named, or it stops with an error, and it
// takes as long as an honest cut of that size. It never asks for room, never leaves the picture and never panics.
#[test]
fn any_bytes_of_a_cut_are_answered() {
    let whole = clip().bytes().to_vec();
    let from = whole.len() - 120;
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let (mut fine, mut said) = (0, 0);
    for round in 0..1200 {
        let mut b = whole.clone();
        for _ in 0..1 + next(8) {
            let at = if round % 3 == 0 { next(b.len()) } else { from + next(b.len() - from) };
            b[at] = next(256) as u8;
        }
        match Clip::read(b.as_slice()).and_then(|c| played(&c)) {
            Ok(all) => {
                fine += 1;
                assert!(all.len() <= 900);
            }
            Err(Error::Damaged { .. }) => said += 1,
            Err(e) => panic!("{e:?}"),
        }
    }
    assert!(said > 50, "{fine} played, {said} were refused");
}

// The largest clip the limits allow, out of a few hundred bytes: its pictures are made one at a time, in room for a
// picture and never for the clip.
#[test]
fn a_small_clip_cannot_be_a_bomb() {
    let mut w = Writer::new(1024, 512, 1).unwrap();
    (0..3).for_each(|_| w.picture(&vec![0x123456; 1024 * 512], std::iter::empty(), None));
    let small = w.done().unwrap();
    assert!(small.bytes().len() < 6000, "{} bytes", small.bytes().len());
    // the same few bytes that claim a cut of 180 pictures: refused where they run out, after the pictures they hold
    let mut b = small.bytes().to_vec();
    // (behind the layout, the size, the speed, one colour, no keys and the number of cuts)
    let at = 1 + 4 + 1 + 2 + 3 + 1 + 1;
    assert_eq!((b[at - 1], b[at]), (1, 3), "one cut of three pictures");
    b[at..at + 2].copy_from_slice(&180u16.to_le_bytes());
    let lying = Clip::read(b.as_slice()).unwrap();
    let mut cut = lying.cut(0).unwrap();
    let mut n = 0;
    while let Ok(true) = cut.next() {
        n += 1;
        assert!(n < 180, "it ends where its bytes end");
    }
    assert!(!cut.next().unwrap());
}

/// A file of version 1 has no place for a clip and opens as it did.
#[test]
fn a_file_without_a_clip_stays_a_file() {
    let bytes = write(&Game { clip: vec![], ..game() }).unwrap();
    assert!(read(&bytes).unwrap().clip.is_empty());
    let old = read(include_bytes!("data/before-the-story.pxge")).unwrap();
    assert!(old.clip.is_empty() && !old.files.is_empty());
    let one = forged(1, &[(b"game.json", 0, 12, br#"{"name":"T"}"#.to_vec())], &[("game.json".to_string(), br#"{"name":"T"}"#.to_vec())].into());
    assert_eq!(read(&one).unwrap().files.len(), 1);
}
