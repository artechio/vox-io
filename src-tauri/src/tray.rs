//! The icon next to the clock. The page keeps it in step: language, colour, microphone (`tray` command).
use serde::Deserialize;
use tauri::AppHandle;

#[derive(Deserialize)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Look { tip: String, open: String, mini: String, mute: String, deaf: String, quit: String, muted: bool, deafened: bool, /** 32 points wide, RGBA. */ icon: Vec<u8> }

#[cfg(windows)]
mod imp {
    use super::Look;
    use tauri::image::Image;
    use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Emitter, Manager, Wry};

    /// Not the icon itself: a reference kept here would leave a dead icon next to the clock after we quit.
    struct Tray { open: MenuItem<Wry>, mini: MenuItem<Wry>, mute: CheckMenuItem<Wry>, deaf: CheckMenuItem<Wry>, quit: MenuItem<Wry> }

    pub fn setup(app: &AppHandle) -> tauri::Result<()> {
        let item = |id: &str, t: &str| MenuItem::with_id(app, id, t, true, None::<&str>);
        let check = |id: &str, t: &str| CheckMenuItem::with_id(app, id, t, true, false, None::<&str>);
        let (open, mini, mute, deaf, quit) = (item("open", "Open")?, item("mini", "Mini player")?, check("mute", "Mute microphone")?, check("deaf", "Mute everybody")?, item("quit", "Quit")?);
        let line = || PredefinedMenuItem::separator(app);
        let menu = Menu::with_items(app, &[&open, &mini, &line()?, &mute, &deaf, &line()?, &quit])?;
        let mut b = TrayIconBuilder::with_id("main").tooltip("Vox I/O").menu(&menu).show_menu_on_left_click(false)
            .on_menu_event(|app, e| match e.id().as_ref() {
                "open" => crate::wake(app),
                "mini" => { crate::wake(app); let _ = app.emit("mini", ()); }
                "quit" => crate::leave(app),
                // The same way as the keys, so there is one place that decides.
                a @ ("mute" | "deaf") => { let _ = app.emit("hotkey", a); }
                _ => {}
            })
            .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { crate::wake(t.app_handle()); });
        if let Some(i) = app.default_window_icon() { b = b.icon(i.clone()); }
        b.build(app)?;
        app.manage(Tray { open, mini, mute, deaf, quit });
        Ok(())
    }
    pub fn look(app: &AppHandle, l: Look) -> tauri::Result<()> {
        let (Some(t), Some(icon)) = (app.try_state::<Tray>(), app.tray_by_id("main")) else { return Ok(()) };
        icon.set_tooltip(Some(&l.tip))?;
        for (i, s) in [(&t.open, &l.open), (&t.mini, &l.mini), (&t.quit, &l.quit)] { i.set_text(s)?; }
        for (i, s, on) in [(&t.mute, &l.mute, l.muted), (&t.deaf, &l.deaf, l.deafened)] { i.set_text(s)?; i.set_checked(on)?; }
        if l.icon.len() == 32 * 32 * 4 { icon.set_icon(Some(Image::new_owned(l.icon, 32, 32)))?; }
        Ok(())
    }
    pub fn there(app: &AppHandle) -> bool { app.try_state::<Tray>().is_some() }
}
#[cfg(not(windows))]
mod imp {
    pub fn setup(_: &tauri::AppHandle) -> tauri::Result<()> { Ok(()) }
    pub fn look(_: &tauri::AppHandle, _: super::Look) -> tauri::Result<()> { Ok(()) }
    pub fn there(_: &tauri::AppHandle) -> bool { false }
}
pub use imp::{look, setup};
/// Without the icon a hidden window could not be brought back.
pub fn there(app: &AppHandle) -> bool { imp::there(app) }
