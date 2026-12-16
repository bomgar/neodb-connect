import { type KeyboardEvent, useEffect, useRef } from "react";
import { attachEditor, type GridFrame, sendEditorInput } from "../backend";
import { describeError } from "../errorForwarding";
import { GridBuffer } from "./gridBuffer";
import { toNvimKey } from "./keys";
import {
  backgroundColor,
  type CellMetrics,
  DEFAULT_FONT,
  type DrawContext,
  gridPixelSize,
  measureCell,
  render,
  type ThemeColors,
} from "./renderer";

export type EditorBackend = {
  attach: (onFrame: (frame: GridFrame) => void) => Promise<void>;
  input: (keys: string) => Promise<void>;
};

const defaultBackend: EditorBackend = { attach: attachEditor, input: sendEditorInput };

function themeColors(element: Element): ThemeColors {
  const style = getComputedStyle(element);
  const read = (name: string, fallback: string) => style.getPropertyValue(name).trim() || fallback;
  return {
    foreground: read("--color-fg", "#e7e5e4"),
    background: read("--color-surface", "#1e2128"),
  };
}

const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);

/**
 * Draws the Neovim grid on a canvas and forwards keyboard input. A hidden
 * textarea holds focus so the webview delivers key events (and later IME).
 */
export function EditorCanvas({
  backend = defaultBackend,
  onError = (message: string) => console.error(message),
}: {
  backend?: EditorBackend;
  onError?: (message: string) => void;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d") as DrawContext | null | undefined;
    if (!canvas || !ctx) {
      return;
    }
    const buffer = new GridBuffer();
    const metrics: CellMetrics = measureCell(ctx, DEFAULT_FONT);
    const colors = themeColors(canvas);
    let active = true;
    backend
      .attach((frame) => {
        if (!active) {
          return;
        }
        const damage = buffer.apply(frame);
        const ratio = window.devicePixelRatio || 1;
        if (damage.all) {
          const size = gridPixelSize(buffer, metrics);
          canvas.width = Math.ceil(size.width * ratio);
          canvas.height = Math.ceil(size.height * ratio);
          canvas.style.width = `${size.width}px`;
          canvas.style.height = `${size.height}px`;
        }
        render(ctx, buffer, damage, metrics, colors, ratio);
        if (damage.all && containerRef.current) {
          // Fill the area around the grid with Neovim's background.
          containerRef.current.style.background = backgroundColor(buffer, colors);
        }
      })
      .catch((err: unknown) => onError(`cannot attach editor: ${describeError(err)}`));
    inputRef.current?.focus();
    return () => {
      active = false;
    };
  }, [backend, onError]);

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    const keys = toNvimKey(
      {
        key: event.key,
        ctrlKey: event.ctrlKey,
        altKey: event.altKey,
        metaKey: event.metaKey,
        shiftKey: event.shiftKey,
        altGraph: event.getModifierState?.("AltGraph"),
        isComposing: event.nativeEvent.isComposing,
      },
      isMac,
    );
    if (keys === null) {
      return;
    }
    event.preventDefault();
    backend
      .input(keys)
      .catch((err: unknown) => onError(`cannot send input: ${describeError(err)}`));
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: clicks only move focus to the input
    // biome-ignore lint/a11y/useKeyWithClickEvents: keyboard input goes to the textarea
    <div
      ref={containerRef}
      className="editor-canvas"
      data-testid="editor-container"
      onClick={() => inputRef.current?.focus()}
    >
      <canvas ref={canvasRef} data-testid="editor-canvas" />
      <textarea
        ref={inputRef}
        className="editor-input"
        aria-label="Editor input"
        autoCapitalize="off"
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        onKeyDown={onKeyDown}
      />
    </div>
  );
}
