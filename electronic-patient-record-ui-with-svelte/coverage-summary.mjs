// Report separate denominators and catch silent exclusions when coverage tooling changes.
import { globSync, readFileSync } from "node:fs";
import { resolve, sep } from "node:path";

const report = JSON.parse(
  readFileSync("coverage/coverage-summary.json", "utf8"),
);
const components = globSync("src/**/*.svelte");
const routes = (file) => file.startsWith(["src", "routes", ""].join(sep));
for (const [group, files] of [
  ["Library TypeScript", globSync("src/lib/**/*.ts")],
  ["Svelte components", components.filter((file) => !routes(file))],
  ["Svelte routes", components.filter(routes)],
]) {
  if (!files.length) throw new Error(`No files found for ${group}`);
  const rows = files.map((file) => {
    const row = report[resolve(file)];
    if (!row) throw new Error(`Missing coverage for ${file}`);
    return row;
  });
  console.log(`${group} (${files.length} files)`);
  for (const metric of ["lines", "branches", "statements", "functions"]) {
    const covered = rows.reduce((n, row) => n + row[metric].covered, 0);
    const total = rows.reduce((n, row) => n + row[metric].total, 0);
    const share = total
      ? `${((covered * 100) / total).toFixed(2)}%`
      : "no measured items";
    console.log(`  ${metric} ${share} (${covered}/${total})`);
  }
}
