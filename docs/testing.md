# Testing Stuff

The examples assume Rust 1.98 or later and the repository root as the working directory. They work in Bash and Fish unless labeled otherwise. The default suite needs only the Rust toolchain, the checked-in fixtures, and the dependencies listed in `Cargo.lock`.

## Offline suite

On a fresh checkout, `cargo fetch` downloads the locked dependencies into Cargo's local cache. This step requires network access if the cache is incomplete.

```sh
cargo fetch --locked
```

The full workspace suite covers unit tests, integration tests, and doctests. The `--offline` flag limits Cargo to cached dependencies.

```sh
cargo test --workspace --locked --offline
```

The default suite runs without Stata. Cargo skips the two licensed tests in the `stata` target. The remaining tests in that target check the runner itself, including fixture validation and failure handling.

The [Docker checks for Windows x64 and Linux ARM64](../scripts/README.md) are optional. Run them manually on Fedora with `scripts/cross.sh test` after setup.

---

## Continuous integration

The [Build binaries workflow](../.github/workflows/build-binaries.yml) runs on pushes to `main`, pull requests targeting `main` and tags matching `v*`. You can also start it manually. A new push to `main` or an update to a pull request cancels the previous run for that branch or pull request. Tag runs finish independently.

Each of the [six supported platforms](releases.md#supported-platforms) has a native runner. Each job checks the runner architecture and Rust host, runs the offline workspace suite and builds the release executable. Linux x64 also runs rustfmt and Clippy. A failure on one platform leaves the other jobs running.

Each job uploads its archive, downloads it again and verifies the checksum, contents, executable format and CPU architecture. It sets `STUFF_TEST_BINARY` to the absolute path of the extracted executable and reruns the CLI version and server tests in a clean environment. The server tests compare edits to unsaved buffers with CLI output and check that files on disk stay unchanged.

Both Linux jobs build in manylinux 2.28 containers, check that the executable requires no GLIBC symbols newer than 2.28 and run the extracted binary on AlmaLinux 8 with glibc 2.28. Both Windows jobs check that the executable links the Visual C++ runtime statically.

The manifest job verifies that all archives came from the same commit and supplies the VSIX build matrix. Each packaging job runs on Ubuntu, downloads its target's archive and the manifest from that run, and checks the archive checksum before extraction. It verifies the VSIX target, the bundled executable's contents, and Unix execute permissions. Linux x64 also runs the [installed extension tests](../editors/vscode/CONTRIBUTING.md#test-the-installed-extension) under Xvfb in trusted and restricted workspaces. Download individual packages from the [workflow artifacts](releases.md#installing-stuff-formatter).

---

## Unit tests

Unit tests live in each crate's `src/` tree. The `--lib` flag selects library targets across the workspace. The `stuff` executable has a separate binary target with no unit tests of its own.

```sh
cargo test --workspace --lib --locked --offline
```

The `-p` (`--package`) flag limits the run to one crate. For example, this command runs the linter's unit tests.

```sh
cargo test -p stuff_linter --lib --locked --offline
```

The parser's unit tests run together with this command.

```sh
cargo test -p stuff_stata_parser --lib --locked --offline
```

The `--list` flag prints their names.

```sh
cargo test -p stuff_stata_parser --lib --locked --offline -- --list
```

The `--exact` flag matches the full test name. A successful run of this example reports `1 passed`. A filter that matches zero tests can also exit successfully.

```sh
cargo test -p stuff_stata_parser --lib --locked --offline parser::tests::expression_precedence -- --exact
```

---

## Integration tests

Each command runs one integration test target. The parser and formatter both have a target named `fixtures`, so `-p` identifies the crate.

| Coverage | Command |
| --- | --- |
| Parser fixtures, token reconstruction, and protected ranges | `cargo test -p stuff_stata_parser --test fixtures --locked --offline` |
| Formatter fixtures and second-pass stability | `cargo test -p stuff_stata_formatter --test fixtures --locked --offline` |
| Language server synchronization and formatting with an in-memory client | `cargo test -p stuff_server --locked --offline` |
| Language server over stdio, including CLI comparisons on SSC files | `cargo test -p stuff --test cli --locked --offline server::` |
| CLI arguments, configuration, linting, fixes, formatting, and caching | `cargo test -p stuff --test cli --locked --offline` |
| Generated inputs, parser limits, and recovery | `cargo test -p stuff --test property --locked --offline` |
| Pinned SSC package inventory and hashes | `cargo test -p stuff --test ssc --locked --offline` |
| Offline checks of the Stata runner | `cargo test -p stuff --test stata --locked --offline` |

The CLI target also supports `--list` for discovering test names.

```sh
cargo test -p stuff --test cli --locked --offline -- --list
```

The `lint` filter runs CLI tests whose names contain that substring.

```sh
cargo test -p stuff --test cli --locked --offline lint
```

The combined workflow runs the CLI on temporary copies of the SSC fixtures. The `--nocapture` flag shows output as the test runs.

```sh
cargo test -p stuff --test cli --locked --offline ssc::combined_workflow -- --exact --nocapture
```

When a property test fails, the report includes the seed and minimized input for reproducing the failure.

---

## Licensed Stata tests

The licensed suite consists of two independent tests, `installed_sources` and `packages`. The examples below run them separately on Stata SE 19.

Each run uses one licensed Stata batch executable. The examples set `STUFF_STATA` to its absolute path for each command. The runner records the version, edition, and build date and checks that every batch uses the same build.

The runner applies no version filter. An older installation can fail a case that needs a newer command. The `version` field in a case file identifies the package release.

### Installed sources

- The test finds Stata's own `.do` and `.ado` files, excluding user and site directories.
- It compares selected parts of Stuff's abstract syntax tree (AST) before and after formatting copies. A second formatting pass must leave every byte unchanged.
- Any file Stuff cannot parse must match a known case and stay untouched.

The comparison can miss a parsing error shared by both versions. The test never runs the vendor code, so it cannot confirm that Stata would produce the same results.

```sh
env STUFF_STATA=/opt/stata/19/stata-se \
    cargo test --release -p stuff --test stata --locked --offline \
    -- --ignored --exact installed_sources --nocapture
```

### SSC packages

The [SSC case guide](SSC-cases.md) lists the datasets, commands, and checks for each package. Use the case IDs in that guide with `STUFF_STATA_CASE`.

The test runs private copies of SSC packages and their dependencies. The runner uses compiled Mata libraries and datasets from `target/ssc/`. These files stay outside Git.

Run `prepare_ssc.py` before the first package test. The script requires Python 3.11 or later. It downloads missing files into `target/ssc/` and verifies their SHA-256 hashes against the [manifest](../tests/fixtures/ssc/manifest.toml).

```sh
python3 scripts/prepare_ssc.py
```

The optional `--verify` flag checks the existing cache offline.

```sh
python3 scripts/prepare_ssc.py --verify
```

Use `--data csdid/mpdta.dta` to prepare just the county teen-employment panel.
The manifest records the original SSC path, attribution, and usage information
separately from the software license. The `packages` test downloads missing
datasets for the selected cases before starting Stata. It checks every selected
dataset against its pin, including on offline runs with a populated cache.

Each [case](../tests/fixtures/stata/cases/) names its initial `input.dta` with
`input`. Use a project generator such as `panel`, a local dataset such as
`sysuse:auto`, or a pinned SSC file such as `csdid/mpdta.dta`. Extra inputs
use a map such as `inputs = { panel = "panel" }` for `panel.dta`. The runner
prepares each source once and writes fresh copies for every variant. The
project's panel generator fixes the seed for each random draw.

Case IDs can share a command. Each primary distribution needs a case.
Additional cases can target dependencies and source-only distributions.
A direct Mata case declares its `function` and `library` under `[mata]`.
The runner checks the resolved library and compares the original and formatted
caller results for compiled functions.

- The runner records the original package's results.
- Where possible, it repeats the run with formatting, safe fixes, and both together.
- The results must match the original, including when only the script calling the package is formatted.

`STUFF_STATA_CASE` selects one case or a comma-separated list such as `csdid_mpdta,csdid_cov,moremata`.

Cases run in parallel by default. To run them one at a time, add `RAYON_NUM_THREADS=1` immediately before `cargo test` in the commands below.

**Optional setup check**

Running just `estout` can help verify the setup. It also checks that the runner detects a changed result, a package loaded from the wrong location and an early exit.

```sh
env STUFF_STATA=/opt/stata/19/stata-se STUFF_STATA_CASE=estout \
    cargo test -p stuff --test stata --locked --offline \
    -- --ignored --exact packages --nocapture
```

**Full package suite**

This command runs every case, even if `STUFF_STATA_CASE` is set in the shell.

```sh
env -u STUFF_STATA_CASE STUFF_STATA=/opt/stata/19/stata-se \
    cargo test -p stuff --test stata --locked --offline \
    -- --ignored --exact packages --nocapture
```

### Multiple Stata installations

Each loop runs the full licensed suite on Stata SE 18 and 19 and stops at the first failure. The two commands run in sequence for each installation.

- `installed_sources` uses the release build to check formatting on copies of Stata's own files without executing them.
- `packages` uses the default test build to run every SSC case in Stata and compare results before and after formatting and fixes. It requires the prepared SSC files.

**Bash**

```bash
for stata_bin in /opt/stata/18/stata-se /opt/stata/19/stata-se; do
    env STUFF_STATA="$stata_bin" \
        cargo test --release -p stuff --test stata --locked --offline \
        -- --ignored --exact installed_sources --nocapture || break
    env -u STUFF_STATA_CASE STUFF_STATA="$stata_bin" \
        cargo test -p stuff --test stata --locked --offline \
        -- --ignored --exact packages --nocapture || break
done
```

**Fish**

```fish
for stata_bin in /opt/stata/18/stata-se /opt/stata/19/stata-se
    env STUFF_STATA="$stata_bin" \
        cargo test --release -p stuff --test stata --locked --offline \
        -- --ignored --exact installed_sources --nocapture; or break
    env -u STUFF_STATA_CASE STUFF_STATA="$stata_bin" \
        cargo test -p stuff --test stata --locked --offline \
        -- --ignored --exact packages --nocapture; or break
end
```

### Reports

Each run prints the path to a private temporary directory after `Stata logs:`. Keep its contents local because the logs may contain license details and vendor source.

- For `packages`, `summary.txt` lists the Stata build, input hashes, completed comparisons, blocked variants, and refused files. Each variant records its starting files in `inputs.sha256`. If a case fails before the summary is written, its variant directory may contain `run.log`, `paths.txt`, and `observations.txt`.
- For `installed_sources`, `installed-summary.json` gives totals and `installed.jsonl` records each file's outcome. A known parser refusal must match the reviewed path, SHA-256 hash, and diagnostic. A new refusal fails the test.
