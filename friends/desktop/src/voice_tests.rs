use super::*;

fn in_room(ip: &str) -> Engine {
    let mut e = Engine::new("--standby").unwrap();
    e.status = "online";
    let mut x = Session::bind(ip.parse().unwrap(), "测试".into()).unwrap();
    x.join(1);
    x.room.mute(false);
    e.session = Some(x);
    e
}

#[test]
fn unchanged_snapshot_skips_full_payload() {
    let (tx, _rx) = mpsc::sync_channel(1);
    let c = Control {
        tx,
        smoke: false,
        view: Arc::new(Mutex::new(Value::Null)),
    };
    let mut revision = None;
    let mut sent = 0;
    for _ in 0..100 {
        update_view(&c.view, json!({"muted":false}));
        if let Some(state) = c.read_view(revision) {
            revision = state["revision"].as_u64();
            sent += 1;
        }
    }
    assert_eq!(sent, 1);
    update_view(&c.view, json!({"muted":true}));
    assert_eq!(c.read_view(revision).unwrap()["muted"], true);
    assert_eq!(c.read_view(None).unwrap()["muted"], true);
}

#[test]
fn settings_keep_mic() {
    let mut e = in_room("127.0.0.218");
    for muted in [false, true] {
        e.session.as_mut().unwrap().room.mute(muted);
        for edit in [true, false] {
            e.action("edit", json!(edit));
            e.action("scan", Value::Null);
            assert_eq!(e.snapshot()["muted"], muted, "editing={edit}");
        }
    }
    e.session.as_mut().unwrap().room.mute(false);
    e.action("trial", Value::Null);
    assert_eq!(e.snapshot()["muted"], true);
    e.action("cancel", Value::Null);
    assert_eq!(e.snapshot()["muted"], true);
    e.action("config", json!({"relay_mode":true}));
    assert!(!e.cfg.relay_mode);
}

#[test]
fn mode_switch_never_changes_the_mute_latch() {
    let mut e = in_room("127.0.0.217");
    let old = json!({"bindings":[66,71,86,0,0,88]});
    e.cfg = serde_json::from_value(old).unwrap();
    assert!(e.cfg.push_to_talk() && e.cfg.valid());
    e.action("config", json!({"mode_key":88}));
    assert_eq!(e.cfg.mode_key, 0);
    e.action("config", json!({"mode_key":119}));
    let toggle = json!({"kind":"shortcut","key":"talk_mode"});
    e.action("edit", json!(true));
    e.audio_event(toggle.clone());
    assert!(e.cfg.push_to_talk());
    e.action("edit", json!(false));
    e.audio_event(toggle.clone());
    assert!(!e.cfg.push_to_talk());
    assert_eq!(e.snapshot()["muted"], false);
    e.action("mic", Value::Null);
    e.audio_event(toggle.clone());
    assert!(e.cfg.push_to_talk());
    assert_eq!(e.snapshot()["muted"], true);
    e.access = json!({"muted":true});
    e.audio_event(toggle);
    assert_eq!(e.snapshot()["muted"], true);
    let saved = serde_json::to_value(&e.cfg).unwrap();
    let loaded: Config = serde_json::from_value(saved).unwrap();
    assert!(loaded.hands_free && loaded.mode_key == 119 && loaded.bindings[5] == 88);
    assert!(!Config {
        mode_key: 119,
        ..Default::default()
    }
    .valid());
}

#[test]
fn last_listener_leaves() {
    let mut e = in_room("127.0.0.219");
    let mut other = Session::bind("127.0.0.220".parse().unwrap(), "队友".into()).unwrap();
    let route = |ip| Route {
        ip,
        route: 1,
        id: ip.to_string(),
        host: "lk-test".into(),
    };
    let x = e.session.as_mut().unwrap();
    x.routes(vec![route(other.ip)], 0);
    other.routes(vec![route(x.ip)], 0);
    for (muted, hold_key) in [(false, 0), (false, 88), (true, 0)] {
        e.cfg.bindings[5] = hold_key;
        e.session.as_mut().unwrap().room.mute(muted);
        for id in [1, 0, 1, 0] {
            other.join(id);
            other.pulse(e.now, true);
            for _ in 0..50 {
                e.now += 2;
                e.media();
                if e.online.is_empty() == (id == 0) {
                    break;
                }
                thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(e.online.is_empty(), id == 0);
            assert_eq!(e.snapshot()["muted"], muted, "other room={id}");
        }
    }
}
