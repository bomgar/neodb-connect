import type { WorkingDirSource } from "../backend";
import type { WorkspaceState } from "../workspace/useWorkspace";

const sourceLabels: Record<WorkingDirSource, string> = {
  default: "default",
  config: "from config",
  env: "from QUERYMOON_WORKING_DIR",
};

/** Bottom bar with the working directory and where it came from. */
export function StatusBar({ workspace }: { workspace: WorkspaceState }) {
  return (
    <footer className="status-bar">
      {workspace.status === "loading" && <span>Loading workspace…</span>}
      {workspace.status === "error" && <span>Workspace unavailable</span>}
      {workspace.status === "ready" && (
        <>
          <span title={workspace.info.workingDirPath}>{workspace.info.workingDir}</span>
          <span className="status-bar-muted">{sourceLabels[workspace.info.workingDirSource]}</span>
        </>
      )}
    </footer>
  );
}
