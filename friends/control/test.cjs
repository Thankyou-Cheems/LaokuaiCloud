const assert = require("node:assert/strict"),
  fs = require("node:fs"),
  os = require("node:os"),
  path = require("node:path");
const { hash, service } = require("./service.cjs");
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "laokuai-control-"));
try {
  let time = 1000;
  const group = hash("test"),
    proof = hash("owner");
  fs.writeFileSync(dir + "/keys.json", JSON.stringify({ group, owner: proof }));
  let send = service(dir, () => time);
  const cmd = (n, op = "poll", data = {}) =>
    send({ op, group, device: hash("test-" + n), ...data }, "test");
  assert.equal(cmd(0, "join", { group: hash("wrong") }).error, "denied");
  for (let n = 0; n < 12; n++) assert.equal(cmd(n, "join").slot, 10 + n);
  assert.equal(cmd(0, "claim", { proof: "wrong" }).error, "password");
  assert.equal(cmd(0, "grant", { target: 11 }).error, "rights");
  assert.equal(cmd(0, "claim", { proof }).role, 2);
  cmd(0, "grant", { target: 11 });
  assert.equal(cmd(1).role, 1);
  assert.equal(cmd(1, "kick", { target: 10 }).error, "rights");
  cmd(1, "grant", { target: 12 });
  assert.equal(cmd(2).role, 1);
  cmd(1, "move", { target: 13, room: 3 });
  const move = cmd(3).move;
  assert.equal(move.room, 3);
  assert.equal(cmd(3).move.id, move.id);
  assert.equal(cmd(3, "poll", { ack: move.id }).move, undefined);
  cmd(1, "mute", { target: 13 });
  assert.equal(cmd(3).muted, true);
  assert.equal(cmd(3, "release", { target: 13 }).error, "rights");
  cmd(1, "kick", { target: 14 });
  time += 179000;
  send = service(dir, () => time);
  assert.equal(cmd(4, "join").left, 1);
  time += 1000;
  assert.equal(cmd(4, "join").slot, 14);
  assert.equal(cmd(3, "join").muted, true);
  assert.equal(cmd(1, "join").role, 1);
  cmd(1, "release", { target: 13 });
  assert.equal(cmd(3).muted, false);
  cmd(0, "revoke", { target: 11 });
  assert.equal(cmd(1, "move", { target: 13, room: 2 }).error, "rights");
  assert.equal(cmd(0, "move", { target: 13, room: 9 }).error, "offline");
  assert(!JSON.stringify(cmd(0)).includes(hash("test-0")));
  console.log(
    "12 persistent leases, authentication, delegation, move, mute, revoke and 180 s kick OK",
  );
} finally {
  for (const n of ["keys.json", "members.json", "members.json.tmp"])
    if (fs.existsSync(dir + "/" + n)) fs.unlinkSync(dir + "/" + n);
  fs.rmdirSync(dir);
}
