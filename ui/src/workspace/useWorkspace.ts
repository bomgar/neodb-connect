import { useEffect, useState } from "react";
import { getWorkspaceInfo, type WorkspaceInfo } from "../backend";
import { describeError } from "../errorForwarding";

export type WorkspaceState =
  | { status: "loading" }
  | { status: "ready"; info: WorkspaceInfo }
  | { status: "error"; message: string };

/** Loads the workspace resolved by the backend at startup (once per mount). */
export function useWorkspace(load: () => Promise<WorkspaceInfo> = getWorkspaceInfo) {
  const [state, setState] = useState<WorkspaceState>({ status: "loading" });
  useEffect(() => {
    let active = true;
    load().then(
      (info) => active && setState({ status: "ready", info }),
      (err: unknown) => active && setState({ status: "error", message: describeError(err) }),
    );
    return () => {
      active = false;
    };
  }, [load]);
  return state;
}
