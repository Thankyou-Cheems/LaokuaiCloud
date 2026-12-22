// Deterministic snapshot comparison. Capacities count directed pairs.
const assert = require("node:assert/strict");
function mix(x) {
  x = (x ^ (x >>> 16)) >>> 0;
  x = Math.imul(x, 0x7feb352d);
  x ^= x >>> 15;
  x = Math.imul(x, 0x846ca68b);
  return (x ^ (x >>> 16)) >>> 0;
}
let seed = 271;
const rand = () => (seed = mix(seed + 1)) / 4294967296;
function optimum(rows, cap) {
  const slots = cap.flatMap((n, h) => Array(n).fill(h)),
    owner = slots.map(() => -1);
  function augment(i, seen) {
    for (let j = 0; j < slots.length; j++) {
      if (seen.has(j) || !rows[i].some((e) => e.h === slots[j])) continue;
      seen.add(j);
      if (owner[j] < 0 || augment(owner[j], seen)) {
        owner[j] = i;
        return true;
      }
    }
    return false;
  }
  return rows.reduce((sum, _, i) => sum + Number(augment(i, new Set())), 0);
}
function rank({ h, ms, id }, mode, load, cap) {
  const jitter = mix(id ^ Math.imul(h + 1, 65537)) % 47;
  if (mode === "nearest") return ms;
  if (mode === "stable") return jitter;
  return (
    ms + Math.floor((90 * load[h]) / cap[h]) + (mode === "load" ? 0 : jitter)
  );
}
function trial(rows, cap, mode) {
  const load = cap.map(() => 0),
    done = new Set(),
    tried = rows.map(() => new Set());
  let cost = 0,
    requests = 0;
  for (let round = 0; round < 3; round++) {
    const proposed = cap.map(() => []);
    rows.forEach((r, i) => {
      if (done.has(i)) return;
      let candidates = r.filter(
        (e) => !tried[i].has(e.h) && load[e.h] < cap[e.h],
      );
      if (mode === "two")
        candidates = candidates
          .sort((a, b) => mix(a.id ^ a.h) - mix(b.id ^ b.h))
          .slice(0, 2);
      candidates.sort(
        (a, b) => rank(a, mode, load, cap) - rank(b, mode, load, cap),
      );
      const pick = candidates[0];
      if (!pick) return;
      requests++;
      tried[i].add(pick.h);
      proposed[pick.h].push([i, pick.ms]);
    });
    proposed.forEach((offers, h) => {
      for (const [i, ms] of offers
        .sort((a, b) => rows[a[0]].length - rows[b[0]].length || a[1] - b[1])
        .slice(0, cap[h] - load[h])) {
        done.add(i);
        cost += ms;
        load[h]++;
      }
    });
  }
  assert(load.every((v, i) => v <= cap[i]));
  assert(requests <= rows.length * 3);
  return [
    done.size,
    cost,
    requests,
    Math.max(...load.map((v, i) => v / cap[i])),
  ];
}
const totals = Object.fromEntries(
  ["nearest", "load", "two", "stable", "hybrid"].map((k) => [k, [0, 0, 0, 0]]),
);
let offered = 0,
  best = 0;
for (let run = 0; run < 1200; run++) {
  const n = 7 + (run % 6),
    cap = Array.from({ length: n }, () => [1, 2, 4, 5][Math.floor(rand() * 4)]);
  const graph = cap.map(() => cap.map(() => Infinity));
  for (let i = 0; i < n; i++)
    for (let j = 0; j < i; j++)
      if (rand() < [0.3, 0.5, 0.7, 0.9][run % 4])
        graph[i][j] = graph[j][i] = Math.floor(8 + rand() * 70);
  const rows = [];
  for (let a = 0; a < n; a++)
    for (let b = 0; b < n; b++) {
      if (a === b || Number.isFinite(graph[a][b])) continue;
      rows.push(
        cap
          .map((_, h) => ({
            h,
            ms: graph[a][h] + graph[h][b],
            id: ((a + 10) << 8) | (b + 10),
          }))
          .filter((e) => e.ms <= 140),
      );
    }
  offered += rows.length;
  const optimal = optimum(rows, cap);
  best += optimal;
  for (const key in totals) {
    const r = trial(rows, cap, key);
    assert(r[0] <= optimal);
    r.forEach((x, i) => (totals[key][i] += x));
  }
}
console.log({ offered, best });
for (const [k, [ok, delay, requests, peak]] of Object.entries(totals)) {
  console.log(k, {
    assigned: ok,
    optimalPct: ((100 * ok) / best).toFixed(2),
    meanMs: (delay / ok).toFixed(2),
    requests,
    peakPct: ((100 * peak) / 1200).toFixed(2),
  });
}
