import { useEffect, useMemo, useRef, useState } from "react";
import type { Cell, ResultColumn } from "../backend";
import {
  cellClass,
  columnWidths,
  display,
  ROW_HEIGHT,
  resizedWidth,
  rowNumberWidth,
  scrollToRow,
  shouldFetchMore,
  visibleRange,
} from "./grid";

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
  /** Double-click or Enter on a row. */
  onOpen?: (index: number) => void;
};

/** Key of the row-number column in the resized widths. */
const NUMBER_COLUMN = -1;

/** Height used before the container has been measured (and in jsdom). */
const FALLBACK_HEIGHT = 400;

/**
 * A virtualized table: only the rows in view are in the DOM. Column widths fit
 * the content and can be dragged; give the grid a new `key` for a new result.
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
}: ResultGridProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(FALLBACK_HEIGHT);
  // Widths the user dragged, by column index.
  const [resized, setResized] = useState<Record<number, number>>({});
  const fitted = useMemo(() => columnWidths(columns, rows), [columns, rows]);
  const widths = fitted.map((w, i) => resized[i] ?? w);
  // The row-number column grows with the row count unless the user resized it.
  const numberWidth = resized[NUMBER_COLUMN] ?? rowNumberWidth(rows.length);
  const totalWidth = numberWidth + widths.reduce((a, b) => a + b, 0);
  const template = `${numberWidth}px ${widths.map((w) => `${w}px`).join(" ")}`;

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

  const { start, end } = visibleRange(scrollTop, height, rows.length);

  useEffect(() => {
    if (more && !loadingMore && shouldFetchMore(end, rows.length)) {
      onLoadMore();
    }
  }, [more, loadingMore, end, rows.length, onLoadMore]);

  const reveal = (index: number) => {
    const element = scroller.current;
    if (!element) {
      return;
    }
    const next = scrollToRow(index, element.scrollTop, element.clientHeight || height);
    if (next !== element.scrollTop) {
      element.scrollTop = next;
      setScrollTop(next);
    }
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (rows.length === 0) {
      return;
    }
    const current = selected ?? -1;
    let next: number;
    switch (e.key) {
      case "ArrowDown":
        next = Math.min(rows.length - 1, current + 1);
        break;
      case "ArrowUp":
        next = Math.max(0, current - 1);
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = rows.length - 1;
        break;
      case "Enter":
        if (selected !== null) {
          e.preventDefault();
          onOpen?.(selected);
        }
        return;
      default:
        return;
    }
    e.preventDefault();
    onSelect?.(next);
    reveal(next);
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

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the grid takes arrow keys to move the selection.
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
              <span
                className="grid-resize"
                aria-hidden="true"
                data-testid="resize-number"
                onPointerDown={(e) => startResize(NUMBER_COLUMN, e)}
                onDoubleClick={() => fitColumn(NUMBER_COLUMN)}
              />
            </th>
            {columns.map((column, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: column names may repeat.
              <th key={i} scope="col" title={column.dataType || undefined}>
                {column.name}
                <span
                  className="grid-resize"
                  aria-hidden="true"
                  data-testid={`resize-${i}`}
                  onPointerDown={(e) => startResize(i, e)}
                  onDoubleClick={() => fitColumn(i)}
                />
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="grid-body" style={{ height: rows.length * ROW_HEIGHT }}>
          {rows.slice(start, end).map((row, offset) => {
            const index = start + offset;
            const classes = ["grid-row"];
            if (index % 2 === 1) {
              classes.push("grid-row--alt");
            }
            if (index === selected) {
              classes.push("grid-row--selected");
            }
            return (
              <tr
                key={index}
                className={classes.join(" ")}
                aria-rowindex={index + 2}
                aria-selected={index === selected}
                style={{ top: index * ROW_HEIGHT, gridTemplateColumns: template }}
                onClick={() => onSelect?.(index)}
                onDoubleClick={() => onOpen?.(index)}
              >
                <th scope="row" className="grid-number">
                  {index + 1}
                </th>
                {columns.map((column, i) => {
                  const cell = row[i] ?? null;
                  const text = display(cell);
                  return (
                    <td
                      // biome-ignore lint/suspicious/noArrayIndexKey: column names may repeat.
                      key={i}
                      className={cellClass(cell, column)}
                      title={cell !== null && text.length > 40 ? cell : undefined}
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
