import type { DrawContext } from "../editor/renderer";

export type DrawCall =
  | { op: "fillRect"; x: number; y: number; w: number; h: number; style: string }
  | { op: "fillText"; text: string; x: number; y: number; style: string }
  | { op: "clip"; x: number; y: number; w: number; h: number }
  | { op: "restore" };

/** A DrawContext that records drawing calls; every glyph is 8px wide. */
export function fakeContext() {
  const calls: DrawCall[] = [];
  let path = { x: 0, y: 0, w: 0, h: 0 };
  const ctx: DrawContext & { calls: DrawCall[] } = {
    calls,
    font: "",
    fillStyle: "",
    textBaseline: "alphabetic",
    fillRect(x, y, w, h) {
      calls.push({ op: "fillRect", x, y, w, h, style: String(this.fillStyle) });
    },
    fillText(text, x, y) {
      calls.push({ op: "fillText", text, x, y, style: String(this.fillStyle) });
    },
    measureText(text) {
      return { width: text.length * 8 };
    },
    setTransform() {},
    save() {},
    restore() {
      calls.push({ op: "restore" });
    },
    beginPath() {},
    rect(x, y, w, h) {
      path = { x, y, w, h };
    },
    clip() {
      calls.push({ op: "clip", ...path });
    },
  };
  return ctx;
}

export function texts(calls: DrawCall[]): string[] {
  return calls.flatMap((c) => (c.op === "fillText" ? [c.text] : []));
}
