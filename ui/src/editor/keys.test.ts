import { describe, expect, it } from "vitest";
import { escapeText, type KeyLike, toNvimKey } from "./keys";

function key(k: string, mods: Partial<KeyLike> = {}): KeyLike {
  return { key: k, ctrlKey: false, altKey: false, metaKey: false, shiftKey: false, ...mods };
}

describe("toNvimKey", () => {
  it("passes printable characters through", () => {
    expect(toNvimKey(key("a"))).toBe("a");
    expect(toNvimKey(key("A", { shiftKey: true }))).toBe("A");
    expect(toNvimKey(key("ä"))).toBe("ä");
    expect(toNvimKey(key(" "))).toBe(" ");
  });

  it("escapes <", () => {
    expect(toNvimKey(key("<"))).toBe("<lt>");
    expect(toNvimKey(key("<", { ctrlKey: true }))).toBe("<C-lt>");
  });

  it("maps named keys with all modifiers including shift", () => {
    expect(toNvimKey(key("Enter"))).toBe("<CR>");
    expect(toNvimKey(key("Escape"))).toBe("<Esc>");
    expect(toNvimKey(key("Tab", { shiftKey: true }))).toBe("<S-Tab>");
    expect(toNvimKey(key("ArrowLeft", { ctrlKey: true, altKey: true }))).toBe("<C-M-Left>");
    expect(toNvimKey(key("F5", { metaKey: true }))).toBe("<D-F5>");
    expect(toNvimKey(key("F12"))).toBe("<F12>");
  });

  it("adds modifiers to characters but not shift", () => {
    expect(toNvimKey(key("w", { ctrlKey: true }))).toBe("<C-w>");
    expect(toNvimKey(key("x", { altKey: true }))).toBe("<M-x>");
    expect(toNvimKey(key("S", { ctrlKey: true, shiftKey: true }))).toBe("<C-S>");
    expect(toNvimKey(key(" ", { ctrlKey: true }))).toBe("<C-Space>");
    expect(toNvimKey(key("s", { metaKey: true }))).toBe("<D-s>");
  });

  it("treats AltGr combinations as plain characters", () => {
    expect(toNvimKey(key("@", { ctrlKey: true, altKey: true, altGraph: true }))).toBe("@");
  });

  it("lets Option type characters on macOS", () => {
    expect(toNvimKey(key("å", { altKey: true }), true)).toBe("å");
    expect(toNvimKey(key("ArrowLeft", { altKey: true }), true)).toBe("<M-Left>");
  });

  it("ignores modifiers alone, composition and unknown named keys", () => {
    for (const k of ["Shift", "Control", "Meta", "Dead", "Process"]) {
      expect(toNvimKey(key(k))).toBeNull();
    }
    expect(toNvimKey(key("a", { isComposing: true }))).toBeNull();
    expect(toNvimKey(key("MediaPlayPause"))).toBeNull();
    expect(toNvimKey(key("F13"))).toBeNull();
  });
});

describe("escapeText", () => {
  it("escapes only <", () => {
    expect(escapeText("a<b>ê")).toBe("a<lt>b>ê");
  });
});
