import { useEffect, useMemo, useRef, useState } from "react";
import type { Cell, ResultColumn } from "../backend";
import {
  type Cursor,
  cellClass,
  columnWidths,
  display,
  keyAction,
  moveColumn,
  ROW_HEIGHT,
  resizedWidth,
  rowNumberWidth,
  scrollToRow,
  scrollToSpan,
  shouldFetchMore,
  visibleRange,
} from "./grid";
import type { SortOrder } from "./model";

export type ResultGridProps = {
  columns: ResultColumn[];
  rows: Cell[][];
  /** More rows can be loaded; `onLoadMore` is called when the view nears the end. */
  more: boolean;
  loadingMore: boolean;
  onLoadMore: () => void;
  /** The selected row, if any. */
  selected?: number | null;
  onSelect?: (index: number) => void;
  /** Double-click, Enter or `o` on a row. */
  onOpen?: (index: number) => void;
  /** The current sort (column = index in `columns`). */
  sort?: SortOrder | null;
  /** A header was clicked (column = index in `columns`). */
  onSort?: (column: number) => void;
};

/** Key of the row-number column in the resized widths. */
const NUMBER_COLUMN = -1;

/** Height used before the container has been measured (and in jsdom). */
const FALLBACK_HEIGHT = 400;

/**
 * A virtualized table: only the rows in view are in the DOM. Column widths fit
 * the content and can be dragged, columns can be reordered by dragging their
 * header; give the grid a new `key` for a new result.
 */
export function ResultGrid({
  columns,
  rows,
  more,
  loadingMore,
  onLoadMore,
  selected = null,
  onSelect,
  onOpen,
  sort = null,
  onSort,
}: ResultGridProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(FALLBACK_HEIGHT);
  // Widths the user dragged, by column index (in `columns`).
  const [resized, setResized] = useState<Record<number, number>>({});
  // Display order: position → index in `columns`.
  const [order, setOrder] = useState<number[]>(() => columns.map((_, i) => i));
  // Cursor column (display position); the row is `selected`.
  const [cursorCol, setCursorCol] = useState(0);
  const pendingG = useRef(false);
  const dragFrom = useRef<number | null>(null);
  const fitted = useMemo(() => columnWidths(columns, rows), [columns, rows]);
  const widths = fitted.map((w, i) => resized[i] ?? w);
  // The row-number column grows with the row count unless the user resized it.
  const numberWidth = resized[NUMBER_COLUMN] ?? rowNumberWidth(rows.length);
  const shown = order.filter((i) => i < columns.length);
  const totalWidth = numberWidth + shown.reduce((sum, i) => sum + (widths[i] ?? 0), 0);
  const template = `${numberWidth}px ${shown.map((i) => `${widths[i]}px`).join(" ")}`;

  useEffect(() => {
    const element = scroller.current;
    if (!element) {
      return;
    }
    const measure = () => setHeight(element.clientHeight || FALLBACK_HEIGHT);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  // A new sort brings a new first page: back to the top.
  const sortKey = sort ? `${sort.column}:${sort.descending}` : "";
  useEffect(() => {
    void sortKey; // Runs when the sort changes.
    if (scroller.current) {
      scroller.current.scrollTop = 0;
    }
    setScrollTop(0);
  }, [sortKey]);

  const { start, end } = visibleRange(scrollTop, height, rows.length);

  useEffect(() => {
    if (more && !loadingMore && shouldFetchMore(end, rows.length)) {
      onLoadMore();
    }
  }, [more, loadingMore, end, rows.length, onLoadMore]);

  /** Scrolls so that the cell is visible. */
  const reveal = (cursor: Cursor) => {
    const element = scroller.current;
    if (!element) {
      return;
    }
    const top = scrollToRow(cursor.row, element.scrollTop, element.clientHeight || height);
    if (top !== element.scrollTop) {
      element.scrollTop = top;
      setScrollTop(top);
    }
    const left =
      numberWidth + shown.slice(0, cursor.col).reduce((sum, i) => sum + (widths[i] ?? 0), 0);
    const width = widths[shown[cursor.col] ?? 0] ?? 0;
    // The row numbers stay in view on the left; scroll the rest.
    element.scrollLeft = scrollToSpan(
      left - numberWidth,
      width,
      element.scrollLeft,
      Math.max(0, element.clientWidth - numberWidth),
    );
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const cursor = selected === null ? null : { row: selected, col: cursorCol };
    const pageRows = Math.floor(height / ROW_HEIGHT);
    const action = keyAction(e, cursor, rows.length, shown.length, pageRows, pendingG.current);
    pendingG.current = action.type === "pending";
    switch (action.type) {
      case "move":
        e.preventDefault();
        setCursorCol(action.cursor.col);
        onSelect?.(action.cursor.row);
        reveal(action.cursor);
        break;
      case "open":
        e.preventDefault();
        onOpen?.(action.row);
        break;
      case "pending":
        e.preventDefault();
        break;
      case "none":
        break;
    }
  };

  const startResize = (index: number, e: React.PointerEvent<HTMLElement>) => {
    e.preventDefault();
    e.stopPropagation();
    const handle = e.currentTarget;
    const startX = e.clientX;
    const startWidth = index === NUMBER_COLUMN ? numberWidth : (widths[index] ?? 0);
    handle.setPointerCapture?.(e.pointerId);
    const move = (event: PointerEvent) => {
      setResized((r) => ({ ...r, [index]: resizedWidth(startWidth, event.clientX - startX) }));
    };
    const up = (event: PointerEvent) => {
      handle.releasePointerCapture?.(event.pointerId);
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  };

  /** Back to the fitted width. */
  const fitColumn = (index: number) =>
    setResized((r) => {
      const { [index]: _, ...rest } = r;
      return rest;
    });

  const grip = (index: number, testId: string) => (
    <span
      className="grid-resize"
      aria-hidden="true"
      data-testid={testId}
      onPointerDown={(e) => startResize(index, e)}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => {
        e.stopPropagation();
        fitColumn(index);
      }}
    />
  );

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the grid takes vim-like keys to move the cursor.
    <div
      ref={scroller}
      className="grid"
      // biome-ignore lint/a11y/noNoninteractiveTabindex: focusable so it can take those keys.
      tabIndex={0}
      onKeyDown={onKeyDown}
      onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
    >
      <table className="grid-table" aria-rowcount={rows.length + 1} style={{ width: totalWidth }}>
        <thead className="grid-header">
          <tr className="grid-row" style={{ gridTemplateColumns: template }}>
            <th scope="col" className="grid-number" aria-label="Row number">
              {grip(NUMBER_COLUMN, "resize-number")}
            </th>
            {shown.map((index, position) => {
              const column = columns[index] as ResultColumn;
              const sorted = sort?.column === index ? sort : null;
              return (
                <th
                  key={index}
                  scope="col"
                  title={column.dataType || undefined}
                  aria-sort={sorted ? (sorted.descending ? "descending" : "ascending") : undefined}
                  className={onSort ? "grid-sortable" : undefined}
                  draggable
                  onDragStart={(e) => {
                    dragFrom.current = position;
                    e.dataTransfer?.setData("text/plain", column.name);
                  }}
                  onDragOver={(e) => e.preventDefault()}
                  onDrop={(e) => {
                    e.preventDefault();
                    if (dragFrom.current !== null) {
                      setOrder(moveColumn(shown, dragFrom.current, position));
                    }
                    dragFrom.current = null;
                  }}
                  onClick={() => onSort?.(index)}
                >
                  <span className="grid-header-name">{column.name}</span>
                  {sorted && (
                    <span className="grid-sort" aria-hidden="true">
                      {sorted.descending ? "▼" : "▲"}
                    </span>
                  )}
                  {grip(index, `resize-${index}`)}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody className="grid-body" style={{ height: rows.length * ROW_HEIGHT }}>
          {rows.slice(start, end).map((row, offset) => {
            const rowIndex = start + offset;
            const classes = ["grid-row"];
            if (rowIndex % 2 === 1) {
              classes.push("grid-row--alt");
            }
            if (rowIndex === selected) {
              classes.push("grid-row--selected");
            }
            return (
              <tr
                key={rowIndex}
                className={classes.join(" ")}
                aria-rowindex={rowIndex + 2}
                aria-selected={rowIndex === selected}
                style={{ top: rowIndex * ROW_HEIGHT, gridTemplateColumns: template }}
                onClick={(e) => {
                  const col = (e.target as HTMLElement).closest("td")?.dataset.col;
                  if (col !== undefined) {
                    setCursorCol(Number(col));
                  }
                  onSelect?.(rowIndex);
                }}
                onDoubleClick={() => onOpen?.(rowIndex)}
              >
                <th scope="row" className="grid-number">
                  {rowIndex + 1}
                </th>
                {shown.map((index, position) => {
                  const column = columns[index];
                  const cell = row[index] ?? null;
                  const text = display(cell);
                  const cursor = rowIndex === selected && position === cursorCol;
                  return (
                    <td
                      key={index}
                      className={`${cellClass(cell, column)}${cursor ? " cell--cursor" : ""}`}
                      title={cell !== null && text.length > 40 ? cell : undefined}
                      data-col={position}
                    >
                      {text}
                    </td>
                  );
                })}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
