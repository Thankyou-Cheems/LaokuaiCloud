const fs = require("node:fs"),
  http = require("node:http"),
  crypto = require("node:crypto");
const hash = (v) => crypto.createHash("sha256").update(v).digest("hex");
const valid = (v) => typeof v === "string" && /^[a-f0-9]{64}$/.test(v);
const equal = (a, b) =>
  valid(a) &&
  valid(b) &&
  crypto.timingSafeEqual(Buffer.from(a), Buffer.from(b));
function service(root, now = Date.now) {
  const { group, owner } = JSON.parse(
    fs.readFileSync(root + "/keys.json", "utf8"),
  );
  if (!valid(group) || !valid(owner)) throw Error("invalid keys");
  const file = root + "/members.json";
  let members = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file)) : [];
  if (
    !Array.isArray(members) ||
    members.length > 240 ||
    members.some((m, i) => m.slot !== i + 10 || !valid(m.key))
  )
    throw Error("invalid members");
  const live = new Map(),
    limits = new Map();
  function save() {
    fs.writeFileSync(file + ".tmp", JSON.stringify(members), {
      mode: 0o600,
      flush: true,
    });
    for (let i = 0; ; i++) {
      try {
        fs.renameSync(file + ".tmp", file);
        return;
      } catch (error) {
        if (
          process.platform !== "win32" ||
          i >= 8 ||
          !["EPERM", "EBUSY", "EACCES"].includes(error.code)
        )
          throw error;
        Atomics.wait(
          new Int32Array(new SharedArrayBuffer(4)),
          0,
          0,
          15 * (i + 1),
        );
      }
    }
  }
  function request(data, source) {
    const t = now();
    const bucket = limits.get(source) || { start: t, n: 0, login: 0 };
    if (t - bucket.start >= 60000) {
      bucket.n = 0;
      bucket.login = 0;
      bucket.start = t;
    }
    if (limits.size > 4096) limits.clear();
    limits.set(source, bucket);
    if (++bucket.n > 2400) return { error: "busy" };
    if (!data || !equal(data.group, group) || !valid(data.device))
      return { error: "denied" };
    const key = hash(data.device);
    const op = data.op;
    let me = members.find((m) => m.key === key);
    if (!me) {
      if (op !== "join" || members.length >= 240 || ++bucket.login > 30)
        return { error: "denied" };
      me = { slot: 10 + members.length, key, role: 0, muted: false, until: 0 };
      members.push(me);
      save();
    }
    if (me.until > t)
      return { error: "kicked", left: Math.ceil((me.until - t) / 1000) };
    const active = live.get(me.slot) || {};
    if (op === "join") {
      delete active.move;
    }
    active.time = t;
    live.set(me.slot, active);
    if (op === "claim") {
      if (++bucket.login > 40 || !equal(data.proof, owner))
        return { error: "password" };
      me.role = 2;
      save();
    } else if (op !== "poll" && op !== "join") {
      const peer = members.find((m) => m.slot === data.target);
      if (!me.role || !peer || peer === me || peer.role >= me.role)
        return { error: "rights" };
      const target = live.get(peer.slot);
      switch (op) {
        case "move":
          if (
            !target ||
            t - target.time > 10000 ||
            ![0, 1, 2, 3].includes(data.room)
          )
            return { error: "offline" };
          target.move = { room: data.room, at: t, id: crypto.randomUUID() };
          break;
        case "grant":
          peer.role = 1;
          break;
        case "revoke":
          if (me.role !== 2) return { error: "rights" };
          peer.role = 0;
          break;
        case "mute":
          peer.muted = true;
          break;
        case "release":
          peer.muted = false;
          break;
        case "kick":
          peer.until = t + 180000;
          live.delete(peer.slot);
          break;
        default:
          return { error: "invalid" };
      }
      if (op !== "move") save();
    }
    if (
      active.move &&
      (data.ack === active.move.id || t - active.move.at > 12000)
    )
      delete active.move;
    return {
      slot: me.slot,
      role: me.role,
      muted: me.muted,
      move: active.move,
      roles: members
        .filter((m) => m.role || m.muted)
        .map(({ slot, role, muted }) => ({ slot, role, muted })),
    };
  }
  return request;
}
module.exports = { service, hash };
if (require.main === module) {
  const request = service(process.env.DATA || "/data");
  const server = http.createServer((req, res) => {
    res.setHeader("Content-Type", "application/json");
    res.setHeader("Cache-Control", "no-store");
    if (
      req.method !== "POST" ||
      req.url !== "/friends/v1" ||
      !/^application\/json\b/i.test(req.headers["content-type"] || "")
    ) {
      res.writeHead(404);
      return res.end("{}");
    }
    let body = "";
    req.on("data", (buf) => {
      body += buf.toString();
      if (body.length > 4096) req.destroy();
    });
    req.on("end", () => {
      let v;
      try {
        v = JSON.parse(body);
      } catch {
        return res.end("{}");
      }
      try {
        res.end(
          JSON.stringify(
            request(v, req.headers["x-real-ip"] || req.socket.remoteAddress),
          ),
        );
      } catch {
        res.writeHead(503);
        res.end("{}");
        process.exitCode = 1;
        server.close();
        setTimeout(() => process.exit(1), 250).unref();
      }
    });
  });
  server.requestTimeout = 10000;
  server.listen(8090, "0.0.0.0");
}
