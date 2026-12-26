//! Who is talking, on top of the game. An ordinary window that lies above the others: nothing is put into the game,
//! so there is nothing for an anti-cheat to find, but a game in exclusive fullscreen covers it.
//! It lets every click through, never takes the focus, and exists only while it has something to do.
use serde::Deserialize;
use serde_json::Value;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const NAME: &str = "overlay";

/// Size in points of a screen at 100 %, place from 0 (left, top) to 1 (right, bottom).
#[derive(Clone, Deserialize, PartialEq, Debug)]
pub struct Place { w: f64, h: f64, x: f64, y: f64, /** Outside of games too. */ always: bool, /** The settings are open: show it whatever is in front. */ preview: bool }

/// What the user is looking at.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Front { /** A game runs, perhaps behind something else. */ pub game: bool, pub playing: bool, /** Vox I/O itself. */ pub own: bool }

#[derive(Default)]
struct Now { place: Option<Place>, view: Value, front: Front }
#[derive(Default)]
pub struct Overlay { now: Mutex<Now>, /** One at a time puts the window up. The page asks for `now` meanwhile, so that is never held for long. */ busy: Mutex<Option<(Place, Front, Option<Screen>)>> }

/// (the window should exist, it should be seen)
fn wanted(p: &Place, f: Front) -> (bool, bool) { (p.preview || p.always || f.game, p.preview || f.playing || p.always && !f.own) }
/// Left or top edge inside a screen that starts at `at` and is `len` long.
fn edge(at: i32, len: u32, size: u32, k: f64) -> i32 { at + (len.saturating_sub(size) as f64 * k.clamp(0.0, 1.0)).round() as i32 }

impl Overlay {
    pub fn set(&self, app: &AppHandle, place: Option<Place>, view: Value) {
        { let mut n = self.now.lock().unwrap(); n.place = place; n.view = view.clone(); }
        self.apply(app);
        if app.get_webview_window(NAME).is_some() { let _ = app.emit_to(NAME, NAME, view); }
    }
    pub fn view(&self) -> Value { self.now.lock().unwrap().view.clone() }
    /// Called twice a second.
    pub fn front(&self, app: &AppHandle, f: Front) { self.now.lock().unwrap().front = f; self.apply(app); }

    fn apply(&self, app: &AppHandle) {
        let mut done = self.busy.lock().unwrap();
        let (place, front) = { let n = self.now.lock().unwrap(); (n.place.clone(), n.front) };
        let old = app.get_webview_window(NAME);
        let Some(p) = place.filter(|p| wanted(p, front).0) else { if let Some(w) = old { let _ = w.destroy(); } *done = None; return };
        let seen = wanted(&p, front).1;
        // The game may move to another screen, or change the resolution of this one.
        let screen = if seen { find(app, &p, done.as_ref().and_then(|d| d.2)) } else { done.as_ref().and_then(|d| d.2) };
        if let (Some(w), Some((q, f, s))) = (&old, &*done) {
            if *q == p && wanted(q, *f) == wanted(&p, front) && *s == screen { if seen { raise(w); } return; }
        }
        let w = match old.map_or_else(|| build(app), Ok) { Ok(w) => w, Err(e) => { tracing::warn!("overlay: {e}"); *done = None; return } };
        if let (true, Some(s)) = (seen, screen) { if let Err(e) = put(&w, &p, s) { tracing::warn!("overlay: {e}"); } }
        show(&w, seen);
        *done = Some((p, front, screen));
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
/// The screen with the window in front; for a look from the settings the one they are on. `last` when there is no telling.
fn find(app: &AppHandle, p: &Place, last: Option<Screen>) -> Option<Screen> {
    let of = |m: tauri::Monitor| (*m.position(), *m.size(), m.scale_factor());
    let main = || app.get_webview_window("main").and_then(|w| w.current_monitor().ok().flatten()).or_else(|| app.primary_monitor().ok().flatten()).map(of);
    if p.preview { return main(); }
    crate::sys::front_middle().and_then(|(x, y)| app.monitor_from_point(x as f64, y as f64).ok().flatten()).map(of).or(last).or_else(main)
}
fn put(w: &WebviewWindow, p: &Place, (o, s, k): Screen) -> tauri::Result<()> {
    let side = |v: f64, max: u32| (v.clamp(40.0, 4000.0) * k).round().min(max as f64) as u32;
    let (cw, ch) = (side(p.w, s.width), side(p.h, s.height));
    let to = PhysicalPosition::new(edge(o.x, s.width, cw, p.x), edge(o.y, s.height, ch, p.y));
    // Another screen may have another scale, and Windows then resizes the window by itself: go there first.
    w.set_position(to)?;
    w.set_size(PhysicalSize::new(cw, ch))?;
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
        let f = |game, playing, own| Front { game, playing, own };
        assert_eq!(wanted(&p, f(false, false, false)), (false, false));
        assert_eq!(wanted(&p, f(true, true, false)), (true, true));
        assert_eq!(wanted(&p, f(true, false, true)), (true, false), "the game is behind us");
        let always = Place { always: true, ..p.clone() };
        assert_eq!(wanted(&always, f(false, false, false)), (true, true));
        assert_eq!(wanted(&always, f(false, false, true)), (true, false), "not over our own window");
        assert_eq!(wanted(&Place { preview: true, ..p }, f(false, false, true)), (true, true));
    }
    #[test]
    fn places() {
        assert_eq!((edge(0, 1920, 300, 0.0), edge(0, 1920, 300, 1.0), edge(-1920, 1920, 300, 0.5)), (0, 1620, -1110));
        assert_eq!((edge(0, 200, 300, 1.0), edge(0, 1920, 300, 7.0)), (0, 1620));
    }
}
