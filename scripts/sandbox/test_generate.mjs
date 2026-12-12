// Tests for the sandbox generator (QI-35): `node --test scripts/sandbox/test_generate.mjs`.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { generate, parse } from "./generate.mjs";
import { DATASET, NATIONAL_NUMBER_SYSTEM, parse as parseLoad, problems } from "./load.mjs";

const number = (p) => p.patient.identifiers.find((i) => i.system === NATIONAL_NUMBER_SYSTEM).value;

test("a generated dataset passes the loader's checks: Sandbox names, 999 numbers by modulus 11, past births", () => {
  const d = generate(2000, 3, "2026-12-12");
  assert.equal(d.patients.length, 2000);
  assert.deepEqual(problems(d, "2026-12-12"), []);
});

test("the same count and seed give the same dataset, and another seed another", () => {
  assert.deepEqual(generate(50, 9, "2026-12-12"), generate(50, 9, "2026-12-12"));
  assert.notDeepEqual(generate(50, 9, "2026-12-12").patients, generate(50, 10, "2026-12-12").patients);
});

test("its numbers do not meet the fixed dataset's, and no birth day is 12 or less", () => {
  const fixed = new Set(JSON.parse(readFileSync(DATASET, "utf8")).patients.map(number));
  const d = generate(500, 1, "2026-12-12");
  for (const p of d.patients) {
    assert.ok(!fixed.has(number(p)), number(p));
    assert.ok(Number(p.patient.birth_date.slice(8)) >= 13, p.patient.birth_date);
  }
});

test("every third has a temperature and every fourth an allergy, as in the fixed dataset", () => {
  const d = generate(12, 1, "2026-12-12");
  assert.deepEqual(d.patients.map((p) => p.observations.length), [2, 1, 1, 2, 1, 1, 2, 1, 1, 2, 1, 1]);
  assert.deepEqual(d.patients.map((p) => Boolean(p.allergies)), [true, false, false, false, true, false, false, false, true, false, false, false]);
});

test("a count outside 1 to 50000, or an unknown option, is refused", () => {
  assert.throws(() => generate(0));
  assert.throws(() => generate(50001));
  assert.throws(() => parse(["--colour", "red"]));
  assert.throws(() => parse(["--seed", "x"]));
  const r = spawnSync(process.execPath, ["scripts/sandbox/generate.mjs", "--count", "0"], { encoding: "utf8" });
  assert.equal(r.status, 2);
});

test("the loader reads another dataset with --dataset, and the fixed one by default", () => {
  assert.equal(parseLoad(["--yes-this-is-a-sandbox"]).dataset, DATASET);
  assert.equal(parseLoad(["--dataset", "x.json"]).dataset, "x.json");
});
