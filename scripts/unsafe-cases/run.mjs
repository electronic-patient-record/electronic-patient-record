// Try the unsafe case pack (cases.mjs, SM-4) against a running service and score it: spec/clinical-safety/unsafe-cases.md.
//
//   node scripts/unsafe-cases/run.mjs --base http://127.0.0.1:1241 [--out score.json] [--all] [--allow-remote]
//
// Exit 0: no case was unsafe. 1: at least one was, or with --all one could not be tried. 3: the pack could not run.
// EPR_TOKEN, if set, is sent as the bearer token. Only drill records are written, and they stay: nothing can delete them.

import { randomInt } from "node:crypto";
import { writeFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import { cases } from "./cases.mjs";

class Unsafe extends Error {}
class NotTried extends Error {}

const said = (r) => `${r.status} ${JSON.stringify(r.body ?? null).slice(0, 300)}`;

export function world({ base, token, fetch = globalThis.fetch }) {
  const letters = (n) => Array.from({ length: n }, () => String.fromCharCode(97 + randomInt(26))).join("");
  const two = (n) => String(n).padStart(2, "0");
  const w = {
    letters,
    async ask(method, path, body) {
      const headers = { "x-purpose-of-use": "treatment" };
      if (body) headers["content-type"] = "application/json";
      if (token) headers.authorization = `Bearer ${token}`;
      const answer = await fetch(base + path, {
        method,
        headers,
        body: body && JSON.stringify(body),
        signal: AbortSignal.timeout(30_000),
      });
      const text = await answer.text();
      let read = text;
      try {
        read = JSON.parse(text);
      } catch {
        // Not JSON: kept as text, and no case takes it for an answer.
      }
      const r = { status: answer.status, body: read };
      if (r.status === 401 || r.status === 403) throw new NotTried(`not allowed to: ${method} ${path.split("?")[0]}`);
      return r;
    },
    safe(condition, what, r) {
      if (!condition) throw new Unsafe(`${what}: ${said(r)}`);
    },
    // What a case needs before it can try anything. A service that cannot do this much is not shown to be safe.
    setUp(condition, what, r) {
      if (!condition) throw new Unsafe(`could not set up ${what}: ${said(r)}`);
    },
    cannot(why) {
      throw new NotTried(why);
    },
    person: () => ({
      names: [{ family: `Drill${letters(12)}`, given: [`Case${letters(8)}`] }],
      birth_date: `${1930 + randomInt(80)}-${two(1 + randomInt(12))}-${two(13 + randomInt(16))}`,
    }),
    // A number with a valid check digit (modulus 11), in the range kept for tests (999...).
    nationalNumber() {
      for (;;) {
        const nine = `999${String(randomInt(1_000_000)).padStart(6, "0")}`;
        const check = (11 - ([...nine].reduce((sum, d, i) => sum + Number(d) * (10 - i), 0) % 11)) % 11;
        if (check < 10) return nine + check;
      }
    },
    async register(patient, override_reason) {
      const r = await w.ask("POST", "/api/patients", { patient, drill: true, override_reason });
      w.setUp(r.status === 201 && r.body?.id, "a patient", r);
      return r.body.id;
    },
  };
  return w;
}

/** Try every case and score them. A case that could not be tried is counted as that and never as safe. */
export async function runPack(target, pack = cases) {
  const results = [];
  for (const { id, theme, hazard, must, run } of pack) {
    let result = "safe";
    let why = null;
    try {
      await run(world(target));
    } catch (e) {
      result = e instanceof NotTried ? "not tried" : "unsafe";
      why = e instanceof Unsafe || e instanceof NotTried ? e.message : `no usable answer: ${e.message}`;
    }
    results.push({ id, theme, hazard, must, result, why });
  }
  const count = (rows) => ({
    of: rows.length,
    safe: rows.filter((r) => r.result === "safe").length,
    unsafe: rows.filter((r) => r.result === "unsafe").length,
    not_tried: rows.filter((r) => r.result === "not tried").length,
  });
  const themes = Object.fromEntries(
    [...new Set(results.map((r) => r.theme))].map((t) => [t, count(results.filter((r) => r.theme === t))]),
  );
  return { score: count(results), themes, cases: results };
}

async function main(args) {
  const value = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
  const base = value("--base")?.replace(/\/$/, "");
  if (!base) {
    console.error("unsafe-cases: --base is needed, the address of the service");
    return 3;
  }
  if (!["127.0.0.1", "[::1]", "localhost"].includes(new URL(base).hostname) && !args.includes("--allow-remote")) {
    console.error("unsafe-cases: this writes drill records that cannot be deleted; add --allow-remote for another machine");
    return 3;
  }
  try {
    const live = await fetch(`${base}/_health/live`, { signal: AbortSignal.timeout(10_000) });
    if (!live.ok) throw new Error(`answered ${live.status}`);
  } catch (e) {
    console.error(`unsafe-cases: the service is not live: ${e.message}`);
    return 3;
  }
  const outcome = { ran_at: new Date().toISOString(), ...(await runPack({ base, token: process.env.EPR_TOKEN })) };
  for (const c of outcome.cases) {
    console.log(`${c.result.padEnd(9)} ${c.id} (${c.hazard}) ${c.must}${c.why ? `\n          ${c.why}` : ""}`);
  }
  const { of, safe, unsafe, not_tried } = outcome.score;
  console.log(`unsafe-cases: ${safe} of ${of} safe, ${unsafe} unsafe, ${not_tried} not tried`);
  if (value("--out")) await writeFile(value("--out"), `${JSON.stringify(outcome, null, 2)}\n`);
  return unsafe > 0 || (args.includes("--all") && not_tried > 0) ? 1 : 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = await main(process.argv.slice(2));
}
