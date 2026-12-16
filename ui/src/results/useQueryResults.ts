import { useCallback, useEffect, useReducer } from "react";
import { cancelQuery, fetchResultPage, onQueryEvent, type Page, type QueryEvent } from "../backend";
import { EMPTY_RESULTS, type ResultsState, resultsReducer } from "./model";

/** Where results come from (the backend; a fake in tests). */
export type ResultsSource = {
  subscribe: (handler: (event: QueryEvent) => void) => Promise<() => void>;
  fetch: (connectionId: string, resultId: number) => Promise<Page>;
  cancel: (connectionId: string) => Promise<void>;
};

const backendSource: ResultsSource = {
  subscribe: onQueryEvent,
  fetch: fetchResultPage,
  cancel: cancelQuery,
};

export type QueryResults = {
  state: ResultsState;
  select: (path: string | null, index: number) => void;
  loadMore: (runId: number, index: number, connectionId: string, resultId: number) => void;
  cancel: (connectionId: string) => void;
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

  return { state, select, loadMore, cancel };
}
