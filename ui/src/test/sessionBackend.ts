import type { SessionState, TransactionEnd } from "../backend";
import type { SessionBackend } from "../session/useSessionState";

export function sessionState(overrides: Partial<SessionState> = {}): SessionState {
  return {
    connectionId: "pg",
    label: "Local PG",
    database: "shop",
    autoCommit: true,
    transaction: "idle",
    ...overrides,
  };
}

/**
 * A session backend over an in-memory map; `failEnd` makes ending a
 * transaction fail with that message.
 */
export function fakeSessionBackend(initial: SessionState[] = [sessionState()]) {
  const states = new Map(initial.map((s) => [s.connectionId, s]));
  const handlers = new Set<(state: SessionState) => void>();
  const calls: string[] = [];
  let failEnd: string | null = null;
  const stateOf = (id: string) => states.get(id) ?? sessionState({ connectionId: id, label: id });
  const change = (id: string, patch: Partial<SessionState>) => {
    const next = { ...stateOf(id), ...patch };
    states.set(id, next);
    return next;
  };
  const backend: SessionBackend = {
    get: (id) => Promise.resolve(stateOf(id)),
    subscribe: (handler) => {
      handlers.add(handler);
      return Promise.resolve(() => handlers.delete(handler));
    },
    setAutoCommit: (id, enabled) => {
      calls.push(`autoCommit ${id} ${enabled}`);
      return Promise.resolve(change(id, { autoCommit: enabled }));
    },
    end: (id, end: TransactionEnd) => {
      calls.push(`${end} ${id}`);
      if (failEnd) {
        return Promise.reject(failEnd);
      }
      return Promise.resolve(change(id, { transaction: "idle" }));
    },
  };
  return {
    backend,
    calls,
    /** Changes a state and publishes it as an event. */
    push: (id: string, patch: Partial<SessionState>) => {
      const next = change(id, patch);
      for (const handler of handlers) {
        handler(next);
      }
    },
    failEnd: (message: string | null) => {
      failEnd = message;
    },
    subscribers: () => handlers.size,
  };
}
