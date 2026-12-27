//! Whose fault it is when a voice breaks up. Every voice packet carries a number given by the one who speaks, so what is missing was lost
//! either on their way to the server or on ours from it. The packets between the server and us have numbers of their own: they tell our share.
use std::collections::{HashMap, HashSet};
use tsclientlib::ClientId;

/// Seconds that are looked at together.
const LAST: usize = 8;
/// From how much a voice is called broken, and until when it stays so.
const BAD: f32 = 0.06; const STILL: f32 = 0.03;
/// Fewer packets than this say nothing (20 ms each).
const ENOUGH: u32 = 60;
/// A hole in time without a missing number: the packets came, but late.
const HOLE: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whose { Them, Me, Server }
impl Whose { pub fn word(self) -> &'static str { match self { Whose::Them => "them", Whose::Me => "me", Whose::Server => "server" } } }

#[derive(Default)]
struct Secs { all: [u32; LAST], bad: [u32; LAST] }
impl Secs {
    fn add(&mut self, all: u32, bad: u32) { self.all[0] += all; self.bad[0] += bad; }
    fn turn(&mut self) { self.all.rotate_right(1); self.bad.rotate_right(1); self.all[0] = 0; self.bad[0] = 0; }
    fn share(&self) -> Option<f32> { let (a, b) = (self.all.iter().sum::<u32>(), self.bad.iter().sum::<u32>()); (a >= ENOUGH).then(|| b.min(a) as f32 / a as f32) }
    fn empty(&self) -> bool { self.all.iter().all(|n| *n == 0) }
}
#[derive(Default)]
struct One { next: u16, last: f64, talks: bool, secs: Secs }

#[derive(Default)]
pub struct Blame { people: HashMap<ClientId, One>, own: Secs, shown: HashSet<ClientId> }
impl Blame {
    /// `t`: seconds. `end`: the packet that ends a phrase. `used`: it came in time to be heard.
    pub fn packet(&mut self, from: ClientId, id: u16, end: bool, used: bool, t: f64) {
        let o = self.people.entry(from).or_default(); let quiet = t - o.last;
        let (ahead, behind) = (id.wrapping_sub(o.next), o.next.wrapping_sub(id));
        // Somebody new, or away meanwhile: what we could not hear is not lost.
        if quiet > 2.0 || (ahead > 250 && behind > 50) { *o = One { next: id.wrapping_add(1), last: t, talks: !end, secs: std::mem::take(&mut o.secs) }; o.secs.add(1, 0); return; }
        if ahead > 250 { if used { o.secs.bad[0] = o.secs.bad[0].saturating_sub(1); } return; } // late, but in time after all
        let hole = if o.talks && ahead == 0 && quiet > HOLE { (quiet / 0.02) as u32 } else { 0 };
        o.secs.add(ahead as u32 + 1 + hole, ahead as u32 + hole); o.next = id.wrapping_add(1); o.last = t; o.talks = !end;
    }
    /// Whispers have numbers of their own.
    pub fn forget(&mut self, from: ClientId) { self.people.remove(&from); }
    pub fn clear(&mut self) { *self = Self::default(); }
    /// Once a second: what our own line did with the voices. `shaky`: the answers of the server take turns being quick and slow.
    pub fn second(&mut self, all: u32, lost: u32) { self.own.turn(); self.own.add(all, lost); for o in self.people.values_mut() { o.secs.turn(); } self.people.retain(|_, o| !o.secs.empty()); }
    /// Everybody who breaks up, with whose fault it is and how much is missing.
    pub fn look(&mut self, shaky: bool) -> Vec<(ClientId, Whose, f32)> {
        let own = self.own.share().unwrap_or(0.0); let all: Vec<_> = self.people.iter().filter_map(|(k, o)| Some((*k, o.secs.share()?))).collect();
        let bad: Vec<_> = all.iter().filter(|(k, r)| *r >= if self.shown.contains(k) { STILL } else { BAD }).copied().collect(); self.shown = bad.iter().map(|b| b.0).collect();
        // Without our own share, what is left has to be theirs.
        let mine = |r: f32| (own >= 0.02 && r - own < own.max(0.04)) || (shaky && own + 0.02 > r - 0.1 && r < 0.4);
        let theirs = bad.iter().filter(|b| !mine(b.1)).count(); let server = theirs >= 3 && theirs * 3 >= all.len() * 2;
        let mut out: Vec<_> = bad.into_iter().map(|(k, r)| (k, if mine(r) { Whose::Me } else if server { Whose::Server } else { Whose::Them }, r)).collect(); out.sort_by_key(|o| o.0 .0); out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Ten seconds of `n` people talking. `up`: every how many-th packet each of them loses on the way to the server; `down`: we lose.
    fn talk(up: &[usize], down: usize) -> Vec<(u16, Whose)> {
        let mut b = Blame::default(); let mut wire = 0;
        for s in 0..10 {
            let (mut all, mut lost) = (0, 0);
            for i in 0..50usize { for (p, u) in up.iter().enumerate() {
                let id = (65000 + s * 50 + i) as u16; if *u > 0 && (i + p) % u == 0 { continue; }
                wire += 1; all += 1; if down > 0 && wire % down == 0 { lost += 1; continue; }
                b.packet(ClientId(p as u16), id, false, true, s as f64 + i as f64 * 0.02);
            } }
            b.second(all, lost);
        }
        b.look(false).into_iter().map(|(k, w, _)| (k.0, w)).collect()
    }
    #[test]
    fn everybody_gets_their_own_share() {
        assert_eq!(talk(&[0, 0, 0], 0), []);
        assert_eq!(talk(&[8, 0, 0], 0), [(0, Whose::Them)]);
        assert_eq!(talk(&[0, 0], 7), [(0, Whose::Me), (1, Whose::Me)]);
        assert_eq!(talk(&[6, 7, 8], 0), [(0, Whose::Server), (1, Whose::Server), (2, Whose::Server)]);
        // One of them is bad on top of ours.
        assert_eq!(talk(&[3, 0], 12), [(0, Whose::Them), (1, Whose::Me)]);
    }
    #[test]
    fn pauses_are_not_losses() {
        let mut b = Blame::default(); let (mut id, mut t) = (0u16, 0.0);
        for _ in 0..4 { for i in 0..60 { b.packet(ClientId(1), id, i == 59, true, t); id = id.wrapping_add(1); t += 0.02; } t += 0.8; b.second(50, 0); }
        assert!(b.look(false).is_empty());
        t += 60.0; id += 9000; for _ in 0..100 { b.packet(ClientId(1), id, false, true, t); id = id.wrapping_add(1); t += 0.02; } assert!(b.look(false).is_empty()); // was somewhere else
        // Two in the wrong order, both heard.
        for _ in 0..50 { b.packet(ClientId(1), id + 1, false, true, t); b.packet(ClientId(1), id, false, true, t + 0.01); id += 2; t += 0.04; } assert!(b.look(false).is_empty());
        // Everything arrives, but in heaps.
        for _ in 0..4 { for _ in 0..25 { b.packet(ClientId(1), id, false, true, t); id += 1; } t += 0.5; } assert_eq!(b.look(false)[0].1, Whose::Them);
    }
}
