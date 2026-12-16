import { useState } from "react";
import {
  type ActiveBuffer,
  deleteConnection,
  newSqlFile,
  openFile,
  setDefaultSchema,
} from "../backend";
import { focusEditor } from "../editor/focus";
import { describeError } from "../errorForwarding";
import { Pane } from "../layout/Pane";
import { ConnectionTree } from "../tree/ConnectionTree";
import { defaultTreeBackend, type TreeBackend, useConnectionTree } from "../tree/useConnectionTree";
import { ConfirmDelete } from "./ConfirmDelete";
import {
  type ConnectionBackend,
  ConnectionDialog,
  defaultConnectionBackend,
} from "./ConnectionDialog";
import { NewSqlFileDialog } from "./NewSqlFileDialog";

type Dialog =
  | { kind: "create" }
  | { kind: "edit"; id: string }
  | { kind: "delete"; id: string }
  | { kind: "newFile"; id: string }
  | null;

export type FileBackend = {
  open: (path: string) => Promise<void>;
  create: (id: string, name: string) => Promise<string>;
};

const defaultFileBackend: FileBackend = { open: openFile, create: newSqlFile };

/** The Connections pane: tree, "new" button and the connection dialogs. */
export function ConnectionsPane({
  treeBackend = defaultTreeBackend,
  connectionBackend = defaultConnectionBackend,
  fileBackend = defaultFileBackend,
  remove = deleteConnection,
  changeDefaultSchema = setDefaultSchema,
  active,
}: {
  treeBackend?: TreeBackend;
  connectionBackend?: ConnectionBackend;
  fileBackend?: FileBackend;
  remove?: (id: string) => Promise<void>;
  changeDefaultSchema?: (id: string, schema: string | null) => Promise<void>;
  active?: ActiveBuffer;
}) {
  const tree = useConnectionTree(treeBackend);
  const [dialog, setDialog] = useState<Dialog>(null);
  const [error, setError] = useState<string | null>(null);
  const close = () => setDialog(null);
  const done = () => {
    setDialog(null);
    tree.reload();
  };
  const open = (path: string) => {
    setError(null);
    fileBackend.open(path).then(focusEditor, (err: unknown) => setError(describeError(err)));
  };
  return (
    <Pane
      title="Connections"
      detail={
        <button
          type="button"
          className="pane-button"
          aria-label="New connection"
          title="New connection"
          onClick={() => setDialog({ kind: "create" })}
        >
          +
        </button>
      }
    >
      {error && (
        <div className="pane-error" role="alert">
          <span>{error}</span>
          <button
            type="button"
            className="pane-button"
            aria-label="Dismiss"
            onClick={() => setError(null)}
          >
            ×
          </button>
        </div>
      )}
      <ConnectionTree
        tree={tree}
        active={active}
        actions={{
          onNew: () => setDialog({ kind: "create" }),
          onEdit: (id) => setDialog({ kind: "edit", id }),
          onDelete: (id) => setDialog({ kind: "delete", id }),
          onOpenFile: open,
          onNewFile: (id) => setDialog({ kind: "newFile", id }),
          onSetDefaultSchema: (id, schema) => {
            setError(null);
            changeDefaultSchema(id, schema).then(
              () => tree.refreshConnection(id),
              (err: unknown) => setError(describeError(err)),
            );
          },
        }}
      />
      {dialog?.kind === "create" && (
        <ConnectionDialog backend={connectionBackend} onClose={close} onSaved={done} />
      )}
      {dialog?.kind === "edit" && (
        <ConnectionDialog
          editId={dialog.id}
          backend={connectionBackend}
          onClose={close}
          onSaved={(id) => {
            tree.refreshConnection(id);
            done();
          }}
        />
      )}
      {dialog?.kind === "delete" && (
        <ConfirmDelete id={dialog.id} remove={remove} onClose={close} onDeleted={done} />
      )}
      {dialog?.kind === "newFile" && (
        <NewSqlFileDialog
          connectionId={dialog.id}
          create={fileBackend.create}
          onClose={close}
          onCreated={(path) => {
            done();
            open(path);
          }}
        />
      )}
    </Pane>
  );
}
