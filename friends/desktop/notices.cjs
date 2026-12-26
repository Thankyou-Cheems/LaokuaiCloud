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
const version = require("./package.json").version.split(".").at(-1);
const lines = ["Laokuai Friends " + version + " | Rust and WebView components", ""];
function notice(pkg, folder, url, requireFile = true) {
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
  if (requireFile && !refs.length)
    throw Error("Missing notice for " + pkg.name);
}
for (const p of packages.filter((p) => p.source)) {
  const family = p.name.startsWith("webview2-com")
    ? "webview2"
    : { dasp_sample: "dasp", "alloc-stdlib": "alloc", selectors: "selectors" }[
        p.name
      ];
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
const registry = path.join(
  process.env.CARGO_HOME || path.join(require("node:os").homedir(), ".cargo"),
  "registry",
  "src",
);
const roots = fs
  .readdirSync(registry)
  .filter((d) => d.startsWith("index.crates.io-"));
const deps = fs.readFileSync(
  path.join(path.dirname(process.argv[2]), "EasyTier-dependencies.txt"),
  "utf8",
);
lines.push("", "EasyTier 2.7.2 | Additional crates.io dependencies", "");
for (const line of deps.split(/\r?\n/)) {
  const match = /^(\S+) v(\S+) ([^(].*)$/.exec(line);
  if (!match) continue;
  const [, name, version, license] = match;
  if (packages.some((p) => p.name === name && p.version === version)) continue;
  const dir = roots
    .map((root) => path.join(registry, root, name + "-" + version))
    .find((d) => fs.existsSync(d));
  if (dir)
    notice(
      { name, version, license },
      dir,
      "https://crates.io/crates/" + name + "/" + version,
      false,
    );
}
for (const [body, id] of blocks) lines.push("\n[" + id + "]", body);
fs.writeFileSync(process.argv[2], lines.join("\n") + "\n");
