//! The day it is where the player sits, as a game reads it in `game.date`: "2026-12-26", and the hour in `game.hour`: 13.5
//! is half past one. A puzzle of the day is the same for everybody who has that day, and a new one comes at their midnight.
//! Whoever tries a game may say which day it is (`pretend`).

use std::cell::RefCell;
use std::ffi::c_int;
use std::time::{SystemTime, UNIX_EPOCH};

/// C's `struct tm`: the fields every system has, and room for what some have behind them.
#[repr(C)]
#[derive(Default)]
struct Tm {
    sec: c_int,
    min: c_int,
    hour: c_int,
    day: c_int,
    month: c_int,
    year: c_int,
    weekday: c_int,
    yearday: c_int,
    summer: c_int,
    more: [u64; 6],
}

thread_local! {
    static PRETENDED: RefCell<Option<(String, f64)>> = const { RefCell::new(None) };
}

/// From now on it is this day for the games of this thread, "2026-12-27", or this day at this time, "2026-12-27 07:30"
/// (the day alone: noon); an empty text: it is today again. false: that is no day.
pub fn pretend(when: &str) -> bool {
    let (day, time) = when.trim().split_once([' ', 'T']).unwrap_or((when.trim(), "12:00"));
    let number = |s: &str, digits: usize| (s.len() == digits && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
    let parts: Vec<&str> = day.split('-').collect();
    let good = matches!(parts[..], [y, m, d] if number(y, 4).is_some() && number(m, 2).is_some_and(|m| (1..=12).contains(&m)) && number(d, 2).is_some_and(|d| (1..=31).contains(&d)));
    let hour = time.split_once(':').and_then(|(h, m)| Some((number(h, 2)?, number(m.get(..2)?, 2)?))).filter(|(h, m)| *h < 24 && *m < 60);
    let as_said = hour.filter(|_| good).map(|(h, m)| (day.to_string(), h as f64 + m as f64 / 60.0));
    let ok = as_said.is_some() || day.is_empty();
    PRETENDED.with(|p| *p.borrow_mut() = as_said);
    ok
}

/// Now. The system's own calendar is asked, so the web player gets the browser's (Lua's `os`, which has one too, is in no
/// Lua here).
fn now() -> Tm {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut tm = Tm::default();
    if !local(&now, &mut tm) {
        tm = Tm { day: 1, year: 70, ..Tm::default() };
    }
    tm
}

pub fn today() -> String {
    PRETENDED.with(|p| p.borrow().as_ref().map(|(day, _)| day.clone())).unwrap_or_else(|| {
        let tm = now();
        format!("{:04}-{:02}-{:02}", tm.year + 1900, tm.month + 1, tm.day)
    })
}

/// The time of day, 0 up to 24: 7.25 is a quarter past seven.
pub fn hour() -> f64 {
    PRETENDED.with(|p| p.borrow().as_ref().map(|(_, hour)| *hour)).unwrap_or_else(|| {
        let tm = now();
        tm.hour as f64 + tm.min as f64 / 60.0 + tm.sec.min(59) as f64 / 3600.0
    })
}

#[cfg(windows)]
fn local(now: &i64, tm: &mut Tm) -> bool {
    unsafe extern "C" {
        fn _localtime64_s(to: *mut Tm, at: *const i64) -> c_int;
    }
    // SAFETY: both are there, and `Tm` is at least as large as the system's own
    unsafe { _localtime64_s(tm, now) == 0 }
}

#[cfg(not(windows))]
fn local(now: &i64, tm: &mut Tm) -> bool {
    unsafe extern "C" {
        fn localtime_r(at: *const i64, to: *mut Tm) -> *mut Tm;
    }
    // SAFETY: both are there, a time is 64 bits on every system this is built for, and `Tm` is at least as large as the
    // system's own
    unsafe { !localtime_r(now, tm).is_null() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_tries_a_game_says_which_day_it_is() {
        assert!(pretend("2027-02-28 07:30"));
        assert_eq!((today().as_str(), hour()), ("2027-02-28", 7.5));
        assert!(pretend("2027-03-01") && hour() == 12.0);
        for no in ["tomorrow", "2027-13-01", "2027-1-1", "2027-01-01 25:00", "2027-01-01 7"] {
            assert!(!pretend(no), "{no}");
        }
        assert!(pretend(""));
        assert!(today() != "2027-03-01" && (0.0..24.0).contains(&hour()));
    }
}
