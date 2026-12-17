# 0013. The database checks the SQL

- Status: Accepted
- Date: 2026-12-16

## Context

Users want errors before running. A parser of our own would disagree with the real
database (dialects, extensions, versions).

## Decision

- **Live checks by the database:** about 500 ms after typing stops, each changed
  statement is **prepared** (PostgreSQL parses and analyses it) or **compiled**
  (SQLite), on the metadata connection. Nothing runs.
- **Syntax errors are errors; everything else is a warning** (a statement may
  depend on earlier statements that have not run yet).
- Results are **cached by statement text**.
- Opening a SQL file **connects automatically**; a failed connect is reported once
  and retried after 30 s at the earliest.
- **Run failures stay** on their statement (moving with it) until it is edited or
  run again; then the live check takes over.
- Errors not about the SQL (connection lost, database locked) produce no
  diagnostic.
- 2026-12-17: a run failure is kept by the **byte range** of the SQL that ran (a
  whole statement or part of a selection), follows edits around it and is dropped
  when its text changes; it replaces the check result of statements it overlaps.

## Consequences

- Live checks need a reachable database.
- Temp tables and session settings of the execution connection are unknown to
  checks (warnings).
