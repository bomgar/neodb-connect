import { useState } from "react";
import type { ExportFormat } from "../backend";
import type { RunState, StatementState } from "./model";
import { type CopyPayload, copyPayload, describeSelection, type Selection } from "./selection";
import type { QueryResults } from "./useQueryResults";

const FORMATS: { value: ExportFormat; label: string }[] = [
  { value: "tsv", label: "TSV" },
  { value: "csv", label: "CSV" },
  { value: "json", label: "JSON" },
];

/** Why a statement that changes data offers no export. */
export const NOT_EXPORTED =
  "Export runs the statement again; this one changes data, so it is not exported (copy the loaded rows instead)";

export type ResultToolbarProps = {
  run: RunState;
  statement: StatementState;
  /** The statement's position in the run. */
  index: number;
  results: QueryResults;
  /** Base name for exported files. */
  name: string;
  selection: Selection;
  /** The grid's display order (column indices left to right). */
  order: number[];
  notice: string | null;
  onNotice: (notice: string | null) => void;
  onCopy: (payload: CopyPayload) => void;
};

/** Actions above a result set: copy (format, header), export, cancel. */
export function ResultToolbar({
  run,
  statement,
  index,
  results,
  name,
  selection,
  order,
  notice,
  onNotice,
  onCopy,
}: ResultToolbarProps) {
  const [exporting, setExporting] = useState<{ id: number; rows: number } | null>(null);
  const columns = statement.columns ?? [];
  const payload = copyPayload(selection, columns, statement.rows, order);
  const { settings } = results;

  const startExport = (format: ExportFormat) => {
    onNotice(null);
    // Progress messages travel on their own channel and can arrive after the
    // export has already finished; they must not bring the indicator back.
    let finished = false;
    const { id, done } = results.exportStatement(
      { runId: run.runId, index, format, name },
      (rows) => {
        if (!finished) {
          setExporting({ id, rows });
        }
      },
    );
    setExporting({ id, rows: 0 });
    done.then(
      (summary) => {
        finished = true;
        setExporting(null);
        if (summary) {
          onNotice(`Exported ${summary.rows.toLocaleString("en-US")} rows to ${summary.path}`);
        }
      },
      (err: unknown) => {
        finished = true;
        setExporting(null);
        onNotice(String(err));
      },
    );
  };

  return (
    <div className="result-toolbar" role="toolbar" aria-label="Result actions">
      <button
        type="button"
        className="result-toolbar-button"
        disabled={!payload}
        title="Copy the selection (y or Ctrl+C in the grid)"
        onClick={() => payload && onCopy(payload)}
      >
        Copy
      </button>
      <label>
        as{" "}
        <select
          aria-label="Copy format"
          value={settings.copyFormat}
          onChange={(e) => results.changeSettings({ copyFormat: e.target.value as ExportFormat })}
        >
          {FORMATS.map((f) => (
            <option key={f.value} value={f.value}>
              {f.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        <input
          type="checkbox"
          checked={settings.header}
          onChange={(e) => results.changeSettings({ header: e.target.checked })}
        />{" "}
        Header row
      </label>
      <span className="result-toolbar-separator" />
      <span>Export</span>
      {FORMATS.map((f) => (
        <button
          key={f.value}
          type="button"
          className="result-toolbar-button"
          disabled={exporting !== null || !statement.readOnly}
          title={
            statement.readOnly
              ? `Run the statement again${statement.sort ? " (sorted)" : ""} and save all rows as ${f.label}`
              : NOT_EXPORTED
          }
          onClick={() => startExport(f.value)}
        >
          {f.label}
        </button>
      ))}
      {exporting && (
        <>
          <span>Exporting… {exporting.rows.toLocaleString("en-US")} rows</span>
          <button
            type="button"
            className="result-toolbar-button"
            onClick={() => results.cancelExport(exporting.id)}
          >
            Cancel export
          </button>
        </>
      )}
      {run.status === "running" && (
        <button
          type="button"
          className="result-cancel"
          onClick={() => results.cancel(run.connectionId)}
        >
          Cancel query
        </button>
      )}
      <span className="result-toolbar-info">{notice ?? describeSelection(selection)}</span>
    </div>
  );
}
