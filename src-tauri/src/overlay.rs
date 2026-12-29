//! Who is talking, on top of the game. An ordinary window that lies above the others: nothing is put into the game,
//! so there is nothing for an anti-cheat to find, but a game in exclusive fullscreen covers it.
//! It lets every click through, never takes the focus, and exists only while it has something to do.
use serde::Deserialize;
use serde_json::Value;
use std::{sync::Mutex, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const NAME: &str = "overlay";

/// Size in points of a screen at 100 %, place from 0 (left, top) to 1 (right, bottom).
#[derive(Clone, Deserialize, PartialEq, Debug)]
pub struct Place { w: f64, h: f64, x: f64, y: f64, /** Outside of games too. */ always: bool, /** The settings are open: show it whatever is in front. */ preview: bool }

/// What the user is looking at.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Front { /** A game runs, perhaps behind something else. */ pub game: bool, pub playing: bool, /** Vox I/O itself. */ pub own: bool, /** The window in front. */ pub top: isize, /** The window of the game and its program. */ pub win: isize, pub pid: u32 }
/// Something that takes the front for a moment (a launcher, a message) does not make it blink.
const GRACE: Duration = Duration::from_millis(1200);

#[derive(Default)]
struct Now { place: Option<Place>, view: Value, front: Front }
#[derive(Default)]
pub struct Overlay { now: Mutex<Now>, /** One at a time puts the window up. The page asks for `now` meanwhile, so that is never held for long. */ busy: Mutex<Option<(Place, bool, Option<Screen>)>>, /** When the game could last be seen. */ clear: Mutex<Option<Instant>> }

/// Should there be a window at all?
fn wanted(p: &Place, game: bool) -> bool { p.preview || p.always || game }
/// Should it be seen? `clear`: nothing hides the game at that place; `ours`: our own window is in front and lies there.
fn seen(p: &Place, clear: bool, ours: bool) -> bool { p.preview || clear || p.always && !ours }
/// `ago`: since the game could last be seen. A minimised game is gone at once, and our own window was opened on purpose.
fn clear(f: Front, there: bool, covered: bool, ago: Option<Duration>) -> bool { f.playing || there && (!covered || !f.own && ago.is_some_and(|a| a < GRACE)) }
/// Left or top edge inside a screen that starts at `at` and is `len` long.
fn edge(at: i32, len: u32, size: u32, k: f64) -> i32 { at + (len.saturating_sub(size) as f64 * k.clamp(0.0, 1.0)).round() as i32 }

impl Overlay {
    pub fn set(&self, app: &AppHandle, place: Option<Place>, view: Value) {
        { let mut n = self.now.lock().unwrap(); n.place = place; n.view = view.clone(); }
        self.apply(app);
        if app.get_webview_window(NAME).is_some() { let _ = app.emit_to(NAME, NAME, view); }
    }
    pub fn view(&self) -> Value { self.now.lock().unwrap().view.clone() }
    /// The page was loaded anew and starts without it. The window goes with the next look at what is in front: here, on the main thread, waiting for it could never end.
    pub fn forget(&self) { let mut n = self.now.lock().unwrap(); n.place = None; n.view = Value::Null; }
    /// Called twice a second.
    pub fn front(&self, app: &AppHandle, f: Front) { self.now.lock().unwrap().front = f; self.apply(app); }

    fn apply(&self, app: &AppHandle) {
        let mut done = self.busy.lock().unwrap();
        let (place, front) = { let n = self.now.lock().unwrap(); (n.place.clone(), n.front) };
        let old = app.get_webview_window(NAME);
        let Some(p) = place.filter(|p| wanted(p, front.game)) else { if let Some(w) = old { let _ = w.destroy(); } *done = None; return };
        let last = done.as_ref().and_then(|d| d.2);
        let there = front.game && crate::sys::shown(front.win, front.pid);
        // The game may move to another screen, or change the resolution of this one.
        let screen = find(app, &p, front, there, last);
        let part = screen.map(|s| { let (o, s) = area(&p, s); [o.x, o.y, o.x + s.width as i32, o.y + s.height as i32] });
        let covered = !front.playing && there && part.is_some_and(|a| crate::sys::covered(front.win, a));
        let clear = { let mut c = self.clear.lock().unwrap(); if front.playing || there && !covered { *c = Some(Instant::now()); } clear(front, there, covered, c.map(|t| t.elapsed())) };
        let ours = front.own && part.zip(crate::sys::area(front.top)).is_none_or(|(a, w)| crate::sys::meets(w, a));
        let seen = seen(&p, clear, ours);
        let screen = if seen { screen } else { last };
        if let (Some(w), Some((q, was, s))) = (&old, &*done) {
            if *q == p && *was == seen && *s == screen { if seen { raise(w); } return; }
        }
        let w = match old.map_or_else(|| build(app), Ok) { Ok(w) => w, Err(e) => { tracing::warn!("overlay: {e}"); *done = None; return } };
        if let (true, Some(s)) = (seen, screen) { if let Err(e) = put(&w, &p, s) { tracing::warn!("overlay: {e}"); } }
        show(&w, seen);
        *done = Some((p, seen, screen));
    }
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let w = WebviewWindowBuilder::new(app, NAME, WebviewUrl::App("overlay.html".into())).title("Vox I/O overlay")
        .inner_size(40.0, 40.0).decorations(false).shadow(false).transparent(true).resizable(false).skip_taskbar(true).always_on_top(true)
        // Hidden for tauri from beginning to end; `show` does it without waking the window up, which could throw the user out of the game.
        .visible(false).focused(false).focusable(false).build()?;
    #[cfg(windows)] {
        w.set_ignore_cursor_events(true)?;
        settle(&w);
        crate::sys::no_switching(w.hwnd()?.0 as isize);
    }
    Ok(w)
}
/// Waits until the main thread has done what it was asked before.
fn settle(w: &WebviewWindow) { let _ = w.is_visible(); }

/// Place, size and scale of a screen.
type Screen = (PhysicalPosition<i32>, PhysicalSize<u32>, f64);
/// The screen of the game while it is on one, otherwise that of the window in front, if it is not our own; for a look from the settings the one they are on. `last` when there is no telling.
fn find(app: &AppHandle, p: &Place, f: Front, there: bool, last: Option<Screen>) -> Option<Screen> {
    let of = |m: tauri::Monitor| (*m.position(), *m.size(), m.scale_factor());
    let main = || app.get_webview_window("main").and_then(|w| w.current_monitor().ok().flatten()).or_else(|| app.primary_monitor().ok().flatten()).map(of);
    if p.preview { return main(); }
    let on = if there { Some(f.win) } else if f.own { None } else { Some(f.top) };
    on.and_then(crate::sys::area).and_then(|a| app.monitor_from_point((a[0] + a[2]) as f64 / 2.0, (a[1] + a[3]) as f64 / 2.0).ok().flatten()).map(of).or(last).or_else(main)
}
/// Where the overlay stands on a screen.
fn area(p: &Place, (o, s, k): Screen) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let side = |v: f64, max: u32| (v.clamp(40.0, 4000.0) * k).round().min(max as f64) as u32;
    let (cw, ch) = (side(p.w, s.width), side(p.h, s.height));
    (PhysicalPosition::new(edge(o.x, s.width, cw, p.x), edge(o.y, s.height, ch, p.y)), PhysicalSize::new(cw, ch))
}
fn put(w: &WebviewWindow, p: &Place, s: Screen) -> tauri::Result<()> {
    let (to, size) = area(p, s);
    // Another screen may have another scale, and Windows then resizes the window by itself: go there first.
    w.set_position(to)?;
    w.set_size(size)?;
    w.set_position(to)?;
    settle(w);
    Ok(())
}
#[cfg(windows)]
fn show(w: &WebviewWindow, on: bool) { if let Ok(h) = w.hwnd() { crate::sys::show_above(h.0 as isize, on); } }
#[cfg(not(windows))]
fn show(w: &WebviewWindow, on: bool) { let _ = if on { w.show().and_then(|_| w.set_ignore_cursor_events(true)) } else { w.hide() }; }
/// Some games put themselves on top again and again.
fn raise(_w: &WebviewWindow) { #[cfg(windows)] show(_w, true); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_shows_up_only_when_it_should() {
        let p = Place { w: 1.0, h: 1.0, x: 0.0, y: 0.0, always: false, preview: false };
        assert!(!wanted(&p, false) && wanted(&p, true));
        assert!(seen(&p, true, false) && !seen(&p, false, false));
        let always = Place { always: true, ..p.clone() };
        assert!(wanted(&always, false) && seen(&always, false, false));
        assert!(!seen(&always, false, true), "not over our own window");
        let preview = Place { preview: true, ..p };
        assert!(wanted(&preview, false) && seen(&preview, false, true));
    }
    #[test]
    fn it_stays_while_the_game_can_be_seen() {
        let f = |playing, own| Front { game: true, playing, own, ..Default::default() };
        let (now, long) = (Some(Duration::from_millis(500)), Some(Duration::from_secs(3)));
        assert!(clear(f(true, false), true, false, now));
        assert!(clear(f(false, false), true, false, long) && clear(f(false, true), true, false, long), "something else is used on another screen");
        assert!(clear(f(false, false), true, true, now) && !clear(f(false, false), true, true, long), "a browser over the game");
        assert!(!clear(f(false, true), true, true, now), "we are over the game");
        assert!(!clear(f(false, false), false, false, now), "minimised or closed");
    }
    #[test]
    fn places() {
        assert_eq!((edge(0, 1920, 300, 0.0), edge(0, 1920, 300, 1.0), edge(-1920, 1920, 300, 0.5)), (0, 1620, -1110));
        assert_eq!((edge(0, 200, 300, 1.0), edge(0, 1920, 300, 7.0)), (0, 1620));
    }
}
