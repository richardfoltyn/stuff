[![MIT license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE.txt)
[![Build binaries](https://github.com/richardfoltyn/stuff/actions/workflows/build-binaries.yml/badge.svg?branch=main&event=push)](https://github.com/richardfoltyn/stuff/actions/workflows/build-binaries.yml)

<p align="center">
  <img src="assets/logos/stuff-logo-256x108.png" alt="Stuff">
</p>

Stuff is a port of [Ruff](https://github.com/astral-sh/ruff) to Stata. It lints and formats `.do` and `.ado` files without requiring Stata.

**Before**

```stata
* compare prices by origin for large cars
sysuse auto,clear
gen byte large=weight>3000&length>180&displacement>200 if !missing(weight,length,displacement)
bys foreign: su price if large==1,d
```

**After `stuff format` and `stuff check --fix`**

```stata
// compare prices by origin for large cars
sysuse auto, clear
generate byte large = weight > 3000 & length > 180 & displacement > 200 ///
    if !missing(weight, length, displacement)
bysort foreign: summarize price if large == 1, detail
```

## Why Stuff?

- Stuff uses Rust for speed and memory safety. It checks files in parallel and skips unchanged files on repeat runs. On a Ryzen 9 5900X, `stuff format` took about 180 ms to format roughly 4,000 `.ado` files shipped with Stata 19.
- Stuff is agent-friendly. Its [bundled skill](#agent-skill) shows coding agents how to lint and format Stata files using only the installed binary.
- GPT-6.3 Astra wrote Stuff.
- Integration tests compare syntax trees before and after formatting for 26 popular SSC packages (`estout`, `reghdfe`, `ivreghdfe`, etc.) and the `.do` and `.ado` files shipped with Stata 18 and 19. For SSC packages, the tests also compare results in Stata before and after formatting and safe fixes.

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

## Agent skill

Run this command from the project root to install the [stuff-formatter skill](.agents/skills/stuff-formatter/SKILL.md) in `.agents/skills/`.

```sh
stuff skills install
```

See `stuff skills --help` for commands and `stuff skills install --help` for installation options.

## Testing

The [testing guide](docs/testing.md) covers the offline Rust suite, individual tests and integration tests with licensed Stata.

## License

Stuff’s code and documentation are licensed under the [MIT License](LICENSE.txt), excluding the logos. See [third-party licenses](THIRD-PARTY-LICENSES.txt) for Ruff and the SSC test fixtures.

Copyright © 2026 Richard Foltyn. All rights reserved.

The Stuff logos in `assets/logos/`, including the SVG originals and PNG exports, are excluded from the MIT License. Except where applicable law or GitHub’s Terms of Service permit, copying, modifying, distributing, displaying, or otherwise using these logos requires prior written permission from Richard Foltyn.
