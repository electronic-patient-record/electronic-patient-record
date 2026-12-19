// @vitest-environment node
import { describe, it, expect } from "vitest";
import {
  isBackground,
  proxyTarget,
  purposeHeader,
  idempotencyKeyHeader,
  versionHeader,
} from "../../src/lib/proxy";

describe("proxyTarget", () => {
  it("forwards API paths", () => {
    expect(proxyTarget("http://x:1/", "api/patients/compare", "?a=1")).toBe(
      "http://x:1/api/patients/compare?a=1",
    );
  });
  it("refuses anything outside /api", () => {
    expect(proxyTarget("http://x", "fhir/R4/Patient", "")).toBeNull();
    expect(proxyTarget("http://x", "_health", "")).toBeNull();
    expect(proxyTarget("http://x", "", "")).toBeNull();
  });
  it("refuses traversal and odd segments", () => {
    for (const p of [
      "api/../_health/live",
      "api//x",
      "api/./x",
      "api/%2e%2e/x",
      "api\\x",
      "api/patients/123?foo=bar",
      "api/patients/123#frag",
      "api/patients/123 x",
      "api/patients/123\r\nx",
    ]) {
      expect(proxyTarget("http://x", p, "")).toBeNull();
    }
  });
});

describe("purposeHeader", () => {
  it("passes a known purpose of use and drops anything else", () => {
    expect(purposeHeader("patient-access")).toBe("patient-access");
    expect(purposeHeader("treatment")).toBe("treatment");
    for (const bad of [
      "",
      null,
      undefined,
      "Treatment",
      "treatment, research",
      "x\r\nHost: evil",
      "fun",
    ]) {
      expect(purposeHeader(bad)).toBeNull();
    }
  });
});

describe("isBackground (CQ-8)", () => {
  it("is true only for the exact marker", () => {
    expect(isBackground("1")).toBe(true);
    for (const v of [null, undefined, "", "0", "true", "yes"])
      expect(isBackground(v)).toBe(false);
  });
});

describe("idempotencyKeyHeader", () => {
  it("passes the key the API accepts and drops anything else", () => {
    for (const v of ["a", "Abc-123_x.y:z", "k".repeat(128)]) {
      expect(idempotencyKeyHeader(v)).toBe(v);
    }
    for (const v of [
      null,
      undefined,
      "",
      "a b",
      "a/b",
      "a\r\nx: y",
      "k".repeat(129),
    ]) {
      expect(idempotencyKeyHeader(v)).toBeNull();
    }
  });
});

describe("versionHeader", () => {
  it("passes a short version token and drops anything else", () => {
    expect(versionHeader("1")).toBe("1");
    expect(versionHeader("2026-10-23")).toBe("2026-10-23");
    expect(versionHeader("1.2.0")).toBe("1.2.0");
    for (const v of [null, undefined, "", "a b", "1\r\nx: y", "x".repeat(33)]) {
      expect(versionHeader(v)).toBeNull();
    }
  });
});
