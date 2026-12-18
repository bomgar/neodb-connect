import type { OverlayContext } from "../editor/renderer";

export type DrawCall =
  | { op: "fillRect"; x: number; y: number; w: number; h: number; style: string }
  | { op: "fillText"; text: string; x: number; y: number; style: string }
  | { op: "clip"; x: number; y: number; w: number; h: number }
  | { op: "clearRect"; x: number; y: number; w: number; h: number }
  | { op: "fill"; points: { x: number; y: number }[]; style: string }
  | { op: "restore" };

/** A DrawContext that records drawing calls; every glyph is 8px wide. */
export function fakeContext() {
  const calls: DrawCall[] = [];
  let path = { x: 0, y: 0, w: 0, h: 0 };
  let points: { x: number; y: number }[] = [];
  const ctx: OverlayContext & { calls: DrawCall[] } = {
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
    beginPath() {
      points = [];
    },
    moveTo(x, y) {
      points = [{ x, y }];
    },
    lineTo(x, y) {
      points.push({ x, y });
    },
    closePath() {},
    fill() {
      calls.push({ op: "fill", points: [...points], style: String(this.fillStyle) });
    },
    clearRect(x, y, w, h) {
      calls.push({ op: "clearRect", x, y, w, h });
    },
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
