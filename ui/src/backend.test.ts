import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { getWorkspaceInfo, logToBackend } from "./backend";
import { workspaceInfo } from "./test/fixtures";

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
});
