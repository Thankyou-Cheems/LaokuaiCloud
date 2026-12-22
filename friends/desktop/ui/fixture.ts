import { initial, type Snapshot, type Peer } from "./model";
export function fixture(): Snapshot {
  const names = [
    "折耳",
    "今晚也想要一局不掉线的游戏小队",
    "北斗",
    "柑橘",
    "青石",
    "云海",
    "竹影",
    "霜叶",
    "小白",
    "阿青",
    "山川",
    "晚风",
  ];
  const peers = names.map((name, i): Peer => ({
    name,
    room: i === 11 ? 2 : 1,
    route: i === 1 || i === 4 ? 2 : 1,
    via: i === 1 ? "折耳" : null,
    id: String(i),
    ip: "10.203.217." + (22 + i),
    host: "lk-" + (22 + i),
    volume: [1, 0.75, 1.1, 0, 0.9][i % 5],
    db: i === 0 ? 4.6 : i === 2 ? -7 : 0,
    flags: [4, 1, 4, 2, 8, 0][i % 6],
    heard: i === 0 || i === 2,
    ms: [28, 113, 39, 51, 186][i % 5],
    loss: i === 1 ? 5 : 0,
    stale: false,
  }));
  return {
    ...initial,
    relay: {
      ready: true,
      active: 2,
      kbps: 219,
      packets: 840,
      sent: 40,
      limited: 0,
      cooldown: 0,
    },
    managed: true,
    access: {
      role: 2,
      slot: 21,
      muted: false,
      roles: [
        { slot: 23, role: 1, muted: false },
        { slot: 27, role: 0, muted: true },
      ],
    },
    cfg: { ...initial.cfg, nick: "青竹", device: "qingzhu" },
    status: "online",
    levels: { playing: true },
    ip: "10.203.217.21",
    message: "本机预览 · 模拟数据",
    room: 1,
    peers,
    audio: true,
    hub: true,
    ports: [
      { id: "mic", name: "USB 麦克风", input: true, system: true },
      { id: "play", name: "耳机 · USB Headset", input: false, system: true },
    ],
  };
}
