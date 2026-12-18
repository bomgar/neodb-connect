import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { NodeRef, TreeNode } from "../backend";
import { defaultChildren, fakeTreeBackend, summary } from "../test/treeBackend";
import type { Row } from "./model";
import { revealKeys, useConnectionTree } from "./useConnectionTree";

function row(rows: Row[], key: string): Row {
  const found = rows.find((r) => r.key === key);
  if (!found) {
    throw new Error(`no row ${key} in ${rows.map((r) => r.key).join(", ")}`);
  }
  return found;
}

describe("useConnectionTree", () => {
  it("lists connections and loads children when expanded", async () => {
    const fake = fakeTreeBackend();
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    expect(result.current.rows.map((r) => r.key)).toEqual(["c:local"]);

    act(() => result.current.expand(row(result.current.rows, "c:local")));
    await waitFor(() => expect(result.current.rows.map((r) => r.key)).toContain("c:local/s:main"));
    expect(fake.calls).toEqual([{ kind: "connection", connectionId: "local" }]);

    act(() => result.current.toggle(row(result.current.rows, "c:local/s:main")));
    await waitFor(() =>
      expect(result.current.rows.map((r) => r.key)).toContain("c:local/s:main/g:table"),
    );

    act(() => result.current.collapse(row(result.current.rows, "c:local")));
    expect(result.current.rows.map((r) => r.key)).toEqual(["c:local"]);
    // Re-expanding uses the cache.
    act(() => result.current.expand(row(result.current.rows, "c:local")));
    expect(fake.calls).toHaveLength(2);
  });

  it("ignores expand on leaves", async () => {
    const fake = fakeTreeBackend([summary("bad", { configError: "broken" })]);
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:bad")));
    expect(result.current.rows[0]?.expanded).toBe(false);
  });

  it("records failures to load children", async () => {
    const fake = fakeTreeBackend([summary("local")], () => Promise.reject("boom"));
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:local")));
    await waitFor(() =>
      expect(result.current.children.get("c:local")).toEqual({ status: "error", message: "boom" }),
    );
  });

  it("reloads connection roots and SQL folders on change events", async () => {
    let files: TreeNode[] = [];
    const fake = fakeTreeBackend([summary("local")], (ref) =>
      Promise.resolve(ref.kind === "sqlFolder" ? files : defaultChildren(ref)),
    );
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:local")));
    await waitFor(() => expect(result.current.rows).toHaveLength(3));
    act(() => result.current.expand(row(result.current.rows, "c:local/sql")));
    await waitFor(() => expect(result.current.children.get("c:local/sql")?.status).toBe("loaded"));
    expect(result.current.rows).toHaveLength(3);

    files = [{ kind: "sqlFile", connectionId: "local", name: "new.sql", path: "/new.sql" }];
    fake.setList([summary("local"), summary("other")]);
    act(() => fake.fireChanged());
    await waitFor(() =>
      expect(result.current.rows.map((r) => r.key)).toContain("c:local/sql/f:new.sql"),
    );
    expect(result.current.rows.map((r) => r.key)).toContain("c:other");
  });

  it("refreshes a connection's subtree", async () => {
    const fake = fakeTreeBackend();
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:local")));
    await waitFor(() => expect(result.current.rows).toHaveLength(3));
    act(() => result.current.refreshConnection("local"));
    await waitFor(() => expect(fake.calls).toHaveLength(2));
    await waitFor(() => expect(result.current.rows).toHaveLength(3));
  });

  it("disconnect collapses the connection and drops its cache", async () => {
    const fake = fakeTreeBackend();
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:local")));
    await waitFor(() => expect(result.current.rows).toHaveLength(3));
    act(() => result.current.disconnect("local"));
    await waitFor(() => expect(result.current.rows).toHaveLength(1));
    expect(fake.disconnected).toEqual(["local"]);
    expect(result.current.children.has("c:local")).toBe(false);
  });

  it("ignores children that arrive after a refresh", async () => {
    const pending: ((nodes: TreeNode[]) => void)[] = [];
    const fake = fakeTreeBackend([summary("local")], () => new Promise((r) => pending.push(r)));
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:local")));
    await waitFor(() => expect(pending).toHaveLength(1));
    act(() => result.current.refreshConnection("local"));
    await waitFor(() => expect(pending).toHaveLength(2));
    await act(async () => pending[0]?.([{ kind: "message", text: "stale", error: false }]));
    expect(result.current.children.get("c:local")).toEqual({ status: "loading" });
    await act(async () => pending[1]?.([{ kind: "message", text: "fresh", error: false }]));
    expect(result.current.rows.map((r) => r.label)).toContain("fresh");
    expect(result.current.rows.map((r) => r.label)).not.toContain("stale");
  });

  it("reports a failing connection list", async () => {
    const fake = fakeTreeBackend();
    fake.backend.list = () => Promise.reject("no dir");
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.listError).toBe("no dir"));
  });

  it("unsubscribes from change events on unmount", async () => {
    const fake = fakeTreeBackend();
    const { result, unmount } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    unmount();
    fake.fireChanged();
  });

  it("reveals a relation: expands its parents and selects it", async () => {
    const fake = fakeTreeBackend();
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() =>
      fake.fireReveal({
        connectionId: "local",
        database: null,
        schema: "main",
        relation: "users",
        kind: "table",
      }),
    );
    const key = "c:local/s:main/g:table/r:users";
    await waitFor(() => expect(result.current.rows.map((r) => r.key)).toContain(key));
    expect(result.current.selected).toBe(key);
    expect(result.current.revealing).toBe(key);
    // The relation itself stays collapsed: its folders are not loaded.
    expect(row(result.current.rows, key).expanded).toBe(false);
    expect(fake.calls.map((c) => c.kind)).not.toContain("relation");
    act(() => result.current.revealDone());
    expect(result.current.revealing).toBeNull();
    expect(
      revealKeys({ connectionId: "c", database: null, schema: "s", relation: "v", kind: "view" }),
    ).toEqual({
      open: ["c:c", "c:c/s:s", "c:c/s:s/g:view"],
      relation: "c:c/s:s/g:view/r:v",
    });
    // PostgreSQL: the schemas are under the active database.
    expect(
      revealKeys({ connectionId: "c", database: "d", schema: "s", relation: "v", kind: "view" }),
    ).toEqual({
      open: ["c:c", "c:c/db:d", "c:c/db:d/s:s", "c:c/db:d/s:s/g:view"],
      relation: "c:c/db:d/s:s/g:view/r:v",
    });
  });

  it("switches databases: drops what was open under the connection, opens the new one", async () => {
    const children = (ref: NodeRef): Promise<TreeNode[]> =>
      Promise.resolve(
        ref.kind === "connection"
          ? [
              { kind: "database", connectionId: "pg", name: "app", active: true },
              { kind: "database", connectionId: "pg", name: "other", active: false },
            ]
          : defaultChildren(ref),
      );
    const fake = fakeTreeBackend([summary("pg", { engine: "postgres" })], children);
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:pg")));
    await waitFor(() => expect(result.current.rows.map((r) => r.key)).toContain("c:pg/db:app"));
    // Only the active database expands.
    expect(row(result.current.rows, "c:pg/db:other").ref).toBeNull();
    act(() => result.current.expand(row(result.current.rows, "c:pg/db:app")));
    await waitFor(() =>
      expect(result.current.rows.map((r) => r.key)).toContain("c:pg/db:app/s:public"),
    );
    const loads = fake.calls.length;
    await act(() => result.current.switchDatabase("pg", "other"));
    expect(fake.switched).toEqual(["pg other"]);
    // The connection reloads; the new database is expanded and selected.
    await waitFor(() => expect(fake.calls.length).toBeGreaterThan(loads));
    expect(fake.calls[loads]).toEqual({ kind: "connection", connectionId: "pg" });
    expect(result.current.selected).toBe("c:pg/db:other");
    await waitFor(() =>
      expect(result.current.rows.map((r) => r.key)).not.toContain("c:pg/db:app/s:public"),
    );
    // A failed switch changes nothing and reports the error.
    fake.failSwitch("no such database");
    await expect(result.current.switchDatabase("pg", "gone")).rejects.toBe("no such database");
  });

  it("refreshes the catalog with the tree", async () => {
    const fake = fakeTreeBackend();
    const { result } = renderHook(() => useConnectionTree(fake.backend));
    await waitFor(() => expect(result.current.loaded).toBe(true));
    act(() => result.current.expand(row(result.current.rows, "c:local")));
    await waitFor(() => expect(fake.calls).toHaveLength(1));
    act(() => result.current.refreshConnection("local"));
    await waitFor(() => expect(fake.calls).toHaveLength(2));
    expect(fake.refreshed).toEqual(["local"]);
  });
});
