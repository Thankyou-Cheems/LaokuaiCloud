use super::dsp::Frame;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, SyncSender};

const BLOCK: usize = 240;
pub struct Played {
    start: u64,
    pcm: [i16; BLOCK],
}

pub fn ticks(t: cpal::StreamInstant) -> u64 {
    (t.as_nanos() * 48 / 1_000_000) as u64
}

#[derive(Default)]
pub struct Clock {
    next: Option<u64>,
}
impl Clock {
    pub fn begin(&mut self, measured: u64, samples: u64) -> (u64, bool) {
        let (start, jump) = match self.next {
            None => (measured, false),
            Some(n) if measured.abs_diff(n) > 288 => (measured, true),
            Some(n) if measured.abs_diff(n) > 16 => {
                (if measured > n { n + 1 } else { n - 1 }, false)
            }
            Some(n) => (n, false),
        };
        self.next = Some(start + samples);
        (start, jump)
    }
}

pub struct Tap {
    clock: Clock,
    block: Played,
    pos: usize,
    tx: SyncSender<Played>,
}
impl Tap {
    pub fn new(tx: SyncSender<Played>) -> Self {
        Self {
            clock: Clock::default(),
            block: Played {
                start: 0,
                pcm: [0; BLOCK],
            },
            pos: 0,
            tx,
        }
    }
    pub fn stereo(&mut self, when: u64, buffer: &[f32]) {
        let (start, gap) = self.clock.begin(when, buffer.len() as u64 / 2);
        if gap {
            self.pos = 0;
        }
        for (i, pair) in buffer.chunks_exact(2).enumerate() {
            if self.pos == 0 {
                self.block.start = start + i as u64;
            }
            self.block.pcm[self.pos] = (pair[0] * 32768.) as i16;
            self.pos += 1;
            if self.pos == BLOCK {
                let _ = self.tx.try_send(Played {
                    start: self.block.start,
                    pcm: self.block.pcm,
                });
                self.pos = 0;
            }
        }
    }
}

#[derive(Default)]
pub struct History(VecDeque<Played>);
impl History {
    pub fn drain(&mut self, rx: &Receiver<Played>) {
        while let Ok(p) = rx.try_recv() {
            if self.0.back().is_some_and(|old| old.start >= p.start) {
                self.0.clear();
            }
            if self.0.len() == 120 {
                self.0.pop_front();
            }
            self.0.push_back(p);
        }
    }
    pub fn at(&self, capture: u64) -> Frame {
        let mut reference = [0; 960];
        let t = capture + 192;
        for block in &self.0 {
            let end = (t + 960).min(block.start + BLOCK as u64);
            let start = t.max(block.start);
            if end <= start {
                continue;
            }
            let dst = (start - t) as usize;
            let src = (start - block.start) as usize;
            let len = (end - start) as usize;
            reference[dst..dst + len].copy_from_slice(&block.pcm[src..src + len]);
        }
        reference
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;
    #[test]
    fn callback_queue_silence_gaps_and_catchup() {
        let (tx, rx) = sync_channel(96);
        let mut tap = Tap::new(tx);
        let mut history = History::default();
        let mut data = Vec::new();
        for value in [0.125, 0.0, 0.25, -0.125] {
            data.extend(vec![value; 1920]);
        }
        for (i, buf) in data.chunks(512).enumerate() {
            tap.stereo(10192 + i as u64 * 256, buf)
        }
        history.drain(&rx);
        for (i, v) in [4096, 0, 8192, -4096].iter().enumerate() {
            assert_eq!(history.at(10000 + i as u64 * 960), [*v; 960]);
        }
        assert_eq!(history.at(20000), [0; 960]);
        tap.stereo(20192, &[0.5; 1920]);
        history.drain(&rx);
        assert_eq!(history.at(20000), [16384; 960]);
        assert_eq!(history.at(19040), [0; 960]);
    }
}
