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

import { spawn } from "node:child_process";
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

// The Worker lists its checks (the check `list`, from the table in its
// checks.rs), one call a line: the stage, the binding, the object, the check
// and the query, separated by tabs. The stages, in the order they run.
const STAGES = ["arm", "check", "record", "write", "reopen"];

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

// Fails hard when `command --version` does not print `expected` within the
// deadline. The command runs in a process group of its own, so that a kill
// at the deadline reaches what it starts too (wrangler's launcher starts
// Node).
async function requireTool(command, args, expected, install) {
  const { child } = spawnTracked(command, args, { stdio: ["ignore", "pipe", "pipe"] });
  let output = "";
  child.stdout.on("data", (data) => { output += data; });
  child.stderr.on("data", (data) => { output += data; });
  // "close" comes once the process has exited and its output streams have
  // ended, so the whole output has been read; "exit" can come before.
  const closed = new Promise((resolve) => child.on("close", (code, signal) => resolve(code ?? signal)));
  const failed = new Promise((resolve) => child.on("error", (error) => resolve(error)));
  const outcome = await Promise.race([closed, failed, deadline(VERSION_DEADLINE_MS)]);
  if (outcome === "deadline") {
    try { process.kill(-child.pid, "SIGKILL"); } catch { /* already gone */ }
  }
  if (outcome !== 0 || !output.includes(expected)) {
    const seen = outcome instanceof Error ? outcome.message
      : outcome === "deadline" ? `no answer within ${VERSION_DEADLINE_MS} ms` : output.trim();
    throw new Error(`${command} ${expected} is needed: ${install} (${seen})`);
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

// Reads the check `name` (an armed object's record) on `object` of `binding`
// until its alarm() handler has run.
async function record(base, binding, object, name, query) {
  const started = Date.now();
  let last = "";
  while (Date.now() - started < ALARM_DEADLINE_MS) {
    const { status, text } = await get(base, `/${binding}/${object}/${name}${query}`);
    if (status === 200) {
      console.log(`   ok ${name} of ${object} (${Date.now() - started} ms after the checks): ${text}`);
      return;
    }
    last = text;
    if (text !== "not yet") break;
    await sleep(POLL_MS);
  }
  fail(`${name} of ${object}: ${last}${last === "not yet" ? ` after ${ALARM_DEADLINE_MS} ms` : ""}`);
}

// The Worker's list of calls, by stage. Fails hard when the list cannot be
// read, a line is not five fields, a stage is not one of STAGES, or a stage
// of STAGES has no calls listed: each stage's checks depend on the stages
// before it, so a stage the Worker leaves out would let the rest pass on
// nothing.
async function calls(base) {
  const { status, text } = await get(base, "/DELIVERY/list/list");
  if (status !== 200) throw new Error(`the Worker's list of checks (${status}): ${text}`);
  const byStage = new Map(STAGES.map((stage) => [stage, []]));
  for (const line of text.split("\n").filter((line) => line !== "")) {
    const fields = line.split("\t");
    if (fields.length !== 5 || !byStage.has(fields[0])) throw new Error(`the Worker listed ${JSON.stringify(line)}`);
    const [stage, binding, object, name, query] = fields;
    byStage.get(stage).push({ binding, object, name, query });
  }
  for (const [stage, listed] of byStage) {
    if (listed.length === 0) throw new Error(`the Worker listed no calls at the stage ${stage}`);
  }
  return byStage;
}

// The stages whose calls `each` has made, so that main can fail hard on a
// stage of STAGES it listed and did not run (TIDY.md, "2027-01-01, slice
// T26", item 6; W3 of reviews/T26/adversary.md).
const ran = new Set();

// Calls each of the calls listed at `stage` with `call`, and records the
// stage as run.
async function each(base, listed, stage, call) {
  for (const { binding, object, name, query } of listed.get(stage)) await call(base, binding, object, name, query);
  ran.add(stage);
}

// Fails hard unless every stage of STAGES was run.
function requireEveryStageRun() {
  const missed = STAGES.filter((stage) => !ran.has(stage));
  if (missed.length > 0) throw new Error(`the runner did not run the stage(s) ${missed.join(", ")}`);
}

async function main() {
  await requireTool("worker-build", ["--version"], WORKER_BUILD_VERSION,
    `cargo install --locked worker-build --version ${WORKER_BUILD_VERSION}`);
  if (!existsSync(wrangler)) throw new Error(`${wrangler} is missing: run npm ci`);
  await requireTool(wrangler, ["--version"], WRANGLER_VERSION, "run npm ci");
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
    let listed;
    console.log(`   wrangler dev answered after ${server.startedMs} ms`);
    try {
      started = Date.now();
      listed = await calls(server.base);
      await each(server.base, listed, "arm", check);
      await each(server.base, listed, "check", check);
      await each(server.base, listed, "record", record);
      await each(server.base, listed, "write", check);
      console.log(`   the checks took ${Date.now() - started} ms`);
    } finally {
      await stop(server);
    }
    // A new object instance on the same storage: workerd restarted on the
    // persisted directory, and the same object read back.
    server = await start(persist);
    try {
      await each(server.base, listed, "reopen", check);
    } finally {
      await stop(server);
    }
  } finally {
    rmSync(persist, { recursive: true, force: true });
  }
  requireEveryStageRun();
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
