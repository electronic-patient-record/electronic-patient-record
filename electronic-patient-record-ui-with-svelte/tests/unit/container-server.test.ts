import { spawn, type ChildProcess } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import http from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";

// The container's entry point as the container runs it, in its own process, with a stand-in for the built handler: it
// answers with the protocol it was told, and slowly when asked.
const HANDLER = `export const handler = (req, res) => {
  const answer = () => res.end(String(req.headers["x-forwarded-proto"]));
  if (req.url === "/slow") setTimeout(answer, 600); else answer();
};`;

let dir = "";
let running: ChildProcess | undefined;
afterEach(() => {
  running?.kill("SIGKILL");
  rmSync(dir, { recursive: true, force: true });
});

const freePort = () =>
  new Promise<number>((done) => {
    const s = http.createServer().listen(0, "127.0.0.1", () => {
      const { port } = s.address() as AddressInfo;
      s.close(() => done(port));
    });
  });

async function start(env: Record<string, string> = {}) {
  dir = mkdtempSync(join(tmpdir(), "epr-ui-server-"));
  mkdirSync(join(dir, "build"));
  writeFileSync(join(dir, "package.json"), '{"type":"module"}');
  writeFileSync(join(dir, "build/handler.js"), HANDLER);
  cpSync("container-server.mjs", join(dir, "container-server.mjs"));
  const port = await freePort();
  const child = spawn(process.execPath, ["container-server.mjs"], {
    cwd: dir,
    env: { PATH: process.env.PATH, HOST: "127.0.0.1", PORT: `${port}`, ...env },
  });
  running = child;
  await new Promise<void>((up, failed) => {
    child.stdout!.once("data", () => up());
    child.once("exit", () => failed(new Error("it did not start")));
  });
  const exited = new Promise<number | null>((done) =>
    child.once("exit", (code) => done(code)),
  );
  return { child, exited, url: `http://127.0.0.1:${port}` };
}

it("finishes the answer it is giving when it is told to stop, and then stops", async () => {
  const { child, exited, url } = await start();
  // A browser keeps its connection open; one with nothing in it must not hold the stop up.
  expect(await (await fetch(url)).text()).toBe("http");
  const slow = fetch(`${url}/slow`);
  await new Promise((r) => setTimeout(r, 200));
  const told = Date.now();
  child.kill("SIGTERM");
  expect(await (await slow).text()).toBe("http");
  expect(await exited).toBe(0);
  expect(Date.now() - told).toBeLessThan(5000);
});

it("believes a forwarded protocol only when it is told to", async () => {
  const asked = { headers: { "x-forwarded-proto": "https" } };
  const plain = await start();
  expect(await (await fetch(plain.url, asked)).text()).toBe("http");
  plain.child.kill("SIGKILL");
  await plain.exited;
  rmSync(dir, { recursive: true, force: true });
  const behind = await start({ EPR_TRUST_FORWARDED_PROTO: "true" });
  expect(await (await fetch(behind.url, asked)).text()).toBe("https");
});
