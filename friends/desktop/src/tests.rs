use crate::session::*;
use std::{
    net::Ipv4Addr,
    process::Command,
    thread,
    time::{Duration, Instant},
};
fn addr(n: u8) -> Ipv4Addr {
    Ipv4Addr::new(127, 0, 0, n)
}
fn peer(n: u8) -> Route {
    Route {
        ip: addr(n),
        id: n.to_string(),
        route: 1,
        host: format!("lk-{n}"),
    }
}
fn pause() {
    thread::sleep(Duration::from_millis(8));
}
#[test]
fn boundaries() {
    assert!(host_ok("lk-102") && !host_ok("x --option") && !host_ok("foo.bar") && !host_ok("-foo"));
    assert!(!name_ok("x\r\ny") && name_ok("🍉唠蒯") && !name_ok(&"🍉".repeat(9)));
    let mut c = Config::default();
    assert!(c.valid());
    c.bindings[4] = 66;
    assert!(!c.valid());
    assert!(
        !valid_ip(addr(20))
            && valid_ip(Ipv4Addr::new(10, 203, 217, 2))
            && !valid_ip(Ipv4Addr::new(10, 203, 217, 255))
    );
}
#[test]
fn group_of_twelve() {
    let mut nodes: Vec<_> = (80..92)
        .map(|n| {
            let mut x = Session::bind(addr(n), format!("node-{n}")).unwrap();
            x.routes((80..92).map(peer).collect(), 0);
            x.join(1);
            x.room.mute(false);
            x
        })
        .collect();
    for x in &mut nodes {
        x.pulse(0, true)
    }
    pause();
    for x in &mut nodes {
        x.drain(10, |_| panic!())
    }
    pause();
    for x in &mut nodes {
        x.drain(20, |_| panic!());
        assert_eq!(x.members().len(), 11);
    }
    for x in &mut nodes {
        x.speak(x.room.epoch, &[1, 42, 99]);
    }
    pause();
    let mut count = 0;
    for x in &mut nodes {
        x.drain(40, |f| {
            assert_eq!(f.payload, [1, 42, 99]);
            count += 1
        });
    }
    assert_eq!(count, 132);
    let old = nodes[0].room.epoch;
    nodes[0].join(2);
    nodes[0].join(1);
    assert!(nodes[0].room.muted);
    nodes[0].room.mute(false);
    nodes[0].speak(old, &[1]);
    nodes[0].room.mute(true);
    let epoch = nodes[0].room.epoch;
    nodes[0].speak(epoch, &[2]);
    pause();
    nodes[1].drain(100, |_| panic!("stale audio after room change or mute"));
    nodes[0].pulse(4600, false);
    assert_eq!(nodes[0].members().len(), 0);
}
#[test]
fn routes_and_room_boundaries() {
    let mut x = Session::bind(addr(108), "甲".into()).unwrap();
    let mut y = Session::bind(addr(109), "乙".into()).unwrap();
    x.join(2);
    y.join(1);
    y.room.mute(false);
    y.routes(vec![peer(108)], 0);
    y.pulse(0, true);
    pause();
    x.drain(5, |_| panic!());
    assert!(x.peers.is_empty());
    let mut r = peer(109);
    r.route = 2;
    x.routes(vec![r], 10);
    x.pulse(20, true);
    y.pulse(20, true);
    pause();
    x.drain(25, |_| panic!());
    y.drain(25, |_| panic!());
    assert_eq!(x.rate(30), 24000);
    y.join(2);
    y.room.mute(false);
    y.pulse(40, true);
    pause();
    x.drain(50, |_| panic!());
    assert_eq!(x.rate(55), 16000);
    x.room.deaf = true;
    y.speak(y.room.epoch, &[7]);
    pause();
    x.drain(70, |_| panic!("received when deaf"));
    x.routes(vec![peer(109)], 100);
    assert_eq!(x.rate(100), 24000);
    assert!(x.peers[&addr(109)].view(100)["ms"].is_null());
    let mut replacement = peer(109);
    replacement.id = "new".into();
    x.routes(vec![replacement], 110);
    assert!(x.members().is_empty());
}
#[test]
fn legacy_voice_roundtrip() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::io::Write;
    let exe =
        std::env::var("LK_LEGACY_PROBE").expect("set LK_LEGACY_PROBE to the built local harness");
    let mut core = Session::bind(addr(232), "新版队友".into()).unwrap();
    core.routes(vec![peer(231)], 0);
    core.join(1);
    core.room.mute(false);
    let mut decoder = Command::new(std::path::Path::new(&exe).with_file_name("LaokuaiWindows.exe"))
        .arg("--wire-check")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = Command::new(exe).spawn().unwrap();
    let start = Instant::now();
    let mut packets = 0;
    let mut next = 0;
    loop {
        let now = start.elapsed().as_millis() as u64;
        if now >= next {
            core.pulse(now, true);
            next = now + 75;
        }
        let mut frames = vec![];
        core.drain(now, |f| frames.push(f));
        for frame in frames {
            writeln!(
                decoder.stdin.as_mut().unwrap(),
                "{}",
                STANDARD.encode(&frame.payload)
            )
            .unwrap();
            core.speak(core.room.epoch, &frame.payload);
            packets += 1;
        }
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "07 decoder, heartbeat or name mismatch");
            break;
        }
        if now > 8000 {
            let _ = child.kill();
            let _ = child.wait();
            panic!("07 interop timeout")
        }
        pause();
    }
    assert!(decoder.wait().unwrap().success(), "08 worker decoder");
    assert!(packets >= 6);
    assert_eq!(core.peers[&addr(231)].name, "旧版队友");
}
