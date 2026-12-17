import { afterEach, describe, expect, it, vi } from "vitest";
import { describeError, installErrorForwarding } from "./errorForwarding";

describe("describeError", () => {
  it("prefers the stack of an Error", () => {
    const err = new Error("boom");
    expect(describeError(err)).toBe(err.stack);
  });

  it("falls back to name and message without a stack", () => {
    const err = new TypeError("bad");
    err.stack = undefined;
    expect(describeError(err)).toBe("TypeError: bad");
  });

  it("passes strings through", () => {
    expect(describeError("plain")).toBe("plain");
  });

  it("serializes other values", () => {
    expect(describeError({ code: 7 })).toBe('{"code":7}');
    expect(describeError(undefined)).toBe("undefined");
  });

  it("survives values that cannot be serialized", () => {
    const cyclic: Record<string, unknown> = {};
    cyclic.self = cyclic;
    expect(describeError(cyclic)).toBe("[object Object]");
  });
});

describe("installErrorForwarding", () => {
  let uninstall: (() => void) | undefined;
  afterEach(() => {
    uninstall?.();
    uninstall = undefined;
    vi.restoreAllMocks();
  });

  function rejectionEvent(reason: unknown) {
    const event = new Event("unhandledrejection") as PromiseRejectionEvent;
    Object.defineProperty(event, "reason", { value: reason });
    return event;
  }

  it("forwards uncaught errors", () => {
    const log = vi.fn().mockResolvedValue(undefined);
    uninstall = installErrorForwarding(window, log);
    window.dispatchEvent(new ErrorEvent("error", { message: "kaputt" }));
    expect(log).toHaveBeenCalledWith("error", "uncaught error: kaputt");
  });

  it("uses the error object when present", () => {
    const log = vi.fn().mockResolvedValue(undefined);
    uninstall = installErrorForwarding(window, log);
    const error = new Error("inner");
    window.dispatchEvent(new ErrorEvent("error", { message: "outer", error }));
    expect(log).toHaveBeenCalledWith("error", `uncaught error: ${error.stack}`);
  });

  it("forwards unhandled rejections", () => {
    const log = vi.fn().mockResolvedValue(undefined);
    uninstall = installErrorForwarding(window, log);
    window.dispatchEvent(rejectionEvent("nope"));
    expect(log).toHaveBeenCalledWith("error", "unhandled promise rejection: nope");
  });

  it("forwards content security policy violations", () => {
    const log = vi.fn().mockResolvedValue(undefined);
    uninstall = installErrorForwarding(window, log);
    const violation = (blockedURI: string, violatedDirective: string) => {
      const event = new Event("securitypolicyviolation");
      Object.assign(event, { blockedURI, violatedDirective });
      return event;
    };
    window.dispatchEvent(violation("https://evil.example/x.js", "script-src-elem"));
    window.dispatchEvent(violation("", "style-src-attr"));
    expect(log.mock.calls).toEqual([
      ["error", "content security policy blocked https://evil.example/x.js (script-src-elem)"],
      ["error", "content security policy blocked inline content (style-src-attr)"],
    ]);
  });

  it("stops forwarding after uninstall", () => {
    const log = vi.fn().mockResolvedValue(undefined);
    installErrorForwarding(window, log)();
    window.dispatchEvent(new ErrorEvent("error", { message: "late" }));
    expect(log).not.toHaveBeenCalled();
  });

  it("reports forwarding failures to the console only", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => {});
    const log = vi.fn().mockRejectedValue(new Error("ipc down"));
    uninstall = installErrorForwarding(window, log);
    window.dispatchEvent(new ErrorEvent("error", { message: "x" }));
    await vi.waitFor(() => expect(consoleError).toHaveBeenCalled());
    expect(log).toHaveBeenCalledTimes(1);
  });
});
