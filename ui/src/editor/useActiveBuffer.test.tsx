import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ActiveBuffer } from "../backend";
import { type ActiveBufferSource, NO_BUFFER, useActiveBuffer } from "./useActiveBuffer";

const report: ActiveBuffer = { path: "/w/report.sql", connectionId: "local" };

function source(initial: ActiveBuffer) {
  let handler: ((b: ActiveBuffer) => void) | undefined;
  let unsubscribed = false;
  const src: ActiveBufferSource = {
    get: () => Promise.resolve(initial),
    subscribe: (h) => {
      handler = h;
      return Promise.resolve(() => {
        unsubscribed = true;
      });
    },
  };
  return { src, push: (b: ActiveBuffer) => handler?.(b), unsubscribed: () => unsubscribed };
}

describe("useActiveBuffer", () => {
  it("fetches the current buffer and follows changes", async () => {
    const s = source(report);
    const { result, unmount } = renderHook(() => useActiveBuffer(s.src));
    expect(result.current).toEqual(NO_BUFFER);
    await waitFor(() => expect(result.current).toEqual(report));
    act(() => s.push(NO_BUFFER));
    expect(result.current).toEqual(NO_BUFFER);
    unmount();
    expect(s.unsubscribed()).toBe(true);
  });

  it("prefers events over a slower fetch and survives a broken backend", async () => {
    let resolve: (b: ActiveBuffer) => void = () => {};
    let handler: ((b: ActiveBuffer) => void) | undefined;
    const slow: ActiveBufferSource = {
      get: () =>
        new Promise((r) => {
          resolve = r;
        }),
      subscribe: (h) => {
        handler = h;
        return Promise.resolve(() => {});
      },
    };
    const { result } = renderHook(() => useActiveBuffer(slow));
    await waitFor(() => expect(handler).toBeDefined());
    act(() => handler?.(report));
    await act(async () => resolve(NO_BUFFER));
    expect(result.current).toEqual(report);

    const broken: ActiveBufferSource = {
      get: () => Promise.reject("x"),
      subscribe: () => Promise.reject("no ipc"),
    };
    const { result: brokenResult } = renderHook(() => useActiveBuffer(broken));
    await act(async () => {});
    expect(brokenResult.current).toEqual(NO_BUFFER);
  });

  it("unsubscribes when unmounted before subscribing finished", async () => {
    let finish: (u: () => void) => void = () => {};
    let unsubscribed = false;
    const pending: ActiveBufferSource = {
      get: () => Promise.resolve(report),
      subscribe: () =>
        new Promise((r) => {
          finish = r;
        }),
    };
    const { unmount } = renderHook(() => useActiveBuffer(pending));
    unmount();
    await act(async () =>
      finish(() => {
        unsubscribed = true;
      }),
    );
    expect(unsubscribed).toBe(true);
  });
});
