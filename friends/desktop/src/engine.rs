use crate::{session::*, worker::Worker};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use std::{
    collections::{BTreeSet, VecDeque},
    net::Ipv4Addr,
    sync::{
        mpsc::{self, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Control {
    pub smoke: bool,
    pub tx: SyncSender<(String, Value)>,
    pub view: Arc<Mutex<Value>>,
}
impl Control {
    pub fn read_view(&self, revision: Option<u64>) -> Option<Value> {
        let current = self.view.lock().unwrap();
        if revision.is_some() && current["revision"].as_u64() == revision {
            return None;
        }
        let mut result = current.clone();
        if self.smoke {
            result["smoke"] = json!(true);
        }
        Some(result)
    }

    pub fn start(smoke: bool) -> (Self, thread::JoinHandle<()>) {
        let (tx, rx) = mpsc::sync_channel(128);
        let view = Arc::new(Mutex::new(json!({"status":"boot"})));
        let target = view.clone();
        let handle = thread::spawn(move || {
            match Engine::new(if smoke {
                "--offline-check"
            } else {
                "--network"
            }) {
                Some(mut core) => core.run(rx, &target),
                None => {
                    *target.lock().unwrap() = json!({"status":"error","message":"无法启动 Windows 适配进程，请重新完整解压。"})
                }
            }
        });
        (Self { tx, view, smoke }, handle)
    }
    pub fn action(&self, k: &str, v: Value) {
        let _ = self.tx.try_send((k.into(), v));
    }
}

struct Engine {
    bridge: Option<assist::Bridge>,
    net: Worker,
    audio: Option<Worker>,
    cfg: Config,
    status: &'static str,
    session: Option<Session>,
    saved: bool,
    hub: bool,
    access: Value,
    control_seen: Option<u64>,
    ports: Value,
    levels: Value,
    audio_at: u64,
    respawn: u64,
    now: u64,
    notice: String,
    expires: u64,
    trace: VecDeque<String>,
    online: BTreeSet<Ipv4Addr>,
    last_cue: u64,
    trial_until: u64,
    dirty: bool,
    edit: bool,
    epoch: u32,
    write_at: u64,
    poll_at: u64,
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
impl Engine {
    fn new(kind: &str) -> Option<Self> {
        Some(Self {
            net: Worker::spawn(kind).ok()?,
            bridge: None,
            audio: None,
            cfg: Config::default(),
            status: "boot",
            session: None,
            saved: false,
            hub: false,
            access: Value::Null,
            control_seen: None,
            ports: json!([]),
            levels: json!({}),
            audio_at: 0,
            respawn: 0,
            now: 0,
            notice: String::new(),
            expires: 0,
            trace: VecDeque::new(),
            online: BTreeSet::new(),
            last_cue: 0,
            trial_until: 0,
            dirty: true,
            edit: false,
            epoch: 0,
            write_at: 0,
            poll_at: 0,
        })
    }
    fn info(&mut self, text: &str) {
        self.notice = text.to_string();
        self.expires = self.now + 6500;
    }
    fn send_audio(&self, event: Value) {
        if let Some(audio) = &self.audio {
            audio.send(event);
        }
    }
    fn cue(&mut self, index: u8) {
        if !self.cfg.chimes || self.cfg.master == 0 {
            return;
        }
        self.send_audio(json!({"op":"cue","cue":index}));
        self.last_cue = self.now;
    }
    fn reset(&mut self) {
        if let Some(bridge) = &mut self.bridge {
            bridge.clear();
        }
        self.session = None;
        self.hub = false;
        self.dirty = true;
        self.online.clear();
        self.levels = json!({});
    }
    fn sync_audio(&mut self) {
        let state = self.session.as_ref();
        let room = state.map(|s| &s.room);
        self.send_audio(json!({"op":"sync","cfg":self.cfg,
       "members":state.map(Session::members).unwrap_or_default(),"room":room.map_or(0,|v|v.id),
       "epoch":room.map_or(0,|v|v.epoch),"rate":state.map_or(24000,|v|v.rate(self.now)),
       "muted":room.is_none_or(|v|v.muted),"deaf":room.is_some_and(|v|v.deaf),"edit":self.edit}));
        self.dirty = false;
    }
    fn changed(&mut self, cue: Option<u8>) {
        if let Some(x) = &mut self.session {
            x.pulse(self.now, true);
        }
        self.sync_audio();
        if let Some(index) = cue {
            self.cue(index)
        }
    }
    fn mute(&mut self, text: &str) {
        if let Some(session) = &mut self.session {
            if !session.room.muted {
                session.room.mute(true);
                self.changed(None)
            }
        }
        if !text.is_empty() {
            self.info(text)
        }
    }
    fn join(&mut self, id: u8) {
        let Some(x) = &mut self.session else { return };
        if id > 3 || id == x.room.id {
            return;
        }
        x.join(id);
        if let Some(bridge) = &mut self.bridge {
            bridge.clear();
        }
        self.online.clear();
        self.levels = json!({});
        self.changed(Some(if id == 0 { 1 } else { 0 }));
    }
    fn start(&mut self, pw: &str) {
        if self.status != "idle" {
            return;
        }
        if !name_ok(&self.cfg.nick) {
            self.info("昵称需要 1–16 个字符。");
            return;
        }
        if !(pw.is_empty() && self.saved)
            && (!(16..=64).contains(&pw.len())
                || !pw
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == 45 || c == 95))
        {
            self.info("请填写群主提供的完整群密码。");
            return;
        }
        self.bridge = if self.cfg.relay_mode {
            None
        } else {
            assist::Bridge::new()
        };
        if self
            .net
            .send(json!({"op":"start","cfg":self.cfg,"password":pw,"bridge":self.bridge.as_ref().map(assist::Bridge::connection)}))
        {
            self.status = "starting";
            self.info("正在准备游戏网络，请留意系统授权窗口。");
        }
    }
    fn action(&mut self, op: &str, v: Value) {
        match op {
            "manage" if self.status == "online" => {
                if !self.net.send(json!({"op":"manage","cmd":v})) {
                    self.info("管理服务忙，请重试。")
                }
            }
            #[cfg(test)]
            "interrupt-audio" => {
                self.session.as_mut().unwrap().room.mute(false);
                self.audio.as_mut().unwrap().wait(0);
            }
            "connect" if self.status == "idle" => {
                self.cfg.nick = s(&v["nick"]).trim().to_string();
                self.cfg.remember = v["remember"] == true;
                self.start(s(&v["password"]).trim())
            }
            "stop" | "pause" if matches!(self.status, "online" | "waiting") => {
                self.reset();
                self.status = "stopping";
                self.net.send(json!({"op":op}));
            }
            "join" => {
                if let Some(n) = v.as_u64().filter(|n| *n <= 3) {
                    self.join(n as u8)
                }
            }
            "mic" | "deaf" => {
                let Some(x) = &mut self.session else { return };
                if self.edit || x.room.id == 0 {
                    return;
                }
                if op == "mic" {
                    if self.access["muted"] == true {
                        self.info("管理员已禁麦。");
                        return;
                    }
                    if x.room.deaf {
                        return;
                    }
                    if x.room.muted
                        && (self.now < self.trial_until
                            || self.audio.is_none()
                            || self.now > self.audio_at + 1500)
                    {
                        self.info("请先结束试麦，或等待音频设备就绪。");
                        return;
                    }
                    x.room.mute(!x.room.muted);
                    let muted = x.room.muted;
                    self.changed(Some(if muted { 4 } else { 5 }));
                } else {
                    x.room.deaf = !x.room.deaf;
                    x.room.mute(true);
                    let deaf = x.room.deaf;
                    self.changed(Some(if deaf { 6 } else { 7 }));
                }
            }
            "edit" => {
                self.edit = v == true;
                self.dirty = true;
            }
            "talk_mode" if !self.edit && self.cfg.bindings[5] != 0 => {
                let free = !self.cfg.hands_free;
                self.action("config", json!({"hands_free":free}));
                self.info(if free {
                    "已切换到自由说话。"
                } else {
                    "已切换到按键说话。"
                });
            }
            "volume" => {
                if let (Some(x), Ok(ip), Some(n)) = (
                    &mut self.session,
                    s(&v["ip"]).parse::<Ipv4Addr>(),
                    v["value"].as_f64(),
                ) {
                    if let Some(p) = x.peers.get_mut(&ip) {
                        p.volume = n.clamp(0., 2.) as f32;
                        self.dirty = true;
                    }
                }
            }
            "config" => {
                let mut patch = serde_json::to_value(&self.cfg).unwrap();
                if let Some(map) = v.as_object() {
                    for (k, value) in map {
                        if k != "nick" && patch.get(k).is_some() {
                            patch[k] = value.clone();
                        }
                    }
                }
                let Ok(cfg) = serde_json::from_value::<Config>(patch) else {
                    return;
                };
                if !cfg.valid() {
                    self.info("请检查设备名、快捷键是否有效或重复。");
                    return;
                }
                if (cfg.magic != self.cfg.magic
                    || cfg.relay_mode != self.cfg.relay_mode
                    || cfg.device != self.cfg.device
                    || cfg.broadcast != self.cfg.broadcast)
                    && self.status != "idle"
                {
                    self.info("请先退出对局并断开联机，再修改网络设置。");
                    return;
                }
                if self.cfg.assist && !cfg.assist {
                    if let Some(x) = &mut self.session {
                        x.clear_plan()
                    }
                    if let Some(bridge) = &mut self.bridge {
                        bridge.clear()
                    }
                }
                self.cfg = cfg;
                self.dirty = true;
                self.write_at = self.now + 320;
            }
            "scan" | "tone" | "trial" | "cancel" => {
                if op == "trial" || op == "tone" {
                    self.mute("");
                    self.trial_until = self.now + 700;
                }
                if op == "cancel" {
                    self.trial_until = 0
                }
                self.send_audio(json!({"op":op}));
            }
            "copy" => self.address(s(&v["ip"]), v["dns"] == true),
            "diagnostics" => {
                let mut log = format!(
                    "唠蒯 {} / EasyTier 2.7.1\r\nrelay_mode={}\r\n",
                    env!("CARGO_PKG_VERSION_PRE"),
                    self.cfg.relay_mode
                );
                if let Some(bridge) = &self.bridge {
                    log.push_str(&format!(
                        "assist={} cap_kbps={} relay={}\r\n",
                        self.cfg.assist,
                        self.cfg.upload,
                        bridge.view(self.now)
                    ));
                }
                for l in &self.trace {
                    log.push_str(l);
                    log.push_str("\r\n")
                }
                self.net.send(json!({"op":"copy","data":log}));
            }
            _ => (),
        }
    }
    fn address(&mut self, requested: &str, dns: bool) {
        let Some(x) = &self.session else { return };
        let ip = if requested.is_empty() {
            x.ip
        } else if let Ok(ip) = requested.parse::<Ipv4Addr>() {
            ip
        } else {
            return;
        };
        let host = if ip == x.ip {
            &self.cfg.device
        } else if let Some(p) = x.peers.get(&ip).filter(|p| p.online()) {
            &p.addr.host
        } else {
            return;
        };
        if dns && self.cfg.magic && self.unique(host) {
            self.net.send(json!({"op":"verify","ip":ip,"host":host}));
        } else {
            self.net
                .send(json!({"op":"copy","data":ip,"host":if dns{"fallback"}else{""}}));
        }
    }
    fn unique(&self, host: &str) -> bool {
        host_ok(host)
            && self.session.as_ref().is_some_and(|x| {
                x.peers.values().filter(|p| p.addr.host == host).count()
                    + usize::from(self.cfg.device == host)
                    == 1
            })
    }
    fn network_event(&mut self, v: Value) {
        match s(&v["kind"]) {
            "blocked" => {
                self.reset();
                self.status = "stopping";
                self.info(s(&v["text"]));
            }
            "managementLost" => self.control_seen = None,
            "management" => {
                let state = &v["state"];
                self.control_seen = Some(self.now);
                let before = self.access["muted"] == true;
                self.access = json!({"slot":state["slot"],"role":state["role"],"muted":state["muted"],"roles":state["roles"]});
                if let Some(room) = state["move"]["room"].as_u64().filter(|v| *v <= 3) {
                    self.join(room as u8);
                    self.mute("管理员已调整你的语音频道，麦克风已静音。");
                }
                if state["muted"] == true {
                    self.mute(if before { "" } else { "管理员已禁麦。" });
                } else if before {
                    self.info("禁麦已解除，请手动开麦。")
                }
            }
            "profile" => {
                let Ok(cfg) = serde_json::from_value::<Config>(v["cfg"].clone()) else {
                    self.status = "error";
                    return;
                };
                self.cfg = cfg;
                self.saved = v["saved"] == true;
                self.status = "idle";
                self.dirty = true;
                if v["auto"] == true && self.saved {
                    self.start("")
                }
            }
            "launched" => {
                self.status = "waiting";
                self.poll_at = self.now;
            }
            "stopped" => {
                self.reset();
                self.access = Value::Null;
                self.control_seen = None;
                self.status = "idle";
                self.saved = v["saved"] == true;
                self.info(s(&v["text"]));
            }
            "pollError" => {
                self.hub = false;
                self.info("联机状态读取超时，保留当前连接。");
            }
            "routes" if matches!(self.status, "online" | "waiting") => {
                let Ok(ip) = s(&v["ip"]).parse::<Ipv4Addr>() else {
                    self.reset();
                    self.status = "waiting";
                    return;
                };
                if !valid_ip(ip) {
                    return;
                }
                if self.session.as_ref().is_none_or(|x| x.ip != ip) {
                    self.reset();
                    match Session::bind(ip, self.cfg.nick.clone()) {
                        Ok(mut x) => {
                            self.epoch = self.epoch.wrapping_add(10000);
                            x.room.epoch = self.epoch;
                            self.session = Some(x);
                            self.status = "online";
                            self.notice.clear();
                        }
                        Err(_) => {
                            self.info("语音端口被占用，保留游戏网络并重试。");
                            return;
                        }
                    }
                }
                self.hub = v["hub"] == true;
                let x = self.session.as_mut().unwrap();
                if let Ok(routes) = serde_json::from_value(v["peers"].clone()) {
                    x.routes(routes, self.now);
                }
                let direct = x.peers.values().filter(|p| p.addr.route == 1).count();
                let relay = x
                    .peers
                    .values()
                    .filter(|p| p.addr.route == 2 && p.via.is_none())
                    .count();
                let assisted = x.peers.values().filter(|p| p.via.is_some()).count();
                self.trace.push_back(format!(
                    "+{}s hub={} p2p={} relay={} assisted={assisted} online={} room={} muted={} udp_errors={} audio={}",
                    self.now / 1000,
                    self.hub,
                    direct,
                    relay,
                    x.peers.values().filter(|p| p.online()).count(),
                    x.room.id,
                    x.room.muted,
                    x.failures,
                    self.audio.is_some()
                ));
                if self.trace.len() > 72 {
                    self.trace.pop_front();
                }
                self.dirty = true;
            }
            "notice" => self.info(s(&v["text"])),
            "verified" => {
                let Some(x) = &self.session else { return };
                let Ok(ip) = s(&v["ip"]).parse::<Ipv4Addr>() else {
                    return;
                };
                let host = s(&v["host"]);
                if !(ip == x.ip && host == self.cfg.device
                    || x.peers
                        .get(&ip)
                        .is_some_and(|p| p.online() && p.addr.host == host))
                {
                    self.info("地址已变化，请重试。");
                    return;
                }
                if v["ok"] == true && self.unique(host) {
                    self.net
                        .send(json!({"op":"copy","data":format!("{host}.lk.home.arpa")}));
                } else {
                    self.net
                        .send(json!({"op":"copy","data":ip,"host":"fallback"}));
                }
            }
            _ => (),
        }
    }
    fn audio_event(&mut self, mut v: Value) {
        match s(&v["kind"]) {
            "ready" => self.dirty = true,
            "devices" => self.ports = v["ports"].take(),
            "notice" => self.info(s(&v["text"])),
            "mute" => self.mute(s(&v["text"])),
            "shortcut" => {
                if !self.edit {
                    self.action(s(&v["key"]), Value::Null)
                }
            }
            "levels" => {
                self.audio_at = self.now;
                if !s(&v["trial"]).is_empty() {
                    self.trial_until = self.now + 440;
                }
                if let Some(x) = self.session.as_mut() {
                    if v["epoch"] != x.room.epoch {
                        return;
                    }
                    x.room.talking = v["talking"] == true && !x.room.muted;
                    x.room.blocked = v["blocked"] == true && !x.room.muted;
                    for p in x.peers.values_mut() {
                        p.heard = false;
                        p.db = 0.;
                    }
                    if let Some(members) = v["peers"].as_array() {
                        for level in members {
                            if let Ok(ip) = s(&level["ip"]).parse::<Ipv4Addr>() {
                                if let Some(p) = x.peers.get_mut(&ip) {
                                    p.db = level["db"].as_f64().unwrap_or_default();
                                    p.heard = level["heard"] == true;
                                }
                            }
                        }
                    }
                }
                self.levels = v;
            }
            "frame" => {
                if let Some(x) = self.session.as_mut() {
                    if let (Some(epoch), Ok(data)) =
                        (v["epoch"].as_u64(), STANDARD.decode(s(&v["data"])))
                    {
                        x.speak(epoch as u32, &data);
                    }
                }
            }
            _ => (),
        }
    }
    fn snapshot(&self) -> Value {
        let x = self.session.as_ref();
        let r = x.map(|x| &x.room);
        let peers: Vec<_> = x
            .into_iter()
            .flat_map(|x| x.peers.values())
            .filter(|p| p.online())
            .map(|p| p.view(self.now))
            .collect();
        json!({"relay":self.bridge.as_ref().map(|b|b.view(self.now)),"access":self.access,"managed":self.control_seen.is_some_and(|t|self.now.saturating_sub(t)<8500),"cfg":self.cfg,"ports":self.ports,"status":self.status,"saved":self.saved,"hub":self.hub,
      "ip":x.map(|x|x.ip),"peers":peers,"room":r.map_or(0,|r|r.id),"muted":r.is_none_or(|r|r.muted),"deaf":r.is_some_and(|r|r.deaf),
      "levels":self.levels,"message":if self.now<self.expires{&self.notice}else{""},"audio":self.audio.is_some()&&self.now<self.audio_at+3000})
    }
    fn media(&mut self) {
        let Some(x) = self.session.as_mut() else {
            return;
        };
        let pipe = &self.audio;
        let epoch = x.room.epoch;
        x.drain(self.now,|f|{
        if let Some(audio)=pipe{
            audio.send(json!({"op":"frame","ip":f.ip,"seq":f.seq,"epoch":epoch,"data":STANDARD.encode(f.payload)}));
        }
    });
        x.pulse(self.now, false);
        let in_room = |p: &Peer| p.online() && p.room == x.room.id && p.room > 0;
        let before = self.online.len();
        self.online
            .retain(|ip| x.peers.get(ip).is_some_and(in_room));
        let left = self.online.len() != before;
        let mut entered = false;
        for p in x.peers.values().filter(|p| in_room(p)) {
            entered |= self.online.insert(p.addr.ip);
        }
        if entered || left {
            let alert = !x.room.deaf && self.now >= self.last_cue + 1200;
            self.dirty = true;
            if alert {
                self.cue(if entered { 2 } else { 3 });
            }
        }
    }
    fn run(&mut self, rx: Receiver<(String, Value)>, view: &Mutex<Value>) {
        let start = Instant::now();
        let mut next = 0;
        let mut refresh = 0;
        let mut schedule = 0;
        let mut health = 0;
        'run: loop {
            self.now = start.elapsed().as_millis() as u64;
            for (k, v) in rx.try_iter().take(32) {
                if k == "quit" {
                    break 'run;
                }
                self.action(&k, v);
                refresh = 0;
            }
            while let Some(v) = self.net.recv() {
                self.network_event(v)
            }
            if self.now >= health {
                health = self.now + 350;
                if self.net.dead() && !matches!(self.status, "busy" | "error") {
                    self.reset();
                    self.status = "error";
                    self.info("联机进程已结束，请重新启动。");
                }
                if self.audio.as_mut().is_some_and(|x| x.dead())
                    || self.audio.is_some() && self.now > self.audio_at + 6000
                {
                    self.audio.take();
                    self.levels = json!({});
                    self.mute("音频服务中断，已静音，正在恢复。");
                    self.respawn = self.now + 1800;
                }
                if self.audio.is_none()
                    && self.now >= self.respawn
                    && !matches!(self.status, "busy" | "error")
                {
                    self.audio = Worker::spawn("--audio").ok();
                    self.respawn = self.now + 4000;
                    self.audio_at = self.now;
                    self.dirty = true;
                }
            }
            for _ in 0..96 {
                if let Some(v) = self.audio.as_ref().and_then(Worker::recv) {
                    self.audio_event(v)
                } else {
                    break;
                }
            }
            if self.now >= self.poll_at && matches!(self.status, "waiting" | "online") {
                self.net.send(json!({"op":"poll"}));
                self.poll_at = self.now + 1800;
            }
            if self.write_at > 0 && self.now >= self.write_at {
                self.net.send(json!({"op":"save","cfg":self.cfg}));
                self.write_at = 0;
            }
            self.media();
            if self.now >= schedule {
                if let Some(bridge) = &mut self.bridge {
                    bridge.update(self.session.as_mut(), &self.cfg, self.now);
                }
                schedule = self.now + 40;
            }
            if self.dirty || self.now >= next {
                self.sync_audio();
                next = self.now + 500;
            }
            if self.now >= refresh {
                update_view(view, self.snapshot());
                refresh = self.now + 150;
            }
            thread::sleep(Duration::from_millis(if self.session.is_some() {
                4
            } else {
                16
            }));
        }
        if self.write_at != 0 {
            self.net.send(json!({"op":"save","cfg":self.cfg}));
            thread::sleep(Duration::from_millis(75));
        }
        self.reset();
        self.net.close();
        if let Some(mut audio) = self.audio.take() {
            audio.wait(2)
        }
        self.net.wait(13);
    }
}

fn update_view(view: &Mutex<Value>, mut state: Value) {
    let mut current = view.lock().unwrap();
    let revision = current["revision"].as_u64().unwrap_or(0);
    state["revision"] = json!(revision);
    if state != *current {
        state["revision"] = json!(revision + 1);
        *current = state;
    }
}

#[cfg(test)]
#[path = "voice_tests.rs"]
mod voice_tests;

#[cfg(test)]
#[test]
fn moderator_boundaries() {
    let mut e = Engine::new("--standby").unwrap();
    e.status = "online";
    let mut x = Session::bind("127.0.0.226".parse().unwrap(), "验证".into()).unwrap();
    x.join(1);
    x.room.mute(false);
    e.session = Some(x);
    let update = |locked: bool, mv: Value| json!({"kind":"management","state":{"role":0,"slot":19,"muted":locked,"roles":[],"move":mv}});
    e.network_event(update(true, Value::Null));
    assert_eq!(e.snapshot()["muted"], true);
    e.network_event(update(true, json!({"room":3})));
    e.action("mic", Value::Null);
    assert_eq!(e.snapshot()["room"], 3);
    assert!(e.notice.contains("禁麦"));
    e.network_event(update(false, Value::Null));
    assert_eq!(e.snapshot()["muted"], true);
    e.network_event(json!({"kind":"blocked","text":"removed"}));
    assert!(e.session.is_none());
    assert_eq!(e.status, "stopping");
}

#[cfg(test)]
#[test]
fn audio_recovery_keeps_session_muted() {
    let mut engine = Engine::new("--standby").unwrap();
    engine.status = "online";
    engine.poll_at = u64::MAX;
    let mut session = Session::bind("127.0.0.225".parse().unwrap(), "恢复测试".into()).unwrap();
    session.join(1);
    engine.session = Some(session);
    let (tx, rx) = mpsc::sync_channel(8);
    let view = Arc::new(Mutex::new(Value::Null));
    let target = view.clone();
    let worker = thread::spawn(move || engine.run(rx, &target));
    let until = |ready: fn(&Value) -> bool| {
        for _ in 0..200 {
            {
                let v = view.lock().unwrap();
                if !v.is_null() {
                    assert_eq!(v["ip"], "127.0.0.225");
                    assert_eq!(v["room"], 1);
                    if ready(&v) {
                        return;
                    }
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("audio recovery timed out");
    };
    until(|v| v["levels"]["meter"].is_number());
    tx.send(("interrupt-audio".into(), Value::Null)).unwrap();
    until(|v| v["audio"] == false && v["message"].as_str().unwrap().contains("已静音"));
    until(|v| v["audio"] == true && v["muted"] == true && v["levels"]["meter"].is_number());
    tx.send(("quit".into(), Value::Null)).unwrap();
    worker.join().unwrap();
}
