//! What stops a script: more turns of loops and calls of functions in one call than `FRAME_BUDGET` (or the fewer its
//! host allows, `Runtime::load_within`), whatever coroutine they are in, or more memory than `LUA_MEMORY`. A stopped
//! script does not go on: `guard.lua` stands before the functions of Lua that catch an error, and the host runs nothing
//! of it any more (`Runtime::error`).
//!
//! Lua counts them itself, in the copy the Engine carries (`vendor/lua-src`): a program that does not end goes back in
//! its code or enters functions, again and again, so it is counted and stopped there. A count hook of Lua's own would
//! look at every single instruction, however seldom it is called, and cost a third of a game's time and more.
//!
//! What stays: one call into Lua's own library runs to its end, since nothing in there is counted. The memory limit
//! ends the calls that build something huge (`string.rep`, `table.concat`, `gsub`). A pattern with many `.-` or `.*`
//! over a long text, `string.rep("", n)`, `table.move` over a huge range and full collections asked for again and again
//! take no memory, and can hold the window that plays the game until it is closed.

use crate::lua_api::{state, Shared};
use crate::runtime::{State, LUA_MEMORY};
use mlua::{ffi, Lua, Value};
use std::cell::RefCell;
use std::ffi::{c_void, CStr};
use std::rc::Rc;

// What the Engine's copy of Lua has and Lua has not (lua.h there). Without the copy nothing links, so a game is never
// run uncounted by mistake.
unsafe extern "C-unwind" {
    fn lua_setbudget(l: *mut ffi::lua_State, n: ffi::lua_Integer);
    fn lua_getbudget(l: *mut ffi::lua_State) -> ffi::lua_Integer;
    fn lua_atspent(l: *mut ffi::lua_State, f: Option<unsafe extern "C-unwind" fn(*mut ffi::lua_State, *mut c_void)>, ud: *mut c_void);
}

/// What Lua itself says when it gets no more memory.
const NO_MEMORY: &[u8] = b"not enough memory";

/// What a person reads when the scripts reached `LUA_MEMORY`.
pub(crate) fn full() -> String {
    format!("the game's scripts filled the {} MB of memory they have, so the game was stopped (a table or a text that only grows?)", LUA_MEMORY >> 20)
}

/// Whether an error is Lua's own of a memory that is full, however deep in the runtime's functions it came up.
fn is_full(e: &mlua::Error) -> bool {
    match e {
        mlua::Error::MemoryError(_) => true,
        mlua::Error::CallbackError { cause, .. } => is_full(cause),
        _ => false,
    }
}

/// Why the script was stopped for good, if it was: it ran too long, or `caught` (what a protected call caught) says
/// that its memory is full.
pub(crate) fn stopped(lua: &Lua, caught: &Value) -> Option<String> {
    let full_now = match caught {
        Value::Error(e) => is_full(e),
        Value::String(s) => &*s.as_bytes() == NO_MEMORY,
        _ => false,
    };
    let st = state(lua);
    let mut st = st.borrow_mut();
    if st.stopped.is_none() && full_now {
        st.stopped = Some(full());
        // (whatever of the script still runs on its way out)
        let _ = unsafe { lua.exec_raw::<()>((), |l| lua_setbudget(l, 0)) };
    }
    st.stopped.clone()
}

/// Gives the scripts the whole budget (`State::most`) for what they are called for next.
pub(crate) fn grant(lua: &Lua, most: u64) -> mlua::Result<()> {
    unsafe { lua.exec_raw((), |l| lua_setbudget(l, most as ffi::lua_Integer)) }
}

/// How much of it is left.
pub(crate) fn left(lua: &Lua) -> u64 {
    let mut left = 0;
    // (nothing that could fail happens in there)
    let _ = unsafe { lua.exec_raw::<()>((), |l| left = lua_getbudget(l)) };
    left.max(0) as u64
}

/// How much of it they have used.
pub(crate) fn used(lua: &Lua, most: u64) -> u64 {
    most.saturating_sub(left(lua))
}

/// Takes `n` turns from the budget for work the runtime does for the scripts in one call.
pub(crate) fn spend(lua: &Lua, n: usize) {
    // (two numbers are read and written: nothing that needs a protected call)
    lua.exec_raw_lua(|l| unsafe { lua_setbudget(l.state(), (lua_getbudget(l.state()) - n as ffi::lua_Integer).max(0)) });
}

/// The line of the game's scripts that runs: the innermost of the coroutine `l`, as "scripts/main.lua:12".
///
/// # Safety
/// `l` is a coroutine of a Lua that lives.
unsafe fn line(l: *mut ffi::lua_State) -> Option<String> {
    for level in 0..16 {
        // (a place on Lua's stack, filled in by Lua)
        let mut d: ffi::lua_Debug = unsafe { std::mem::zeroed() };
        if unsafe { ffi::lua_getstack(l, level, &mut d) } == 0 || unsafe { ffi::lua_getinfo(l, c"Sl".as_ptr(), &mut d) } == 0 {
            return None;
        }
        let source = unsafe { CStr::from_ptr(d.source) }.to_string_lossy();
        if let Some(file) = source.strip_prefix('@') {
            return Some(format!("{file}:{}", d.currentline));
        }
    }
    None
}

/// Lua calls this when the budget is spent, before it stops the script, and again for whatever of the script still runs
/// on its way out: the first time says why.
///
/// # Safety
/// `l` is a coroutine of a Lua that lives, and `st` the state that was given to `install` for it.
unsafe extern "C-unwind" fn on_spent(l: *mut ffi::lua_State, st: *mut c_void) {
    let mut st = unsafe { &*(st as *const RefCell<State>) }.borrow_mut();
    if st.stopped.is_none() {
        let calling = if st.calling.is_empty() { String::new() } else { format!("in {}", st.calling) };
        let at = [unsafe { line(l) }.unwrap_or_default(), calling].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        let at = if at.is_empty() { at } else { format!(" ({at})") };
        st.stopped = Some(format!("the script ran too long in one frame (an endless loop?){at}"));
    }
}

/// Counts what the scripts of `lua` do from here on, and puts `guard.lua` before the functions that catch errors. `st`
/// is the state `lua` keeps as its app data, and so lives as long as it.
pub(crate) fn install(lua: &Lua, st: &Shared) -> mlua::Result<()> {
    let ud = Rc::as_ptr(st) as *mut c_void;
    unsafe { lua.exec_raw::<()>((), |l| lua_atspent(l, Some(on_spent), ud)) }?;
    grant(lua, st.borrow().most)?;
    let halted = lua.create_function(|lua, caught: Value| Ok(stopped(lua, &caught)))?;
    lua.load(include_str!("guard.lua")).set_name("=[engine]").call(halted)
}
