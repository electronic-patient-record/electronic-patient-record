// @vitest-environment node
import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { expect, it } from "vitest";

function fixture() {
  const cwd = mkdtempSync(resolve(realpathSync(tmpdir()), "epr-coverage-"));
  const report: Record<string, unknown> = {};
  const file = (name: string) => resolve(cwd, "src", name);
  const run = () => {
    writeFileSync(
      resolve(cwd, "coverage/coverage-summary.json"),
      JSON.stringify(report),
    );
    return execFileSync(process.execPath, [resolve("coverage-summary.mjs")], {
      cwd,
      encoding: "utf8",
      stdio: "pipe",
    });
  };
  for (const dir of ["src/lib", "src/routes", "coverage"])
    mkdirSync(resolve(cwd, dir), { recursive: true });
  writeFileSync(file("app.d.ts"), "declare const label: string;");
  function row(covered: number, total: number) {
    const metric = { covered, total };
    return {
      lines: metric,
      statements: metric,
      branches: metric,
      functions: metric,
    };
  }
  for (const [name, hits] of [
    ["lib/foo.ts", 2],
    ["lib/Foo.svelte", 1],
    ["routes/+page.svelte", 0],
    ["hooks.server.ts", 1],
    ["routes/+server.ts", 0],
    ["env.ts", 1],
    ["routes/+layout.ts", 1],
  ] as const) {
    writeFileSync(file(name), "");
    report[file(name)] = row(hits, 2);
  }
  report.total = row(6, 14);
  return {
    file,
    run,
    report,
    row,
    clean: () => rmSync(cwd, { recursive: true, force: true }),
  };
}

it("includes all production sources and keeps the library, components and routes separate", () => {
  const { run, file, clean } = fixture();
  try {
    const output = run();
    expect(output).toMatch(/Library TypeScript .*\n +lines 100.00%/);
    expect(output).toMatch(
      /Application TypeScript \(4 files\)\n +lines 37.50%/,
    );
    expect(output).toMatch(/Svelte components .*\n +lines 50.00%/);
    expect(output).toMatch(/Svelte routes .*\n +lines 0.00%/);
    expect(output).toMatch(
      /All production sources \(7 files\)\n +lines 42.86% \(6\/14\)/,
    );
    expect(
      output.split("\n").filter((line) => line.startsWith("Uncovered lines:")),
    ).toEqual([
      "Uncovered lines: 2 src/routes/+page.svelte",
      "Uncovered lines: 2 src/routes/+server.ts",
      "Uncovered lines: 1 src/env.ts",
      "Uncovered lines: 1 src/hooks.server.ts",
      "Uncovered lines: 1 src/lib/Foo.svelte",
    ]);
    writeFileSync(file("lib/Missing.svelte"), "");
    expect(run).toThrow(/Missing coverage for .*Missing\.svelte/);
    rmSync(file("lib/Missing.svelte"));
    writeFileSync(file("routes/untouched.ts"), "");
    expect(run).toThrow(/Missing coverage for .*untouched\.ts/);
  } finally {
    clean();
  }
});

it("refuses duplicate paths, invalid per-file counts and inconsistent totals", () => {
  const { run, file, row, report, clean } = fixture();
  try {
    const extra = file("lib") + "/../lib/foo.ts";
    report[extra] = row(0, 2);
    expect(run).toThrow(/Unexpected coverage/);
    delete report[extra];
    const name = file("hooks.server.ts");
    for (const hits of [-1, 1.5, 3]) {
      report[name] = row(hits, 2);
      expect(run).toThrow(/Invalid lines.*hooks.server/);
    }
    report[name] = row(1, 2);
    report.total = row(7, 14);
    expect(run).toThrow(/Inconsistent lines/);
  } finally {
    clean();
  }
});
