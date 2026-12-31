[![MIT license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE.txt)
[![CI](https://img.shields.io/github/actions/workflow/status/richardfoltyn/stuff/build-binaries.yml?branch=main&event=push&label=CI)](https://github.com/richardfoltyn/stuff/actions/workflows/build-binaries.yml)

<p align="center">
  <img src="assets/logos/stuff-logo-256x108.png" alt="Stuff">
</p>

Stuff is a Stata code formatter based on [Ruff](https://github.com/astral-sh/ruff). It formats `.do` and `.ado` files and can also expand abbreviations. No Stata installation is required.

**Before**

```stata
* compare prices by origin for large cars
sysuse auto,clear
gen byte large=weight>3000&length>180&displacement>200 if !missing(weight,length,displacement)
bys foreign: su price if large==1,d
```

**After running `stuff check --fix` and `stuff format`**

```stata
// compare prices by origin for large cars
sysuse auto, clear
generate byte large = weight > 3000 & length > 180 & displacement > 200 ///
    if !missing(weight, length, displacement)
bysort foreign: summarize price if large == 1, detail
```

Prefer `gen` to `generate`? Running `stuff format` alone leaves abbreviations unchanged. You can also [keep them when applying fixes](#abbreviations).

## Why Stuff?

- Stuff uses Rust for memory safety and speed. On a Ryzen 9 5900X, `stuff format` takes about 180 ms to format roughly 4,000 `.ado` files shipped with Stata 19.
- Stuff processes files in parallel by default. No need to upgrade to Stuff/MP.
- Stuff integrates with [VS Code](https://marketplace.visualstudio.com/items?itemName=richardfoltyn.stuff-formatter) and compatible editors.
- Stuff is agent-friendly: its [bundled skill](#agent-skill) shows coding agents how to check and format Stata files using only the installed binary.
- Integration tests cover 26 popular SSC packages (including `estout`, `reghdfe`, and `ivreghdfe`) and the `.do` and `.ado` files shipped with Stata 18 and 19. They compare syntax trees before and after formatting. For SSC packages, they also verify that formatting and safe fixes preserve the results produced by Stata.
- GPT-6.3 Astra wrote Stuff, and Gemini 4 Neon reviewed it.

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

## Configuration

Stuff reads the nearest `stuff.toml` or `.stuff.toml` file. This example shows the defaults for line length and indentation.

```toml
line-length = 88  # Same as Ruff's default.
indent-width = 4

[format]
indent-style = "space"  # Use "tab" for tabs.
```

Run `stuff config` to explore other settings.

### Abbreviations

`stuff check --fix` and the VS Code command *Stuff: Fix all auto-fixable problems* can expand abbreviations. You can control each rule separately.

| Rule | Applies to | Before | After |
| --- | --- | --- | --- |
| `ABR001` | Commands, prefixes, and subcommands | `qui sum price` | `quietly summarize price` |
| `ABR002` | Options | `summarize price, d` | `summarize price, detail` |
| `ABR003` | Weight types | `[pw=w]` | `[pweight=w]` |

To keep all abbreviations, add this to `stuff.toml`.

```toml
[lint]
ignore = ["ABR"]
```

To keep `gen` and `qui` while still expanding options and weight types, use `ignore = ["ABR001"]`.

## Testing

The [testing guide](docs/testing.md) covers the offline Rust suite, individual tests, and integration tests that require a Stata license.

## License

Stuff’s code and documentation are licensed under the [MIT License](LICENSE.txt), excluding the logos. See [third-party licenses](THIRD-PARTY-LICENSES.txt) for Ruff and the SSC test fixtures.

Copyright © 2026 Richard Foltyn. All rights reserved.

The Stuff logos in `assets/logos/`, including the SVG originals and PNG exports, are excluded from the MIT License. Except where applicable law or GitHub’s Terms of Service permit, copying, modifying, distributing, displaying, or otherwise using these logos requires prior written permission from Richard Foltyn.
