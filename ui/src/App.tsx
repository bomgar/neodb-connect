import { AppLayout } from "./layout/AppLayout";
import { Pane } from "./layout/Pane";

export function App() {
  return (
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
  );
}
