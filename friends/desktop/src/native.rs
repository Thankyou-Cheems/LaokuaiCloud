use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Write},
    sync::{
        mpsc::{self, SyncSender},
        OnceLock,
    },
    thread,
    time::Duration,
};
static OUTPUT: OnceLock<SyncSender<Value>> = OnceLock::new();
pub fn emit(v: Value) {
    if let Some(tx) = OUTPUT.get() {
        let _ = tx.try_send(v);
    }
}
pub fn notice(text: &str) {
    emit(json!({"kind":"notice","text":text}));
}
pub fn dispatch() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first()?.as_str();
    let ok = match mode {
        "--lan" => crate::network::helper(&args).is_ok(),
        "--prepare" if args.len() == 2 => {
            crate::network::install(std::path::Path::new(&args[1])).is_ok()
        }
        "--audio-check" => crate::audio::check()
            .and_then(|report| std::fs::write("audio-check.txt", report).map_err(|_| ()))
            .is_ok(),
        "--network" | "--audio" | "--offline-check" | "--standby" => {
            let (tx, rx) = mpsc::sync_channel::<Value>(256);
            let (out, send) = mpsc::sync_channel::<Value>(128);
            OUTPUT.set(out).ok()?;
            let writer = thread::spawn(move || {
                let mut w = io::stdout().lock();
                while let Ok(v) = send.recv() {
                    if serde_json::to_writer(&mut w, &v).is_err()
                        || w.write_all(b"\n").and_then(|_| w.flush()).is_err()
                    {
                        break;
                    }
                }
            });
            thread::spawn(move || {
                for line in io::stdin().lock().lines().map_while(Result::ok) {
                    if line.len() > 131072 {
                        break;
                    }
                    let Ok(v) = serde_json::from_str(&line) else {
                        break;
                    };
                    if tx.send(v).is_err() {
                        break;
                    }
                }
            });
            match mode {
                "--network" => crate::network::run(rx),
                "--audio" => crate::audio::run(rx),
                "--standby" => for _ in rx {},
                _ => {
                    let cfg = crate::session::Config {
                        nick: "离线自检".into(),
                        device: "lk-test".into(),
                        ..Default::default()
                    };
                    emit(json!({"kind":"profile","cfg":cfg,"saved":false,"auto":false}));
                    for v in rx {
                        if v["op"] == "save" && v["cfg"]["master"] == 83 {
                            notice("offline-ok")
                        }
                    }
                }
            }
            drop(writer);
            thread::sleep(Duration::from_millis(25));
            true
        }
        _ => return None,
    };
    Some(if ok { 0 } else { 3 })
}
