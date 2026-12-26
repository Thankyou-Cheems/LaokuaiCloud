import { useEffect, useState, useRef, type CSSProperties } from "react";
import { createRoot } from "react-dom/client";
import { version } from "../package.json";
import { invoke } from "@tauri-apps/api/core";
import {
  Mic,
  MicOff,
  Headphones,
  HeadphoneOff,
  Volume2,
  VolumeX,
  AudioLines,
  ChevronUp,
  Keyboard,
  Power,
  Radio,
  Link,
  Copy,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  LogOut,
  TriangleAlert,
  Pause,
  Gamepad2,
  Check,
  X,
  ClipboardList,
  ArrowRight,
  Monitor,
  Route,
  Globe2,
  UserRound,
  Network,
} from "lucide-react";
import {
  type Config,
  type Peer,
  type Snapshot,
  initial,
  get,
  send,
  native,
  rooms,
  label,
  done,
} from "./model";
import "./style.css";

type Pane = "input" | "output" | "network" | "keys" | "";
type Act = (op: string, value?: unknown) => void;
const isDemo = !native && import.meta.env.DEV;
function voice(p: Peer, room: number) {
  if (p.stale) return [TriangleAlert, "连接不稳", "risk"] as const;
  if (!p.room) return [Gamepad2, "只联机", ""] as const;
  if (p.flags & 2) return [HeadphoneOff, "关闭收听", "off"] as const;
  if (p.flags & 1) return [MicOff, "已静音", "off"] as const;
  if (p.flags & 8) return [Pause, "丝瓜模式暂停", ""] as const;
  if ((p.room === room && p.heard) || (p.room !== room && p.flags & 4))
    return [AudioLines, "正在说话", "talk"] as const;
  if (p.flags & 4)
    return [TriangleAlert, "发话中，未收到声音", "risk"] as const;
  return [Mic, "麦克风已开启", ""] as const;
}
function slot(p: Peer) {
  return Number(p.ip.split(".").pop());
}
function badge(role: number) {
  return ["成员", "管理员", "群主"][role] ?? "成员";
}
function Person({
  s,
  inspect,
  p,
  room,
  inside,
  cfg,
  deaf,
  act,
}: {
  s: Snapshot;
  inspect: (ip: string) => void;
  p: Peer;
  room: number;
  inside: boolean;
  cfg: Config;
  deaf: boolean;
  act: Act;
}) {
  const [Icon, text, style] = voice(p, room);
  const member = s.access?.roles.find((r) => r.slot === slot(p));
  const can = !!s.managed && (s.access?.role ?? 0) > (member?.role ?? 0);
  const [drag, setDrag] = useState<number | null>(null),
    before = useRef(1);
  const base = drag ?? p.volume;
  const db = p.heard && cfg.balance && !deaf && cfg.master > 0 ? p.db : 0;
  const effective = base * 10 ** (db / 20);
  const set = (value: number) => act("volume", { ip: p.ip, value });
  const metric =
    p.ms == null
      ? "wait"
      : p.ms >= 180 || (p.loss ?? 0) >= 10
        ? "bad"
        : p.ms >= 90 || (p.loss ?? 0) > 0
          ? "warn"
          : "good";
  return (
    <div className={"row " + style}>
      <div className="identity">
        <button
          className="name"
          draggable={can}
          onDragStart={(e) => {
            if (!can) return;
            e.dataTransfer.effectAllowed = "move";
            e.dataTransfer.setData("application/x-laokuai", p.ip);
          }}
          title={
            p.ip + " · 左键复制 IP，右键复制域名 " + p.host + ".lk.home.arpa"
          }
          onClick={() => act("copy", { ip: p.ip })}
          onContextMenu={(e) => {
            e.preventDefault();
            act("copy", { ip: p.ip, dns: true });
          }}
        >
          <b>{Array.from(p.name)[0]}</b>
          <strong>{p.name}</strong>
          {!!member?.role && (
            <ShieldCheck size={15} aria-label={badge(member.role)} />
          )}
          {member?.muted && (
            <MicOff size={14} className="risk" aria-label="被禁麦" />
          )}
        </button>
        {can && (
          <button
            className="moderate"
            title={"管理 " + p.name + " · 拖动昵称可换房"}
            onClick={() => inspect(p.ip)}
          >
            •••
          </button>
        )}
      </div>
      <span title={text} className={"speak " + style}>
        <Icon size={17} />
      </span>
      <div
        className={"quality " + metric}
        title={
          (p.via ? "发往此人经 " + p.via + " 转发 · " : "") +
          "语音端口往返时延与最近 20 次探测丢包率"
        }
      >
        <i>
          {[1, 2, 3, 4].map((n) => (
            <em key={n} style={{ height: n * 3 + 2 }} />
          ))}
        </i>
        <b>{p.via ? "队友" : ["未知", "P2P", "中继"][p.route]}</b>
        <span>
          {p.ms != null ? p.ms + " ms" : p.loss != null ? "无回包" : "测速中"}
        </span>
        {p.loss != null && <small>丢包 {p.loss}%</small>}
      </div>
      {inside ? (
        <div
          className="vol"
          title={
            "手动 " +
            Math.round(100 * base) +
            "% · 自动 " +
            db.toFixed(1) +
            " dB · 双击恢复 100%"
          }
        >
          <button
            onClick={() => {
              if (base > 0) {
                before.current = base;
                set(0);
              } else set(before.current);
            }}
            aria-label={base ? "在本机静音" : "恢复收听队友"}
          >
            {base ? (
              <Volume2 size={15} />
            ) : (
              <VolumeX className="risk" size={15} />
            )}
          </button>
          <input
            aria-label={p.name + " 的音量"}
            type="range"
            min="0"
            max="2"
            step=".01"
            style={
              {
                "--level": Math.min(100, 50 * effective) + "%",
                "--fill":
                  db < -0.05 ? "#c7751c" : db > 0.05 ? "#318950" : "#586a50",
              } as CSSProperties
            }
            value={base}
            onChange={(e) => {
              const n = e.target.valueAsNumber;
              if (e.target.matches(":active")) setDrag(n);
              set(n);
            }}
            onPointerUp={() => setDrag(null)}
            onPointerCancel={() => setDrag(null)}
            onBlur={() => setDrag(null)}
            onDoubleClick={() => {
              setDrag(null);
              set(1);
            }}
          />
          <small className={db < -0.05 ? "warn" : db > 0.05 ? "good" : ""}>
            {Math.round(100 * effective)}%
          </small>
        </div>
      ) : (
        <span className="channel">{rooms[p.room]}</span>
      )}
    </div>
  );
}
function Switch({
  value,
  onChange,
  children,
  disabled,
}: {
  value: boolean;
  onChange: (v: boolean) => void;
  children: React.ReactNode;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      className="switch"
      role="switch"
      disabled={disabled}
      aria-checked={value}
      onClick={() => onChange(!value)}
    >
      {children}
      <i />
    </button>
  );
}
function Keys({
  cfg,
  act,
  close,
}: {
  cfg: Config;
  act: Act;
  close: () => void;
}) {
  const [keys, setKeys] = useState([...cfg.bindings, cfg.mode_key]),
    [free, setFree] = useState(cfg.hands_free),
    [pending, setPending] = useState(-1);
  const duplicate = keys.some((k, i) => !!k && keys.indexOf(k) !== i);
  const needsHoldKey = !!keys[6] && !keys[5];
  const set = (i: number, k: number) => {
    if (i === 5 && !k) setFree(false);
    setKeys((prev) => prev.map((v, n) => (n === i ? k : v)));
    setPending(-1);
  };
  useEffect(() => {
    const pick = (e: KeyboardEvent | MouseEvent) => {
      if (pending < 0) return;
      const k =
        e instanceof KeyboardEvent
          ? e.keyCode
          : (({ 1: 4, 3: 5, 4: 6 } as Record<number, number>)[e.button] ?? 0);
      if (!k || [16, 17, 18, 91, 92].includes(k)) return;
      e.preventDefault();
      e.stopPropagation();
      if (k === 27) setPending(-1);
      else
        set(
          pending,
          k +
            (e.ctrlKey ? 256 : 0) +
            (e.altKey ? 512 : 0) +
            (e.shiftKey ? 1024 : 0),
        );
    };
    window.addEventListener("keydown", pick, true);
    window.addEventListener("mousedown", pick, true);
    return () => {
      window.removeEventListener("keydown", pick, true);
      window.removeEventListener("mousedown", pick, true);
    };
  }, [pending]);
  return (
    <>
      <p>设置时保持麦克风开关状态。可组合 Ctrl、Alt、Shift，支持鼠标中键和侧键。</p>
      {[
        "丝瓜模式 · 触发键 1",
        "丝瓜模式 · 触发键 2",
        "丝瓜模式 · 触发键 3",
        "切换麦克风",
        "切换收听",
        "按住说话",
        "切换说话模式",
      ].map((l, i) => (
        <div className="key" key={l}>
          <span>{l}</span>
          <button
            className={pending === i ? "gold" : ""}
            onClick={() => setPending(i)}
          >
            {pending === i ? "请按键…" : label(keys[i])}
          </button>
          <button onClick={() => set(i, 0)} title="清除">
            <X size={15} />
          </button>
        </div>
      ))}
      {!!keys[5] && (
        <Switch value={free} onChange={setFree}>
          <Mic /> 自由说话
        </Switch>
      )}
      <p>{needsHoldKey ? "请先绑定「按住说话」，或清除模式切换键。" :
        !keys[5] ? "当前为自由说话。绑定「按住说话」后可在两种模式间切换。" :
        (free ? "麦克风开启时，直接说话即可。" : "麦克风开启后，按住 " + label(keys[5]) + " 说话。") +
        (keys[6] ? "按 " + label(keys[6]) + " 切换模式，不会解除静音。" : "")}</p>
      {duplicate && <p className="risk">按键重复，请重新设置。</p>}
      <div className="pair">
        <button
          onClick={() => {
            setKeys([...initial.cfg.bindings, 0]);
            setFree(false);
            setPending(-1);
          }}
        >
          恢复默认
        </button>
        <button
          className="gold"
          disabled={duplicate || needsHoldKey || pending !== -1}
          onClick={() => {
            act("config", { bindings: keys.slice(0, 6), mode_key: keys[6], hands_free: !!keys[5] && free });
            close();
          }}
        >
          保存按键
        </button>
      </div>
    </>
  );
}
function Settings({
  pane,
  s,
  act,
  close,
}: {
  pane: Pane;
  s: Snapshot;
  act: Act;
  close: () => void;
}) {
  const c = s.cfg,
    online = s.status !== "idle";
  const [device, setDevice] = useState(c.device),
    [magic, setMagic] = useState(c.magic),
    [relayMode, setRelayMode] = useState(c.relay_mode),
    [broadcast, setBroadcast] = useState(c.broadcast);
  const input = pane === "input";
  const [slider, setSlider] = useState<number | null>(null);
  const id = input ? c.input : c.output;
  const ports = s.ports.filter((p) => p.input === input);
  const valid =
    /^[a-z0-9][a-z0-9-]{0,22}[a-z0-9]$/.test(device) && device !== "localhost";
  const current = ports.find((p) => (id ? p.id === id : p.system));
  const title = {
    input: "麦克风",
    output: "收听设备",
    network: "游戏联机设置",
    keys: "按键设置",
    "": "",
  }[pane];
  const Icon = {
    input: Mic,
    output: Headphones,
    network: Gamepad2,
    keys: Keyboard,
    "": Settings2,
  }[pane];
  return (
    <div
      className={"shade " + pane}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <section role="dialog" aria-label={title}>
        <header>
          <Icon size={20} />
          {title}
          <button onClick={close} title="关闭">
            <X size={18} />
          </button>
        </header>
        {pane === "keys" ? (
          <Keys cfg={c} act={act} close={close} />
        ) : pane === "network" ? (
          <>
            <Switch value={c.tray} onChange={(tray) => act("config", { tray })}>
              <Monitor />
              关闭窗口时收进托盘
            </Switch>
            <p>收进托盘后联机、语音和麦克风保持原状态。</p>
            <div className="line" />
            <Switch
              value={!relayMode && c.assist}
              disabled={relayMode}
              onChange={(assist) => act("config", { assist })}
            >
              <Link /> 同房互助转发
            </Switch>
            <p>
              {relayMode ? "加速器兼容模式下暂停互助转发。" : "仅在语音房内，为同房队友转发加密语音和虚拟局域网流量。优先直连，关闭后也不再借用队友线路。"}
            </p>
            {c.assist && !relayMode && (
              <>
                <label>
                  转发上传上限 <span>{slider ?? c.upload} kbps</span>
                </label>
                <input
                  aria-label="转发上传上限"
                  type="range"
                  min={256}
                  max={8192}
                  step={256}
                  value={slider ?? c.upload}
                  onChange={(e) => {
                    setSlider(e.target.valueAsNumber);
                    if (!e.target.matches(":active"))
                      act("config", { upload: e.target.valueAsNumber });
                  }}
                  onPointerUp={(e) => {
                    act("config", { upload: e.currentTarget.valueAsNumber });
                    setSlider(null);
                  }}
                  onPointerCancel={() => setSlider(null)}
                  onBlur={() => setSlider(null)}
                />
                <p className="goldtext">
                  {!online
                    ? "联机后生效"
                    : !s.room
                      ? "进入语音房后启用"
                      : !s.relay?.ready
                        ? "互助不可用，沿用原线路"
                        : s.relay.cooldown
                          ? "已触发限流，暂停接单 " + s.relay.cooldown + " 秒"
                          : "本机代转 " +
                            s.relay.active +
                            " 路　约 " +
                            s.relay.kbps +
                            " kbps"}
                </p>
              </>
            )}
            <div className="line" />
            <label>固定设备名</label>
            <input
              type="text"
              disabled={online}
              value={device}
              onChange={(e) => setDevice(e.target.value.toLowerCase())}
              maxLength={24}
            />
            <p className="goldtext">
              {valid
                ? device + ".lk.home.arpa"
                : "输入 2–24 位英文字母、数字或中间的短横线"}
            </p>
            <fieldset disabled={online}>
              <Switch value={relayMode} onChange={setRelayMode}>
                <ShieldCheck /> 加速器兼容模式
              </Switch>
              <p>
                开加速器后声音断续时可试用。暂停自动打洞，语音和游戏都改走中继，延迟可能增加。
              </p>
              <Switch value={magic} onChange={setMagic}>
                <Globe2 />
                MagicDNS
              </Switch>
              <p>
                启用后由 EasyTier 配置 Windows
                域名解析规则和虚拟网卡搜索后缀。设备名会显示给群友。
              </p>
              <Switch value={broadcast} onChange={setBroadcast}>
                <Radio />
                搜房辅助
              </Switch>
              <p>
                仅在可信的私人网络使用。可能转发其他程序的 UDP
                广播给群友，退出后关闭。
              </p>
            </fieldset>
            {online ? (
              <p>修改兼容模式、设备名、域名或搜房辅助需先断开联机。</p>
            ) : (
              <button
                disabled={!valid}
                className="gold wide"
                onClick={() => {
                  act("config", { device, magic, broadcast, relay_mode: relayMode });
                  close();
                }}
              >
                保存网络设置
              </button>
            )}
            {["waiting", "online"].includes(s.status) && (
              <button
                className="wide"
                onClick={() => {
                  if (
                    confirm("将断开当前游戏和语音，保留已记住的密码。继续吗？")
                  ) {
                    act("pause");
                    close();
                  }
                }}
              >
                断开联机以修改设置
              </button>
            )}
            {s.ip && c.magic && (
              <button
                className="wide"
                onClick={() => {
                  act("copy", { dns: true });
                  close();
                }}
              >
                核对并复制本机域名
              </button>
            )}
          </>
        ) : (
          <>
            <div className="ports">
              {[{ id: "", name: "跟随系统默认" }, ...ports].map((port) => (
                <button
                  className={id === port.id ? "gold" : ""}
                  key={port.id}
                  title={port.name}
                  onClick={() => act("config", { [pane]: port.id })}
                >
                  {id === port.id ? <Check /> : <Icon />}
                  <span>{port.name}</span>
                </button>
              ))}
            </div>
            <p>{current?.name ?? "暂未找到设备，请检查系统设置"}</p>
            {input && (
              <div className="pair">
                <Switch
                  value={c.noise}
                  onChange={(noise) => act("config", { noise })}
                >
                  麦克风降噪
                </Switch>
                <Switch
                  value={c.echo}
                  onChange={(echo) => act("config", { echo })}
                >
                  回声消除
                </Switch>
              </div>
            )}
            <label>
              {input ? "开麦灵敏度" : "收听总音量"}
              <span>
                {input
                  ? "-" + (slider ?? c.threshold) + " dBFS"
                  : (slider ?? c.master) + "%"}
              </span>
            </label>
            <input
              aria-label={input ? "开麦灵敏度" : "收听总音量"}
              type="range"
              min={input ? 25 : 0}
              max={input ? 65 : 150}
              value={slider ?? (input ? c.threshold : c.master)}
              onPointerUp={() => setSlider(null)}
              onChange={(e) => {
                if (e.target.matches(":active"))
                  setSlider(e.target.valueAsNumber);
                act("config", {
                  [input ? "threshold" : "master"]: e.target.valueAsNumber,
                });
              }}
              onDoubleClick={() =>
                act("config", {
                  [input ? "threshold" : "master"]: input ? 47 : 100,
                })
              }
            />
            {input ? (
              <p>
                向右更容易捕捉轻声。试麦会先静音，录制 5
                秒后在本机回放，不发送给队友。
              </p>
            ) : (
              <Switch
                value={c.chimes}
                onChange={(chimes) => act("config", { chimes })}
              >
                频道与麦克风提示音
              </Switch>
            )}
            <button
              className="wide gold"
              disabled={!s.audio}
              onClick={() =>
                act(s.levels.trial ? "cancel" : input ? "trial" : "tone")
              }
            >
              {s.levels.trial === "play"
                ? "正在播放 · 停止"
                : s.levels.trial === "record"
                  ? "正在试麦 · 停止"
                  : input
                    ? "试麦 · 录制后回放"
                    : "播放测试音"}
            </button>
            {input && (
              <div className="meter">
                <b style={{ width: (s.levels.meter ?? 0) + "%" }} />
              </div>
            )}
            {s.message && <p>{s.message}</p>}
          </>
        )}
      </section>
    </div>
  );
}
function Management({
  s,
  ip,
  act,
  close,
}: {
  s: Snapshot;
  ip: string;
  act: Act;
  close: () => void;
}) {
  const p = s.peers.find((p) => p.ip === ip);
  const own = s.access?.role ?? 0;
  const target = p ? slot(p) : 0;
  const member = s.access?.roles.find((r) => r.slot === target);
  const role = member?.role ?? 0;
  const code = useRef<HTMLInputElement>(null);
  const command = (op: string, room?: number) => {
    if (!p || own <= role) return;
    if (
      op === "kick" &&
      !confirm(
        "将断开 " + p.name + " 的游戏和语音，3 分钟内不能重新加入。继续吗？",
      )
    )
      return;
    if (
      op === "grant" &&
      !confirm("授权 " + p.name + " 管理普通成员？对方也可以任命管理员。")
    )
      return;
    act("manage", { op, target, room });
    close();
  };
  return (
    <div
      className="shade management"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <section role="dialog" aria-label="群管理">
        <header>
          <ShieldCheck size={20} />
          {ip ? "成员管理" : "群管理"}
          <button onClick={close} title="关闭">
            <X size={18} />
          </button>
        </header>
        {!s.managed ? (
          <p>管理服务暂不可用，正在重连。</p>
        ) : ip ? (
          !p || own <= role ? (
            <p>成员已离线或权限已更改。</p>
          ) : (
            <>
              <h3>{p.name}</h3>
              <p>
                {p.ip}　/　{badge(role)}　/　{rooms[p.room]}
              </p>
              <div className="actions">
                {rooms.map((name, i) => (
                  <button
                    key={i}
                    disabled={i === p.room}
                    onClick={() => command("move", i)}
                  >
                    {i ? "移至" + name : "移出语音房"}
                  </button>
                ))}
              </div>
              <div className="line" />
              <button
                className="wide"
                onClick={() => command(member?.muted ? "release" : "mute")}
              >
                <MicOff />
                {member?.muted ? "解除禁麦" : "全群禁麦"}
              </button>
              <button
                className="wide"
                onClick={() => command(role ? "revoke" : "grant")}
              >
                <ShieldCheck />
                {role ? "撤销管理员" : "设为管理员"}
              </button>
              <button className="wide leave" onClick={() => command("kick")}>
                <LogOut />
                踢出群 · 3 分钟
              </button>
            </>
          )
        ) : (
          <>
            <p className="goldtext">
              {badge(own)}　/　设备 #{s.access?.slot}　/　{s.ip}
            </p>
            {own > 0 && (
              <p>
                拖动队友昵称到左侧频道即可换房。点昵称旁的 •••
                可以禁麦、踢出或授权。群主可以撤销管理员。
              </p>
            )}
            {own < 2 && (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!code.current) return;
                  act("manage", {
                    op: "claim",
                    password: code.current.value.trim(),
                  });
                  code.current.value = "";
                  close();
                }}
              >
                <label>
                  管理密码
                  <input
                    type="password"
                    autoComplete="off"
                    ref={code}
                    required
                    maxLength={128}
                    placeholder="与入群密码不同"
                  />
                </label>
                <button className="gold wide" type="submit">
                  验证并成为群主
                </button>
              </form>
            )}
            <p>权限与固定地址绑定此 Windows 用户保存的设备身份。</p>
          </>
        )}
      </section>
    </div>
  );
}
function UpdateStatus() {
  const [message, setMessage] = useState("检查更新");
  function check(manual: boolean) {
    if (native && !isDemo) void invoke<string>("update_status", { manual })
      .then(value => setMessage(value || "检查更新"))
      .catch(() => setMessage("检查更新失败"));
  }
  useEffect(() => {
    check(false);
    const timer = window.setInterval(() => check(false), 5000);
    return () => window.clearInterval(timer);
  }, []);
  return <button className="update" type="button" onClick={()=>check(true)}
    title="检查更新。新版验证通过后，正常退出时安装。收进托盘不会安装。">
    <span>v{version.split(".").at(-1)}</span> · {message}
  </button>;
}
function App() {
  const [manage, inspect] = useState<string | null>(null);
  const [s, set] = useState(initial),
    [pane, open] = useState<Pane>(""),
    [inside, tab] = useState(false);
  const [nick, setNick] = useState<string>(),
    [remember, keep] = useState(true),
    [err, setErr] = useState("");
  const password = useRef<HTMLInputElement>(null),
    prev = useRef(0);
  const c = s.cfg,
    room = s.room,
    online = s.status === "online",
    busy = ["waiting", "starting", "stopping"].includes(s.status);
  function act(op: string, value: unknown = null) {
    if (isDemo) {
      set((x) => {
        if (op === "join")
          return { ...x, room: Number(value), muted: true, deaf: false };
        if (op === "config")
          return { ...x, cfg: { ...x.cfg, ...(value as Partial<Config>) } };
        if (op === "stop" || op === "pause")
          return { ...initial, status: "idle", cfg: x.cfg };
        if (op === "mic") return { ...x, muted: !x.muted };
        if (op === "deaf") return { ...x, muted: true, deaf: !x.deaf };
        if (op === "manage" && x.access) {
          const v = value as { op: string; target: number; room: number };
          if (v.op === "move")
            return {
              ...x,
              peers: x.peers.map((p) =>
                slot(p) === v.target ? { ...p, room: v.room } : p,
              ),
            };
          if (v.op === "kick")
            return { ...x, peers: x.peers.filter((p) => slot(p) !== v.target) };
          const roles = x.access.roles.filter((r) => r.slot !== v.target);
          const before = x.access.roles.find((r) => r.slot === v.target);
          roles.push({
            slot: v.target,
            role:
              v.op === "grant"
                ? 1
                : v.op === "revoke"
                  ? 0
                  : (before?.role ?? 0),
            muted: v.op === "mute" || (v.op !== "release" && !!before?.muted),
          });
          return { ...x, access: { ...x.access, roles } };
        }
        if (op === "volume") {
          const v = value as { ip: string; value: number };
          return {
            ...x,
            peers: x.peers.map((p) =>
              p.ip === v.ip ? { ...p, volume: v.value } : p,
            ),
          };
        }
        return x;
      });
      return;
    }
    send(op, value).catch(() => setErr("操作失败，请检查客户端状态。"));
  }
  function show(next: Pane) {
    if (pane === "keys" || next === "keys") act("edit", next === "keys");
    if (pane === "input" || pane === "output") act("cancel");
    if (next === "input" || next === "output") act("scan");
    open(next);
  }
  useEffect(() => {
    let alive = true,
      t = 0;
    let revision: number | undefined;
    async function poll() {
      try {
        let state = await get(revision);
        if (!alive) return;
        if (!state) {
          t = window.setTimeout(poll, document.hidden ? 1000 : 180);
          return;
        }
        revision = state.revision;
        if (
          state.smoke &&
          state.status === "idle" &&
          state.cfg.nick === "离线自检"
        ) {
          if (state.cfg.master === 100) {
            await send("config", { master: 83 });
          } else if (
            state.message === "offline-ok" &&
            state.levels.meter !== undefined
          ) {
            if (!sessionStorage.getItem("smoke-reload")) {
              sessionStorage.setItem("smoke-reload", "yes");
              window.location.reload();
              return;
            }
            set(state);
            sessionStorage.removeItem("smoke-reload");
            setTimeout(() => void done(), 200);
            return;
          }
        }
        state = { ...initial, ...state };
        if (state.room !== prev.current) {
          prev.current = state.room;
          tab(!!state.room);
        }
        set(state);
        setErr("");
      } catch {
        revision = undefined;
        setErr("界面与核心通信中断，正在重试。");
      }
      if (alive) t = window.setTimeout(poll, document.hidden ? 1000 : 180);
    }
    if (isDemo)
      import("./fixture").then((f) => {
        set(f.fixture());
        tab(true);
      });
    else void poll();
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, []);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") inspect(null);
      if (e.key === "Escape" && pane) show("");
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [pane]);
  const list =
    inside && room ? s.peers.filter((p) => p.room === room) : s.peers;
  const count = (n: number) =>
    s.peers.filter((p) => p.room === n).length + Number(n === room);
  const state = online
    ? s.hub || s.peers.length > 0
      ? "已接入好友群"
      : "本机网卡已就绪"
    : (
        {
          idle: "未连接",
          boot: "正在初始化",
          error: "无法启动",
          busy: "已有客户端运行",
          starting: "准备联机",
          waiting: "等待游戏网卡",
          stopping: "正在断开",
        } as Record<string, string>
      )[s.status];
  const voiceState = s.access?.muted
    ? "管理员已禁麦"
    : s.deaf
      ? "已关闭收听"
      : s.muted
        ? c.bindings[5] ? "已静音 · " + (c.hands_free ? "自由说话" : "按键说话") : "麦克风已静音"
        : s.levels.blocked
          ? "丝瓜模式暂停"
          : !s.levels.playing
            ? "等待同房成员或设备"
            : s.levels.talking
              ? "正在说话"
              : c.bindings[5] && !c.hands_free
                ? "按住 " + label(c.bindings[5]) + " 说话"
                : "自由说话";
  const Self = s.deaf
    ? HeadphoneOff
    : s.muted
      ? MicOff
      : s.levels.blocked
        ? Pause
        : s.levels.talking
          ? AudioLines
          : Mic;
  const msg =
    err ||
    s.message ||
    (online && !s.managed
      ? "管理服务重连中，保留当前联机。"
      : s.status === "error"
        ? "联机进程不可用，请退出后重新启动。"
        : online && !s.hub
          ? s.peers.length > 0
            ? "群节点暂不可用，已通过其他线路连接好友。"
            : "暂未连到群节点，正在尝试备用线路。"
          : !s.audio && online
            ? "音频服务正在恢复。"
            : room
              ? "换房自动静音，调整音量仅影响自己。"
              : "进入同一频道后可以通话。");
  const conn = online || s.status === "waiting";
  return (
    <main>
      <aside>
        <div className="brand">
          <div className="logo">
            <AudioLines strokeWidth={2.6} size={34} />
          </div>
          <div>
            <h1>唠蒯</h1>
            <UpdateStatus />
          </div>
        </div>
        <div className="side">
          {conn ? (
            <>
              <div className="mine">
                <h3>{c.nick}</h3>
                <button
                  title="断开游戏网络并忘记群密码"
                  onClick={() => {
                    if (
                      confirm(
                        "将断开游戏与语音，并清除本机保存的群密码。继续吗？",
                      )
                    )
                      act("stop");
                  }}
                >
                  <Power size={17} />
                </button>
                <button
                  className="myip"
                  title="复制地址，右键核对域名"
                  disabled={!s.ip}
                  onClick={() => act("copy", {})}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    act("copy", { dns: true });
                  }}
                >
                  <Copy size={15} />
                  {s.ip || "等待分配地址"}
                </button>
              </div>
              <div className="rtitle">语音频道</div>
              {rooms.slice(1).map((name, i) => (
                <button
                  key={name}
                  disabled={!online}
                  onDragOver={(e) => {
                    if (
                      s.managed &&
                      s.access?.role &&
                      e.dataTransfer.types.includes("application/x-laokuai")
                    ) {
                      e.preventDefault();
                      e.currentTarget.classList.add("drop");
                    }
                  }}
                  onDragLeave={(e) => e.currentTarget.classList.remove("drop")}
                  onDrop={(e) => {
                    e.preventDefault();
                    e.currentTarget.classList.remove("drop");
                    const ip = e.dataTransfer.getData("application/x-laokuai");
                    const p = s.peers.find((x) => x.ip === ip);
                    if (s.managed && s.access?.role && p && p.room !== i + 1)
                      act("manage", {
                        op: "move",
                        target: slot(p),
                        room: i + 1,
                      });
                  }}
                  className={"room " + (i + 1 === room ? "gold" : "")}
                  onClick={() => {
                    if (room !== i + 1) act("join", i + 1);
                    tab(true);
                  }}
                >
                  {room === i + 1 ? <AudioLines /> : <Volume2 />}
                  {name}
                  <span>{String(count(i + 1)).padStart(2, "0")}</span>
                </button>
              ))}
            </>
          ) : (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (s.status !== "idle" || !password.current) return;
                act("connect", {
                  nick: nick ?? c.nick,
                  password: password.current.value,
                  remember,
                });
                password.current.value = "";
              }}
            >
              <h2>加入好友群</h2>
              <label>
                昵称
                <input
                  required
                  maxLength={16}
                  type="text"
                  value={nick ?? c.nick}
                  onChange={(e) => setNick(e.target.value)}
                  autoComplete="off"
                />
              </label>
              <label>
                群密码
                <input
                  ref={password}
                  type="password"
                  required={!s.saved}
                  maxLength={64}
                  placeholder={s.saved ? "已在本机记住" : "请输入群密码"}
                  autoComplete="off"
                />
              </label>
              <Switch value={remember} onChange={keep}>
                记住本机并自动联机
              </Switch>
              <button
                className="gold wide"
                type="submit"
                disabled={s.status !== "idle"}
              >
                <ArrowRight />
                {busy ? state : "连接游戏网络"}
              </button>
              <p>授权后会创建并放行虚拟网卡。请只在私人电脑加入可信群。</p>
            </form>
          )}
        </div>
        <button className="net" onClick={() => show("network")}>
          <Gamepad2 />
          游戏联机设置
        </button>
        <div className="toggles">
          <Switch
            value={c.balance}
            onChange={(balance) => act("config", { balance })}
          >
            <SlidersHorizontal />
            动态响度均衡
          </Switch>
          <small>圆点为手动值，彩条为实际增益</small>
          <Switch
            value={c.protect}
            onChange={(protect) => act("config", { protect })}
          >
            <ShieldCheck />
            丝瓜模式
          </Switch>
        </div>
      </aside>
      <article>
        <nav>
          <button
            className={"tab " + (!inside || !room ? "active" : "")}
            onClick={() => tab(false)}
          >
            在线好友<b>{s.peers.length}</b>
          </button>
          {!!room && (
            <button
              className={"tab " + (inside ? "active" : "")}
              onClick={() => tab(true)}
            >
              {rooms[room]}
              <b>{count(room)}</b>
            </button>
          )}
          <div className="tools">
            {online && (
              <button
                title="群管理 · 输入管理密码或查看权限"
                onClick={() => inspect("")}
              >
                <ShieldCheck />
                {s.access?.role ? badge(s.access.role) : "群管理"}
              </button>
            )}
            <button
              onClick={() => act("diagnostics")}
              title="仅复制联机状态与汇总，不含密码、地址或昵称"
            >
              <ClipboardList />
              复制诊断
            </button>
            <button onClick={() => show("keys")}>
              <Keyboard />
              按键设置
            </button>
          </div>
        </nav>
        <div className={"banner " + (s.hub || s.peers.length > 0 ? "active" : "")}>
          <Link />
          {state}{c.relay_mode && online ? " · 加速器兼容" : ""}
          <span>
            {online
              ? (inside && room ? "同房" : "全群") +
                "　" +
                list.filter((p) => p.route === 1).length +
                " 直连　" +
                (list.some((p) => p.via)
                  ? list.filter((p) => p.via).length + " 队友　"
                  : "") +
                list.filter((p) => p.route === 2 && !p.via).length +
                " 中继" +
                (list.some((p) => !p.route)
                  ? "　" + list.filter((p) => !p.route).length + " 未知"
                  : "")
              : "EasyTier　2.7.2"}
          </span>
        </div>
        {list.length || (inside && room) ? (
          <div className={"roster " + (inside && room ? "inside" : "")}>
            <div className="row head">
              <span>{inside && room ? "房间成员" : "好友"}</span>
              <span>语音</span>
              <span>连接质量</span>
              <span>
                {inside && room
                  ? c.balance
                    ? "本地音量 · 实时均衡"
                    : "本地音量"
                  : "所在频道"}
              </span>
            </div>
            <div className="body">
              {!!room && inside && (
                <div className="row self">
                  <div className="name">
                    <b>{Array.from(c.nick)[0]}</b>
                    <strong>{c.nick} · 我</strong>
                  </div>
                  <Self size={17} />
                  <span>本机</span>
                  <span>{voiceState}</span>
                </div>
              )}
              {list.map((p) => (
                <Person
                  s={s}
                  inspect={inspect}
                  key={p.id + p.ip}
                  p={p}
                  room={room}
                  inside={!!room && inside}
                  cfg={c}
                  deaf={s.deaf}
                  act={act}
                />
              ))}
            </div>
          </div>
        ) : (
          <div className="empty">
            <div className="radar">
              <Route />
              <Network />
              <div>
                <Radio size={42} />
              </div>
              <UserRound />
            </div>
            <h2>{online ? "等待好友上线" : "连接后，在这里遇见队友"}</h2>
            <p>
              {online
                ? "好友进入同一游戏网络后会自动出现。"
                : "同群就能联机，进入同一频道后可以通话。"}
            </p>
          </div>
        )}
      </article>
      <footer>
        <div className="status">
          {room ? <Self size={26} /> : <Headphones size={26} />}
          <div>
            <strong>
              {room ? rooms[room] + " · " + voiceState : "尚未加入语音房"}
            </strong>
            {!!room && !s.muted && (
              <div className="meter inline">
                <b style={{ width: (s.levels.meter || 0) + "%" }} />
              </div>
            )}
            <p>{msg}</p>
          </div>
        </div>
        <div className="split">
          <button
            className="gold"
            disabled={!room || s.deaf || s.access?.muted}
            onClick={() => act("mic")}
          >
            {s.muted ? <Mic /> : <MicOff />}
            {s.access?.muted ? "已禁麦" : s.muted ? "开启麦克风" : "静音"}
          </button>
          <button
            className="gold arrow"
            title="选择麦克风和试麦"
            onClick={() => show("input")}
          >
            <ChevronUp />
          </button>
        </div>
        <div className="split">
          <button disabled={!room} onClick={() => act("deaf")}>
            {s.deaf ? <Headphones /> : <HeadphoneOff />}
            {s.deaf ? "恢复收听" : "关闭收听"}
          </button>
          <button
            className="arrow"
            title="选择收听设备"
            onClick={() => show("output")}
          >
            <ChevronUp />
          </button>
        </div>
        <button
          className="leave"
          disabled={!room}
          onClick={() => act("join", 0)}
        >
          <LogOut />
          退出语音
        </button>
      </footer>
      {manage !== null && online && (
        <Management s={s} ip={manage} act={act} close={() => inspect(null)} />
      )}
      {pane && (
        <Settings
          key={pane}
          pane={pane}
          s={s}
          act={act}
          close={() => show("")}
        />
      )}
    </main>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
