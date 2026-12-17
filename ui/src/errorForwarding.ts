import { type LogLevel, logToBackend } from "./backend";

type Log = (level: LogLevel, message: string) => Promise<void>;

/** Turns anything thrown into a readable message, preferring the stack trace. */
export function describeError(reason: unknown): string {
  if (reason instanceof Error) {
    return reason.stack ?? `${reason.name}: ${reason.message}`;
  }
  if (typeof reason === "string") {
    return reason;
  }
  try {
    return JSON.stringify(reason) ?? String(reason);
  } catch {
    return String(reason);
  }
}

/**
 * Forwards uncaught errors and unhandled promise rejections to the backend log.
 * Returns a function that removes the listeners.
 */
export function installErrorForwarding(target: Window = window, log: Log = logToBackend) {
  const forward = (message: string) => {
    log("error", message).catch((err: unknown) => {
      // Never forward forwarding failures: that could loop.
      console.error("failed to forward error to backend", err);
    });
  };
  const onError = (event: ErrorEvent) => {
    forward(`uncaught error: ${describeError(event.error ?? event.message)}`);
  };
  const onRejection = (event: PromiseRejectionEvent) => {
    forward(`unhandled promise rejection: ${describeError(event.reason)}`);
  };
  // Something the content security policy blocked: a bug in the app (or an
  // injection attempt), worth seeing in the log.
  const onViolation = (event: SecurityPolicyViolationEvent) => {
    forward(
      `content security policy blocked ${event.blockedURI || "inline content"} (${event.violatedDirective})`,
    );
  };
  target.addEventListener("error", onError);
  target.addEventListener("unhandledrejection", onRejection);
  target.addEventListener("securitypolicyviolation", onViolation);
  return () => {
    target.removeEventListener("error", onError);
    target.removeEventListener("unhandledrejection", onRejection);
    target.removeEventListener("securitypolicyviolation", onViolation);
  };
}
