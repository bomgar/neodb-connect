# 0012. Autocommit, and cancellation repeated until the run stops

- Status: Accepted
- Date: 2026-12-16

## Context

A query tool needs predictable transaction behaviour and reliable cancellation.

## Decision

- **Autocommit:** every statement commits on its own; explicit `BEGIN`/`COMMIT`
  works because the buffer's connection keeps its session.
- **Cancel is repeated until the run stops**, and the execution connection is
  opened before a run starts: a cancel landing before the connection existed, or
  between two statements, used to be lost (found by a flaky CI test).
- Cancel is available from a keymap, the command, and the result toolbar.

## Consequences

- No transaction UI yet (#16).
