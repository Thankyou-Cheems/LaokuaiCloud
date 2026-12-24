use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
};

pub mod assist;
pub const PORT: u16 = 39177;
pub fn valid_ip(ip: Ipv4Addr) -> bool {
    matches!(ip.octets(), [10, 203, 217, 1..=254])
}
pub fn name_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.encode_utf16().count() <= 16 && !s.chars().any(char::is_control)
}
pub fn host_ok(s: &str) -> bool {
    (2..=24).contains(&s.len())
        && s != "localhost"
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == 45)
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub assist: bool,
    pub upload: u32,
    pub nick: String,
    pub device: String,
    pub input: String,
    pub output: String,
    pub magic: bool,
    pub remember: bool,
    pub broadcast: bool,
    pub tray: bool,
    pub balance: bool,
    pub protect: bool,
    pub noise: bool,
    pub echo: bool,
    pub chimes: bool,
    pub threshold: u8,
    pub master: u8,
    pub bindings: [u16; 6],
    pub mode_key: u16,
    pub hands_free: bool,
    pub relay_mode: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            nick: String::new(),
            assist: true,
            upload: 2048,
            device: "lk-demo".into(),
            input: String::new(),
            output: String::new(),
            magic: false,
            remember: true,
            broadcast: false,
            tray: true,
            balance: true,
            protect: true,
            noise: true,
            echo: true,
            chimes: true,
            threshold: 47,
            master: 100,
            bindings: [66, 71, 86, 0, 0, 0],
            mode_key: 0,
            hands_free: false,
            relay_mode: false,
        }
    }
}
impl Config {
    pub fn push_to_talk(&self) -> bool {
        self.bindings[5] != 0 && !self.hands_free
    }
    pub fn valid(&self) -> bool {
        host_ok(&self.device)
            && (256..=8192).contains(&self.upload)
            && self.input.len() < 1024
            && self.output.len() < 1024
            && (25..=65).contains(&self.threshold)
            && self.master <= 150
            && (self.mode_key == 0 || self.bindings[5] != 0)
            && self
                .bindings
                .iter()
                .chain([&self.mode_key])
                .enumerate()
                .all(|(i, &k)| {
                    k == 0
                        || k <= 2047
                            && matches!(k&255,4..=15|19..=26|28..=90|93..=159|166..=254)
                            && !self.bindings[..i].contains(&k)
                })
    }
}

#[derive(Default)]
struct Link {
    window: VecDeque<bool>,
    pending: Option<(i32, u64)>,
    ack: Option<u64>,
    rtt: f64,
    jitter: f64,
}
impl Link {
    fn record(&mut self, ok: bool) {
        if self.window.len() == 20 {
            self.window.pop_front();
        }
        self.window.push_back(ok);
    }
    fn begin(&mut self, id: i32, t: u64) {
        if self.pending.replace((id, t)).is_some() {
            self.record(false)
        }
    }
    fn reply(&mut self, id: i32, t: u64) {
        if let Some((expected, start)) = self.pending {
            if expected != id || t < start {
                return;
            }
            self.pending = None;
            let elapsed = (t - start) as f64;
            if self.ack.is_some() {
                self.jitter = self.jitter * 0.8 + (self.rtt - elapsed).abs() * 0.2
            }
            self.rtt = if self.ack.is_none() {
                elapsed
            } else {
                self.rtt * 0.72 + elapsed * 0.28
            };
            self.ack = Some(t);
            self.record(true);
        }
    }
    fn metrics(&self, t: u64) -> (Option<u32>, Option<u32>) {
        let age = self.ack.map(|v| t.saturating_sub(v)).unwrap_or(u64::MAX);
        let loss = if self.window.len() >= 5 {
            Some(
                (100. * self.window.iter().filter(|v| !**v).count() as f64
                    / self.window.len() as f64)
                    .round() as u32,
            )
        } else {
            None
        };
        ((age <= 3200).then_some(self.rtt.round() as u32), loss)
    }
}

#[test]
fn stable_direct_audio_only_after_good_replies() {
    let mut s = Session::bind(Ipv4Addr::new(127, 0, 0, 216), "甲".into()).unwrap();
    let ip = Ipv4Addr::new(127, 0, 0, 215);
    s.join(1);
    s.routes(
        vec![Route {
            ip,
            id: "2".into(),
            host: "lk-2".into(),
            route: 1,
        }],
        0,
    );
    let p = s.peers.get_mut(&ip).unwrap();
    p.room = 1;
    p.seen = Some(0);
    for n in 0..5 {
        p.link.begin(n, n as u64 * 950);
        p.link.reply(n, n as u64 * 950 + 30);
    }
    assert_eq!(s.rate(3900), 32000);
    s.peers.get_mut(&ip).unwrap().link.record(false);
    assert_eq!(s.rate(4000), 24000);
    s.peers.get_mut(&ip).unwrap().addr.route = 2;
    assert_eq!(s.rate(4100), 16000);
}

#[derive(Clone, Deserialize)]
pub struct Route {
    pub ip: Ipv4Addr,
    pub id: String,
    pub host: String,
    pub route: u8,
}
pub struct Peer {
    offer: assist::Offer,
    pub(crate) via: Option<String>,
    pub addr: Route,
    pub name: String,
    pub room: u8,
    pub flags: u8,
    pub volume: f32,
    pub db: f64,
    pub heard: bool,
    seen: Option<u64>,
    route_at: u64,
    link: Link,
}
impl Peer {
    fn new(addr: Route, t: u64) -> Self {
        Self {
            addr,
            offer: Default::default(),
            via: None,
            name: String::new(),
            room: 0,
            flags: 0,
            volume: 1.,
            db: 0.,
            heard: false,
            seen: None,
            route_at: t,
            link: Link::default(),
        }
    }
    pub fn online(&self) -> bool {
        self.seen.is_some()
    }
    fn can_hear(&self, room: u8) -> bool {
        room != 0 && room == self.room && self.online() && self.flags & 2 == 0
    }
    fn reset_audio(&mut self) {
        self.db = 0.;
        self.heard = false
    }
    pub fn view(&self, t: u64) -> Value {
        let (ms, loss) = self.link.metrics(t);
        json!({"id":self.addr.id,"ip":self.addr.ip,"host":self.addr.host,"name":self.name,"room":self.room,"via":self.via,
 "route":if t.saturating_sub(self.route_at)>5500{0}else{self.addr.route},"ms":ms,"loss":loss,"flags":self.flags,
 "volume":self.volume,"db":self.db,"heard":self.heard,"stale":self.seen.is_none_or(|v|t.saturating_sub(v)>2700)})
    }
}

#[derive(Default)]
pub struct Room {
    pub id: u8,
    pub muted: bool,
    pub deaf: bool,
    pub blocked: bool,
    pub talking: bool,
    pub epoch: u32,
}
impl Room {
    pub fn reset(&mut self, id: u8) {
        *self = Self {
            id,
            muted: true,
            epoch: self.epoch.wrapping_add(1),
            ..Default::default()
        }
    }
    pub fn mute(&mut self, value: bool) {
        self.muted = value || self.deaf || self.id == 0;
        self.talking = false;
        self.blocked = false;
        self.epoch = self.epoch.wrapping_add(1);
    }
    fn flags(&self) -> u8 {
        self.muted as u8
            | ((self.deaf as u8) << 1)
            | (((!self.muted && self.talking) as u8) << 2)
            | (((!self.muted && self.blocked) as u8) << 3)
    }
}
pub struct Frame {
    pub ip: Ipv4Addr,
    pub seq: i32,
    pub payload: Vec<u8>,
}
pub struct Session {
    plan: assist::Plan,
    pub peers: BTreeMap<Ipv4Addr, Peer>,
    pub ip: Ipv4Addr,
    pub room: Room,
    pub failures: u32,
    socket: UdpSocket,
    name: String,
    seq: i32,
    probe: i32,
    next_probe: u64,
}
impl Session {
    pub fn bind(ip: Ipv4Addr, name: String) -> io::Result<Self> {
        if !valid_ip(ip) && !(cfg!(test) && ip.is_loopback()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let socket = UdpSocket::bind((ip, PORT))?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            plan: Default::default(),
            ip,
            name,
            socket,
            peers: BTreeMap::new(),
            room: Room {
                muted: true,
                epoch: 1,
                ..Default::default()
            },
            failures: 0,
            seq: 0,
            probe: 0,
            next_probe: 0,
        })
    }
    pub fn routes(&mut self, routes: Vec<Route>, now: u64) {
        self.peers
            .retain(|k, p| routes.iter().any(|r| r.ip == *k && r.id == p.addr.id));
        for r in routes {
            if r.ip == self.ip
                || (!valid_ip(r.ip) && !(cfg!(test) && r.ip.is_loopback()))
                || r.id.is_empty()
            {
                continue;
            }
            let p = self
                .peers
                .entry(r.ip)
                .or_insert_with(|| Peer::new(r.clone(), now));
            if p.addr.route != r.route {
                p.offer = Default::default();
                p.via = None;
                p.link = Link::default()
            }
            p.addr = r;
            p.route_at = now;
        }
    }
    pub fn members(&self) -> Vec<Value> {
        self.peers
            .values()
            .filter(|p| p.online() && p.room == self.room.id && p.room != 0)
            .map(|p| json!({"ip":p.addr.ip,"id":p.addr.id,"volume":p.volume}))
            .collect()
    }
    pub fn rate(&self, now: u64) -> u32 {
        let mut listeners = 0;
        let mut stable = true;
        for peer in self.peers.values().filter(|p| p.can_hear(self.room.id)) {
            listeners += 1;
            let fresh = now.saturating_sub(peer.route_at) <= 5500;
            if fresh && peer.addr.route == 2 {
                return 16000;
            }
            stable &= fresh
                && peer.addr.route == 1
                && matches!(peer.link.metrics(now), (Some(0..=120), Some(0)))
                && peer.link.jitter <= 15.;
        }
        if listeners != 0 && stable {
            32000
        } else {
            24000
        }
    }
    pub fn join(&mut self, id: u8) {
        if id > 3 || id == self.room.id {
            return;
        }
        self.clear_plan();
        self.room.reset(id);
        for p in self.peers.values_mut() {
            p.reset_audio()
        }
    }
    fn packet(&self, kind: u8, seq: i32, data: &[u8]) -> Vec<u8> {
        let mut bytes = vec![76, 75, 1, kind, self.room.id, self.room.flags()];
        bytes.extend(seq.to_le_bytes());
        bytes.extend(data);
        bytes
    }
    pub fn pulse(&mut self, now: u64, force: bool) {
        let probe = now >= self.next_probe;
        if !probe && !force {
            return;
        }
        if probe {
            self.probe = self.probe.wrapping_add(1);
            self.next_probe = now + 950;
        }
        let mut msg = self.packet(0, self.probe, self.name.as_bytes());
        if !probe {
            msg[5] |= 16;
        }
        for p in self.peers.values_mut() {
            if p.seen.is_some_and(|v| now.saturating_sub(v) > 4400) {
                p.seen = None;
                p.room = 0;
                p.reset_audio();
                p.link = Link::default();
            }
            if probe {
                p.link.begin(self.probe, now)
            }
            if self.socket.send_to(&msg, (p.addr.ip, PORT)).is_err() {
                self.failures += 1;
            }
        }
    }
    pub fn speak(&mut self, epoch: u32, data: &[u8]) {
        if self.room.muted
            || self.room.deaf
            || self.room.id == 0
            || epoch != self.room.epoch
            || !(1..=400).contains(&data.len())
        {
            return;
        }
        self.seq = self.seq.wrapping_add(1);
        let msg = self.packet(1, self.seq, data);
        for p in self.peers.values().filter(|p| p.can_hear(self.room.id)) {
            if self.socket.send_to(&msg, (p.addr.ip, PORT)).is_err() {
                self.failures += 1;
            }
        }
    }
    pub fn drain(&mut self, now: u64, mut audio: impl FnMut(Frame)) {
        let mut buf = [0u8; 512];
        for _ in 0..96 {
            let (n, src) = match self.socket.recv_from(&mut buf) {
                Ok((n, SocketAddr::V4(src))) => (n, src),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                _ => {
                    self.failures += 1;
                    break;
                }
            };
            if src.port() != PORT
                || !(11..=410).contains(&n)
                || buf[..3] != [76, 75, 1]
                || buf[4] > 3
            {
                continue;
            }
            let Some(p) = self.peers.get_mut(src.ip()) else {
                continue;
            };
            let seq = i32::from_le_bytes(buf[6..10].try_into().unwrap());
            match buf[3] {
                3 if self.room.id != 0
                    && buf[4] == self.room.id
                    && p.room == self.room.id
                    && p.addr.route == 1
                    && p.online() =>
                {
                    p.offer.receive(seq as u32, &buf[10..n], now)
                }
                0 if n <= 74 => {
                    let Ok(name) = std::str::from_utf8(&buf[10..n]) else {
                        continue;
                    };
                    if !name_ok(name) {
                        continue;
                    }
                    if p.room != buf[4] || p.name != name {
                        p.offer = Default::default();
                        p.reset_audio()
                    }
                    p.name = name.to_string();
                    p.room = buf[4];
                    p.flags = buf[5] & 15;
                    p.seen = Some(now);
                    if buf[5] & 16 == 0 {
                        buf[3] = 2;
                        let _ = self.socket.send_to(&buf[..n], src);
                    }
                }
                2 if n <= 74 => p.link.reply(seq, now),
                1 if !self.room.deaf
                    && self.room.id != 0
                    && p.room == self.room.id
                    && buf[4] == p.room
                    && p.seen.is_some_and(|v| now.saturating_sub(v) <= 4400) =>
                {
                    audio(Frame {
                        ip: *src.ip(),
                        seq,
                        payload: buf[10..n].to_vec(),
                    })
                }
                _ => (),
            }
        }
    }
}
