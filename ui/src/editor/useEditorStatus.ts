import { useEffect, useState } from "react";
import { type EditorStatus, getEditorStatus, onEditorStatus } from "../backend";
import { describeError } from "../errorForwarding";

export type EditorStatusSource = {
  get: () => Promise<EditorStatus>;
  subscribe: (handler: (status: EditorStatus) => void) => Promise<() => void>;
};

const backendSource: EditorStatusSource = { get: getEditorStatus, subscribe: onEditorStatus };

/**
 * Tracks the embedded Neovim's status. Subscribes before fetching so no change is
 * missed; once an event arrived, the (possibly older) fetched value is ignored.
 */
export function useEditorStatus(source: EditorStatusSource = backendSource): EditorStatus {
  const [status, setStatus] = useState<EditorStatus>({ state: "starting" });
  useEffect(() => {
    let active = true;
    let sawEvent = false;
    let unsubscribe: (() => void) | undefined;
    const fail = (err: unknown) => {
      if (active) {
        setStatus({ state: "failed", message: `cannot reach backend: ${describeError(err)}` });
      }
    };
    source
      .subscribe((next) => {
        sawEvent = true;
        if (active) {
          setStatus(next);
        }
      })
      .then((unlisten) => {
        if (!active) {
          unlisten();
          return;
        }
        unsubscribe = unlisten;
        return source.get().then((current) => {
          if (active && !sawEvent) {
            setStatus(current);
          }
        });
      })
      .catch(fail);
    return () => {
      active = false;
      unsubscribe?.();
    };
  }, [source]);
  return status;
}
