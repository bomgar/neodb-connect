import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { GridFrame } from "../backend";
import { fakeContext, texts } from "../test/fakeCanvas";
import { textFrame } from "../test/frames";
import { type EditorBackend, EditorCanvas } from "./EditorCanvas";

let ctx: ReturnType<typeof fakeContext>;

beforeEach(() => {
  ctx = fakeContext();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
    () => ctx as unknown as CanvasRenderingContext2D,
  );
});

afterEach(() => {
  vi.restoreAllMocks();
});

function fakeBackend() {
  let onFrame: ((frame: GridFrame) => void) | undefined;
  const input = vi.fn<(keys: string) => Promise<void>>().mockResolvedValue(undefined);
  const backend: EditorBackend = {
    attach: (handler) => {
      onFrame = handler;
      return Promise.resolve();
    },
    input,
  };
  return { backend, input, push: (frame: GridFrame) => onFrame?.(frame) };
}

describe("EditorCanvas", () => {
  it("draws frames and sizes the canvas to the grid", async () => {
    const fake = fakeBackend();
    render(<EditorCanvas backend={fake.backend} />);
    act(() => fake.push(textFrame(["hello", "world"])));
    expect(texts(ctx.calls)).toEqual(expect.arrayContaining(["hello", "world"]));
    const canvas = screen.getByTestId("editor-canvas") as HTMLCanvasElement;
    expect(canvas.style.width).toBe("40px");
    act(() =>
      fake.push(
        textFrame(["hello"], {
          defaultColors: { foreground: 1, background: 0x102030, special: null },
        }),
      ),
    );
    expect(screen.getByTestId("editor-container").style.background).toBe("rgb(16, 32, 48)");
    await waitFor(() => expect(screen.getByLabelText("Editor input")).toHaveFocus());
  });

  it("sends translated keys and ignores bare modifiers", () => {
    const fake = fakeBackend();
    render(<EditorCanvas backend={fake.backend} />);
    const input = screen.getByLabelText("Editor input");
    fireEvent.keyDown(input, { key: "i" });
    fireEvent.keyDown(input, { key: "Escape" });
    fireEvent.keyDown(input, { key: "w", ctrlKey: true });
    fireEvent.keyDown(input, { key: "Shift", shiftKey: true });
    expect(fake.input.mock.calls.map((c) => c[0])).toEqual(["i", "<Esc>", "<C-w>"]);
  });

  it("refocuses the input when clicked", () => {
    const fake = fakeBackend();
    render(<EditorCanvas backend={fake.backend} />);
    const input = screen.getByLabelText("Editor input");
    input.blur();
    fireEvent.click(screen.getByTestId("editor-canvas"));
    expect(input).toHaveFocus();
  });

  it("reports attach and input failures", async () => {
    const onError = vi.fn();
    const backend: EditorBackend = {
      attach: () => Promise.reject("no channel"),
      input: () => Promise.reject("not running"),
    };
    render(<EditorCanvas backend={backend} onError={onError} />);
    fireEvent.keyDown(screen.getByLabelText("Editor input"), { key: "x" });
    await waitFor(() => expect(onError).toHaveBeenCalledTimes(2));
    expect(onError.mock.calls.map((c) => c[0]).sort()).toEqual([
      "cannot attach editor: no channel",
      "cannot send input: not running",
    ]);
  });

  it("stops drawing after unmount and copes without a 2D context", () => {
    const fake = fakeBackend();
    const { unmount } = render(<EditorCanvas backend={fake.backend} />);
    unmount();
    fake.push(textFrame(["late"]));
    expect(texts(ctx.calls)).not.toContain("late");

    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
    const attach = vi.fn();
    render(<EditorCanvas backend={{ attach, input: fake.input }} />);
    expect(attach).not.toHaveBeenCalled();
  });
});
