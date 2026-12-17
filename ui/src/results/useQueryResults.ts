import { useCallback, useEffect, useReducer, useState } from "react";
import {
  type Cell,
  cancelExport,
  cancelQuery,
  copyRows,
  copyText,
  type ExportFormat,
  type ExportSummary,
  exportResult,
  fetchResultPage,
  getResultSettings,
  onQueryEvent,
  type Page,
  type QueryEvent,
  type ResultColumn,
  type ResultSettings,
  type SingleResult,
  setResultSettings,
  sortResult,
} from "../backend";
import { EMPTY_RESULTS, type ResultsState, resultsReducer, type SortOrder } from "./model";
import type { CopyPayload } from "./selection";

/** Where results come from (the backend; a fake in tests). */
export type ResultsSource = {
  subscribe: (handler: (event: QueryEvent) => void) => Promise<() => void>;
  fetch: (connectionId: string, resultId: number) => Promise<Page>;
  cancel: (connectionId: string) => Promise<void>;
  sort: (
    runId: number,
    index: number,
    column: number | null,
    descending: boolean,
  ) => Promise<SingleResult>;
  getSettings: () => Promise<ResultSettings>;
  setSettings: (change: Partial<ResultSettings>) => Promise<ResultSettings>;
  copyRows: (
    format: ExportFormat,
    header: boolean,
    columns: ResultColumn[],
    rows: Cell[][],
  ) => Promise<void>;
  copyText: (text: string) => Promise<void>;
  exportResult: typeof exportResult;
  cancelExport: (exportId: number) => Promise<void>;
};

const backendSource: ResultsSource = {
  subscribe: onQueryEvent,
  fetch: fetchResultPage,
  cancel: cancelQuery,
  sort: sortResult,
  getSettings: getResultSettings,
  setSettings: setResultSettings,
  copyRows,
  copyText,
  exportResult,
  cancelExport,
};

/** Defaults until the backend's settings arrive. */
export const DEFAULT_SETTINGS: ResultSettings = { copyFormat: "tsv", header: true };

let nextExportId = 1;

/** An export of a statement's result: going on, or how it ended. */
export type ExportState =
  { status: "running"; id: number; rows: number } | { status: "finished"; message: string };

/** Exports are kept by run and statement (the toolbar may unmount meanwhile). */
export function exportKey(runId: number, index: number): string {
  return `${runId}:${index}`;
}

export type QueryResults = {
  state: ResultsState;
  select: (path: string | null, index: number) => void;
  /** Hides the notice that a run did not start. */
  dismissRejection: (path: string | null) => void;
  loadMore: (runId: number, index: number, connectionId: string, resultId: number) => void;
  cancel: (connectionId: string) => void;
  /** Re-runs a statement of a run sorted (`null`: unsorted). */
  sort: (runId: number, index: number, sort: SortOrder | null) => void;
  /** Copy format and header choice (remembered app-wide). */
  settings: ResultSettings;
  changeSettings: (change: Partial<ResultSettings>) => void;
  /** Puts a selection on the clipboard (rows/columns in the copy format). */
  copy: (payload: CopyPayload) => Promise<void>;
  /** Active and finished exports, by {@link exportKey}. */
  exports: Record<string, ExportState>;
  /**
   * Exports a statement's result (with its current sort) to a file chosen in a
   * save dialog; progress and outcome land in `exports`.
   */
  exportStatement: (request: {
    runId: number;
    index: number;
    format: ExportFormat;
    name: string;
  }) => void;
  cancelExport: (runId: number, index: number) => void;
  /** Forgets how a statement's export ended (its notice was seen). */
  clearExport: (runId: number, index: number) => void;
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

  const dismissRejection = useCallback(
    (path: string | null) => dispatch({ type: "dismissRejection", path }),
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
    (runId: number, index: number, order: SortOrder | null) => {
      dispatch({ type: "sortStarted", runId, index });
      source
        .sort(runId, index, order?.column ?? null, order?.descending ?? false)
        .then((result) => dispatch({ type: "sorted", runId, index, sort: order, result }))
        .catch((err: unknown) =>
          dispatch({ type: "sortFailed", runId, index, message: String(err) }),
        );
    },
    [source],
  );

  const [settings, setSettings] = useState<ResultSettings>(DEFAULT_SETTINGS);
  useEffect(() => {
    let active = true;
    source
      .getSettings()
      .then((loaded) => active && setSettings(loaded))
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [source]);

  const changeSettings = useCallback(
    (change: Partial<ResultSettings>) => {
      setSettings((current) => ({ ...current, ...change }));
      source
        .setSettings(change)
        .then(setSettings)
        .catch(() => {});
    },
    [source],
  );

  const copy = useCallback(
    (payload: CopyPayload) =>
      payload.type === "text"
        ? source.copyText(payload.text)
        : source.copyRows(settings.copyFormat, settings.header, payload.columns, payload.rows),
    [source, settings],
  );

  const [exports, setExports] = useState<Record<string, ExportState>>({});

  const exportStatement = useCallback(
    (request: { runId: number; index: number; format: ExportFormat; name: string }) => {
      const id = nextExportId++;
      const key = exportKey(request.runId, request.index);
      // Only this export's own entry changes: progress messages travel on their
      // own channel and can arrive after it has finished.
      const update = (next: (current: ExportState) => ExportState | undefined) =>
        setExports((all) => {
          const current = all[key];
          if (current?.status !== "running" || current.id !== id) {
            return all;
          }
          const { [key]: _, ...rest } = all;
          const changed = next(current);
          return changed ? { ...rest, [key]: changed } : rest;
        });
      setExports((all) => ({ ...all, [key]: { status: "running", id, rows: 0 } }));
      source
        .exportResult({ ...request, header: settings.header, exportId: id }, (rows) =>
          update((current) => ({ ...current, rows })),
        )
        .then(
          (summary: ExportSummary | null) =>
            update(() =>
              summary
                ? {
                    status: "finished",
                    message: `Exported ${summary.rows.toLocaleString("en-US")} rows to ${summary.path}`,
                  }
                : undefined,
            ),
          (err: unknown) => update(() => ({ status: "finished", message: String(err) })),
        );
    },
    [source, settings],
  );

  const cancelExportOf = useCallback(
    (runId: number, index: number) => {
      const current = exports[exportKey(runId, index)];
      if (current?.status === "running") {
        source.cancelExport(current.id).catch(() => {});
      }
    },
    [source, exports],
  );

  const clearExport = useCallback((runId: number, index: number) => {
    const key = exportKey(runId, index);
    setExports((all) => {
      if (all[key]?.status !== "finished") {
        return all;
      }
      const { [key]: _, ...rest } = all;
      return rest;
    });
  }, []);

  return {
    state,
    select,
    dismissRejection,
    loadMore,
    cancel,
    sort,
    settings,
    changeSettings,
    copy,
    exports,
    exportStatement,
    cancelExport: cancelExportOf,
    clearExport,
  };
}
