import { describe, expect, it } from "vitest";
import { CursorAnimation, cornerDurations, rectCorners } from "./cursorAnimation";

const cell = (x: number, y: number) => ({ x, y, width: 8, height: 16 });

describe("cornerDurations", () => {
  it("lets the corners facing the move arrive first", () => {
    // Moving right: the right corners (1, 2) lead, the left ones (0, 3) trail.
    const [tl, tr, br, bl] = cornerDurations(
      rectCorners(cell(0, 0)),
      rectCorners(cell(80, 0)),
      100,
      0.6,
    );
    expect(tr).toBeCloseTo(br ?? 0);
    expect(tl).toBeCloseTo(bl ?? 0);
    expect(tr).toBeLessThan(tl ?? 0);
    // Moving down-left: the bottom-left corner leads most, the top-right trails most.
    const diagonal = cornerDurations(rectCorners(cell(80, 0)), rectCorners(cell(0, 80)), 100, 0.6);
    expect(Math.min(...diagonal)).toBe(diagonal[3]);
    expect(Math.max(...diagonal)).toBe(diagonal[1]);
    expect(Math.min(...diagonal)).toBeGreaterThanOrEqual(40);
    expect(Math.max(...diagonal)).toBeLessThanOrEqual(100);
  });

  it("morphs in place with the full duration for every corner", () => {
    const bar = { x: 0, y: 0, width: 2, height: 16 };
    expect(cornerDurations(rectCorners(cell(0, 0)), rectCorners(bar), 100, 0.6)).toEqual([
      100, 100, 100, 100,
    ]);
  });
});

describe("CursorAnimation", () => {
  it("jumps to the first target and when not animating", () => {
    const animation = new CursorAnimation(100, 0.6);
    expect(animation.at(0)).toBeNull();
    expect(animation.settled(0)).toBe(true);
    animation.moveTo(cell(0, 0), 0, true);
    expect(animation.at(0)).toEqual(rectCorners(cell(0, 0)));
    expect(animation.settled(0)).toBe(true);
    animation.moveTo(cell(80, 0), 10, false);
    expect(animation.at(10)).toEqual(rectCorners(cell(80, 0)));
  });

  it("smears towards the target and settles there", () => {
    const animation = new CursorAnimation(100, 0.6);
    animation.moveTo(cell(0, 0), 0, true);
    animation.moveTo(cell(80, 0), 1000, true);
    expect(animation.at(1000)).toEqual(rectCorners(cell(0, 0)));
    const mid = animation.at(1040);
    if (!mid) throw new Error("no quad");
    // Stretched: the leading right edge is further along than the trailing left one.
    expect(mid[1].x - 8).toBeGreaterThan(mid[0].x);
    expect(mid[0].x).toBeGreaterThan(0);
    expect(animation.settled(1040)).toBe(false);
    expect(animation.settled(1100)).toBe(true);
    expect(animation.at(1100)).toEqual(rectCorners(cell(80, 0)));
  });

  it("keeps going on the same target and retargets from where it is", () => {
    const animation = new CursorAnimation(100, 0.6);
    animation.moveTo(cell(0, 0), 0, true);
    animation.moveTo(cell(80, 0), 0, true);
    const before = animation.at(50);
    animation.moveTo(cell(80, 0), 50, true);
    expect(animation.at(50)).toEqual(before);
    expect(animation.settled(100)).toBe(true);
    // A new target starts at the current (stretched) corners.
    animation.moveTo(cell(80, 0), 50, true);
    animation.moveTo(cell(0, 32), 50, true);
    expect(animation.at(50)).toEqual(before);
    expect(animation.at(150)).toEqual(rectCorners(cell(0, 32)));
  });

  it("snaps an unfinished move to its target when told not to animate", () => {
    const animation = new CursorAnimation(100, 0.6);
    animation.moveTo(cell(0, 0), 0, true);
    animation.moveTo(cell(80, 0), 0, true);
    animation.moveTo(cell(80, 0), 10, false);
    expect(animation.at(10)).toEqual(rectCorners(cell(80, 0)));
    expect(animation.settled(10)).toBe(true);
  });
});
