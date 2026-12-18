import type { ConnectionSummary, IndexInfo, NodeRef, TreeNode } from "../backend";

/** What a row shows: a connection or one of its descendants. */
export type RowItem =
  { type: "connection"; connection: ConnectionSummary } | { type: "node"; node: TreeNode };

/** A visible row of the flattened tree. */
export type Row = {
  key: string;
  parentKey: string | null;
  level: number;
  item: RowItem;
  /** Where to load children from; null for leaves. */
  ref: NodeRef | null;
  expanded: boolean;
  label: string;
  detail: string | null;
};

/** State of a node's children. */
export type ChildState =
  | { status: "loading" }
  | { status: "loaded"; nodes: TreeNode[] }
  | { status: "error"; message: string };

export function connectionKey(id: string): string {
  return `c:${id}`;
}

/** Key of a child node, unique among its siblings and prefixed by its parent. */
export function childKey(parentKey: string, node: TreeNode, index: number): string {
  switch (node.kind) {
    case "sqlFolder":
      return `${parentKey}/sql`;
    case "sqlFile":
      return `${parentKey}/f:${node.name}`;
    case "database":
      return `${parentKey}/db:${node.name}`;
    case "schema":
      return `${parentKey}/s:${node.name}`;
    case "group":
      return `${parentKey}/g:${node.relationKind}`;
    case "relation":
      return `${parentKey}/r:${node.name}`;
    case "folder":
      return `${parentKey}/d:${node.folder}`;
    case "column":
      return `${parentKey}/col:${node.name}`;
    case "index":
      return `${parentKey}/i:${node.name}`;
    case "message":
      return `${parentKey}/m:${index}`;
  }
}

/** Where a node's children come from (null for leaves). */
export function refOf(node: TreeNode): NodeRef | null {
  switch (node.kind) {
    case "sqlFolder":
      return { kind: "sqlFolder", connectionId: node.connectionId };
    case "database":
      // Only the active database expands: the others are switched to first.
      return node.active
        ? { kind: "database", connectionId: node.connectionId, database: node.name }
        : null;
    case "schema":
      return { kind: "schema", connectionId: node.connectionId, schema: node.name };
    case "group":
      return {
        kind: "group",
        connectionId: node.connectionId,
        schema: node.schema,
        relationKind: node.relationKind,
      };
    case "relation":
      return {
        kind: "relation",
        connectionId: node.connectionId,
        schema: node.schema,
        relation: node.name,
        indexable: node.indexable,
      };
    case "folder":
      return {
        kind: "folder",
        connectionId: node.connectionId,
        schema: node.schema,
        relation: node.relation,
        folder: node.folder,
      };
    case "sqlFile":
    case "column":
    case "index":
    case "message":
      return null;
  }
}

export function labelOf(node: TreeNode): string {
  switch (node.kind) {
    case "sqlFolder":
      return "SQL files";
    case "group":
      return node.relationKind === "table" ? "Tables" : "Views";
    case "folder":
      return node.folder === "columns" ? "Columns" : "Indexes";
    case "message":
      return node.text;
    case "sqlFile":
    case "database":
    case "schema":
    case "relation":
    case "column":
    case "index":
      return node.name;
  }
}

export function detailOf(node: TreeNode): string | null {
  switch (node.kind) {
    case "sqlFolder":
    case "group":
      return String(node.count);
    case "column":
      return `${node.dataType}${node.nullable ? "" : " not null"}`;
    case "database":
      return node.active ? "active" : null;
    case "schema":
      return node.isDefault ? "default" : null;

    case "index":
      return indexDetail(node);
    default:
      return null;
  }
}

/** An index's columns and markers, e.g. `lower(name), id · unique · gin · where x > 0`. */
export function indexDetail(index: IndexInfo): string {
  const parts = [index.columns.join(", ")];
  if (index.primaryKey) {
    parts.push("primary key");
  } else if (index.unique) {
    parts.push(index.constraint ? "unique constraint" : "unique");
  }
  if (index.method !== null && index.method !== "btree") {
    parts.push(index.method);
  }
  if (index.partial) {
    parts.push(index.predicate === null ? "partial" : `where ${index.predicate}`);
  }
  return parts.filter((part) => part !== "").join(" · ");
}

/** Is `key` the given ancestor or one of its descendants? */
export function isWithin(key: string, ancestor: string): boolean {
  return key === ancestor || key.startsWith(`${ancestor}/`);
}

/** The visible rows: connections and the loaded children of expanded nodes. */
export function flatten(
  connections: ConnectionSummary[],
  expanded: ReadonlySet<string>,
  children: ReadonlyMap<string, ChildState>,
): Row[] {
  const rows: Row[] = [];
  const addChildren = (parentKey: string, level: number) => {
    const state = children.get(parentKey);
    if (state?.status !== "loaded") {
      return;
    }
    state.nodes.forEach((node, index) => {
      const key = childKey(parentKey, node, index);
      const ref = refOf(node);
      const isExpanded = ref !== null && expanded.has(key);
      rows.push({
        key,
        parentKey,
        level,
        item: { type: "node", node },
        ref,
        expanded: isExpanded,
        label: labelOf(node),
        detail: detailOf(node),
      });
      if (isExpanded) {
        addChildren(key, level + 1);
      }
    });
  };
  for (const connection of connections) {
    const key = connectionKey(connection.id);
    const usable = connection.configError === null;
    const isExpanded = usable && expanded.has(key);
    rows.push({
      key,
      parentKey: null,
      level: 1,
      item: { type: "connection", connection },
      ref: usable ? { kind: "connection", connectionId: connection.id } : null,
      expanded: isExpanded,
      label: connection.label,
      detail: connection.engine,
    });
    if (isExpanded) {
      addChildren(key, 2);
    }
  }
  return rows;
}
