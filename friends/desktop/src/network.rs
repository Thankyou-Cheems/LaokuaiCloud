use crate::{
    control::{digest, Client},
    native::{emit, notice},
    platform::*,
    session::{host_ok, name_ok, valid_ip, Config},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Read,
    net::{Ipv4Addr, TcpListener, ToSocketAddrs},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::{Duration, Instant},
};

const CORE: &str = "laokuai-core.exe";
const FILES: [(&str, &[u8]); 3] = [
    (
        CORE,
        include_bytes!("../../../.local/embedded272/laokuai-core.exe"),
    ),
    (
        "laokuai-cli.exe",
        include_bytes!("../../../.local/embedded272/laokuai-cli.exe"),
    ),
    (
        "wintun.dll",
        include_bytes!("../../../.local/embedded272/wintun.dll"),
    ),
];
fn home() -> Result<PathBuf, ()> {
    Ok(env::current_exe()
        .map_err(|_| ())?
        .parent()
        .ok_or(())?
        .join("lk-network-272"))
}
fn data(file: &str) -> Result<PathBuf, ()> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(())?)
        .join("LaokuaiFriends")
        .join("native");
    fs::create_dir_all(&root).map_err(|_| ())?;
    Ok(root.join(file))
}
fn load(file: &str) -> Result<Vec<u8>, ()> {
    protect(&fs::read(data(file)?).map_err(|_| ())?, false)
}
fn save(file: &str, bytes: &[u8]) -> Result<(), ()> {
    let path = data(file)?;
    let tmp = path.with_extension("new");
    fs::write(&tmp, protect(bytes, true)?).map_err(|_| ())?;
    for attempt in 0..=8 {
        match fs::rename(&tmp, &path) {
            Ok(()) => return Ok(()),
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => {
                thread::sleep(Duration::from_millis(15 * (attempt + 1)))
            }
            Err(_) => break,
        }
    }
    Err(())
}
fn matches_file(path: &Path, bytes: &[u8]) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() == bytes.len() as u64)
        && fs::read(path).is_ok_and(|on_disk| on_disk == bytes)
}
fn files() -> Result<(), ()> {
    let dir = home()?;
    for (name, bytes) in FILES {
        if !matches_file(&dir.join(name), bytes) {
            return Err(());
        }
    }
    Ok(())
}
pub fn ensure() -> Result<(), ()> {
    use std::io::Write;
    let dir = home()?;
    fs::create_dir_all(&dir).map_err(|_| ())?;
    for (name, bytes) in FILES {
        let path = dir.join(name);
        if matches_file(&path, bytes) {
            continue;
        }
        let temp = dir.join(format!("{}.part", random()?));
        let mut file = fs::File::create_new(&temp).map_err(|_| ())?;
        let result = file.write_all(bytes).and_then(|_| file.sync_all());
        drop(file);
        if result.is_err() || fs::rename(&temp, path).is_err() {
            let _ = fs::remove_file(temp);
            return Err(());
        }
    }
    files()
}
fn command(exe: &str) -> Result<Command, ()> {
    let mut cmd = Command::new(home()?.join(exe));
    cmd.current_dir(home()?)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, _) in env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("ET_") {
            cmd.env_remove(k);
        }
    }
    Ok(cmd)
}
fn valid_key(key: &str) -> bool {
    (16..=64).contains(&key.len())
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == 45 || c == 95)
}
#[derive(Serialize, Deserialize)]
struct Launch {
    bridge: Value,
    rpc: u16,
    slot: u8,
    host: String,
    dns: bool,
    broadcast: bool,
    relay_mode: bool,
    key: String,
}
impl Launch {
    fn ip(&self) -> Ipv4Addr {
        Ipv4Addr::new(10, 203, 217, self.slot)
    }
    fn args(&self) -> Result<Vec<String>, ()> {
        if !(24000..28000).contains(&self.rpc)
            || !(10..=249).contains(&self.slot)
            || !host_ok(&self.host)
            || !valid_key(&self.key)
        {
            return Err(());
        }
        let mut args=format!("--network-name lk-friends-v1 --secure-mode true --hostname {} --instance-name LK-{} --rpc-portal 127.0.0.1:{} --dev-name Laokuai-Friends --ipv4 {}/24 --default-protocol udp --listeners udp://0.0.0.0:0 --lazy-p2p false --disable-relay-data true --private-mode true --accept-dns {}",self.host,self.rpc,self.rpc,self.ip(),self.dns);
        if self.dns {
            args.push_str(" --tld-dns-zone lk.home.arpa.")
        }
        if self.broadcast {
            args.push_str(" --enable-udp-broadcast-relay true")
        }
        if self.relay_mode {
            args.push_str(" --disable-p2p true --disable-udp-hole-punching true");
        }
        args.push_str(" --peers udp://124.221.119.113:3478 tcp://124.221.119.113:11015");
        let mut classes = [false; 4];
        for byte in self.key.bytes() {
            classes[match byte {
                b'a'..=b'z' => 0,
                b'A'..=b'Z' => 1,
                b'0'..=b'9' => 2,
                _ => 3,
            }] = true;
        }
        if classes.iter().filter(|&&v| v).count() >= 2 {
            args.push_str(" derp://voice.ruikang.wang:443");
        }
        args.push_str(" --console-log-level error");
        Ok(args.split_whitespace().map(String::from).collect())
    }
}
pub fn helper(args: &[String]) -> Result<(), ()> {
    if args.len() != 3 || args[2].len() != 64 || !args[2].bytes().all(|x| x.is_ascii_hexdigit()) {
        return Err(());
    }
    let parent = Handle::open(args[1].parse().map_err(|_| ())?)?;
    if parent.path()? != env::current_exe().map_err(|_| ())? || parent.exited(0) {
        return Err(());
    }
    let token = &args[2];
    let record = load(token)?;
    fs::remove_file(data(token)?).map_err(|_| ())?;
    let launch: Launch = serde_json::from_slice(&record).map_err(|_| ())?;
    files()?;
    let stop = data(&format!("stop-{token}"))?;
    let mut cmd = command(CORE)?;
    cmd.env_remove("LK_ROOM_PORT").env_remove("LK_ROOM_NONCE");
    if let (Some(port), Some(nonce)) = (
        launch.bridge["port"].as_u64(),
        launch.bridge["nonce"].as_str(),
    ) {
        if port > 0
            && port <= 65535
            && nonce.len() == 64
            && nonce.bytes().all(|b| b.is_ascii_hexdigit())
        {
            cmd.env("LK_ROOM_PORT", port.to_string())
                .env("LK_ROOM_NONCE", nonce);
        }
    }
    let mut et = cmd
        .args(launch.args()?)
        .env("ET_NETWORK_SECRET", &launch.key)
        .spawn()
        .map_err(|_| ())?;
    while matches!(et.try_wait(), Ok(None)) && !parent.exited(250) && !stop.exists() {}
    if !matches!(et.try_wait(), Ok(Some(_))) {
        if interrupt(et.id()) {
            for _ in 0..70 {
                if matches!(et.try_wait(), Ok(Some(_))) {
                    break;
                }
                thread::sleep(Duration::from_millis(100))
            }
        }
        if !matches!(et.try_wait(), Ok(Some(_))) {
            let _ = et.kill();
        }
    }
    let _ = et.wait();
    clean_rules(&home()?.join(CORE));
    let _ = fs::remove_file(stop);
    Ok(())
}
fn routes(rpc: u16) -> Result<Vec<Value>, ()> {
    let mut child = command("laokuai-cli.exe")?
        .args(["-p", &format!("127.0.0.1:{rpc}"), "-o", "json", "peer"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| ())?;
    let stdout = child.stdout.take().ok_or(())?;
    let output = thread::spawn(move || {
        let mut buf = Vec::new();
        stdout.take(2_000_000).read_to_end(&mut buf).ok()?;
        Some(buf)
    });
    let until = Instant::now() + Duration::from_millis(2600);
    loop {
        if let Some(status) = child.try_wait().map_err(|_| ())? {
            if !status.success() {
                return Err(());
            }
            break;
        }
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            return Err(());
        }
        thread::sleep(Duration::from_millis(35));
    }
    serde_json::from_slice(&output.join().map_err(|_| ())?.ok_or(())?).map_err(|_| ())
}
fn route_view(list: &[Value], ip: Ipv4Addr, host: &str, ready: bool) -> Value {
    let local = ready
        && list
            .iter()
            .any(|r| r["cost"] == "Local" && r["hostname"] == host && r["ipv4"] == ip.to_string());
    let hub = list
        .iter()
        .any(|r| r["cost"] != "Local" && r["hostname"] == "PublicServer_LK-Hub");
    let peers:Vec<_>=list.iter().filter_map(|r|{
 let addr=r["ipv4"].as_str()?.parse::<Ipv4Addr>().ok()?;
 if addr==ip||!valid_ip(addr)||r["cost"]=="Local"{return None}
 let id=match &r["id"]{Value::Number(n)=>n.to_string(),Value::String(v)=>v.clone(),_=>return None};
 let name=r["hostname"].as_str().unwrap_or_default();let cost=r["cost"].as_str().unwrap_or_default();
 Some(json!({"ip":addr,"id":id,"host":if host_ok(name){name}else{""},"route":if cost=="p2p"{1}else if cost.starts_with("relay"){2}else{0}}))
 }).collect();
    json!({"kind":"routes","ip":if local{ip.to_string()}else{String::new()},"hub":hub,"peers":peers})
}
fn verify(v: Value) {
    thread::spawn(move || {
        let host = v["host"].as_str().unwrap_or_default();
        let ip = v["ip"].as_str().unwrap_or_default();
        let ok = host_ok(host)
            && scoped()
            && format!("{host}.lk.home.arpa.:0")
                .to_socket_addrs()
                .is_ok_and(|addrs| {
                    let found: Vec<_> = addrs.filter(|a| a.is_ipv4()).collect();
                    !found.is_empty() && found.iter().all(|a| a.ip().to_string() == ip)
                });
        emit(json!({"kind":"verified","ip":ip,"host":host,"ok":ok}))
    });
}
#[derive(Default, Serialize, Deserialize)]
struct Profile {
    cfg: Config,
    key: String,
    auto: bool,
    device: String,
}
impl Profile {
    fn store(&self) -> Result<(), ()> {
        save("profile", &serde_json::to_vec(self).map_err(|_| ())?)
    }
    fn read() -> Result<Self, ()> {
        if !data("profile")?.exists() {
            let device = random()?;
            let p = Self {
                cfg: Config {
                    device: format!("lk-{}", &device[..8]),
                    ..Default::default()
                },
                device,
                ..Default::default()
            };
            p.store()?;
            return Ok(p);
        }
        let mut p: Self = serde_json::from_slice(&load("profile")?).map_err(|_| ())?;
        if !p.cfg.valid() || p.device.len() != 64 {
            return Err(());
        }
        p.cfg.broadcast = false;
        Ok(p)
    }
}
fn error(v: &Value) -> String {
    match v["error"].as_str().unwrap_or_default() {
        "denied" => "群密码无效或地址池已满。".into(),
        "kicked" => format!(
            "已被移出群，{} 秒后可以重新加入。",
            v["left"].as_u64().unwrap_or(180)
        ),
        "rights" => "没有管理该成员的权限。".into(),
        "offline" => "对方已离线。".into(),
        "password" => "管理密码不正确或尝试过于频繁。".into(),
        _ => "暂时无法联系群管理服务，请稍后重试。".into(),
    }
}
struct Link {
    helper: Handle,
    stop: PathBuf,
    ticket: PathBuf,
    rpc: u16,
    ip: Ipv4Addr,
    host: String,
    tx: SyncSender<Value>,
    rx: Receiver<Value>,
}
impl Drop for Link {
    fn drop(&mut self) {
        if !self.helper.exited(0) {
            let _ = fs::write(&self.stop, b"stop");
            self.helper.exited(9500);
        }
        let _ = fs::remove_file(&self.ticket);
    }
}
fn start(profile: &mut Profile, v: &Value) -> Result<Link, String> {
    let cfg: Config = serde_json::from_value(v["cfg"].clone()).map_err(|_| "设置无效。")?;
    let pass = v["password"].as_str().unwrap_or_default();
    let key = if pass.is_empty() {
        profile.key.clone()
    } else {
        pass.to_owned()
    };
    if !cfg.valid() || !name_ok(&cfg.nick) || !valid_key(&key) {
        return Err("请检查昵称、设备名和群密码。".into());
    }
    let group = digest(&format!("lk-group-v1:{key}"));
    let device = profile.device.clone();
    let client = Client::new().map_err(|_| error(&Value::Null))?;
    let resp = client
        .post(&json!({"op":"join","group":group,"device":device}))
        .map_err(|_| error(&Value::Null))?;
    let slot = resp["slot"]
        .as_u64()
        .filter(|x| (10..=249).contains(x))
        .ok_or_else(|| error(&resp))? as u8;
    ensure().map_err(|_| "内置网络组件释放或校验失败。请完整解压到可写目录后重试。")?;
    let token = random().map_err(|_| "生成授权标识失败。")?;
    let seed = u16::from_str_radix(&token[..4], 16).unwrap();
    let rpc = (0..128)
        .map(|i| 24000 + (seed % 4000 + i) % 4000)
        .find(|p| TcpListener::bind(("127.0.0.1", *p)).is_ok())
        .ok_or("没有可用的控制端口。")?;
    let launch = Launch {
        bridge: v["bridge"].clone(),
        rpc,
        slot,
        host: cfg.device.clone(),
        dns: cfg.magic,
        broadcast: cfg.broadcast,
        relay_mode: cfg.relay_mode,
        key,
    };
    let ticket = data(&token).map_err(|_| "没有可用的数据目录。")?;
    let stop = data(&format!("stop-{token}")).map_err(|_| "没有可用的数据目录。")?;
    profile.cfg = cfg;
    profile.key = if profile.cfg.remember {
        launch.key.clone()
    } else {
        String::new()
    };
    profile.auto = false;
    profile.store().map_err(|_| "保存本机设置失败。")?;
    save(&token, &serde_json::to_vec(&launch).unwrap()).map_err(|_| "本机授权准备失败。")?;
    let handle = elevate(&format!("--lan {} {}", std::process::id(), token)).map_err(|_| {
        let _ = fs::remove_file(&ticket);
        "未获得 Windows 授权。"
    })?;
    let (tx, actions) = mpsc::sync_channel::<Value>(12);
    let (send, rx) = mpsc::sync_channel(12);
    thread::spawn(move || {
        let mut ack = Value::Null;
        loop {
            let mut body = match actions.recv_timeout(Duration::from_millis(1800)) {
                Ok(cmd) => cmd,
                Err(RecvTimeoutError::Timeout) => json!({"op":"poll"}),
                Err(_) => break,
            };
            let op = body["op"].clone();
            body["group"] = json!(group);
            body["device"] = json!(device);
            body["ack"] = ack.clone();
            let mut result = client
                .post(&body)
                .unwrap_or_else(|_| json!({"error":"unavailable"}));
            if let Some(id) = result["move"]["id"].as_str() {
                if ack == id {
                    result["move"] = Value::Null
                } else {
                    ack = json!(id)
                }
            }
            result["action"] = op;
            if send.send(result).is_err() {
                break;
            }
        }
    });
    emit(json!({"kind":"management","state":resp}));
    Ok(Link {
        helper: handle,
        stop,
        ticket,
        rpc,
        ip: launch.ip(),
        host: launch.host,
        tx,
        rx,
    })
}
pub fn run(rx: Receiver<Value>) {
    let Ok(mut profile) = Profile::read() else {
        notice("无法读取本机身份。");
        return;
    };
    emit(
        json!({"kind":"profile","cfg":profile.cfg,"saved":!profile.key.is_empty(),"auto":profile.auto}),
    );
    let mut active: Option<Link> = None;
    loop {
        let mut stopped = None;
        if let Some(link) = &active {
            if link.helper.exited(0) {
                stopped = Some("游戏网络助手已结束，请检查系统授权和虚拟网卡。".to_string())
            }
            while let Ok(reply) = link.rx.try_recv() {
                if reply["error"] == "kicked" || reply["error"] == "denied" {
                    stopped = Some(error(&reply));
                    emit(json!({"kind":"blocked","text":error(&reply)}));
                    break;
                }
                if reply["error"].is_string() {
                    if reply["error"] == "unavailable" {
                        emit(json!({"kind":"managementLost"}))
                    }
                    if reply["action"] != "poll" {
                        notice(&error(&reply))
                    }
                } else {
                    emit(json!({"kind":"management","state":reply}));
                    if reply["action"] != "poll" {
                        notice("群管理操作已生效。")
                    }
                }
            }
        }
        if let Some(text) = stopped {
            active.take();
            profile.auto = false;
            let _ = profile.store();
            emit(json!({"kind":"stopped","text":text,"saved":!profile.key.is_empty()}));
        }
        let v = match rx.recv_timeout(Duration::from_millis(90)) {
            Ok(v) => v,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        match v["op"].as_str().unwrap_or_default() {
            "start" if active.is_none() => match start(&mut profile, &v) {
                Ok(link) => {
                    active = Some(link);
                    emit(json!({"kind":"launched"}))
                }
                Err(e) => emit(json!({"kind":"stopped","text":e,"saved":!profile.key.is_empty()})),
            },
            "stop" | "pause" => {
                active.take();
                profile.auto = false;
                if v["op"] == "stop" {
                    profile.key.clear()
                }
                let text = if profile.store().is_err() {
                    "本机设置保存失败。"
                } else if v["op"] == "stop" {
                    "已断开并清除本机群密码。"
                } else {
                    "已断开，可修改网络设置。"
                };
                emit(json!({"kind":"stopped","text":text,"saved":!profile.key.is_empty()}))
            }
            "save" => {
                if let Ok(cfg) = serde_json::from_value::<Config>(v["cfg"].clone()) {
                    if cfg.valid() {
                        profile.cfg = cfg;
                        if profile.store().is_err() {
                            notice("本机设置保存失败。")
                        }
                    }
                }
            }
            "copy" => {
                if !copy(v["data"].as_str().unwrap_or_default()) {
                    notice("无法写入剪贴板。")
                } else if v["host"] == "fallback" {
                    notice("域名不可用，已复制虚拟 IP。")
                } else {
                    notice("已复制到剪贴板。")
                }
            }
            "verify" => verify(v),
            "manage" => {
                if let Some(link) = &active {
                    let cmd = &v["cmd"];
                    let op = cmd["op"].as_str().unwrap_or_default();
                    let body = if op == "claim" {
                        json!({"op":op,"proof":digest(&format!("lk-owner-v1:{}",cmd["password"].as_str().unwrap_or_default()))})
                    } else {
                        json!({"op":op,"target":cmd["target"],"room":cmd["room"]})
                    };
                    if link.tx.try_send(body).is_err() {
                        notice("管理队列忙，请稍后重试。")
                    }
                }
            }
            "poll" => {
                if let Some(link) = &active {
                    match routes(link.rpc) {
                        Ok(list) => {
                            let result = route_view(&list, link.ip, &link.host, adapter(link.ip));
                            if (result["hub"] == true
                                || result["peers"].as_array().is_some_and(|p| !p.is_empty()))
                                && result["ip"] != ""
                                && !profile.key.is_empty()
                                && !profile.auto
                            {
                                profile.auto = true;
                                let _ = profile.store();
                            }
                            emit(result)
                        }
                        Err(_) => emit(json!({"kind":"pollError"})),
                    }
                }
            }
            _ => {}
        }
    }
}
#[test]
fn pinned_ip_and_routes() {
    let launch = Launch {
        bridge: Value::Null,
        rpc: 24000,
        slot: 17,
        host: "game-17".into(),
        dns: true,
        broadcast: false,
        relay_mode: false,
        key: "a".repeat(24),
    };
    let args = launch.args().unwrap().join(" ");
    assert!(
        args.contains("--ipv4 10.203.217.17/24")
            && !args.contains(&launch.key)
            && !args.contains("dhcp")
    );
    assert!(!args.contains("--disable-p2p"));
    let routes = vec![
        json!({"cost":"Local","hostname":"game-17","ipv4":"10.203.217.17"}),
        json!({"cost":"p2p","hostname":"game-19","ipv4":"10.203.217.19","id":123}),
    ];
    let view = route_view(&routes, launch.ip(), "game-17", true);
    assert_eq!(view["peers"][0]["route"], 1);
    assert_eq!(view["ip"], "10.203.217.17");
    assert!(!args.contains("derp://"));
    let mut launch = launch;
    launch.key.push('1');
    let normal = launch.args().unwrap().join(" ");
    assert!(normal.contains("derp://voice.ruikang.wang:443"));
    assert!(!normal.contains(&launch.key));
    let compatible = Launch {
        relay_mode: true,
        ..launch
    }
    .args()
    .unwrap()
    .join(" ");
    assert!(compatible.contains("--disable-p2p true --disable-udp-hole-punching true"));
    assert!(compatible.contains("derp://voice.ruikang.wang:443"));
    assert!(compatible.contains("--peers udp://") && compatible.contains("tcp://"));
}
