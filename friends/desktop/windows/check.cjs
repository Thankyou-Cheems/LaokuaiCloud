const { spawn } = require("node:child_process");
const readline = require("node:readline");
const path = require("node:path");
const cwd = path.resolve(__dirname, "../../../.local/friends08");
const p = spawn(path.join(cwd, "LaokuaiWindows.exe"), ["--audio"], {
  cwd,
  windowsHide: true,
  stdio: ["pipe", "pipe", "pipe"],
});
const seen = new Set();
readline.createInterface({ input: p.stdout }).on("line", (line) => {
  const m = JSON.parse(line);
  if (!seen.has(m.kind)) console.log(m.kind);
  seen.add(m.kind);
  if (["ready", "levels", "devices"].every((k) => seen.has(k))) p.stdin.end();
});
const timer = setTimeout(() => p.kill(), 9000);
p.on("exit", (code) => {
  clearTimeout(timer);
  console.log("worker exit", code);
  process.exitCode = code || seen.size < 3 ? 1 : 0;
});
