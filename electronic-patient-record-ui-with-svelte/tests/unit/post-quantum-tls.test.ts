// @vitest-environment node
// PQ-3: the UI server's outbound TLS (the API, the identity provider, Redis) is Node's. Node's default offers the
// hybrid post-quantum key exchange; this fails if the Node in use does not, or if the source starts naming groups.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { connect, createServer } from "node:tls";

const dir = mkdtempSync(join(tmpdir(), "epr-pq-"));
let key = Buffer.alloc(0);
let cert = Buffer.alloc(0);

beforeAll(() => {
  execFileSync(
    "openssl",
    [
      ...["req", "-x509", "-newkey", "ec", "-pkeyopt"],
      ...["ec_paramgen_curve:P-256", "-nodes", "-days", "2"],
      ...["-keyout", "key.pem", "-out", "cert.pem", "-subj", "/CN=localhost"],
      ...["-addext", "subjectAltName=IP:127.0.0.1"],
    ],
    { cwd: dir, stdio: "pipe" },
  );
  key = readFileSync(join(dir, "key.pem"));
  cert = readFileSync(join(dir, "cert.pem"));
});

afterAll(() => rmSync(dir, { recursive: true, force: true }));

/** Whether a client offering `clientGroups` (Node's default when absent) reaches a server that allows only `only`. */
async function reaches(only: string, clientGroups?: string): Promise<boolean> {
  const server = createServer(
    { key, cert, ecdhCurve: only, minVersion: "TLSv1.3" },
    (socket) => socket.end(),
  );
  server.on("tlsClientError", () => {});
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const { port } = server.address() as AddressInfo;
  const connected = await new Promise<boolean>((done) => {
    const socket = connect(
      {
        port,
        host: "127.0.0.1",
        ca: cert,
        ...(clientGroups ? { ecdhCurve: clientGroups } : {}),
      },
      () => {
        socket.end();
        done(true);
      },
    );
    socket.on("error", () => done(false));
  });
  await new Promise<void>((done) => server.close(() => done()));
  return connected;
}

function sources(at: string): string[] {
  return readdirSync(at, { withFileTypes: true }).flatMap((entry) => {
    const path = join(at, entry.name);
    if (entry.isDirectory()) return sources(path);
    return /\.(ts|js|mjs|svelte)$/.test(entry.name) ? [path] : [];
  });
}

describe("post-quantum key exchange", () => {
  it("is offered by this Node's default to a server that accepts nothing else", async () => {
    expect(await reaches("X25519MLKEM768")).toBe(true);
  });

  it("the check can fail: a client held to a classical group is refused", async () => {
    expect(await reaches("X25519MLKEM768", "X25519")).toBe(false);
  });

  it("no source names TLS groups, which would drop the default", () => {
    const named = sources("src")
      .concat("container-server.mjs")
      .filter((path) =>
        /ecdhCurve|DEFAULT_ECDH_CURVE|--tls-keylog|tls-max-v1\.2/.test(
          readFileSync(path, "utf8"),
        ),
      );
    expect(named).toEqual([]);
  });
});
