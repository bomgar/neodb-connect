import { useEffect, useState } from "react";
import {
  endTransaction,
  getSessionState,
  onSessionState,
  type SessionState,
  setAutoCommit,
  type TransactionEnd,
} from "../backend";

/** Session states of connections and what changes them (mockable in tests). */
export type SessionBackend = {
  get: (connectionId: string) => Promise<SessionState>;
  subscribe: (handler: (state: SessionState) => void) => Promise<() => void>;
  setAutoCommit: (connectionId: string, enabled: boolean) => Promise<SessionState>;
  end: (connectionId: string, end: TransactionEnd) => Promise<SessionState>;
};

export const defaultSessionBackend: SessionBackend = {
  get: getSessionState,
  subscribe: onSessionState,
  setAutoCommit,
  end: endTransaction,
};

/**
 * Follows the session state of one connection (subscribe first, then fetch);
 * `null` without a connection or until it is known. The setter applies a state
 * returned by an action at once (the event follows anyway).
 */
export function useSessionState(
  connectionId: string | null,
  backend: SessionBackend = defaultSessionBackend,
): [SessionState | null, (state: SessionState) => void] {
  const [state, setState] = useState<SessionState | null>(null);
  useEffect(() => {
    setState(null);
    if (!connectionId) {
      return;
    }
    let active = true;
    let sawEvent = false;
    let unsubscribe: (() => void) | undefined;
    backend
      .subscribe((next) => {
        if (active && next.connectionId === connectionId) {
          sawEvent = true;
          setState(next);
        }
      })
      .then((unlisten) => {
        if (!active) {
          unlisten();
          return;
        }
        unsubscribe = unlisten;
        return backend.get(connectionId).then((current) => {
          if (active && !sawEvent) {
            setState(current);
          }
        });
      })
      .catch(() => {});
    return () => {
      active = false;
      unsubscribe?.();
    };
  }, [connectionId, backend]);
  const apply = (next: SessionState) => {
    if (next.connectionId === connectionId) {
      setState(next);
    }
  };
  return [state, apply];
}
