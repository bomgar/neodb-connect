/**
 * Typed access to the Rust backend's Tauri commands. All frontend→backend calls go
 * through this module so they are easy to find and to mock.
 */
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type WorkingDirSource = "default" | "config" | "env";

/** Mirrors `workspace::WorkspaceInfo` in the app crate. */
export type WorkspaceInfo = {
  /** Display form, home abbreviated as `~`. */
  workingDir: string;
  workingDirPath: string;
  workingDirSource: WorkingDirSource;
  configFile: string;
  problems: string[];
};

export type LogLevel = "error" | "warn" | "info" | "debug";

export function getWorkspaceInfo(): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("workspace_info");
}

export function logToBackend(level: LogLevel, message: string): Promise<void> {
  return invoke<void>("log_frontend", { level, message });
}

/** Mirrors `editor::EditorStatus` in the app crate. */
export type EditorStatus =
  | { state: "starting" }
  | {
      state: "ready";
      version: string;
      nvimPath: string;
      cwd: string;
      /** `vim.g.neodb` as read back from Neovim; null if it did not answer. */
      neodbFlag: boolean | null;
    }
  | { state: "failed"; message: string };

export const EDITOR_STATUS_EVENT = "editor-status";

export function getEditorStatus(): Promise<EditorStatus> {
  return invoke<EditorStatus>("editor_status");
}

export function onEditorStatus(handler: (status: EditorStatus) => void): Promise<UnlistenFn> {
  return listen<EditorStatus>(EDITOR_STATUS_EVENT, (event) => handler(event.payload));
}
