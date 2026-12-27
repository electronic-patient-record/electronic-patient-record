import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, expectTypeOf, it, vi } from "vitest";
import { loadConsents, loadRelationships } from "../../src/lib/access";
import { loadLogPage } from "../../src/lib/access-log";
import { loadAggregates } from "../../src/lib/aggregates";
import { loadUnreviewed } from "../../src/lib/break-glass";
import { loadFeedHealth } from "../../src/lib/feed-health";
import { loadFeedRefusal, loadFeedRefusals } from "../../src/lib/feed-queue";
import {
  loadReferralQueue,
  loadReferralQueueEntry,
} from "../../src/lib/referral-queue";
import { loadWorklist } from "../../src/lib/referral-worklist";
import { loadTasks } from "../../src/lib/tasks";
import { loadAdjustments, loadOverdueReviews } from "../../src/lib/adjustments";
import { loadAllergies } from "../../src/lib/allergies";
import { loadAmendments } from "../../src/lib/amendments";
import { call, errorsIn, offersBreakGlass, part } from "../../src/lib/api";
import { loadAsked } from "../../src/lib/asking-now";
import {
  loadAssertions,
  loadDeath,
  loadWaitingReports,
} from "../../src/lib/death";
import { loadJudgements } from "../../src/lib/decision-ability";
import { loadDisclosures, loadDueDisclosures } from "../../src/lib/disclosures";
import { loadImplants } from "../../src/lib/implants";
import {
  readPatient,
  searchPatients,
  loadOwnRecords,
  CANDIDATES,
  comparePatients,
  registerPatient,
  savePatient,
} from "../../src/lib/patient";
import { loadReferrals } from "../../src/lib/referrals";
import { loadProblems } from "../../src/lib/problem-list";
import { RELATIVES } from "../../src/lib/relative-history";
import { list, maybe, object, text } from "../../src/lib/shape";
import { loadSpeakers } from "../../src/lib/speakers";
import { loadSuspicion } from "../../src/lib/suspicions";
import { loadRefusals } from "../../src/lib/treatment-refusals";
import { loadHistory, loadObservations } from "../../src/lib/vitals";
import { loadWatchList, loadOwnWatchList } from "../../src/lib/watch-list";
import { loadAssessments } from "../../src/lib/assessments";

// CQ-32: what a page takes an answer for is checked. Two ways to be wrong: a check that lets a garbled answer through
// (a blank, or an empty list that reads as "nothing here"), and one stricter than the service (a whole list lost). The
// second is held to the service's own document, `openapi.json`, which its tests hold to its real answers.

type Schema = {
  $ref?: string;
  allOf?: Schema[];
  oneOf?: Schema[];
  type?: string | string[];
  enum?: unknown[];
  const?: unknown;
  properties?: Record<string, Schema>;
  required?: string[];
  items?: Schema;
};
const document = JSON.parse(
  readFileSync(
    "../electronic-patient-record-service-with-rust/openapi.json",
    "utf8",
  ),
) as {
  paths: Record<
    string,
    {
      get: {
        responses: {
          "200": { content: { "application/json": { schema: Schema } } };
        };
      };
    }
  >;
  components: { schemas: Record<string, Schema> };
};

// The document says less than the service's types do here, so these are the forms of `death.rs`, `allergies.rs` and
// `amendment.rs`.
const NOTICES = [
  {},
  {
    a: [
      { notice: "pending" },
      { notice: "amended", version: 2 },
      { notice: "refused", ground: "other", disagreement: null },
      { notice: "a kind of notice from a newer service" },
    ],
  },
];
// The same schema is for sending a patient, so it requires nothing; what the service answers always has these
// (`Patient` in the matcher, where only `temporary_identity` and `death_date` are left out when there is nothing to say).
document.components.schemas.Patient!.required = [
  "id",
  "names",
  "birth_date",
  "sex",
  "identifiers",
  "addresses",
  "telecom",
];
document.components.schemas.Patient!.properties!.names!.items!.required = [
  "family",
  "given",
];

// The same for these: each is left out only by a sender, and the service always answers with it.
for (const [name, field] of [
  ["Speaker", "views"],
  ["Judgement", "help_given"],
  ["Asked", "leaving_against_advice"],
  ["ConsentRecord", "kind"],
  ["ConsentRecord", "provisions"],
] as const)
  document.components.schemas[name]!.required!.push(field);

document.components.schemas.ConsentRecord!.properties!.provisions!.items!.required =
  ["effect", "actors", "purposes", "resources", "labels"];

const FORMS: Record<string, unknown[]> = {
  "AmendmentView.request.state": [
    { state: "requested" },
    { state: "accepted", by: "x", reason: "x" },
    { state: "applied", version: 2 },
    { state: "denied", by: "x", ground: "other", reason: "x" },
    { state: "denied", by: "x", ground: "x", reason: "x", disagreement: null },
    { state: "withdrawn" },
  ],
  "AmendmentView.notice": [null, ...NOTICES[1]!.a!],
  "StoredReferral.last_event": [
    { event: "x" },
    { event: "x", missed: { code: "x", words: "x" } },
  ],
  "ObservationList.amendment_notices": NOTICES,
  DeathAnswer: [
    { answer: "not-known-to-have-died", holds_contact: false },
    ...["reported", "verified", "certified", "registered"].map((status) => ({
      answer: "asserted",
      status,
      confirmed: status !== "reported",
      occurred: null,
      dates_differ: false,
      holds_contact: true,
    })),
  ],
  DeathOccurred: [
    { kind: "known", at: "2026-12" },
    { kind: "not-known", reason: "x" },
  ],
  "AllergyList.summary": [
    { state: "not-recorded" },
    { state: "none-active", inactive: 1 },
    { state: "no-known", asserted_at: "x", asserted_by: "x" },
    {
      state: "active",
      items: [
        { substance: "x", criticality: null },
        { substance: "y", criticality: "high" },
      ],
    },
  ],
  "AllergyList.statement": [
    null,
    { version: 1, author: "x", recorded_at: "x", no_known_allergies: true },
  ],
  "AllergyList.amendment_notices": NOTICES,
};

/** Answers the document allows: the least, the most, and each value of each field with the most of the rest. */
function samples(schema: Schema, name = ""): unknown[] {
  if (FORMS[name]) return FORMS[name];
  if (schema.$ref) {
    const ref = schema.$ref.split("/").at(-1)!;
    return samples(document.components.schemas[ref]!, ref);
  }
  if (schema.allOf) {
    const whole: Schema = { properties: {}, required: [] };
    for (const part of [...schema.allOf, { ...schema, allOf: undefined }]) {
      const s = part.$ref
        ? document.components.schemas[part.$ref.split("/").at(-1)!]!
        : part;
      Object.assign(whole.properties!, s.properties);
      whole.required!.push(...(s.required ?? []));
    }
    return samples({ ...whole, type: "object" }, name);
  }
  if (schema.oneOf) return schema.oneOf.flatMap((s) => samples(s, name));
  if ("const" in schema) return [schema.const];
  if (schema.enum) return schema.enum;
  const types = [schema.type ?? "object"].flat();
  return types.flatMap((type): unknown[] => {
    switch (type) {
      case "null":
        return [null];
      case "string":
        return ["x"];
      case "integer":
      case "number":
        return [1];
      case "boolean":
        return [true, false];
      case "array":
        return [[], samples(schema.items!)];
      default: {
        const fields = Object.entries(schema.properties ?? {}).map(
          ([key, s]) => [key, samples(s, `${name}.${key}`)] as const,
        );
        const full = Object.fromEntries(fields.map(([k, v]) => [k, v[0]]));
        const least = Object.fromEntries(
          fields
            .filter(([k]) => schema.required?.includes(k))
            .map(([k, v]) => [k, v.includes(null) ? null : v[0]]),
        );
        return [
          full,
          least,
          ...fields.flatMap(([k, values]) =>
            values.map((v) => ({ ...full, [k]: v })),
          ),
        ];
      }
    }
  });
}

const okBody = (res: { status: number; body: unknown }) =>
  res.status === 200 ? res.body : null;

/** The lists that are not one patient's, or not on the record page, and how each is read. */
const LISTS: Record<string, () => Promise<{ status: number; body: unknown }>> =
  {
    "/api/patients/{id}/relationships": () => loadRelationships("p1"),
    "/api/patients/{id}/consents": () => loadConsents("p1"),
    "/api/me/patients": () => loadOwnRecords(false),
    "/api/me/patients/{id}/access-log": () => loadLogPage("p1", ""),
    "/api/aggregates": loadAggregates,
    "/api/break-glass/reviews": loadUnreviewed,
    "/api/death-reports": loadWaitingReports,
    "/api/disclosure-reviews": loadDueDisclosures,
    "/api/feed/health": loadFeedHealth,
    "/api/feed/refusals": loadFeedRefusals,
    "/api/feed/refusals/{id}": () => loadFeedRefusal("f1"),
    "/api/overdue-reviews": loadOverdueReviews,
    "/api/referral-queue": loadReferralQueue,
    "/api/referral-queue/{id}": () => loadReferralQueueEntry("q1"),
    "/api/referrals/worklist": loadWorklist,
    "/api/tasks": () => loadTasks("nurse"),
    "/api/watch-list": loadOwnWatchList,
  };

const resolved = (schema: Schema): Schema =>
  schema.$ref
    ? resolved(document.components.schemas[schema.$ref.split("/").at(-1)!]!)
    : schema;

const READS: Record<string, (id: string) => Promise<unknown>> = {
  allergies: async (id) => (await loadAllergies(id)).data,
  "treatment-refusals": async (id) => (await loadRefusals(id)).data,
  implants: async (id) => (await loadImplants(id)).data,
  assessments: async (id) => (await loadAssessments(id)).data,
  adjustments: async (id) => (await loadAdjustments(id)).adjustments,
  death: async (id) => (await loadDeath(id)).answer,
  observations: async (id) => (await loadObservations(id)).observations,
  "observations/{observation_id}/versions": async (id) =>
    (await loadHistory(id, "o1")).versions,
  "watch-list": async (id) => (await loadWatchList(id)).entries,
  referrals: async (id) => (await loadReferrals(id)).referrals,
  amendments: async (id) => (await loadAmendments(id)).amendments,
  speakers: async (id) => okBody(await loadSpeakers(id)),
  "decision-ability": async (id) => okBody(await loadJudgements(id)),
  disclosures: async (id) => okBody(await loadDisclosures(id)),
  "asking-now": async (id) => okBody(await loadAsked(id)),
  "death/assertions": async (id) => {
    const load = await loadAssertions(id);
    return load.status === 200 ? load.assertions : null;
  },
  problems: async (id) => okBody(await loadProblems(id)),
  "relative-history": async (id) => {
    const res = await call(
      "GET",
      `/api/patients/${id}/relative-history`,
      undefined,
      undefined,
      { shape: RELATIVES },
    );
    return res.status === 200 ? res.body : null;
  },
};

const answer = (body: unknown, status = 200) =>
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(body), { status })),
  );

afterEach(() => vi.unstubAllGlobals());

describe("what a clinical read must be (CQ-32)", () => {
  for (const [route, read] of Object.entries(READS)) {
    const schema =
      document.paths[`/api/patients/{id}/${route}`]!.get.responses["200"]
        .content["application/json"].schema;

    it(`${route}: takes every answer the service's document allows`, async () => {
      const all = samples(schema);
      expect(all.length).toBeGreaterThan(3);
      for (const body of all) {
        answer(body);
        expect(await read("p1"), JSON.stringify(body)).not.toBeNull();
      }
    });

    it(`${route}: a garbled answer is a failed look, never an empty one`, async () => {
      const first = samples(schema).find(
        (b) =>
          Object.values(b as object).some(
            (v) => Array.isArray(v) && v.length > 0,
          ) || route === "death",
      ) as Record<string, unknown>;
      const rows = Object.entries(first).find(([, v]) => Array.isArray(v));
      const bad: unknown[] = [
        null,
        [],
        {},
        "text",
        { error: "x" },
        ...(rows
          ? [
              { ...first, [rows[0]]: {} },
              { ...first, [rows[0]]: null },
              { ...first, [rows[0]]: [{}] },
              { ...first, [rows[0]]: [...(rows[1] as unknown[]), null] },
            ]
          : [
              { ...first, answer: "a new word" },
              { answer: "asserted", holds_contact: true },
            ]),
      ];
      for (const body of bad) {
        answer(body);
        expect(await read("p1"), JSON.stringify(body)).toBeNull();
      }
    });
  }

  const schemaOf = (path: string) =>
    document.paths[path]!.get.responses["200"].content["application/json"]
      .schema;

  it("a patient, and a page of a search: every answer the service's document allows, and no garbled one", async () => {
    const patients = samples(schemaOf("/api/patients/{id}"));
    expect(patients.length).toBeGreaterThan(20);
    for (const body of patients) {
      answer(body);
      expect(okBody(await readPatient("p1")), JSON.stringify(body)).toEqual(
        body,
      );
    }
    for (const body of samples(schemaOf("/api/patients"))) {
      answer(body);
      const page = await searchPatients("/api/patients?family=x");
      expect(okBody(page), JSON.stringify(body)).toEqual(body);
    }
    const whole = patients[0] as { patient: Record<string, unknown> };
    const garbled = [
      null,
      {},
      { ...whole, patient: null },
      { ...whole, patient: {} },
      { ...whole, version: "1" },
      { ...whole, replaces: {} },
      ...["names", "identifiers", "addresses", "telecom"].flatMap((k) =>
        [undefined, null, {}, [null], ["x"]].map((v) => ({
          ...whole,
          patient: { ...whole.patient, [k]: v },
        })),
      ),
      { ...whole, patient: { ...whole.patient, sex: "a new word" } },
      { ...whole, patient: { ...whole.patient, birth_date: 1980 } },
    ];
    for (const body of garbled) {
      answer(body);
      expect(await readPatient("p1"), JSON.stringify(body)).toEqual({
        status: 0,
        body: null,
      });
      answer({ results: [whole, body], limit: 50 });
      expect(
        (await searchPatients("/api/patients?family=x")).status,
        JSON.stringify(body),
      ).toBe(0);
    }
  });

  it("a vital sign whose flag the page does not know is not shown as one with no words", async () => {
    const reading = {
      id: "o1",
      patient_id: "p1",
      version: 1,
      author: "dr",
      recorded_at: "2026-12-18T09:00:00Z",
      site_zone: "UTC",
      code: "8867-4",
      value: 190,
      unit: "/min",
      effective_at: "2026-12-18T09:00:00Z",
      status: "final",
      flag: "critical-high",
    };
    answer({ observations: [reading], amendment_notices: {} });
    expect((await loadObservations("p1")).observations).toEqual([reading]);
    for (const change of [
      { flag: "panic" },
      { value: "190" },
      { status: "x" },
    ]) {
      answer({
        observations: [{ ...reading, ...change }],
        amendment_notices: {},
      });
      expect(await loadObservations("p1")).toMatchObject({
        status: 0,
        observations: null,
      });
    }
  });

  it("a suspicion on a referral: every answer the service's document allows, and no garbled one", async () => {
    const read = async () => (await loadSuspicion("p1", "r1")).history;
    const all = samples(
      schemaOf("/api/patients/{id}/referrals/{referral_id}/suspicion"),
    ) as Record<string, unknown>[];
    expect(all.length).toBeGreaterThan(5);
    for (const body of all) {
      answer(body);
      expect(await read(), JSON.stringify(body)).not.toBeNull();
    }
    const whole = all.find((b) => b.current && b.outcome)!;
    for (const change of [
      { current: {} },
      { current: "x" },
      { open: "yes" },
      { open: undefined },
      { outcome: { seq: 1, outcome: { kind: "a new word", detail: "x" } } },
      { pathways: {} },
      { pathways: [{}] },
    ]) {
      answer({ ...whole, ...change });
      expect(await read(), JSON.stringify(change)).toBeNull();
    }
  });

  for (const [path, read] of Object.entries(LISTS)) {
    it(`${path}: every answer the service's document allows, and no garbled one`, async () => {
      const all = samples(schemaOf(path)) as Record<string, unknown>[];
      expect(all.length).toBeGreaterThan(3);
      for (const body of all) {
        answer(body);
        expect(await read(), JSON.stringify(body)).toEqual({
          status: 200,
          body,
        });
      }
      const whole = all[0]!;
      const needed =
        resolved(schemaOf(path)).required?.filter((k) =>
          Array.isArray(whole[k]),
        ) ?? [];
      expect(needed.length, "a list to garble").toBeGreaterThan(0);
      const garbled: unknown[] = [null, [], {}, "text"];
      for (const k of needed)
        garbled.push(
          { ...whole, [k]: undefined },
          { ...whole, [k]: {} },
          { ...whole, [k]: [null] },
        );
      for (const body of garbled) {
        answer(body);
        expect(await read(), JSON.stringify(body)).toEqual({
          status: 0,
          body: null,
        });
      }
    });
  }

  it("a refusal in a state the page does not know is not left out in silence", async () => {
    const refusal = {
      id: "r1",
      from_merged_record: false,
      refusal: { treatment: "blood", state: "stands", identity: "certain" },
    };
    const body = { refusals: [refusal], summary: { state: "recorded" } };
    answer(body);
    expect((await loadRefusals("p1")).data).toEqual(body);
    answer({
      ...body,
      refusals: [
        { ...refusal, refusal: { ...refusal.refusal, state: "suspended" } },
      ],
    });
    expect(await loadRefusals("p1")).toMatchObject({ status: 0, data: null });
  });
});

it("keeps null and absence in the type of a checked optional value", () => {
  const optional = maybe(text);
  for (const value of [null, undefined, "known"] as unknown[]) {
    expect(optional(value)).toBe(true);
    if (optional(value)) {
      expectTypeOf(value).toEqualTypeOf<string | null | undefined>();
    }
  }
  expect(optional(false)).toBe(false);
});

describe("call with a shape", () => {
  it("keeps a missing allergy statement distinct from a declaration of no allergies", async () => {
    for (const statement of [null, undefined]) {
      answer({ allergies: [], statement, summary: { state: "not-recorded" } });
      const { data } = await loadAllergies("patient");
      expect(data?.statement).toBe(statement);
      expect(data?.summary.state).toBe("not-recorded");
    }
  });

  const shape = object<{ a: string; b?: string[] | null }>({
    a: text,
    b: maybe(list(text)),
  });
  it("a read that does not fit is as if no answer came; one that fits keeps what it did not expect", async () => {
    answer({ a: "x", b: null, c: 1 });
    expect(await call("GET", "/x", undefined, undefined, { shape })).toEqual({
      status: 200,
      body: { a: "x", b: null, c: 1 },
    });
    answer({ a: 1 });
    expect(await call("GET", "/x", undefined, undefined, { shape })).toEqual({
      status: 0,
      body: null,
    });
  });

  it("a write that does not fit keeps its status, because it may have been carried out", async () => {
    answer({ a: 1 }, 201);
    expect(await call("POST", "/x", {}, undefined, { shape })).toEqual({
      status: 201,
      body: null,
    });
  });

  it("a refusal is not checked, and its body is kept", async () => {
    answer({ break_glass_offer: true }, 403);
    const res = await call("GET", "/x", undefined, undefined, { shape });
    expect(res.status).toBe(403);
    expect(offersBreakGlass(res.body)).toBe(true);
  });
});

describe("the service's reasons", () => {
  it("are one text, or null when there are none to show", () => {
    expect(errorsIn({ errors: ["One.", "Two."] })).toBe("One. Two.");
    for (const none of [
      null,
      "x",
      [],
      {},
      { errors: [] },
      { errors: "x" },
      { errors: [1] },
    ])
      expect(errorsIn(none), JSON.stringify(none)).toBeNull();
    expect(offersBreakGlass({ break_glass_offer: "yes" })).toBe(false);
    expect(offersBreakGlass(null)).toBe(false);
  });
});

const MATCHED = {
  score: 0.91,
  decision: "review",
  fields: [
    { field: "family_name", similarity: 1, weight: 0.3, note: "" },
    { field: "given_name", similarity: null, weight: 0.2, note: "missing" },
  ],
  deterministic: null,
  conflicts: ["names sound alike"],
  conflict_codes: [{ code: "names_sound_alike" }],
  phonetic_match: true,
};

describe("the answer to a write (CQ-32)", () => {
  const patients = () => samples(document.components.schemas.Stored!);

  it("a save and a registration give back the patient the service stored", async () => {
    expect(patients().length).toBeGreaterThan(3);
    for (const body of patients()) {
      answer(body, 200);
      const saved = await savePatient("p1", {
        patient: {},
        expected_version: 1,
        reason: undefined,
      });
      expect(saved, JSON.stringify(body)).toEqual({ status: 200, body });
      answer(body, 201);
      const made = await registerPatient(
        { patient: {}, reason: undefined, override_reason: undefined },
        "k1",
      );
      expect(made, JSON.stringify(body)).toEqual({ status: 201, body });
    }
  });

  it("that is garbled keeps its status, since it may have been done, and has no body", async () => {
    for (const body of [null, {}, [], "x", { id: "p1" }]) {
      answer(body, 200);
      expect(
        await savePatient("p1", {
          patient: {},
          expected_version: 1,
          reason: undefined,
        }),
      ).toEqual({ status: 200, body: null });
      answer(body, 201);
      expect(
        await registerPatient(
          { patient: {}, reason: undefined, override_reason: undefined },
          "k1",
        ),
      ).toEqual({ status: 201, body: null });
    }
  });

  it("a comparison is the matcher's whole explanation, or nothing", async () => {
    answer(MATCHED);
    expect((await comparePatients({}, {})).body).toEqual(MATCHED);
    for (const wrong of [
      {},
      { ...MATCHED, decision: "certain" },
      { ...MATCHED, score: undefined },
      { ...MATCHED, conflicts: undefined },
      { ...MATCHED, fields: [{ field: "family_name" }] },
      { ...MATCHED, conflict_codes: [null] },
    ]) {
      answer(wrong);
      expect(
        (await comparePatients({}, {})).body,
        JSON.stringify(wrong),
      ).toBeNull();
    }
  });

  it("the possible duplicates are all readable, or the refusal has none to show", () => {
    const existing = patients()[0];
    const good = [{ ...MATCHED, existing }, { restricted: true }];
    expect(part({ candidates: good }, "candidates", CANDIDATES)).toEqual(good);
    for (const bad of [
      { restricted: false },
      { ...MATCHED },
      { ...MATCHED, existing: { id: "p2" } },
      { existing },
      null,
    ])
      expect(
        part({ candidates: [...good, bad] }, "candidates", CANDIDATES),
        JSON.stringify(bad),
      ).toBeNull();
    expect(part({}, "candidates", CANDIDATES)).toBeNull();
  });
});

// Every answer is checked: a call that names its answer's type (`call<T>`) with no shape, or a cast of a body, believes
// whatever arrives. Give `call` a shape, or take a refusal's parts with `part`.
describe("a call that believes its answer", () => {
  it("is nowhere in the source", () => {
    const found: Record<string, number> = {};
    const walk = (dir: string): void => {
      for (const name of readdirSync(dir)) {
        const path = join(dir, name);
        if (statSync(path).isDirectory()) walk(path);
        else if (/\.(svelte|ts)$/.test(name) && !path.endsWith("lib/api.ts")) {
          const code = readFileSync(path, "utf8");
          const n =
            (code.match(/\b(call|sendBytes)\s*</g) ?? []).length +
            (code.match(/\.body as\b/g) ?? []).length;
          if (n > 0) found[path] = n;
        }
      }
    };
    walk("src");
    expect(found).toEqual({});
  });
});
