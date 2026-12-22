// Laokuai modification for EasyTier 2.7.1. Licensed under LGPL-3.0.
use serde::{Deserialize, Serialize};
use std::{
    net::UdpSocket,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const LEASE: Duration = Duration::from_millis(750);
#[derive(Default, Deserialize)]
struct Rules {
    nonce: String,
    serial: u64,
    cap: u32,
    routes: Vec<[u32; 2]>,
    accept: Vec<[u32; 2]>,
}
#[derive(Default, Serialize)]
struct Stats {
    nonce: String,
    serial: u64,
    ready: Vec<[u32; 2]>,
    bytes: u64,
    packets: u64,
    limited: u64,
    sent: u64,
}
struct State {
    expires: Instant,
    refill: Instant,
    tokens: u64,
    rules: Rules,
    stats: Stats,
}
impl State {
    fn new(now: Instant) -> Self {
        Self {
            expires: now,
            refill: now,
            tokens: 0,
            rules: Rules::default(),
            stats: Stats::default(),
        }
    }
    fn configure(&mut self, r: Rules, now: Instant) {
        if r.serial <= self.stats.serial
            || r.routes.len() > 16
            || r.accept.len() > 12
            || r.cap > 8192
        {
            return;
        }
        let rate = r.cap as u64 * 125;
        if self.rules.cap == 0 && self.stats.serial == 0 {
            self.tokens = rate / 10;
        }
        self.tokens = self.tokens.min((rate / 10).max(2048));
        self.stats.serial = r.serial;
        self.stats.ready = r.accept.clone();
        self.rules = r;
        self.expires = now + LEASE;
    }
    fn allow(&mut self, from: u32, to: u32, bytes: usize, count: usize, now: Instant) -> bool {
        if now >= self.expires || self.rules.cap < 128 || !self.rules.accept.contains(&[from, to]) {
            return false;
        }
        let rate = self.rules.cap as u64 * 125;
        let elapsed = now
            .saturating_duration_since(self.refill)
            .as_micros()
            .min(200_000) as u64;
        self.tokens = (self.tokens + rate * elapsed / 1_000_000).min((rate / 10).max(2048));
        self.refill = now;
        let cost = bytes as u64 + count as u64 * 112;
        if cost > self.tokens {
            self.stats.limited += 1;
            return false;
        }
        self.tokens -= cost;
        self.stats.bytes += cost;
        self.stats.packets += count as u64;
        true
    }
}
static CHANNEL: OnceLock<Option<Mutex<State>>> = OnceLock::new();
pub(super) fn start() {
    CHANNEL.get_or_init(|| {
        let addr = std::env::var("LK_ROOM_PORT").ok()?.parse::<u16>().ok()?;
        let nonce = std::env::var("LK_ROOM_NONCE").ok()?;
        if nonce.len() != 64 || addr == 0 {
            return None;
        }
        let sock = UdpSocket::bind(("127.0.0.1", 0)).ok()?;
        sock.connect(("127.0.0.1", addr)).ok()?;
        sock.set_nonblocking(true).ok()?;
        std::thread::Builder::new()
            .name("room-leases".into())
            .spawn(move || {
                let mut buf = [0; 2048];
                loop {
                    std::thread::sleep(Duration::from_millis(100));
                    let Some(Some(lock)) = CHANNEL.get() else {
                        continue;
                    };
                    for _ in 0..5 {
                        let Ok(n) = sock.recv(&mut buf) else { break };
                        if let Ok(r) = serde_json::from_slice::<Rules>(&buf[..n]) {
                            if r.nonce != nonce {
                                continue;
                            }
                            if let Ok(mut s) = lock.lock() {
                                s.configure(r, Instant::now())
                            }
                        }
                    }
                    let Ok(mut s) = lock.lock() else { break };
                    if Instant::now() >= s.expires {
                        s.stats.ready.clear();
                    }
                    s.stats.nonce.clone_from(&nonce);
                    let data = serde_json::to_vec(&s.stats);
                    drop(s);
                    if let Ok(data) = data {
                        let _ = sock.send(&data);
                    }
                }
            })
            .ok()?;
        Some(Mutex::new(State::new(Instant::now())))
    });
}
pub(super) fn via(dst: u32) -> Option<u32> {
    let mut s = CHANNEL.get()?.as_ref()?.lock().ok()?;
    if Instant::now() >= s.expires {
        return None;
    }
    let via = s.rules.routes.iter().find(|x| x[0] == dst)?[1];
    s.stats.sent += 1;
    Some(via)
}
pub(super) fn allow(from: u32, to: u32, bytes: usize, count: usize) -> bool {
    CHANNEL
        .get()
        .and_then(Option::as_ref)
        .and_then(|l| l.lock().ok())
        .is_some_and(|mut s| s.allow(from, to, bytes, count, Instant::now()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded() {
        let start = Instant::now();
        let mut s = State::new(start);
        let mut n = 0;
        for t in 0..10000 {
            let now = start + Duration::from_millis(t);
            if t % 100 == 0 {
                s.configure(
                    Rules {
                        serial: t + 1,
                        cap: 256,
                        accept: vec![[1, 2]],
                        ..Default::default()
                    },
                    now,
                )
            }
            if s.allow(1, 2, 888, 1, now) {
                n += 1
            }
            assert!(!s.allow(2, 1, 888, 1, now));
        }
        assert!((310..=323).contains(&n));
        assert!(!s.allow(1, 2, 888, 1, start + Duration::from_secs(11)));
    }
}
