use super::*;

fn replay(stall: u64) -> (usize, u64) {
    let mut peer = Member::new("replay".into());
    let mut encoder = Encoder::new().unwrap();
    let frame = encoder.encode(&[0; 960], 24000).unwrap();
    let mut arrived = 0;
    let mut played = 0;
    let mut first = None;
    for tick in 0..260u64 {
        let t = tick * 20;
        if tick % 20 >= stall || tick < 20 {
            while arrived <= tick && arrived < 240 {
                peer.push(arrived as i32, frame.clone(), t);
                arrived += 1;
            }
        }
        peer.mix(&mut [0.; 960], false, t);
        if peer.heard == Some(t) {
            first.get_or_insert(t);
            played += 1;
        }
    }
    (played, first.unwrap())
}

#[test]
fn playout_under_jitter() {
    let clean = replay(0);
    let jitter = replay(4);
    eprintln!("clean={clean:?} intermittent_80ms={jitter:?} frames=240");
    assert_eq!(clean.0, 240);
    assert_eq!(clean.1, 20);
    assert_eq!(jitter.0, 240);
}

#[test]
fn lost_frame_keeps_next_packet_and_recovers_after_a_long_gap() {
    let mut peer = Member::new("loss".into());
    let mut encoder = Encoder::new().unwrap();
    let mut buf = [0.; 960];
    for n in [1, 3, 4] {
        peer.push(n, encoder.encode(&[0; 960], 16000).unwrap(), 10);
    }
    peer.mix(&mut buf, true, 20);
    peer.mix(&mut buf, true, 40);
    assert_eq!(peer.next, Some(3));
    assert!(peer.frames.contains_key(&3));
    peer.mix(&mut buf, true, 60);
    assert_eq!(peer.heard, Some(60));
    peer.push(2, vec![1], 61);
    assert!(!peer.frames.contains_key(&2));
    for n in 100..112 {
        peer.push(n, encoder.encode(&[0; 960], 32000).unwrap(), 700);
    }
    assert_eq!(peer.frames.len(), 8);
    peer.mix(&mut buf, true, 720);
    assert_eq!(peer.next, Some(105));
    assert_eq!(peer.heard, Some(720));
}
