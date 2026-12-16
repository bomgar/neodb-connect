# neodb-connect task runner. `just` lists all recipes.

set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

# Install frontend dependencies
install:
    pnpm install --frozen-lockfile

# Run the app in development mode (frontend hot reload + Rust rebuilds)
dev:
    pnpm tauri dev

# Build a release binary (no installer bundles)
build:
    pnpm tauri build --no-bundle
