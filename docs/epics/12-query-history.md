# Epic 12 — Query history

**Status:** planned

## Goal
Every statement run is remembered per connection, so earlier queries can be found,
reopened and run again.

## Why
Ad-hoc queries are often needed again; scrolling back through SQL files or
retyping them is slow. (Moved out of epic 08.)

## Scope
In:
- History per connection: statement text, when, how long, rows/outcome, from which
  file
- Browse/search it (UI panel or tree node) and insert a statement into the editor
  or run it again
- Stored in the working directory or app state (to decide), with a size limit

Out:
- Saved snippets / favourites → backlog

## Validation
- A statement run yesterday can be found by a word in it and run again.

## Open questions
- Where to store it (working dir next to connections, so it can be versioned, or
  `$XDG_STATE_HOME`)? Privacy: statements may contain data.
- UI: a panel next to results, a tree node per connection, or a Neovim picker
  (e.g. via the plugin) — or several?

## Decisions
_none yet_
