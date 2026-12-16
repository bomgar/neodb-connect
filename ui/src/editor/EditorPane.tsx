import { useState } from "react";
import { type EditorStatus, restartEditor } from "../backend";
import { describeError } from "../errorForwarding";
import { Pane } from "../layout/Pane";
import { type EditorBackend, EditorCanvas } from "./EditorCanvas";

function readyDetail(status: Extract<EditorStatus, { state: "ready" }>): string {
  const flag =
    status.neodbFlag === null ? "g:neodb unknown" : `g:neodb = ${String(status.neodbFlag)}`;
  return `Neovim ${status.version} · ${status.nvimPath} · ${flag}`;
}

/** Shows why Neovim is not running, with a button to start it again. */
function Stopped({
  title,
  message,
  action,
  alert,
  onRestart,
}: {
  title: string;
  message: string;
  action: string;
  alert: boolean;
  onRestart: () => Promise<void>;
}) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const restart = () => {
    setPending(true);
    setError(null);
    onRestart()
      .catch((err: unknown) => setError(describeError(err)))
      .finally(() => setPending(false));
  };
  return (
    <div className={alert ? "editor-error" : "editor-stopped"} role={alert ? "alert" : "status"}>
      <strong>{title}</strong>
      <p>{message}</p>
      <button type="button" onClick={restart} disabled={pending}>
        {action}
      </button>
      {error && <p className="editor-stopped-error">{error}</p>}
    </div>
  );
}

/** The editor pane: the Neovim grid once running, otherwise its status. */
export function EditorPane({
  status,
  backend,
  onRestart = restartEditor,
}: {
  status: EditorStatus;
  backend?: EditorBackend;
  onRestart?: () => Promise<void>;
}) {
  return (
    <Pane title="Editor" detail={status.state === "ready" ? readyDetail(status) : undefined}>
      {status.state === "starting" && <p className="placeholder">Starting Neovim…</p>}
      {status.state === "failed" && (
        <Stopped
          title="Neovim could not be started"
          message={status.message}
          action="Try again"
          alert
          onRestart={onRestart}
        />
      )}
      {status.state === "exited" && (
        <Stopped
          title={status.crashed ? "Neovim crashed" : "Neovim was closed"}
          message={status.message}
          action="Restart Neovim"
          alert={status.crashed}
          onRestart={onRestart}
        />
      )}
      {status.state === "ready" && <EditorCanvas backend={backend} />}
    </Pane>
  );
}
