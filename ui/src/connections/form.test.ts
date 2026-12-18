import { describe, expect, it } from "vitest";
import {
  type ConnectionForm,
  emptyForm,
  formFromDetails,
  idError,
  passwordChange,
  testPassword,
  toConfig,
  validate,
} from "./form";

const pg = (patch: Partial<ConnectionForm> = {}): ConnectionForm => ({
  ...emptyForm(),
  id: "local",
  user: "me",
  ...patch,
});

describe("connection form", () => {
  it("validates ids like the backend", () => {
    expect(idError("prod-db.1_x")).toBeUndefined();
    expect(idError("")).toBe("required");
    expect(idError(".x")).toContain("start");
    expect(idError("a/b")).toContain("only");
    expect(idError("x".repeat(65))).toContain("64");
  });

  it("validates postgres and sqlite fields", () => {
    expect(validate(pg())).toEqual({});
    expect(validate(pg({ host: " ", port: "0", user: "" }))).toEqual({
      host: "required",
      port: "1–65535",
      user: "required",
    });
    expect(validate(pg({ port: "5432.5" })).port).toBeDefined();
    expect(validate(pg({ passwordKind: "env", envVar: "" })).envVar).toBe("required");
    expect(validate({ ...emptyForm(), id: "f", engine: "sqlite", path: "" })).toEqual({
      path: "required",
    });
  });

  it("builds configs", () => {
    expect(toConfig(pg({ name: " ", database: "" }))).toEqual({
      name: null,
      engine: {
        engine: "postgres",
        host: "localhost",
        port: 5432,
        database: "me",
        user: "me",
        sslMode: "prefer",
        password: { kind: "keyring" },
      },
    });
    const env = toConfig(pg({ name: "Local", passwordKind: "env", envVar: " PGPASS " }));
    expect(env.name).toBe("Local");
    expect(env.engine).toMatchObject({ password: { kind: "env", var: "PGPASS" } });
    expect(toConfig(pg({ passwordKind: "none" })).engine).toMatchObject({
      password: { kind: "none" },
    });
    expect(toConfig(pg({ passwordKind: "prompt" })).engine).toMatchObject({
      password: { kind: "prompt" },
    });
    expect(toConfig({ ...emptyForm(), id: "f", engine: "sqlite", path: " app.db " })).toEqual({
      name: null,
      engine: { engine: "sqlite", path: "app.db" },
    });
  });

  it("round-trips details into a form", () => {
    const details = {
      id: "local",
      hasStoredPassword: true,
      config: toConfig(
        pg({ name: "N", port: "6543", passwordKind: "env", envVar: "X", sslMode: "require" }),
      ),
    };
    const form = formFromDetails(details);
    expect(form).toMatchObject({
      id: "local",
      name: "N",
      port: "6543",
      envVar: "X",
      sslMode: "require",
    });
    expect(toConfig(form)).toEqual(details.config);
    const sqlite = formFromDetails({
      id: "f",
      hasStoredPassword: false,
      config: { name: null, engine: { engine: "sqlite", path: "a.db" } },
    });
    expect(sqlite).toMatchObject({ engine: "sqlite", path: "a.db", name: "" });
  });

  it("decides password changes", () => {
    expect(passwordChange(pg({ password: "pw" }), false)).toEqual({ action: "set", value: "pw" });
    expect(passwordChange(pg(), true)).toEqual({ action: "keep" });
    expect(passwordChange(pg({ clearStoredPassword: true }), true)).toEqual({ action: "clear" });
    expect(passwordChange(pg({ passwordKind: "env", envVar: "X" }), true)).toEqual({
      action: "clear",
    });
    expect(passwordChange(pg({ passwordKind: "none" }), false)).toEqual({ action: "keep" });
    // Asking instead of the keychain removes the stored password; a typed one is kept in memory.
    expect(passwordChange(pg({ passwordKind: "prompt" }), true)).toEqual({ action: "clear" });
    expect(passwordChange(pg({ passwordKind: "prompt", password: "pw" }), true)).toEqual({
      action: "remember",
      value: "pw",
    });
    expect(passwordChange(pg({ passwordKind: "prompt" }), false)).toEqual({ action: "keep" });
    expect(passwordChange({ ...emptyForm(), engine: "sqlite", path: "a" }, true)).toEqual({
      action: "clear",
    });
  });

  it("uses a typed password for tests with the keychain and asking sources", () => {
    expect(testPassword(pg({ password: "pw" }))).toBe("pw");
    expect(testPassword(pg())).toBeNull();
    expect(testPassword(pg({ passwordKind: "env", envVar: "X", password: "pw" }))).toBeNull();
    expect(testPassword(pg({ passwordKind: "prompt", password: "pw" }))).toBe("pw");
    // Not typed: the backend asks for it.
    expect(testPassword(pg({ passwordKind: "prompt" }))).toBeNull();
  });
});
