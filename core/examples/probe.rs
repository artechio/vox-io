//! Connects, prints what it sees for a few seconds, leaves. Usage: probe host:port name
use voxio_core::{audio::AudioCfg, net::ConnectReq, Engine};
use std::{sync::Arc, time::Duration};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let e = Engine::new(AudioCfg::default(), Default::default(), Default::default(), Arc::new(|n, v| if n != "mic" { println!("{n}: {}", v.to_string().chars().take(1500).collect::<String>()) }));
    e.connect(ConnectReq { address: a[1].clone(), nickname: a[2].clone(), ..Default::default() });
    std::thread::sleep(Duration::from_secs(25));
    e.disconnect();
    std::thread::sleep(Duration::from_secs(2));
}
