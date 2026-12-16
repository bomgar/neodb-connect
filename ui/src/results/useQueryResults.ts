import { useCallback, useEffect, useReducer } from "react";
import {
  cancelQuery,
  fetchResultPage,
  onQueryEvent,
  type Page,
  type QueryEvent,
  type SingleResult,
  sortResult,
} from "../backend";
import { EMPTY_RESULTS, type ResultsState, resultsReducer, type SortOrder } from "./model";

/** Where results come from (the backend; a fake in tests). */
export type ResultsSource = {
  subscribe: (handler: (event: QueryEvent) => void) => Promise<() => void>;
  fetch: (connectionId: string, resultId: number) => Promise<Page>;
  cancel: (connectionId: string) => Promise<void>;
  sort: (
    connectionId: string,
    sql: string,
    column: number | null,
    descending: boolean,
  ) => Promise<SingleResult>;
};

const backendSource: ResultsSource = {
  subscribe: onQueryEvent,
  fetch: fetchResultPage,
  cancel: cancelQuery,
  sort: sortResult,
};

export type QueryResults = {
  state: ResultsState;
  select: (path: string | null, index: number) => void;
  loadMore: (runId: number, index: number, connectionId: string, resultId: number) => void;
  cancel: (connectionId: string) => void;
  /** Re-runs a statement of a run sorted (`null`: unsorted). */
  sort: (
    runId: number,
    index: number,
    connectionId: string,
    sql: string,
    sort: SortOrder | null,
  ) => void;
};

/** Collects query results per buffer from the backend's events. */
export function useQueryResults(source: ResultsSource = backendSource): QueryResults {
  const [state, dispatch] = useReducer(resultsReducer, EMPTY_RESULTS);

  useEffect(() => {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    source
      .subscribe((event) => {
        if (active) {
          dispatch({ type: "event", event });
        }
      })
      .then((unlisten) => {
        if (active) {
          unsubscribe = unlisten;
        } else {
          unlisten();
        }
      })
      .catch(() => {});
    return () => {
      active = false;
      unsubscribe?.();
    };
  }, [source]);

  const select = useCallback(
    (path: string | null, index: number) => dispatch({ type: "select", path, index }),
    [],
  );

  const loadMore = useCallback(
    (runId: number, index: number, connectionId: string, resultId: number) => {
      dispatch({ type: "loadingMore", runId, index });
      source
        .fetch(connectionId, resultId)
        .then((page) => dispatch({ type: "pageLoaded", runId, index, page }))
        .catch((err: unknown) =>
          dispatch({ type: "pageFailed", runId, index, message: String(err) }),
        );
    },
    [source],
  );

  const cancel = useCallback(
    (connectionId: string) => {
      source.cancel(connectionId).catch(() => {});
    },
    [source],
  );

  const sort = useCallback(
    (runId: number, index: number, connectionId: string, sql: string, order: SortOrder | null) => {
      dispatch({ type: "sortStarted", runId, index });
      source
        .sort(connectionId, sql, order?.column ?? null, order?.descending ?? false)
        .then((result) => dispatch({ type: "sorted", runId, index, sort: order, result }))
        .catch((err: unknown) =>
          dispatch({ type: "sortFailed", runId, index, message: String(err) }),
        );
    },
    [source],
  );

  return { state, select, loadMore, cancel, sort };
}
