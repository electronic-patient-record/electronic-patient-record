// @vitest-environment node
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
  cleanJpeg,
  cleanPhoto,
  cleanPng,
  crc32,
  tiffOrientation,
  tiffWithOrientation,
} from "../../src/lib/photo-metadata";

// Made-up images: an 8x4 JPEG with GPS, a camera make, a comment, XMP, a thumbnail and an orientation of 6 (written with
// exiftool), and a PNG with a text chunk and XMP.
const JPEG = new Uint8Array(
  readFileSync(resolve("tests/fixtures/photo-gps-rotated.jpg")),
);
const PNG = new Uint8Array(
  readFileSync(resolve("tests/fixtures/photo-text.png")),
);

const has = (b: Uint8Array, s: string) =>
  Buffer.from(b).includes(Buffer.from(s, "latin1"));
const indexOf = (b: Uint8Array, bytes: number[]) =>
  Buffer.from(b).indexOf(Buffer.from(bytes));
// The last of a marker: the EXIF thumbnail is a JPEG of its own and comes first.
const lastIndexOf = (b: Uint8Array, bytes: number[]) =>
  Buffer.from(b).lastIndexOf(Buffer.from(bytes));

describe("a JPEG loses its metadata and keeps its picture", () => {
  const out = cleanJpeg(JPEG)!;

  it("the fixture holds what a phone photo can hold", () => {
    for (const s of ["Exif", "TestCam", "made-up test photo"])
      expect(has(JPEG, s)).toBe(true);
    // The GPS IFD pointer (tag 0x8825) is in the fixture's EXIF.
    expect(
      indexOf(JPEG, [0x88, 0x25]) > 0 || indexOf(JPEG, [0x25, 0x88]) > 0,
    ).toBe(true);
  });

  it("drops the place, the camera, the comment, XMP and the thumbnail", () => {
    for (const s of [
      "TestCam",
      "made-up test photo",
      "http://ns.adobe.com/xap",
    ])
      expect(has(out, s)).toBe(false);
    // The only APP1 left is the 34-byte orientation-only EXIF: no GPS IFD survives.
    const app1s = [
      ...Buffer.from(out)
        .toString("latin1")
        .matchAll(/\xff\xe1/g),
    ].map((m) => m.index!);
    expect(app1s.length).toBe(1);
    expect((out[app1s[0] + 2] << 8) | out[app1s[0] + 3]).toBe(34);
    expect(out.length).toBeLessThan(JPEG.length);
    // One start of image and one end: the thumbnail's own SOI went with the EXIF that held it.
    expect(
      Buffer.from(out).toString("latin1").split("\xff\xd8").length - 1,
    ).toBe(1);
  });

  it("keeps the orientation as a minimal EXIF, so a photo taken on its side is drawn upright", () => {
    const at = indexOf(out, [0xff, 0xe1]);
    expect(at).toBeGreaterThan(0);
    expect(tiffOrientation(out.subarray(at + 10))).toBe(6);
    expect(out.subarray(at + 10, at + 10 + 26)).toEqual(tiffWithOrientation(6));
  });

  it("keeps the frame and the scan data byte for byte", () => {
    const scan = (b: Uint8Array) => b.subarray(lastIndexOf(b, [0xff, 0xda]));
    expect(Buffer.from(scan(out)).equals(Buffer.from(scan(JPEG)))).toBe(true);
    const frame = (b: Uint8Array) =>
      b.subarray(
        lastIndexOf(b, [0xff, 0xc0]),
        lastIndexOf(b, [0xff, 0xc0]) + 19,
      );
    expect(Buffer.from(frame(out)).equals(Buffer.from(frame(JPEG)))).toBe(true);
  });

  it("is the same the second time", () => {
    expect(cleanJpeg(out)).toEqual(out);
  });

  it("drops anything appended after the end of the image", () => {
    const appended = new Uint8Array([
      ...JPEG,
      0xff,
      0xd8,
      ...new TextEncoder().encode("GPS second image"),
    ]);
    expect(has(cleanJpeg(appended)!, "second image")).toBe(false);
  });

  it("with no orientation adds no EXIF at all", () => {
    const upright = cleanJpeg(
      new Uint8Array([
        0xff, 0xd8, 0xff, 0xfe, 0x00, 0x05, 0x61, 0x62, 0x63, 0xff, 0xd9,
      ]),
    )!;
    expect([...upright]).toEqual([0xff, 0xd8, 0xff, 0xd9]);
  });

  it("refuses what does not read as a JPEG", () => {
    expect(cleanJpeg(new Uint8Array([0x89, 0x50]))).toBeNull();
    expect(cleanJpeg(JPEG.subarray(0, 40))).toBeNull();
    expect(
      cleanJpeg(new Uint8Array([0xff, 0xd8, 0xff, 0xe1, 0x00, 0xff, 0x00])),
    ).toBeNull();
  });
});

describe("a PNG loses its text, time and EXIF chunks", () => {
  const out = cleanPng(PNG)!;

  it("drops the text and keeps the image chunks", () => {
    expect(has(PNG, "made-up text chunk")).toBe(true);
    expect(has(out, "made-up text chunk")).toBe(false);
    expect(has(out, "XML:com.adobe.xmp")).toBe(false);
    for (const t of ["IHDR", "IDAT", "IEND"]) expect(has(out, t)).toBe(true);
    expect(cleanPng(out)).toEqual(out);
  });

  it("keeps an orientation as a minimal eXIf before the image data, with a right CRC", () => {
    const exif = tiffWithOrientation(3);
    const withExif = new Uint8Array([
      ...PNG.subarray(0, 33), // signature and IHDR
      0,
      0,
      0,
      exif.length,
      ...new TextEncoder().encode("eXIf"),
      ...exif,
      0,
      0,
      0,
      0,
      ...PNG.subarray(33),
    ]);
    const cleaned = cleanPng(withExif)!;
    const at = indexOf(cleaned, [...new TextEncoder().encode("eXIf")]);
    expect(at).toBeGreaterThan(33);
    expect(at).toBeLessThan(
      indexOf(cleaned, [...new TextEncoder().encode("IDAT")]),
    );
    expect(tiffOrientation(cleaned.subarray(at + 4, at + 4 + 26))).toBe(3);
    const crc = Buffer.from(cleaned.subarray(at + 30, at + 34)).readUInt32BE(0);
    expect(crc).toBe(crc32(cleaned.subarray(at, at + 30)));
  });

  it("refuses what does not read as a PNG", () => {
    expect(cleanPng(JPEG)).toBeNull();
    expect(cleanPng(PNG.subarray(0, 20))).toBeNull();
  });
});

describe("the choice by type", () => {
  it("cleans a JPEG or a PNG by its type, and nothing else", () => {
    expect(cleanPhoto(JPEG, "image/jpeg")).toEqual(cleanJpeg(JPEG));
    expect(cleanPhoto(PNG, "image/png")).toEqual(cleanPng(PNG));
    expect(cleanPhoto(PNG, "image/gif")).toBeNull();
    expect(cleanPhoto(PNG, "image/jpeg")).toBeNull();
  });

  it("CRC-32 is PNG's", () => {
    expect(crc32(new TextEncoder().encode("IEND"))).toBe(0xae426082);
  });
});
