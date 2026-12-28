//! Sound of another program (Spotify, a browser…), taken from Windows so the bot can play it.
//! Windows 10 2004 or newer. Only what that one program plays; never the microphone, never this app.

pub const FRAME: usize = 1920; // 20 ms of 48 kHz stereo
/// Queue entry for a program: "app:<pid>:<name>".
pub fn parse(loc: &str) -> Option<(u32, &str)> { let (pid, name) = loc.strip_prefix("app:")?.split_once(':')?; Some((pid.parse().ok()?, name)) }

#[cfg(windows)]
mod imp {
    use super::FRAME;
    use std::{collections::VecDeque, error::Error};
    use wasapi::*;
    use windows_sys::Win32::{Foundation::{CloseHandle, GetLastError, ERROR_INVALID_PARAMETER, HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT}, System::{Diagnostics::ToolHelp::*, Threading::{GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE}}};
    type Res<T> = Result<T, Box<dyn Error>>;

    /// Browsers and the like play through a helper process that may be replaced at any time.
    /// The first process of the same program stays, and the helpers are its children.
    fn root(pid: u32) -> u32 {
        let mut all = std::collections::HashMap::new();
        unsafe {
            let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if s == INVALID_HANDLE_VALUE { return pid; }
            let mut e: PROCESSENTRY32W = std::mem::zeroed(); e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(s, &mut e);
            while ok != 0 { all.insert(e.th32ProcessID, (e.th32ParentProcessID, e.szExeFile)); ok = Process32NextW(s, &mut e); }
            CloseHandle(s);
        }
        super::climb(pid, |p| all.get(&p).copied())
    }
    /// Held from the start: once a program has ended, Windows no longer knows its number.
    struct Alive(HANDLE);
    impl Alive {
        fn new(pid: u32) -> Res<Self> { unsafe { let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); if h.is_null() && GetLastError() == ERROR_INVALID_PARAMETER { return Err("the program is closed".into()); } Ok(Self(h)) } }
        fn gone(&self) -> bool { !self.0.is_null() && unsafe { WaitForSingleObject(self.0, 0) != WAIT_TIMEOUT } }
    }
    impl Drop for Alive { fn drop(&mut self) { if !self.0.is_null() { unsafe { CloseHandle(self.0); } } } }

    pub fn path(pid: u32) -> Option<String> {
        if pid == 0 { return None; }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid); if h.is_null() { return None; }
            let (mut b, mut n, mut code) = ([0u16; 1024], 1024u32, 0u32);
            let ok = GetExitCodeProcess(h, &mut code) != 0 && code == 259 /* still running */ && QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0; CloseHandle(h);
            ok.then(|| String::from_utf16_lossy(&b[..n as usize]))
        }
    }
    /// Programs that have a sound channel open, and whether they play right now.
    pub fn sessions() -> Vec<(u32, bool)> {
        std::thread::spawn(|| {
            let _ = initialize_mta();
            let mut out: Vec<(u32, bool)> = vec![];
            let Ok(all) = DeviceEnumerator::new().and_then(|e| e.get_device_collection(Direction::Render)) else { return out };
            for i in 0..all.get_nbr_devices().unwrap_or(0) {
                let Ok(list) = all.get_device_at_index(i).and_then(|d| d.get_iaudiosessionmanager()).and_then(|m| m.get_audiosessionenumerator()) else { continue };
                for k in 0..list.get_count().unwrap_or(0) {
                    let Ok(s) = list.get_session(k) else { continue };
                    let Ok(p) = s.get_process_id() else { continue };
                    let on = match s.get_state() { Ok(SessionState::Expired) => continue, Ok(SessionState::Active) => true, _ => false };
                    if p == 0 || p == std::process::id() { continue; }
                    let p = root(p);
                    match out.iter_mut().find(|o| o.0 == p) { Some(o) => o.1 |= on, None => out.push((p, on)) }
                }
            }
            out.sort_by_key(|o| !o.1);
            out
        }).join().unwrap_or_default()
    }

    /// Hands over 20 ms at a time until `give` says no.
    pub fn capture(pid: u32, mut give: impl FnMut(Option<Vec<f32>>) -> bool) -> Res<()> {
        let _ = initialize_mta();
        let (it, mut seen) = (Alive::new(pid)?, std::time::Instant::now());
        let fmt = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
        let mut c = AudioClient::new_application_loopback_client(pid, true)?;
        c.initialize_client(&fmt, Direction::Capture, StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 }, None)?;
        let (ev, cap) = (c.set_get_eventhandle()?, c.get_audiocaptureclient()?);
        let mut q: VecDeque<u8> = VecDeque::new();
        c.start_stream()?;
        loop {
            while cap.get_next_packet_size()?.unwrap_or(0) > 0 { cap.read_from_device_to_deque(&mut q)?; }
            while q.len() >= FRAME * 4 {
                let b: Vec<u8> = q.drain(..FRAME * 4).collect();
                if !give(Some(b.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())) { let _ = c.stop_stream(); return Ok(()); }
            }
            // A silent program sends nothing; that is no reason to stop.
            if ev.wait_for_event(500).is_err() && !give(None) { let _ = c.stop_stream(); return Ok(()); }
            if seen.elapsed().as_millis() > 500 { seen = std::time::Instant::now(); if it.gone() { let _ = c.stop_stream(); return Err("the program is closed".into()); } }
        }
    }
}
#[cfg(not(windows))]
mod imp {
    pub fn sessions() -> Vec<(u32, bool)> { vec![] }
    pub fn path(_: u32) -> Option<String> { None }
    pub fn capture(_: u32, _: impl FnMut(Option<Vec<f32>>) -> bool) -> Result<(), Box<dyn std::error::Error>> { Err("Windows only".into()) }
}
pub use imp::{capture, path, sessions};

/// What people call the program, from its path.
fn nice(path: &str) -> Option<String> {
    let f = path.rsplit(['\\', '/']).next()?; let n = f.rsplit_once('.').map_or(f, |n| n.0); if n.is_empty() { return None; }
    Some(match n.to_lowercase().as_str() { "msedge" => "Edge", "chrome" => "Chrome", "firefox" => "Firefox", "opera" => "Opera", "vlc" => "VLC", _ => n }.into())
}
/// Programs that can be heard: number, name, and whether they play right now; those come first.
pub fn list() -> Vec<(u32, String, bool)> { sessions().into_iter().filter_map(|(p, on)| Some((p, nice(&path(p)?)?, on))).collect() }
/// The number of a program changes with every start, and Windows gives the old one to somebody else. So the name decides.
pub fn find(pid: u32, name: &str) -> Option<u32> {
    if path(pid).and_then(|p| nice(&p)).as_deref() == Some(name) { return Some(pid); }
    list().into_iter().find(|l| l.1 == name).map(|l| l.0)
}

/// Up through the parents, as long as they are the same program.
#[cfg_attr(not(windows), allow(dead_code))]
fn climb<N: PartialEq>(mut pid: u32, of: impl Fn(u32) -> Option<(u32, N)>) -> u32 {
    for _ in 0..16 {
        let Some((up, name)) = of(pid) else { break };
        if up == 0 || up == pid || !of(up).is_some_and(|(_, n)| n == name) { break; }
        pid = up;
    }
    pid
}
#[cfg(test)]
mod tests {
    #[test]
    fn programs_have_a_name() {
        let n = |p| super::nice(p); assert_eq!((n(r"C:\x\msedge.exe").as_deref(), n(r"C:\a.b\Spotify.exe").as_deref(), n("")), (Some("Edge"), Some("Spotify"), None));
    }
    #[test]
    fn a_helper_leads_to_its_program() {
        let of = |p: u32| match p { 1 => Some((0, "explorer")), 10 => Some((1, "chrome")), 12 => Some((10, "chrome")), 13 => Some((12, "chrome")), 20 => Some((21, "x")), 21 => Some((20, "x")), _ => None };
        assert_eq!((super::climb(13, of), super::climb(10, of), super::climb(99, of)), (10, 10, 99));
        super::climb(20, of); // a circle ends
    }
}
