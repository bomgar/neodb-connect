# neodb-connect task runner. `just` lists all recipes.
# `just check` runs exactly what CI runs.

set shell := ["bash", "-euo", "pipefail", "-c"]

# Minimum line coverage (percent), applied to Rust and frontend separately.
coverage_min := "70"

# Files excluded from Rust coverage, with reasons:
#   src/main.rs: binary entry point, only calls neodb_connect_lib::run().
rust_cov_ignore := 'src/main\.rs$'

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

# Build the .deb package (Linux); lands in target/release/bundle/deb/
bundle-deb:
    pnpm tauri build --bundles deb

# Build the macOS app for Apple Silicon and Intel (needs both Rust targets);
# lands in target/universal-apple-darwin/release/bundle/macos/
bundle-macos:
    pnpm tauri build --target universal-apple-darwin --bundles app

# Format all code in place
fmt:
    cargo fmt --all
    pnpm fmt

# Verify formatting without changing files
fmt-check:
    cargo fmt --all --check
    pnpm exec biome format .

# Lint and typecheck (warnings are errors)
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings
    pnpm lint
    pnpm typecheck

# Run all tests
test: test-rust test-ui

test-rust:
    cargo test --workspace --locked

test-ui:
    pnpm test

# Measure coverage and fail below the minimum; reports land in coverage/
coverage: coverage-rust coverage-ui

coverage-rust:
    mkdir -p coverage/rust
    cargo llvm-cov --workspace --locked \
        --ignore-filename-regex '{{rust_cov_ignore}}' \
        --lcov --output-path coverage/rust/lcov.info \
        --fail-under-lines {{coverage_min}}
    cargo llvm-cov report --ignore-filename-regex '{{rust_cov_ignore}}' --summary-only

coverage-ui:
    pnpm coverage --coverage.thresholds.lines={{coverage_min}}

# Print line coverage of both parts as a markdown table (run after `just coverage`)
coverage-summary:
    #!/usr/bin/env bash
    set -euo pipefail
    rust=$(cargo llvm-cov report --ignore-filename-regex '{{rust_cov_ignore}}' --json --summary-only | jq '.data[0].totals.lines.percent')
    ui=$(jq '.total.lines.pct' coverage/ui/coverage-summary.json)
    echo "| Part | Line coverage | Minimum |"
    echo "|---|---:|---:|"
    printf '| Rust | %.1f%% | %s%% |\n' "$rust" "{{coverage_min}}"
    printf '| Frontend | %.1f%% | %s%% |\n' "$ui" "{{coverage_min}}"

# Open the Rust coverage report as HTML
coverage-html:
    cargo llvm-cov --workspace --ignore-filename-regex '{{rust_cov_ignore}}' --open

# Everything CI runs: versions, formatting, lints, tests with coverage gate
check: version-check fmt-check lint coverage

# The version (from the Cargo workspace; the app bundle uses it too)
version:
    @sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml

# Set the version everywhere (semantic versioning), e.g. `just set-version 0.2.0`
set-version new:
    #!/usr/bin/env bash
    set -euo pipefail
    if ! [[ "{{new}}" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
        echo "not a semantic version: {{new}}" >&2
        exit 1
    fi
    sed -i.bak '/^\[workspace.package\]/,/^\[/s/^version = ".*"/version = "{{new}}"/' Cargo.toml
    sed -i.bak 's/^  "version": ".*",$/  "version": "{{new}}",/' package.json
    rm -f Cargo.toml.bak package.json.bak
    cargo update --workspace --quiet
    just version-check

# Fail unless Cargo, package.json (and the release tag, if given) agree
version-check tag="":
    #!/usr/bin/env bash
    set -euo pipefail
    cargo=$(just version)
    node=$(jq -r .version package.json)
    if [ "$cargo" != "$node" ]; then
        echo "version mismatch: Cargo.toml $cargo, package.json $node" >&2
        exit 1
    fi
    if [ -n "{{tag}}" ] && [ "{{tag}}" != "v$cargo" ]; then
        echo "tag {{tag}} does not match version $cargo" >&2
        exit 1
    fi
    echo "version $cargo"
