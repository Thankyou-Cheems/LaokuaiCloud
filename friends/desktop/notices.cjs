const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

const packages = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--locked",
      "--format-version",
      "1",
      "--filter-platform",
      "x86_64-pc-windows-msvc",
    ],
    { maxBuffer: 16 * 1024 * 1024 },
  ),
).packages;
const blocks = new Map();
const lines = ["Laokuai Friends 09 | Rust and WebView components", ""];
function notice(pkg, folder, url) {
  const names = fs
    .readdirSync(folder)
    .filter((name) =>
      /^(licen[sc]e|copying|notice|copyright|unlicense)([._-]|$)/i.test(name),
    );
  const refs = [];
  for (const name of names.sort()) {
    const file = path.join(folder, name);
    if (!fs.statSync(file).isFile()) continue;
    const body = fs.readFileSync(file, "utf8").replace(/\r/g, "").trim();
    if (!body) continue;
    if (!blocks.has(body)) blocks.set(body, blocks.size + 1);
    refs.push(blocks.get(body));
  }
  lines.push(
    [
      pkg.name,
      pkg.version,
      pkg.license,
      url,
      refs.map((n) => "[" + n + "]").join(" "),
    ].join(" "),
  );
  if (!refs.length) throw Error("Missing notice for " + pkg.name);
}
for (const p of packages.filter((p) => p.source)) {
  const family = p.name.startsWith("webview2-com")
    ? "webview2"
    : { "dasp_sample":"dasp", "alloc-stdlib": "alloc", selectors: "selectors" }[p.name];
  notice(
    p,
    family ? path.join("licenses", family) : path.dirname(p.manifest_path),
    "https://crates.io/crates/" + p.name + "/" + p.version,
  );
}
for (const name of [
  "react",
  "react-dom",
  "scheduler",
  "lucide-react",
  "@tauri-apps/api",
]) {
  const dir = path.resolve("node_modules", name);
  notice(
    JSON.parse(fs.readFileSync(path.join(dir, "package.json"))),
    dir,
    "https://www.npmjs.com/package/" + name,
  );
}
for (const [body, id] of blocks) lines.push("\n[" + id + "]", body);
fs.writeFileSync(process.argv[2], lines.join("\n") + "\n");
