use super::*;
use std::os::windows::process::CommandExt;
use std::process::Command;

fn fake(bytes: &[u8]) -> Release {
    Release {
        channel: "laokuai-friends-win-x64".to_string(),
        version: version() + 1,
        sha256: digest(bytes),
        size: bytes.len(),
        full: Blob {
            size: 10,
            sha256: "".to_owned(),
        },
        deltas: vec![],
    }
}

#[test]
fn swap_running_copy() {
    const MARK: &str = "LK_SWAP_TEST_CHILD";
    let me = std::env::current_exe().unwrap();
    if std::env::var_os(MARK).is_some() {
        assert_eq!(me.file_name().unwrap(), "trial-client.exe");
        assert!(me
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("laokuai-swap-test-"));
        let old = fs::read(&me).unwrap();
        let mut target = old.clone();
        target.extend_from_slice(b"LK-isolated-upgrade-test");
        let mut ready = Ready::create(me.clone(), &old, &target, &fake(&target)).unwrap();
        let backup = ready.backup.clone();
        ready.handle.rewind().unwrap();
        ready.handle.write_all(&[0]).unwrap();
        let temp = ready.staged.clone();
        assert!(ready.activate().is_err());
        fs::remove_file(&temp).unwrap();
        assert_eq!(fs::read(&me).unwrap(), old);
        fs::write(&backup, "user").unwrap();
        let conflict = Ready::create(me.clone(), &old, &target, &fake(&target)).unwrap();
        assert!(conflict.activate().is_err());
        assert_eq!(fs::read(&backup).unwrap(), b"user");
        fs::remove_file(&backup).unwrap();
        fs::remove_file(&temp).unwrap();
        let ready = Ready::create(me.clone(), &old, &target, &fake(&target)).unwrap();
        ready.activate().unwrap();
        assert_eq!(fs::read(&me).unwrap(), target);
        assert_eq!(fs::read(&backup).unwrap(), old);
        return;
    }
    let root = std::env::temp_dir().join(format!(
        "laokuai-swap-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let trial = root.join("trial-client.exe");
    fs::copy(&me, &trial).unwrap();
    let mut p = Command::new(trial)
        .env(MARK, "1")
        .args(["--exact", "update::tests::swap_running_copy", "--nocapture"])
        .current_dir(&root)
        .creation_flags(0x08000000)
        .spawn()
        .unwrap();
    let ok = p.wait().unwrap().success();
    drop(p);
    let actual = fs::metadata(root.join("trial-client.exe")).unwrap().len();
    for attempt in 0..=30 {
        match fs::remove_dir_all(&root) {
            Ok(()) => break,
            Err(e) if attempt < 30 && matches!(e.raw_os_error(), Some(5 | 32 | 145)) => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => panic!("swap test cleanup failed: {e}"),
        }
    }
    assert!(ok);
    assert!(actual > fs::metadata(me).unwrap().len());
}
#[test]
fn malformed_envelope_and_rollback_are_rejected() {
    assert!(signed(br#"{"payload":"e30=","signature":"AA=="}"#, KEY).is_err());
    assert!(signed(&[0; 65537], KEY).is_err());
    let r = fake(b"test");
    assert!(r.recover(r.version, b"old", |_, _| panic!()).is_err());
    assert!(r.recover(r.version + 1, b"old", |_, _| panic!()).is_err());
}
#[test]
fn delta_corruption_falls_back_to_full() {
    let target = b"MZ released binary";
    let packed = zstd::bulk::compress(target, 6).unwrap();
    let mut r = fake(target);
    r.full = Blob {
        size: packed.len(),
        sha256: digest(&packed),
    };
    r.deltas.push(Patch {
        from: version(),
        base: digest(b"old"),
        blob: Blob {
            size: 1,
            sha256: digest(b"x"),
        },
    });
    let mut attempts = 0;
    let (bytes, is_patch) = r
        .recover(version(), b"old", |name, _| {
            attempts += 1;
            if name.contains("from") {
                Ok(b"y".to_vec())
            } else {
                Ok(packed.clone())
            }
        })
        .unwrap();
    assert_eq!(attempts, 2);
    assert_eq!(bytes, target);
    assert!(!is_patch);
    assert!(r
        .recover(version(), b"changed", |name, _| {
            assert!(!name.contains("from"));
            Ok(vec![0; 10])
        })
        .is_err());
    r.sha256 = digest(b"tampered");
    assert!(r
        .recover(version(), b"changed", |_, _| Ok(packed.clone()))
        .is_err());
}
#[test]
#[ignore = "requires a locally signed distribution directory and original release images"]
fn real_release() {
    let dir = PathBuf::from(std::env::var_os("LK_TEST_DIST").unwrap());
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local");
    let cdn = std::env::var_os("LK_TEST_CDN").is_some();
    let get = |n: &str, c: usize| {
        if cdn {
            fetch(n, c)
        } else {
            fs::read(dir.join(n)).map_err(|_| ())
        }
    };
    let data = get("channel.json", 65536).unwrap();
    let r = signed(&data, KEY).unwrap();
    assert!(manifest(Ok(data.clone()), || panic!("unexpected backup")).is_ok());
    assert!(
        manifest(Err(()), || Ok((r.version, data.clone())))
            .unwrap()
            .1
    );
    assert!(manifest(Err(()), || Ok((r.version + 1, data.clone()))).is_err());
    assert_eq!(r.version, version());
    let mut tampered: serde_json::Value = serde_json::from_slice(&data).unwrap();
    tampered["payload"] = serde_json::json!(STANDARD.encode(b"{}"));
    assert!(signed(&serde_json::to_vec(&tampered).unwrap(), KEY).is_err());
    let current = fs::read(root.join(format!("friends{:02}/Laokuai.exe", r.version))).unwrap();
    assert_eq!(r.sha256, digest(&current));
    assert!(!r.deltas.is_empty());
    for p in &r.deltas {
        let base = fs::read(root.join(format!("friends{:02}/Laokuai.exe", p.from))).unwrap();
        let (changed, delta) = r.recover(p.from, &base, |n, b| get(n, b.size)).unwrap();
        assert!(delta);
        assert_eq!(digest(&changed), digest(&current));
        let (full, used) = r
            .recover(p.from, b"different local file", |n, b| get(n, b.size))
            .unwrap();
        assert!(!used);
        assert_eq!(digest(&full), digest(&current));
        eprintln!(
            "verified {} -> {} delta {}, full {}, cdn={cdn}",
            p.from, r.version, p.blob.size, r.full.size
        );
    }
}
#[test]
fn mirror_chooses_only_published_friend_tags() {
    assert_eq!(github_version(br#"[{"tag_name":"v0.1.0-friends.18","draft":true},{"tag_name":"v0.1.0-friends.13","draft":false},{"tag_name":"other","draft":false}]"#),Ok(13));
    assert!(github_version(br#"[{"tag_name":"v0.1.0-friends.12","draft":false}]"#).is_err());
    assert!(release_redirect("https://release-assets.githubusercontent.com/item?x=y").is_ok());
    for invalid in [
        "https://objects.githubusercontent.com.example.org/a",
        "http://release-assets.githubusercontent.com/a",
        "https://release-assets.githubusercontent.com@other.net/x",
        "https://localhost/x",
        "/relative",
    ] {
        assert!(release_redirect(invalid).is_err());
    }
    assert!(manifest(Err(()), || Ok((13, b"invalid".to_vec()))).is_err());
}
#[test]
fn mirror_retries_once_and_checks_both_sources() {
    let blob = Blob {
        size: 2,
        sha256: digest(b"ok"),
    };
    for preferred in [true, false] {
        let mut calls = vec![];
        let result = verified_blob(&blob, preferred, |backup| {
            calls.push(backup);
            if backup == preferred {
                Ok(b"xx".to_vec())
            } else {
                Ok(b"ok".to_vec())
            }
        });
        assert_eq!(result.unwrap(), b"ok");
        assert_eq!(calls, [preferred, !preferred]);
    }
    assert!(verified_blob(&blob, false, |_| Err(())).is_err());
    assert!(verified_blob(&blob, true, |_| Ok(b"bad".to_vec())).is_err());
}
