import { useEffect } from "react";
import { onQuitWithTransactions, quitApp, type SessionState } from "../backend";
import type { TransactionGuard } from "./TransactionGuard";

/** Quit requests the backend holds back because of open transactions. */
export type QuitSource = {
  subscribe: (handler: (sessions: SessionState[]) => void) => Promise<() => void>;
  /** Quits again (the backend then saves the editor's files and exits). */
  quit: () => Promise<void>;
};

const backendSource: QuitSource = { subscribe: onQuitWithTransactions, quit: quitApp };

/**
 * When the app is asked to quit with open transactions, asks what to do with
 * them (decision record 0027) and quits once they are ended.
 */
export function useQuitGuard(guard: TransactionGuard, source: QuitSource = backendSource) {
  useEffect(() => {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    source
      .subscribe((sessions) => {
        guard(
          sessions.map((s) => s.connectionId),
          "quitting",
        ).then((go) => {
          if (go && active) {
            source.quit().catch(() => {});
          }
        });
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
  }, [guard, source]);
}
