//! The sounds of a game: what its scripts ask for with `sound.play`, `sound.loop` and `sound.stop`, played from the
//! game's own files (MP3, WAV, OGG). The Engine comes with no sound files; a game brings them and names them in game.json,
//! or makes them in code: what `sound.synth` and `sound.sfx` ask for arrives here as samples the runtime
//! rendered (`SoundEvent::Cue`), the same on every machine, and is only played. `sound.volume` and `sound.mute`
//! (`SoundEvent::Volume`) turn all of it up and down, files and cues alike. The music a game makes in code
//! (`SoundEvent::Music`) is played in `music.rs`.

#[cfg(feature = "audio")]
mod music;

use pxs_runtime::SoundEvent;
use std::rc::Rc;

/// The computer's sound output, open. Open it before the game starts: a sleeping device takes a moment to wake, and what
/// plays meanwhile is not heard.
pub struct Output {
    #[cfg(feature = "audio")]
    out: Option<rodio::OutputStream>,
}

impl Output {
    /// No output at all: everything stays silent (tests, a machine that is asked to keep quiet).
    pub fn none() -> Output {
        Output {
            #[cfg(feature = "audio")]
            out: None,
        }
    }

    pub fn open() -> Output {
        Output {
            #[cfg(feature = "audio")]
            out: rodio::OutputStreamBuilder::open_default_stream()
                .map(|mut s| {
                    s.log_on_drop(false);
                    s
                })
                .map_err(|e| eprintln!("sound: no output ({e})"))
                .ok(),
        }
    }
}

/// Plays a game's sounds; without a sound device (or built without the feature "audio") it stays silent.
pub struct Sound {
    source: Rc<dyn pxs_runtime::Source>,
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    out: Rc<Output>,
    #[cfg(feature = "audio")]
    loops: std::collections::HashMap<String, rodio::Sink>,
    /// what plays once, each with the volume the game gave it: the files, and the cues made in code
    #[cfg(feature = "audio")]
    once: Vec<(rodio::Sink, f32)>,
    #[cfg(feature = "audio")]
    cues: Vec<(rodio::Sink, f32)>,
    /// the music made in code, once the game has begun a song
    #[cfg(feature = "audio")]
    music: Option<music::Playing>,
    #[cfg(feature = "audio")]
    paused: bool,
    cache: std::collections::HashMap<String, Rc<Vec<u8>>>,
    muted: bool,
    /// how loud the game wants all of it (`sound.volume`, 0 while `sound.mute(true)`): 1 unless it says otherwise
    level: f32,
}

/// A cue's samples as rodio plays them: mono, at the rate the runtime rendered them.
#[cfg(feature = "audio")]
fn source(pcm: &pxs_runtime::synth::Pcm) -> rodio::buffer::SamplesBuffer {
    rodio::buffer::SamplesBuffer::new(1, pcm.rate, pcm.samples.clone())
}

impl Sound {
    pub fn new(source: Rc<dyn pxs_runtime::Source>) -> Sound {
        Sound::on(source, Rc::new(Output::open()))
    }

    /// The same on an output that is open already.
    pub fn on(source: Rc<dyn pxs_runtime::Source>, out: Rc<Output>) -> Sound {
        Sound {
            source,
            out,
            #[cfg(feature = "audio")]
            loops: Default::default(),
            #[cfg(feature = "audio")]
            once: vec![],
            #[cfg(feature = "audio")]
            cues: vec![],
            #[cfg(feature = "audio")]
            music: None,
            #[cfg(feature = "audio")]
            paused: false,
            cache: Default::default(),
            muted: false,
            level: 1.0,
        }
    }

    /// Silences everything (and stops what plays), or lets it sound again. The music made in code runs on unheard, and
    /// is where it would be when the sound comes back.
    pub fn mute(&mut self, muted: bool) {
        self.muted = muted;
        #[cfg(feature = "audio")]
        {
            if muted {
                self.loops.clear();
                self.once.clear();
                self.cues.clear();
            }
            self.set_music_level();
        }
    }

    #[cfg(feature = "audio")]
    fn set_music_level(&self) {
        if let Some(m) = &self.music {
            m.level(if self.muted { 0.0 } else { self.level });
        }
    }

    pub fn muted(&self) -> bool {
        self.muted
    }

    /// How loud the game wants everything it plays, 0 to 1 (what its last `SoundEvent::Volume` said; 1 without one).
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Holds every sound where it is (the game is paused), or lets them go on.
    pub fn pause(&mut self, paused: bool) {
        #[cfg(feature = "audio")]
        {
            self.paused = paused;
            if let Some(m) = &self.music {
                m.pause(paused);
            }
        }
        #[cfg(feature = "audio")]
        for s in self.loops.values().chain(self.once.iter().chain(self.cues.iter()).map(|(s, _)| s)) {
            if paused {
                s.pause();
            } else {
                s.play();
            }
        }
        #[cfg(not(feature = "audio"))]
        let _ = paused;
    }

    /// Stops every sound: the game stopped or another one opened.
    pub fn stop_all(&mut self) {
        #[cfg(feature = "audio")]
        {
            self.loops.clear();
            self.once.clear();
            self.cues.clear();
            self.music = None;
        }
    }

    /// The game's own volume for all it plays: what sounds now follows at once, what starts later starts at it.
    fn set_level(&mut self, level: f32) {
        self.level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 1.0 };
        #[cfg(feature = "audio")]
        {
            self.set_music_level();
            for s in self.loops.values() {
                s.set_volume(self.level);
            }
            for (s, v) in self.once.iter().chain(self.cues.iter()) {
                s.set_volume(v * self.level);
            }
        }
    }

    fn bytes(&mut self, file: &str) -> Option<Rc<Vec<u8>>> {
        if let Some(b) = self.cache.get(file) {
            return Some(b.clone());
        }
        match self.source.read(file) {
            Ok(b) => {
                let b = Rc::new(b);
                self.cache.insert(file.to_string(), b.clone());
                Some(b)
            }
            Err(e) => {
                eprintln!("sound: {file}: {e}");
                None
            }
        }
    }

    /// Does what the game asked for this frame.
    pub fn handle(&mut self, events: Vec<SoundEvent>) {
        for e in events {
            // (the game's volume is kept also while the player has the sound off: it holds when it comes back on)
            if let SoundEvent::Volume { volume } = e {
                self.set_level(volume);
                continue;
            }
            // (and the music is taken: it runs on unheard)
            #[cfg(feature = "audio")]
            if let SoundEvent::Music { music, .. } = e {
                self.begin_music(music);
                continue;
            }
            if self.muted {
                continue;
            }
            #[cfg(not(feature = "audio"))]
            eprintln!("sound: {e:?}");
            #[cfg(feature = "audio")]
            self.play(e);
        }
        #[cfg(feature = "audio")]
        {
            self.once.retain(|(s, _)| !s.empty());
            self.cues.retain(|(s, _)| !s.empty());
        }
    }

    /// The game's music begins; it is the same one for every song of a game, so later songs change nothing here.
    #[cfg(feature = "audio")]
    fn begin_music(&mut self, music: pxs_runtime::music::Music) {
        let Some(out) = &self.out.out else { return };
        if self.music.as_ref().is_some_and(|m| m.music == music) {
            return;
        }
        let (playing, stream) = music::Playing::new(music, if self.muted { 0.0 } else { self.level }, self.paused);
        self.music = Some(playing);
        out.mixer().add(stream);
    }

    #[cfg(feature = "audio")]
    fn play(&mut self, e: SoundEvent) {
        use rodio::Source as _;
        let Some(out) = &self.out.out else { return };
        let mixer = out.mixer().clone();
        let decode = |b: Rc<Vec<u8>>| rodio::Decoder::new(std::io::Cursor::new((*b).clone())).map_err(|e| eprintln!("sound: {e}")).ok();
        match e {
            SoundEvent::Play { file: Some(f), volume, pitch, .. } => {
                // (a few at once at most: a game that fires a sound each frame does not pile them up)
                if self.once.len() >= 24 {
                    return;
                }
                if let Some(d) = self.bytes(&f).and_then(decode) {
                    let sink = rodio::Sink::connect_new(&mixer);
                    let volume = volume.clamp(0.0, 2.0);
                    sink.set_volume(volume * self.level);
                    // (faster is higher: the pitch the game asked for, its jitter already in it)
                    sink.set_speed(pitch.clamp(0.25, 4.0));
                    sink.append(d);
                    self.once.push((sink, volume));
                }
            }
            SoundEvent::Loop { name, file: Some(f) } => {
                if self.loops.contains_key(&name) {
                    return;
                }
                if let Some(d) = self.bytes(&f).and_then(decode) {
                    let sink = rodio::Sink::connect_new(&mixer);
                    sink.set_volume(self.level);
                    sink.append(d.repeat_infinite());
                    self.loops.insert(name, sink);
                }
            }
            SoundEvent::Stop { name } => {
                self.loops.remove(&name);
            }
            // a cue made in code: the runtime rendered it and holds how many sound at once (synth::MAX_AT_ONCE),
            // so every one that arrives is played, as loud as it says (never past full scale)
            SoundEvent::Cue { pcm, volume, .. } => {
                let sink = rodio::Sink::connect_new(&mixer);
                let volume = if volume.is_finite() { volume.max(0.0) } else { 1.0 };
                sink.set_volume(volume * self.level);
                sink.append(source(&pcm));
                self.cues.push((sink, volume));
            }
            SoundEvent::Volume { volume } => self.set_level(volume),
            SoundEvent::Music { music, .. } => self.begin_music(music),
            SoundEvent::Play { name, file: None, .. } | SoundEvent::Loop { name, file: None } => {
                eprintln!("sound: {name} is not in game.json \"sounds\"")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pxs_runtime::synth::{Cue, Pcm, Voice, Wave};

    fn cue() -> Rc<Pcm> {
        let voice = Voice::tone(440.0, 0.05, Wave::Sine, 0.09, None, 0.0).unwrap();
        Rc::new(Pcm::new(1, Cue { voices: vec![voice] }.render(1.0)))
    }

    // Without an output everything a game asks for is taken and nothing sounds; the game's own volume is kept, also
    // while the player has the sound off.
    #[test]
    fn without_an_output_it_stays_silent_and_keeps_the_games_volume() {
        let mut s = Sound::on(Rc::new(pxs_runtime::MemSource::default()), Rc::new(Output::none()));
        assert_eq!(s.level(), 1.0);
        s.handle(vec![
            SoundEvent::Cue { name: "jump".into(), pcm: cue(), volume: 1.0 },
            SoundEvent::Volume { volume: 0.5 },
            SoundEvent::Play { name: "hit".into(), file: None, volume: 1.0, pitch: 1.0 },
        ]);
        assert_eq!(s.level(), 0.5);
        s.mute(true);
        s.handle(vec![SoundEvent::Volume { volume: 0.0 }, SoundEvent::Cue { name: "jump".into(), pcm: cue(), volume: 1.0 }]);
        assert_eq!(s.level(), 0.0, "the game muted itself while the player had the sound off");
        s.mute(false);
        s.handle(vec![SoundEvent::Volume { volume: 7.0 }]);
        assert_eq!(s.level(), 1.0, "never louder than the game's full volume");
        s.pause(true);
        s.pause(false);
        s.stop_all();
    }

    // What rodio is handed is the runtime's samples, one channel at the runtime's rate, not one of them changed.
    #[cfg(feature = "audio")]
    #[test]
    fn a_cue_is_played_from_the_runtimes_samples() {
        use rodio::Source as _;
        let pcm = cue();
        let src = source(&pcm);
        assert_eq!((src.channels(), src.sample_rate()), (1, pxs_runtime::synth::RATE));
        assert_eq!(src.total_duration(), Some(std::time::Duration::from_nanos(1_000_000_000 * pcm.samples.len() as u64 / 44_100)));
        assert_eq!(src.collect::<Vec<f32>>(), pcm.samples);
    }
}
