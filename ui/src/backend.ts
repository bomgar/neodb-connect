/**
 * Typed access to the Rust backend's Tauri commands. All frontend→backend calls go
 * through this module so they are easy to find and to mock.
 */
import { invoke } from "@tauri-apps/api/core";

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
