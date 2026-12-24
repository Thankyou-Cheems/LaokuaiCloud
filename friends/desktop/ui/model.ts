import { invoke, isTauri } from "@tauri-apps/api/core";
export const rooms = ["只联机", "开黑大厅", "二号小队", "三号小队"];
export type Config = {
  nick: string;
  device: string;
  input: string;
  output: string;
  assist: boolean;
  upload: number;
  magic: boolean;
  remember: boolean;
  broadcast: boolean;
  tray: boolean;
  balance: boolean;
  protect: boolean;
  noise: boolean;
  echo: boolean;
  chimes: boolean;
  threshold: number;
  master: number;
  bindings: number[];
  mode_key: number;
  hands_free: boolean;
  relay_mode: boolean;
};
export type Peer = {
  ip: string;
  name: string;
  host: string;
  id: string;
  route: number;
  via?: string | null;
  flags: number;
  room: number;
  volume: number;
  db: number;
  heard: boolean;
  ms: number | null;
  loss: number | null;
  stale: boolean;
};
export type MemberRole = { slot: number; role: number; muted: boolean };
export type Snapshot = {
  revision?: number;
  relay?: {
    ready: boolean;
    active: number;
    kbps: number;
    packets: number;
    sent: number;
    limited: number;
    cooldown: number;
  } | null;
  managed?: boolean;
  access?: (MemberRole & { roles: MemberRole[] }) | null;
  smoke?: boolean;
  cfg: Config;
  status: string;
  message: string;
  ip: string | null;
  peers: Peer[];
  hub: boolean;
  saved: boolean;
  room: number;
  muted: boolean;
  deaf: boolean;
  audio: boolean;
  levels: {
    meter?: number;
    trial?: string;
    talking?: boolean;
    blocked?: boolean;
    playing?: boolean;
  };
  ports: { id: string; input: boolean; name: string; system: boolean }[];
};
export const initial: Snapshot = {
  cfg: {
    nick: "",
    device: "",
    input: "",
    output: "",
    assist: true,
    upload: 2048,
    magic: false,
    remember: true,
    broadcast: false,
    tray: true,
    balance: true,
    protect: true,
    noise: true,
    echo: true,
    chimes: true,
    threshold: 47,
    master: 100,
    bindings: [66, 71, 86, 0, 0, 0],
    mode_key: 0,
    hands_free: false,
    relay_mode: false,
  },
  message: "",
  ip: null,
  hub: false,
  status: "boot",
  peers: [],
  ports: [],
  room: 0,
  saved: false,
  muted: true,
  deaf: false,
  audio: false,
  levels: {},
};
export const native = isTauri();
export const get = (revision?: number) =>
  invoke<Snapshot | null>("snapshot", { revision: revision ?? null });
export const done = () => invoke("rendered");
export const send = (op: string, value: unknown = null) =>
  invoke("action", { op, value });
export function label(n: number) {
  if (!n) return "未设置";
  let key = n & 255;
  const extra: Record<number, string> = {
    4: "鼠标中键",
    5: "侧键 1",
    6: "侧键 2",
    8: "退格",
    9: "Tab",
    13: "Enter",
    20: "CapsLock",
    32: "空格",
    33: "PgUp",
    34: "PgDn",
    35: "End",
    36: "Home",
    37: "←",
    38: "↑",
    39: "→",
    40: "↓",
    45: "Insert",
    46: "Delete",
    192: "`",
  };
  return (
    (n & 256 ? "Ctrl + " : "") +
    (n & 512 ? "Alt + " : "") +
    (n & 1024 ? "Shift + " : "") +
    (extra[key] ??
      (key >= 112 && key <= 135
        ? "F" + (key - 111)
        : key >= 48 && key <= 90
          ? String.fromCharCode(key)
          : "VK " + key))
  );
}
