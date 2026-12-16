import { useEffect, useState } from "react";
import { type ActiveBuffer, getActiveBuffer, onActiveBuffer } from "../backend";

export type ActiveBufferSource = {
  get: () => Promise<ActiveBuffer>;
  subscribe: (handler: (buffer: ActiveBuffer) => void) => Promise<() => void>;
};

const backendSource: ActiveBufferSource = { get: getActiveBuffer, subscribe: onActiveBuffer };

export const NO_BUFFER: ActiveBuffer = { path: null, connectionId: null };

/** Follows the buffer shown in Neovim (subscribe first, then fetch). */
export function useActiveBuffer(source: ActiveBufferSource = backendSource): ActiveBuffer {
  const [buffer, setBuffer] = useState<ActiveBuffer>(NO_BUFFER);
  useEffect(() => {
    let active = true;
    let sawEvent = false;
    let unsubscribe: (() => void) | undefined;
    source
      .subscribe((next) => {
        sawEvent = true;
        if (active) {
          setBuffer(next);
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
            setBuffer(current);
          }
        });
      })
      .catch(() => {});
    return () => {
      active = false;
      unsubscribe?.();
    };
  }, [source]);
  return buffer;
}
