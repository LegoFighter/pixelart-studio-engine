//! The computer's sound output, and what happens when it breaks while a game plays: the computer slept, the headphones were
//! pulled out, the sound server began anew. The library's own thread then asks the dead device again and again without a
//! pause and says so each time (a game left alone for a night wrote 150 GB of that one line into its log). Here it is
//! said once, the thread is slowed down, and the output is opened again.

use std::cell::{Cell, Ref, RefCell};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So many errors within `SPAN` are a dead output; one now and then is a computer that was busy.
const DEAD: u32 = 8;
const SPAN: Duration = Duration::from_secs(1);
/// What the library's thread waits after each error of a dead output.
const REST: Duration = Duration::from_millis(50);
/// Between two tries to open it again: the first soon, then twice as long each time, up to the second.
const AGAIN: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(30)];

/// Counts the errors of one output.
#[derive(Clone)]
struct Watch {
    since: Instant,
    errors: u32,
    dead: Arc<AtomicBool>,
}

impl Watch {
    fn new(dead: Arc<AtomicBool>) -> Watch {
        Watch { since: Instant::now(), errors: 0, dead }
    }

    /// An error at a moment. The first words are true once: the output is dead from now on. The second: how long to rest.
    fn error(&mut self, now: Instant) -> (bool, Duration) {
        if self.dead.load(Relaxed) {
            return (false, REST);
        }
        if now.duration_since(self.since) > SPAN {
            (self.since, self.errors) = (now, 0);
        }
        self.errors += 1;
        if self.errors < DEAD {
            return (false, Duration::ZERO);
        }
        self.dead.store(true, Relaxed);
        (true, REST)
    }
}

pub(crate) struct Out {
    stream: RefCell<Option<rodio::OutputStream>>,
    dead: RefCell<Arc<AtomicBool>>,
    opening: Cell<u32>,
    next: Cell<Option<Instant>>,
    wait: Cell<Duration>,
}

impl Out {
    fn of(stream: Option<rodio::OutputStream>, dead: Arc<AtomicBool>) -> Out {
        Out { stream: RefCell::new(stream), dead: RefCell::new(dead), opening: Cell::new(0), next: Cell::new(None), wait: Cell::new(AGAIN[0]) }
    }

    pub(crate) fn none() -> Out {
        Out::of(None, Default::default())
    }

    pub(crate) fn open() -> Out {
        let dead = Arc::default();
        let stream = open(&dead).map_err(|e| eprintln!("sound: no output ({e})")).ok();
        Out::of(stream, dead)
    }

    pub(crate) fn stream(&self) -> Ref<'_, Option<rodio::OutputStream>> {
        self.stream.borrow()
    }

    /// Which opening this is: another number means that all that played has to begin on the new one.
    pub(crate) fn opening(&self) -> u32 {
        self.opening.get()
    }

    /// Opens the output again if it broke, and says which opening it is now. Called every frame.
    pub(crate) fn mend(&self) -> u32 {
        if self.dead.borrow().load(Relaxed) && self.next.get().is_none_or(|t| Instant::now() >= t) {
            // (the dead one goes first: some devices are open only once)
            drop(self.stream.borrow_mut().take());
            let dead = Arc::default();
            match open(&dead) {
                Ok(s) => {
                    eprintln!("sound: the output is open again");
                    *self.stream.borrow_mut() = Some(s);
                    *self.dead.borrow_mut() = dead;
                    self.opening.set(self.opening.get() + 1);
                    self.wait.set(AGAIN[0]);
                    // (one that breaks at once is not opened sixty times a second)
                    self.next.set(Some(Instant::now() + AGAIN[0]));
                }
                Err(_) => {
                    self.next.set(Some(Instant::now() + self.wait.get()));
                    self.wait.set((self.wait.get() * 2).min(AGAIN[1]));
                }
            }
        }
        self.opening.get()
    }
}

/// Opens the computer's own output, or the first other one that opens.
fn open(dead: &Arc<AtomicBool>) -> Result<rodio::OutputStream, rodio::StreamError> {
    use rodio::cpal::traits::HostTrait as _;
    use rodio::OutputStreamBuilder as Builder;
    let heard = || {
        let mut watch = Watch::new(dead.clone());
        move |e: rodio::cpal::StreamError| {
            let (died, rest) = watch.error(Instant::now());
            if died {
                eprintln!("sound: the output broke ({e})");
            }
            if !rest.is_zero() {
                std::thread::sleep(rest);
            }
        }
    };
    let mut stream = Builder::from_default_device().and_then(|b| b.with_error_callback(heard()).open_stream()).or_else(|first| {
        let Ok(mut others) = rodio::cpal::default_host().output_devices() else { return Err(first) };
        others.find_map(|d| Builder::from_device(d).and_then(|b| b.with_error_callback(heard()).open_stream_or_fallback()).ok()).ok_or(first)
    })?;
    stream.log_on_drop(false);
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dead_output_is_said_once_and_a_hiccup_not_at_all() {
        let (dead, begin) = (Arc::<AtomicBool>::default(), Instant::now());
        let mut w = Watch::new(dead.clone());
        // one error every half second, for a minute: the computer is busy, no more
        for i in 0..120 {
            assert_eq!(w.error(begin + Duration::from_millis(500 * i)), (false, Duration::ZERO));
        }
        assert!(!dead.load(Relaxed));
        // and then no end of them
        let at = begin + Duration::from_secs(70);
        let said = (0..10_000).filter(|i| w.error(at + Duration::from_micros(*i)).0).count();
        assert_eq!(said, 1);
        assert!(dead.load(Relaxed));
        assert_eq!(w.error(at + Duration::from_secs(9)), (false, REST), "it rests between two tries");
    }

    #[test]
    fn no_output_is_not_a_broken_one() {
        let o = Out::none();
        assert_eq!((o.mend(), o.mend()), (0, 0));
        assert!(o.stream().is_none());
    }
}
