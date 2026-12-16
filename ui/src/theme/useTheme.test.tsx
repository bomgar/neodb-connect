import { act, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { Theme } from "../backend";
import { applyTheme, cssVar, type ThemeSource, useTheme } from "./useTheme";

function Harness({ source, root }: { source: ThemeSource; root: HTMLElement }) {
  useTheme(source, root);
  return null;
}

function fakeSource(initial: Theme) {
  let handler: ((theme: Theme) => void) | undefined;
  let unsubscribed = 0;
  const source: ThemeSource = {
    get: () => Promise.resolve(initial),
    subscribe: (h) => {
      handler = h;
      return Promise.resolve(() => {
        unsubscribed += 1;
      });
    },
  };
  return { source, push: (t: Theme) => act(() => handler?.(t)), unsubscribed: () => unsubscribed };
}

describe("theme", () => {
  it("names CSS variables after tokens", () => {
    expect(cssVar("menu_selection")).toBe("--color-menu-selection");
    expect(cssVar("fg")).toBe("--color-fg");
  });

  it("applies tokens and the color scheme, dropping stale tokens", () => {
    const root = document.createElement("div");
    const applied = applyTheme(
      { scheme: "dark", tokens: { fg: "#ffffff", accent: "#c4a7e7" } },
      root,
    );
    expect(root.style.getPropertyValue("--color-fg")).toBe("#ffffff");
    expect(root.style.getPropertyValue("color-scheme")).toBe("dark");
    applyTheme({ scheme: null, tokens: { fg: "#000000" } }, root, applied);
    expect(root.style.getPropertyValue("--color-fg")).toBe("#000000");
    expect(root.style.getPropertyValue("--color-accent")).toBe("");
    expect(root.style.getPropertyValue("color-scheme")).toBe("");
  });

  it("loads the current theme and follows changes until unmounted", async () => {
    const root = document.createElement("div");
    const fake = fakeSource({ scheme: null, tokens: { accent: "#abcdef" } });
    const view = render(<Harness source={fake.source} root={root} />);
    await act(() => Promise.resolve());
    expect(root.style.getPropertyValue("--color-accent")).toBe("#abcdef");
    fake.push({ scheme: "light", tokens: { accent: "#123456", surface: "#ffffff" } });
    expect(root.style.getPropertyValue("--color-accent")).toBe("#123456");
    expect(root.style.getPropertyValue("color-scheme")).toBe("light");
    view.unmount();
    expect(fake.unsubscribed()).toBe(1);
  });

  it("does not let the initial fetch override a newer event", async () => {
    const root = document.createElement("div");
    let resolveGet: ((t: Theme) => void) | undefined;
    let handler: ((t: Theme) => void) | undefined;
    const source: ThemeSource = {
      get: () =>
        new Promise((r) => {
          resolveGet = r;
        }),
      subscribe: (h) => {
        handler = h;
        return Promise.resolve(() => {});
      },
    };
    render(<Harness source={source} root={root} />);
    await act(() => Promise.resolve());
    act(() => handler?.({ scheme: "dark", tokens: { fg: "#eeeeee" } }));
    await act(async () => resolveGet?.({ scheme: null, tokens: { fg: "#111111" } }));
    expect(root.style.getPropertyValue("--color-fg")).toBe("#eeeeee");
  });

  it("unsubscribes when unmounted before subscribing finished", async () => {
    let resolve: ((u: () => void) => void) | undefined;
    let late = 0;
    const source: ThemeSource = {
      get: () => Promise.resolve({ scheme: null, tokens: {} }),
      subscribe: () =>
        new Promise((r) => {
          resolve = r;
        }),
    };
    const view = render(<Harness source={source} root={document.createElement("div")} />);
    view.unmount();
    resolve?.(() => {
      late += 1;
    });
    await act(() => Promise.resolve());
    expect(late).toBe(1);
  });
});
