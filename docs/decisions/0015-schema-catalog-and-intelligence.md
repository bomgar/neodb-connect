# 0015. Schema catalog, completion, hover and definition

- Status: Accepted
- Date: 2026-12-16

## Context

Completion and hover need the schema of the buffer's connection.

## Decision

- **Catalog loaded at once per connection** (schemas, tables/views with columns:
  type, nullability, key, default, comment; functions; search path) and cached by
  the app. Reloaded **after statements that change the schema** (`CREATE`,
  `ALTER`, `DROP`, …) and by **Refresh** in the connection's context menu (which
  also reloads the tree).
- **Completion leaves filtering to the client:** all candidates for the context
  are returned with a sort order (columns before keywords in expressions, keywords
  first at a statement start) and quoting where needed. `.` triggers member
  completion.
- **Unqualified names** resolve via the search path, then any schema with that name.
- **Go to definition reveals the table in the tree;** it returns the name's own
  position so the cursor stays (a table has no file).
- Formatting is not part of this (#27).
- 2026-12-17: "where needed" means odd characters, upper case (PostgreSQL), or a
  reserved word of the dialect: PostgreSQL's reserved keywords including those
  that can only be function or type names (they cannot be table or column names),
  and all SQLite keywords.

## Consequences

- Changes made outside the app need a Refresh.
