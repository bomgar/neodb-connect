import { describe, expect, it } from "vitest";
import type { TreeNode } from "../backend";
import { defaultChildren, summary } from "../test/treeBackend";
import {
  type ChildState,
  childKey,
  connectionKey,
  detailOf,
  flatten,
  isWithin,
  labelOf,
  refOf,
} from "./model";

const nodes: TreeNode[] = [
  { kind: "sqlFolder", connectionId: "a", count: 2 },
  { kind: "sqlFile", connectionId: "a", name: "q.sql", path: "/q.sql" },
  { kind: "schema", connectionId: "a", name: "public", isDefault: false },
  { kind: "group", connectionId: "a", schema: "public", relationKind: "view", count: 3 },
  { kind: "relation", connectionId: "a", schema: "public", name: "users", relationKind: "table" },
  { kind: "column", name: "id", dataType: "int", nullable: false, primaryKey: true },
  { kind: "message", text: "nothing here", error: false },
];

describe("tree model", () => {
  it("builds unique keys per node kind", () => {
    const keys = nodes.map((n, i) => childKey("c:a", n, i));
    expect(keys).toEqual([
      "c:a/sql",
      "c:a/f:q.sql",
      "c:a/s:public",
      "c:a/g:view",
      "c:a/r:users",
      "c:a/col:id",
      "c:a/m:6",
    ]);
    expect(connectionKey("a")).toBe("c:a");
  });

  it("derives refs for expandable nodes only", () => {
    expect(nodes.map(refOf)).toEqual([
      { kind: "sqlFolder", connectionId: "a" },
      null,
      { kind: "schema", connectionId: "a", schema: "public" },
      { kind: "group", connectionId: "a", schema: "public", relationKind: "view" },
      { kind: "relation", connectionId: "a", schema: "public", relation: "users" },
      null,
      null,
    ]);
  });

  it("labels and details nodes", () => {
    expect(nodes.map(labelOf)).toEqual([
      "SQL files",
      "q.sql",
      "public",
      "Views",
      "users",
      "id",
      "nothing here",
    ]);
    expect(
      labelOf({ kind: "group", connectionId: "a", schema: "s", relationKind: "table", count: 1 }),
    ).toBe("Tables");
    expect(nodes.map(detailOf)).toEqual(["2", null, null, "3", null, "int not null", null]);
    expect(
      detailOf({ kind: "column", name: "x", dataType: "text", nullable: true, primaryKey: false }),
    ).toBe("text");
  });

  it("checks key ancestry", () => {
    expect(isWithin("c:a", "c:a")).toBe(true);
    expect(isWithin("c:a/sql", "c:a")).toBe(true);
    expect(isWithin("c:ab", "c:a")).toBe(false);
  });

  it("flattens expanded, loaded nodes in order with levels", () => {
    const connections = [
      summary("a"),
      summary("b"),
      summary("bad", { configError: "broken", engine: null }),
    ];
    const children = new Map<string, ChildState>([
      [
        "c:a",
        { status: "loaded", nodes: defaultChildren({ kind: "connection", connectionId: "a" }) },
      ],
      ["c:a/s:main", { status: "loading" }],
    ]);
    const expanded = new Set(["c:a", "c:a/s:main", "c:bad"]);
    const rows = flatten(connections, expanded, children);
    expect(rows.map((r) => [r.key, r.level, r.expanded])).toEqual([
      ["c:a", 1, true],
      ["c:a/sql", 2, false],
      ["c:a/s:main", 2, true],
      ["c:b", 1, false],
      ["c:bad", 1, false],
    ]);
    expect(rows[0]?.detail).toBe("sqlite");
    expect(rows[4]?.ref).toBeNull();
    expect(rows[1]?.parentKey).toBe("c:a");
  });
});
