use super::*;
#[cfg(test)]
mod tests;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX: usize = 12;
const FRESH: u64 = 1550;
const PERIOD: u64 = 500;
fn slot(ip: Ipv4Addr) -> u8 {
    ip.octets()[3]
}
fn id(p: &Peer) -> Option<u32> {
    p.addr.id.parse().ok()
}
fn direct(p: &Peer, now: u64) -> Option<u8> {
    if p.addr.route != 1 || now.saturating_sub(p.route_at) > 4000 {
        return None;
    }
    let (rtt, loss) = p.link.metrics(now);
    if loss? > 5 {
        return None;
    }
    let ms = rtt? + p.link.jitter.round() as u32;
    (ms <= 120).then_some(ms as u8)
}
#[derive(Default)]
pub(super) struct Offer {
    when: u64,
    serial: u32,
    used: u8,
    capacity: u8,
    links: Vec<[u8; 4]>,
}
impl Offer {
    pub(super) fn receive(&mut self, serial: u32, data: &[u8], now: u64) {
        if data.len() < 2
            || data.len() > 2 + 4 * MAX
            || (data.len() - 2) % 4 != 0
            || data[1] > 6
            || data[0] > data[1]
        {
            return;
        }
        if self.serial != 0 && serial.wrapping_sub(self.serial) as i32 <= 0 {
            return;
        }
        self.when = now;
        self.serial = serial;
        self.used = data[0];
        self.capacity = data[1];
        self.links = data[2..]
            .chunks_exact(4)
            .map(|v| [v[0], v[1], v[2], v[3]])
            .collect();
    }
    fn fresh(&self, now: u64) -> bool {
        self.serial != 0 && now.saturating_sub(self.when) <= FRESH
    }
    fn entry(&self, dst: u8) -> Option<[u8; 4]> {
        self.links.iter().copied().find(|r| r[0] == dst)
    }
}
#[derive(Default)]
struct Choice {
    via: Option<u8>,
    since: u64,
    attempts: Vec<u8>,
    live: bool,
    retry_at: u64,
    alternatives: u8,
    remote: u32,
}
#[derive(Default)]
pub(super) struct Plan {
    choices: BTreeMap<u8, Choice>,
    slots: Vec<[u32; 2]>,
    next: u64,
    seq: u32,
    advertised: bool,
}
#[derive(Default, Deserialize)]
struct Status {
    nonce: String,
    serial: u64,
    ready: Vec<[u32; 2]>,
    bytes: u64,
    packets: u64,
    limited: u64,
    sent: u64,
}
#[derive(Default, Serialize)]
struct Rules {
    nonce: String,
    serial: u64,
    cap: u32,
    routes: Vec<[u32; 2]>,
    accept: Vec<[u32; 2]>,
}
pub struct Bridge {
    sock: UdpSocket,
    nonce: String,
    seq: u64,
    last: Option<u64>,
    status: Status,
    pressure: u64,
    prev: u64,
    at: u64,
    kbps: u64,
    endpoint: Option<SocketAddr>,
}
impl Bridge {
    pub fn new() -> Option<Self> {
        let sock = UdpSocket::bind(("127.0.0.1", 0)).ok()?;
        sock.set_nonblocking(true).ok()?;
        Some(Self {
            sock,
            nonce: crate::platform::random().ok()?,
            seq: 0,
            last: None,
            status: Status::default(),
            pressure: 0,
            prev: 0,
            at: 0,
            kbps: 0,
            endpoint: None,
        })
    }
    pub fn connection(&self) -> Value {
        json!({"port":self.sock.local_addr().map(|a|a.port()).unwrap_or(0),"nonce":self.nonce})
    }
    fn online(&self, t: u64) -> bool {
        self.last.is_some_and(|v| t.saturating_sub(v) < 500)
    }
    pub fn update(&mut self, session: Option<&mut Session>, cfg: &Config, t: u64) {
        let mut reply = false;
        let mut buf = [0; 2048];
        for _ in 0..5 {
            let Ok((n, addr)) = self.sock.recv_from(&mut buf) else {
                break;
            };
            if !addr.ip().is_loopback() {
                continue;
            }
            let Ok(status) = serde_json::from_slice::<Status>(&buf[..n]) else {
                continue;
            };
            if status.nonce != self.nonce
                || status.serial < self.status.serial
                || status.serial > self.seq
            {
                continue;
            }
            if status.limited > self.status.limited {
                self.pressure = t + 30000
            }
            if t >= self.at + 1000 {
                self.kbps =
                    status.bytes.saturating_sub(self.prev).saturating_mul(8) / (t - self.at);
                self.prev = status.bytes;
                self.at = t;
            }
            self.status = status;
            self.last = Some(t);
            self.endpoint = Some(addr);
            reply = true;
        }
        let mut rules = Rules::default();
        if let Some(s) = session {
            let enabled = cfg.assist && s.room.id > 0 && self.online(t);
            if enabled {
                rules.cap = cfg.upload;
                let limit = if t < self.pressure {
                    0
                } else {
                    (cfg.upload / 384).clamp(1, 6) as usize
                };
                s.plan(t, limit, &self.status.ready, &mut rules);
            } else {
                s.clear_plan()
            }
        }
        if reply {
            self.publish(rules)
        }
    }
    fn publish(&mut self, mut rules: Rules) {
        if let Some(dest) = self.endpoint {
            self.seq += 1;
            rules.serial = self.seq;
            rules.nonce = self.nonce.clone();
            if let Ok(data) = serde_json::to_vec(&rules) {
                let _ = self.sock.send_to(&data, dest);
            }
        }
    }
    pub fn clear(&mut self) {
        self.publish(Rules::default())
    }
    pub fn view(&self, t: u64) -> Value {
        json!({"ready":self.online(t),"active":if self.online(t){self.status.ready.len()}else{0},"kbps":self.kbps,
 "packets":self.status.packets,"limited":self.status.limited,"sent":self.status.sent,"cooldown":self.pressure.saturating_sub(t).div_ceil(1000)})
    }
}
fn mix(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
fn score(src: u8, dst: u8, h: u8, ms: u32, used: u8, cap: u8) -> u32 {
    let k = (u32::from(src) << 8) | u32::from(dst);
    ms + 90 * u32::from(used) / u32::from(cap.max(1)) + mix(k ^ ((u32::from(h) + 1) * 65537)) % 47
}
impl Session {
    pub fn clear_plan(&mut self) {
        if self.plan.advertised {
            self.plan.advertised = false;
            self.plan.seq = self.plan.seq.wrapping_add(1).max(1);
            let withdrawal = self.packet(3, self.plan.seq as i32, &[0, 0]);
            for p in self
                .peers
                .values()
                .filter(|p| p.room == self.room.id && p.addr.route == 1 && p.online())
                .take(MAX)
            {
                let _ = self.socket.send_to(&withdrawal, (p.addr.ip, PORT));
            }
        }
        self.plan.choices.clear();
        self.plan.slots.clear();
        for p in self.peers.values_mut() {
            p.via = None;
            p.offer.links.clear();
            p.offer.capacity = 0;
        }
    }
    fn plan(&mut self, t: u64, cap: usize, ready: &[[u32; 2]], rules: &mut Rules) {
        let me = slot(self.ip);
        let room = self.room.id;
        if room == 0 {
            return;
        }
        let members: BTreeMap<_, _> = self
            .peers
            .values()
            .filter(|p| {
                p.room == room
                    && p.seen.is_some_and(|v| t.saturating_sub(v) < 2300)
                    && id(p).is_some()
            })
            .map(|p| (slot(p.addr.ip), p))
            .take(MAX)
            .collect();
        let links: BTreeMap<_, _> = members
            .iter()
            .filter_map(|(&k, p)| direct(p, t).map(|ms| (k, ms)))
            .collect();
        let approved = |p: &&Peer| {
            p.offer.fresh(t) && p.offer.entry(me).is_some_and(|v| v[1] <= 120 && v[2] == 0)
        };
        let mut incoming = vec![];
        for (&a, p) in &members {
            if !links.contains_key(&a) || !approved(p) {
                continue;
            }
            for &[b, delay, requested, _] in &p.offer.links {
                if delay != 255
                    || requested > MAX as u8
                    || requested == 0
                    || !links.contains_key(&b)
                    || a == b
                {
                    continue;
                }
                let Some(other) = members.get(&b) else {
                    continue;
                };
                if !approved(other) {
                    continue;
                }
                let pair = [id(p).unwrap(), id(other).unwrap()];
                incoming.push((
                    !self.plan.slots.contains(&pair),
                    requested,
                    links[&a] as u16 + links[&b] as u16,
                    pair,
                ));
            }
        }
        incoming.sort_unstable();
        let mut grants = BTreeSet::new();
        self.plan.slots.clear();
        for (_, _, _, pair) in incoming {
            if self.plan.slots.len() >= cap {
                break;
            }
            if grants.insert(pair) {
                self.plan.slots.push(pair)
            }
        }
        rules.accept = self.plan.slots.clone();
        let eligible = |p: &&Peer| p.addr.route == 2 && t.saturating_sub(p.route_at) < 4000;
        self.plan.choices.retain(|b, c| {
            members
                .get(b)
                .is_some_and(|p| eligible(p) && id(p) == Some(c.remote))
        });
        let mut selected = BTreeMap::new();
        for (&b, target) in &members {
            if !eligible(target) {
                continue;
            }
            let state = self.plan.choices.entry(b).or_insert_with(|| Choice {
                remote: id(target).unwrap(),
                ..Default::default()
            });
            let baseline = target.link.metrics(t).0.unwrap_or(140);
            let mut candidates = Vec::new();
            for (&h, &ms) in &links {
                let helper = members[&h];
                let offer = &helper.offer;
                if !offer.fresh(t) || offer.capacity == 0 {
                    continue;
                }
                let Some([_, second, _, ack]) = offer.entry(b) else {
                    continue;
                };
                let total = ms as u32 + second as u32;
                if total > 140 || second > 120 {
                    continue;
                }
                if state.via != Some(h)
                    && (total > baseline + 20
                        || offer.used >= offer.capacity
                        || state.attempts.contains(&h))
                {
                    continue;
                }
                candidates.push((
                    score(me, b, h, total, offer.used, offer.capacity),
                    h,
                    ack == 1,
                ));
            }
            candidates.sort_unstable();
            if let Some(h) = state.via {
                let current = candidates.iter().find(|e| e.1 == h);
                let was = state.live;
                state.live = current.is_some_and(|e| e.2);
                let failed = current.is_none()
                    || !state.live && (was || t.saturating_sub(state.since) >= 2300)
                    || was
                        && target
                            .link
                            .ack
                            .is_none_or(|ack| t.saturating_sub(ack) > 1800);
                if failed {
                    state.live = false;
                    state.via = None;
                    state.retry_at = t
                        + 500 * (1u64 << state.attempts.len())
                        + mix((me as u32) << 8 | b as u32) as u64 % 500;
                    if was {
                        state.retry_at += 8000
                    }
                }
            }
            if state.via.is_none()
                && state.attempts.len() < 3
                && t >= state.retry_at
                && !candidates.is_empty()
            {
                let h = candidates[0].1;
                state.via = Some(h);
                state.since = t;
                state.attempts.push(h);
                state.alternatives = candidates.len() as u8;
            }
            if let Some(h) = state.via {
                if state.live {
                    let hp = members[&h];
                    rules.routes.push([id(target).unwrap(), id(hp).unwrap()]);
                    selected.insert(b, hp.name.clone());
                }
            }
        }
        if t >= self.plan.next {
            self.plan.advertised = !links.is_empty();
            self.plan.next = t + PERIOD;
            self.plan.seq = self.plan.seq.wrapping_add(1).max(1);
            for &h in links.keys() {
                let peer = members[&h];
                let mut data = vec![self.plan.slots.len() as u8, cap as u8];
                for (&b, &delay) in &links {
                    let grant = [id(peer).unwrap(), id(members[&b]).unwrap()];
                    data.extend_from_slice(&[
                        b,
                        delay,
                        0,
                        (grants.contains(&grant) && ready.contains(&grant)) as u8,
                    ]);
                }
                for (&b, c) in &self.plan.choices {
                    if c.via == Some(h) && !links.contains_key(&b) && data.len() < 2 + 4 * MAX {
                        data.extend_from_slice(&[b, 255, c.alternatives, 0]);
                    }
                }
                let msg = self.packet(3, self.plan.seq as i32, &data);
                let _ = self.socket.send_to(&msg, (peer.addr.ip, PORT));
            }
        }
        for p in self.peers.values_mut() {
            p.via = selected.remove(&slot(p.addr.ip));
        }
    }
}
