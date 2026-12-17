import type {
  Cell,
  Page,
  QueryEvent,
  ResultColumn,
  RunStatus,
  SingleResult,
  StatementResult,
} from "../backend";

/** How a result is sorted: by a column of the query (0-based). */
export type SortOrder = { column: number; descending: boolean };

/** The next sort when a column header is clicked: ascending → descending → none. */
export function nextSort(current: SortOrder | null, column: number): SortOrder | null {
  if (current?.column !== column) {
    return { column, descending: false };
  }
  return current.descending ? null : { column, descending: true };
}

/** One statement of a run, as the panel shows it. */
export type StatementState = {
  sql: string;
  /** It only reads: sorting and export (which run it again) are offered. */
  readOnly: boolean;
  status: "pending" | "running" | "done" | "error" | "cancelled";
  elapsedMs: number | null;
  /** Set for statements that produced a result set. */
  columns: ResultColumn[] | null;
  rows: Cell[][];
  /** More rows can be fetched with `resultId`. */
  more: boolean;
  /** Rows a data-modifying statement returned beyond the kept ones. */
  rowsDropped: number | null;
  resultId: number | null;
  loadingMore: boolean;
  /** Error message (status `error`) or why loading more failed. */
  message: string | null;
  /** Command and rows affected, for statements without a result set. */
  command: string | null;
  rowsAffected: number | null;
  /** The current sort (results re-run sorted by the database). */
  sort: SortOrder | null;
  /** A sorted re-run is in progress. */
  sorting: boolean;
};

export type RunState = {
  runId: number;
  connectionId: string;
  status: "running" | RunStatus;
  statements: StatementState[];
  /** Index of the shown statement. */
  selected: number;
  /** Why a later run of the buffer did not start (shown briefly). */
  rejection: string | null;
};

/** What the panel shows for one buffer: its last run, or why it did not start. */
export type BufferResults =
  { kind: "run"; run: RunState } | { kind: "rejected"; connectionId: string; message: string };

export type ResultsState = {
  /** By buffer path (`""` for buffers without a file). */
  buffers: Record<string, BufferResults>;
  /** Which buffer each run belongs to. */
  runs: Record<number, string>;
};

export const EMPTY_RESULTS: ResultsState = { buffers: {}, runs: {} };

export function bufferKey(path: string | null): string {
  return path ?? "";
}

function pending(sql: string, readOnly: boolean): StatementState {
  return {
    sql,
    readOnly,
    status: "pending",
    elapsedMs: null,
    columns: null,
    rows: [],
    more: false,
    rowsDropped: null,
    resultId: null,
    loadingMore: false,
    message: null,
    command: null,
    rowsAffected: null,
    sort: null,
    sorting: false,
  };
}

function finished(
  statement: StatementState,
  result: StatementResult,
  elapsedMs: number,
): StatementState {
  const base = { ...statement, elapsedMs };
  switch (result.type) {
    case "error":
      return { ...base, status: "error", message: result.message };
    case "cancelled":
      return { ...base, status: "cancelled" };
    case "ok": {
      const outcome = result.outcome;
      if (outcome.type === "rows") {
        return {
          ...base,
          status: "done",
          columns: outcome.columns,
          rows: outcome.page.rows,
          more: outcome.page.more && result.resultId !== null,
          rowsDropped: outcome.page.rowsDropped ?? null,
          resultId: result.resultId,
        };
      }
      return {
        ...base,
        status: "done",
        command: outcome.command,
        rowsAffected: outcome.rowsAffected,
      };
    }
  }
}

type Action =
  | { type: "event"; event: QueryEvent }
  | { type: "select"; path: string | null; index: number }
  | { type: "dismissRejection"; path: string | null }
  | { type: "loadingMore"; runId: number; index: number }
  | { type: "pageLoaded"; runId: number; index: number; page: Page }
  | { type: "pageFailed"; runId: number; index: number; message: string }
  | { type: "sortStarted"; runId: number; index: number }
  | {
      type: "sorted";
      runId: number;
      index: number;
      sort: SortOrder | null;
      result: SingleResult;
    }
  | { type: "sortFailed"; runId: number; index: number; message: string };

/** Applies `update` to a statement of a run, if that run is still shown. */
function updateStatement(
  state: ResultsState,
  runId: number,
  index: number,
  update: (
    statement: StatementState,
    run: RunState,
  ) => Partial<RunState> & {
    statement: StatementState;
  },
): ResultsState {
  const key = state.runs[runId];
  if (key === undefined) {
    return state;
  }
  const shown = state.buffers[key];
  if (shown?.kind !== "run" || shown.run.runId !== runId) {
    return state;
  }
  const statement = shown.run.statements[index];
  if (!statement) {
    return state;
  }
  const { statement: next, ...runChanges } = update(statement, shown.run);
  const statements = shown.run.statements.map((s, i) => (i === index ? next : s));
  return {
    ...state,
    buffers: {
      ...state.buffers,
      [key]: { kind: "run", run: { ...shown.run, ...runChanges, statements } },
    },
  };
}

function updateRun(
  state: ResultsState,
  runId: number,
  update: (run: RunState) => RunState,
): ResultsState {
  const key = state.runs[runId];
  const shown = key === undefined ? undefined : state.buffers[key];
  if (key === undefined || shown?.kind !== "run" || shown.run.runId !== runId) {
    return state;
  }
  return {
    ...state,
    buffers: { ...state.buffers, [key]: { kind: "run", run: update(shown.run) } },
  };
}

/** Stops paging the statement whose open result is `resultId`. */
function closeResult(state: ResultsState, resultId: number, message: string): ResultsState {
  for (const [key, shown] of Object.entries(state.buffers)) {
    if (shown.kind !== "run") {
      continue;
    }
    const index = shown.run.statements.findIndex((s) => s.resultId === resultId);
    if (index >= 0) {
      const statements = shown.run.statements.map((s, i) =>
        i === index ? { ...s, more: false, resultId: null, loadingMore: false, message } : s,
      );
      return {
        ...state,
        buffers: { ...state.buffers, [key]: { kind: "run", run: { ...shown.run, statements } } },
      };
    }
  }
  return state;
}

/** The last statement with a result set, else the last statement. */
function lastResultSet(statements: StatementState[]): number {
  for (let i = statements.length - 1; i >= 0; i--) {
    if (statements[i]?.columns !== null) {
      return i;
    }
  }
  return Math.max(0, statements.length - 1);
}

function applyEvent(state: ResultsState, event: QueryEvent): ResultsState {
  switch (event.type) {
    case "runStarted": {
      const key = bufferKey(event.path);
      const run: RunState = {
        runId: event.runId,
        connectionId: event.connectionId,
        status: "running",
        statements: event.statements.map((sql, i) => pending(sql, event.readOnly[i] ?? false)),
        selected: 0,
        rejection: null,
      };
      return {
        buffers: { ...state.buffers, [key]: { kind: "run", run } },
        runs: { ...state.runs, [event.runId]: key },
      };
    }
    case "statementStarted":
      return updateStatement(state, event.runId, event.index, (statement) => ({
        statement: { ...statement, status: "running" },
        selected: event.index,
      }));
    case "statementFinished":
      return updateStatement(state, event.runId, event.index, (statement, run) => ({
        statement: finished(statement, event.result, event.elapsedMs),
        // A failure is what the user needs to see.
        selected: event.result.type === "error" ? event.index : run.selected,
      }));
    case "runFinished":
      return updateRun(state, event.runId, (run) => ({
        ...run,
        status: event.status,
        selected: event.status === "completed" ? lastResultSet(run.statements) : run.selected,
      }));
    case "resultClosed":
      return closeResult(state, event.resultId, event.message);
    case "runRejected": {
      const key = bufferKey(event.path);
      const shown = state.buffers[key];
      // A run still going on stays (its events keep coming); the rejection is a notice.
      if (shown?.kind === "run" && shown.run.status === "running") {
        return {
          ...state,
          buffers: {
            ...state.buffers,
            [key]: { kind: "run", run: { ...shown.run, rejection: event.message } },
          },
        };
      }
      return {
        ...state,
        buffers: {
          ...state.buffers,
          [bufferKey(event.path)]: {
            kind: "rejected",
            connectionId: event.connectionId,
            message: event.message,
          },
        },
      };
    }
  }
}

export function resultsReducer(state: ResultsState, action: Action): ResultsState {
  switch (action.type) {
    case "sortStarted":
      return updateStatement(state, action.runId, action.index, (statement) => ({
        statement: { ...statement, sorting: true, message: null },
      }));
    case "sorted":
      return updateStatement(state, action.runId, action.index, (statement) => ({
        statement: {
          ...finished(
            statement,
            { type: "ok", outcome: action.result.outcome, resultId: action.result.resultId },
            action.result.elapsedMs,
          ),
          loadingMore: false,
          message: null,
          sort: action.sort,
          sorting: false,
        },
      }));
    case "sortFailed":
      return updateStatement(state, action.runId, action.index, (statement) => ({
        statement: { ...statement, sorting: false, message: action.message },
      }));
    case "event":
      return applyEvent(state, action.event);
    case "select": {
      const key = bufferKey(action.path);
      const shown = state.buffers[key];
      if (shown?.kind !== "run" || !shown.run.statements[action.index]) {
        return state;
      }
      return {
        ...state,
        buffers: {
          ...state.buffers,
          [key]: { kind: "run", run: { ...shown.run, selected: action.index } },
        },
      };
    }
    case "dismissRejection": {
      const key = bufferKey(action.path);
      const shown = state.buffers[key];
      if (shown?.kind !== "run" || shown.run.rejection === null) {
        return state;
      }
      return {
        ...state,
        buffers: {
          ...state.buffers,
          [key]: { kind: "run", run: { ...shown.run, rejection: null } },
        },
      };
    }
    case "loadingMore":
      return updateStatement(state, action.runId, action.index, (statement) => ({
        statement: { ...statement, loadingMore: true, message: null },
      }));
    case "pageLoaded":
      return updateStatement(state, action.runId, action.index, (statement) => ({
        statement: {
          ...statement,
          rows: statement.rows.concat(action.page.rows),
          // A result the backend closed meanwhile stays complete as loaded.
          more: action.page.more && statement.resultId !== null,
          resultId: action.page.more ? statement.resultId : null,
          loadingMore: false,
        },
      }));
    case "pageFailed":
      return updateStatement(state, action.runId, action.index, (statement) => ({
        statement: {
          ...statement,
          loadingMore: false,
          more: false,
          resultId: null,
          message: action.message,
        },
      }));
  }
}

/** "12 ms", "1.25 s", "2 min 5 s". */
export function formatDuration(ms: number): string {
  if (ms < 1000) {
    return `${Math.round(ms)} ms`;
  }
  if (ms < 60_000) {
    return `${(ms / 1000).toFixed(2)} s`;
  }
  const minutes = Math.floor(ms / 60_000);
  const seconds = Math.round((ms % 60_000) / 1000);
  return `${minutes} min ${seconds} s`;
}

function plural(n: number, word: string): string {
  return `${n.toLocaleString("en-US")} ${word}${n === 1 ? "" : "s"}`;
}

/** One-line summary of a statement for the status line. */
export function summarize(statement: StatementState): string {
  const time = statement.elapsedMs === null ? "" : ` · ${formatDuration(statement.elapsedMs)}`;
  switch (statement.status) {
    case "pending":
      return "Waiting";
    case "running":
      return "Running…";
    case "cancelled":
      return `Cancelled${time}`;
    case "error":
      return `Failed${time}`;
    case "done":
      if (statement.columns !== null) {
        const rows = plural(statement.rows.length, "row");
        if (statement.rowsDropped !== null) {
          const dropped = statement.rowsDropped.toLocaleString("en-US");
          return `${rows} shown, ${dropped} more returned but not kept${time}`;
        }
        return `${statement.more ? `${rows} loaded, more available` : rows}${time}`;
      }
      if (statement.rowsAffected !== null) {
        return `${statement.command}: ${plural(statement.rowsAffected, "row")} affected${time}`;
      }
      return `${statement.command}: done${time}`;
  }
}

/** A short tab label: the statement's first line, cut. */
export function tabLabel(sql: string, index: number): string {
  const first = sql.split("\n")[0]?.trim() ?? "";
  const cut = first.length > 28 ? `${first.slice(0, 27)}…` : first;
  return `${index + 1}: ${cut}`;
}
