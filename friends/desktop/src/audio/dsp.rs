use opus_head_sys as op;
use std::{collections::BTreeMap, ffi::c_void, ptr};
pub type Frame = [i16; 960];
type Handle = *mut c_void;
extern "C" {
    fn speex_echo_state_init(n: i32, len: i32) -> Handle;
    fn speex_echo_state_destroy(s: Handle);
    fn speex_echo_ctl(s: Handle, k: i32, v: Handle) -> i32;
    fn speex_echo_cancellation(s: Handle, mic: *const i16, reference: *const i16, out: *mut i16);
    fn speex_preprocess_state_init(n: i32, rate: i32) -> Handle;
    fn speex_preprocess_state_destroy(s: Handle);
    fn speex_preprocess_ctl(s: Handle, k: i32, v: Handle) -> i32;
    fn speex_preprocess_run(s: Handle, pcm: *mut i16) -> i32;
}
pub fn db(pcm: &Frame) -> f32 {
    let power = pcm
        .iter()
        .map(|&v| (v as f32 / 32768.).powi(2))
        .sum::<f32>()
        / 960.;
    10. * power.max(1e-10).log10()
}
pub struct Filter {
    noise: Handle,
    echo: Handle,
    hold: u8,
    pub meter: u8,
}
impl Filter {
    pub fn new(noise: bool, echo: bool) -> Result<Self, ()> {
        let mut s = Self {
            noise: ptr::null_mut(),
            echo: ptr::null_mut(),
            hold: 0,
            meter: 0,
        };
        let mut rate = 48000i32;
        let mut enable = 1i32;
        let mut reduction = -18i32;
        unsafe {
            if echo {
                s.echo = speex_echo_state_init(960, 9600);
                if s.echo.is_null()
                    || speex_echo_ctl(s.echo, 24, ptr::from_mut(&mut rate).cast()) != 0
                {
                    return Err(());
                }
            }
            if noise {
                s.noise = speex_preprocess_state_init(960, 48000);
                if s.noise.is_null()
                    || speex_preprocess_ctl(s.noise, 0, ptr::from_mut(&mut enable).cast()) != 0
                    || speex_preprocess_ctl(s.noise, 18, ptr::from_mut(&mut reduction).cast()) != 0
                    || echo && speex_preprocess_ctl(s.noise, 24, s.echo) != 0
                {
                    return Err(());
                }
            }
        }
        Ok(s)
    }
    pub fn apply(&mut self, frame: &mut Frame, reference: &Frame, threshold: u8) -> bool {
        unsafe {
            if !self.echo.is_null() {
                let mic = *frame;
                speex_echo_cancellation(
                    self.echo,
                    mic.as_ptr(),
                    reference.as_ptr(),
                    frame.as_mut_ptr(),
                );
            }
            if !self.noise.is_null() {
                speex_preprocess_run(self.noise, frame.as_mut_ptr());
            }
        }
        let level = db(frame);
        self.meter = ((level + 60.) * 100. / 60.).clamp(0., 100.) as u8;
        if level > -(threshold as f32) {
            self.hold = 13
        }
        let open = self.hold > 0;
        self.hold = self.hold.saturating_sub(1);
        open
    }
}
impl Drop for Filter {
    fn drop(&mut self) {
        unsafe {
            if !self.noise.is_null() {
                speex_preprocess_state_destroy(self.noise)
            }
            if !self.echo.is_null() {
                speex_echo_state_destroy(self.echo)
            }
        }
    }
}
pub struct Encoder(*mut op::OpusEncoder, i32);
impl Encoder {
    pub fn new() -> Result<Self, ()> {
        unsafe {
            let p = op::opus_encoder_create(
                48000,
                1,
                op::OPUS_APPLICATION_VOIP as i32,
                ptr::null_mut(),
            );
            if p.is_null() {
                Err(())
            } else {
                Ok(Self(p, 0))
            }
        }
    }
    pub fn encode(&mut self, f: &Frame, rate: i32) -> Result<Vec<u8>, ()> {
        unsafe {
            if rate != self.1 {
                if op::opus_encoder_ctl(self.0, op::OPUS_SET_BITRATE_REQUEST as i32, rate) != 0 {
                    return Err(());
                }
                self.1 = rate;
            }
            let mut data = vec![0; 400];
            let n = op::opus_encode(self.0, f.as_ptr(), 960, data.as_mut_ptr(), 400);
            if n <= 0 {
                return Err(());
            }
            data.truncate(n as usize);
            Ok(data)
        }
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { op::opus_encoder_destroy(self.0) }
    }
}
struct Decoder(*mut op::OpusDecoder);
impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { op::opus_decoder_destroy(self.0) }
    }
}
impl Decoder {
    fn new() -> Option<Self> {
        let p = unsafe { op::opus_decoder_create(48000, 1, ptr::null_mut()) };
        if p.is_null() {
            None
        } else {
            Some(Self(p))
        }
    }
    fn play(&mut self, data: Option<&Vec<u8>>, out: &mut Frame) -> bool {
        let (p, n) = data.map_or((ptr::null(), 0), |v| (v.as_ptr(), v.len() as i32));
        unsafe { op::opus_decode(self.0, p, n, out.as_mut_ptr(), 960, 0) == 960 }
    }
}
pub struct Member {
    pub id: String,
    pub volume: f32,
    pub gain: f32,
    pub heard: Option<u64>,
    learned: f32,
    noise: f32,
    speech: u8,
    hold: u8,
    frames: BTreeMap<i32, Vec<u8>>,
    last: u64,
    next: Option<i32>,
    gaps: u8,
    decoder: Option<Decoder>,
}
impl Member {
    pub fn new(id: String) -> Self {
        Self {
            id,
            volume: 1.,
            gain: 0.,
            heard: None,
            learned: 0.,
            noise: -63.,
            speech: 0,
            hold: 0,
            frames: BTreeMap::new(),
            last: 0,
            next: None,
            gaps: 0,
            decoder: None,
        }
    }
    fn reset(&mut self) {
        self.frames.clear();
        self.decoder = None;
        self.next = None;
        self.gaps = 0;
        self.heard = None;
    }
    pub fn push(&mut self, seq: i32, data: Vec<u8>, now: u64) {
        if data.is_empty() || data.len() > 400 {
            return;
        }
        if now.saturating_sub(self.last) > 450 {
            self.reset()
        }
        if self.next.is_some_and(|n| seq < n) || self.frames.contains_key(&seq) {
            return;
        }
        if self.frames.len() >= 8 {
            self.reset()
        }
        self.frames.insert(seq, data);
        self.last = now;
    }
    fn level(&mut self, pcm: &Frame, balance: bool) -> f32 {
        let rms = db(pcm);
        let peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.;
        if rms < self.noise + 8. || rms < -49. {
            self.noise += 0.04 * (rms.max(-75.) - self.noise)
        }
        self.speech = if rms > (self.noise + 10.).max(-52.) {
            self.speech.saturating_add(1)
        } else {
            0
        };
        if self.speech >= 6 {
            self.hold = 6;
            let target = (-21. - rms)
                .clamp(-12., 16.)
                .min((-42. - self.noise).max(0.));
            let speed = if target - self.learned > 10. && self.noise < -55. && self.learned < 8. {
                0.08
            } else {
                0.03
            };
            self.learned += (target - self.learned).clamp(-0.09, speed);
        } else {
            self.hold = self.hold.saturating_sub(1);
        }
        let cap = if self.hold > 0 {
            (-42. - self.noise)
                .min(-20. - 20. * peak.max(1e-5).log10())
                .max(0.)
        } else {
            0.
        };
        let target = self.learned.min(cap);
        self.gain = if !balance {
            0.
        } else if target < self.gain {
            target
        } else {
            self.gain + (target - self.gain) * 0.28
        };
        10f32.powf(self.gain / 20.) * self.volume
    }
    pub fn mix(&mut self, bus: &mut [f32; 960], balance: bool, now: u64) {
        if self.next.is_none() {
            if self.frames.len() < 3 && now.saturating_sub(self.last) < 65 {
                return;
            }
            self.next = self.frames.keys().next().copied();
        }
        let Some(n) = self.next else { return };
        let data = self.frames.remove(&n);
        if data.is_none() {
            self.gaps += 1;
            if self.gaps > 2 {
                self.next = None;
                return;
            }
        } else {
            self.gaps = 0;
        }
        self.next = Some(n.wrapping_add(1));
        if self.decoder.is_none() {
            self.decoder = Decoder::new();
        }
        let mut frame = [0; 960];
        if !self
            .decoder
            .as_mut()
            .is_some_and(|d| d.play(data.as_ref(), &mut frame))
        {
            self.reset();
            return;
        }
        if data.is_some() {
            self.heard = Some(now)
        }
        let scale = self.level(&frame, balance);
        for (i, s) in frame.iter().enumerate() {
            bus[i] += *s as f32 * scale
        }
    }
}
pub fn limit(bus: &[f32; 960], volume: f32, gain: &mut f32) -> Frame {
    let peak = bus.iter().map(|s| s.abs() * volume).fold(1., f32::max);
    let goal = (29500. / peak).min(1.);
    *gain = if goal < *gain {
        goal
    } else {
        *gain + (goal - *gain) * 0.16
    };
    std::array::from_fn(|i| (bus[i] * volume * *gain) as i16)
}
pub fn tone(index: usize) -> Vec<i16> {
    let (a, b) = [
        (554., 831.),
        (831., 554.),
        (659., 784.),
        (784., 659.),
        (440., 330.),
        (440., 660.),
        (392., 262.),
        (523., 784.),
    ][index.min(7)];
    (0..7680)
        .map(|i| {
            let t = (i % 3840) as f32 / 48000.;
            let f = if i < 3840 { a } else { b };
            ((t * f * std::f32::consts::TAU).sin()
                * (t * std::f32::consts::PI / 0.08).sin().powi(2)
                * 4300.) as i16
        })
        .collect()
}
