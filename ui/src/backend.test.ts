import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import {
  attachEditor,
  type EditorStatus,
  type GridFrame,
  getEditorStatus,
  getFontFallbacks,
  getWorkspaceInfo,
  logToBackend,
  onEditorStatus,
  resizeEditor,
  restartEditor,
  sendEditorInput,
  sendEditorMouse,
} from "./backend";
import { workspaceInfo } from "./test/fixtures";
import { textFrame } from "./test/frames";

afterEach(() => {
  clearMocks();
});

describe("backend", () => {
  it("fetches workspace info via the workspace_info command", async () => {
    const calls: string[] = [];
    mockIPC((cmd) => {
      calls.push(cmd);
      return workspaceInfo({ workingDir: "~/dbs" });
    });
    await expect(getWorkspaceInfo()).resolves.toMatchObject({ workingDir: "~/dbs" });
    expect(calls).toEqual(["workspace_info"]);
  });

  it("sends log messages with level and message", async () => {
    const payloads: unknown[] = [];
    mockIPC((cmd, payload) => {
      payloads.push({ cmd, payload });
    });
    await logToBackend("warn", "careful");
    expect(payloads).toEqual([
      { cmd: "log_frontend", payload: { level: "warn", message: "careful" } },
    ]);
  });

  it("fetches the editor status via the editor_status command", async () => {
    mockIPC((cmd) => (cmd === "editor_status" ? { state: "starting" } : undefined));
    await expect(getEditorStatus()).resolves.toEqual({ state: "starting" });
  });

  it("delivers editor-status events to subscribers until unsubscribed", async () => {
    mockIPC(() => undefined, { shouldMockEvents: true });
    const seen: EditorStatus[] = [];
    const unlisten = await onEditorStatus((status) => seen.push(status));
    await emit("editor-status", { state: "failed", message: "x" });
    unlisten();
    await emit("editor-status", { state: "starting" });
    expect(seen).toEqual([{ state: "failed", message: "x" }]);
  });

  it("attaches the editor with a channel that delivers frames", async () => {
    let channel: { onmessage: (f: GridFrame) => void } | undefined;
    mockIPC((cmd, payload) => {
      if (cmd === "editor_attach") {
        channel = (payload as { onFrame: typeof channel }).onFrame;
      }
    });
    const frames: GridFrame[] = [];
    await attachEditor((f) => frames.push(f));
    channel?.onmessage(textFrame(["x"]));
    expect(frames).toEqual([textFrame(["x"])]);
  });

  it("sends editor input", async () => {
    const payloads: unknown[] = [];
    mockIPC((cmd, payload) => {
      payloads.push({ cmd, payload });
    });
    await sendEditorInput("<Esc>");
    expect(payloads).toEqual([{ cmd: "editor_input", payload: { keys: "<Esc>" } }]);
  });

  it("sends resize and mouse requests", async () => {
    const payloads: unknown[] = [];
    mockIPC((cmd, payload) => {
      payloads.push({ cmd, payload });
    });
    await resizeEditor(100, 30);
    const event = { button: "left", action: "press", modifier: "", row: 1, col: 2 } as const;
    await sendEditorMouse(event);
    expect(payloads).toEqual([
      { cmd: "editor_resize", payload: { width: 100, height: 30 } },
      { cmd: "editor_mouse", payload: { event } },
    ]);
  });

  it("fetches icon font fallbacks", async () => {
    mockIPC((cmd) => (cmd === "editor_font_fallbacks" ? ["Symbols Nerd Font Mono"] : undefined));
    await expect(getFontFallbacks()).resolves.toEqual(["Symbols Nerd Font Mono"]);
  });

  it("restarts the editor", async () => {
    const calls: string[] = [];
    mockIPC((cmd) => {
      calls.push(cmd);
    });
    await restartEditor();
    expect(calls).toEqual(["editor_restart"]);
  });
});
