import type { WorkspaceInfo } from "../backend";

export function workspaceInfo(overrides: Partial<WorkspaceInfo> = {}): WorkspaceInfo {
  return {
    workingDir: "~/.local/share/neodb-connect",
    workingDirPath: "/home/u/.local/share/neodb-connect",
    workingDirSource: "default",
    configFile: "~/.config/neodb-connect/config.toml",
    problems: [],
    ...overrides,
  };
}
