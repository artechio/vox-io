//! Voices from different directions: everybody in the channel has a seat, a little to the left or right, so several at once are easier to tell apart.
use crate::audio::FRAME;
use std::collections::HashMap;
use tsclientlib::ClientId;

/// From -1, all left, to 1. The first ones sit well apart, and nobody at the very edge.
const SEATS: [f32; 9] = [-0.45, 0.45, 0.0, -0.75, 0.75, -0.22, 0.22, -0.6, 0.6];

#[derive(Default)]
pub struct Seats { pub on: bool, of: HashMap<ClientId, usize>, at: HashMap<ClientId, f32> }
impl Seats {
    /// Who is here. Whoever stays keeps their seat; somebody new takes the first empty one.
    pub fn sit(&mut self, mut who: Vec<ClientId>) {
        who.sort_by_key(|c| c.0); self.of.retain(|k, _| who.contains(k)); self.at.retain(|k, _| who.contains(k));
        for c in who { if !self.of.contains_key(&c) { let n = (0..).find(|n| !self.of.values().any(|v| v == n)).unwrap_or(0); self.of.insert(c, n); } }
    }
    pub fn clear(&mut self) { self.of.clear(); self.at.clear(); }
    /// Alone with somebody they are in the middle, as everybody is when this is off.
    fn seat(&self, id: &ClientId) -> f32 { match self.of.get(id) { Some(n) if self.on && self.of.len() > 1 => SEATS[n % SEATS.len()], _ => 0.0 } }
    /// 10 ms of 48 kHz stereo, in place, equally loud from everywhere. A change of seat takes a moment.
    pub fn place(&mut self, id: &ClientId, x: &mut [f32]) {
        let to = self.seat(id); let was = self.at.get(id).copied().unwrap_or(to); let mut now = was + (to - was) * 0.05; if (now - to).abs() < 0.005 { now = to; }
        self.at.insert(*id, now); if was == 0.0 && now == 0.0 { return; }
        if x.len() != FRAME * 2 { return; }
        let side = |p: f32| { let a = (p + 1.0) * std::f32::consts::FRAC_PI_4; (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2) }; let (a, b) = (side(was), side(now));
        for (i, s) in x.chunks_exact_mut(2).enumerate() { let t = i as f32 / FRAME as f32; s[0] *= a.0 + (b.0 - a.0) * t; s[1] *= a.1 + (b.1 - a.1) * t; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everybody_keeps_a_seat() {
        let c = |v: &[u16]| v.iter().map(|i| ClientId(*i)).collect::<Vec<_>>(); let mut s = Seats { on: true, ..Default::default() };
        s.sit(c(&[7])); assert_eq!(s.seat(&ClientId(7)), 0.0); s.place(&ClientId(7), &mut [0.1; FRAME * 2]);
        s.sit(c(&[7, 3, 9])); let had = s.seat(&ClientId(9)); assert_eq!(s.seat(&ClientId(7)), SEATS[0]); assert_ne!(s.seat(&ClientId(3)), had);
        s.sit(c(&[9, 7, 12])); assert_eq!(s.seat(&ClientId(9)), had); assert!(s.seat(&ClientId(12)) != had && s.seat(&ClientId(12)) != SEATS[0]);
        let loud = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>(); let mut x = [0.1f32; FRAME * 2]; s.place(&ClientId(7), &mut x); assert!((x[0] - 0.1).abs() < 1e-6); for _ in 0..300 { x = [0.1; FRAME * 2]; s.place(&ClientId(7), &mut x); } assert!(x[0] > x[1] && (loud(&x) / loud(&[0.1; FRAME * 2]) - 1.0).abs() < 0.01);
        // Off: back to the middle, not at once, and then untouched.
        s.on = false; let mut y = [0.1f32; FRAME * 2]; s.place(&ClientId(7), &mut y); assert!(y[0] != y[1]); for _ in 0..300 { y = [0.1; FRAME * 2]; s.place(&ClientId(7), &mut y); } assert_eq!(y, [0.1; FRAME * 2]);
    }
}
