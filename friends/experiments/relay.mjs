// Loopback only. No TUN, no group credentials, no public peers.
import { spawn, execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { resolve, dirname } from "node:path";
import dgram from "node:dgram";
import assert from "node:assert/strict";
import { setTimeout as wait } from "node:timers/promises";
const local = resolve(import.meta.dirname, "../../.local");
const root = resolve(local, "dist272/easytier-windows-x86_64");
const core = process.argv[2]
  ? resolve(process.argv[2])
  : resolve(local, "embedded272/laokuai-core.exe");
const secret = randomBytes(24).toString("hex");
const children = [],
  sockets = [];
async function sock(port = 0) {
  const s = dgram.createSocket("udp4");
  sockets.push(s);
  await new Promise((res, rej) => {
    s.once("error", rej);
    s.bind(port, "127.0.0.1", res);
  });
  return s;
}
const url = (i) => "udp://127.0.0.1:" + (29221 + i);
async function start(i) {
  const rpc = "127.0.0.1:" + (29301 + i);
  const socket = await sock();
  const nonce = randomBytes(32).toString("hex");
  const n = {
    stats: {},
    rules: { nonce, serial: 0, cap: 2048, routes: [], accept: [] },
    peers: (q = "peer") =>
      JSON.parse(
        execFileSync(
          resolve(dirname(core), "laokuai-cli.exe"),
          ["-p", rpc, "-o", "json", q],
          {
            windowsHide: true,
            timeout: 3000,
            stdio: ["ignore", "pipe", "ignore"],
          },
        ),
      ),
  };
  socket.on("message", (b, r) => {
    const s = JSON.parse(b);
    if (s.nonce !== nonce) return;
    delete s.nonce;
    n.stats = s;
    if (!n.paused) {
      n.rules.serial++;
      socket.send(JSON.stringify(n.rules), r.port, "127.0.0.1");
    }
  });
  const args = [
    "--no-tun",
    "--bind-device",
    "false",
    "--secure-mode",
    "true",
    "--disable-p2p",
    "true",
    "--stun-servers",
    "--private-mode",
    "true",
    "--network-name",
    i ? "room-test" : "hub-test",
    "--hostname",
    "seat-" + i,
    "--instance-name",
    "test-" + i,
    "--rpc-portal",
    rpc,
    "--listeners",
    url(i),
    "--console-log-level",
    "error",
  ];
  if (i)
    args.push(
      "--disable-relay-data",
      "true",
      "--ipv4",
      "10.203.217." + (210 + i) + "/24",
      "--peers",
      i === 1 ? url(4) : url(0),
      ...(i === 3 ? [] : [url(3)]),
    );
  else args.push("--relay-network-whitelist", "room-test");
  if (i === 1)
    args.push(
      "--port-forward",
      "udp://127.0.0.1:29601/10.203.217.212:29602",
      "--port-forward",
      "udp://127.0.0.1:29603/10.203.217.213:29602",
    );
  const c = spawn(i ? core : resolve(root, "easytier-core.exe"), args, {
    cwd: i ? dirname(core) : root,
    windowsHide: true,
    env: {
      ...process.env,
      ET_NETWORK_SECRET: secret,
      LK_ROOM_NONCE: nonce,
      LK_ROOM_PORT: String(socket.address().port),
    },
    stdio: ["ignore", "ignore", "pipe"],
  });
  children.push(c);
  c.stderr.on("data", (d) => {
    if (String(d).includes("ERROR"))
      console.warn(String(d).replaceAll(secret, "***").slice(0, 180));
  });
  return n;
}
try {
  let hubBytes = 0,
    client;
  const proxy = await sock(29225);
  proxy.on("message", (b, r) => {
    if (r.port === 29221) {
      if (client) proxy.send(b, client, "127.0.0.1");
    } else {
      client = r.port;
      hubBytes += b.length;
      proxy.send(b, 29221, "127.0.0.1");
    }
  });
  await start(0);
  await wait(900);
  const h = await start(3);
  await wait(800);
  const a = await start(1),
    b = await start(2);
  let peers;
  for (let k = 0; k < 14; k++) {
    await wait(900);
    assert.ok(
      children.every((c) => c.exitCode === null),
      "core exited",
    );
    try {
      peers = a.peers();
    } catch {
      continue;
    }
    if (
      peers.length >= 3 &&
      h
        .peers()
        .filter((x) => x.cost === "p2p" && x.hostname.startsWith("seat-"))
        .length === 2 &&
      peers.some((x) => x.cost.startsWith("relay")) &&
      k >= 4
    )
      break;
  }
  console.log(peers?.map((x) => [x.hostname, x.cost, x.id]));
  const id = (i) => Number(peers.find((p) => p.hostname === "seat-" + i).id);
  const pair = [id(1), id(2)];
  assert.ok(pair.every(Number.isInteger) && Number.isInteger(id(3)));
  assert.ok(peers.some((x) => x.cost.startsWith("relay")));
  const tx = await sock(),
    rx = await sock(29602);
  let got = 0,
    packet;
  rx.on("message", (p) => {
    if (p.equals(packet)) got++;
  });
  async function burst(label, count = 40, gap = 12, port = 29601) {
    packet = randomBytes(1000);
    got = 0;
    const base = hubBytes,
      p = h.stats.packets;
    for (let k = 0; k < count; k++) {
      tx.send(packet, port, "127.0.0.1");
      await wait(gap);
    }
    await wait(350);
    console.log(label, {
      got,
      hubBytes: hubBytes - base,
      via: h.stats.packets - p,
      sent: a.stats.sent,
      limited: h.stats.limited,
    });
    return hubBytes - base;
  }
  await burst("warmup", 12, 45);
  const before = await burst("ordinary");
  if (!got)
    console.log(
      a.peers().map((p) => [p.hostname, p.rx_bytes, p.tx_bytes]),
      h.stats,
      a.stats,
    );
  assert.ok(got >= 35 && before > 35000);
  h.rules.accept = [pair];
  await wait(450);
  assert.deepEqual(h.stats.ready, [pair]);
  a.rules.routes = [[id(2), id(3)]];
  await wait(400);
  const after = await burst("assisted");
  assert.ok(got >= 35 && h.stats.packets >= 35 && after < before / 3);
  a.rules.routes = [
    [id(3), id(2)],
    [id(2), id(3)],
  ];
  await wait(400);
  const selected = a.stats.sent;
  await burst("direct wins", 40, 12, 29603);
  assert.ok(got >= 35 && a.stats.sent === selected);
  h.rules.cap = 256;
  await wait(400);
  await burst("limited", 160, 2);
  assert.ok(h.stats.limited > 0 && got < 100);
  h.rules.accept = [];
  await wait(450);
  await burst("withdrawn");
  assert.equal(got, 0);
  h.rules.accept = [pair];
  h.rules.cap = 2048;
  await wait(450);
  h.paused = true;
  await wait(1100);
  await burst("helper expired");
  assert.equal(got, 0);
  a.paused = true;
  await wait(1100);
  await burst("sender expired");
  assert.ok(got >= 35);
} finally {
  for (const c of children) c.kill();
  for (const s of sockets) s.close();
}
