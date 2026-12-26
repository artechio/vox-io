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
    type Res<T> = Result<T, Box<dyn Error>>;

    /// Programs that have a sound channel open right now.
    pub fn sessions() -> Vec<u32> {
        std::thread::spawn(|| {
            let _ = initialize_mta();
            let mut out = vec![];
            let Ok(all) = DeviceEnumerator::new().and_then(|e| e.get_device_collection(Direction::Render)) else { return out };
            for i in 0..all.get_nbr_devices().unwrap_or(0) {
                let Ok(list) = all.get_device_at_index(i).and_then(|d| d.get_iaudiosessionmanager()).and_then(|m| m.get_audiosessionenumerator()) else { continue };
                for k in 0..list.get_count().unwrap_or(0) {
                    if let Ok(p) = list.get_session(k).and_then(|s| s.get_process_id()) { if p != 0 && p != std::process::id() && !out.contains(&p) { out.push(p); } }
                }
            }
            out
        }).join().unwrap_or_default()
    }

    /// Hands over 20 ms at a time until `give` says no.
    pub fn capture(pid: u32, mut give: impl FnMut(Option<Vec<f32>>) -> bool) -> Res<()> {
        let _ = initialize_mta();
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
        }
    }
}
#[cfg(not(windows))]
mod imp {
    pub fn sessions() -> Vec<u32> { vec![] }
    pub fn capture(_: u32, _: impl FnMut(Option<Vec<f32>>) -> bool) -> Result<(), Box<dyn std::error::Error>> { Err("Windows only".into()) }
}
pub use imp::{capture, sessions};
