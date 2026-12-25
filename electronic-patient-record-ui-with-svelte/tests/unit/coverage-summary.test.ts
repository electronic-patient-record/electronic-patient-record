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

it("reports separate coverage for library, components and routes, including untouched screens", () => {
  const cwd = mkdtempSync(resolve(realpathSync(tmpdir()), "epr-coverage-"));
  const report: Record<string, unknown> = {};
  const run = () =>
    execFileSync(process.execPath, [resolve("coverage-summary.mjs")], {
      cwd,
      encoding: "utf8",
      stdio: "pipe",
    });
  try {
    for (const dir of ["src/lib", "src/routes", "coverage"])
      mkdirSync(resolve(cwd, dir), { recursive: true });
    for (const [index, name] of [
      "lib/foo.ts",
      "lib/Foo.svelte",
      "routes/+page.svelte",
    ].entries()) {
      const file = resolve(cwd, "src", name);
      writeFileSync(file, "");
      const metric = { covered: 2 - index, total: 2 };
      report[file] = {
        lines: metric,
        statements: metric,
        branches: metric,
        functions: metric,
      };
    }
    writeFileSync(
      resolve(cwd, "coverage/coverage-summary.json"),
      JSON.stringify(report),
    );
    const output = run();
    expect(output).toMatch(/Library TypeScript .*\n +lines 100.00%/);
    expect(output).toMatch(/Svelte components .*\n +lines 50.00%/);
    expect(output).toMatch(/Svelte routes .*\n +lines 0.00%/);
    writeFileSync(resolve(cwd, "src/lib/Missing.svelte"), "");
    expect(run).toThrow(/Missing coverage for .*Missing\.svelte/);
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
});
