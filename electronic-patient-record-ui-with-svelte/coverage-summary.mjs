// Report separate denominators and catch silent exclusions when coverage tooling changes.
import { globSync, readFileSync } from "node:fs";
import { resolve, sep } from "node:path";

const report = JSON.parse(
  readFileSync("coverage/coverage-summary.json", "utf8"),
);
const typescript = globSync("src/**/*.ts").filter(
  (file) => !file.endsWith(".d.ts"),
);
const components = globSync("src/**/*.svelte");
const library = (file) => file.startsWith(["src", "lib", ""].join(sep));
const routes = (file) => file.startsWith(["src", "routes", ""].join(sep));
const sources = [...typescript, ...components];
const expected = new Set(sources.map((file) => resolve(file)));
const metrics = ["lines", "branches", "statements", "functions"];

for (const file of Object.keys(report)) {
  if (file !== "total" && !expected.has(file))
    throw new Error(`Unexpected coverage for ${file}`);
}
for (const file of sources) {
  const row = report[resolve(file)];
  if (!row) throw new Error(`Missing coverage for ${file}`);
  for (const metric of metrics) {
    const { covered, total } = row[metric] ?? {};
    if (
      !Number.isSafeInteger(covered) ||
      !Number.isSafeInteger(total) ||
      covered < 0 ||
      covered > total
    ) {
      throw new Error(`Invalid ${metric} coverage for ${file}`);
    }
  }
}

for (const [group, files] of [
  ["Library TypeScript", typescript.filter(library)],
  ["Application TypeScript", typescript.filter((file) => !library(file))],
  ["Svelte components", components.filter((file) => !routes(file))],
  ["Svelte routes", components.filter(routes)],
  ["All production sources", sources],
]) {
  if (!files.length) throw new Error(`No files found for ${group}`);
  const rows = files.map((file) => report[resolve(file)]);
  console.log(`${group} (${files.length} files)`);
  for (const metric of metrics) {
    const covered = rows.reduce((n, row) => n + row[metric].covered, 0);
    const total = rows.reduce((n, row) => n + row[metric].total, 0);
    if (
      files === sources &&
      (report.total?.[metric]?.covered !== covered ||
        report.total?.[metric]?.total !== total)
    ) {
      throw new Error(`Inconsistent ${metric} coverage total`);
    }
    const share = total
      ? `${((covered * 100) / total).toFixed(2)}%`
      : "no measured items";
    console.log(`  ${metric} ${share} (${covered}/${total})`);
  }
}

const gaps = sources
  .sort()
  .map((file) => {
    const { total, covered } = report[resolve(file)].lines;
    return { file, missed: total - covered };
  })
  .filter(({ missed }) => missed > 0);
for (const { file, missed } of gaps
  .sort((a, b) => b.missed - a.missed)
  .slice(0, 5)) {
  console.log(`Uncovered lines: ${missed} ${file.split(sep).join("/")}`);
}
