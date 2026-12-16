import { useState } from "react";
import { deleteConnection } from "../backend";
import { Pane } from "../layout/Pane";
import { ConnectionTree } from "../tree/ConnectionTree";
import { defaultTreeBackend, type TreeBackend, useConnectionTree } from "../tree/useConnectionTree";
import { ConfirmDelete } from "./ConfirmDelete";
import {
  type ConnectionBackend,
  ConnectionDialog,
  defaultConnectionBackend,
} from "./ConnectionDialog";

type Dialog =
  { kind: "create" } | { kind: "edit"; id: string } | { kind: "delete"; id: string } | null;

/** The Connections pane: tree, "new" button and the connection dialogs. */
export function ConnectionsPane({
  treeBackend = defaultTreeBackend,
  connectionBackend = defaultConnectionBackend,
  remove = deleteConnection,
}: {
  treeBackend?: TreeBackend;
  connectionBackend?: ConnectionBackend;
  remove?: (id: string) => Promise<void>;
}) {
  const tree = useConnectionTree(treeBackend);
  const [dialog, setDialog] = useState<Dialog>(null);
  const close = () => setDialog(null);
  const done = () => {
    setDialog(null);
    tree.reload();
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
      <ConnectionTree
        tree={tree}
        actions={{
          onNew: () => setDialog({ kind: "create" }),
          onEdit: (id) => setDialog({ kind: "edit", id }),
          onDelete: (id) => setDialog({ kind: "delete", id }),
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
    </Pane>
  );
}
