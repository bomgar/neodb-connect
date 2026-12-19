import { describe, expect, it } from "vitest";
import type { ConstraintInfo, IndexInfo, TreeNode } from "../backend";
import { defaultChildren, summary } from "../test/treeBackend";
import {
  type ChildState,
  childKey,
  connectionKey,
  constraintDetail,
  detailOf,
  flatten,
  indexDetail,
  isWithin,
  labelOf,
  refOf,
} from "./model";

const nodes: TreeNode[] = [
  { kind: "sqlFolder", connectionId: "a", count: 2 },
  { kind: "sqlFile", connectionId: "a", name: "q.sql", path: "/q.sql" },
  { kind: "schema", connectionId: "a", name: "public", isDefault: false },
  { kind: "group", connectionId: "a", schema: "public", relationKind: "view", count: 3 },
  {
    kind: "relation",
    connectionId: "a",
    schema: "public",
    name: "users",
    relationKind: "table",
    indexable: true,
  },
  { kind: "folder", connectionId: "a", schema: "public", relation: "users", folder: "columns" },
  { kind: "folder", connectionId: "a", schema: "public", relation: "users", folder: "indexes" },
  {
    kind: "folder",
    connectionId: "a",
    schema: "public",
    relation: "users",
    folder: "constraints",
  },
  {
    kind: "column",
    name: "id",
    dataType: "int",
    nullable: false,
    primaryKey: true,
    foreignKey: false,
  },
  { kind: "index", ...index() },
  { kind: "constraint", ...constraint() },
  { kind: "constraint", ...constraint({ name: null, constraintKind: "check", columns: [] }) },
  { kind: "message", text: "nothing here", error: false },
];

function constraint(overrides: Partial<ConstraintInfo> = {}): ConstraintInfo {
  return {
    name: "users_pkey",
    constraintKind: "primaryKey",
    columns: ["id"],
    references: null,
    definition: null,
    ...overrides,
  };
}

function index(overrides: Partial<IndexInfo> = {}): IndexInfo {
  return {
    name: "users_pkey",
    columns: ["id"],
    unique: true,
    primaryKey: true,
    constraint: true,
    method: "btree",
    partial: false,
    predicate: null,
    ...overrides,
  };
}

describe("tree model", () => {
  it("builds unique keys per node kind", () => {
    const keys = nodes.map((n, i) => childKey("c:a", n, i));
    expect(keys).toEqual([
      "c:a/sql",
      "c:a/f:q.sql",
      "c:a/s:public",
      "c:a/g:view",
      "c:a/r:users",
      "c:a/d:columns",
      "c:a/d:indexes",
      "c:a/d:constraints",
      "c:a/col:id",
      "c:a/i:users_pkey",
      "c:a/k:primaryKey:users_pkey",
      "c:a/k:check:11",
      "c:a/m:12",
    ]);
    expect(connectionKey("a")).toBe("c:a");
  });

  it("derives refs for expandable nodes only", () => {
    expect(nodes.map(refOf)).toEqual([
      { kind: "sqlFolder", connectionId: "a" },
      null,
      { kind: "schema", connectionId: "a", schema: "public" },
      { kind: "group", connectionId: "a", schema: "public", relationKind: "view" },
      {
        kind: "relation",
        connectionId: "a",
        schema: "public",
        relation: "users",
        relationKind: "table",
        indexable: true,
      },
      { kind: "folder", connectionId: "a", schema: "public", relation: "users", folder: "columns" },
      { kind: "folder", connectionId: "a", schema: "public", relation: "users", folder: "indexes" },
      {
        kind: "folder",
        connectionId: "a",
        schema: "public",
        relation: "users",
        folder: "constraints",
      },
      null,
      null,
      null,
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
      "Columns",
      "Indexes",
      "Constraints",
      "id",
      "users_pkey",
      "users_pkey",
      "check",
      "nothing here",
    ]);
    expect(
      labelOf({ kind: "group", connectionId: "a", schema: "s", relationKind: "table", count: 1 }),
    ).toBe("Tables");
    expect(nodes.map(detailOf)).toEqual([
      "2",
      null,
      null,
      "3",
      null,
      null,
      null,
      null,
      "int not null",
      "id · primary key",
      "id · primary key",
      "",
      null,
    ]);
    const column = {
      kind: "column",
      name: "x",
      dataType: "text",
      nullable: true,
      primaryKey: false,
      foreignKey: false,
    } as const;
    expect(detailOf(column)).toBe("text");
    expect(detailOf({ ...column, foreignKey: true })).toBe("text · foreign key");
  });

  it("marks the active database, the only one that expands", () => {
    const active: TreeNode = { kind: "database", connectionId: "a", name: "app", active: true };
    const other: TreeNode = { kind: "database", connectionId: "a", name: "old", active: false };
    expect(childKey("c:a", active, 0)).toBe("c:a/db:app");
    expect(refOf(active)).toEqual({ kind: "database", connectionId: "a", database: "app" });
    expect(refOf(other)).toBeNull();
    expect([active, other].map(labelOf)).toEqual(["app", "old"]);
    expect([active, other].map(detailOf)).toEqual(["active", null]);
  });

  it("describes indexes by columns and markers", () => {
    const plain = { primaryKey: false, unique: false, constraint: false };
    expect(indexDetail(index({ ...plain, columns: ["a", "b"] }))).toBe("a, b");
    expect(indexDetail(index({ ...plain, unique: true }))).toBe("id · unique");
    expect(indexDetail(index({ ...plain, unique: true, constraint: true }))).toBe(
      "id · unique constraint",
    );
    expect(
      indexDetail(
        index({ ...plain, method: "gin", partial: true, predicate: "deleted_at IS NULL" }),
      ),
    ).toBe("id · gin · where deleted_at IS NULL");
    expect(indexDetail(index({ ...plain, method: null, partial: true, columns: [] }))).toBe(
      "partial",
    );
  });

  it("describes constraints by columns, target or condition", () => {
    expect(constraintDetail(constraint({ columns: ["a", "b"] }))).toBe("a, b · primary key");
    expect(constraintDetail(constraint({ name: null, columns: ["a", "b"] }))).toBe("a, b");
    expect(constraintDetail(constraint({ name: "u", constraintKind: "unique" }))).toBe(
      "id · unique",
    );
    const target = { schema: null, table: "t", columns: [], onDelete: null, onUpdate: null };
    const fk = (references: ConstraintInfo["references"]) =>
      constraintDetail(constraint({ constraintKind: "foreignKey", columns: ["x"], references }));
    expect(fk(target)).toBe("x → t");
    expect(
      fk({ schema: "shop", table: "t", columns: ["a"], onDelete: "cascade", onUpdate: "set null" }),
    ).toBe("x → shop.t(a) · on delete cascade · on update set null");
    expect(fk(null)).toBe("x");
    expect(
      constraintDetail(
        constraint({ name: "c", constraintKind: "check", columns: [], definition: "(x > 0)" }),
      ),
    ).toBe("check (x > 0)");
    expect(
      constraintDetail(
        constraint({ name: null, constraintKind: "check", columns: [], definition: "(x > 0)" }),
      ),
    ).toBe("(x > 0)");
    expect(
      constraintDetail(
        constraint({
          name: "e",
          constraintKind: "exclusion",
          definition: "USING gist (r WITH &&)",
        }),
      ),
    ).toBe("exclude USING gist (r WITH &&)");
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
