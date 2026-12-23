// The container's entry point: adapter-node's handler behind a plain HTTP listener.
//
// adapter-node (6, with SvelteKit 3) works out the page's origin from the request headers and
// assumes `https` unless the protocol header says otherwise. Over plain HTTP (a local stack, the
// demonstration) a form post's `Origin: http://…` then never matches `https://…` and SvelteKit refuses
// it as cross-site (403). So the protocol is read from `x-forwarded-proto` (set PROTOCOL_HEADER), and this file writes that
// header itself: `UI_PROTOCOL` (`http` when unset), whatever the request said, because anybody can send the header.
// Behind a TLS-terminating proxy that sets it, say so with `EPR_TRUST_FORWARDED_PROTO=true`.
//
// It also stops when it is told to: as a container's first process, node ignores `SIGTERM` unless something handles it, so a
// stop waited out its grace period and then cut off whatever was being answered (AD-34).
import http from "node:http";
import { handler } from "./build/handler.js";

const host = process.env.HOST ?? "0.0.0.0";
const port = Number(process.env.PORT ?? 3000);
const fallback = (process.env.UI_PROTOCOL ?? "http").toLowerCase();
const trustForwarded = ["1", "true"].includes(
  (process.env.EPR_TRUST_FORWARDED_PROTO ?? "").trim().toLowerCase(),
);

// How long a request that is being answered is given after a stop. Less than the 10 seconds Podman waits before it kills.
const GRACE_MS = 8000;

const server = http
  .createServer((req, res) => {
    // Only trust an incoming x-forwarded-proto header when EPR_TRUST_FORWARDED_PROTO explicitly allows it;
    // otherwise overwrite with fallback so a direct client cannot spoof https to adapter-node or security-headers.
    if (!trustForwarded || !req.headers["x-forwarded-proto"])
      req.headers["x-forwarded-proto"] = fallback;
    handler(req, res, () => {
      res.statusCode = 404;
      res.end();
    });
  })
  .listen(port, host, () => console.log(`Listening on http://${host}:${port}`));

for (const signal of ["SIGTERM", "SIGINT"])
  process.once(signal, () => {
    // No new connection is taken, ones with nothing in them are closed, and the others end with their answer.
    server.close(() => process.exit(0));
    server.closeIdleConnections();
    setTimeout(() => process.exit(1), GRACE_MS).unref();
  });
