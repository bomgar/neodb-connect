# Epic 09 — Packaging & distribution

**Status:** planned

## Goal
Installable builds for macOS and Linux.

## Scope
In:
- macOS app bundle / dmg (signing & notarization decision)
- Linux packages (AppImage and/or deb/rpm/AUR)
- Declare Neovim as a dependency in packages (where the format allows) and document it
- Release automation, versioning, update strategy

## Validation
- A clean machine with Neovim installed can install and run the app and connect to a
  database; without Neovim, the app explains what is missing.

## Open questions
- Apple developer account for signing?

## Decisions
- Neovim is required from the system, not bundled.
