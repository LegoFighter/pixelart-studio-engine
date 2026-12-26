//! The composer, proven by measuring what it plays, since nobody listens in a test: the pitch of every note name; how
//! a note rises, holds and dies away; that a song is the same samples whatever the size of the blocks it is asked for
//! (and the same as ever: golden hashes of the four tunes of examples/music-box, which crates/pxs-web/check-music.mjs
//! holds the built web player against); that each round of a loop is the round before and its seam has no gap; that no
//! change of a loudness clicks; that another song comes in on the bar line, to the sample; that the effects are heard
//! over the music; the form of a song in Lua, its errors and its limits; and that the song in docs/lua.md runs.

use pxs_runtime::music::{pitch_of, read_line, Instrument, Music, Note, Pattern, Player, Song, Tone, AT_ONCE, UNIT};
use pxs_runtime::synth::{Wave, FLAT, FLOOR, RATE};
use pxs_runtime::{built_in_sounds, DirSource, Input, MemSource, Runtime, SoundEvent};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

const SR: f64 = RATE as f64;
/// The samples of a step of the game.
const STEP: usize = 735;

// ---- measuring

fn peak(s: &[f32]) -> f64 {
    s.iter().fold(0.0f64, |m, x| m.max(x.abs() as f64))
}

fn rms(s: &[f32]) -> f64 {
    (s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / s.len().max(1) as f64).sqrt()
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// The pitch of a steady tone: the cycles between its first and last upward crossing of zero, by the time they took.
fn pitch(s: &[f32]) -> f64 {
    let c: Vec<f64> = (1..s.len()).filter(|&i| s[i - 1] < 0.0 && s[i] >= 0.0).map(|i| i as f64 - s[i] as f64 / (s[i] as f64 - s[i - 1] as f64)).collect();
    assert!(c.len() > 2, "too few crossings to tell a pitch");
    (c.len() - 1) as f64 * SR / (c[c.len() - 1] - c[0])
}

/// The largest bend of the curve anywhere in `s`: how far a sample lies from the line through the two before it. A
/// click is a bend far larger than any the sound has by itself.
fn bend(s: &[f32]) -> f64 {
    s.windows(3).map(|w| (w[2] as f64 - 2.0 * w[1] as f64 + w[0] as f64).abs()).fold(0.0, f64::max)
}

/// FNV-1a over the samples' bits.
fn hash(s: &[f32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.iter().flat_map(|x| x.to_le_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

// ---- songs for measuring

/// A song of one instrument with one voice at 120 beats a minute, four steps a beat (5513 samples a step), one
/// pattern of `bars` bars.
fn one(tone: Tone, notes: Vec<Note>, bars: u32) -> Arc<Song> {
    let pattern = Pattern { name: "a".into(), steps: 16 * bars, notes };
    Arc::new(Song::new(120.0, 4, 4, vec![Instrument { name: "lead".into(), voices: vec![tone] }], vec![pattern], vec![0], Some(0)).0)
}

fn note(step: u32, len: u32, freq: f64) -> Note {
    Note { step, len, chan: 0, freq: Some(freq) }
}

/// A tone that holds its full loudness for as long as it is written.
fn steady(wave: Wave) -> Tone {
    Tone { vol: 1.0, sustain: 1.0, ..Tone::new(wave, None) }
}

fn game(main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"T","width":64,"height":32,"background":"#000000"}"##.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    Runtime::load(Rc::new(m)).expect("the game loads")
}

fn example(name: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples")).join(name)
}

/// The tunes of the Music Box.
fn tunes() -> Vec<(String, Arc<Song>)> {
    let rt = Runtime::load(Rc::new(DirSource(example("music-box")))).expect("examples/music-box loads");
    rt.songs()
}

/// A step of the game, and the music it asked the host to play, if it did now.
fn step(rt: &mut Runtime, keys: &[&str]) -> Option<Music> {
    let mut input = Input::default();
    keys.iter().for_each(|k| input.key_down(k));
    rt.step(1.0 / 60.0, &input);
    assert_eq!(rt.error, None);
    rt.take_sounds().into_iter().filter_map(|e| if let SoundEvent::Music { music, .. } = e { Some(music) } else { None }).next_back()
}

// ---- notes

#[test]
fn every_note_name_is_its_pitch() {
    let names = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    for octave in 1..=8 {
        for (i, n) in names.iter().enumerate() {
            let want = 440.0 * 2f64.powf((octave * 12 + i as i32 - 57) as f64 / 12.0);
            let got = pitch_of(&format!("{n}{octave}")).unwrap();
            assert!((got / want - 1.0).abs() < 1e-12, "{n}{octave}: {got} for {want}");
        }
    }
    assert_eq!(pitch_of("A4"), Some(440.0));
    assert!((pitch_of("C4").unwrap() - 261.6256).abs() < 1e-4);
    for (a, b) in [("Bb3", "A#3"), ("Db5", "C#5"), ("c4", "C4"), ("bb3", "A#3"), ("b3", "B3"), ("Cb4", "B3"), ("E#4", "F4")] {
        assert_eq!(pitch_of(a), pitch_of(b), "{a} is {b}");
    }
    for no in ["", "H4", "C", "C0", "C9", "C##4", "4C", "C4 ", "Cis4", "é4"] {
        assert_eq!(pitch_of(no), None, "“{no}”");
    }
    // and as it sounds: in a song, by its zero crossings
    for name in ["C2", "F#3", "A4", "Bb5"] {
        let want = pitch_of(name).unwrap();
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Sawtooth] {
            let s = one(steady(wave), vec![note(0, 16, want)], 1).render(1, false);
            let got = pitch(&s[2_000..80_000]);
            assert!((got / want - 1.0).abs() < 2e-4, "{name} as a {wave:?} sounds at {got}, not {want}");
        }
    }
}

#[test]
fn a_note_rises_falls_to_what_it_holds_and_dies_away_after_its_end() {
    // (11025 Hz is four samples a cycle, 0, 1, 0 and -1 times its loudness: the envelope can be read off)
    let tone = Tone { vol: 1.0, attack: 0.1, decay: 0.2, sustain: 0.4, release: 0.1, ..Tone::new(Wave::Sine, None) };
    let song = one(tone, vec![note(0, 8, 11_025.0)], 1);
    let s = song.render(1, false);
    let loud = |secs: f64| {
        let i = (secs * SR).round() as usize;
        peak(&s[i.saturating_sub(2)..i + 2]) / UNIT
    };
    let near = |t: f64, want: f64| assert!((loud(t) / want - 1.0).abs() < 0.01, "at {t} s: {}, not {want}", loud(t));
    near(0.05, 0.5);
    near(0.1, 1.0);
    // down to 0.4 by the same ratio in the same time: half way the rest over it is a hundredth
    near(0.2, 0.4 + 0.6 * FLOOR.sqrt());
    near(0.35, 0.4);
    let end = 8.0 * song.step_len() as f64 / SR; // its written end: 1.0001 s
    near(end - 0.01, 0.4);
    near(end + 0.05, 0.4 * FLOOR.sqrt());
    let over = ((end + 0.1) * SR) as usize + 2;
    assert!(s[over..].iter().all(|x| *x == 0.0), "it is over after its release");

    // a hit rings out by itself, however short its step, and slides from freq to `to`
    let drum = Tone { vol: 1.0, decay: 0.4, to: Some(300.0), ..Tone::new(Wave::Sine, Some(600.0)) };
    let s = one(drum, vec![Note { step: 0, len: 1, chan: 0, freq: None }], 1).render(1, false);
    let rings = (0.401 * SR) as usize;
    assert!(peak(&s[rings - 200..rings]) > 0.0 && s[rings + 1..].iter().all(|x| *x == 0.0));
    assert!((pitch(&s[..400]) / 600.0 - 1.0).abs() < 0.03 && (pitch(&s[rings - 1000..rings]) / 300.0 - 1.0).abs() < 0.03);
    // the same instrument played at a note: an octave up, so it slides from 1200 to 600
    let drum = Tone { vol: 1.0, decay: 0.4, to: Some(300.0), ..Tone::new(Wave::Sine, Some(600.0)) };
    let s = one(drum, vec![note(0, 16, 1200.0)], 1).render(1, false);
    assert!((pitch(&s[..400]) / 1200.0 - 1.0).abs() < 0.03 && (pitch(&s[rings - 600..rings]) / 600.0 - 1.0).abs() < 0.03);

    // tune: semitones above the note; vol: a voice of 1 stands at UNIT (a square under it by FLAT)
    let up = one(Tone { tune: 12.0, ..steady(Wave::Square) }, vec![note(0, 16, 220.0)], 1).render(1, false);
    assert!((pitch(&up[2_000..80_000]) - 440.0).abs() < 0.05);
    assert!((peak(&up) / (UNIT * FLAT) - 1.0).abs() < 0.01, "{}", peak(&up));
}

#[test]
fn a_line_reads_as_it_is_written() {
    let (c, e, g) = (pitch_of("C4").unwrap(), pitch_of("E4").unwrap(), pitch_of("G4").unwrap());
    let read = |text: &str| read_line(text, 8, false);
    // a note is a step long, "-" makes it longer, "." ends it
    assert_eq!(read("C4 - E4 . G4 - - ."), Ok((vec![note(0, 2, c), note(2, 1, e), note(4, 3, g)], 8)));
    // the same with lengths; bar lines at the ends or not; lines in several rows
    assert_eq!(read("| C4:2 E4 . G4:3 .:1 |"), read("C4 - E4 . G4 - - ."));
    assert_eq!(read("C4 - - -\n   - - - - |\n E4:8"), Ok((vec![note(0, 8, c), note(8, 8, e)], 16)));
    // a chord is held together; "-" with nothing before it holds nothing
    assert_eq!(read("C4+E4+G4 - - - . - - -"), Ok((vec![note(0, 4, c), note(0, 4, e), note(0, 4, g)], 8)));
    assert_eq!(read("- - - - - - - -"), Ok((vec![], 8)));
    assert_eq!(read(""), Ok((vec![], 0)));
    assert_eq!(read_line("x . X . x - x:2", 8, true).unwrap().0.iter().map(|n| (n.step, n.freq)).collect::<Vec<_>>(), [(0, None), (2, None), (4, None), (6, None)]);
    for (text, says) in [
        ("C4 - E4 - | G4 - - - - - - -", "bar 1 (“C4 - E4 -”) has 4 steps, and a bar of this song has 8 (beats × steps)"),
        ("C4:8 | E4:9", "bar 2 (“E4:9”) has 9 steps, and a bar of this song has 8 (beats × steps)"),
        ("C4 - E4 - G4 - -", "it has 7 steps, no whole number of bars (a bar of this song has 8, beats × steps; a “|” between bars shows which one is off)"),
        ("C4:8 | H4:8", "bar 2: “H4:8” is neither a note (C4, F#3, Bb2: from C1 to B8, a chord as C4+E4+G4), nor “.” (a rest), “-” (the note goes on) or “x” (a hit)"),
        ("C4+E:8", "“C4+E:8” is neither a note"),
        ("C4:0", "“C4:0”: after the colon stands how many steps it lasts, a whole number from 1"),
        ("C4:x", "“C4:x”: after the colon"),
        ("C4:99999999999", "after the colon"),
        ("x . . .", "“x” strikes an instrument at its own pitch, and this one has none: write a note, or give the instrument freq"),
    ] {
        let e = read(text).unwrap_err();
        assert!(e.contains(says), "“{text}”\n  says: {e}\n  not:  {says}");
    }
}

// ---- the same music everywhere

/// The four tunes from their first note through one round, and the medley of tests/data/medley.lua (what a game says
/// of its music while it plays): how many samples, and their hash. A change to the synthesizer, to the composer or to
/// a tune shows here; if it is meant, listen (the `music` example writes the files), then put the new numbers in.
const GOLDEN: [(&str, usize, u64); 5] = [
    ("calm", 2_116_864, 0x0b48_eac4_4f0a_8c72),
    ("danger", 2_228_224, 0x5bc6_19fb_afe7_3999),
    ("title", 1_831_824, 0x66d1_4a0c_acbb_935c),
    ("victory", 840_000, 0x4b24_bb35_f8a7_0dd7),
    ("medley", 529_200, 0x4cb0_fbea_01c0_bd62),
];

fn medley() -> Vec<f32> {
    let data = |p: PathBuf| std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"Medley","width":64,"height":32}"#.to_vec());
    m.0.insert("scripts/songs.lua".into(), data(example("music-box/scripts/songs.lua")));
    m.0.insert("scripts/main.lua".into(), data(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/medley.lua"))));
    let mut rt = Runtime::load(Rc::new(m)).expect("the medley loads");
    let (mut music, mut out) = (None, vec![]);
    for _ in 0..720 {
        music = step(&mut rt, &[]).or(music);
        let mut block = [0.0f32; STEP];
        music.as_ref().expect("music from the first step").lock().pull(&mut block, 0);
        out.extend(block);
    }
    assert!(rt.take_log().is_empty());
    out
}

#[test]
fn the_same_music_as_ever() {
    let mut made: Vec<(String, Vec<f32>)> = tunes().into_iter().map(|(n, s)| (n, s.render(1, false))).collect();
    made.push(("medley".into(), medley()));
    let now: String = made.iter().map(|(n, s)| format!("    (\"{n}\", {}, 0x{:016x}),\n", s.len(), hash(s))).collect();
    let same = made.iter().zip(GOLDEN).all(|((n, s), g)| (n.as_str(), s.len(), hash(s)) == g);
    assert!(same && made.len() == GOLDEN.len(), "the music changed; it is now:\n{now}");
}

#[test]
fn blocks_of_any_size_are_the_same_song() {
    let all = tunes();
    let song = |n: &str| all.iter().find(|(name, _)| name == n).unwrap().1.clone();
    // 6 s with a change of everything on the way, at fixed samples
    let run = |sizes: &[usize]| {
        let mut p = Player::default();
        let mut out = vec![0.0f32; 264_600];
        let (mut at, mut i) = (0, 0);
        while at < out.len() {
            match at {
                0 => assert!(p.play("calm", &song("calm"), 0.0, false)),
                44_100 => assert_eq!(p.channel("pad", Some((0.2, 0.4))), Some(Ok(1.0))),
                66_150 => p.set_volume(0.6),
                88_200 => assert!(p.play("danger", &song("danger"), 0.5, true)),
                176_400 => assert!(p.play("title", &song("title"), 0.0, false)),
                220_500 => p.stop(0.6),
                _ => {}
            }
            p.begin();
            let to = (at / 22_050 + 1) * 22_050;
            let n = sizes[i % sizes.len()].min(to - at);
            p.render(&mut out[at..at + n]);
            at += n;
            i += 1;
        }
        out
    };
    let whole = run(&[22_050]);
    assert!(peak(&whole[..200_000]) > 0.01 && whole[250_000..].iter().all(|x| *x == 0.0));
    for sizes in [&[1][..], &[735], &[4096], &[128], &[3, 1000, 17, 256, 257]] {
        assert!(run(sizes) == whole, "in blocks of {sizes:?} it is another song");
    }
}

// ---- the loop

#[test]
fn each_round_is_the_round_before_and_the_seam_has_no_gap() {
    for (name, song) in tunes() {
        let (all, first) = song.samples();
        let (all, first) = (all as usize, first as usize);
        let round = all - first;
        let s = song.render(4, false);
        assert_eq!(s.len(), first + 4 * round, "{name}");
        assert!(s[first + round..first + 2 * round] == s[first + 2 * round..first + 3 * round], "{name}: the third round is not the second");
        // round the seam (60 ms each way) it is as loud as music is, and no sample jumps
        let w = 2646;
        let level = rms(&s);
        for k in 1..4 {
            let seam = first + k * round;
            let (before, after) = (rms(&s[seam - w..seam]), rms(&s[seam..seam + w]));
            assert!(before > level * 0.1 && after > level * 0.1, "{name}: a gap at the seam: {before:.4} and {after:.4} at a usual {level:.4}");
            assert!(bend(&s[seam - 8..seam + 8]) <= bend(&s[first..first + round]) * 1.0001, "{name}: a click at the seam");
            // no run of silence: nowhere more than 2 ms without a sound within 60 ms of the seam
            let quiet = s[seam - w..seam + w].split(|x| x.abs() > 1e-5).map(|q| q.len()).max().unwrap();
            assert!(quiet < 88, "{name}: {quiet} samples of silence at the seam");
        }
    }
    // what rings at the end of a round rings on into the next: a note on the last step dies away over the seam
    let tone = Tone { release: 0.5, ..steady(Wave::Triangle) };
    let song = one(tone, vec![note(15, 1, 440.0)], 1);
    let round = song.samples().0 as usize;
    let s = song.render(2, false);
    assert!(peak(&s[..1000]) == 0.0 && peak(&s[round..round + 1000]) > 0.02);
    assert!(bend(&s[round - 50..round + 50]) <= bend(&s[round - 4000..round - 1000]) * 1.05);
}

#[test]
fn a_song_without_a_loop_plays_once_and_one_may_go_back_to_a_later_place() {
    let tone = steady(Wave::Sine);
    let pattern = |name: &str, freq: f64| Pattern { name: name.into(), steps: 16, notes: vec![note(0, 16, freq)] };
    let make = |back| Arc::new(Song::new(240.0, 4, 4, vec![Instrument { name: "lead".into(), voices: vec![tone.clone()] }], vec![pattern("a", 220.0), pattern("b", 440.0)], vec![0, 1, 1], back).0);
    let bar = make(None).samples().0 as usize / 3;
    let mut p = Player::default();
    p.play("once", &make(None), 0.0, false);
    p.begin();
    let mut s = vec![0.0; bar * 4];
    p.render(&mut s);
    assert!((pitch(&s[2000..bar - 2000]) - 220.0).abs() < 0.1 && (pitch(&s[2 * bar + 2000..3 * bar - 2000]) - 440.0).abs() < 0.1);
    assert!(peak(&s[3 * bar..3 * bar + 500]) > 0.0 && s[3 * bar + 4000..].iter().all(|x| *x == 0.0), "its last note dies away, then nothing");
    assert!(p.idle() && p.now().is_none());
    // back to the second place: a b b | b b | b b
    let s = make(Some(1)).render(3, false);
    assert_eq!(s.len(), bar * 7);
    for k in 1..7 {
        assert!((pitch(&s[k * bar + 4000..(k + 1) * bar - 2000]) - 440.0).abs() < 0.1, "bar {k}");
    }
}

// ---- changes while it plays

#[test]
fn no_change_of_a_loudness_clicks() {
    // a held tone of 220 Hz bends by itself no more than (2π·220/44100)² of its height a sample; a cut from full to
    // nothing would bend by up to its whole height
    let song = one(steady(Wave::Sine), vec![note(0, 32, 220.0)], 2);
    let other = one(steady(Wave::Sine), vec![note(0, 32, 330.0)], 2);
    let own = UNIT * (2.0 * std::f64::consts::PI * 330.0 / SR).powi(2);
    let change = |what: &dyn Fn(&mut Player)| {
        let mut p = Player::default();
        p.play("a", &song, 0.0, false);
        p.begin();
        let mut s = vec![0.0f32; 40_000];
        p.render(&mut s[..20_100]); // (near the top of a wave: a cut here would be a jump)
        what(&mut p);
        p.begin();
        p.render(&mut s[20_100..]);
        s
    };
    let changes: [(&str, &dyn Fn(&mut Player), f64); 6] = [
        ("a channel to 0", &|p| assert_eq!(p.channel("lead", Some((0.0, 0.0))), Some(Ok(1.0))), 0.0),
        ("a channel to 0.3 in 0.1 s", &|p| assert_eq!(p.channel("lead", Some((0.3, 0.1))), Some(Ok(1.0))), 0.3),
        ("the volume to 0", &|p| p.set_volume(0.0), 0.0),
        ("a stop", &|p| p.stop(0.0), 0.0),
        ("another song at once", &|p| assert!(p.play("b", &other, 0.0, false)), 1.0),
        ("another song in 0.2 s", &|p| assert!(p.play("b", &other, 0.2, false)), 1.0),
    ];
    for (what, f, after) in changes {
        let s = change(f);
        assert!(bend(&s[19_000..]) < own * 2.5, "{what}: a bend of {:.6}, the tone's own is {own:.6}", bend(&s[19_000..]));
        let left = peak(&s[32_000..]) / UNIT;
        assert!((left - after).abs() < 0.01, "{what}: {left} is left, not {after}");
    }
    // back up again it goes from where it is
    let s = change(&|p| {
        p.channel("lead", Some((0.0, 0.05)));
        p.render(&mut [0.0; 700]);
        assert_eq!(p.channel("lead", Some((1.0, 0.05))), Some(Ok(0.0)));
    });
    assert!(peak(&s[32_000..]) / UNIT > 0.99);
}

#[test]
fn another_song_comes_in_on_the_bar_line_to_the_sample() {
    let a = one(steady(Wave::Sine), vec![note(0, 32, 220.0)], 2);
    let b = one(steady(Wave::Triangle), vec![note(0, 32, 330.0)], 2);
    let bar = 16 * a.step_len() as usize;
    let alone = a.render(1, false);
    let mut p = Player::default();
    p.play("a", &a, 0.0, false);
    p.begin();
    let mut s = vec![0.0f32; 2 * bar];
    p.render(&mut s[..30_000]);
    assert!(p.play("b", &b, 0.0, true));
    p.begin();
    assert_eq!(p.now().unwrap().song, "a");
    p.render(&mut s[30_000..bar]);
    assert!(s[..bar] == alone[..bar], "up to the bar line it is the song before");
    assert_eq!((p.now().unwrap().song.as_str(), p.now().unwrap().bar), ("a", 2), "on the line");
    p.render(&mut s[bar..]);
    assert_eq!(p.now().unwrap().song, "b");
    // from the bar line on: the new song from its first sample, and 30 ms of the old one going
    let fade = 1323;
    let new = b.render(1, false);
    assert!(s[bar + fade..2 * bar] == new[fade..bar], "the new song begins on the bar line");
    assert!(s[bar..bar + fade] != new[..fade], "the old one goes in 30 ms");

    // asked for again and again (a script that says it in every step) it is one song that plays on
    assert!(!p.play("b", &b, 0.0, false) && !p.play("b", &b, 0.0, true));
    // one that waits is forgotten when the song that plays is asked for again, or another
    assert!(p.play("a", &a, 0.0, true) && p.play("b", &b, 0.0, false));
    p.begin();
    p.render(&mut vec![0.0; 2 * bar]);
    assert_eq!(p.now().unwrap().song, "b");
}

#[test]
fn a_calm_song_turns_tense_channel_by_channel() {
    let (_, calm) = tunes().swap_remove(0);
    let tense: Vec<usize> = calm.instruments.iter().enumerate().filter(|(_, i)| ["pulse", "drum", "tick"].contains(&i.name.as_str())).map(|(i, _)| i).collect();
    assert_eq!(tense.len(), 3);
    // the song as if the three had no notes
    let mut bare = (*calm).clone();
    bare.patterns.iter_mut().for_each(|p| p.notes.retain(|n| !tense.contains(&n.chan)));
    let bare = Arc::new(bare).render(1, false);
    // turned off in the step the song is asked for, they are off from the first sample
    let mut rt = Runtime::load(Rc::new(DirSource(example("music-box")))).unwrap();
    step(&mut rt, &[]);
    let music = step(&mut rt, &["2"]).expect("the calm tune");
    let mut s = vec![0.0f32; STEP * 200];
    // (the title was asked for a step earlier and nothing of it has been heard: it stands on its bar line)
    music.lock().pull(&mut s, 0);
    assert_eq!(music.lock().now().unwrap().song, "calm");
    assert!(s[1323..] == bare[1323..s.len()], "the calm tune without the three");
    // "n" lets them in
    for _ in 0..2 {
        step(&mut rt, &["n"]);
        step(&mut rt, &[]);
    }
    assert_eq!(music.lock().channel("drum", None), Some(Ok(0.0)), "in and out again");
    step(&mut rt, &["n"]);
    let mut more = vec![0.0f32; STEP * 200];
    music.lock().pull(&mut more, 0);
    assert!(more != bare[s.len()..s.len() + more.len()] && rms(&more) > rms(&bare[s.len()..s.len() + more.len()]));
}

/// The effects over the music: each tune of the Music Box as loud as it is in a game, against the loudest 50 ms of
/// each built-in effect.
#[test]
fn the_effects_are_heard_over_the_music() {
    let w = 2205;
    let loudest = |s: &[f32]| {
        let mut s = s.to_vec();
        s.resize(s.len().max(w), 0.0);
        s.windows(w).step_by(50).map(rms).fold(0.0, f64::max)
    };
    let mut music = 0.0f64;
    for (name, song) in tunes() {
        let s = song.render(1, false);
        assert!(peak(&s) < 0.12 && peak(&s) > 0.03, "{name} peaks at {}", peak(&s));
        println!("{name}: loudest sample {:.3}, effective {:.1} dB", peak(&s), db(rms(&s)));
        music = music.max(rms(&s));
    }
    let mut over: Vec<(f64, &str)> = built_in_sounds().iter().map(|(n, c)| (db(loudest(&c.render(1.0)) / music), n.as_str())).collect();
    over.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("over the loudest tune: {}", over.iter().map(|(d, n)| format!("{n} {d:+.1} dB")).collect::<Vec<_>>().join(", "));
    let under: Vec<&str> = over.iter().filter(|(d, _)| *d < -0.5).map(|(_, n)| *n).collect();
    assert_eq!(under, ["step", "click"], "the two smallest effects alone are quieter than the music as a whole");
    assert!(over[8].0 > 3.0, "half of them stand 3 dB and more over it");
}

// ---- in a game

const SONG: &str = r#"music.define("a", { tempo = 120, instruments = { lead = { wave = "square" }, hat = { wave = "noise" } },
  patterns = { one = { lead = "C4:16 | E4:16", hat = "x . . . x . . . x . . . x . . ." }, two = { lead = "G4:16" } }, order = { "one", "two" } })
music.define("b", { instruments = { bass = {} }, patterns = { p = { bass = "C2:16" } } })
music.define("jingle", { instruments = { bell = { decay = 0.1, sustain = 0 } }, patterns = { p = { bell = "C5:16" } }, loop = false, tempo = 300 })
local function at() local n = music.now(); return n and table.concat({ n.song, n.pattern, n.place, n.bar, n.beat, n.step }, " ") or "nothing" end
"#;

#[test]
fn a_game_says_what_plays_and_sees_where_it_is() {
    // without a host (a shot, no sound device) the bars pass by the time of the game: 120 beats a minute are 30 steps
    // of the game a beat, 7.5 a step of the song
    let main = format!(
        "{SONG}
        local t = 0
        function init() print(at()) end
        function update()
          t = t + 1
          if t == 1 then music.play('a'); print(at()) end
          if t == 2 or t == 33 or t == 125 or t == 245 or t == 370 then print(at()) end
          if t == 380 then music.play('b', {{ at = 'bar' }}); print(at()) end
          if t == 485 then print(at()) end
          if t == 486 then music.play('jingle'); print(at()) end
          if t == 500 then print(at()) end
          if t == 560 then print(at()); music.play('a') end
          if t == 580 then music.stop({{ fade = 0.5 }}); print(at()) end
        end"
    );
    let mut rt = game(&main);
    for _ in 0..600 {
        step(&mut rt, &[]);
    }
    let log = rt.take_log();
    assert_eq!(
        log,
        ["nothing", "a one 1 1 1 1", "a one 1 1 1 1", "a one 1 1 2 5", "a one 1 2 1 17", "a two 2 1 1 1", "a one 1 1 1 2", "a one 1 1 1 3", "b p 1 1 1 1", "jingle p 1 1 1 1", "jingle p 1 1 2 5", "nothing", "nothing"],
        "{log:#?}"
    );

    // with a host it is what is heard: the samples it was given, less those it still has
    let mut rt = game(&format!("{SONG} function init() music.play('a') end function update() print(at()) end"));
    let music = step(&mut rt, &[]).expect("the music");
    let mut out = vec![0.0; 5513 * 6];
    assert!(music.lock().pull(&mut out, 0));
    rt.take_log();
    let heard = |rt: &mut Runtime| {
        step(rt, &[]);
        rt.take_log().pop().unwrap()
    };
    assert_eq!(heard(&mut rt), "a one 1 1 1 1", "six steps are made, none of them heard yet");
    music.lock().pull(&mut [], 5513 * 2);
    assert_eq!(heard(&mut rt), "a one 1 1 2 5", "two still to be heard: the fifth begins");
    // paused, the host asks for nothing, no step runs, and it stands
    rt.set_paused(true);
    for _ in 0..100 {
        rt.frame(1.0 / 60.0, &mut Input::default());
    }
    assert!(rt.take_log().is_empty());
    rt.set_paused(false);
    assert_eq!(heard(&mut rt), "a one 1 1 2 5");
}

#[test]
fn channels_volume_and_what_the_calls_give_back() {
    let main = format!(
        "{SONG}
        local t = 0
        function init() print(music.volume()) end
        function update()
          t = t + 1
          if t == 1 then
            print(music.channel('lead'))                       -- no song yet: nil, and not a word
            music.channel('lead', 1)
            music.play('a')
            print(music.channel('lead'), music.channel('lead', 0), music.channel('lead'))
            print(music.channel({{ 'lead', 'hat' }}, 0.5, {{ fade = 1 }}), music.channel('hat', 7), music.channel('hat'))
            music.channel('strings', 0)
            music.channel('strings', 0)
            music.play('c')
          end
          if t == 5 then print(music.volume(0.4), music.volume()) end
          if t == 9 then print(music.volume(1)) end
        end"
    );
    let mut rt = game(&main);
    step(&mut rt, &[]);
    assert_eq!(
        rt.take_log(),
        [
            "1",
            "nil",
            "music.channel: no song plays, so “lead” is no channel of it (music.play comes first)",
            "1\t1\t0",
            "0\t0.5\t1",
            "music.channel: “a” has no channel “strings” (it has hat, lead)",
            "music.play: there is no song “c” (there are a, b, jingle)",
        ]
    );
    assert!(rt.take_save().is_none(), "nothing to keep");
    // the music's volume is the player's setting, kept beside the sound's and with it through save.clear()
    (0..4).for_each(|_| drop(step(&mut rt, &[])));
    assert_eq!(rt.take_log(), ["1\t0.4"]);
    let kept = rt.take_save().expect("a save");
    assert_eq!(kept, r#"{"_sound":{"music":0.4,"muted":false,"volume":1.0}}"#);
    (0..4).for_each(|_| drop(step(&mut rt, &[])));
    assert_eq!(rt.take_save().as_deref(), Some("{}"), "at 1 again the save forgets it");
    let next = game(&format!("{SONG} function init() print(music.volume()); music.play('a'); save.clear() end"));
    next.load_save(&kept);
    let mut next = next;
    let music = step(&mut next, &[]).expect("the music");
    assert_eq!(next.take_log(), ["0.4"]);
    assert_eq!(next.take_save().as_deref(), Some(kept.as_str()));
    let mut quiet = vec![0.0f32; 20_000];
    music.lock().pull(&mut quiet, 0);
    let full = next.songs()[0].1.render(1, false);
    assert!(quiet.iter().zip(&full).all(|(q, f)| (q - f * 0.4).abs() < 1e-6), "at 0.4 from the first note");
}

#[test]
fn a_song_written_wrongly_is_an_error_with_its_line() {
    let song = |what: &str| format!("music.define(\"s\", {{ steps = 2, instruments = {{ lead = {{}}, hat = {{ wave = \"noise\" }} }}, {what} }})");
    for (code, says) in [
        (song(r#"patterns = { a = { lead = "C4 - E4 - G4 - -" } }"#), "music.define “s”: pattern a, lead: it has 7 steps, no whole number of bars (a bar of this song has 8"),
        (song(r#"patterns = { a = { lead = "C4:8 | E4 - - -" } }"#), "music.define “s”: pattern a, lead: bar 2 (“E4 - - -”) has 4 steps, and a bar of this song has 8"),
        (song(r#"patterns = { a = { lead = "x . . . x . . ." } }"#), "pattern a, lead: “x” strikes an instrument at its own pitch, and this one has none"),
        (song(r#"patterns = { a = { lead = "C4:24", hat = "x:8 | x:8" } }"#), "pattern a, hat: it has 2 bars and lead has 3: a shorter line starts over until the pattern ends, so it has to fit into it a whole number of times"),
        (song(r#"patterns = { a = { bass = "C4:8" } }"#), "pattern a: there is no instrument bass (the song has hat, lead)"),
        (song(r#"patterns = { a = { lead = { "C4" } } }"#), "the line of lead is a string of notes, “C4 - E4 .”, not a table"),
        (song(r#"patterns = { a = { "C4:8" } }"#), "each line stands under the name of its instrument (lead = \"C4 - E4 -\"), not under an integer"),
        (song(r#"patterns = { a = {} }"#), "pattern a: it has no steps"),
        (song(r#"patterns = {}"#), "a song needs at least one pattern"),
        (song(r#"patterns = { a = { lead = "C4:8" }, b = { lead = "C4:8" } }"#), "a song with several patterns needs order, their names as they follow each other"),
        (song(r#"patterns = { a = { lead = "C4:8" } }, order = { "a", "c" }"#), "place 2 of the order is “c”, and there is no such pattern (there are a)"),
        (song(r#"patterns = { a = { lead = "C4:8" } }, order = { "a", 1 }"#), "place 2 of the order is the name of a pattern, not an integer"),
        (song(r#"patterns = { a = { lead = "C4:8" } }, loop = 2"#), "loop is the place of the order the song goes back to after its end, 1 to 1, or false"),
        (song(r#"patterns = { a = { lead = "C4:8" } }, tempo = 0"#), "tempo is in beats a minute, from 30 to 300, not 0"),
        (song(r#"patterns = { a = { lead = "C4:8" } }, beats = 3.5"#), "beats is how many beats a bar has, a whole number from 1 to 16, not 3.5"),
        (song(r#"patterns = { a = { lead = "C4:8" } }, bpm = 120"#), "a song has no field “bpm” (it has tempo, beats, steps, instruments, patterns, order, loop)"),
        (r#"music.define("s", { patterns = {} })"#.into(), "a song needs instruments, each under its name"),
        (r#"music.define("s", { instruments = {}, patterns = {} })"#.into(), "a song needs at least one instrument"),
        (r#"music.define("s", { instruments = { { wave = "sine" } } })"#.into(), "each instrument stands under its name (lead = { wave = \"square\" }), not under an integer"),
        (r#"music.define("s", { instruments = { lead = { wave = "sinus" } } })"#.into(), "music.define “s”: instrument lead: there is no wave “sinus” (there are sine, triangle, sawtooth, square, noise)"),
        (r#"music.define("s", { instruments = { lead = { dur = 1 } } })"#.into(), "an instrument has no field “dur” (it has wave, vol, attack, decay, sustain, release, filter, tune, freq, to)"),
        (r#"music.define("s", { instruments = { lead = { to = 50 } } })"#.into(), "to is where the pitch slides from freq, so it needs freq beside it"),
        (r#"music.define("s", { instruments = { lead = "square" } })"#.into(), "an instrument is a table, { wave = \"square\", … }, not a string"),
        (r#"music.define("s", "C4 E4")"#.into(), "music.define “s”: a song is a table, { tempo = …, instruments = …, patterns = …, order = … }, not a string"),
        (r#"music.define("", {})"#.into(), "a song's name has 1 to 64 characters"),
        (r#"music.play("s", { fade = 1, when = "bar" })"#.into(), "music.play: what follows has no field “when” (it has fade, at)"),
        (r#"music.play("s", { at = "beat" })"#.into(), "music.play: at is “bar” (the next bar line of the song that plays) or “now”"),
        (r#"music.play("s", "bar")"#.into(), "music.play: what follows is { fade = …, at = … } or the fade in seconds, not a string"),
        (r#"music.stop({ at = "bar" })"#.into(), "music.stop: what follows has no field “at” (it has fade)"),
        (r#"music.channel(1, 0)"#.into(), "music.channel: a channel goes by the name of its instrument, not an integer"),
        (r#"music.channel("lead", "off")"#.into(), "music.channel: how loud is a number from 0 to 1, not a string"),
        (r#"music.volume(0/0)"#.into(), "music.volume: how loud is a number from 0 to 1, not one without a value"),
    ] {
        let mut rt = game(&format!("function init()\n{code}\nend"));
        rt.step(1.0 / 60.0, &Input::default());
        let e = rt.error.clone().unwrap_or_default();
        assert!(e.contains(says), "{code}\n  says: {e}\n  not:  {says}");
        assert!(e.contains("main.lua:2"), "{code}: no line in {e}");
        assert!(rt.take_sounds().is_empty());
    }
}

#[test]
fn what_a_song_overdoes_is_left_out_with_one_line_in_the_log() {
    let mut rt = game(
        r#"
        local function song(t) t.instruments = t.instruments or { lead = {} }; return t end
        function init()
          -- fourteen instruments, one of them with six voices, and lines for all of them
          local many, lines = {}, {}
          for i = 1, 14 do many["i" .. (10 + i)] = {}; lines["i" .. (10 + i)] = "C4:16" end
          many.i11 = { {}, {}, {}, {}, {}, {} }
          music.define("wide", song({ instruments = many, patterns = { a = lines } }))
          -- a chord of six, 100 bars, 300 places, 11 minutes, faint instruments
          music.define("thick", song({ patterns = { a = { lead = "C4+D4+E4+F4+G4+A4:16" } } }))
          music.define("long", song({ patterns = { a = { lead = ("C4:16 | "):rep(100) } } }))
          local order = {}
          for i = 1, 300 do order[i] = "a" end
          music.define("places", song({ patterns = { a = { lead = "C4:16" } }, order = order, tempo = 300 }))
          music.define("slow", song({ patterns = { a = { lead = "C4:16" } }, order = order, tempo = 30 }))
          music.define("faint", song({ instruments = { lead = { vol = 0.05 } }, patterns = { a = { lead = "C4:16" } } }))
          -- 70 patterns, and more notes than a song has
          local patterns = {}
          for i = 1, 70 do patterns["p" .. (100 + i)] = { lead = "C4:16" } end
          music.define("patterns", song({ patterns = patterns, order = { "p170", "p101" } }))
          local full = {}
          for i = 1, 9 do full["p" .. i] = { lead = ("C4+E4 "):rep(16 * 32) } end
          music.define("notes", song({ patterns = full, order = { "p1", "p9" } }))
          for i = 1, 30 do music.define("s" .. i, song({ patterns = { a = { lead = "C4:16" } } })) end
        end
        "#,
    );
    step(&mut rt, &[]);
    let log = rt.take_log();
    assert_eq!(
        log,
        [
            "music.define “wide”: instrument i11 has 6 voices; an instrument has 4 at most, the others are left out",
            "music.define “wide”: a song has 12 instruments at most; without i23, i24",
            "music.define “thick”: pattern a: a chord has 4 notes at most, the others are left out",
            "music.define “long”: pattern a has 100 bars; a pattern has 64 at most, the rest is cut",
            "music.define “places”: the order has 300 places; it has 256 at most, the rest is cut",
            "music.define “slow”: the order has 300 places; it has 256 at most, the rest is cut",
            "music.define “slow”: a song lasts 600 s at most before it starts over; the rest of its order is cut",
            "music.define “faint”: every instrument has a vol under 0.12, so the song is hardly heard; in music vol goes from 0 to 1 (usual: 0.5)",
            "music.define “patterns”: a song has 64 patterns at most; without p165, p166, p167, p168, p169, p170",
            "music.define “notes”: a song has 8192 notes at most in its patterns; the rest is left out",
            "music.define: a game defines 32 songs at most; “s25” is left out",
            "music.define: a game defines 32 songs at most; “s26” is left out",
            "music.define: a game defines 32 songs at most; “s27” is left out",
            "music.define: a game defines 32 songs at most; “s28” is left out",
            "music.define: a game defines 32 songs at most; “s29” is left out",
            "music.define: a game defines 32 songs at most; “s30” is left out",
        ],
        "{log:#?}"
    );
    let songs = rt.songs();
    let get = |n: &str| songs.iter().find(|(name, _)| name == n).unwrap().1.clone();
    assert_eq!((get("wide").instruments.len(), get("long").len(), get("places").order.len()), (12, 64 * 16, 256));
    assert!(get("slow").secs() <= 600.0 && get("slow").secs() > 590.0);
    assert_eq!(get("patterns").order.len(), 1);

    // too many voices at once: some notes are left out while there are, said once, and full scale is never reached
    let mut rt = game(&format!(
        r#"
        local loud = {{}}
        local lines = {{}}
        for i = 1, 12 do
          loud["i" .. i] = {{ {{ wave = "square", vol = 1, sustain = 1 }}, {{ wave = "square", vol = 1, sustain = 1 }}, {{ wave = "square", vol = 1, sustain = 1 }} }}
          lines["i" .. i] = "C3+C4+C5+C6:16"
        end
        music.define("wall", {{ instruments = loud, patterns = {{ a = lines }} }})
        music.play("wall")
        "#
    ));
    let music = step(&mut rt, &[]).expect("the wall");
    let mut s = vec![0.0f32; 88_200];
    music.lock().pull(&mut s, 0);
    assert!(peak(&s) > 0.7 && peak(&s) < 1.0, "{}", peak(&s));
    (0..3).for_each(|_| drop(step(&mut rt, &[])));
    let log = rt.take_log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].starts_with(&format!("music: more than {AT_ONCE} voices would sound at once; notes are left out while they do")), "{log:?}");
}

/// A script that asks for another song in every step, with long fades, and lines of nonsense: no crash, no sample out
/// of range, no pile of songs.
#[test]
fn nothing_a_script_does_breaks_it() {
    let mut rt = game(&format!("{SONG} local t = 0 function update() t = t + 1; music.play(t % 2 == 0 and 'a' or 'b', 30); music.channel('lead', t % 3 / 2, 5) end"));
    let mut music = None;
    let began = std::time::Instant::now();
    for _ in 0..1200 {
        music = step(&mut rt, &[]).or(music);
        let mut s = [0.0f32; STEP];
        music.as_ref().unwrap().lock().pull(&mut s, 0);
        assert!(s.iter().all(|x| x.is_finite() && x.abs() < 1.0));
    }
    assert!(began.elapsed().as_secs() < 20, "songs pile up");

    let words = ["C4", "-", ".", "x", "|", "E4+G4", "Bb3:4", "-:3", ".:16", "C4:0", "H2", ":", "C4:-1", "|", "+", "C4+", "é", "-:16384", "x:2", "||"];
    let mut rng = pxs_runtime::gfx::Rng::new(7);
    let (mut good, mut bad) = (0, 0);
    for i in 0..4000 {
        // (every other line of words that are fine by themselves)
        let most = if i % 2 == 0 { 9.0 } else { words.len() as f64 };
        let line: Vec<&str> = (0..1 + (rng.next() * 20.0) as usize).map(|_| words[(rng.next() * most) as usize]).collect();
        match read_line(&line.join(" "), 1 + (rng.next() * 8.0) as u32, i % 3 == 0) {
            Ok((notes, steps)) => {
                assert!(notes.iter().all(|n| n.step < steps && n.len >= 1), "{line:?}");
                good += 1;
            }
            Err(e) => {
                assert!(!e.is_empty());
                bad += 1;
            }
        }
    }
    assert!(good > 100 && bad > 100, "{good} read, {bad} refused");
}

// ---- the reference and the example

/// The song in docs/lua.md's section on music, and the calls it shows, run as they stand there.
#[test]
fn the_song_of_the_reference_runs() {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/lua.md")).expect("docs/lua.md");
    let part = &md[md.find("\n## Music\n").expect("a section on music")..];
    let part = &part[..part[4..].find("\n## ").map_or(part.len(), |i| i + 4)];
    let blocks: Vec<&str> = part.split("```lua\n").skip(1).map(|b| &b[..b.find("```").unwrap()]).collect();
    let song = blocks.iter().find(|b| b.contains("music.define(")).expect("a song");
    let mut rt = game(song);
    let mut music = None;
    let mut s = vec![];
    for _ in 0..600 {
        music = step(&mut rt, &[]).or(music);
        let mut block = [0.0f32; STEP];
        if let Some(m) = &music {
            m.lock().pull(&mut block, 0);
        }
        s.extend(block);
    }
    assert!(rt.take_log().is_empty());
    assert!(rms(&s) > 0.003 && peak(&s) < 0.12, "{} {}", rms(&s), peak(&s));
    let secs = rt.songs()[0].1.secs();
    assert!((30.0..=60.0).contains(&secs), "it lasts {secs} s");
    // the other blocks, each in a game that has that song
    for b in blocks.iter().filter(|b| *b != song && !b.contains("…")) {
        let mut rt = game(&format!("{song}\nfunction init()\n{b}\nend"));
        step(&mut rt, &[]);
        assert!(rt.take_log().iter().all(|l| !l.starts_with("music")), "{b}");
    }
    // and the limits it names are the runtime's
    use pxs_runtime::music::*;
    for want in [format!("{CHANNELS} instruments"), format!("{VOICES} voices"), format!("{CHORD} notes"), format!("{PATTERNS} patterns"), format!("{BARS} bars"), format!("{PLACES} places"), format!("{NOTES} notes"), format!("{} minutes", SONG_SECS / 60.0), "32 songs".into(), format!("{AT_ONCE} voices")] {
        assert!(part.contains(&want), "docs/lua.md does not name the limit “{want}”");
    }
}

/// examples/music-box: each tune on its key, the channels, the change at the bar line, and the picture of it.
#[test]
fn the_music_box_plays_the_four_tunes() {
    let mut rt = Runtime::load(Rc::new(DirSource(example("music-box")))).expect("examples/music-box loads");
    let first = step(&mut rt, &[]).expect("it begins with the title");
    let mut buf = vec![0.0f32; STEP];
    let mut run = |rt: &mut Runtime, keys: &[&str], steps: usize| {
        for i in 0..steps {
            step(rt, if i == 0 { keys } else { &[] });
            first.lock().pull(&mut buf, 0);
        }
        first.lock().now()
    };
    assert_eq!(run(&mut rt, &[], 1).unwrap().song, "title");
    for (key, song) in [("4", "victory"), ("3", "danger"), ("2", "calm"), ("1", "title")] {
        assert_ne!(run(&mut rt, &[key], 2).unwrap().song, song, "it waits for the bar line");
        assert_eq!(run(&mut rt, &[], 200).unwrap().song, song);
    }
    // a channel off and on by its key, by the cursor, and by a tap on its name
    assert_eq!(first.lock().channel("lead", None), Some(Ok(1.0)));
    run(&mut rt, &["q"], 1);
    assert_eq!(first.lock().channel("lead", None), Some(Ok(0.0)));
    run(&mut rt, &["space"], 1);
    assert_eq!(first.lock().channel("lead", None), Some(Ok(1.0)));
    rt.step(1.0 / 60.0, &Input { mouse: (20.0, 95.0), mouse_down: true, ..Default::default() });
    assert_eq!(first.lock().channel("arp", None), Some(Ok(0.0)));
    // at once instead of at the bar line, an effect over it, stop and go
    run(&mut rt, &["b"], 1);
    assert_eq!(run(&mut rt, &["3"], 3).unwrap().song, "danger");
    rt.step(1.0 / 60.0, &Input::default());
    rt.take_sounds();
    let mut x = Input::default();
    x.key_down("x");
    rt.step(1.0 / 60.0, &x);
    assert!(matches!(&rt.take_sounds()[..], [SoundEvent::Cue { name, .. }] if name == "powerup"));
    assert_eq!(run(&mut rt, &["0"], 60), None);
    assert_eq!(run(&mut rt, &["0"], 3).unwrap().song, "danger");
    // its picture, with every tune in it
    let mut f = pxs_runtime::Frame::new(384, 216);
    for key in ["1", "2", "3", "4"] {
        run(&mut rt, &[key], 90);
        rt.render(&mut f);
    }
    assert_eq!(rt.error, None);
    assert_eq!(rt.take_log(), [""; 0]);
}

/// `music.speed`: the same song in half the time, bar by bar, at its own pitch; 1 is the song as it always was.
#[test]
fn the_music_goes_faster_without_going_higher() {
    let song = r#"music.define("s", { tempo = 120, beats = 4, steps = 1, instruments = { a = { wave = "square", sustain = 1 } }, patterns = { p = { a = "A4 - A4 -" } } })"#;
    let bars = |speed: &str| {
        let mut rt = game(&format!("{song} function init() {speed} music.play('s') end function update() last = now now = music.now() if last and now and now.beat ~= last.beat then print(now.beat) end end"));
        (0..241).for_each(|_| rt.step(1.0 / 60.0, &Input::default()));
        assert_eq!(rt.error, None);
        rt.take_log().len()
    };
    let (plain, one, two, half) = (bars(""), bars("music.speed(1)"), bars("music.speed(2)"), bars("music.speed(0.5)"));
    assert!(plain == one && (7..=8).contains(&one) && (15..=16).contains(&two) && (3..=4).contains(&half), "{plain} {one} {two} {half}");
    // the pitch: as many waves in a second
    let waves = |speed: &str| {
        let mut rt = game(&format!("{song} function init() {speed} music.play('s') end"));
        let music = step(&mut rt, &[]).expect("music");
        let mut out = vec![0.0f32; RATE as usize / 8];
        assert!(music.lock().pull(&mut out, 0));
        out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    };
    let (a, b) = (waves(""), waves("music.speed(2)"));
    assert!(a.abs_diff(b) <= 2 && (50..=58).contains(&a), "440 Hz: {a} and {b} waves");
    let mut rt = game("function init() print(music.speed()) print(music.speed(1.5)) print(music.speed()) music.speed('fast') end");
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.take_log()[..3], ["1", "1", "1.5"]);
    assert!(rt.error.unwrap().contains("music.speed"));
}
