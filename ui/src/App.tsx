import { getWorkspaceInfo, type WorkspaceInfo } from "./backend";
import { AppLayout } from "./layout/AppLayout";
import { Pane } from "./layout/Pane";
import { ProblemsBanner } from "./status/ProblemsBanner";
import { StatusBar } from "./status/StatusBar";
import { useWorkspace, type WorkspaceState } from "./workspace/useWorkspace";

export type AppProps = {
  loadWorkspace?: () => Promise<WorkspaceInfo>;
};

function problemsOf(workspace: WorkspaceState): string[] {
  switch (workspace.status) {
    case "ready":
      return workspace.info.problems;
    case "error":
      return [`Cannot load workspace: ${workspace.message}`];
    case "loading":
      return [];
  }
}

export function App({ loadWorkspace = getWorkspaceInfo }: AppProps) {
  const workspace = useWorkspace(loadWorkspace);
  return (
    <div className="app">
      <ProblemsBanner problems={problemsOf(workspace)} />
      <div className="app-main">
        <AppLayout
          tree={
            <Pane title="Connections">
              <p className="placeholder">No connections yet</p>
            </Pane>
          }
          editor={
            <Pane title="Editor">
              <p className="placeholder">Neovim will live here</p>
            </Pane>
          }
          results={
            <Pane title="Results">
              <p className="placeholder">Run a query to see results</p>
            </Pane>
          }
        />
      </div>
      <StatusBar workspace={workspace} />
    </div>
  );
}
