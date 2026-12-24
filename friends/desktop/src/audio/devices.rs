use super::dsp::Frame;
use super::timeline::{self, Clock, History, Played, Tap};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{sync_channel, Receiver, SyncSender},
    Arc,
};

pub struct Ports(Vec<(String, bool, bool, Device, Value)>);
impl Ports {
    pub fn scan() -> Self {
        let h = cpal::default_host();
        let mut v = vec![];
        for input in [false, true] {
            let system = if input {
                h.default_input_device()
            } else {
                h.default_output_device()
            }
            .and_then(|d| d.id().ok());
            let Ok(list) = (if input {
                h.input_devices()
            } else {
                h.output_devices()
            }) else {
                continue;
            };
            for dev in list {
                let Ok(id) = dev.id() else { continue };
                let default = Some(&id) == system.as_ref();
                let id = id.to_string();
                let name = dev
                    .description()
                    .map(|d| d.name().to_owned())
                    .unwrap_or_else(|_| id.clone());
                v.push((
                    id.clone(),
                    input,
                    default,
                    dev,
                    json!({"id":id,"input":input,"name":name,"system":default}),
                ));
            }
        }
        Self(v)
    }
    pub fn view(&self) -> Vec<&Value> {
        self.0.iter().map(|t| &t.4).collect()
    }
    pub fn get(&self, input: bool, id: &str) -> Option<(&str, &Device)> {
        self.0
            .iter()
            .find(|p| p.1 == input && if id.is_empty() { p.2 } else { p.0 == id })
            .map(|p| (p.0.as_str(), &p.3))
    }
}
pub struct Capture {
    pub id: String,
    _stream: Stream,
    pub rx: Receiver<(u64, Frame)>,
    pub error: Arc<AtomicBool>,
}
pub struct Speaker {
    pub id: String,
    _stream: Stream,
    pub tx: SyncSender<Frame>,
    played: Receiver<Played>,
    pub history: History,
    pub error: Arc<AtomicBool>,
}
#[derive(Default)]
struct Rate {
    phase: u32,
    prev: f32,
}
impl Rate {
    fn feed(&mut self, v: f32, rate: u32, mut emit: impl FnMut(i16)) {
        self.phase += 48000;
        while self.phase >= rate {
            self.phase -= rate;
            let s = v + (self.prev - v) * (self.phase as f32 / 48000.);
            emit((s.clamp(-1., 1.) * 32767.) as i16);
        }
        self.prev = v;
    }
}
fn record<T: SizedSample + Sample>(
    d: &Device,
    cfg: StreamConfig,
    tx: SyncSender<(u64, Frame)>,
    failed: Arc<AtomicBool>,
) -> Result<Stream, ()>
where
    f32: FromSample<T>,
{
    let (n, rate) = (cfg.channels as usize, cfg.sample_rate);
    if n == 0 || !(8000..=384000).contains(&rate) {
        return Err(());
    }
    let mut sampler = Rate::default();
    let mut clock = Clock::default();
    let mut frame_start = 0;
    let mut frame = [0; 960];
    let mut i = 0;
    d.build_input_stream(
        cfg,
        move |data: &[T], info| {
            let at = timeline::ticks(info.timestamp().capture);
            let count = (sampler.phase as u64 + (data.len() / n) as u64 * 48000) / rate as u64;
            let (mut tick, gap) = clock.begin(at, count);
            if gap {
                i = 0;
            }
            for values in data.chunks_exact(n) {
                let sample = values.iter().map(|x| f32::from_sample(*x)).sum::<f32>() / n as f32;
                sampler.feed(sample, rate, |s| {
                    if i == 0 {
                        frame_start = tick;
                    }
                    tick += 1;
                    frame[i] = s;
                    i += 1;
                    if i == 960 {
                        let _ = tx.try_send((frame_start, frame));
                        i = 0
                    }
                })
            }
        },
        move |_| failed.store(true, Ordering::Release),
        None,
    )
    .map_err(|_| ())
}
impl Capture {
    pub fn open((id, d): (&str, &Device)) -> Result<Self, ()> {
        let c = d.default_input_config().map_err(|_| ())?;
        let (tx, rx) = sync_channel(5);
        let error = Arc::new(AtomicBool::new(false));
        let stream = match c.sample_format() {
            SampleFormat::F32 => record::<f32>(d, c.into(), tx, error.clone()),
            SampleFormat::I16 => record::<i16>(d, c.into(), tx, error.clone()),
            SampleFormat::I32 => record::<i32>(d, c.into(), tx, error.clone()),
            SampleFormat::I24 => record::<cpal::I24>(d, c.into(), tx, error.clone()),
            _ => Err(()),
        }?;
        stream.play().map_err(|_| ())?;
        Ok(Self {
            id: id.into(),
            _stream: stream,
            rx,
            error,
        })
    }
}
impl Speaker {
    pub fn sync_history(&mut self) {
        self.history.drain(&self.played);
    }
    pub fn open((id, d): (&str, &Device)) -> Result<Self, ()> {
        let (tx, rx) = sync_channel::<Frame>(4);
        let (tap_tx, played) = sync_channel(72);
        let mut tap = Tap::new(tap_tx);
        let error = Arc::new(AtomicBool::new(false));
        let fail = error.clone();
        let mut frame = [0; 960];
        let mut pos = 960;
        let cfg = StreamConfig {
            channels: 2,
            sample_rate: 48000,
            buffer_size: cpal::BufferSize::Default,
        };
        let stream = d
            .build_output_stream(
                cfg,
                move |data: &mut [f32], info| {
                    data.fill(0.);
                    for pair in data.chunks_exact_mut(2) {
                        if pos == 960 {
                            let Ok(f) = rx.try_recv() else { break };
                            frame = f;
                            pos = 0
                        }
                        pair.fill(frame[pos] as f32 / 32768.);
                        pos += 1;
                    }
                    tap.stereo(timeline::ticks(info.timestamp().playback), data);
                },
                move |_| fail.store(true, Ordering::Release),
                None,
            )
            .map_err(|_| ())?;
        stream.play().map_err(|_| ())?;
        Ok(Self {
            id: id.into(),
            _stream: stream,
            tx,
            played,
            history: History::default(),
            error,
        })
    }
}
#[test]
fn sample_rates() {
    for rate in [16000, 44100, 48000, 96000] {
        let mut s = Rate::default();
        let mut n = 0;
        for _ in 0..rate {
            s.feed(0.5, rate, |_| n += 1)
        }
        assert_eq!(n, 48000)
    }
}
