// Tests scripts/load/slow-link.mjs (QA-6): node --test scripts/load/test_slow_link.mjs
import assert from "node:assert/strict";
import http from "node:http";
import { test } from "node:test";
import { direction, parse, slowLink } from "./slow-link.mjs";

/** A service that gives back what it was sent, or `size` bytes for /size. */
async function service() {
  const server = http.createServer((req, res) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      const size = Number(req.url.slice(1));
      res.end(size ? Buffer.alloc(size, "x") : Buffer.concat(chunks));
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return server;
}

async function linked(options, use) {
  const s = await service();
  const link = await slowLink({ to: { host: "127.0.0.1", port: s.address().port }, ...options });
  try {
    return await use(`http://127.0.0.1:${link.address().port}`);
  } finally {
    s.closeAllConnections();
    s.close();
    link.close();
  }
}

const timed = async (f) => {
  const t = performance.now();
  const value = await f();
  return { ms: performance.now() - t, value };
};

test("a direction queues what is sent behind what is already going, then delays it", () => {
  const send = direction({ kbps: 8, delayMs: 100 }); // 8 kbps is one byte a millisecond
  assert.equal(send(50, 0), 150);
  assert.equal(send(50, 0), 200, "behind the first");
  assert.equal(send(10, 1000), 1110, "an idle link starts at once");
});

test("a request waits for the round trips: two for a new connection, one for an open one", async () => {
  await linked({ rttMs: 200, downKbps: 1e6, upKbps: 1e6 }, async (base) => {
    const get = () => fetch(base, { method: "POST", body: "hello" }).then((r) => r.text());
    const first = await timed(get);
    const second = await timed(get);
    assert.equal(first.value, "hello");
    assert.equal(second.value, "hello");
    assert.ok(first.ms >= 395, `opening and asking took ${first.ms} ms`);
    assert.ok(second.ms >= 195, `asking took ${second.ms} ms`);
    assert.ok(second.ms < first.ms, "the open connection is used again");
  });
});

test("the rate holds each way, and what arrives is whole", async () => {
  await linked({ rttMs: 1, downKbps: 1600, upKbps: 800 }, async (base) => {
    // 100,000 bytes are 500 ms at 1600 kbps and 1,000 ms at 800.
    const down = await timed(() => fetch(`${base}/100000`).then((r) => r.text()));
    assert.equal(down.value.length, 100000);
    assert.ok(down.ms >= 495, `down took ${down.ms} ms`);
    const body = "abcdefghij".repeat(10000);
    const up = await timed(() => fetch(base, { method: "POST", body }).then((r) => r.text()));
    assert.equal(up.value, body);
    assert.ok(up.ms >= 1495, `up and back took ${up.ms} ms`);
  });
});

test("two connections share the one link", async () => {
  await linked({ rttMs: 1, downKbps: 1600, upKbps: 1e6 }, async (base) => {
    const both = await timed(() => Promise.all([1, 2].map(() => fetch(`${base}/50000`).then((r) => r.text()))));
    assert.ok(both.ms >= 495, `two of 50,000 bytes took ${both.ms} ms`);
  });
});

test("more than the high-water mark is passed on whole", async () => {
  await linked({ rttMs: 1, downKbps: 1e6, upKbps: 1e6 }, async (base) => {
    const text = await fetch(`${base}/2000000`).then((r) => r.text());
    assert.equal(text.length, 2000000);
  });
});

test("with no service behind it, a request fails and does not hang", async () => {
  const link = await slowLink({ to: { host: "127.0.0.1", port: 1 }, rttMs: 10 });
  await assert.rejects(fetch(`http://127.0.0.1:${link.address().port}`));
  link.close();
});

test("options are checked", () => {
  assert.deepEqual(parse(["--to", "h:1", "--rtt-ms", "150"]), { to: { host: "h", port: 1 }, rttMs: 150 });
  assert.throws(() => parse([]), /--to/);
  assert.throws(() => parse(["--to", "h:1", "--up-kbps", "0"]), /above 0/);
  assert.throws(() => parse(["--to", "h:1", "--speed", "1"]), /unknown option/);
});
