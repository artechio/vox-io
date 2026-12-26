//! Windows bits: key state and per-user encryption for saved passwords.
#[cfg(windows)]
mod imp {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*, UI::Input::KeyboardAndMouse::GetAsyncKeyState};
    pub fn down(vk: i32) -> bool { vk > 0 && unsafe { GetAsyncKeyState(vk) } < 0 }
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
    pub fn down(_: i32) -> bool { false }
    pub fn crypt(_: &[u8], _: bool) -> Option<Vec<u8>> { None }
}
pub use imp::down;
const TAG: &str = "dpapi:";
/// Empty when it can't be encrypted: better to ask again than to store it readable.
pub fn protect(s: &str) -> String {
    if s.is_empty() { return String::new(); }
    imp::crypt(s.as_bytes(), true).map(|v| TAG.to_string() + &v.iter().map(|b| format!("{b:02x}")).collect::<String>()).unwrap_or_default()
}
pub fn unprotect(s: &str) -> String {
    let Some(h) = s.strip_prefix(TAG) else { return s.into() };
    let b: Option<Vec<u8>> = (0..h.len() / 2).map(|i| h.get(i * 2..i * 2 + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect();
    b.and_then(|b| imp::crypt(&b, false)).and_then(|v| String::from_utf8(v).ok()).unwrap_or_default()
}
