import type { ConnectionConfig, ConnectionDetails, PasswordChange, SslMode } from "../backend";

export type PasswordKind = "keyring" | "prompt" | "none" | "env";

/** Everything the connection dialog edits, as strings where inputs need them. */
export type ConnectionForm = {
  id: string;
  name: string;
  engine: "postgres" | "sqlite";
  host: string;
  port: string;
  database: string;
  user: string;
  sslMode: SslMode;
  passwordKind: PasswordKind;
  envVar: string;
  /** New password: stored in the keychain, or kept in memory for "prompt"; empty keeps the current one. */
  password: string;
  clearStoredPassword: boolean;
  path: string;
};

export type FormErrors = Partial<Record<keyof ConnectionForm, string>>;

export function emptyForm(): ConnectionForm {
  return {
    id: "",
    name: "",
    engine: "postgres",
    host: "localhost",
    port: "5432",
    database: "",
    user: "",
    sslMode: "prefer",
    passwordKind: "keyring",
    envVar: "",
    password: "",
    clearStoredPassword: false,
    path: "",
  };
}

export function formFromDetails(details: ConnectionDetails): ConnectionForm {
  const form = { ...emptyForm(), id: details.id, name: details.config.name ?? "" };
  const engine = details.config.engine;
  if (engine.engine === "sqlite") {
    return { ...form, engine: "sqlite", path: engine.path };
  }
  return {
    ...form,
    engine: "postgres",
    host: engine.host,
    port: String(engine.port),
    database: engine.database,
    user: engine.user,
    sslMode: engine.sslMode,
    passwordKind: engine.password.kind,
    envVar: engine.password.kind === "env" ? engine.password.var : "",
  };
}

/** Same rules as the backend's `ConnectionId`. */
export function idError(id: string): string | undefined {
  if (id === "") {
    return "required";
  }
  if (id.length > 64) {
    return "at most 64 characters";
  }
  if (id.startsWith(".")) {
    return "must not start with '.'";
  }
  if (!/^[A-Za-z0-9._-]+$/.test(id)) {
    return "only letters, digits, '-', '_' and '.'";
  }
  return undefined;
}

/** Field errors; an empty object means the form can be saved. */
export function validate(form: ConnectionForm): FormErrors {
  const errors: FormErrors = {};
  const id = idError(form.id);
  if (id) {
    errors.id = id;
  }
  if (form.engine === "sqlite") {
    if (!form.path.trim()) {
      errors.path = "required";
    }
    return errors;
  }
  if (!form.host.trim()) {
    errors.host = "required";
  }
  const port = Number(form.port);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    errors.port = "1–65535";
  }
  if (!form.user.trim()) {
    errors.user = "required";
  }
  if (form.passwordKind === "env" && !form.envVar.trim()) {
    errors.envVar = "required";
  }
  return errors;
}

/** The config to save or test. Assumes `validate(form)` passed. */
export function toConfig(form: ConnectionForm): ConnectionConfig {
  const name = form.name.trim() || null;
  if (form.engine === "sqlite") {
    return { name, engine: { engine: "sqlite", path: form.path.trim() } };
  }
  const user = form.user.trim();
  return {
    name,
    engine: {
      engine: "postgres",
      host: form.host.trim(),
      port: Number(form.port),
      database: form.database.trim() || user,
      user,
      sslMode: form.sslMode,
      password:
        form.passwordKind === "env"
          ? { kind: "env", var: form.envVar.trim() }
          : { kind: form.passwordKind },
    },
  };
}

/** Whether the form's password field is shown: keychain, or asked and kept until restart. */
export function takesPassword(form: ConnectionForm): boolean {
  return (
    form.engine === "postgres" &&
    (form.passwordKind === "keyring" || form.passwordKind === "prompt")
  );
}

/** How the stored keychain password (or the one kept in memory) changes on save. */
export function passwordChange(form: ConnectionForm, hasStoredPassword: boolean): PasswordChange {
  const usesKeychain = form.engine === "postgres" && form.passwordKind === "keyring";
  if (usesKeychain && form.password !== "") {
    return { action: "set", value: form.password };
  }
  if (form.engine === "postgres" && form.passwordKind === "prompt" && form.password !== "") {
    // Kept in memory until querymoon quits; a stored password is removed.
    return { action: "remember", value: form.password };
  }
  if (hasStoredPassword && (!usesKeychain || form.clearStoredPassword)) {
    // A stored password nobody uses anymore should not linger in the keychain.
    return { action: "clear" };
  }
  return { action: "keep" };
}

/** Password for "Test connection": the typed one, else let the backend resolve it. */
export function testPassword(form: ConnectionForm): string | null {
  return takesPassword(form) && form.password !== "" ? form.password : null;
}
