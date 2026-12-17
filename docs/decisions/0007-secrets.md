# 0007. Secrets in the OS keychain or environment variables

- Status: Accepted
- Date: 2026-12-16

## Context

Connection files are meant to be versioned and shared, so they must never contain
passwords.

## Decision

- Passwords are stored with **`keyring-core`** in the native store (macOS Keychain,
  Secret Service on Linux): service `querymoon`, account = absolute connection
  directory. Alternatively `password = { env = "VAR" }` or `"none"`.
- A literal password in TOML is rejected with a hint.
- Tests use an in-memory store.

## Consequences

- Moving or renaming a connection directory loses the keychain link.
- Users without a Secret Service on Linux use env vars.
