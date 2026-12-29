# Stuff

[![MIT license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE.txt)

Stuff is a port of [Ruff](https://github.com/astral-sh/ruff) to Stata. It lints and formats `.do` and `.ado` files without requiring Stata or Python.

## Install from source

Install [Rust](https://rustup.rs/) 1.98 or later. Run this command from the repository root to build and install Stuff.

```sh
cargo install --locked --path crates/stuff
```

To build without installing, run `cargo build --release --locked -p stuff`. The binary is in `target/release/`.

## Usage

```sh
stuff check .                    # Lint the current directory recursively
stuff check --diff analysis.do   # Preview safe fixes
stuff check --fix analysis.do    # Apply safe fixes in place
stuff format --diff analysis.do  # Preview formatting
stuff format analysis.do         # Format the file in place
stuff format --check .           # Check formatting without writing files
```

See the [lint rules and examples](docs/rules.md) or run `stuff rule --all`.

## Testing

The [testing guide](docs/testing.md) covers the offline Rust suite, individual tests and integration tests with licensed Stata.

## License

Stuff uses the [MIT License](LICENSE.txt). Portions adapted from Ruff retain [Ruff's MIT notice](LICENSE-RUFF). [SSC test fixtures](tests/fixtures/ssc/) retain their own licenses.
