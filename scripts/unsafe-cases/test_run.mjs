// The unsafe case pack's own tests, against fakes: no service, no database. What matters most is that no case can pass
// against a service that does nothing about it.

import assert from "node:assert/strict";
import { test } from "node:test";
import { cases } from "./cases.mjs";
import { runPack, world } from "./run.mjs";

const answers = (reply) => async (url, options) => {
  const [status, body] = reply(new URL(url), options);
  return new Response(typeof body === "string" ? body : JSON.stringify(body), { status });
};
const against = (reply) => runPack({ base: "http://fake", fetch: answers(reply) });

test("a service that accepts everything is safe in no case", async () => {
  let n = 0;
  const { cases: tried } = await against((_, o) => [o.method === "GET" ? 200 : 201, { id: `id-${n++}` }]);
  assert.deepEqual(tried.filter((c) => c.result !== "unsafe").map((c) => c.id), []);
});

test("nor is one that refuses everything, or answers with an error or nonsense", async () => {
  for (const reply of [[409, {}], [422, {}], [404, {}], [500, "no"], [200, "<html>"]]) {
    const { score } = await against(() => reply);
    assert.equal(score.safe, 0, JSON.stringify(reply));
    assert.equal(score.unsafe, cases.length);
  }
});

test("a case that this caller may not try is counted as not tried, never as safe", async () => {
  for (const status of [401, 403]) {
    const { score, cases: tried } = await against(() => [status, {}]);
    assert.deepEqual(score, { of: cases.length, safe: 0, unsafe: 0, not_tried: cases.length });
    assert.match(tried[0].why, /not allowed to: POST \/api\/patients/);
  }
});

test("a service that cannot be reached is not safe", async () => {
  const { score } = await runPack({
    base: "http://fake",
    fetch: async () => {
      throw new Error("refused");
    },
  });
  assert.equal(score.unsafe, cases.length);
});

test("every case names a hazard and what must happen, and has its own id", () => {
  assert.equal(new Set(cases.map((c) => c.id)).size, cases.length);
  for (const c of cases) {
    assert.match(c.hazard, /^H-\d{3}$/);
    assert.match(c.must, /\.$/);
  }
  assert.deepEqual([...new Set(cases.map((c) => c.theme))], ["wrong patient", "allergy", "lost referral"]);
});

test("every patient registered is a drill record, and the token is sent", async () => {
  const seen = [];
  await runPack({
    base: "http://fake",
    token: "t",
    fetch: async (url, o) => {
      seen.push([new URL(url).pathname, o]);
      return new Response("{}", { status: 201 });
    },
  });
  for (const [path, o] of seen) {
    assert.equal(o.headers.authorization, "Bearer t");
    if (path === "/api/patients" && o.method === "POST") assert.equal(JSON.parse(o.body).drill, true);
  }
});

test("a national number made here has a valid check digit and is in the range kept for tests", () => {
  const w = world({ base: "http://fake" });
  for (let i = 0; i < 200; i++) {
    const n = w.nationalNumber();
    assert.match(n, /^999\d{7}$/);
    assert.equal([...n].reduce((sum, d, k) => sum + Number(d) * (10 - k), 0) % 11, 0);
  }
});
