//! Windows bits: key state, the program in front, and per-user encryption for saved passwords.
#[cfg(windows)]
mod imp {
    use windows_sys::Win32::{Foundation::{CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, HANDLE, HWND, LPARAM, RECT}, Security::{Cryptography::*, GetTokenInformation, TokenElevation, TokenElevationType, TokenElevationTypeFull, TOKEN_ELEVATION, TOKEN_QUERY}, System::{SystemInformation::GetTickCount, Threading::*}, UI::{Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO}, WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, CreateIcon, DestroyIcon, EnumWindows, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowLongW, SetWindowPos, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, HWND_TOPMOST, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageW, WM_SETICON}}};
    /// Falls outside of Rust, as in a driver or a codec: which code, and where. Best effort, the memory may be damaged by then.
    pub fn catch_falls() {
        use windows_sys::Win32::System::{Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS}, LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW}};
        unsafe extern "system" fn fell(p: *const EXCEPTION_POINTERS) -> i32 {
            if let Some(r) = p.as_ref().and_then(|p| p.ExceptionRecord.as_ref()) {
                let (mut m, mut n) = (std::ptr::null_mut(), [0u16; 260]); let at = r.ExceptionAddress as usize;
                let name = if GetModuleHandleExW(6 /* by address, not held */, at as _, &mut m) != 0 { let l = GetModuleFileNameW(m, n.as_mut_ptr(), 260) as usize; String::from_utf16_lossy(&n[..l.min(260)]) } else { String::new() };
                voxio_core::troubles::fell(&format!("exception {:x} in {} +{:x}", r.ExceptionCode as u32, name.rsplit('\\').next().unwrap_or(""), at.wrapping_sub(m as usize)));
            }
            0 // Windows goes on as always
        }
        unsafe { SetUnhandledExceptionFilter(Some(fell)); }
    }
    pub fn down(vk: i32) -> bool { vk > 0 && unsafe { GetAsyncKeyState(vk) } < 0 }
    /// How long nobody has touched keyboard or mouse, in milliseconds.
    pub fn idle() -> u32 { let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 }; unsafe { if GetLastInputInfo(&mut i) == 0 { 0 } else { GetTickCount().wrapping_sub(i.dwTime) } } }
    /// The window in front and its program; zeros while there is none.
    pub fn front() -> (isize, u32) { let w = unsafe { GetForegroundWindow() }; (w as isize, owner(w)) }
    fn owner(w: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(w, &mut p); } p }
    pub fn area(window: isize) -> Option<super::Area> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        (unsafe { GetWindowRect(window as _, &mut r) } != 0).then_some([r.left, r.top, r.right, r.bottom])
    }
    #[link(name = "dwmapi")]
    extern "system" { fn DwmGetWindowAttribute(w: HWND, what: u32, to: *mut core::ffi::c_void, size: u32) -> i32; }
    /// On the desktop at all: not minimised, not on another virtual desktop, not a sleeping app that Windows only calls visible.
    unsafe fn there(w: HWND) -> bool {
        let mut cloaked = 0u32;
        IsWindowVisible(w) != 0 && IsIconic(w) == 0 && !(DwmGetWindowAttribute(w, 14 /* DWMWA_CLOAKED */, &mut cloaked as *mut u32 as _, 4) == 0 && cloaked != 0)
    }
    /// Is this still the window of that program, and on the desktop, perhaps behind others?
    pub fn shown(window: isize, pid: u32) -> bool { window != 0 && owner(window as _) == pid && unsafe { there(window as _) } }
    /// Does another window hide this part of `window`? What only lies on top of everything (Steam, Discord, Game Bar, Alt+Tab, the taskbar) leaves the game in sight, except our own window while it is used.
    pub fn covered(window: isize, part: super::Area) -> bool {
        struct Look { window: isize, pid: u32, front: isize, part: super::Area, hit: bool }
        // From the top one down.
        unsafe extern "system" fn next(w: HWND, l: LPARAM) -> i32 {
            let l = &mut *(l as *mut Look);
            if w as isize == l.window { return 0; }
            let (pid, style) = (owner(w), GetWindowLongW(w, GWL_EXSTYLE) as u32);
            let used = w as isize == l.front && pid == std::process::id();
            if pid == l.pid || style & WS_EX_TRANSPARENT != 0 || style & WS_EX_TOPMOST != 0 && !used || !there(w) { return 1; }
            l.hit = area(w as isize).is_some_and(|a| super::meets(a, l.part));
            !l.hit as i32
        }
        let mut l = Look { window, pid: owner(window as _), front: front().0, part, hit: false };
        unsafe { EnumWindows(Some(next), &mut l as *mut Look as LPARAM); }
        l.hit
    }
    /// Does a copy started as administrator hold `mutex` (the one of the single-instance plugin)? It cannot be reached from here, so the user is told.
    pub fn runs_as_admin(mutex: &str) -> bool {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe {
            let h = OpenMutexW(MUTEX_ALL_ACCESS, 0, wide(mutex).as_ptr());
            if !h.is_null() { CloseHandle(h); return false; }
            if GetLastError() != ERROR_ACCESS_DENIED { return false; }
            MessageBoxW(std::ptr::null_mut(), wide("Vox I/O is already running as administrator. Open it from its icon next to the clock.").as_ptr(), wide("Vox I/O").as_ptr(), MB_ICONINFORMATION);
        }
        true
    }
    /// Takes a hidden window out of the taskbar and of Alt+Tab.
    pub fn no_switching(window: isize) {
        unsafe { let s = GetWindowLongW(window as _, GWL_EXSTYLE) as u32; SetWindowLongW(window as _, GWL_EXSTYLE, ((s & !WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW) as i32); }
    }
    /// Shows a window above all others, or hides it. The window in front stays the active one.
    pub fn show_above(window: isize, on: bool) {
        unsafe { SetWindowPos(window as _, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if on { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW }); }
    }
    /// Does this program run as administrator, and we do not? Then Windows hides every key from us while it is in front.
    pub fn above(pid: u32) -> bool {
        // None: it does not let us look, which is how it is from below.
        unsafe fn high(h: HANDLE) -> Option<bool> {
            let mut t = std::ptr::null_mut(); if OpenProcessToken(h, TOKEN_QUERY, &mut t) == 0 { return (GetLastError() != ERROR_ACCESS_DENIED).then_some(false); }
            let (mut e, mut n) = (TOKEN_ELEVATION { TokenIsElevated: 0 }, 0); let ok = GetTokenInformation(t, TokenElevation, &mut e as *mut _ as _, std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut n) != 0; CloseHandle(t);
            Some(ok && e.TokenIsElevated != 0)
        }
        unsafe {
            if high(GetCurrentProcess()) != Some(false) { return false; }
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid); if h.is_null() { return false; }
            let r = high(h).unwrap_or(true); CloseHandle(h); r
        }
    }
    /// Were we given more rights than the other programs of the user? Not where Windows has that question switched off: there all of them have the same.
    pub fn raised() -> bool {
        unsafe {
            let mut t = std::ptr::null_mut(); if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return false; }
            let (mut e, mut n) = (0i32, 0); let ok = GetTokenInformation(t, TokenElevationType, &mut e as *mut _ as _, 4, &mut n) != 0; CloseHandle(t);
            ok && e == TokenElevationTypeFull
        }
    }
    /// Where a running program was started from. Asks Windows only; the program is not opened for reading.
    pub fn path(pid: u32) -> Option<String> {
        if pid == 0 { return None; }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() { return None; }
            let (mut b, mut n, mut code) = ([0u16; 1024], 1024u32, 0u32);
            let ok = GetExitCodeProcess(h, &mut code) != 0 && code == 259 /* still running */ && QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0;
            CloseHandle(h);
            ok.then(|| String::from_utf16_lossy(&b[..n as usize]))
        }
    }
    /// Puts a picture (RGBA) on the title bar or, when `big`, on the taskbar.
    pub fn icon(window: isize, rgba: &[u8], size: usize, big: bool) {
        static OLD: std::sync::Mutex<[isize; 2]> = std::sync::Mutex::new([0; 2]);
        if rgba.len() != size * size * 4 { return; }
        let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        // One bit per point, set where nothing is drawn; rows end on 16 bits.
        let row = size.div_ceil(16) * 2;
        let mut mask = vec![0u8; row * size];
        for (i, p) in rgba.chunks_exact(4).enumerate() { if p[3] == 0 { mask[i / size * row + i % size / 8] |= 0x80 >> (i % size % 8); } }
        unsafe {
            let h = CreateIcon(std::ptr::null_mut(), size as i32, size as i32, 1, 32, mask.as_ptr(), bgra.as_ptr());
            if h.is_null() { return; }
            SendMessageW(window as _, WM_SETICON, big as usize, h as isize);
            let old = std::mem::replace(&mut OLD.lock().unwrap()[big as usize], h as isize);
            if old != 0 { DestroyIcon(old as _); }
        }
    }
    pub fn crypt(data: &[u8], enc: bool) -> Option<Vec<u8>> {
        let i = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut o = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        unsafe {
            let ok = if enc { CryptProtectData(&i, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) }
                else { CryptUnprotectData(&i, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) };
            if ok == 0 { return None; }
            let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
            LocalFree(o.pbData as _);
            Some(v)
        }
    }
}
#[cfg(not(windows))]
mod imp {
    pub fn catch_falls() {}
    pub fn down(_: i32) -> bool { false }
    pub fn idle() -> u32 { 0 }
    pub fn front() -> (isize, u32) { (0, 0) }
    pub fn area(_: isize) -> Option<super::Area> { None }
    pub fn shown(_: isize, _: u32) -> bool { false }
    pub fn covered(_: isize, _: super::Area) -> bool { false }
    pub fn above(_: u32) -> bool { false }
    pub fn raised() -> bool { false }
    pub fn path(_: u32) -> Option<String> { None }
    #[allow(dead_code)]
    pub fn icon(_: isize, _: &[u8], _: usize, _: bool) {}
    #[cfg(not(test))]
    pub fn crypt(_: &[u8], _: bool) -> Option<Vec<u8>> { None }
    // Stands in for Windows in the tests, which can also switch it off.
    #[cfg(test)]
    thread_local!(pub static BROKEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    #[cfg(test)]
    pub fn crypt(b: &[u8], enc: bool) -> Option<Vec<u8>> {
        let turn = |b: &[u8]| b.iter().map(|x| x ^ 0x5a).collect::<Vec<u8>>();
        if BROKEN.get() { None } else if enc { Some([b"win".as_slice(), &turn(b)].concat()) } else { b.strip_prefix(b"win").map(turn) }
    }
}
#[allow(unused_imports)]
pub use imp::icon;
#[cfg(windows)]
pub use imp::{no_switching, runs_as_admin, show_above};
#[cfg(all(test, not(windows)))]
pub use imp::BROKEN;
pub use imp::{above, catch_falls, raised, area, covered, down, idle, front, path, shown};
/// Left, top, right, bottom.
pub type Area = [i32; 4];
/// Does `window` lie over `part`? The edge does not count: Windows gives every window an invisible border, and a maximised one reaches onto the next screen with it.
pub fn meets(window: Area, part: Area) -> bool { let e = 24; window[0] + e < part[2] && window[2] - e > part[0] && window[1] + e < part[3] && window[3] - e > part[1] }
const TAG: &str = "dpapi:";
pub fn locked(s: &str) -> bool { s.starts_with(TAG) }
/// Empty when it can't be encrypted: better to ask again than to store it readable.
pub fn protect(s: &str) -> String {
    if s.is_empty() { return String::new(); }
    imp::crypt(s.as_bytes(), true).map(|v| TAG.to_string() + &v.iter().map(|b| format!("{b:02x}")).collect::<String>()).unwrap_or_default()
}
/// The same for more than a password: bytes, for a file of its own.
pub fn lock(b: &[u8]) -> Option<Vec<u8>> { imp::crypt(b, true) }
pub fn unlock(b: &[u8]) -> Option<Vec<u8>> { imp::crypt(b, false) }
pub fn unprotect(s: &str) -> String {
    let Some(h) = s.strip_prefix(TAG) else { return s.into() };
    let b: Option<Vec<u8>> = (0..h.len() / 2).map(|i| h.get(i * 2..i * 2 + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect();
    b.and_then(|b| imp::crypt(&b, false)).and_then(|v| String::from_utf8(v).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_on_the_next_screen_is_not_in_the_way() {
        let over = [16, 16, 316, 416];
        assert!(!meets([-1928, -8, 8, 1048], over), "maximised to the left of it");
        assert!(meets([-8, -8, 1928, 1048], over) && meets([200, 200, 900, 700], over));
        assert!(!meets([600, 200, 900, 700], over));
    }
}
