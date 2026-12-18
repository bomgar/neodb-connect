# 0031. Smooth cursor animation on a 2D overlay canvas

- Status: Accepted
- Date: 2026-12-18

## Context

Terminals and GUIs like Ghostty (cursor shaders) and Neovide animate the cursor
between positions, which makes jumps easy to follow. querymoon's cursor jumped
from cell to cell (#95). The effect should be smooth (pixels, not cells) and
cost nothing while the cursor is still.

## Decision

- **Smear.** The cursor is drawn as four corners that each move from where
  they are towards the cursor's new rectangle with an ease-out curve. Corners
  facing the direction of travel arrive first (down to 40% of the time), the
  trailing ones take the full 150 ms, so the cursor stretches along its path and
  settles. A change in place (block to bar, overlapping rectangles) morphs with
  all corners at the same pace. A new target mid-move starts from the current
  corners. Moves into and out of the command line animate too.
- **Default on**, `[editor] cursor_animation = "smear" | "none"` in
  `config.toml`. Off (jumps) with `prefers-reduced-motion`, while the editor is
  unfocused (hollow cursor) and when the cell size or grid changes.
- **2D overlay canvas.** A transparent canvas over the grid draws only the
  cursor; the grid canvas draws none while the animation is on. Frames are
  requested (`requestAnimationFrame`) only while a move is in progress, and each
  frame clears only the area drawn before. The character under a block cursor
  is clipped to the shape.
- The maths is a pure module (`ui/src/editor/cursorAnimation.ts`), tested
  without a canvas; the canvas code stays thin.
- Rejected for now: WebGL and user shaders (Ghostty-compatible `custom-shader`).
  Per-pixel effects (glow, particles) need them, but one filled shape does not,
  and WebGL is unavailable in some WebKitGTK setups. Cell-based trails (as
  Neovim plugins draw them) were rejected as not smooth.

## Consequences

- Blinking, focus and the hidden phase still come from `blink.ts`; they redraw
  the overlay instead of the cursor cell.
- Performance depends on the webview's canvas acceleration; a move is about 9
  frames of one filled shape and at most one glyph.
