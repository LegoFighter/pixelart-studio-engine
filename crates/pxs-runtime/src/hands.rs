//! Several processors draw one picture. Nearly all of a picture's time goes into laying pixels, and what lies in one
//! row has nothing to do with another row: so the picture is cut into bands, and whoever is free takes the next one
//! and lays everything on it that is on it. The bands come out as the whole would, pixel for pixel (`examples/same.rs`).

use crate::gfx::Frame;
use crate::runtime::{Item, State};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

/// One picture in a frame: where its top left lies in it and how large it is, and what is the world's place there.
pub(crate) struct Job {
    pub at: (u32, u32),
    pub size: (u32, u32),
    pub camera: (i32, i32),
    /// where the screen's top left lies in the picture
    pub screen: (i32, i32),
    /// where in the ground its top left lies
    pub from: (u32, u32),
}

/// What lies under everything: a colour, or a picture that is there already.
pub(crate) enum Ground<'a> {
    Colour(u32),
    Picture(&'a Frame),
}

struct Shared<'a, 'b>(&'a State, &'a [Item<'b>], &'a [Job], &'a Ground<'a>);
// SAFETY: the state holds what only one thread may count or change (`Rc`, `Cell`), so drawing must only read: `lay`
// goes through references to pictures, takes and gives back no `Rc`, and borrows no `RefCell`. The one thing that is made
// when it is first asked for, the sheet of an asset with a model (`Models::sheet`), `paint` asks for before the others
// come. The threads end before `paint` returns, and the caller holds the state for as long.
unsafe impl Sync for Shared<'_, '_> {}

struct Rows(*mut u32);
// SAFETY: each band is written by the one thread that took its number, and no two bands share a pixel
unsafe impl Sync for Rows {}

/// Rows in a band: few enough that nobody waits long for the last one, enough that asking for the next costs nothing.
const BAND: u32 = 30;

/// Lays the items on each of the pictures in `to`. The pictures do not overlap and lie inside it.
pub(crate) fn paint(state: &State, items: &[Item<'_>], jobs: &[Job], ground: &Ground, to: &mut Frame, hands: usize) {
    let bands: Vec<(usize, u32)> = (0..jobs.len()).flat_map(|j| (0..jobs[j].size.1.div_ceil(BAND)).map(move |b| (j, b * BAND))).collect();
    for j in jobs {
        assert!(j.at.0 + j.size.0 <= to.w && j.at.1 + j.size.1 <= to.h);
    }
    for i in items {
        if let Item::Sprite(s) = i {
            state.sheet_of(s);
        }
    }
    let (wide, next, rows, shared) = (to.w as usize, AtomicUsize::new(0), Rows(to.px.as_mut_ptr()), Shared(state, items, jobs, ground));
    let work = || {
        let (Shared(state, items, jobs, ground), rows) = (&shared, &rows);
        let mut band = Frame::new(0, 0);
        while let Some((j, y)) = bands.get(next.fetch_add(1, Ordering::Relaxed)).copied() {
            let j = &jobs[j];
            let (w, h) = (j.size.0, BAND.min(j.size.1 - y));
            band.size_to(w, h);
            match ground {
                Ground::Colour(c) => band.clear(*c),
                Ground::Picture(p) => crate::glide::copy(p, (j.from.0, j.from.1 + y), &mut band, (0, 0), (w, h)),
            }
            for item in *items {
                state.lay_band(*item, &mut band, (y, j.size.1), j.camera, j.screen);
            }
            for (k, row) in band.px.chunks_exact(w as usize).enumerate() {
                let at = (j.at.1 + y) as usize * wide + k * wide + j.at.0 as usize;
                // SAFETY: the row lies inside the picture (the assert above), and this band is this thread's alone
                unsafe { std::ptr::copy_nonoverlapping(row.as_ptr(), rows.0.add(at), row.len()) };
            }
        }
    };
    together(hands.min(bands.len()), &work);
}

/// How many processors draw into an image (`Runtime::set_hands`).
static HANDS: AtomicUsize = AtomicUsize::new(1);

pub(crate) fn set(n: usize) {
    HANDS.store(n.max(1), Ordering::Relaxed);
}

pub(crate) fn hands() -> usize {
    HANDS.load(Ordering::Relaxed)
}

type Work = dyn Fn() + Sync;

/// Threads that wait for something to do: starting new ones for every picture would cost as much as they save.
#[derive(Default)]
struct Pool {
    now: Mutex<Now>,
    wake: Condvar,
    done: Condvar,
    /// held while somebody's work is being done; who finds it taken works alone
    turn: Mutex<()>,
}

#[derive(Default)]
struct Now {
    work: Option<Shares>,
    /// how many may still join, how many are at it, how many threads there are
    open: usize,
    busy: usize,
    threads: usize,
}

#[derive(Clone, Copy)]
struct Shares(*const Work);
// SAFETY: the work is `Sync`, and `together` does not return while a thread is at it
unsafe impl Send for Shares {}

/// Does `work` on up to `hands` processors at once, this one among them, and is done when all are. Each call of it
/// takes what is left to take, so it does not matter how many come, or when.
pub(crate) fn together(hands: usize, work: &(dyn Fn() + Sync)) {
    static POOL: OnceLock<Pool> = OnceLock::new();
    if hands <= 1 {
        return work();
    }
    let pool = POOL.get_or_init(Pool::default);
    let Ok(_turn) = pool.turn.try_lock() else { return work() };
    {
        let mut now = pool.now.lock().unwrap();
        while now.threads < hands - 1 {
            now.threads += 1;
            std::thread::spawn(|| help(POOL.get().unwrap()));
        }
        // SAFETY: only the lifetime goes; the end of this function waits for whoever took it
        now.work = Some(Shares(unsafe { std::mem::transmute::<*const (dyn Fn() + Sync + '_), *const Work>(work) }));
        now.open = hands - 1;
    }
    pool.wake.notify_all();
    /// (at the end, also when the work panics)
    struct Wait<'a>(&'a Pool);
    impl Drop for Wait<'_> {
        fn drop(&mut self) {
            let mut now = self.0.now.lock().unwrap();
            now.open = 0;
            now.work = None;
            while now.busy > 0 {
                now = self.0.done.wait(now).unwrap();
            }
        }
    }
    let _wait = Wait(pool);
    work();
}

fn help(pool: &'static Pool) {
    struct Busy(&'static Pool);
    impl Drop for Busy {
        fn drop(&mut self) {
            let mut now = self.0.now.lock().unwrap_or_else(|e| e.into_inner());
            now.busy -= 1;
            if now.busy == 0 {
                self.0.done.notify_all();
            }
        }
    }
    let mut now = pool.now.lock().unwrap();
    loop {
        match now.work {
            Some(work) if now.open > 0 => {
                now.open -= 1;
                now.busy += 1;
                drop(now);
                {
                    let _busy = Busy(pool);
                    // SAFETY: `together` waits for `busy` to be 0 before the work goes
                    unsafe { (*work.0)() };
                }
                now = pool.now.lock().unwrap();
            }
            _ => now = pool.wake.wait(now).unwrap(),
        }
    }
}
