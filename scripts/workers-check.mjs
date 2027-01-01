#!/usr/bin/env node
// The workers stage of scripts/check (FACTORY.md, "What each stage
// enforces"; founder decision 114): builds the test Worker
// (crates/gotoes-durableobject/tests/worker) with worker-build, runs it in
// workerd under `wrangler dev` in local mode (Miniflare), calls each of its
// checks, and exits 1 when any fails, a tool is missing, or a wait passes its
// deadline. It never skips.
//
//   node scripts/workers-check.mjs
//
// The tools are the approved test-only ones, at pinned versions: wrangler
// from package.json and package-lock.json (`npm ci`), which carries
// Miniflare and workerd, and worker-build from
// `cargo install --locked worker-build --version 0.10.0`.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const worker = join(root, "crates/gotoes-durableobject/tests/worker");
const wrangler = join(root, "node_modules/.bin/wrangler");

// The worker-build version the stage runs with, pinned as FACTORY.md records.
const WORKER_BUILD_VERSION = "0.10.0";
// The wrangler version package.json pins, which `npm ci` installs.
const WRANGLER_VERSION = JSON.parse(readFileSync(join(root, "package.json"), "utf8")).devDependencies.wrangler;

// Deadlines, each with where its number came from (CLAUDE.md).
// A release build of the Worker for wasm32 into an empty target directory
// took 27 s on a 4-core container with the crates already downloaded (slice
// DO3), and DO2 measured 75.5 s for the adapter's first wasm build; ten
// minutes leaves room for the downloads and a slower CI runner.
const BUILD_DEADLINE_MS = 600_000;
// `wrangler dev` answered its first request 1 to 4 s after it was started
// (slice DO3); a minute leaves room for a loaded machine.
const START_DEADLINE_MS = 60_000;
// The slowest check, `live`, waits on two streams for 1 s each (POLL_DEADLINE
// in the Worker's checks/support.rs) and answered in about 2 s (slice DO3);
// thirty seconds leaves room for a loaded machine.
const REQUEST_DEADLINE_MS = 30_000;
// The alarm is set 1.5 s after `alarm-arm` (FIRES_AFTER in the Worker's
// checks/alarm.rs), and its handler had run 1.5 s after the arm (slice
// DO3); fifteen seconds leaves room for a loaded machine.
const ALARM_DEADLINE_MS = 15_000;
// `wrangler dev` and workerd stopped within a second of SIGTERM (slice
// DO3); after ten seconds the process group is killed.
const STOP_DEADLINE_MS = 10_000;
// A tool's `--version` answered in under a second (wrangler, the slowest,
// starts Node; slice DO3); thirty seconds leaves room for a loaded machine.
const VERSION_DEADLINE_MS = 30_000;
// How often a wait polls.
const POLL_MS = 200;

// The checks run on an object of their own, named after the check, of the
// class bound as `binding` (the Worker's wrangler.toml).
const CHECKS = [
  ["DELIVERY", "append"],
  ["DELIVERY", "duplicates"],
  ["DELIVERY", "erase"],
  ["DELIVERY", "snapshot"],
  ["DELIVERY", "queries"],
  ["DELIVERY", "filters"],
  ["DELIVERY", "live"],
  ["FORK", "seed"],
  ["DELIVERY", "size"],
  ["NEAR_CAP", "cap"],
  ["NEAR_CAP", "integers"],
  ["DELIVERY", "alarm-set"],
  ["DELIVERY", "alarm-own"],
  ["DELIVERY", "columns"],
  ["DELIVERY", "rollback"],
  ["DELIVERY", "retry"],
  ["DELIVERY", "rows"],
  ["DELIVERY", "clock"],
  ["DELIVERY", "system-clock"],
];

// The alarm checks: each object is armed, and its alarm() handler's record
// read once it has fired. `keep` stores an event expiring later too.
const ALARMS = [
  ["alarm-fire", ""],
  ["alarm-fire-keep", "?keep"],
];

let failures = 0;

// What a signal must stop or remove: the running wrangler or worker-build
// process groups, and the persisted storage.
const running = new Set();
let persistDir;

// On SIGTERM (the stage's `timeout`), SIGINT or SIGHUP: the children run in
// process groups of their own, which the signal does not reach, so they are
// killed here and the storage removed before the runner exits with 1.
for (const signal of ["SIGTERM", "SIGINT", "SIGHUP"]) {
  process.on(signal, () => {
    for (const child of running) {
      try { process.kill(-child.pid, "SIGKILL"); } catch { /* already gone */ }
    }
    if (persistDir) rmSync(persistDir, { recursive: true, force: true });
    console.error(`FAILED: stopped by ${signal}`);
    process.exit(1);
  });
}

// Spawns `command` in a process group of its own, tracked until it exits.
function spawnTracked(command, args, options) {
  const child = spawn(command, args, { ...options, detached: true });
  running.add(child);
  const exited = new Promise((resolve) => child.on("exit", (code, signal) => {
    running.delete(child);
    resolve(code ?? signal);
  }));
  return { child, exited };
}

// Resolves to "deadline" after `ms`, without keeping Node running for it.
function deadline(ms) {
  return sleep(ms, "deadline", { ref: false });
}

function fail(what) {
  console.error(`FAILED: ${what}`);
  failures += 1;
}

// Fails hard when `command --version` does not print `expected`.
function requireTool(command, args, expected, install) {
  const run = spawnSync(command, args, { encoding: "utf8", timeout: VERSION_DEADLINE_MS, killSignal: "SIGKILL" });
  const output = `${run.stdout ?? ""}${run.stderr ?? ""}`;
  if (run.error || run.status !== 0 || !output.includes(expected)) {
    throw new Error(`${command} ${expected} is needed: ${install} (${run.error?.message ?? output.trim()})`);
  }
}

// Runs `command` in `cwd` to its end, within `deadlineMs`.
async function run(command, args, cwd, deadlineMs) {
  const { child, exited } = spawnTracked(command, args, { cwd, stdio: "inherit" });
  const outcome = await Promise.race([exited, deadline(deadlineMs)]);
  if (outcome === "deadline") {
    process.kill(-child.pid, "SIGKILL");
    throw new Error(`${command} passed its deadline of ${deadlineMs} ms`);
  }
  if (outcome !== 0) throw new Error(`${command} ${args.join(" ")} exited with ${outcome}`);
}

// A port no process is listening on now.
function freePort() {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

// GET `path` of the Worker: its status and text, or the failure to reach it.
async function get(base, path) {
  try {
    const response = await fetch(`${base}${path}`, { signal: AbortSignal.timeout(REQUEST_DEADLINE_MS) });
    return { status: response.status, text: await response.text() };
  } catch (error) {
    return { status: 0, text: String(error) };
  }
}

// Starts `wrangler dev` in local mode on storage persisted to `persist`, and
// waits for it to answer.
async function start(persist) {
  const [port, inspector] = [await freePort(), await freePort()];
  const args = ["dev", "--local", "--ip", "127.0.0.1", "--port", String(port),
    "--inspector-port", String(inspector), "--persist-to", persist, "--log-level", "warn"];
  // No metrics, no banner, and no fetch of request.cf data from the network.
  const env = {
    ...process.env, CI: "1", WRANGLER_SEND_METRICS: "false", WRANGLER_HIDE_BANNER: "true",
    CLOUDFLARE_CF_FETCH_ENABLED: "false",
  };
  const { child, exited } = spawnTracked(wrangler, args, { cwd: worker, env, stdio: ["ignore", "inherit", "inherit"] });
  let done = false;
  exited.then(() => { done = true; });
  const base = `http://127.0.0.1:${port}`;
  const started = Date.now();
  while (Date.now() - started < START_DEADLINE_MS && !done) {
    const { status } = await get(base, "/DELIVERY/started/nothing");
    if (status === 200) return { base, child, exited, startedMs: Date.now() - started };
    await sleep(POLL_MS);
  }
  await stop({ child, exited });
  throw new Error(done ? "wrangler dev exited before it answered" : `wrangler dev did not answer within ${START_DEADLINE_MS} ms`);
}

// Stops `wrangler dev` and workerd, its child: SIGTERM to the process group,
// then SIGKILL after the deadline.
async function stop({ child, exited }) {
  try { process.kill(-child.pid, "SIGTERM"); } catch { return; }
  const outcome = await Promise.race([exited, deadline(STOP_DEADLINE_MS)]);
  if (outcome === "deadline") {
    try { process.kill(-child.pid, "SIGKILL"); } catch { /* already gone */ }
  }
}

// Calls the check `name` on the object `object` of `binding`, and reports it.
async function check(base, binding, object, name, query = "") {
  const started = Date.now();
  const { status, text } = await get(base, `/${binding}/${object}/${name}${query}`);
  if (status === 200) {
    console.log(`   ok ${name} (${Date.now() - started} ms): ${text}`);
  } else {
    fail(`${name} on ${binding}/${object} (${status}): ${text}`);
  }
}

// Reads the record of the armed object `object` until its handler has run.
async function alarmRecord(base, object) {
  const started = Date.now();
  let last = "";
  while (Date.now() - started < ALARM_DEADLINE_MS) {
    const { status, text } = await get(base, `/DELIVERY/${object}/alarm-record`);
    if (status === 200) {
      console.log(`   ok alarm-record of ${object} (${Date.now() - started} ms after the checks): ${text}`);
      return;
    }
    last = text;
    if (text !== "not yet") break;
    await sleep(POLL_MS);
  }
  fail(`alarm-record of ${object}: ${last}${last === "not yet" ? ` after ${ALARM_DEADLINE_MS} ms` : ""}`);
}

async function main() {
  requireTool("worker-build", ["--version"], WORKER_BUILD_VERSION,
    `cargo install --locked worker-build --version ${WORKER_BUILD_VERSION}`);
  if (!existsSync(wrangler)) throw new Error(`${wrangler} is missing: run npm ci`);
  requireTool(wrangler, ["--version"], WRANGLER_VERSION, "run npm ci");
  let started = Date.now();
  try {
    await run("worker-build", ["--release", "--no-opt"], worker, BUILD_DEADLINE_MS);
  } catch (error) {
    // worker-build downloads the wasm-bindgen CLI of Cargo.lock's
    // wasm-bindgen from its GitHub release when its cache lacks it
    // (FACTORY.md, "What each stage enforces"): a failed build names it.
    throw new Error(`${error.message}; on an empty cache worker-build downloads the wasm-bindgen CLI from github.com/wasm-bindgen/wasm-bindgen/releases, and its output above says whether that failed`);
  }
  console.log(`   built the test Worker in ${Date.now() - started} ms`);
  const persist = mkdtempSync(join(tmpdir(), "gotoes-workers-"));
  persistDir = persist;
  try {
    let server = await start(persist);
    console.log(`   wrangler dev answered after ${server.startedMs} ms`);
    try {
      started = Date.now();
      for (const [object, query] of ALARMS) await check(server.base, "DELIVERY", object, "alarm-arm", query);
      for (const [binding, name] of CHECKS) await check(server.base, binding, name, name);
      for (const [object] of ALARMS) await alarmRecord(server.base, object);
      await check(server.base, "FORK", "reopen", "reopen-write");
      console.log(`   the checks took ${Date.now() - started} ms`);
    } finally {
      await stop(server);
    }
    // A new object instance on the same storage: workerd restarted on the
    // persisted directory, and the same object read back.
    server = await start(persist);
    try {
      await check(server.base, "FORK", "reopen", "reopen-read", "?saved=122");
    } finally {
      await stop(server);
    }
  } finally {
    rmSync(persist, { recursive: true, force: true });
  }
}

try {
  await main();
} catch (error) {
  fail(error.message);
}
if (failures > 0) {
  console.error(`workers: ${failures} failure(s)`);
  process.exit(1);
}
console.log("workers: every check passed");
