import type { WorkspaceInfo } from "../backend";

export function workspaceInfo(overrides: Partial<WorkspaceInfo> = {}): WorkspaceInfo {
  return {
    workingDir: "~/.local/share/querymoon",
    workingDirPath: "/home/u/.local/share/querymoon",
    workingDirSource: "default",
    configFile: "~/.config/querymoon/config.toml",
    problems: [],
    ...overrides,
  };
}
