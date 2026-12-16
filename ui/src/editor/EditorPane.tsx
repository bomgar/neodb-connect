import type { EditorStatus } from "../backend";
import { Pane } from "../layout/Pane";
import { type EditorBackend, EditorCanvas } from "./EditorCanvas";

function readyDetail(status: Extract<EditorStatus, { state: "ready" }>): string {
  const flag =
    status.neodbFlag === null ? "g:neodb unknown" : `g:neodb = ${String(status.neodbFlag)}`;
  return `Neovim ${status.version} · ${status.nvimPath} · ${flag}`;
}

/** The editor pane: the Neovim grid once running, otherwise its status. */
export function EditorPane({ status, backend }: { status: EditorStatus; backend?: EditorBackend }) {
  return (
    <Pane title="Editor" detail={status.state === "ready" ? readyDetail(status) : undefined}>
      {status.state === "starting" && <p className="placeholder">Starting Neovim…</p>}
      {status.state === "failed" && (
        <div className="editor-error" role="alert">
          <strong>Neovim could not be started</strong>
          <p>{status.message}</p>
        </div>
      )}
      {status.state === "ready" && <EditorCanvas backend={backend} />}
    </Pane>
  );
}
