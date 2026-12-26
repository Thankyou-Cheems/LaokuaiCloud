use crate::engine::Control;
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::signature;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::Storage::FileSystem::MoveFileW;
#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;

const HOST: &str = "https://updates.ruikang.wang/laokuai/";
const KEY: &str = include_str!("update-public.txt");
const MAX: usize = 25 * 1024 * 1024;
const CAP: usize = 128 * 1024 * 1024;
const PREFIX: &[u8] = b"Laokuai/Friends/windows-x64/v1\n";
type Result<T> = std::result::Result<T, ()>;
fn version() -> u32 {
    env!("CARGO_PKG_VERSION_PRE")
        .strip_prefix("beta.")
        .unwrap()
        .parse()
        .unwrap()
}
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}
#[derive(Deserialize)]
struct Blob {
    sha256: String,
    size: usize,
}
#[derive(Deserialize)]
struct Patch {
    from: u32,
    base: String,
    blob: Blob,
}
#[derive(Deserialize)]
struct Release {
    channel: String,
    version: u32,
    sha256: String,
    size: usize,
    full: Blob,
    deltas: Vec<Patch>,
}
fn signed(bytes: &[u8], public: &str) -> Result<Release> {
    if bytes.len() > 65536 {
        return Err(());
    }
    let env: Envelope = serde_json::from_slice(bytes).map_err(|_| ())?;
    let data = STANDARD.decode(env.payload).map_err(|_| ())?;
    let sig = STANDARD.decode(env.signature).map_err(|_| ())?;
    let key = STANDARD.decode(public.trim()).map_err(|_| ())?;
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(&[PREFIX, &data].concat(), &sig)
        .map_err(|_| ())?;
    let release: Release = serde_json::from_slice(&data).map_err(|_| ())?;
    if release.channel != "laokuai-friends-win-x64"
        || release.size > CAP
        || release.size == 0
        || release.sha256.len() != 64
        || release.version == 0
        || release.full.size > MAX
        || release.full.size == 0
    {
        return Err(());
    }
    Ok(release)
}
const REPO: &str = "https://github.com/Thankyou-Cheems/LaokuaiCloud/releases/download";
const RELEASES: &str =
    "https://api.github.com/repos/Thankyou-Cheems/LaokuaiCloud/releases?per_page=12";

fn fetch(name: &str, limit: usize) -> Result<Vec<u8>> {
    request(&format!("{HOST}{name}"), limit, false)
}

fn release_redirect(location: &str) -> Result<&str> {
    let uri = location.parse::<ureq::http::Uri>().map_err(|_| ())?;
    match (uri.scheme_str(), uri.authority().map(|s| s.as_str())) {
        (
            Some("https"),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com"),
        ) => Ok(location),
        _ => Err(()),
    }
}

fn request(url: &str, limit: usize, asset: bool) -> Result<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(if limit > 1048576 {
            120
        } else {
            14
        })))
        .build()
        .into();
    let get = |target: &str| {
        agent
            .get(target)
            .header("User-Agent", "Laokuai-Friends-Update")
            .header("Accept-Encoding", "identity")
            .call()
            .map_err(|_| ())
    };
    let mut r = get(url)?;
    if asset && matches!(r.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        let location = r
            .headers()
            .get("location")
            .ok_or(())?
            .to_str()
            .map_err(|_| ())?;
        r = get(release_redirect(location)?)?;
    }
    if r.status() != 200 {
        return Err(());
    }
    let data = r
        .body_mut()
        .with_config()
        .limit(limit as u64 + 1)
        .read_to_vec()
        .map_err(|_| ())?;
    if data.len() > limit {
        return Err(());
    }
    Ok(data)
}

fn github(n: u32, name: &str, limit: usize) -> Result<Vec<u8>> {
    request(&format!("{REPO}/v0.1.0-friends.{n}/{name}"), limit, true)
}

fn github_version(data: &[u8]) -> Result<u32> {
    #[derive(Deserialize)]
    struct Tag {
        tag_name: String,
        draft: bool,
    }
    let rows: Vec<Tag> = serde_json::from_slice(data).map_err(|_| ())?;
    rows.into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            r.tag_name
                .strip_prefix("v0.1.0-friends.")?
                .parse::<u32>()
                .ok()
        })
        .filter(|n| *n >= 13)
        .max()
        .ok_or(())
}

fn manifest(
    primary: Result<Vec<u8>>,
    fallback: impl FnOnce() -> Result<(u32, Vec<u8>)>,
) -> Result<(Release, bool)> {
    if let Ok(r) = primary.and_then(|b| signed(&b, KEY)) {
        return Ok((r, false));
    }
    let (n, data) = fallback()?;
    let r = signed(&data, KEY)?;
    if r.version != n {
        return Err(());
    }
    Ok((r, true))
}

fn verified_blob(
    blob: &Blob,
    prefer_backup: bool,
    mut get: impl FnMut(bool) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    if blob.size == 0 || blob.size > MAX {
        return Err(());
    }
    for backup in [prefer_backup, !prefer_backup] {
        if let Ok(bytes) = get(backup) {
            if bytes.len() == blob.size && digest(&bytes) == blob.sha256 {
                return Ok(bytes);
            }
        }
    }
    Err(())
}
impl Release {
    fn recover(
        &self,
        current: u32,
        base: &[u8],
        mut download: impl FnMut(&str, &Blob) -> Result<Vec<u8>>,
    ) -> Result<(Vec<u8>, bool)> {
        if self.version <= current {
            return Err(());
        }
        let mut unpack = |name: String, b: &Blob, dict: &[u8]| -> Result<Vec<u8>> {
            if b.size > MAX || b.size == 0 {
                return Err(());
            }
            let raw = download(&name, b)?;
            if raw.len() != b.size || digest(&raw) != b.sha256 {
                return Err(());
            }
            let mut d = zstd::bulk::Decompressor::with_dictionary(dict).map_err(|_| ())?;
            let target = d.decompress(&raw, self.size).map_err(|_| ())?;
            if target.len() != self.size || digest(&target) != self.sha256 {
                return Err(());
            }
            Ok(target)
        };
        let hash = digest(base);
        if let Some(p) = self
            .deltas
            .iter()
            .find(|p| p.from == current && p.base == hash && p.blob.size < self.full.size)
        {
            if let Ok(v) = unpack(
                format!("v{}-from-{current}.bin", self.version),
                &p.blob,
                base,
            ) {
                return Ok((v, true));
            }
        }
        unpack(format!("v{}-full.bin", self.version), &self.full, &[]).map(|v| (v, false))
    }
}
fn move_new(a: &Path, b: &Path) -> Result<()> {
    let w = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    if unsafe { MoveFileW(w(a).as_ptr(), w(b).as_ptr()) } != 0 {
        Ok(())
    } else {
        Err(())
    }
}
struct Ready {
    path: PathBuf,
    staged: PathBuf,
    backup: PathBuf,
    before: String,
    after: String,
    length: usize,
    handle: File,
}
impl Ready {
    fn create(path: PathBuf, base: &[u8], target: &[u8], release: &Release) -> Result<Self> {
        if digest(target) != release.sha256
            || target.len() != release.size
            || !target.starts_with(b"MZ")
        {
            return Err(());
        }
        let suffix = format!("{}-{}", version(), std::process::id());
        let staged = path.with_extension(format!("update-{suffix}.tmp"));
        let backup = path.with_extension(format!("v{suffix}.bak"));
        let mut handle = OpenOptions::new()
            .write(true)
            .read(true)
            .create_new(true)
            .share_mode(1 | 4)
            .open(&staged)
            .map_err(|_| ())?;
        if handle
            .write_all(target)
            .and_then(|_| handle.sync_all())
            .is_err()
        {
            drop(handle);
            let _ = fs::remove_file(&staged);
            return Err(());
        }
        Ok(Self {
            path,
            staged,
            backup,
            before: digest(base),
            after: release.sha256.clone(),
            length: target.len(),
            handle,
        })
    }
    fn activate(mut self) -> Result<()> {
        let mut buf = Vec::new();
        self.handle.rewind().map_err(|_| ())?;
        self.handle
            .take(self.length as u64 + 1)
            .read_to_end(&mut buf)
            .map_err(|_| ())?;
        if digest(&buf) != self.after
            || fs::symlink_metadata(&self.path)
                .map_err(|_| ())?
                .file_type()
                .is_symlink()
            || digest(&fs::read(&self.path).map_err(|_| ())?) != self.before
        {
            return Err(());
        }
        let lock = OpenOptions::new()
            .read(true)
            .share_mode(1 | 4)
            .open(&self.staged)
            .map_err(|_| ())?;
        if digest(&fs::read(&self.staged).map_err(|_| ())?) != self.after {
            return Err(());
        }
        move_new(&self.path, &self.backup)?;
        if move_new(&self.staged, &self.path).is_err() {
            move_new(&self.backup, &self.path)?;
            return Err(());
        }
        drop(lock);
        Ok(())
    }
}
#[derive(Default)]
struct State {
    running: bool,
    last: Option<Instant>,
    status: String,
    ready: Option<Ready>,
}
#[derive(Clone, Default)]
pub struct Updates(Arc<Mutex<State>>);
impl Updates {
    pub fn start(&self, core: &Control, manual: bool) {
        if core.smoke {
            return;
        }
        let mut state = self.0.lock().unwrap();
        if unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() } != 0 {
            state.status = "普通权限启动可更新".into();
            return;
        }
        if state.running
            || state.ready.is_some()
            || state
                .last
                .is_some_and(|t| t.elapsed() < Duration::from_secs(if manual { 10 } else { 21600 }))
        {
            return;
        }
        state.last = Some(Instant::now());
        state.running = true;
        state.status = "正在检查更新".into();
        let worker = self.clone();
        let control = core.clone();
        thread::spawn(move || {
            let result = worker.prepare(&control);
            let mut s = worker.0.lock().unwrap();
            s.running = false;
            match result {
                Err(()) => s.status = "更新失败，点此重试".into(),
                Ok(None) => s.status = "已是最新版本".into(),
                Ok(Some((ready, v, patch))) => {
                    s.ready = Some(ready);
                    s.status =
                        format!("{v} 版{} · 退出后更新", if patch { "增量" } else { "全量" });
                }
            }
        });
    }
    fn prepare(&self, core: &Control) -> Result<Option<(Ready, u32, bool)>> {
        let (release, prefer_backup) = manifest(fetch("channel.json", 65536), || {
            let n = github_version(&request(RELEASES, 1048576, false)?)?;
            Ok((n, github(n, "channel.json", 65536)?))
        })?;
        if release.version <= version() {
            return Ok(None);
        }
        let path = std::env::current_exe().map_err(|_| ())?;
        if path.metadata().map_err(|_| ())?.len() > CAP as u64 {
            return Err(());
        }
        let base = fs::read(&path).map_err(|_| ())?;
        self.0.lock().unwrap().status = format!("正在下载 {} 版", release.version);
        let (target, patch) = release.recover(version(), &base, |file, blob| {
            if core.view.lock().unwrap()["room"].as_u64().unwrap_or(0) > 0 {
                self.0.lock().unwrap().status = "离开语音房后更新".into();
                while core.view.lock().unwrap()["room"].as_u64().unwrap_or(0) > 0 {
                    thread::sleep(Duration::from_secs(3));
                }
                self.0.lock().unwrap().status = format!("正在下载 {} 版", release.version);
            }
            let n = blob.size;
            verified_blob(blob, prefer_backup, |backup| {
                if backup {
                    github(release.version, file, n)
                } else {
                    fetch(file, n)
                }
            })
        })?;
        Ok(Some((
            Ready::create(path, &base, &target, &release)?,
            release.version,
            patch,
        )))
    }
    pub fn status(&self) -> String {
        self.0.lock().unwrap().status.clone()
    }
    pub fn finish(&self) {
        let ready = self.0.lock().unwrap().ready.take();
        if let Some(item) = ready {
            let tmp = item.staged.clone();
            if item.activate().is_err() {
                let _ = fs::remove_file(tmp);
            }
        }
    }
}

#[tauri::command]
pub fn update_status(
    manual: bool,
    core: tauri::State<'_, Control>,
    updates: tauri::State<'_, Updates>,
) -> String {
    updates.start(&core, manual);
    updates.status()
}
