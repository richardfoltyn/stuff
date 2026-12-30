# Stuff

## Implementation

- Build one Rust CLI for linting and formatting Stata `.do` and `.ado` files. Share a lossless parse between `stuff check` and `stuff format`. Preserve inline data, embedded Mata and Python, and macro boundaries.
- Use Ruff 0.17.7 (`68ee7e86`) as the reference. From the main checkout, run `git submodule update --init -- .references/ruff` if needed. Read the corresponding entry point, implementation and tests before making changes.
- Mirror Ruff's crate layout, module paths, APIs, call order and tests wherever Stata permits. Map `ruff` to `stuff` and `python` to `stata` in project code. Keep upstream names for shared types and dependencies.
- Keep the reference checkout read-only. Use the published Ruff crates pinned in `Cargo.toml` and retain upstream license notices. Builds and tests must work without the submodule.

## Workspace

- `crates/stuff` owns CLI dispatch, file and stdin handling, diagnostics and caching. `crates/stuff_workspace` handles configuration, settings and file discovery.
- `crates/stuff_stata_*` covers the AST, parser, trivia, indexing, command metadata, semantic analysis and formatting. `crates/stuff_linter` owns rules, suppressions and fixes.
- `fuzz/` is a separate Cargo workspace for libFuzzer targets covering parsing, fixes, formatting and the combined workflow.

## Documentation

- Treat the root `README.md` as Stuff's landing page for prospective users. Show why they should use Stuff and how to get started. Leave out implementation details and features that end users never interact with.

## Checks

- Use Rust 1.98 or later. On a fresh machine, run `cargo fetch --locked` before working offline.
- Run `cargo fmt --all` and `cargo fmt --all --check`.
- Delegate `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` to a subagent. Resolve findings and repeat the checks.
- Delegate builds and the final test run to subagents. Run `cargo test --workspace --locked --offline` after formatting and Clippy pass.

## Tests

- Unit tests live alongside the code under `src/`. Parser and formatter integration tests use fixtures in their respective crates.
- `crates/stuff/tests/` covers CLI behavior, seeded property tests, parser limits, SSC fixtures and Stata runner failures. Preserve the original bytes and licenses under `tests/fixtures/ssc/`.
- The default suite needs no Stata installation. Only `packages` and `installed_sources` in the `stata` integration target require licensed Stata. Leave them ignored when unavailable and report them as skipped.
- Follow the [testing guide](docs/testing.md) for licensed runs, SSC asset preparation, case selection and reports.
