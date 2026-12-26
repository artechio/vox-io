//! Windows notifications, shown while the window is not in front. The app plays its own sound, so these are silent.
#[cfg(windows)]
mod imp {
    use std::{path::Path, sync::Mutex};
    use windows::{core::{w, Interface, HSTRING, PCWSTR}, Data::Xml::Dom::XmlDocument, Foundation::TypedEventHandler, Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ}, UI::Notifications::{ToastNotification, ToastNotificationManager}};
    const ID: PCWSTR = w!("ArtechIO.VoxIO");
    const KEY: PCWSTR = w!("Software\\Classes\\AppUserModelId\\ArtechIO.VoxIO");
    /// Windows forgets the click handler with the object, so the last few stay.
    static SHOWN: Mutex<Vec<ToastNotification>> = Mutex::new(vec![]);
    /// Name and picture in the corner. The uninstaller removes this again.
    pub fn setup(dir: &Path) {
        let icon = dir.join("icon.png");
        let _ = std::fs::write(&icon, include_bytes!("../icons/icon.png"));
        for (name, v) in [(w!("DisplayName"), "Vox I/O".to_string()), (w!("IconUri"), icon.to_string_lossy().into_owned())] {
            let v: Vec<u16> = v.encode_utf16().chain([0]).collect();
            let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2) };
        }
    }
    /// Read or gone: nothing private stays in the notification centre.
    pub fn clear() {
        let _ = ToastNotificationManager::History().and_then(|h| h.ClearWithId(&unsafe { ID.to_hstring() }));
        let old = std::mem::take(&mut *SHOWN.lock().unwrap()); drop(old);
    }
    pub fn show(title: &str, text: &str, click: impl Fn() + Send + 'static) -> windows::core::Result<()> {
        let x = XmlDocument::new()?;
        x.LoadXml(&HSTRING::from(super::xml(title, text)))?;
        let t = ToastNotification::CreateToastNotification(&x)?;
        t.Activated(&TypedEventHandler::<ToastNotification, windows::core::IInspectable>::new(move |_, _| { click(); Ok(()) }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&unsafe { ID.to_hstring() })?.Show(&t)?;
        let mut s = SHOWN.lock().unwrap(); s.push(t.cast()?); if s.len() > 20 { s.remove(0); }
        Ok(())
    }
}
#[cfg(not(windows))]
mod imp {
    pub fn setup(_: &std::path::Path) {}
    pub fn clear() {}
    pub fn show(_: &str, _: &str, _: impl Fn() + Send + 'static) -> Result<(), String> { Err("Windows only".into()) }
}
pub use imp::{clear, setup, show};
/// What others wrote ends up in here: no markup, no control characters, not endless.
#[cfg_attr(not(windows), allow(dead_code))]
fn xml(title: &str, text: &str) -> String {
    let e = |s: &str, n: usize| s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control() && !matches!(c, '\u{fffe}' | '\u{ffff}')).take(n).map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), c => c.to_string() }).collect::<String>();
    format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio silent=\"true\"/></toast>", e(title, 80), e(text, 240))
}
#[cfg(test)]
mod tests {
    #[test]
    fn words_of_others_stay_words() {
        let x = super::xml("a<b>&", "</text><image src=\"http://x\"/>\u{1}");
        assert!(super::xml("", "a\nb").contains("a b"));
        assert!(x.contains("a&lt;b&gt;&amp;") && !x.contains("<image") && !x.contains('\u{1}'));
    }
}
