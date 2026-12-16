import type { EditorStatus } from "../backend";
import type { EditorStatusSource } from "../editor/useEditorStatus";

/** A controllable editor status source for tests. */
export function fakeEditorSource(initial: EditorStatus = { state: "starting" }) {
  let handler: ((status: EditorStatus) => void) | undefined;
  let unsubscribed = 0;
  const source: EditorStatusSource = {
    get: () => Promise.resolve(initial),
    subscribe: (h) => {
      handler = h;
      return Promise.resolve(() => {
        unsubscribed += 1;
      });
    },
  };
  return {
    source,
    push: (status: EditorStatus) => handler?.(status),
    unsubscribedCount: () => unsubscribed,
  };
}
