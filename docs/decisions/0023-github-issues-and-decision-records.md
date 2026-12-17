# 0023. Plan in GitHub issues, decisions as records

- Status: Accepted
- Date: 2026-12-17

## Context

The project started with epic files in `docs/epics/` (plan, scope, decisions and
validation notes in one place). With the main features built, the plan and the
decisions need different homes.

## Decision

- **Planned work, open items and ideas are GitHub issues.**
- **Significant decisions are recorded here** as numbered decision records
  (context, decision, consequences). New decisions get a new record; a changed
  decision gets a new record that supersedes the old one (the old one's status is
  updated), or a dated amendment for small additions.
- **Product and architecture overviews** live in `docs/product.md` and
  `docs/architecture.md` and are kept current with the code.
- The epic files were converted into these documents and removed; their history
  stays in git.

## Consequences

- Scope discussions happen in issues; implementation decisions taken during a
  change are recorded as decision records in the same change.
