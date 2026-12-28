//! The synthesizer, proven by measuring what it renders, since nobody listens in a test: each wave's pitch (by its
//! zero crossings and by a small Fourier sum), its length, its loudest sample and the silence it ends in; the rise,
//! the hold and the fall of the loudness; where a slide starts and ends; what the band-pass lets through and holds
//! back; that a cue never clips; that the same cue is the same samples (golden hashes of the sixteen effects of our
//! small pixel games, so a later change is noticed); the limits; and that a call in a fixed step is one cue. Those
//! sixteen, which pixelcore brings, are held against the numbers of the originals (pixel-core's `RetroAudio.play`), and
//! the sixteen built in against the rule that makes them soft.

use pxs_runtime::synth::{wav, Biquad, Cue, Voice, Wave, FLAT, FLOOR, MAX_AT_ONCE, MAX_SECS, MAX_VOICES, RATE};
use pxs_runtime::{built_in_sounds, DirSource, Input, MemSource, Runtime, SoundEvent};
use std::f64::consts::PI;
use std::rc::Rc;

const SR: f64 = RATE as f64;

// ---- measuring

fn voice(wave: Wave, freq: f64, to: Option<f64>, dur: f64, vol: f64, attack: f64, decay: f64) -> Voice {
    Voice::new(wave, freq, to, dur, vol, Some(attack), Some(decay), 0.0, None).unwrap()
}

fn render(v: Voice) -> Vec<f32> {
    Cue { voices: vec![v] }.render(1.0)
}

fn peak(s: &[f32]) -> f64 {
    s.iter().fold(0.0f64, |m, x| m.max(x.abs() as f64))
}

fn rms(s: &[f32]) -> f64 {
    (s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / s.len().max(1) as f64).sqrt()
}

/// Where the samples cross zero going up, as places between two samples.
fn crossings(s: &[f32]) -> Vec<f64> {
    (1..s.len()).filter(|&i| s[i - 1] < 0.0 && s[i] >= 0.0).map(|i| i as f64 - s[i] as f64 / (s[i] as f64 - s[i - 1] as f64)).collect()
}

/// The pitch of a steady tone: the cycles between its first and last upward crossing, by the time they took.
fn pitch(s: &[f32]) -> f64 {
    let c = crossings(s);
    assert!(c.len() > 2, "too few crossings to tell a pitch");
    (c.len() - 1) as f64 * SR / (c[c.len() - 1] - c[0])
}

/// How strong the part of `s` at `freq` is: the amplitude a sine of that frequency would have (one term of a
/// Fourier sum; exact when `s` holds whole cycles).
fn at(s: &[f32], freq: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in s.iter().enumerate() {
        let a = 2.0 * PI * freq * i as f64 / SR;
        re += *x as f64 * a.cos();
        im += *x as f64 * a.sin();
    }
    2.0 * (re * re + im * im).sqrt() / s.len() as f64
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// FNV-1a over the samples' bits: the golden hash of a cue.
fn hash(s: &[f32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.iter().flat_map(|x| x.to_le_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

// ---- the waves

/// 441 Hz is 100 samples a cycle: a steady stretch of whole cycles measures exactly.
#[test]
fn every_wave_sounds_at_its_pitch_for_its_length_and_ends_in_silence() {
    // (the first overtone's strength for a wave of height 1: the Fourier series of each shape)
    let waves = [(Wave::Sine, 1.0), (Wave::Triangle, 8.0 / (PI * PI)), (Wave::Sawtooth, FLAT * 2.0 / PI), (Wave::Square, FLAT * 4.0 / PI)];
    for (wave, first) in waves {
        let s = render(voice(wave, 441.0, None, 0.5, 0.5, 0.01, 0.05));
        assert_eq!(s.len(), 22_050, "{wave:?}: half a second");
        let steady = &s[2_000..19_000]; // (level: after the rise, before the fall; 170 whole cycles)
        assert!((pitch(steady) - 441.0).abs() < 0.05, "{wave:?}: {} Hz by its zero crossings", pitch(steady));
        let strength = at(steady, 441.0);
        assert!((strength / (0.5 * first) - 1.0).abs() < 0.01, "{wave:?}: its ground tone is {strength}, not {}", 0.5 * first);
        // nothing stands at pitches that are not its own
        for other in [300.0, 441.0 * 1.5, 441.0 * 2.5] {
            assert!(at(steady, other) < strength * 0.01, "{wave:?}: something at {other} Hz");
        }
        // its overtones: a sine has none, a triangle and a square the odd ones, a sawtooth all
        let (second, third) = (at(steady, 882.0) / strength, at(steady, 1323.0) / strength);
        match wave {
            Wave::Sine => assert!(second < 1e-4 && third < 1e-4, "a sine with overtones: {second} {third}"),
            Wave::Triangle => assert!(second < 1e-3 && (third - 1.0 / 9.0).abs() < 0.002, "a triangle's overtones: {second} {third}"),
            Wave::Square => assert!(second < 1e-3 && (third - 1.0 / 3.0).abs() < 0.005, "a square's overtones: {second} {third}"),
            Wave::Sawtooth => assert!((second - 0.5).abs() < 0.005 && (third - 1.0 / 3.0).abs() < 0.005, "a sawtooth's overtones: {second} {third}"),
            Wave::Noise => unreachable!(),
        }
        // the loudest sample: a sine and a triangle reach their volume, a square and a sawtooth stand under it by
        // FLAT (as loud as a browser's, whose wave tables overshoot at each edge) and never go over
        let top = peak(&s);
        match wave {
            Wave::Sine | Wave::Triangle => assert!((top - 0.5).abs() < 0.001, "{wave:?} peaks at {top}"),
            _ => assert!(top <= 0.5 * FLAT * 1.001 && top > 0.5 * FLAT * 0.97, "{wave:?} peaks at {top}"),
        }
        // the end: down at the floor, and it got there steadily
        assert!((s[s.len() - 1].abs() as f64) <= FLOOR * 1.01, "{wave:?} ends at {}", s[s.len() - 1]);
        assert!(peak(&s[s.len() - 44..]) < 0.5 * 0.002, "{wave:?}: its last millisecond is not quiet");
        assert_eq!(s[0], 0.0, "{wave:?} starts at zero");
    }
}

#[test]
fn noise_has_no_pitch_and_is_the_same_every_time() {
    let s = render(voice(Wave::Noise, 0.0, None, 1.0, 0.6, 0.0, 0.001));
    assert_eq!(s.len(), 44_100);
    let level = &s[..43_000];
    let mean = level.iter().map(|x| *x as f64).sum::<f64>() / level.len() as f64;
    assert!(mean.abs() < 0.01, "noise leans to one side: {mean}");
    // (numbers spread evenly from -0.6 to 0.6 have an effective value of 0.6 / √3)
    assert!((rms(level) / (0.6 / 3f64.sqrt()) - 1.0).abs() < 0.02, "{}", rms(level));
    assert!(peak(level) > 0.59 && peak(level) <= 0.6);
    // no pitch stands out: every one is far under the whole
    for f in [100.0, 441.0, 1000.0, 3000.0, 8000.0, 15000.0] {
        assert!(at(level, f) < 0.03, "noise with a tone at {f} Hz: {}", at(level, f));
    }
    assert_eq!(s, render(voice(Wave::Noise, 0.0, None, 1.0, 0.6, 0.0, 0.001)), "the same noise again");
    // two bursts in one cue are not the same burst: they do not simply double
    let two = Cue { voices: vec![voice(Wave::Noise, 0.0, None, 1.0, 0.3, 0.0, 0.001); 2] }.render(1.0);
    assert!((rms(&two[..43_000]) / (0.3 * 2f64.sqrt() / 3f64.sqrt()) - 1.0).abs() < 0.03, "{}", rms(&two[..43_000]));
}

// ---- the loudness

/// The loudness of a sine of 11025 Hz at a moment. Such a sine is four samples a cycle, 0, 1, 0 and -1 times its
/// loudness, so the largest of the four samples round the moment is the envelope there.
const FOUR: f64 = 11_025.0;
fn loudness(s: &[f32], secs: f64) -> f64 {
    let i = (secs * SR).round() as usize;
    peak(&s[i.saturating_sub(2)..(i + 2).min(s.len())])
}

#[test]
fn the_loudness_rises_in_a_line_holds_and_falls_by_the_same_ratio() {
    // 0.1 s up, 0.1 s level, 0.2 s down
    let s = render(voice(Wave::Sine, FOUR, None, 0.4, 0.8, 0.1, 0.2));
    let near = |got: f64, want: f64| (got / want - 1.0).abs() < 0.01;
    for (t, want) in [(0.025, 0.2), (0.05, 0.4), (0.075, 0.6)] {
        assert!(near(loudness(&s, t), want), "rising: {} at {t} s, not {want}", loudness(&s, t));
    }
    for t in [0.11, 0.15, 0.19] {
        assert!(near(loudness(&s, t), 0.8), "level: {} at {t} s", loudness(&s, t));
    }
    // falling from 0.8 to the floor (0.0001): after each quarter of the fall, the same ratio lower
    let ratio = (FLOOR / 0.8f64).powf(0.25);
    for (n, t) in [(1, 0.25), (2, 0.30), (3, 0.35)] {
        let want = 0.8 * ratio.powi(n);
        assert!(near(loudness(&s, t), want), "falling: {} at {t} s, not {want}", loudness(&s, t));
    }
    assert!(peak(&s[s.len() - 4..]) < FLOOR * 1.01 && peak(&s[s.len() - 4..]) > FLOOR * 0.99, "it ends at the floor: {}", peak(&s[s.len() - 4..]));
    assert!((peak(&s) - 0.8).abs() < 1e-6, "{}", peak(&s));
}

#[test]
fn a_tone_and_a_burst_of_noise_are_shaped_as_in_our_games() {
    // RetroAudio.tone: 12 ms up from the floor, then down over all the rest
    let s = render(Voice::tone(FOUR, 0.2, Wave::Sine, 0.09, None, 0.0).unwrap());
    assert_eq!(s.len(), 8820);
    assert!((loudness(&s, 0.006) / 0.045 - 1.0).abs() < 0.01, "{}", loudness(&s, 0.006));
    assert!((loudness(&s, 0.012) / 0.09 - 1.0).abs() < 0.01, "{}", loudness(&s, 0.012));
    assert!((peak(&s) / 0.09 - 1.0).abs() < 0.002, "{}", peak(&s));
    let half = 0.09 * (FLOOR / 0.09f64).sqrt(); // (half way down in time is the geometric middle)
    assert!((loudness(&s, 0.012 + 0.094) / half - 1.0).abs() < 0.01, "{}", loudness(&s, 0.106));
    // a tone shorter than 48 ms rises for a quarter of it
    let short = render(Voice::tone(FOUR, 0.02, Wave::Sine, 0.09, None, 0.0).unwrap());
    assert!((loudness(&short, 0.0025) / 0.045 - 1.0).abs() < 0.02, "{}", loudness(&short, 0.0025));
    assert!((loudness(&short, 0.005) / 0.09 - 1.0).abs() < 0.02, "{}", loudness(&short, 0.005));
    // RetroAudio.noise: at once at its loudest, then down
    let n = render(Voice::new(Wave::Noise, 0.0, None, 0.1, 0.5, None, None, 0.0, None).unwrap());
    assert!(peak(&n[..200]) > 0.4, "noise begins at once: {}", peak(&n[..200]));
    assert!(peak(&n[2205..2405]) < 0.5 * (FLOOR / 0.5f64).sqrt() * 1.05, "half way it is far down: {}", peak(&n[2205..2405]));
    assert!(peak(&n[n.len() - 44..]) < FLOOR * 2.0);
}

// ---- the slide

#[test]
fn a_slide_starts_at_one_pitch_and_ends_at_the_other() {
    for (from, to) in [(300.0f64, 1200.0f64), (580.0, 220.0), (240.0, 560.0)] {
        let s = render(voice(Wave::Sine, from, Some(to), 0.5, 0.5, 0.0, 0.0));
        let c = crossings(&s);
        // the pitch between two crossings, held against the slide's law at the moment between them: by the same
        // ratio in the same time
        let law = |at: f64| from * (to / from).powf(at / (0.5 * SR));
        let (mut worst, mut seen) = (0.0f64, 0);
        for w in c.windows(2) {
            let got = SR / (w[1] - w[0]);
            worst = worst.max((got / law((w[0] + w[1]) / 2.0) - 1.0).abs());
            seen += 1;
        }
        assert!(seen > 80 && worst < 0.003, "{from} to {to}: off by {worst} over {seen} cycles");
        let (first, last) = (SR / (c[1] - c[0]), SR / (c[c.len() - 1] - c[c.len() - 2]));
        assert!((first / from - 1.0).abs() < 0.02, "it starts at {first} Hz, not {from}");
        assert!((last / to - 1.0).abs() < 0.02, "it ends at {last} Hz, not {to}");
    }
    // without `to` the pitch stays; a `to` of 20 Hz or less is no slide either (RetroAudio's rule)
    let flat = render(voice(Wave::Sine, 441.0, None, 0.5, 0.5, 0.0, 0.0));
    assert!((pitch(&flat) - 441.0).abs() < 0.05);
    assert_eq!(render(voice(Wave::Sine, 441.0, Some(15.0), 0.5, 0.5, 0.0, 0.0)), flat);
}

// ---- the delay

#[test]
fn a_voice_with_a_delay_starts_after_exact_silence() {
    let alone = render(voice(Wave::Square, 441.0, None, 0.1, 0.5, 0.0, 0.1));
    let mut late = voice(Wave::Square, 441.0, None, 0.1, 0.5, 0.0, 0.1);
    late.delay = 0.25;
    let s = render(late.clone());
    assert_eq!(s.len(), 11_025 + 4410);
    assert!(s[..11_025].iter().all(|x| *x == 0.0), "silence before it");
    assert_eq!(&s[11_025..], &alone[..], "then the voice as it is");
    // a cue of two: the first, and the second on top of it from its moment on
    let first = voice(Wave::Sine, 300.0, None, 0.4, 0.2, 0.0, 0.4);
    let both = Cue { voices: vec![first.clone(), late] }.render(1.0);
    let one = render(first);
    assert_eq!(both.len(), 17_640);
    assert_eq!(&both[..11_025], &one[..11_025]);
    for i in 0..4410 {
        assert!((both[11_025 + i] - (one[11_025 + i] + alone[i])).abs() < 1e-6);
    }
}

// ---- the band-pass

/// How much of a steady tone at `freq` a band-pass lets through, from its formulas (Web Audio's): the size of
/// H(z) = (b0 - b0·z⁻²) / (1 + a1·z⁻¹ + a2·z⁻²) on the unit circle.
fn passes(band: f64, q: f64, freq: f64) -> f64 {
    let w0 = 2.0 * PI * band / SR;
    let alpha = w0.sin() / (2.0 * q);
    let (b0, a1, a2) = (alpha / (1.0 + alpha), -2.0 * w0.cos() / (1.0 + alpha), (1.0 - alpha) / (1.0 + alpha));
    let w = 2.0 * PI * freq / SR;
    let num = ((b0 - b0 * (2.0 * w).cos()).powi(2) + (b0 * (2.0 * w).sin()).powi(2)).sqrt();
    let den = ((1.0 + a1 * w.cos() + a2 * (2.0 * w).cos()).powi(2) + (a1 * w.sin() + a2 * (2.0 * w).sin()).powi(2)).sqrt();
    num / den
}

#[test]
fn the_band_pass_lets_its_band_through_and_holds_back_what_is_above_and_below() {
    // a steady sine through a band at 1000 Hz (Q 1.2): at the band's middle, two octaves under it, two over it
    let through = |freq: f64, band: Option<(f64, f64)>| {
        let v = Voice::new(Wave::Sine, freq, None, 1.0, 0.5, Some(0.0), Some(0.0), 0.0, band).unwrap();
        let s = render(v);
        at(&s[22_050..44_100], freq) // (the second half: whole cycles, the filter long settled)
    };
    for (freq, least, most) in [(250.0, -14.0, -12.5), (1000.0, -0.01, 0.01), (4000.0, -14.5, -13.0)] {
        let got = through(freq, Some((1000.0, 1.2))) / through(freq, None);
        let want = passes(1000.0, 1.2, freq);
        assert!((got / want - 1.0).abs() < 0.002, "{freq} Hz: {got} gets through, the formulas say {want}");
        assert!(db(got) > least && db(got) < most, "{freq} Hz: {} dB", db(got));
    }
    // a narrower band (a higher Q) holds back more; a wider one less
    let (narrow, wide) = (through(250.0, Some((1000.0, 6.0))), through(250.0, Some((1000.0, 0.5))));
    assert!(narrow < through(250.0, Some((1000.0, 1.2))) * 0.3 && wide > through(250.0, Some((1000.0, 1.2))) * 1.8);

    // noise through the band, as our games use it: what is left lies round the band's middle
    let burst = |band: f64| render(Voice::new(Wave::Noise, 0.0, None, 2.0, 1.0, Some(0.0), Some(0.0), 0.0, Some((band, 1.2))).unwrap());
    let power = |s: &[f32], lo: f64, hi: f64| {
        // (the mean square strength over many pitches of a stretch)
        let n = 60;
        (0..n).map(|i| at(&s[..44_100], lo + (hi - lo) * i as f64 / n as f64).powi(2)).sum::<f64>() / n as f64
    };
    let s = burst(1000.0);
    let (below, inside, above) = (power(&s, 200.0, 300.0), power(&s, 900.0, 1100.0), power(&s, 3600.0, 4400.0));
    assert!(10.0 * (inside / below).log10() > 9.0, "below the band: only {} dB quieter", 10.0 * (inside / below).log10());
    assert!(10.0 * (inside / above).log10() > 9.0, "above the band: only {} dB quieter", 10.0 * (inside / above).log10());
    // a higher band is a brighter noise: more of it crosses zero
    let (low, high) = (crossings(&burst(420.0)).len(), crossings(&burst(2400.0)).len());
    assert!(high as f64 > low as f64 * 2.0, "{low} and {high} crossings");
    // the filter itself, one sample in: its first answer is b0
    let mut f = Biquad::bandpass(1000.0, 1.2);
    let alpha = (2.0 * PI * 1000.0 / SR).sin() / 2.4;
    assert!((f.run(1.0) - alpha / (1.0 + alpha)).abs() < 1e-12);
}

// ---- the limit of the mix

#[test]
fn a_cue_never_clips_and_keeps_its_shape() {
    let one = voice(Wave::Sine, 441.0, None, 0.2, 1.0, 0.01, 0.1);
    let alone = render(one.clone());
    assert!((peak(&alone) - 1.0).abs() < 1e-4);
    // sixteen at full volume on top of each other would reach 16: turned down as a whole, to exactly full scale
    let loud = Cue { voices: vec![one; 16] }.render(1.0);
    assert!(peak(&loud) <= 1.0 && peak(&loud) > 0.9999, "{}", peak(&loud));
    for (a, b) in loud.iter().zip(&alone) {
        assert!((a - b / peak(&alone) as f32).abs() < 1e-5, "its shape changed");
    }
    // a cue that stays within full scale is left as it is: the sum of its voices
    let quiet = Cue { voices: vec![voice(Wave::Sine, 441.0, None, 0.2, 0.3, 0.01, 0.1), voice(Wave::Triangle, 882.0, None, 0.2, 0.3, 0.01, 0.1)] };
    let sum: Vec<f32> = render(quiet.voices[0].clone()).iter().zip(render(quiet.voices[1].clone())).map(|(a, b)| a + b).collect();
    for (a, b) in quiet.render(1.0).iter().zip(&sum) {
        assert!((a - b).abs() < 1e-6);
    }
    // nothing else gets out of range either: no number, no voice count
    let wild = Voice::new(Wave::Square, 1e9, Some(-5.0), 1e9, 1e9, Some(1e9), Some(-1.0), 1e9, Some((1e9, 1e9))).unwrap();
    let s = Cue { voices: vec![wild; 40] }.render(9.0);
    assert!(s.len() <= (MAX_SECS * SR) as usize && s.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
}

// ---- the same cue, the same samples

/// The sixteen effects of our small pixel games at pitch 1: how many samples, and their hash. They are what those games
/// have always played, so nothing here changes: neither the synthesizer nor the numbers in `pixelcore.lua`.
const GOLDEN: [(&str, usize, u64); 16] = [
    ("jump", 5733, 0x6786954e41be0844),
    ("land", 2646, 0x44f3428c0f5a0cc9),
    ("shoot", 3528, 0x64564a581fe570c8),
    ("hit", 4851, 0x25db283aec705e07),
    ("parry", 7497, 0xf3cc195ce210dc24),
    ("pickup", 6836, 0x2214809539ad6abd),
    ("chime", 14994, 0x26ad322f105ed157),
    ("powerup", 13230, 0x4ded7ca59073bbfe),
    ("click", 1543, 0xe1753e33add79a18),
    ("step", 1102, 0x57031147f90a33fc),
    ("splash", 7056, 0x1ca1f27cb5fdccf3),
    ("shatter", 6615, 0x9d1cedf56e3183aa),
    ("rewind", 9261, 0x3f99eb8befc83441),
    ("alarm", 9702, 0x9b181a94bd70a3c7),
    ("win", 19184, 0xc2b6b8c369f6b2da),
    ("lose", 20507, 0x918f89705e848339),
];

/// A game on pixelcore's shell: `audio:play` gives it the sixteen those games have, sample for sample, whatever the
/// Engine itself plays by these names. A name the game defines is the game's, whether it said so before the shell or after.
#[test]
fn a_game_on_pixelcore_has_the_sixteen_of_our_small_games() {
    let names: Vec<String> = GOLDEN.iter().map(|(n, ..)| format!("{n:?}")).collect();
    let mut rt = game(&format!(
        r#"
        local pc, names, n = require("pixelcore"), {{ {} }}, 0
        function init()
          pc.shell({{ slug = "t", title = "T", controls = {{}}, width = 64, height = 32, onDraw = function() end, onStep = function(dt, keys, audio)
            n = n + 1
            if names[n] then audio:play(names[n]) end
            if n == 17 then for _, pitch in ipairs({{ 0.4, 1.05, 2.4 }}) do audio:play("jump", pitch) end end
          end }})
        end
        "#,
        names.join(", ")
    ));
    let mut step = || {
        rt.step(1.0 / 60.0, &Input::default());
        assert_eq!(rt.error, None);
        cues(&rt)
    };
    let mut now = String::new();
    for ((name, len, want), (_, calls)) in GOLDEN.iter().zip(ORIGINALS) {
        let heard = step();
        assert_eq!((heard.len(), heard[0].0.as_str(), heard[0].2), (1, *name, 1.0));
        assert_eq!(heard[0].1, Cue { voices: calls.iter().map(|c| as_voice(*c)).collect() }.render(1.0), "{name}: not the numbers of the original");
        if (heard[0].1.len(), hash(&heard[0].1)) != (*len, *want) {
            now.push_str(&format!("    (\"{name}\", {}, 0x{:016x}),\n", heard[0].1.len(), hash(&heard[0].1)));
        }
    }
    assert!(now.is_empty(), "the effects of our small games changed:\n{now}");
    // at other pitches too (the lowest, a usual one, the highest)
    let at_pitch: Vec<u64> = step().iter().map(|c| hash(&c.1)).collect();
    assert_eq!(at_pitch, [0x9421f07217c92130, 0x8869a9a4c45593fe, 0xa7840c111f673ebc], "jump at 0.4, 1.05 and 2.4: {at_pitch:#018x?}");

    let mut rt = game(
        r#"
        local own = { wave = "sine", freq = 441, dur = 0.1 }
        sound.define("hit", own)
        local pc = require("pixelcore")
        function init()
          pc.shell({ slug = "t", title = "T", controls = {}, width = 64, height = 32, onDraw = function() end, onStep = function(dt, keys, audio)
            audio:play("hit") audio:play("land") audio:play("click")
          end })
          sound.define("land", own)
          sound.define("jump", pc.SOUNDS.jump)
        end
        "#,
    );
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    let own = Cue { voices: vec![Voice::tone(441.0, 0.1, Wave::Sine, 0.09, None, 0.0).unwrap()] }.render(1.0);
    let heard = cues(&rt);
    assert!(heard[0].1 == own && heard[1].1 == own, "what the game defined itself stays its own");
    assert_eq!(hash(&heard[2].1), GOLDEN[8].2);
}

/// Whoever wants one of them in a game of another kind takes it out of the library, as docs/lua.md says; to look at the
/// list changes nothing.
#[test]
fn a_game_takes_an_old_effect_out_of_pixelcore() {
    let mut rt = game(
        r#"
        local old = require("pixelcore").SOUNDS
        function init()
          sound.define("jump", old.jump)
          sound.sfx("jump") sound.sfx("hit")
        end
        "#,
    );
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    let heard = cues(&rt);
    assert_eq!(hash(&heard[0].1), GOLDEN[0].2);
    assert_eq!(heard[1].1, built_in_sounds()[3].1.render(1.0), "the others are the Engine's");
}

#[test]
fn pitch_moves_every_frequency_and_leaves_the_length() {
    let tone = |from: f64, to: f64| Cue { voices: vec![voice(Wave::Sawtooth, from, Some(to), 0.2, 0.3, 0.01, 0.1)] };
    assert_eq!(tone(220.0, 440.0).render(2.0), tone(440.0, 880.0).render(1.0), "twice the pitch is twice each frequency");
    let burst = |band: f64| Cue { voices: vec![Voice::noise(0.2, 0.3, band, 0.0).unwrap()] };
    assert_eq!(burst(1000.0).render(1.5), burst(1500.0).render(1.0), "the band of a noise burst moves along");
    assert_eq!(tone(220.0, 440.0).render(2.0).len(), tone(220.0, 440.0).render(0.5).len());
    let s = Cue { voices: vec![voice(Wave::Sine, 441.0, None, 0.5, 0.5, 0.0, 0.0)] }.render(2.0);
    assert!((pitch(&s) - 882.0).abs() < 0.1);
    // a pitch that is none plays as written; a tone stays at 40 Hz or above, as in our games
    let plain = tone(220.0, 440.0);
    assert_eq!(plain.render(f64::NAN), plain.render(1.0));
    assert_eq!(plain.render(-3.0), plain.render(1.0));
    let low = Cue { voices: vec![voice(Wave::Sine, 60.0, None, 0.5, 0.5, 0.0, 0.0)] }.render(0.4);
    assert!((pitch(&low) - 40.0).abs() < 0.2, "{}", pitch(&low));
}

#[test]
fn a_wav_file_is_sixteen_bits_mono() {
    let w = wav(&[0.0, 1.0, -1.0, 0.5, 2.0], RATE);
    assert_eq!(w.len(), 44 + 10);
    assert_eq!(&w[..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + 10);
    assert_eq!(&w[8..16], b"WAVEfmt ");
    assert_eq!((u16::from_le_bytes([w[20], w[21]]), u16::from_le_bytes([w[22], w[23]])), (1, 1), "PCM, one channel");
    assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 44_100);
    assert_eq!(u16::from_le_bytes([w[34], w[35]]), 16);
    assert_eq!(&w[36..40], b"data");
    let data: Vec<i16> = w[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    assert_eq!(data, [0, 32767, -32767, 16384, 32767]);
}

// ---- the sixteen effects of our small pixel games, and their originals

#[derive(Clone, Copy, Debug, PartialEq)]
enum Call {
    /// `tone(freq, dur, wave, gain, slideTo, delay)`
    Tone(f64, f64, Wave, f64, Option<f64>, f64),
    /// `noise(dur, gain, filterFreq, delay)`
    Noise(f64, f64, f64, f64),
}
use Call::{Noise, Tone};
use Wave::{Sawtooth, Sine, Square, Triangle};

/// pixel-core's `RetroAudio.play(kind)`, call for call as `packages/pixel-core/src/audio.ts` has them at pitch 1
/// (copied by hand; `the_effects_against_pixel_cores_source` reads them from the file itself). `Voice::tone` and
/// `Voice::noise` give each the shape it has there: up for 12 ms or a quarter (noise: at once), then down to the end, a band of
/// Q 1.2 round a noise burst and no filter on a tone.
const ORIGINALS: [(&str, &[Call]); 16] = [
    ("jump", &[Tone(240.0, 0.13, Square, 0.05, Some(560.0), 0.0)]),
    ("land", &[Noise(0.05, 0.05, 420.0, 0.0), Tone(110.0, 0.06, Triangle, 0.07, Some(65.0), 0.0)]),
    ("shoot", &[Tone(580.0, 0.08, Square, 0.045, Some(220.0), 0.0)]),
    ("hit", &[Noise(0.09, 0.08, 700.0, 0.0), Tone(170.0, 0.11, Sawtooth, 0.06, Some(60.0), 0.0)]),
    ("parry", &[Tone(720.0, 0.11, Triangle, 0.09, Some(1340.0), 0.0), Tone(1080.0, 0.15, Sine, 0.07, Some(1620.0), 0.02)]),
    ("pickup", &[Tone(520.0, 0.07, Triangle, 0.075, Some(780.0), 0.0), Tone(780.0, 0.1, Triangle, 0.075, Some(1040.0), 0.055)]),
    ("chime", &[Tone(523.25, 0.34, Sine, 0.085, None, 0.0), Tone(1046.5, 0.22, Triangle, 0.035, None, 0.01)]),
    (
        "powerup",
        &[Tone(330.0, 0.08, Triangle, 0.07, Some(440.0), 0.0), Tone(440.0, 0.09, Triangle, 0.07, Some(660.0), 0.07), Tone(660.0, 0.16, Triangle, 0.08, Some(880.0), 0.14)],
    ),
    ("click", &[Tone(420.0, 0.035, Triangle, 0.06, Some(320.0), 0.0)]),
    ("step", &[Noise(0.025, 0.03, 900.0, 0.0)]),
    ("splash", &[Noise(0.16, 0.07, 1600.0, 0.0), Tone(300.0, 0.12, Sine, 0.05, Some(150.0), 0.0)]),
    (
        "shatter",
        &[Noise(0.14, 0.09, 2400.0, 0.0), Tone(860.0, 0.09, Square, 0.04, Some(240.0), 0.0), Tone(620.0, 0.12, Triangle, 0.05, Some(180.0), 0.03)],
    ),
    ("rewind", &[Tone(240.0, 0.18, Sawtooth, 0.045, Some(740.0), 0.0), Tone(360.0, 0.18, Triangle, 0.05, Some(920.0), 0.03)]),
    ("alarm", &[Tone(440.0, 0.1, Sawtooth, 0.055, Some(320.0), 0.0), Tone(320.0, 0.12, Sawtooth, 0.055, Some(220.0), 0.1)]),
    (
        "win",
        &[
            Tone(523.25, 0.18, Triangle, 0.08, None, 0.0),
            Tone(659.25, 0.18, Triangle, 0.08, None, 0.085),
            Tone(783.99, 0.18, Triangle, 0.08, None, 2.0 * 0.085),
            Tone(1046.5, 0.18, Triangle, 0.08, None, 3.0 * 0.085),
        ],
    ),
    (
        "lose",
        &[
            Tone(330.0, 0.18, Sawtooth, 0.045, None, 0.0),
            Tone(293.66, 0.18, Sawtooth, 0.045, None, 0.095),
            Tone(246.94, 0.18, Sawtooth, 0.045, None, 2.0 * 0.095),
            Tone(196.0, 0.18, Sawtooth, 0.045, None, 3.0 * 0.095),
        ],
    ),
];

/// A call of the original as the voice it is here.
fn as_voice(c: Call) -> Voice {
    match c {
        Tone(freq, dur, wave, gain, slide, delay) => Voice::tone(freq, dur, wave, gain, slide, delay).unwrap(),
        Noise(dur, gain, band, delay) => Voice::noise(dur, gain, band, delay).unwrap(),
    }
}

/// `ORIGINALS` against the file itself, where it is at hand:
///
///   PIXEL_CORE_AUDIO=<…>/packages/pixel-core/src/audio.ts cargo test -p pxs-runtime --test synth -- --ignored
///
/// It reads the calls of `play(kind)` out of the TypeScript (pitch 1).
#[test]
#[ignore = "needs pixel-core's audio.ts: PIXEL_CORE_AUDIO=<path>"]
fn the_effects_against_pixel_cores_source() {
    let path = std::env::var("PIXEL_CORE_AUDIO").expect("PIXEL_CORE_AUDIO names audio.ts");
    let src = std::fs::read_to_string(&path).expect("audio.ts");
    let body = &src[src.find("play(kind: SfxKind").expect("play(kind)")..];
    // a number as the file writes it: `240 * p`, `0.13`, `undefined`, `i * 0.085`
    let number = |text: &str, i: usize, f: f64| -> Option<f64> {
        let t = text.trim().trim_end_matches("* p").trim();
        match t {
            "undefined" => None,
            "f" => Some(f),
            _ => match t.strip_prefix("i * ") {
                Some(step) => Some(i as f64 * step.parse::<f64>().expect(text)),
                None => Some(t.parse::<f64>().unwrap_or_else(|_| panic!("a number: {text}"))),
            },
        }
    };
    let tone = |args: &str, i: usize, f: f64| {
        let a: Vec<&str> = args.split(',').collect();
        let wave = Wave::named(a[2].trim().trim_matches('"')).expect(args);
        Tone(number(a[0], i, f).unwrap(), number(a[1], i, f).unwrap(), wave, number(a[3], i, f).unwrap(), a.get(4).and_then(|x| number(x, i, f)), a.get(5).and_then(|x| number(x, i, f)).unwrap_or(0.0))
    };
    let mut read: Vec<(String, Vec<Call>)> = vec![];
    for case in body.split("case \"").skip(1) {
        let name = case[..case.find('"').unwrap()].to_string();
        let block = &case[..case.find("break;").expect("break")];
        let mut calls = vec![];
        if let Some(each) = block.find("].forEach(") {
            let list = &block[block.find('[').unwrap() + 1..each];
            let args = &block[block.find("this.tone(").unwrap() + 10..];
            let args = &args[..args.find(");").unwrap()];
            for (i, f) in list.split(',').map(|x| x.trim().parse::<f64>().expect(list)).enumerate() {
                calls.push(tone(args, i, f));
            }
        } else {
            for part in block.split("this.").skip(1) {
                let args = &part[part.find('(').unwrap() + 1..part.find(");").unwrap()];
                if part.starts_with("tone(") {
                    calls.push(tone(args, 0, 0.0));
                } else if part.starts_with("noise(") {
                    let a: Vec<&str> = args.split(',').collect();
                    calls.push(Noise(number(a[0], 0, 0.0).unwrap(), number(a[1], 0, 0.0).unwrap(), number(a[2], 0, 0.0).unwrap(), a.get(3).and_then(|x| number(x, 0, 0.0)).unwrap_or(0.0)));
                }
            }
        }
        read.push((name, calls));
    }
    assert_eq!(read.len(), 16, "sixteen effects in {path}");
    for ((name, calls), (mine, ours)) in read.iter().zip(ORIGINALS) {
        assert_eq!((name.as_str(), calls.as_slice()), (mine, ours));
    }
}

// ---- the sixteen built in

/// How much there is round 6 kHz, in dB beside the whole: a band-pass three times over lets nothing else through.
fn hiss(s: &[f32]) -> f64 {
    let mut high = [(); 3].map(|_| Biquad::bandpass(6000.0, 1.0));
    let left: Vec<f32> = s.iter().map(|x| high.iter_mut().fold(*x as f64, |x, f| f.run(x)) as f32).collect();
    db(rms(&left) / rms(s))
}

/// They are soft, all of them, as the sounds of our large games are (their own rule: no hiss, no click, no bare saw or
/// square): the numbers say so, and what comes out is measured as well.
#[test]
fn the_built_in_effects_are_soft() {
    let all = built_in_sounds();
    let names: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, GOLDEN.map(|(n, ..)| n), "the same names as ever, in the same order");
    let mut loud = vec![];
    for (name, cue) in all {
        assert!(cue.voices.len() <= 5, "{name}: {} voices, and only {MAX_AT_ONCE} sound at once", cue.voices.len());
        for v in &cue.voices {
            assert!(v.attack >= 0.005, "{name}: a voice begins within {} s, which clicks", v.attack);
            match (v.wave, v.filter) {
                (Wave::Noise, Some((band, q))) => assert!(band <= 1700.0 && q >= 1.3, "{name}: noise at {band} Hz, q {q}, hisses"),
                (Wave::Sine | Wave::Triangle, None) => assert!(v.vol <= 0.06, "{name}: a tone as loud as {}", v.vol),
                _ => panic!("{name}: a bare {}", v.wave.name()),
            }
        }
        let s = cue.render(1.0);
        assert_eq!(s, cue.render(1.0), "{name}: rendered twice, two results");
        assert!(cue.secs() <= 0.9 && peak(&s) <= 0.1, "{name}: {} s, up to {}", cue.secs(), peak(&s));
        // its first two milliseconds are not yet half as loud as it gets
        assert!(peak(&s[..88]) < 0.5 * peak(&s), "{name} begins like a click: {} of {}", peak(&s[..88]), peak(&s));
        // what lies high up is next to nothing beside the whole
        // (of the ones before 2026-12-28 the hard ones came to -23 to -13 dB)
        assert!(hiss(&s) < -23.5, "{name}: {} dB of hiss", hiss(&s));
        loud.push((name == "step" || name == "click", db(s.windows(2205.min(s.len())).step_by(50).map(rms).fold(0.0, f64::max)), name));
    }
    // one family: what is heard all the time is the quietest, and of the others none stands out
    let of = |small: bool| loud.iter().filter(move |l| l.0 == small).map(|l| l.1);
    let (least, most) = (of(false).fold(0.0, f64::min), of(false).fold(-99.0, f64::max));
    assert!(most - least < 6.0, "{} dB between the loudest and the quietest: {loud:?}", most - least);
    assert!(of(true).all(|l| l < least), "a step or a click as loud as the rest: {loud:?}");
}

/// docs/lua.md lists the sixteen with their numbers: each row is what the effect is.
#[test]
fn the_reference_lists_the_sixteen_with_their_numbers() {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/lua.md")).expect("docs/lua.md");
    let n = |x: f64| format!("{}", (x * 1000.0).round() / 1000.0);
    let mut missing = vec![];
    for (name, cue) in built_in_sounds() {
        let voices: Vec<String> = cue
            .voices
            .iter()
            .map(|v| {
                let what = match v.filter {
                    Some((band, _)) => format!("noise in a band at {} Hz", n(band)),
                    None => format!("{} {}{} Hz", v.wave.name(), n(v.freq), v.to.map_or(String::new(), |t| format!(" → {}", n(t)))),
                };
                format!("{what}, {} s, {}{}", n(v.dur), n(v.vol), if v.delay > 0.0 { format!(", after {} s", n(v.delay)) } else { String::new() })
            })
            .collect();
        let row = format!("| `{name}` | {} |", voices.join("; "));
        if !md.contains(&row) {
            missing.push(row);
        }
    }
    assert!(missing.is_empty(), "docs/lua.md does not have the rows\n{}", missing.join("\n"));
}

// ---- in a game

fn game(main: &str) -> Runtime {
    let mut m = MemSource::default();
    m.0.insert("game.json".into(), br##"{"name":"T","width":64,"height":32,"background":"#000000","sounds":{"hit":"sounds/hit.wav"}}"##.to_vec());
    m.0.insert("scripts/main.lua".into(), main.as_bytes().to_vec());
    Runtime::load(Rc::new(m)).expect("the game loads")
}

/// The cues among a frame's sounds: name, samples, volume.
fn cues(rt: &Runtime) -> Vec<(String, Vec<f32>, f32)> {
    rt.take_sounds().into_iter().filter_map(|e| if let SoundEvent::Cue { name, pcm, volume, .. } = e { Some((name, pcm.samples.clone(), volume)) } else { None }).collect()
}

#[test]
fn an_effect_asked_for_in_one_step_is_one_cue_however_fast_the_screen_is() {
    let main = r#"
        function update(dt)
          if input.pressed("action") then sound.sfx("jump") end
          if input.down("right") then sound.sfx("step") end
        end
    "#;
    let jump = built_in_sounds()[0].1.render(1.0);
    // one press, on screens of 30, 60, 144 and 240 pictures a second, and one that stalls
    for hz in [30.0f32, 60.0, 144.0, 240.0, 7.0] {
        let mut rt = game(main);
        let mut input = Input::default();
        rt.frame(0.0, &mut input);
        input.key_down("space");
        let (mut heard, mut steps) = (vec![], 0);
        for _ in 0..(hz as usize) {
            steps += rt.frame(1.0 / hz, &mut input);
            heard.extend(cues(&rt));
        }
        assert_eq!(rt.error, None);
        assert!(steps >= 6, "{hz} Hz ran {steps} steps");
        assert_eq!(heard.len(), 1, "{hz} Hz: one press, {} cues", heard.len());
        assert_eq!((heard[0].0.as_str(), heard[0].2), ("jump", 1.0));
        assert_eq!(heard[0].1, jump, "{hz} Hz: the cue is the effect, sample for sample");
    }
    // what a game asks for in every step comes once a step: as many cues as steps, on any screen
    for hz in [50.0f32, 60.0, 144.0, 9.0] {
        let mut rt = game(main);
        let mut input = Input::default();
        input.key_down("right");
        let (mut heard, mut steps) = (0, 0);
        for _ in 0..(hz as usize) {
            steps += rt.frame(1.0 / hz, &mut input);
            heard += cues(&rt).len();
        }
        assert!(steps > 0);
        assert_eq!(heard as u32, steps, "{hz} Hz");
    }
    // a frame without a step asks for nothing, and a paused game makes no sound
    let mut rt = game(main);
    let mut input = Input::default();
    input.key_down("right");
    assert_eq!(rt.frame(0.0, &mut input), 1);
    rt.take_sounds();
    assert_eq!(rt.frame(0.001, &mut input), 0);
    assert!(rt.take_sounds().is_empty());
    rt.set_paused(true);
    rt.frame(1.0, &mut input);
    assert!(rt.take_sounds().is_empty());
}

#[test]
fn the_sixteen_are_there_by_name_and_a_game_adds_its_own() {
    let mut rt = game(
        r#"
        local names = { "jump", "land", "shoot", "hit", "parry", "pickup", "chime", "powerup", "click", "step", "splash", "shatter", "rewind", "alarm", "win", "lose" }
        local n = 0
        function update(dt)
          n = n + 1
          if names[n] then sound.sfx(names[n]) end
          if n == 20 then
            sound.define("zap", { { wave = "sawtooth", freq = 880, to = 110, dur = 0.18, vol = 0.06 } })
            sound.sfx("zap")
            sound.sfx("zap", 2)
          end
          if n == 21 then sound.sfx("nothing"); sound.sfx("nothing") end
          if n == 22 then
            sound.define("jump", { wave = "sine", freq = 441, dur = 0.1 })   -- one voice by itself, and a name of the sixteen
            sound.sfx("jump")
          end
        end
        "#,
    );
    let input = Input::default();
    let all = built_in_sounds();
    for (name, cue) in all {
        rt.step(1.0 / 60.0, &input);
        let heard = cues(&rt);
        assert_eq!(heard.len(), 1, "{name}");
        assert_eq!(&heard[0].0, name);
        assert_eq!(heard[0].1, cue.render(1.0), "{name}");
    }
    for _ in 16..19 {
        rt.step(1.0 / 60.0, &input);
        assert!(rt.take_sounds().is_empty());
    }
    rt.step(1.0 / 60.0, &input);
    let zap = cues(&rt);
    let want = Cue { voices: vec![Voice::tone(880.0, 0.18, Wave::Sawtooth, 0.06, Some(110.0), 0.0).unwrap()] };
    assert_eq!(zap.len(), 2);
    assert_eq!((zap[0].0.as_str(), &zap[0].1), ("zap", &want.render(1.0)));
    assert_eq!(zap[1].1, want.render(2.0), "at twice the pitch");
    assert!(rt.take_log().is_empty());
    // a name there is no cue for: a line in the log, once, and the game goes on
    rt.step(1.0 / 60.0, &input);
    assert!(rt.take_sounds().is_empty());
    let log = rt.take_log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("sound.sfx: there is no cue “nothing”") && log[0].contains("jump, land, shoot") && log[0].contains("sound.define"), "{log:?}");
    // a game's own "jump" takes the place of the built-in one
    rt.step(1.0 / 60.0, &input);
    let own = cues(&rt);
    assert_eq!(own[0].1, Cue { voices: vec![Voice::new(Wave::Sine, 441.0, None, 0.1, 0.09, None, None, 0.0, None).unwrap()] }.render(1.0));
    assert_eq!(rt.error, None);
}

#[test]
fn a_cue_in_code_is_a_table_of_voices_with_a_pitch_a_volume_and_a_jitter() {
    let mut rt = game(
        r#"
        local grab = {
          { wave = "triangle", freq = 920, to = 1380, dur = 0.05, vol = 0.075 },
          { wave = "noise", dur = 0.03, vol = 0.04, filter = 2900 },
          { freq = 300, dur = 0.1, attack = 0.02, decay = 0.03, delay = 0.01, filter = { freq = 600, q = 3 } },
        }
        function init()
          sound.synth(grab)
          sound.synth(grab, 1.5)
          sound.synth(grab, { pitch = 1.5, volume = 2 })
          sound.synth({ wave = "square", freq = 441, dur = 0.1, vol = 0.5 }, { volume = 100 })
          sound.synth(grab, { volume = 0 })
          sound.synth(grab, { pitch = 99 })
          sound.synth(grab, { pitch = 0.01 })
          sound.synth(grab, { jitter = 0.06 })
          sound.synth(grab, { jitter = 0.06 })
        end
        "#,
    );
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    let grab = Cue {
        voices: vec![
            Voice::tone(920.0, 0.05, Wave::Triangle, 0.075, Some(1380.0), 0.0).unwrap(),
            Voice::noise(0.03, 0.04, 2900.0, 0.0).unwrap(),
            // (what is left out is RetroAudio's: a triangle, as loud as 0.09)
            Voice::new(Wave::Triangle, 300.0, None, 0.1, 0.09, Some(0.02), Some(0.03), 0.01, Some((600.0, 3.0))).unwrap(),
        ],
    };
    let heard = cues(&rt);
    assert_eq!(heard.len(), 8, "the one of volume 0 is not played");
    assert!(heard.iter().all(|c| c.0 == "cue"));
    assert_eq!((&heard[0].1, heard[0].2), (&grab.render(1.0), 1.0));
    assert_eq!((&heard[1].1, heard[1].2), (&grab.render(1.5), 1.0));
    assert_eq!((&heard[2].1, heard[2].2), (&grab.render(1.5), 2.0));
    // asked for a hundred times as loud: as loud as full scale allows, and no louder
    let square = peak(&heard[3].1) as f32;
    assert!(heard[3].2 * square <= 1.0 && heard[3].2 * square > 0.999 && heard[3].2 <= 8.0, "{} × {square}", heard[3].2);
    // the pitch is held between 0.4 and 2.4, as RetroAudio.play holds it
    assert_eq!(heard[4].1, grab.render(2.4));
    assert_eq!(heard[5].1, grab.render(0.4));
    // with a jitter no two are the same, and each is within 6 % of the pitch
    assert_ne!(heard[6].1, heard[7].1);
    assert_ne!(heard[6].1, grab.render(1.0));
    assert_eq!(heard[6].1.len(), heard[0].1.len());
}

#[test]
fn a_voice_written_wrongly_is_an_error_with_its_line() {
    for (code, says) in [
        (r#"sound.synth({ { wave = "sinus", freq = 440, dur = 0.1 } })"#, "there is no wave “sinus” (there are sine, triangle, sawtooth, square, noise)"),
        (r#"sound.synth({ { wave = "sine", frequency = 440, dur = 0.1 } })"#, "a voice has no field “frequency” (it has wave, freq, to, dur, vol, attack, decay, delay, filter)"),
        (r#"sound.synth({ { wave = "sine", freq = 440 } })"#, "a voice needs dur, its length in seconds"),
        (r#"sound.synth({ { wave = "sine", dur = 0.1 } })"#, "a tone needs freq, its pitch in Hz"),
        (r#"sound.synth({ { wave = "sine", freq = "high", dur = 0.1 } })"#, "freq is a number, not a string"),
        (r#"sound.synth({ { wave = "noise", dur = 0.1, filter = { hz = 300 } } })"#, "a filter has no field “hz” (it has freq, q)"),
        (r#"sound.synth({ "jump" })"#, "voice 1 is a table"),
        (r#"sound.synth("jump")"#, "a cue is a list of voices"),
        (r#"sound.synth({ { freq = 440, dur = 0.1 } }, { speed = 2 })"#, "what follows the cue has no field “speed” (it has pitch, volume, jitter, side)"),
        (r#"sound.synth({ [3] = { freq = 440, dur = 0.1 }, wave = "sine", freq = 440, dur = 0.1 })"#, "a voice has names for its fields (wave, freq, to, dur, vol, attack, decay, delay, filter), not an integer"),
        (r#"sound.volume(0/0)"#, "sound.volume: the volume is a number from 0 to 1, not one without a value"),
        (r#"sound.synth(nil)"#, "sound.synth: a cue is a list of voices, { { wave = …, freq = …, dur = … }, … }, not nil"),
        (r#"sound.sfx("jump", "high")"#, "sound.sfx: what follows the cue is { pitch = …, volume = …, jitter = …, side = … } or a pitch, not a string"),
        (r#"sound.define("", { { freq = 440, dur = 0.1 } })"#, "sound.define: a cue's name has 1 to 64 characters"),
        (r#"sound.define("x", { { wave = 3, freq = 440, dur = 0.1 } })"#, "sound.define: wave is one of sine, triangle, sawtooth, square, noise, not an integer"),
        (r#"sound.volume("loud")"#, "sound.volume: the volume is a number from 0 to 1, not a string"),
        (r#"sound.mute(1)"#, "sound.mute: true mutes and false lets it sound again, not an integer"),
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
fn what_a_script_overdoes_is_left_out_with_one_line_in_the_log() {
    // more voices than a cue has, and a cue longer than a cue lasts
    let mut rt = game(
        r#"
        function init()
          local many = {}
          for i = 1, 40 do many[i] = { wave = "sine", freq = 200 + i * 10, dur = 0.05, delay = (i - 1) * 0.05 } end
          sound.synth(many)
          sound.synth(many)
          sound.synth({ { freq = 440, dur = 1 }, { freq = 660, dur = 3, delay = 2.5 }, { freq = 880, dur = 1, delay = 9 } })
          sound.synth({ { freq = 440, dur = 0 }, { freq = 440, dur = -1 } })
          sound.synth({})
          sound.define("long", { freq = 440, dur = 60 })
        end
        "#,
    );
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.error, None);
    let heard = cues(&rt);
    assert_eq!(heard.len(), 3);
    assert_eq!(heard[0].1.len(), MAX_VOICES * 2205, "the first sixteen voices, one after the other");
    assert_eq!(heard[1].1, heard[0].1);
    assert_eq!(heard[2].1.len(), (MAX_SECS * SR) as usize, "cut at four seconds");
    assert!(peak(&heard[2].1[(3.9 * SR) as usize..]) > 0.002, "the second voice sounds up to the cut");
    let log = rt.take_log();
    assert_eq!(
        log,
        [
            "sound.synth: a cue has 16 voices at most; the other 24 are left out",
            "sound.synth: a cue lasts 4 s at most; what would sound later is cut",
            "sound.synth: a voice with no length (dur = 0) is left out",
            "sound.synth: a voice with no length (dur = -1) is left out",
            "sound.synth: a cue without voices makes no sound",
            "sound.define: a cue lasts 4 s at most; what would sound later is cut",
        ]
    );

    // more voices at once than sound at once: "win" has four, so sixteen of it, and no more until they have ended
    let mut rt = game(
        r#"
        frame = 0
        function update(dt)
          frame = frame + 1
          if frame == 1 then for i = 1, 100 do sound.sfx("win") end end
          if frame == 2 or frame == 20 or frame == 60 then sound.sfx("win") end
        end
        "#,
    );
    let input = Input::default();
    rt.step(1.0 / 60.0, &input);
    assert_eq!(cues(&rt).len(), MAX_AT_ONCE / 4);
    let log = rt.take_log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].starts_with("sound: more than 64 voices would sound at once; a cue is left out while they do"), "{log:?}");
    let mut heard = vec![];
    for _ in 2..=60 {
        rt.step(1.0 / 60.0, &input);
        heard.push(cues(&rt).len());
    }
    // ("win" lasts 0.77 s, 47 steps: at steps 2 and 20 the sixteen still sound, at step 60 they are over)
    assert_eq!(heard.iter().sum::<usize>(), 1, "{heard:?}");
    assert_eq!(heard[58], 1);
    assert!(rt.take_log().is_empty(), "said once");
    assert_eq!(rt.error, None);

    // more names than a game defines
    let mut rt = game(
        r#"
        function init()
          for i = 1, 300 do sound.define("cue" .. i, { freq = 440, dur = 0.01 }) end
          sound.define("cue1", { freq = 880, dur = 0.01 })   -- a name that is there may still change
          sound.sfx("cue240"); sound.sfx("cue241")
        end
        "#,
    );
    rt.step(1.0 / 60.0, &input);
    assert_eq!(rt.error, None);
    assert_eq!(cues(&rt).len(), 1, "240 names beside the sixteen");
    let log = rt.take_log();
    assert_eq!(log.len(), 61, "{log:?}");
    assert_eq!(log[0], "sound.define: a game defines 256 cues at most; “cue241” is left out");
    assert!(log[60].starts_with("sound.sfx: there is no cue “cue241”"));
}

#[test]
fn the_volume_and_the_mute_are_the_games_and_kept_with_its_save() {
    let main = r#"
        function init()
          print(sound.volume(), sound.mute())
        end
        function update(dt)
          if input.pressed("key:1") then print(sound.volume(0.5)) end
          if input.pressed("key:2") then print(sound.mute(true)) end
          if input.pressed("key:3") then print(sound.mute(false)) end
          if input.pressed("key:4") then print(sound.volume(1)) end
          if input.pressed("key:5") then sound.volume(7); sound.volume(-2) end
          if input.pressed("key:c") then save.clear() end
          if input.pressed("key:s") then save.set("level", 3) end
          if input.pressed("action") then sound.sfx("click"); sound.play("hit") end
        end
    "#;
    let mut rt = game(main);
    let press = |rt: &mut Runtime, key: &str| {
        let mut input = Input::default();
        input.key_down(key);
        rt.step(1.0 / 60.0, &input);
        assert_eq!(rt.error, None);
        rt.take_sounds()
    };
    rt.step(1.0 / 60.0, &Input::default());
    assert_eq!(rt.take_log(), ["1\tfalse"], "a game starts at full volume, not muted");
    assert!(rt.take_sounds().is_empty() && rt.take_save().is_none(), "and says nothing of it");
    // the volume: the host is told, the save keeps it, the call gives back what it was
    assert_eq!(press(&mut rt, "1"), [SoundEvent::Volume { volume: 0.5 }]);
    assert_eq!(rt.take_log(), ["1"]);
    assert_eq!(rt.take_save().as_deref(), Some(r#"{"_sound":{"muted":false,"volume":0.5}}"#));
    assert!(press(&mut rt, "1").is_empty() && rt.take_save().is_none(), "the same again changes nothing");
    rt.take_log();
    // a cue and a file still play (the host turns both down)
    let both = press(&mut rt, "space");
    assert!(matches!(&both[0], SoundEvent::Cue { name, volume, .. } if name == "click" && *volume == 1.0), "{both:?}");
    assert_eq!(both[1], SoundEvent::Play { name: "hit".into(), file: Some("sounds/hit.wav".into()), volume: 1.0, pitch: 1.0, side: 0.0 });
    // muted: the host is told 0; no cue is made; a file is still asked for, at the host's 0
    assert_eq!(press(&mut rt, "2"), [SoundEvent::Volume { volume: 0.0 }]);
    assert_eq!(rt.take_log(), ["false"]);
    assert_eq!(rt.take_save().as_deref(), Some(r#"{"_sound":{"muted":true,"volume":0.5}}"#));
    assert_eq!(press(&mut rt, "space"), [SoundEvent::Play { name: "hit".into(), file: Some("sounds/hit.wav".into()), volume: 1.0, pitch: 1.0, side: 0.0 }]);
    // the game's own progress comes and goes; the sound's setting stays through save.clear()
    press(&mut rt, "s");
    assert_eq!(rt.take_save().as_deref(), Some(r#"{"_sound":{"muted":true,"volume":0.5},"level":3}"#));
    press(&mut rt, "c");
    let kept = rt.take_save().unwrap();
    assert_eq!(kept, r#"{"_sound":{"muted":true,"volume":0.5}}"#);

    // the next start, with that save: muted from the first moment, and the host is told before anything sounds
    let mut next = game(main);
    next.load_save(&kept);
    assert_eq!(next.take_sounds(), [SoundEvent::Volume { volume: 0.0 }]);
    next.step(1.0 / 60.0, &Input::default());
    assert_eq!(next.take_log(), ["0.5\ttrue"]);
    assert!(next.take_save().is_none(), "nothing changed");
    assert_eq!(press(&mut next, "3"), [SoundEvent::Volume { volume: 0.5 }]);
    assert_eq!(next.take_log(), ["true"]);
    // back at full volume and not muted, the save forgets the setting
    assert_eq!(press(&mut next, "4"), [SoundEvent::Volume { volume: 1.0 }]);
    assert_eq!(next.take_save().as_deref(), Some("{}"));
    // the volume stays within 0 to 1
    assert_eq!(press(&mut next, "5"), [SoundEvent::Volume { volume: 0.0 }]);
    assert_eq!(next.take_save().as_deref(), Some(r#"{"_sound":{"muted":false,"volume":0.0}}"#));
    assert!(press(&mut next, "space").iter().all(|e| !matches!(e, SoundEvent::Cue { .. })), "at volume 0 no cue is made");

    // a save from before the synthesizer, or one that is no save, leaves the sound as it is
    let old = game(main);
    old.load_save(r#"{"best":12}"#);
    assert!(old.take_sounds().is_empty());
    old.load_save(r#"{"_sound":"loud"}"#);
    assert!(old.take_sounds().is_empty());
}

#[test]
fn files_play_as_they_did_beside_the_cues() {
    // the pitches of jittered files are the same whether or not cues with a jitter are played between them
    let files = |between: &str| {
        let mut rt = game(&format!(
            r#"
            function update(dt)
              sound.play("hit", 0.8, {{ jitter = 0.06 }})
              {between}
              sound.loop("hit")
              sound.stop("hit")
            end
            "#
        ));
        let mut out = vec![];
        for _ in 0..20 {
            rt.step(1.0 / 60.0, &Input::default());
            assert_eq!(rt.error, None);
            out.push(rt.take_sounds());
        }
        out
    };
    let plain = files("");
    let mixed = files(r#"sound.sfx("click", { jitter = 0.5 }); sound.synth({ freq = 440, dur = 0.01 }, { jitter = 0.3 })"#);
    for (a, b) in plain.iter().zip(&mixed) {
        assert_eq!(a.len(), 3);
        assert!(matches!(&a[0], SoundEvent::Play { name, file: Some(f), volume, pitch, side: 0.0 } if name == "hit" && f == "sounds/hit.wav" && *volume == 0.8 && (*pitch - 1.0).abs() <= 0.06));
        assert_eq!(a[1], SoundEvent::Loop { name: "hit".into(), file: Some("sounds/hit.wav".into()) });
        assert_eq!(a[2], SoundEvent::Stop { name: "hit".into() });
        // the same file events, in the same places, with the cues between them
        assert_eq!(b.len(), 5);
        assert_eq!((&b[0], &b[3], &b[4]), (&a[0], &a[1], &a[2]));
        assert!(matches!(&b[1], SoundEvent::Cue { name, .. } if name == "click") && matches!(&b[2], SoundEvent::Cue { name, .. } if name == "cue"));
    }
    assert_ne!(plain[0][0], plain[1][0], "the files' jitter still moves their pitch");
}

/// examples/sound-board, the game to hear them with: each of the sixteen on its key, a cue of the game's own, the
/// pitch, the volume and the mute.
#[test]
fn the_sound_board_plays_every_effect_on_its_key() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/sound-board"));
    let mut rt = Runtime::load(Rc::new(DirSource(dir))).expect("examples/sound-board loads");
    let press = |rt: &mut Runtime, key: &str| {
        let mut input = Input::default();
        input.key_down(key);
        rt.step(1.0 / 60.0, &input);
        assert_eq!(rt.error, None, "after {key}");
        rt.take_sounds()
    };
    let all = built_in_sounds();
    for (key, (name, cue)) in ["1", "2", "3", "4", "5", "6", "7", "8", "q", "w", "e", "r", "t", "y", "u", "i"].iter().zip(all) {
        let heard = press(&mut rt, key);
        assert_eq!(heard.len(), 1, "{key}: {heard:?}");
        assert!(matches!(&heard[0], SoundEvent::Cue { name: n, pcm, volume, side: 0.0 } if n == name && pcm.samples == cue.render(1.0) && *volume == 1.0), "{key} is not {name}");
    }
    // the cursor: after "i" it stands on the last tile; one to the right is the row's first, and the action plays it
    assert!(press(&mut rt, "right").is_empty());
    assert!(matches!(&press(&mut rt, "space")[..], [SoundEvent::Cue { name, .. }] if name == "rewind"));
    // a click on the first tile
    let mut input = Input { mouse: (20.0, 45.0), mouse_down: true, ..Default::default() };
    rt.step(1.0 / 60.0, &input);
    assert!(matches!(&rt.take_sounds()[..], [SoundEvent::Cue { name, .. }] if name == "jump"));
    input.mouse_down = false;
    rt.step(1.0 / 60.0, &input);
    // its own cue, a little different each time
    let (a, b) = (press(&mut rt, "x"), press(&mut rt, "x"));
    assert!(matches!((&a[..], &b[..]), ([SoundEvent::Cue { name, pcm, .. }], [SoundEvent::Cue { pcm: other, .. }]) if name == "zap" && pcm != other));
    // the pitch: a click at the new one, then every tile at it
    assert!(matches!(&press(&mut rt, "p")[..], [SoundEvent::Cue { name, pcm, .. }] if name == "click" && pcm.samples == all[8].1.render(1.25)));
    assert!(matches!(&press(&mut rt, "1")[..], [SoundEvent::Cue { pcm, .. }] if pcm.samples == all[0].1.render(1.25)));
    // the volume and the mute, which the Engine keeps with the save
    assert_eq!(press(&mut rt, "v")[0], SoundEvent::Volume { volume: 0.75 });
    assert_eq!(press(&mut rt, "m"), [SoundEvent::Volume { volume: 0.0 }], "muted, and the click after it is not made");
    assert_eq!(rt.take_save().as_deref(), Some(r#"{"_sound":{"muted":true,"volume":0.75},"pitch":1.25}"#));
    assert!(press(&mut rt, "1").is_empty());
    assert!(rt.take_log().is_empty());
}
