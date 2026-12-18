/** A point in CSS pixels. */
export type Point = { x: number; y: number };

/** Corners of the drawn cursor: top-left, top-right, bottom-right, bottom-left. */
export type Quad = [Point, Point, Point, Point];

/** A rectangle in CSS pixels. */
export type Rect = { x: number; y: number; width: number; height: number };

/** How long a move takes for the trailing corners, in ms. */
export const SMEAR_DURATION = 150;

/** How much sooner the leading corners arrive (0: all at once, 1: immediately). */
export const SMEAR_TRAIL = 0.6;

export function rectCorners(r: Rect): Quad {
  return [
    { x: r.x, y: r.y },
    { x: r.x + r.width, y: r.y },
    { x: r.x + r.width, y: r.y + r.height },
    { x: r.x, y: r.y + r.height },
  ];
}

function center(q: Quad): Point {
  return {
    x: (q[0].x + q[1].x + q[2].x + q[3].x) / 4,
    y: (q[0].y + q[1].y + q[2].y + q[3].y) / 4,
  };
}

function sameQuad(a: Quad, b: Quad): boolean {
  return a.every((p, i) => p.x === b[i]?.x && p.y === b[i]?.y);
}

/** Ease-out cubic: fast start, gentle landing. */
function easeOut(t: number): number {
  return 1 - (1 - t) ** 3;
}

function overlap(a: Quad, b: Quad): boolean {
  const xs = (q: Quad) => q.map((p) => p.x);
  const ys = (q: Quad) => q.map((p) => p.y);
  return (
    Math.min(...xs(a)) < Math.max(...xs(b)) &&
    Math.min(...xs(b)) < Math.max(...xs(a)) &&
    Math.min(...ys(a)) < Math.max(...ys(b)) &&
    Math.min(...ys(b)) < Math.max(...ys(a))
  );
}

/**
 * Per-corner durations of a move from `from` to `to`: corners facing the
 * direction of travel arrive first, the ones behind trail. A change in place
 * (the two overlap, e.g. block to bar) takes `duration` for every corner.
 */
export function cornerDurations(from: Quad, to: Quad, duration: number, trail: number): number[] {
  const a = center(from);
  const b = center(to);
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const distance = Math.hypot(dx, dy);
  if (distance < 0.5 || overlap(from, to)) {
    return to.map(() => duration);
  }
  return to.map((corner) => {
    const ox = corner.x - b.x;
    const oy = corner.y - b.y;
    const length = Math.hypot(ox, oy) || 1;
    // 1: the corner leads, -1: it trails.
    const facing = (ox * dx + oy * dy) / (length * distance);
    return duration * (1 - (trail * (facing + 1)) / 2);
  });
}

/**
 * The smear: the cursor's corners move independently from where they are
 * towards the target rectangle, leading corners faster than trailing ones, so
 * the cursor stretches along its path and settles. A new target mid-flight
 * starts from the current corners. Times are in ms (e.g. `performance.now()`).
 */
export class CursorAnimation {
  private from: Quad | null = null;
  private to: Quad | null = null;
  private start = 0;
  private durations: number[] = [];

  constructor(
    private readonly duration = SMEAR_DURATION,
    private readonly trail = SMEAR_TRAIL,
  ) {}

  /** Sets the target; animates there unless `animate` is false (then it jumps). */
  moveTo(target: Rect, now: number, animate: boolean) {
    const to = rectCorners(target);
    if (this.to && sameQuad(to, this.to) && (animate || this.settled(now))) {
      return;
    }
    const from = (animate && this.at(now)) || to;
    this.from = from;
    this.to = to;
    this.start = now;
    this.durations =
      from === to ? [0, 0, 0, 0] : cornerDurations(from, to, this.duration, this.trail);
  }

  /** The corners at time `now`, or null before the first target. */
  at(now: number): Quad | null {
    const { from, to } = this;
    if (!from || !to) {
      return null;
    }
    const elapsed = now - this.start;
    return to.map((target, i) => {
      const origin = from[i] ?? target;
      const duration = this.durations[i] ?? 0;
      const t = duration <= 0 ? 1 : easeOut(Math.min(1, Math.max(0, elapsed / duration)));
      return { x: origin.x + (target.x - origin.x) * t, y: origin.y + (target.y - origin.y) * t };
    }) as Quad;
  }

  /** Whether every corner has arrived at `now`. */
  settled(now: number): boolean {
    const longest = Math.max(0, ...this.durations);
    return this.to === null || now - this.start >= longest;
  }
}
