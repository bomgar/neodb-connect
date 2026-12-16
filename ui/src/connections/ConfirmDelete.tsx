import { useState } from "react";
import { deleteConnection } from "../backend";
import { describeError } from "../errorForwarding";
import { Modal } from "./Modal";

/** Asks before deleting a connection; SQL files are kept. */
export function ConfirmDelete({
  id,
  remove = deleteConnection,
  onClose,
  onDeleted,
}: {
  id: string;
  remove?: (id: string) => Promise<void>;
  onClose: () => void;
  onDeleted: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const confirm = () => {
    setBusy(true);
    remove(id).then(onDeleted, (err: unknown) => {
      setError(describeError(err));
      setBusy(false);
    });
  };
  return (
    <Modal title={`Delete connection ${id}?`} onClose={onClose}>
      <p>
        This removes <code>connections/{id}/connection.toml</code> and its stored password. SQL
        files in <code>connections/{id}/sql/</code> are kept.
      </p>
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <span className="modal-actions-spacer" />
        <button type="button" onClick={onClose}>
          Cancel
        </button>
        <button type="button" className="danger" onClick={confirm} disabled={busy}>
          Delete
        </button>
      </div>
    </Modal>
  );
}
