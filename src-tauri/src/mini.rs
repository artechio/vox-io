//! The window shrunk to a small player that stays on top, and back.
use std::sync::Mutex;
use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, WebviewWindow};

const MINI: LogicalSize<f64> = LogicalSize::new(340.0, 196.0);
/// The same as in tauri.conf.json.
const LEAST: LogicalSize<f64> = LogicalSize::new(720.0, 500.0);
const GAP: i32 = 16;

/// Where the big window was, and whether it filled the screen.
#[derive(Default)]
pub struct Mini(Mutex<Option<(PhysicalPosition<i32>, PhysicalSize<u32>, bool)>>);

/// Is the middle of a window at `at` on one of the screens?
fn seen(w: &WebviewWindow, at: PhysicalPosition<i32>, s: PhysicalSize<u32>) -> bool {
    let (x, y) = (at.x + s.width as i32 / 2, at.y + s.height as i32 / 2);
    w.available_monitors().unwrap_or_default().iter().any(|m| inside((x, y), *m.position(), *m.size()))
}
fn inside((x, y): (i32, i32), p: PhysicalPosition<i32>, s: PhysicalSize<u32>) -> bool { x >= p.x && y >= p.y && x < p.x + s.width as i32 && y < p.y + s.height as i32 }
/// The corner next to the clock.
fn corner(p: PhysicalPosition<i32>, area: PhysicalSize<u32>, s: PhysicalSize<u32>) -> PhysicalPosition<i32> { PhysicalPosition::new(p.x + area.width as i32 - s.width as i32 - GAP, p.y + area.height as i32 - s.height as i32 - GAP) }

impl Mini {
    /// Is this a place the user gave the small window? While `set` moves it itself the lock is taken, and waiting for it here would never end.
    pub fn moved(&self, w: &WebviewWindow, at: PhysicalPosition<i32>) -> bool { self.0.try_lock().is_ok_and(|b| b.is_some()) && seen(w, at, w.outer_size().unwrap_or_default()) }
    /// Runs on the main thread, so every step is done before the next one. Going back returns where the small window stood.
    pub fn set(&self, w: &WebviewWindow, on: bool, pin: bool, at: Option<(i32, i32)>) -> tauri::Result<Option<(i32, i32)>> {
        let mut big = self.0.lock().unwrap();
        if on {
            if big.is_none() {
                let max = w.is_maximized()?;
                if max { w.unmaximize()?; }
                *big = Some((w.outer_position()?, w.inner_size()?, max));
                w.set_min_size(Some(MINI))?;
                let size = |k: f64| MINI.to_physical::<u32>(k);
                let to = at.map(|(x, y)| PhysicalPosition::new(x, y)).filter(|p| seen(w, *p, size(1.0)))
                    .or_else(|| w.current_monitor().ok().flatten().map(|m| { let a = m.work_area(); corner(a.position, a.size, size(m.scale_factor())) }));
                w.set_size(MINI)?;
                if let Some(p) = to { w.set_position(p)?; }
                w.set_size(MINI)?; // again: the other screen may have another scale
                w.set_resizable(false)?;
                w.set_maximizable(false)?;
            }
            w.set_always_on_top(pin)?;
            return Ok(None);
        }
        let Some((pos, size, max)) = big.take() else { return Ok(None) };
        let was = w.outer_position()?;
        w.set_always_on_top(false)?;
        w.set_resizable(true)?;
        w.set_maximizable(true)?;
        let there = seen(w, pos, size);
        if there { w.set_position(pos)?; }
        w.set_size(size)?;
        w.set_min_size(Some(LEAST))?;
        if !there { w.center()?; }
        if max { w.maximize()?; }
        Ok(Some((was.x, was.y)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stands_next_to_the_clock() {
        let (p, area, s) = (PhysicalPosition::new(-1920, 0), PhysicalSize::new(1920, 1040), PhysicalSize::new(340, 196));
        let c = corner(p, area, s);
        assert_eq!((c.x, c.y), (-356, 828));
        assert!(inside((c.x, c.y), p, area) && !inside((0, 0), p, area));
    }
}
