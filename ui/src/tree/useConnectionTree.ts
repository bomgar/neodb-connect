import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  type ConnectionSummary,
  connectionChildren,
  disconnectConnection,
  listConnections,
  type NodeRef,
  onConnectionsChanged,
  type TreeNode,
} from "../backend";
import { describeError } from "../errorForwarding";
import { type ChildState, connectionKey, flatten, isWithin, type Row } from "./model";

export type TreeBackend = {
  list: () => Promise<ConnectionSummary[]>;
  children: (node: NodeRef) => Promise<TreeNode[]>;
  disconnect: (id: string) => Promise<void>;
  onChanged: (handler: () => void) => Promise<() => void>;
};

export const defaultTreeBackend: TreeBackend = {
  list: listConnections,
  children: connectionChildren,
  disconnect: disconnectConnection,
  onChanged: onConnectionsChanged,
};

/**
 * State of the connection tree. Children load lazily: any expanded, visible node
 * without cached children is loaded. Refreshing therefore only drops cache
 * entries; whatever is expanded reloads itself.
 */
export function useConnectionTree(backend: TreeBackend = defaultTreeBackend) {
  const [connections, setConnections] = useState<ConnectionSummary[] | null>(null);
  const [listError, setListError] = useState<string | null>(null);
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [children, setChildren] = useState<ReadonlyMap<string, ChildState>>(new Map());
  const [selected, setSelected] = useState<string | null>(null);
  // Bumped whenever a key's cache entry is dropped, so late results are ignored.
  const generations = useRef(new Map<string, number>());
  const active = useRef(true);

  const reloadList = useCallback(() => {
    backend.list().then(
      (list) => {
        if (active.current) {
          setConnections(list);
          setListError(null);
        }
      },
      (err: unknown) => active.current && setListError(describeError(err)),
    );
  }, [backend]);

  /** Drops cached children for keys matching `predicate` (they reload if expanded). */
  const invalidate = useCallback((predicate: (key: string) => boolean) => {
    setChildren((current) => {
      const next = new Map(current);
      for (const key of current.keys()) {
        if (predicate(key)) {
          next.delete(key);
          generations.current.set(key, (generations.current.get(key) ?? 0) + 1);
        }
      }
      return next;
    });
  }, []);

  const rows: Row[] = useMemo(
    () => flatten(connections ?? [], expanded, children),
    [connections, expanded, children],
  );

  // Load children of expanded rows that have none cached.
  useEffect(() => {
    for (const row of rows) {
      if (!row.expanded || !row.ref || children.has(row.key)) {
        continue;
      }
      const key = row.key;
      const generation = generations.current.get(key) ?? 0;
      setChildren((current) => new Map(current).set(key, { status: "loading" }));
      const isConnection = row.item.type === "connection";
      const settle = (state: ChildState) => {
        if (active.current && (generations.current.get(key) ?? 0) === generation) {
          setChildren((current) => new Map(current).set(key, state));
        }
        if (isConnection) {
          // Expanding a connection connects: show its new status.
          reloadList();
        }
      };
      backend.children(row.ref).then(
        (nodes) => settle({ status: "loaded", nodes }),
        (err: unknown) => settle({ status: "error", message: describeError(err) }),
      );
    }
  }, [rows, children, backend, reloadList]);

  useEffect(() => {
    active.current = true;
    reloadList();
    let unlisten: (() => void) | undefined;
    backend
      .onChanged(() => {
        reloadList();
        // Files may have changed: refresh connection roots and SQL folders.
        invalidate((key) => /^c:[^/]+$/.test(key) || key.endsWith("/sql"));
      })
      .then((u) => {
        if (active.current) {
          unlisten = u;
        } else {
          u();
        }
      })
      .catch(() => {});
    return () => {
      active.current = false;
      unlisten?.();
    };
  }, [backend, reloadList, invalidate]);

  const setOpen = useCallback((row: Row, open: boolean) => {
    if (!row.ref) {
      return;
    }
    setExpanded((current) => {
      const next = new Set(current);
      if (open) {
        next.add(row.key);
      } else {
        next.delete(row.key);
      }
      return next;
    });
  }, []);

  const refreshConnection = useCallback(
    (id: string) => {
      invalidate((key) => isWithin(key, connectionKey(id)));
      reloadList();
    },
    [invalidate, reloadList],
  );

  const disconnect = useCallback(
    (id: string) => {
      const root = connectionKey(id);
      backend
        .disconnect(id)
        .catch(() => {})
        .finally(() => {
          setExpanded((current) => new Set([...current].filter((k) => !isWithin(k, root))));
          invalidate((key) => isWithin(key, root));
          reloadList();
        });
    },
    [backend, invalidate, reloadList],
  );

  return {
    rows,
    loaded: connections !== null,
    listError,
    children,
    selected,
    select: setSelected,
    expand: (row: Row) => setOpen(row, true),
    collapse: (row: Row) => setOpen(row, false),
    toggle: (row: Row) => setOpen(row, !row.expanded),
    refreshConnection,
    disconnect,
    reload: reloadList,
  };
}

export type ConnectionTreeState = ReturnType<typeof useConnectionTree>;
