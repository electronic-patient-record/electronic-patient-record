// @vitest-environment node
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// PQ-1: the UI's TLS and session encryption use Node 26 built-ins (`node:tls`, `node:crypto`, rows CR-10 and CR-11 of
// governance/crypto-inventory.csv). This reads only the UI's own `pnpm-lock.yaml` (no cross-project path) and fails
// if a third-party cryptographic package enters the lockfile unnoticed.

const CRYPTO_PATTERNS: RegExp[] = [
  /(?:^|\/|-)noble(?:\/|-|$)/i,
  /post-quantum/i,
  /crypto-js/i,
  /node-forge/i,
  /jsrsasign/i,
  /liboqs/i,
  /(?:^|\/|-)hpke(?:\/|-|$)/i,
  /(?:^|\/|-)jose(?:\/|-|$)/i,
  /jsonwebtoken/i,
  /paseto/i,
  /argon2/i,
  /bcrypt/i,
  /scrypt/i,
  /pbkdf2/i,
  /openssl/i,
  /ml-kem/i,
  /ml-dsa/i,
  /libcrux/i,
  /webcrypto/i,
];

function lockedPackages(lockYaml: string): string[] {
  const names = new Set<string>();
  let inPackages = false;
  for (const line of lockYaml.split(/\r?\n/)) {
    if (line === "packages:") {
      inPackages = true;
      continue;
    }
    if (inPackages && line.length > 0 && !line.startsWith(" ")) {
      break;
    }
    if (!inPackages) continue;
    const match = /^ {2}'?(@?[^'@:\s]+?)@[^':\s]+'?:\s*$/.exec(line);
    if (match?.[1]) names.add(match[1]);
  }
  return [...names].sort();
}

function cryptographicPackages(lockYaml: string): string[] {
  return lockedPackages(lockYaml).filter((name) =>
    CRYPTO_PATTERNS.some((pattern) => pattern.test(name)),
  );
}

describe("UI cryptography inventory (PQ-1)", () => {
  it("locks no third-party cryptographic package in pnpm-lock.yaml", () => {
    const lock = readFileSync(join(process.cwd(), "pnpm-lock.yaml"), "utf8");
    expect(lockedPackages(lock).length).toBeGreaterThan(0);
    expect(cryptographicPackages(lock)).toEqual([]);
  });

  it("catches planted cryptographic dependencies", () => {
    const sample = [
      "packages:",
      "  '@noble/post-quantum@0.7.0':",
      "    resolution: {integrity: sha512-x}",
      "  jose@6.2.0:",
      "    resolution: {integrity: sha512-y}",
      "  svelte@5.60.2:",
      "    resolution: {integrity: sha512-z}",
      "",
      "snapshots:",
    ].join("\n");
    expect(cryptographicPackages(sample)).toEqual([
      "@noble/post-quantum",
      "jose",
    ]);
  });
});
