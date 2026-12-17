import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { EditorStatus } from "../backend";
import { fakeEditorSource } from "../test/editorSource";
import { type EditorStatusSource, useEditorStatus } from "./useEditorStatus";

const ready: EditorStatus = {
  state: "ready",
  version: "0.13.0",
  nvimPath: "/usr/bin/nvim",
  cwd: "~/w",
  querymoonFlag: true,
};

describe("useEditorStatus", () => {
  it("starts as starting and adopts the fetched status", async () => {
    const fake = fakeEditorSource(ready);
    const { result } = renderHook(() => useEditorStatus(fake.source));
    expect(result.current).toEqual({ state: "starting" });
    await waitFor(() => expect(result.current).toEqual(ready));
  });

  it("follows pushed updates", async () => {
    const fake = fakeEditorSource();
    const { result } = renderHook(() => useEditorStatus(fake.source));
    await waitFor(() => expect(result.current.state).toBe("starting"));
    act(() => fake.push(ready));
    expect(result.current).toEqual(ready);
  });

  it("ignores a stale fetch result once an event arrived", async () => {
    let resolveGet: (s: EditorStatus) => void = () => {};
    let handler: ((s: EditorStatus) => void) | undefined;
    const source: EditorStatusSource = {
      get: () =>
        new Promise((r) => {
          resolveGet = r;
        }),
      subscribe: (h) => {
        handler = h;
        return Promise.resolve(() => {});
      },
    };
    const { result } = renderHook(() => useEditorStatus(source));
    await waitFor(() => expect(handler).toBeDefined());
    act(() => handler?.(ready));
    await act(async () => resolveGet({ state: "starting" }));
    expect(result.current).toEqual(ready);
  });

  it("reports an unreachable backend", async () => {
    const source: EditorStatusSource = {
      get: () => Promise.reject(new Error("unused")),
      subscribe: () => Promise.reject("no ipc"),
    };
    const { result } = renderHook(() => useEditorStatus(source));
    await waitFor(() =>
      expect(result.current).toEqual({ state: "failed", message: "cannot reach backend: no ipc" }),
    );
  });

  it("unsubscribes on unmount", async () => {
    const fake = fakeEditorSource(ready);
    const { result, unmount } = renderHook(() => useEditorStatus(fake.source));
    await waitFor(() => expect(result.current).toEqual(ready));
    unmount();
    expect(fake.unsubscribedCount()).toBe(1);
  });

  it("unsubscribes when unmounted before the subscription resolved", async () => {
    let resolveSubscribe: (u: () => void) => void = () => {};
    let unsubscribed = false;
    const source: EditorStatusSource = {
      get: () => Promise.resolve(ready),
      subscribe: () =>
        new Promise((r) => {
          resolveSubscribe = r;
        }),
    };
    const { unmount } = renderHook(() => useEditorStatus(source));
    unmount();
    await act(async () =>
      resolveSubscribe(() => {
        unsubscribed = true;
      }),
    );
    expect(unsubscribed).toBe(true);
  });
});
