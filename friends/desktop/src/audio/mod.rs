mod devices;
mod dsp;
mod timeline;
use crate::{
    native::{emit, notice},
    platform::{pressed, squad},
    session::Config,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use devices::*;
use dsp::*;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    time::{Duration, Instant},
};
struct Audio {
    cfg: Config,
    ports: Ports,
    rescan: SyncSender<()>,
    devices: Receiver<Ports>,
    members: HashMap<String, Member>,
    epoch: u64,
    room: u64,
    muted: bool,
    deaf: bool,
    rate: i32,
    input: Option<Capture>,
    output: Option<Speaker>,
    filter: Option<Filter>,
    encoder: Option<Encoder>,
    gain: f32,
    captured_end: Option<u64>,
    cue: VecDeque<i16>,
    trial: Option<Vec<i16>>,
    play: bool,
    hold: u64,
    blocked: bool,
    talking: bool,
    down: [bool; 3],
    editing: bool,
    last: u64,
    retry: u64,
    deadline: u64,
}
impl Audio {
    fn new() -> Self {
        let (rescan, requests) = mpsc::sync_channel(1);
        let (results, devices) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            while requests.recv().is_ok() {
                if results.send(Ports::scan()).is_err() {
                    break;
                }
            }
        });
        Self {
            cfg: Config::default(),
            ports: Ports::scan(),
            rescan,
            devices,
            members: HashMap::new(),
            epoch: 0,
            room: 0,
            muted: true,
            deaf: false,
            rate: 24000,
            input: None,
            output: None,
            filter: None,
            encoder: None,
            gain: 1.,
            captured_end: None,
            cue: VecDeque::new(),
            trial: None,
            play: false,
            hold: 0,
            blocked: false,
            talking: false,
            down: [false; 3],
            editing: false,
            last: 0,
            retry: 0,
            deadline: 0,
        }
    }
    fn stop_input(&mut self) {
        self.captured_end = None;
        self.input = None;
        self.filter = None;
        self.encoder = None;
        self.talking = false;
        self.blocked = false;
        self.hold = 0;
    }
    fn cancel(&mut self) {
        if self.trial.take().is_some() {
            self.stop_input()
        }
        if self.play {
            self.cue.clear()
        }
        self.play = false;
    }
    fn fail(&mut self, now: u64) {
        self.muted = true;
        self.stop_input();
        self.output = None;
        self.cancel();
        self.cue.clear();
        self.retry = now + 1800;
        emit(json!({"kind":"mute","text":"音频设备中断，已静音。请检查设备后手动开麦。"}))
    }
    fn handle(&mut self, v: Value, now: u64) {
        match v["op"].as_str().unwrap_or_default() {
            "sync" => {
                let Ok(cfg) = serde_json::from_value::<Config>(v["cfg"].clone()) else {
                    return;
                };
                self.last = now;
                let room = v["room"].as_u64().unwrap_or(0);
                let deaf = v["deaf"] == true;
                let epoch = v["epoch"].as_u64().unwrap_or(0);
                if self.room != room || self.deaf != deaf {
                    self.cancel();
                    self.stop_input();
                    self.members.clear();
                    self.output = None;
                    self.cue.clear()
                }
                if cfg.input != self.cfg.input || cfg.output != self.cfg.output {
                    self.cancel();
                    self.stop_input();
                    self.output = None;
                    self.retry = 0;
                }
                if cfg.echo != self.cfg.echo || cfg.noise != self.cfg.noise {
                    self.filter = None
                }
                if !cfg.chimes && !self.play {
                    self.cue.clear()
                }
                self.room = room;
                self.deaf = deaf;
                self.epoch = epoch;
                let editing = v["edit"] == true;
                if editing != self.editing
                    || cfg.bindings != self.cfg.bindings
                    || cfg.mode_key != self.cfg.mode_key
                {
                    self.down.fill(true);
                }
                self.editing = editing;
                self.cfg = cfg;
                self.muted =
                    v["muted"] != false || room == 0 || deaf || self.trial.is_some() || self.play;
                if self.muted && self.trial.is_none() {
                    self.stop_input()
                }
                self.rate = match v["rate"].as_u64() {
                    Some(16000) => 16000,
                    Some(32000) => 32000,
                    _ => 24000,
                };
                let Some(list) = v["members"].as_array() else {
                    return;
                };
                self.members
                    .retain(|ip, p| list.iter().any(|m| m["ip"] == *ip && m["id"] == p.id));
                for m in list {
                    let Some(ip) = m["ip"].as_str() else { continue };
                    let id = m["id"].as_str().unwrap_or_default();
                    self.members
                        .entry(ip.into())
                        .or_insert_with(|| Member::new(id.into()))
                        .volume = m["volume"].as_f64().unwrap_or(1.).clamp(0., 2.) as f32;
                }
            }
            "frame" if !self.deaf && self.room != 0 && v["epoch"] == self.epoch => {
                if let (Some(p), Some(seq), Ok(data)) = (
                    self.members.get_mut(v["ip"].as_str().unwrap_or_default()),
                    v["seq"].as_i64(),
                    STANDARD.decode(v["data"].as_str().unwrap_or_default()),
                ) {
                    p.push(seq as i32, data, now)
                }
            }
            "cue"
                if self.cfg.chimes
                    && !self.play
                    && self.trial.is_none()
                    && self.cfg.master > 0
                    && self.ports.get(false, &self.cfg.output).is_some() =>
            {
                self.cue = tone(v["cue"].as_u64().unwrap_or_default() as usize).into()
            }
            "trial" | "tone" if self.muted => {
                self.cancel();
                self.cue.clear();
                if self.cfg.master == 0 || self.ports.get(false, &self.cfg.output).is_none() {
                    notice("请检查输出设备与总音量。");
                    return;
                }
                if v["op"] == "trial" {
                    self.trial = Some(Vec::with_capacity(240000));
                    self.deadline = now + 6200
                } else {
                    self.play = true;
                    self.cue = tone(0).into()
                }
            }
            "cancel" => self.cancel(),
            "scan" => self.scan(),
            _ => {}
        }
    }
    fn scan(&self) {
        let _ = self.rescan.try_send(());
    }
    fn keys(&mut self, now: u64) {
        let keys = [
            self.cfg.bindings[3],
            self.cfg.bindings[4],
            self.cfg.mode_key,
        ];
        for (i, key) in keys.into_iter().enumerate() {
            let down = pressed(key, false);
            if down
                && !self.down[i]
                && !self.editing
                && self.room > 0
                && !self.play
                && self.trial.is_none()
            {
                let action = ["mic", "deaf", "talk_mode"][i];
                emit(json!({"kind":"shortcut","key":action}))
            }
            self.down[i] = down;
        }
        if self.input.is_some()
            && !self.muted
            && self.cfg.protect
            && self.cfg.bindings[..3].iter().any(|&k| pressed(k, true))
            && (self.blocked || squad())
        {
            self.hold = now + 200
        }
        self.blocked = now < self.hold;
    }
    fn tick(&mut self, now: u64) -> Result<(), ()> {
        if now > self.last + 2500 && (!self.muted || self.trial.is_some()) {
            return Err(());
        }
        let active = self.room != 0 && !self.deaf && !self.members.is_empty();
        let capture = active && !self.muted || self.trial.is_some();
        if !capture {
            self.stop_input()
        }
        if self.trial.is_some() && now > self.deadline {
            return Err(());
        }
        if !active && self.cue.is_empty() && self.trial.is_none() {
            if now > self.deadline {
                self.output = None;
            }
            return Ok(());
        }
        if now < self.retry {
            return Ok(());
        }
        let out = self.ports.get(false, &self.cfg.output).ok_or(())?;
        if let Some(s) = &self.output {
            if out.0 != s.id || s.error.load(Ordering::Acquire) {
                return Err(());
            }
        } else {
            self.output = Some(Speaker::open(out)?)
        }
        self.output.as_mut().ok_or(())?.sync_history();
        if capture {
            let mic = self.ports.get(true, &self.cfg.input).ok_or(())?;
            if let Some(s) = &self.input {
                if mic.0 != s.id || s.error.load(Ordering::Acquire) {
                    return Err(());
                }
            } else {
                self.input = Some(Capture::open(mic)?);
            }
            if !self.muted && self.encoder.is_none() {
                self.encoder = Some(Encoder::new()?)
            }
            for _ in 0..3 {
                let Some((start, mut f)) = self.input.as_ref().and_then(|s| s.rx.try_recv().ok())
                else {
                    break;
                };
                if self.filter.is_none()
                    || self
                        .captured_end
                        .is_some_and(|end| end.abs_diff(start) > 288)
                {
                    self.filter = Some(Filter::new(self.cfg.noise, self.cfg.echo)?)
                }
                self.captured_end = Some(start + 960);
                let reference = self.output.as_ref().ok_or(())?.history.at(start);
                let voice =
                    self.filter
                        .as_mut()
                        .ok_or(())?
                        .apply(&mut f, &reference, self.cfg.threshold);
                if let Some(record) = &mut self.trial {
                    if !voice {
                        f.fill(0)
                    }
                    record.extend_from_slice(&f);
                    if record.len() >= 240000 {
                        let pcm = self.trial.take().unwrap();
                        self.stop_input();
                        if pcm.iter().any(|s| *s != 0) {
                            self.cue = pcm.into();
                            self.play = true
                        } else {
                            notice("没有检测到声音，请提高灵敏度。")
                        }
                        break;
                    }
                } else {
                    self.talking = voice
                        && !self.blocked
                        && !self.muted
                        && (!self.cfg.push_to_talk()
                            || !self.editing && pressed(self.cfg.bindings[5], false));
                    if self.talking {
                        let data = self.encoder.as_mut().ok_or(())?.encode(&f, self.rate)?;
                        emit(
                            json!({"kind":"frame","epoch":self.epoch,"data":STANDARD.encode(data)}),
                        );
                    }
                }
            }
        }
        let mut bus = [0.; 960];
        if active {
            for m in self.members.values_mut() {
                m.mix(&mut bus, self.cfg.balance, now)
            }
        }
        if !self.cue.is_empty() {
            for x in &mut bus {
                *x += self.cue.pop_front().unwrap_or(0) as f32
            }
            if self.cue.is_empty() {
                self.play = false;
                self.deadline = now + 180
            }
        }
        let mixed = limit(&bus, self.cfg.master as f32 / 100., &mut self.gain);
        let _ = self.output.as_ref().ok_or(())?.tx.try_send(mixed);
        Ok(())
    }
    fn report(&self, now: u64) {
        let peers:Vec<_>=self.members.iter().map(|(ip,p)|json!({"ip":ip,"db":p.gain,"heard":p.heard.is_some_and(|t|now.saturating_sub(t)<550)})).collect();
        emit(
            json!({"kind":"levels","epoch":self.epoch,"talking":self.talking,"blocked":self.blocked,
 "meter":self.filter.as_ref().map_or(0,|f|f.meter),"trial":if self.trial.is_some(){"record"}else if self.play{"play"}else{""},
 "playing":self.output.is_some()&&!self.members.is_empty(),"peers":peers}),
        );
    }
}
pub fn run(rx: Receiver<Value>) {
    let mut a = Audio::new();
    let start = Instant::now();
    let (mut tick, mut scan, mut report, mut keys) = (0, 2500, 0, 0);
    emit(json!({"kind":"ready"}));
    emit(json!({"kind":"devices","ports":a.ports.view()}));
    loop {
        let now = start.elapsed().as_millis() as u64;
        if now >= keys {
            a.keys(now);
            keys = now + 6
        }
        if now >= tick {
            if a.tick(now).is_err() {
                a.fail(now)
            }
            tick = if now > tick + 40 { now + 20 } else { tick + 20 };
        }
        if now >= scan {
            a.scan();
            scan = now + 2500
        }
        if let Ok(ports) = a.devices.try_recv() {
            if ports.view() != a.ports.view() {
                emit(json!({"kind":"devices","ports":ports.view()}));
            }
            a.ports = ports;
        }
        if now >= report {
            a.report(now);
            report = now + 140
        }
        match rx.recv_timeout(Duration::from_millis((tick - now).min(5))) {
            Ok(v) => a.handle(v, now),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(_) => {}
        }
    }
}
pub fn check() -> Result<String, ()> {
    let mut enc = Encoder::new()?;
    let mut peer = Member::new("test".into());
    let mut filter = Filter::new(true, true)?;
    let mut count = 0;
    let mut gate = 0;
    for n in 0..250 {
        let mut f = std::array::from_fn(|i| ((i as f32 * 0.06545).sin() * 2800.) as i16);
        if filter.apply(&mut f, &[0; 960], 47) {
            gate += 1
        }
        let data = enc.encode(&f, if n < 125 { 24000 } else { 16000 })?;
        peer.push(n, data, n as u64 * 20);
        let mut bus = [0.; 960];
        peer.mix(&mut bus, true, n as u64 * 20);
        if bus.iter().any(|s| s.abs() > 40.) {
            count += 1
        }
    }
    if count < 100 || gate < 100 || tone(7).len() != 7680 {
        return Err(());
    }
    Ok(format!(
        "Rust Opus + SpeexDSP, 250 frames, decoded signal {count}, gate {gate}\n"
    ))
}
#[test]
fn audio_roundtrip() {
    assert!(check().is_ok())
}
#[test]
fn mute_gate_and_limiter() {
    let mut f = Filter::new(false, false).unwrap();
    assert!(!f.apply(&mut [200; 960], &[0; 960], 25));
    assert!(f.apply(&mut [200; 960], &[0; 960], 65));
    for _ in 0..14 {
        f.apply(&mut [0; 960], &[0; 960], 65);
    }
    assert!(!f.apply(&mut [0; 960], &[0; 960], 65));
    let mut g = 1.;
    assert!(limit(&[200000.; 960], 1.5, &mut g)[0].abs() <= 29501);
}
