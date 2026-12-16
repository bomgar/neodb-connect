import { useEffect, useMemo, useRef, useState } from "react";
import type { Cell, ResultColumn } from "../backend";
import {
  cellClass,
  columnWidths,
  display,
  ROW_HEIGHT,
  rowNumberWidth,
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
};

/** Height used before the container has been measured (and in jsdom). */
const FALLBACK_HEIGHT = 400;

/** A virtualized table: only the rows in view are in the DOM. */
export function ResultGrid({ columns, rows, more, loadingMore, onLoadMore }: ResultGridProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(FALLBACK_HEIGHT);
  const widths = useMemo(() => columnWidths(columns, rows), [columns, rows]);
  const numberWidth = rowNumberWidth(rows.length);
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

  return (
    <div ref={scroller} className="grid" onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}>
      <table className="grid-table" aria-rowcount={rows.length + 1} style={{ width: totalWidth }}>
        <thead className="grid-header">
          <tr className="grid-row" style={{ gridTemplateColumns: template }}>
            <th scope="col" className="grid-number" aria-label="Row number" />
            {columns.map((column, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: column names may repeat.
              <th key={i} scope="col" title={column.dataType || undefined}>
                {column.name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="grid-body" style={{ height: rows.length * ROW_HEIGHT }}>
          {rows.slice(start, end).map((row, offset) => {
            const index = start + offset;
            return (
              <tr
                key={index}
                className={index % 2 === 1 ? "grid-row grid-row--alt" : "grid-row"}
                aria-rowindex={index + 2}
                style={{ top: index * ROW_HEIGHT, gridTemplateColumns: template }}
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
