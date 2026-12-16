import type { EditorStatus } from "../backend";
import { Pane } from "../layout/Pane";

function flagLabel(flag: boolean | null): string {
  if (flag === null) {
    return "unknown (Neovim did not answer)";
  }
  return String(flag);
}

/** The editor pane. For now it shows the embedded Neovim's status. */
export function EditorPane({ status }: { status: EditorStatus }) {
  return (
    <Pane title="Editor">
      {status.state === "starting" && <p className="placeholder">Starting Neovim…</p>}
      {status.state === "failed" && (
        <div className="editor-error" role="alert">
          <strong>Neovim could not be started</strong>
          <p>{status.message}</p>
        </div>
      )}
      {status.state === "ready" && (
        <dl className="editor-info">
          <dt>Neovim</dt>
          <dd>{status.version}</dd>
          <dt>Executable</dt>
          <dd>{status.nvimPath}</dd>
          <dt>Working directory</dt>
          <dd>{status.cwd}</dd>
          <dt>g:neodb</dt>
          <dd>{flagLabel(status.neodbFlag)}</dd>
        </dl>
      )}
    </Pane>
  );
}
