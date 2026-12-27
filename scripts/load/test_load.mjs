// Tests for the load harness (spec/performance-testing.md): `node --test scripts/load/`.
// The statistics, both load shapes, budgets, the baseline comparison, the options, and whole runs against a fake
// service that answers well, answers badly, or is not there.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { createServer as createTcpServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { checkBudgets, closedLoop, compareRuns, openLoop, quantile, summarise } from "./lib.mjs";
import { combine, parse } from "./run.mjs";
import { adtMessage, CHART_PARTS, context, hl7Now, nationalNumber, newPatient, SCENARIOS, word } from "./scenarios.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

test("quantile is nearest-rank, and null for no data", () => {
  const xs = Array.from({ length: 100 }, (_, i) => i + 1);
  assert.equal(quantile(xs, 0.5), 50);
  assert.equal(quantile(xs, 0.95), 95);
  assert.equal(quantile(xs, 0.99), 99);
  assert.equal(quantile(xs, 1), 100);
  assert.equal(quantile([7], 0.5), 7);
  assert.equal(quantile([], 0.5), null);
});

test("summarise counts 4xx, 5xx and no answer as failures, and 2xx and 3xx as not", () => {
  const s = summarise({ latencies: [1, 2, 3, 4, 5], outcomes: [200, 201, 304, 422, "error"], elapsedSeconds: 1 });
  assert.equal(s.requests, 5);
  assert.equal(s.failures, 2);
  assert.equal(s.failure_rate, 0.4);
  assert.equal(s.per_second, 5);
  assert.deepEqual(s.statuses, { 200: 1, 201: 1, 304: 1, 422: 1, error: 1 });
  assert.equal(s.p50_ms, 3);
  assert.equal(s.max_ms, 5);
});

test("summarise of nothing is nulls, not zeros", () => {
  const s = summarise({ latencies: [], outcomes: [], elapsedSeconds: 0 });
  assert.equal(s.requests, 0);
  assert.equal(s.p95_ms, null);
  assert.equal(s.per_second, null);
  assert.equal(s.failure_rate, null);
});

test("a closed loop keeps the given number of requests in flight and leaves the warm-up out", async () => {
  let inFlight = 0;
  let most = 0;
  let calls = 0;
  const s = await closedLoop({
    concurrency: 4,
    seconds: 0.3,
    warmupSeconds: 0.1,
    op: async () => {
      calls += 1;
      inFlight += 1;
      most = Math.max(most, inFlight);
      await sleep(5);
      inFlight -= 1;
      return { status: 200 };
    },
  });
  assert.equal(most, 4);
  assert.ok(s.requests > 0 && s.requests < calls, `counted ${s.requests} of ${calls}`);
  assert.ok(s.p50_ms >= 4, `p50 ${s.p50_ms}`);
  assert.equal(s.failures, 0);
});

test("a thrown request is the outcome error, a failure", async () => {
  const s = await closedLoop({ concurrency: 1, seconds: 0.05, op: async () => { await sleep(1); throw new Error("reset"); } });
  assert.ok(s.requests > 0);
  assert.equal(s.failures, s.requests);
  assert.ok(s.statuses.error > 0);
});

test("an open loop charges a stall to every request it delayed (no coordinated omission)", async () => {
  // A service that answers one request at a time, 5 ms each, after a 200 ms stall. At 100 a second the requests
  // due during the stall queue behind it; their latency counts from when each was due, so the median shows the
  // queue. A closed loop would have sent fewer requests and reported only the one slow one.
  let busyUntil = 0;
  const s = await openLoop({
    rate: 100,
    seconds: 0.5,
    op: async () => {
      // One at a time, 5 ms each, after a 200 ms stall at the start.
      const now = performance.now();
      const start = Math.max(now, busyUntil || now + 200);
      busyUntil = start + 5;
      await sleep(busyUntil - now);
      return { status: 200 };
    },
  });
  assert.equal(s.requests, 50);
  assert.equal(s.target_per_second, 100);
  // Request i is due at 10i ms and answered at 205 + 5i ms, so it waited 205 - 5i: the median about 80 ms, where the
  // service's own time is 5.
  assert.ok(s.p50_ms > 50, `the queue behind the stall shows in the median: p50 ${s.p50_ms}`);
  assert.ok(s.max_ms >= 195, `the first request waited out the stall: max ${s.max_ms}`);
});

test("an open loop drops what is past its in-flight limit, and counts it as failed", async () => {
  const s = await openLoop({ rate: 200, seconds: 0.2, maxInFlight: 2, op: async () => { await sleep(100); return { status: 200 }; } });
  assert.ok(s.dropped > 0);
  assert.equal(s.failures, s.dropped);
});

test("budgets: latency and failures, failures only, and a scenario with none", () => {
  const steps = [
    { scenario: "search", concurrency: 8, p95_ms: 250, failure_rate: 0 },
    { scenario: "read", concurrency: 8, p95_ms: 9999, failure_rate: 0 },
    { scenario: "other", concurrency: 1, p95_ms: 1, failure_rate: 0 },
  ];
  const budgets = { search: { p95_ms: 200, max_failure_rate: 0 }, read: { max_failure_rate: 0 } };
  const full = checkBudgets(steps, budgets);
  assert.equal(full.passed, false);
  assert.deepEqual(full.checks.filter((c) => c.result === "FAIL").map((c) => `${c.scenario} ${c.measure}`), ["search p95_ms"]);
  assert.ok(full.checks.some((c) => c.scenario === "other" && c.result === "no budget"));
  assert.equal(checkBudgets(steps, budgets, { latency: false }).passed, true);
  assert.equal(checkBudgets([{ scenario: "read", concurrency: 1, failure_rate: 0.01 }], budgets).passed, false);
  assert.equal(checkBudgets([{ scenario: "read", concurrency: 1, failure_rate: null }], budgets).passed, false, "no requests is not a pass");
});

test("a baseline comparison flags a slower p95 or a lower rate past the tolerance, and lists what is new or gone", () => {
  const base = { steps: [
    { scenario: "read", concurrency: 8, p95_ms: 10, per_second: 1000 },
    { scenario: "search", concurrency: 8, p95_ms: 10, per_second: 1000 },
    { scenario: "gone", concurrency: 1, p95_ms: 1, per_second: 1 },
  ] };
  const now = { steps: [
    { scenario: "read", concurrency: 8, p95_ms: 11, per_second: 950 },
    { scenario: "search", concurrency: 8, p95_ms: 13, per_second: 1000 },
    { scenario: "new", concurrency: 1, p95_ms: 1, per_second: 1 },
  ] };
  const c = compareRuns(base, now, { tolerance: 0.15 });
  const by = Object.fromEntries(c.rows.map((r) => [r.step, r.result]));
  assert.deepEqual(by, { "read@8": "ok", "search@8": "REGRESSED", "new@1": "new", "gone@1": "missing" });
  assert.equal(c.regressed, true);
  assert.equal(compareRuns(base, base).regressed, false);
});

test("options: profiles, overrides and refusals", () => {
  assert.equal(parse([]).profile, "standard");
  assert.deepEqual(parse(["--profile", "stress"]).scenarios, ["mixed"]);
  const s = parse(["--profile", "smoke", "--seconds", "1", "--scenarios", "read,search", "--concurrency", "1,4"]);
  assert.equal(s.seconds, 1);
  assert.deepEqual(s.scenarios, ["read", "search"]);
  assert.deepEqual(s.concurrency, [1, 4]);
  assert.equal(s.latencyBudgets, false);
  assert.equal(parse(["--profile", "standard", "--no-latency-budgets"]).latencyBudgets, false);
  const low = parse(["--profile", "low-resource"]);
  assert.deepEqual([low.concurrency, low.latencyBudgets], [[1, 4], false], "a slow link cannot meet a budget in milliseconds");
  assert.ok(!parse([]).scenarios.includes("mixed"), "mixed is not in the default list: it repeats the others");
  // The HL7 scenarios run only with a listener to send to.
  assert.ok(!parse([]).scenarios.some((s) => s.startsWith("hl7-")), "no HL7 scenario without --mllp");
  const withFeed = parse(["--mllp", "127.0.0.1:2575"]);
  assert.deepEqual(withFeed.mllp, { host: "127.0.0.1", port: 2575 });
  assert.ok(withFeed.scenarios.includes("hl7-register") && withFeed.scenarios.includes("hl7-update"));
  for (const bad of [["--profile", "x"], ["--scenarios", "nope"], ["--seconds", "x"], ["--concurrency", "0"], ["--bogus"], ["--out"],
    ["--scenarios", "hl7-register"], ["--mllp", "nohost"], ["--mllp", "h:p"]]) {
    assert.throws(() => parse(bad), undefined, bad.join(" "));
  }
});

test("synthetic patients are distinct and look like no one", () => {
  const seen = new Set();
  for (let n = 0; n < 5000; n++) {
    const p = newPatient("t", n);
    const key = `${p.names[0].family}|${p.birth_date}`;
    assert.ok(!seen.has(key), key);
    seen.add(key);
    assert.match(p.birth_date, /^(19|20)\d\d-(0[1-9]|1[0-2])-(1[3-9]|2[0-8])$/);
    assert.ok(p.names[0].family.startsWith("Load"));
  }
  // No birth date has a day of 12 or less, so none reads as another with day and month swapped (HO-1).
  const dates = new Set([...Array(19200).keys()].map((n) => newPatient("t", n).birth_date));
  assert.equal(dates.size, 19200);
  for (const d of dates) {
    const [y, m, day] = d.split("-");
    assert.ok(!dates.has(`${y}-${day}-${m}`), d);
  }
  assert.equal(word(0), "a");
  assert.equal(word(26), "ba");
});

/** A fake service: every route answers 200 (a registration 201 with an id), except `fail` paths, which answer 500. */
function fakeService({ fail = () => false, registration = () => JSON.stringify({ id: crypto.randomUUID() }) } = {}) {
  const seen = [];
  const server = createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      seen.push(`${req.method} ${req.url.split("?")[0].replace(/[0-9a-f-]{36}/g, "{id}")}`);
      res.setHeader("content-type", "application/json");
      if (fail(req)) {
        res.statusCode = 500;
        return res.end("{}");
      }
      if (req.method === "POST" && req.url === "/api/patients") {
        res.statusCode = 201;
        return res.end(registration());
      }
      res.statusCode = req.method === "POST" ? 201 : 200;
      res.end("{}");
    });
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve({ server, seen, base: `http://127.0.0.1:${server.address().port}` })));
}

function run(base, args) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [join(here, "run.mjs"), ...args], { env: { ...process.env, BASE: base } });
    let out = "";
    child.stdout.on("data", (d) => (out += d));
    child.stderr.on("data", (d) => (out += d));
    child.on("close", (code) => resolve({ code, out }));
  });
}

const QUICK = ["--profile", "smoke", "--seconds", "0.2", "--warmup", "0", "--seed-patients", "2"];

test("a whole run against a service that answers well passes, writes its JSON, and covers every scenario", async () => {
  const { server, seen, base } = await fakeService();
  const out = join(mkdtempSync(join(tmpdir(), "epr-load-")), "run.json");
  try {
    const r = await run(base, [...QUICK, "--out", out]);
    assert.equal(r.code, 0, r.out);
    const result = JSON.parse(readFileSync(out, "utf8"));
    assert.equal(result.passed, true);
    assert.equal(result.seeded, 2);
    assert.match(result.statement, /Not a capacity claim/);
    assert.ok(result.host.cpus > 0);
    assert.equal(result.steps.length, 9);
    for (const part of CHART_PARTS) assert.ok(seen.includes(`GET /api/patients/{id}${part}`), `chart reads ${part || "the patient"}`);
    for (const route of ["POST /api/patients/compare", "GET /fhir/R4/Patient/{id}", "GET /fhir/R4/Patient", "POST /api/patients/{id}/observations"]) {
      assert.ok(seen.includes(route), route);
    }
  } finally {
    server.close();
  }
});

test("only registrations number new patients, and each has its own valid national number past the birth dates' cycle", async () => {
  // The nightly run of 2026-12-10: observations and allergies used up the one counter, so the HL7 registrations
  // reached numbers whose birth dates the register step had already given, and every one was refused.
  const sent = [];
  const ctx = context("http://x", { stamp: "s" });
  ctx.ids.push("p1");
  ctx.send = async (method, path, body) => {
    sent.push([path, body]);
    return { status: 201, text: "{}" };
  };
  for (let i = 0; i < 50; i++) await SCENARIOS["record-observation"].op(ctx);
  for (let i = 0; i < 50; i++) await SCENARIOS["record-allergy"].op(ctx);
  await SCENARIOS.register.op(ctx);
  const registered = sent.find(([path]) => path === "/api/patients")[1].patient;
  assert.deepEqual(registered, newPatient("s", 0), "the first registration is patient 0, whatever else ran");
  // Past 19,200 a birth date comes round again; the national numbers still differ, which the duplicate check reads
  // as a non-match. Every number passes modulus 11 and none repeats.
  assert.equal(newPatient("s", 5).birth_date, newPatient("s", 5 + 19200).birth_date);
  assert.notEqual(nationalNumber(5), nationalNumber(5 + 19200));
  const numbers = new Set();
  for (let n = 0; n < 60000; n++) {
    const v = nationalNumber(n);
    assert.match(v, /^\d{10}$/);
    const sum = v.slice(0, 9).split("").reduce((s, d, i) => s + Number(d) * (10 - i), 0);
    assert.equal((11 - (sum % 11)) % 11, Number(v[9]), v);
    numbers.add(v);
  }
  assert.equal(numbers.size, 60000);
  // The HL7 message carries it too, so a feed registration is told apart the same way.
  assert.match(adtMessage("s", "A28", 7, "M7", "C7"), new RegExp(`~${nationalNumber(7)}\\^\\^\\^NHS\\^NH\\|`));
});

test("hl7-update never has two messages in flight for one patient", async () => {
  const ctx = context("http://x", { stamp: "s", mllp: "127.0.0.1:1" });
  ctx.feed.mrns.push(["M1", 1], ["M2", 2], ["M3", 3]);
  const inFlight = new Set();
  let overlap = false;
  ctx.feed.idle.push(
    ...Array.from({ length: 8 }, () => {
      const send = async (message) => {
        const mrn = message.split("\r")[2].split("|")[3].split("^")[0];
        if (inFlight.has(mrn)) overlap = true;
        inFlight.add(mrn);
        await new Promise((r) => setTimeout(r, 2));
        inFlight.delete(mrn);
        return "MSH|^~\\&|EPR|HOSP|LOAD|CLINIC|x||ACK|1|P|2.5\rMSA|AA|1";
      };
      send.close = () => {};
      return send;
    }),
  );
  const workers = Array.from({ length: 3 }, async () => {
    for (let i = 0; i < 20; i++) await SCENARIOS["hl7-update"].op(ctx);
  });
  await Promise.all(workers);
  assert.equal(overlap, false);
});

test("an HL7 message names its patient, its time to the second, and the phone in PID-13", () => {
  assert.match(hl7Now(new Date("2026-11-17T10:05:09.123Z")), /^20261117100509$/);
  const m = adtMessage("s1", "A08", 3, "Ls1d", "C1", { phone: "01632960003", at: "20261117100000" });
  const [msh, evn, pid] = m.split("\r");
  assert.equal(msh.split("|")[8], "ADT^A08^ADT_A01");
  assert.equal(msh.split("|")[9], "C1");
  assert.equal(evn, "EVN|A08|20261117100000");
  const f = pid.split("|");
  assert.equal(f[3], `Ls1d^^^LOCAL~${nationalNumber(3)}^^^NHS^NH`);
  assert.equal(f[5], `${newPatient("s1", 3).names[0].family}^${newPatient("s1", 3).names[0].given[0]}`);
  assert.equal(f[7], newPatient("s1", 3).birth_date.replaceAll("-", ""));
  assert.equal(f[13], "01632960003");
  assert.equal(adtMessage("s1", "A28", 3, "M", "C").split("\r")[0].split("|")[8], "ADT^A28^ADT_A05");
});

/** A fake MLLP listener answering each framed message with an ACK whose MSA-1 is `code(message)`. */
function fakeListener(code = () => "AA") {
  const seen = [];
  const server = createTcpServer((socket) => {
    let buffer = Buffer.alloc(0);
    socket.on("data", (chunk) => {
      buffer = Buffer.concat([buffer, chunk]);
      let end;
      while ((end = buffer.indexOf(Buffer.from([0x1c, 0x0d]))) >= 0) {
        const message = buffer.subarray(buffer.indexOf(0x0b) + 1, end).toString("utf8");
        buffer = buffer.subarray(end + 2);
        seen.push(message.split("\r")[0].split("|")[8]);
        const ack = `MSH|^~\\&|EPR|HOSP|LOAD|CLINIC|20261117100000||ACK|A1|P|2.5\rMSA|${code(message)}|C1`;
        socket.write(Buffer.concat([Buffer.from([0x0b]), Buffer.from(ack), Buffer.from([0x1c, 0x0d])]));
      }
    });
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve({ server, seen, mllp: `127.0.0.1:${server.address().port}` })));
}

test("the HL7 scenarios send over MLLP: AA passes, any other answer is a failure", async () => {
  const { server, base } = await fakeService();
  const good = await fakeListener();
  const bad = await fakeListener((m) => (m.includes("ADT^A08") ? "AR" : "AA"));
  try {
    const r = await run(base, [...QUICK, "--mllp", good.mllp, "--scenarios", "hl7-register,hl7-update"]);
    assert.equal(r.code, 0, r.out);
    assert.ok(good.seen.includes("ADT^A28^ADT_A05") && good.seen.includes("ADT^A08^ADT_A01"), good.seen.join());
    const refused = await run(base, [...QUICK, "--mllp", bad.mllp, "--scenarios", "hl7-update"]);
    assert.equal(refused.code, 1, refused.out);
    assert.match(refused.out, /hl7-update\s+2\s+failure_rate/);
  } finally {
    server.close();
    good.server.close();
    bad.server.close();
  }
});

test("a run where one scenario fails exits 1 and names it", async () => {
  const { server, base } = await fakeService({ fail: (req) => req.url.startsWith("/api/patients?family=") });
  try {
    const r = await run(base, [...QUICK, "--scenarios", "read,search"]);
    assert.equal(r.code, 1, r.out);
    assert.match(r.out, /search\s+2\s+failure_rate/);
    assert.match(r.out, /FAILED/);
  } finally {
    server.close();
  }
});

test("a run against a regression baseline exits 1", async () => {
  const { server, base } = await fakeService();
  const dir = mkdtempSync(join(tmpdir(), "epr-load-"));
  try {
    const first = await run(base, [...QUICK, "--scenarios", "read", "--out", join(dir, "a.json")]);
    assert.equal(first.code, 0, first.out);
    // A baseline 1000 times faster than anything possible: this run is a regression against it.
    const a = JSON.parse(readFileSync(join(dir, "a.json"), "utf8"));
    a.steps[0].p95_ms /= 1000;
    a.steps[0].per_second *= 1000;
    const { writeFileSync } = await import("node:fs");
    writeFileSync(join(dir, "fast.json"), JSON.stringify(a));
    const r = await run(base, [...QUICK, "--scenarios", "read", "--baseline", join(dir, "fast.json")]);
    assert.equal(r.code, 1, r.out);
    assert.match(r.out, /REGRESSED/);
  } finally {
    server.close();
  }
});

test("a run with no service exits 3, and a bad option exits 2", async () => {
  const { server, base } = await fakeService();
  await new Promise((r) => server.close(r));
  const gone = await run(base, QUICK);
  assert.equal(gone.code, 3, gone.out);
  assert.match(gone.out, /could not be used/);
  const bad = await run(base, ["--profile", "nope"]);
  assert.equal(bad.code, 2, bad.out);
});

test("a refused seed is exit 3: numbers about refusals would mean nothing", async () => {
  const { server, base } = await fakeService({ fail: (req) => req.method === "POST" });
  try {
    const r = await run(base, QUICK);
    assert.equal(r.code, 3, r.out);
    assert.match(r.out, /seeding: registration answered 500/);
  } finally {
    server.close();
  }
});

test("failure budgets apply before display rounding, including across repeats", () => {
  function step(n, bad) {
    return summarise({ latencies: Array(n).fill(1), outcomes: Array(n).fill(200).fill(500, 0, bad), elapsedSeconds: 1 });
  }
  const budgets = { read: {}, mixed: { max_failure_rate: 0.01 } };
  for (const [scenario, sample, expected] of [
    ["read", step(201, 1), false],
    ["mixed", step(1000, 14), false],
    ["mixed", step(1000, 10), true],
    ["read", combine([step(15000, 0), step(15000, 1)]), false],
  ]) {
    assert.equal(sample.failure_rate, sample.failures / sample.requests);
    assert.equal(checkBudgets([{ scenario, ...sample }], budgets).passed, expected);
  }
});

test("non-progressing steps exit 2 before contacting the service", async () => {
  const { server, seen, base } = await fakeService();
  try {
    for (const args of [["--profile", "soak", "--window", "0"], ["--repeat", "0"]]) {
      const result = await run(base, args);
      assert.equal(result.code, 2, result.out);
    }
    assert.deepEqual(seen, []);
    for (const args of [["--repeat", "1.5"], ["--seed-patients", "0"], ["--rate", "0"], ["--seconds", "0"],
      ["--minutes", "0"], ["--rate", "1", "--window", "0.1"], ["--window", "1e-300", "--profile", "soak"]]) {
      assert.throws(() => parse(args), undefined, args.join(" "));
    }
    assert.equal(parse(["--warmup", "0"]).warmup, 0);
  } finally {
    server.close();
  }
});

test("a malformed registration after seeding counts as a contract failure", async () => {
  for (const invalid of ["{", "{}", '{"id":" "}']) {
    let count = 0;
    const {server, base} = await fakeService({ registration: () => ++count <= 2 ? JSON.stringify({id: crypto.randomUUID()}) : invalid });
    const out = join(mkdtempSync(join(tmpdir(), "epr-load-")), "run.json");
    try {
      const result = await run(base, [...QUICK, "--scenarios", "register", "--out", out]);
      assert.equal(result.code, 1, result.out);
      const {seeded, steps: [step]} = JSON.parse(readFileSync(out, "utf8"));
      assert.equal(seeded, 2);
      assert.ok(step.failures > 0);
      assert.equal(step.statuses["invalid-registration"], step.requests);
    } finally {
      server.close();
    }
  }
});

test("chart sections wait only for identity and never start on refusal", async () => {
  for (const status of [200, 403]) {
    const identity = Promise.withResolvers();
    const death = Promise.withResolvers();
    const seen = [];
    const result = SCENARIOS["chart-open"].op({ pick: () => "a", get(path) {
      const part = path.slice("/api/patients/a".length);
      seen.push(part);
      if (!part) return identity.promise;
      if (part === "/death") return death.promise;
      return { status: 200 };
    } });
    assert.deepEqual([...seen].sort(), ["", "/adjustments", "/death", "/treatment-refusals"]);
    identity.resolve({ status });
    await new Promise((resolve) => setImmediate(resolve));
    assert.equal(seen.includes("/allergies"), status === 200);
    assert.equal(seen.length, status === 200 ? CHART_PARTS.length : 4);
    death.resolve({status: 200});
    assert.equal((await result).status, status);
  }
});
