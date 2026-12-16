import type { Cell, ResultColumn } from "../backend";
import { detailText } from "./grid";

export type RowDetailProps = {
  columns: ResultColumn[];
  row: Cell[];
  /** Zero-based row index, shown one-based. */
  index: number;
  onClose: () => void;
};

/** All values of one row, one per column; JSON is indented. */
export function RowDetail({ columns, row, index, onClose }: RowDetailProps) {
  return (
    <aside className="row-detail" aria-label={`Row ${index + 1}`}>
      <header className="row-detail-header">
        <span>Row {index + 1}</span>
        <button
          type="button"
          className="pane-button"
          aria-label="Close row details"
          onClick={onClose}
        >
          ×
        </button>
      </header>
      <dl className="row-detail-fields">
        {columns.map((column, i) => {
          const cell = row[i] ?? null;
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: column names may repeat.
            <div key={i} className="row-detail-field">
              <dt>
                {column.name}
                {column.dataType && <span className="row-detail-type">{column.dataType}</span>}
              </dt>
              <dd className={cell === null ? "cell--null" : `row-detail-value--${column.kind}`}>
                {detailText(cell, column)}
              </dd>
            </div>
          );
        })}
      </dl>
    </aside>
  );
}
