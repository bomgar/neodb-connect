import { getWorkspaceInfo, type WorkspaceInfo } from "./backend";
import { EditorPane } from "./editor/EditorPane";
import { type EditorStatusSource, useEditorStatus } from "./editor/useEditorStatus";
import { AppLayout } from "./layout/AppLayout";
import { Pane } from "./layout/Pane";
import { ProblemsBanner } from "./status/ProblemsBanner";
import { StatusBar } from "./status/StatusBar";
import { useWorkspace, type WorkspaceState } from "./workspace/useWorkspace";

export type AppProps = {
  loadWorkspace?: () => Promise<WorkspaceInfo>;
  editorStatus?: EditorStatusSource;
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

export function App({ loadWorkspace = getWorkspaceInfo, editorStatus }: AppProps) {
  const workspace = useWorkspace(loadWorkspace);
  const editor = useEditorStatus(editorStatus);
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
          editor={<EditorPane status={editor} />}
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
