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

# Everything CI runs: formatting, lints, tests with coverage gate
check: fmt-check lint coverage
