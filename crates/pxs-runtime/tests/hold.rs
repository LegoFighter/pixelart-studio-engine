//! Sounds held (`sound.hold`) and the side a sound comes from: the samples a host gets, that nothing a game says of them
//! is heard as a click, what ends them, and what happens to more than there may be.

use pxs_runtime::hold::Held;
use pxs_runtime::synth::{ears, RATE};
use pxs_runtime::{Input, MemSource, Runtime, SoundEvent};
use std::rc::Rc;

const STEP: f32 = 1.0 / 60.0;

fn game(main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br#"{"name":"Hold","width":16,"height":16,"sounds":{"hit":"sounds/hit.wav"}}"#.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    Runtime::load(Rc::new(m)).unwrap()
}

/// The samples of a second and a half of the game, asked for as a host does: a step, then what it lasts.
struct Heard {
    rt: Runtime,
    held: Option<Held>,
    all: Vec<[f32; 2]>,
}

impl Heard {
    fn new(main: &str) -> Heard {
        Heard { rt: game(main), held: None, all: vec![] }
    }

    /// `n` pictures a second, `secs` seconds; whether anything was held at the end.
    fn hear(&mut self, a_second: u32, secs: f32) -> bool {
        let mut some = false;
        for _ in 0..(secs * a_second as f32).round() as u32 {
            for _ in 0..60 / a_second {
                self.rt.step(STEP, &Input::default());
            }
            assert_eq!(self.rt.error, None);
            for e in self.rt.take_sounds() {
                if let SoundEvent::Hold { held } = e {
                    self.held = Some(held);
                }
            }
            let mut out = vec![[0.0f32; 2]; (RATE / a_second) as usize];
            some = self.held.as_ref().is_some_and(|h| h.lock().pull(&mut out));
            self.all.extend(out);
        }
        some
    }

    fn ear(&self, ear: usize) -> Vec<f64> {
        self.all.iter().map(|s| s[ear] as f64).collect()
    }
}

fn power(s: &[f64]) -> f64 {
    (s.iter().map(|x| x * x).sum::<f64>() / s.len() as f64).sqrt()
}

/// How much of it is at `hz`, over a few short windows.
fn at_pitch(s: &[f64], hz: f64) -> f64 {
    s.chunks_exact(1024)
        .map(|w| {
            let turn = |f: fn(f64) -> f64| w.iter().enumerate().map(|(i, x)| x * f(std::f64::consts::TAU * hz * i as f64 / RATE as f64)).sum::<f64>();
            turn(f64::sin).powi(2) + turn(f64::cos).powi(2)
        })
        .sum()
}

/// How often it goes up through 0 in a second: a tone's pitch.
fn pitch(s: &[f64]) -> f64 {
    s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64 / s.len() as f64 * RATE as f64
}

const WIND: &str = r#"
function init()
  w = sound.hold({ { wave = "noise", filter = { freq = 600, q = 0.8 }, vol = 0.05 }, { wave = "sine", freq = 90, vol = 0.02 } }, { side = -0.3 })
end
function update() w:set{ volume = 1 + math.sin(game.time * 3), pitch = 1 + game.time / 4, side = math.sin(game.time), filter = 500 + game.time * 300, over = 0.2 } end
"#;

// The samples are the same each time, and however many are asked for at once.
#[test]
fn the_same_samples_in_pieces_of_any_size() {
    let held = || {
        let mut h = Heard::new(WIND);
        h.hear(60, 0.5);
        (h.held.unwrap(), h.all)
    };
    let ((a, first), (b, again)) = (held(), held());
    assert!(first == again && first.iter().any(|s| s[0] != 0.0));
    let mut whole = vec![[0.0f32; 2]; 20_000];
    a.lock().pull(&mut whole);
    let mut parts = vec![];
    for n in [1, 63, 64, 65, 1, 1000, 128, 2, 4096, 700].into_iter().cycle() {
        let mut p = vec![[0.0f32; 2]; n];
        b.lock().pull(&mut p);
        parts.extend(p);
        if parts.len() >= whole.len() {
            break;
        }
    }
    assert!(parts[..whole.len()] == whole[..]);
}

// Whatever a game says from picture to picture, a held tone stays a smooth curve: no sample leaves the line through the two
// before it by more than the tone itself does. A jump of a hundredth of its loudness would.
#[test]
fn nothing_a_game_says_is_a_click() {
    for a_second in [60, 30, 20] {
        let mut h = Heard::new(
            r#"
            local rng, n = math.rng(5), 0
            function update()
              n = n + 1
              if n == 1 then w = sound.hold({ wave = "sine", freq = 200, vol = 0.4 }, { over = 0 }) end
              if n % 3 == 0 then w:set{ volume = rng:pick({ 0, 0.2, 1 }), side = rng:range(-1, 1), pitch = rng:range(0.5, 1.5), over = rng:pick({ 0, 0.01, 0.03, 0.2 }) } end
              if n % 40 == 0 and n < 150 then w:stop(rng:pick({ 0, 0.05 })) w = sound.hold({ wave = "sine", freq = 200, vol = 0.4 }, { over = 0 }) end
              if n == 150 then sound.hold() end
            end"#,
        );
        assert!(!h.hear(a_second, 3.0), "all of them came to an end");
        for ear in 0..2 {
            let s = h.ear(ear);
            assert!(power(&s) > 0.05);
            // (two sounds at most, at up to 300 Hz and 0.4 × √2 in one ear, each with a gain that turns a corner)
            let bend = std::f64::consts::TAU * 300.0 / RATE as f64;
            let most = 2.0 * 0.4 * std::f64::consts::SQRT_2 * (bend * bend + 2.0 * bend / 441.0 + 1.0 / 441.0);
            let worst = s.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f64::max);
            assert!(worst <= most, "{a_second} a second, ear {ear}: {worst} of {most}");
        }
    }
}

#[test]
fn volume_pitch_side_and_band_go_where_they_are_sent() {
    let mut h = Heard::new(
        r#"
        function init()
          tone = sound.hold({ wave = "sine", freq = 400, vol = 0.1 }, { volume = 0.5 })
        end
        function update()
          if game.time > 0.95 and not up then up = true tone:set{ volume = 1, pitch = 2, side = 1, over = 0.5 } end
        end"#,
    );
    h.hear(60, 2.0);
    let (l, r) = (h.ear(0), h.ear(1));
    let at = |t: f64| (t * RATE as f64) as usize;
    let (early, late) = (at(0.3)..at(0.9), at(1.6)..at(2.0));
    assert!(l == r || l[..at(0.9)] == r[..at(0.9)], "the middle is the same in both ears");
    assert!((power(&l[early.clone()]) - 0.05 / std::f64::consts::SQRT_2).abs() < 1e-4);
    assert!((pitch(&l[early]) - 400.0).abs() < 3.0);
    // (all the way to the right: nothing left of it in the left ear, and together as loud as in the middle)
    assert!((power(&r[late.clone()]) - 0.1).abs() < 1e-4, "{}", power(&r[late.clone()]));
    assert!(power(&l[late.clone()]) < 1e-9);
    assert!((pitch(&r[late]) - 800.0).abs() < 3.0);

    // a band of noise: `filter` is its middle in Hz, `pitch` moves it too, and q makes it narrow
    let mut h = Heard::new(
        r#"
        function init() n = sound.hold({ { wave = "noise", filter = 500, vol = 0.1 }, { wave = "noise", filter = { freq = 1000, q = 20 }, vol = 0 } }, { filter = { freq = 600, q = 12 } }) end
        function update()
          if game.time > 0.95 and not up then up = true n:set{ filter = 1500 } end
          if game.time > 1.95 and not high then high = true n:set{ pitch = 2 } end
        end"#,
    );
    h.hear(60, 3.0);
    let s = h.ear(0);
    for (from, to, hz) in [(0.3, 0.9, 600.0), (1.3, 1.9, 1500.0), (2.3, 3.0, 3000.0)] {
        let s = &s[at(from)..at(to)];
        let (below, is, above) = (at_pitch(s, hz / 1.4), at_pitch(s, hz), at_pitch(s, hz * 1.4));
        assert!(is > 15.0 * below && is > 15.0 * above, "{hz} Hz: {below} {is} {above}");
    }
}

#[test]
fn a_sound_held_ends_when_it_is_stopped_and_all_of_them_with_the_game() {
    // stopped in half a second: it falls that long, and then there is nothing to ask for
    let mut h = Heard::new("function init() w = sound.hold({ wave = 'sine', freq = 300 }) end function update() if game.time > 0.45 then w:stop(0.5) w:set{ volume = 8 } end end");
    assert!(h.hear(60, 0.9));
    assert!(!h.hear(60, 0.2));
    let s = h.ear(0);
    let at = |t: f64| (t * RATE as f64) as usize;
    let half = power(&s[at(0.7)..at(0.76)]) / power(&s[at(0.3)..at(0.4)]);
    assert!((half - 0.5).abs() < 0.06, "{half}");
    assert!(s[at(1.0)..].iter().all(|x| *x == 0.0));

    for end in ["sound.hold()", "game.quit()"] {
        let mut h = Heard::new(&format!("function init() for i = 1, 5 do sound.hold({{ wave = 'noise' }}) end end function update() if game.time > 0.45 then {end} end end"));
        assert!(h.hear(60, 0.4), "{end}");
        assert!(!h.hear(60, 0.3), "{end}");
    }
    // an error of the game's, in a step or in its picture
    for part in ["update", "draw"] {
        let mut rt = game(&format!("function init() sound.hold({{ wave = 'noise' }}) end n = 0 function {part}() n = n + 1 if n == 3 then error('stop') end end"));
        rt.step(STEP, &Input::default());
        let held = rt.take_sounds().into_iter().find_map(|e| if let SoundEvent::Hold { held } = e { Some(held) } else { None }).unwrap();
        let mut out = [[0.0; 2]; 735];
        assert!(held.lock().pull(&mut out));
        assert_eq!(held.lock().held(), 1);
        for _ in 0..3 {
            rt.step(STEP, &Input::default());
        }
        assert!(rt.error.is_some());
        assert_eq!(held.lock().held(), 0, "{part}");
    }
}

#[test]
fn what_is_too_much_is_left_out_with_one_line_in_the_log() {
    let mut rt = game(
        r#"
        all = {}
        function init()
          for i = 1, 12 do all[i] = sound.hold({ { wave = "sine", freq = 100 * i }, {}, {}, {}, {} }) end
        end
        function update() all[12]:set{ volume = 2 } all[12]:stop() sound.hold({}) end"#,
    );
    rt.step(STEP, &Input::default());
    assert_eq!(rt.error.as_deref().map(|e| e.contains("a tone needs freq")), Some(true));

    let mut rt = game(
        r#"
        all = {}
        function init()
          local n = { wave = "noise" }
          for i = 1, 12 do all[i] = sound.hold({ { wave = "sine", freq = 100 * i }, n, n, n, n }) end
        end
        function update() all[12]:set{ volume = 2 } all[12]:stop() sound.hold({}) end"#,
    );
    for _ in 0..5 {
        rt.step(STEP, &Input::default());
    }
    assert_eq!(rt.error, None);
    assert_eq!(
        rt.take_log(),
        [
            "sound.hold: a held sound has 4 voices at most; the other 1 are left out",
            "sound.hold: 8 sounds are held already, and no more fit; one is left out (end one with its stop, or all with sound.hold())",
            "sound.hold: a sound without voices makes no sound",
        ]
    );
    let held = rt.take_sounds().into_iter().filter_map(|e| if let SoundEvent::Hold { held } = e { Some(held) } else { None }).collect::<Vec<_>>();
    assert_eq!((held.len(), held[0].lock().held()), (8, 8));

    // a new one each step, the one before ended slowly: those that fade are hurried on, none is cut off
    let mut h = Heard::new("function update() if w then w:stop(3) end w = sound.hold({ wave = 'sine', freq = 120, vol = 0.02 }, { over = 0.01 }) end");
    h.hear(60, 2.0);
    let worst = h.ear(0).windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    assert!(worst < 20.0 * 0.02 * (std::f64::consts::TAU * 120.0 / RATE as f64 + 1.0 / 441.0), "{worst}");
}

#[test]
fn a_held_sound_written_wrongly_is_an_error_with_its_line() {
    for (call, says) in [
        ("sound.hold({ wave = 'noise', dur = 2 })", "sound.hold: a held voice has no field “dur” (it has wave, freq, vol, filter)"),
        ("sound.hold('wind')", "sound.hold: a held sound is a list of voices, { { wave = …, freq = … }, … }, not a string"),
        ("sound.hold({ wave = 'noise' }, { loud = 1 })", "sound.hold: a held sound has no field “loud” (it has volume, pitch, side, filter, over)"),
        ("sound.hold({ wave = 'noise' }):set(1)", "a held sound's set: it takes { volume = …, pitch = …, side = …, filter = …, over = … }, not"),
        ("sound.hold({ wave = 'noise' }):set{ filter = 'low' }", "filter is the middle of a band in Hz"),
        ("sound.sfx('hit', { sied = 1 })", "what follows the cue has no field “sied” (it has pitch, volume, jitter, side)"),
    ] {
        let mut rt = game(&format!("function init()\n{call}\nend"));
        rt.step(STEP, &Input::default());
        let e = rt.error.unwrap_or_default();
        assert!(e.contains(says) && e.contains("main.lua:2"), "{call}: {e}");
    }
    // (numbers that are none change nothing)
    let mut rt = game("function init() local w = sound.hold({ wave = 'noise' }, { over = 0/0 }) w:set{ volume = 0/0, pitch = 1/0, side = -9, filter = 0, over = -1 } w:stop(1/0) end");
    rt.step(STEP, &Input::default());
    assert_eq!(rt.error, None);
}

// Muted, a game's held sounds begin and go on: the host turns them down with everything, and they are there again after.
#[test]
fn a_muted_game_goes_on_holding() {
    let mut rt = game("function init() sound.mute(true) sound.hold({ wave = 'noise' }) end");
    rt.step(STEP, &Input::default());
    assert!(matches!(&rt.take_sounds()[..], [SoundEvent::Volume { volume: 0.0 }, SoundEvent::Hold { held }] if held.lock().held() == 1));
}

// A sound from a side is the same samples with a side beside them, and never louder than full scale in the nearer ear;
// one without a side is what it always was.
#[test]
fn sounds_come_from_a_side() {
    let mut rt = game(
        r#"function init()
          sound.sfx("jump")
          sound.sfx("jump", { side = 0 })
          sound.sfx("jump", { side = -0.6 })
          sound.synth({ wave = "sine", freq = 200, dur = 0.2, vol = 1 }, { side = 7, volume = 8 })
          sound.play("hit", 0.5, { side = 0.25 })
          sound.play("hit", 0.5, { side = 0/0 })
        end"#,
    );
    rt.step(STEP, &Input::default());
    assert_eq!(rt.error, None);
    let s = rt.take_sounds();
    let of = |i: usize| match &s[i] {
        SoundEvent::Cue { pcm, volume, side, .. } => (pcm.clone(), *volume, *side),
        other => panic!("{other:?}"),
    };
    assert_eq!((of(0).1, of(0).2), (1.0, 0.0));
    assert!(s[1] == s[0]);
    assert!(Rc::ptr_eq(&of(2).0, &of(0).0) && of(2).1 == 1.0 && of(2).2 == -0.6);
    let (pcm, volume, side) = of(3);
    assert_eq!(side, 1.0);
    assert!((volume as f64 * pcm.peak as f64 * ears(1.0).1 - 1.0).abs() < 1e-6, "as loud as it can be, and no louder");
    assert!(matches!(&s[4], SoundEvent::Play { side: 0.25, volume: 0.5, .. }) && matches!(&s[5], SoundEvent::Play { side: 0.0, .. }));

    assert_eq!(ears(0.0), (1.0, 1.0));
    for i in -10..=10 {
        let (l, r) = ears(i as f64 / 10.0);
        assert!((l * l + r * r - 2.0).abs() < 1e-9 && l >= -1e-12 && r >= -1e-12);
        assert!((l - r) * i as f64 <= 0.0, "a side to the right is louder there");
    }
}

/// The samples of the scenes in data/held.lua, two seconds each as a host asks for them picture by picture: their hash.
/// `node crates/pxs-web/check-held.mjs` holds the web player's against the same.
const GOLDEN: [(&str, u64); 3] = [
    ("wind", 0x6dee_e1a3_8993_88ec),
    ("engine", 0x3f43_a5df_bfa6_4a29),
    ("crowd", 0x8e48_3c3e_928d_754a),
];

#[test]
fn what_is_held_is_the_same_on_every_machine() {
    let mut is = vec![];
    for (name, _) in GOLDEN {
        let mut h = Heard::new(&format!("SCENE = \"{name}\"\n{}", include_str!("data/held.lua")));
        h.hear(60, 2.0);
        assert!(power(&h.ear(0)) > 0.01 && power(&h.ear(1)) > 0.01 && h.rt.take_log().is_empty());
        // (FNV-1a over each picture's samples, those of the left ear and then those of the right)
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for picture in h.all.chunks(735) {
            for ear in 0..2 {
                for b in picture.iter().flat_map(|s| s[ear].to_le_bytes()) {
                    hash = (hash ^ b as u64).wrapping_mul(0x100_0000_01b3);
                }
            }
        }
        is.push((name, hash));
    }
    assert!(is == GOLDEN, "{}", is.iter().map(|(n, h)| format!("(\"{n}\", {h:#018x}) ")).collect::<String>());
}
