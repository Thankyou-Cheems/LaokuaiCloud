use super::*;

fn seat(k: u8) -> Ipv4Addr {
    Ipv4Addr::new(127, 0, 12, k)
}
fn member(k: u8, others: &[(u8, u8)]) -> Session {
    let mut s = Session::bind(seat(k), format!("seat{k}")).unwrap();
    s.join(1);
    s.routes(
        others
            .iter()
            .map(|&(n, route)| Route {
                ip: seat(n),
                id: n.to_string(),
                host: format!("seat{n}"),
                route,
            })
            .collect(),
        0,
    );
    for p in s.peers.values_mut() {
        p.name = p.addr.host.clone();
        p.room = 1;
        p.link.rtt = if p.addr.route == 2 { 70. } else { 12. };
        p.link.window = VecDeque::from([true; 10]);
    }
    s
}
fn step(s: &mut Session, t: u64, cap: usize, ready: &[[u32; 2]]) -> Rules {
    for p in s.peers.values_mut() {
        p.seen = Some(t);
        p.route_at = t;
        p.link.ack = Some(t)
    }
    s.drain(t, |_| panic!("unexpected audio"));
    let mut r = Rules::default();
    s.plan(t, cap, ready, &mut r);
    r
}
#[test]
fn same_room_requires_both_direct_edges_and_core_ack() {
    let mut a = member(15, &[(16, 2), (17, 1)]);
    let mut b = member(16, &[(15, 2), (17, 1)]);
    let mut h = member(17, &[(15, 1), (16, 1)]);
    let mut ever = false;
    for i in 1..=17 {
        let t = i * 500;
        let ra = step(&mut a, t, 5, &[]);
        let rb = step(&mut b, t, 5, &[]);
        let rh = step(&mut h, t, 1, if i >= 4 { &[[15, 16]] } else { &[] });
        assert!(rh.accept.len() <= 1);
        assert!(rb.routes.is_empty());
        if i <= 4 {
            assert!(ra.routes.is_empty())
        }
        if i >= 10 {
            assert_eq!(rh.accept, [[15, 16]]);
            assert_eq!(ra.routes, [[16, 17]]);
            ever = true;
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    assert!(ever);
    assert!(step(&mut h, 8600, 0, &[[15, 16]]).accept.is_empty());
    h.peers.get_mut(&seat(16)).unwrap().room = 2;
    assert!(step(&mut h, 8700, 6, &[[15, 16]]).accept.is_empty());
    a.join(2);
    assert!(a.plan.choices.is_empty());
    assert!(step(&mut a, 8800, 6, &[]).routes.is_empty());
}
#[test]
fn retries_are_finite_and_do_not_replace_direct_routes() {
    let mut a = member(41, &[(42, 2), (43, 1), (44, 1), (45, 1), (46, 1)]);
    for i in 1..=180 {
        for h in 43..=46 {
            a.peers.get_mut(&seat(h)).unwrap().offer.receive(
                i,
                &[0, 5, 42, 13, 0, 0],
                i as u64 * 500,
            );
        }
        assert!(step(&mut a, i as u64 * 500, 6, &[]).routes.is_empty());
    }
    let choice = &a.plan.choices[&42];
    assert!(choice.via.is_none());
    assert_eq!(choice.attempts.iter().collect::<BTreeSet<_>>().len(), 3);
    a.peers.get_mut(&seat(42)).unwrap().addr.route = 1;
    assert!(step(&mut a, 90500, 6, &[]).routes.is_empty());
    assert!(a.plan.choices.is_empty());
}
#[test]
fn stale_reordered_and_invalid_adverts_are_ignored() {
    let mut offer = Offer::default();
    offer.receive(5, &[0, 2, 12, 60, 0, 0], 1);
    for (i, payload) in [
        (4, &[0, 1][..]),
        (6, &[0, 9]),
        (7, &[0, 1, 2]),
        (8, &[2, 1]),
    ] {
        offer.receive(i, payload, 1200);
    }
    assert_eq!(offer.serial, 5);
    assert_eq!(offer.entry(12), Some([12, 60, 0, 0]));
    assert!(!offer.fresh(1600));
}
#[test]
fn cap_range_and_default() {
    let mut c = Config::default();
    assert!(c.assist);
    assert_eq!(c.upload, 2048);
    c.nick = "player".into();
    c.device = "game-test".into();
    for (n, valid) in [(255, false), (256, true), (8192, true), (8193, false)] {
        c.upload = n;
        assert_eq!(c.valid(), valid)
    }
}

#[test]
fn bridge_rejects_wrong_session_stops_on_pressure_and_opt_out() {
    let mut h = member(50, &[(51, 1), (52, 1)]);
    let mut bridge = Bridge::new().unwrap();
    let peer = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    peer.connect(bridge.sock.local_addr().unwrap()).unwrap();
    peer.set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let mut cfg = Config {
        upload: 768,
        ..Default::default()
    };
    let send = |nonce: &str, serial: u64, limited: u64| {
        let stats = json!({"nonce":nonce,"serial":serial,"ready":[],"bytes":0,"packets":0,"limited":limited,"sent":0});
        peer.send(&serde_json::to_vec(&stats).unwrap()).unwrap();
    };
    let read = || -> Value {
        let mut out = [0; 2048];
        let n = peer.recv(&mut out).unwrap();
        serde_json::from_slice(&out[..n]).unwrap()
    };
    send("wrong", 0, 0);
    bridge.update(Some(&mut h), &cfg, 100);
    assert!(!bridge.online(100));
    for (i, limited) in [(1, 0), (2, 1), (3, 1), (4, 1)] {
        let now = if i < 3 { i * 200 } else { 31000 + i * 200 };
        for p in h.peers.values_mut() {
            p.seen = Some(now);
            p.route_at = now;
            p.link.ack = Some(now);
            let request = if slot(p.addr.ip) == 51 {
                vec![0, 2, 50, 12, 0, 0, 52, 255, 1, 0]
            } else {
                vec![0, 2, 50, 12, 0, 0]
            };
            p.offer.receive(i as u32, &request, now);
        }
        cfg.assist = i != 4;
        send(&bridge.nonce, i - 1, limited);
        for _ in 0..50 {
            bridge.update(Some(&mut h), &cfg, now);
            if bridge.seq == i {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let r = read();
        assert_eq!(r["cap"], if i == 4 { 0 } else { 768 });
        assert_eq!(
            r["accept"],
            if i == 1 || i == 3 {
                json!([[51, 52]])
            } else {
                json!([])
            }
        );
    }
    assert!(h.plan.slots.is_empty());
    assert!(!bridge.online(33000));
}
