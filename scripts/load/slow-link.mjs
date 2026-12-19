// A slow network between a client and the service (QA-6, spec/performance-testing.md): a TCP relay that holds each
// direction to a rate and delays it. No dependencies, no privileges and no change to the machine's own network.
//
//   node scripts/load/slow-link.mjs --to 127.0.0.1:1241 [--listen 127.0.0.1:0] [--rtt-ms 300] [--down-kbps 1600] [--up-kbps 768]
//
// It prints `listening 127.0.0.1:<port>` when ready and runs until it is stopped. Down is from the service to the client.
// All connections share the one link, as the people in one clinic do. Not modelled: lost packets, jitter, TCP's slow
// start, and TLS's extra round trips.

import net from "node:net";
import { fileURLToPath } from "node:url";

/** One direction of the link: when the last bit of `bytes` sent now arrives, after what is already queued. */
export function direction({ kbps, delayMs }) {
  let freeAt = 0;
  return (bytes, now) => {
    const start = Math.max(now, freeAt);
    freeAt = start + (bytes * 8) / kbps; // kilobits a second is bits a millisecond
    return freeAt + delayMs;
  };
}

/** Past this much waiting on one connection, the sender is told to wait. */
const HIGH_WATER = 256 * 1024;

function relay(from, to, send, openAt) {
  const queue = [];
  let waiting = 0;
  let timer = null;
  const deliver = () => {
    timer = null;
    while (queue.length && queue[0].at <= performance.now()) {
      const { chunk } = queue.shift();
      if (chunk === null) to.end();
      else {
        waiting -= chunk.length;
        to.write(chunk);
      }
    }
    if (from.isPaused() && waiting < HIGH_WATER) from.resume();
    if (queue.length) timer = setTimeout(deliver, Math.max(0, Math.ceil(queue[0].at - performance.now())));
  };
  const push = (chunk) => {
    queue.push({ chunk, at: send(chunk?.length ?? 0, Math.max(performance.now(), openAt)) });
    timer ??= setTimeout(deliver, Math.max(0, Math.ceil(queue[0].at - performance.now())));
  };
  from.on("data", (chunk) => {
    waiting += chunk.length;
    push(chunk);
    if (waiting >= HIGH_WATER) from.pause();
  });
  from.on("end", () => push(null));
  from.on("close", () => {
    if (from.errored) to.destroy();
  });
  to.on("close", () => clearTimeout(timer));
}

/** Start a link to `to` ({ host, port }); resolves to the listening server. */
export function slowLink({ to, listen = { host: "127.0.0.1", port: 0 }, rttMs = 300, downKbps = 1600, upKbps = 768 }) {
  const up = direction({ kbps: upKbps, delayMs: rttMs / 2 });
  const down = direction({ kbps: downKbps, delayMs: rttMs / 2 });
  const server = net.createServer({ allowHalfOpen: true, noDelay: true }, (client) => {
    const service = net.connect({ ...to, allowHalfOpen: true, noDelay: true });
    // Opening a TCP connection takes one round trip before the first byte can be sent.
    const openAt = performance.now() + rttMs;
    client.on("error", () => service.destroy());
    service.on("error", () => client.destroy());
    relay(client, service, up, openAt);
    relay(service, client, down, 0);
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(listen.port, listen.host, () => resolve(server));
  });
}

export function parse(argv) {
  const o = {};
  const address = (v) => {
    const m = /^([^:]+):(\d+)$/.exec(v ?? "");
    if (!m) throw new Error("an address is host:port");
    return { host: m[1], port: Number(m[2]) };
  };
  const positive = (name, v) => {
    const n = Number(v);
    if (!Number.isFinite(n) || n <= 0) throw new Error(`${name} needs a number above 0`);
    return n;
  };
  for (let i = 0; i < argv.length; i += 2) {
    const [name, v] = [argv[i], argv[i + 1]];
    switch (name) {
      case "--to": o.to = address(v); break;
      case "--listen": o.listen = address(v); break;
      case "--rtt-ms": o.rttMs = positive(name, v); break;
      case "--down-kbps": o.downKbps = positive(name, v); break;
      case "--up-kbps": o.upKbps = positive(name, v); break;
      default: throw new Error(`unknown option ${name}`);
    }
  }
  if (!o.to) throw new Error("--to host:port is needed");
  return o;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const server = await slowLink(parse(process.argv.slice(2)));
    const { address, port } = server.address();
    console.log(`listening ${address}:${port}`);
  } catch (e) {
    console.error(`slow-link: ${e.message}`);
    process.exitCode = 2;
  }
}
