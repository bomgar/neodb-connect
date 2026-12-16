import { act } from "@testing-library/react";
import type { Page, QueryEvent, ResultColumn, SingleResult } from "../backend";
import type { ResultsSource } from "../results/useQueryResults";

/** A controllable results source for tests. */
export function fakeResultsSource() {
  let handler: ((event: QueryEvent) => void) | undefined;
  const fetches: { connectionId: string; resultId: number }[] = [];
  const cancels: string[] = [];
  const sorts: { connectionId: string; sql: string; column: number | null; descending: boolean }[] =
    [];
  let sortResults: (SingleResult | Error)[] = [];
  let pages: (Page | Error)[] = [];
  let unsubscribed = 0;
  const source: ResultsSource = {
    subscribe: (h) => {
      handler = h;
      return Promise.resolve(() => {
        unsubscribed += 1;
      });
    },
    fetch: (connectionId, resultId) => {
      fetches.push({ connectionId, resultId });
      const next = pages.shift() ?? { rows: [], more: false };
      return next instanceof Error ? Promise.reject(next) : Promise.resolve(next);
    },
    cancel: (connectionId) => {
      cancels.push(connectionId);
      return Promise.resolve();
    },
    sort: (connectionId, sql, column, descending) => {
      sorts.push({ connectionId, sql, column, descending });
      const next = sortResults.shift() ?? {
        outcome: { type: "rows", columns: [], page: { rows: [], more: false } },
        resultId: null,
        elapsedMs: 0,
      };
      return next instanceof Error ? Promise.reject(next) : Promise.resolve(next);
    },
  };
  return {
    source,
    push: (...events: QueryEvent[]) =>
      act(() => {
        for (const event of events) {
          handler?.(event);
        }
      }),
    queuePages: (...next: (Page | Error)[]) => {
      pages = pages.concat(next);
    },
    queueSorts: (...next: (SingleResult | Error)[]) => {
      sortResults = sortResults.concat(next);
    },
    fetches,
    cancels,
    sorts,
    unsubscribedCount: () => unsubscribed,
  };
}

export const NUMBER_COLUMN: ResultColumn = { name: "n", dataType: "int4", kind: "number" };
export const TEXT_COLUMN: ResultColumn = { name: "name", dataType: "text", kind: "text" };

/** Rows `[["1"], ["2"], ...]` from `from` to `to` inclusive. */
export function numberRows(from: number, to: number): string[][] {
  return Array.from({ length: to - from + 1 }, (_, i) => [String(from + i)]);
}
