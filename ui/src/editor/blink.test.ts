import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CursorBlinker, cursorStyle, restartsBlink } from "./blink";
import { INITIAL_CURSOR } from "./gridBuffer";

const timing = { wait: 700, on: 250, off: 400 };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

function blinker() {
  const changes: boolean[] = [];
  const b = new CursorBlinker((visible) => changes.push(visible));
  return { b, changes };
}

describe("CursorBlinker", () => {
  it("waits, then alternates off and on", () => {
    const { b, changes } = blinker();
    b.configure(timing, true);
    expect(b.visible).toBe(true);
    vi.advanceTimersByTime(699);
    expect(changes).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(changes).toEqual([false]);
    expect(b.visible).toBe(false);
    vi.advanceTimersByTime(400);
    expect(changes).toEqual([false, true]);
    vi.advanceTimersByTime(250);
    expect(changes).toEqual([false, true, false]);
    vi.advanceTimersByTime(400 + 250);
    expect(changes).toEqual([false, true, false, true, false]);
  });

  it("restart shows the cursor and waits again", () => {
    const { b, changes } = blinker();
    b.configure(timing, true);
    vi.advanceTimersByTime(700);
    b.restart();
    expect(changes).toEqual([false, true]);
    vi.advanceTimersByTime(699);
    expect(changes).toEqual([false, true]);
    vi.advanceTimersByTime(1);
    expect(changes).toEqual([false, true, false]);
  });

  it("keeps the cycle when configured with the same values", () => {
    const { b, changes } = blinker();
    b.configure(timing, true);
    vi.advanceTimersByTime(500);
    b.configure({ ...timing }, true);
    vi.advanceTimersByTime(200);
    expect(changes).toEqual([false]);
  });

  it("runs no timer when the mode does not blink or blinking is disabled", () => {
    const { b, changes } = blinker();
    b.configure(null, true);
    expect(b.running).toBe(false);
    b.configure({ ...timing, off: 0 }, true);
    expect(b.running).toBe(false);
    b.configure(timing, false);
    expect(b.running).toBe(false);
    b.restart();
    expect(b.running).toBe(false);
    vi.advanceTimersByTime(10_000);
    expect(changes).toEqual([]);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("shows the cursor and stops when disabled mid-cycle", () => {
    const { b, changes } = blinker();
    b.configure(timing, true);
    vi.advanceTimersByTime(700);
    b.configure(timing, false);
    expect(changes).toEqual([false, true]);
    expect(b.running).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("stops when the mode changes to one that does not blink", () => {
    const { b, changes } = blinker();
    b.configure(timing, true);
    vi.advanceTimersByTime(700);
    b.configure(null, true);
    expect(changes).toEqual([false, true]);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("dispose stops the timer", () => {
    const { b, changes } = blinker();
    b.configure(timing, true);
    b.dispose();
    vi.advanceTimersByTime(10_000);
    expect(changes).toEqual([]);
    b.restart();
    expect(b.running).toBe(false);
  });
});

describe("restartsBlink", () => {
  it("restarts on moves and mode cursor changes, not on unchanged cursors", () => {
    const base = { ...INITIAL_CURSOR, blink: timing };
    expect(restartsBlink(base, { ...base, blink: { ...timing } })).toBe(false);
    expect(restartsBlink(base, { ...base, visible: false })).toBe(false);
    for (const change of [
      { row: 1 },
      { col: 1 },
      { shape: "vertical" as const },
      { cellPercentage: 25 },
      { attrId: 3 },
      { blink: null },
    ]) {
      expect(restartsBlink(base, { ...base, ...change })).toBe(true);
    }
  });
});

describe("cursorStyle", () => {
  it("is hollow when unfocused, else follows the blink phase", () => {
    expect(cursorStyle(false, true)).toBe("hollow");
    expect(cursorStyle(false, false)).toBe("hollow");
    expect(cursorStyle(true, true)).toBe("solid");
    expect(cursorStyle(true, false)).toBe("hidden");
  });
});
