import type { ConnectionSummary, NodeRef, TreeNode } from "../backend";
import type { TreeBackend } from "../tree/useConnectionTree";

export function summary(id: string, overrides: Partial<ConnectionSummary> = {}): ConnectionSummary {
  return {
    id,
    label: id,
    engine: "sqlite",
    configError: null,
    status: { state: "disconnected" },
    ...overrides,
  };
}

/** Children per node ref kind for one SQLite-like connection. */
export function defaultChildren(ref: NodeRef): TreeNode[] {
  const connectionId = ref.connectionId;
  switch (ref.kind) {
    case "connection":
      return [
        { kind: "sqlFolder", connectionId, count: 1 },
        { kind: "schema", connectionId, name: "main" },
      ];
    case "sqlFolder":
      return [{ kind: "sqlFile", connectionId, name: "report.sql", path: "/w/report.sql" }];
    case "schema":
      return [{ kind: "group", connectionId, schema: ref.schema, relationKind: "table", count: 1 }];
    case "group":
      return [
        {
          kind: "relation",
          connectionId,
          schema: ref.schema,
          name: "users",
          relationKind: "table",
        },
      ];
    case "relation":
      return [
        { kind: "column", name: "id", dataType: "integer", nullable: false, primaryKey: true },
        { kind: "column", name: "name", dataType: "text", nullable: true, primaryKey: false },
      ];
  }
}

/** A controllable tree backend: records calls, lets tests fire change events. */
export function fakeTreeBackend(
  connections: ConnectionSummary[] = [summary("local")],
  children: (ref: NodeRef) => Promise<TreeNode[]> = (ref) => Promise.resolve(defaultChildren(ref)),
) {
  let onChanged: (() => void) | undefined;
  const calls: NodeRef[] = [];
  const disconnected: string[] = [];
  let list = connections;
  const backend: TreeBackend = {
    list: () => Promise.resolve(list),
    children: (ref) => {
      calls.push(ref);
      return children(ref);
    },
    disconnect: (id) => {
      disconnected.push(id);
      return Promise.resolve();
    },
    onChanged: (handler) => {
      onChanged = handler;
      return Promise.resolve(() => {
        onChanged = undefined;
      });
    },
  };
  return {
    backend,
    calls,
    disconnected,
    setList: (next: ConnectionSummary[]) => {
      list = next;
    },
    fireChanged: () => onChanged?.(),
  };
}
