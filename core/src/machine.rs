//! What Windows keeps in its registry, and the number servers tell computers apart by.
/// The same for everybody the library is used by would make all users of the app one computer: a server that limits how often
/// one may connect then turns the second user away. So it is made from this installation of Windows, hashed, as other clients do it.
pub fn number() -> Option<String> { guid().map(|g| of(&g)) }
fn of(guid: &str) -> String { let half = |n: &str| crate::face::md5(format!("vox-io {n} {guid}").as_bytes()); format!("{},{}", half("a"), half("b")) }

#[cfg(windows)]
fn guid() -> Option<String> { text(windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE, windows_sys::core::w!("SOFTWARE\\Microsoft\\Cryptography"), windows_sys::core::w!("MachineGuid")).filter(|g| !g.is_empty()) }
#[cfg(not(windows))]
fn guid() -> Option<String> { None }

#[cfg(windows)]
pub fn text(root: windows_sys::Win32::System::Registry::HKEY, key: windows_sys::core::PCWSTR, name: windows_sys::core::PCWSTR) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let mut b = [0u16; 1024]; let mut n = std::mem::size_of_val(&b) as u32;
    if unsafe { RegGetValueW(root, key, name, RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) } != 0 { return None; }
    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn computers_differ_and_the_id_of_windows_is_not_shown() {
        let (a, b) = (super::of("1111-a"), super::of("1111-b"));
        assert!(a != b && a == super::of("1111-a") && a.len() == 65 && a.as_bytes()[32] == b',' && !a.contains("1111-a") && a[..32] != a[33..]);
    }
}
