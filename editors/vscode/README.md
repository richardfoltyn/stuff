<p align="center">
  <a href="https://github.com/richardfoltyn/stuff"><img src="https://raw.githubusercontent.com/richardfoltyn/stuff/main/assets/logos/stuff-logo-256x108.png" alt="Stuff" width="256" height="108"></a>
</p>

[Stuff](https://github.com/richardfoltyn/stuff) is a Stata code formatter based on [Ruff](https://github.com/astral-sh/ruff). It formats `.do` and `.ado` files and can also expand abbreviations. The extension includes Stuff and works without a Stata installation.

**Before**

<img src="https://raw.githubusercontent.com/richardfoltyn/stuff/main/assets/vscode/before.png" width="768" alt="Stata code with abbreviated commands and a long expression">

**After** running *Fix all auto-fixable problems* and *Format Document*

<img src="https://raw.githubusercontent.com/richardfoltyn/stuff/main/assets/vscode/after.png" width="768" alt="Stuff expands the commands, spaces the operators, and wraps the expression">

Prefer `gen` to `generate`? Running *Format Document* alone leaves abbreviations unchanged. You can also [keep them when applying fixes](#abbreviations).

## Format a file

1. Open a `.do` or `.ado` file. The language mode should be Stata.
2. Run *Format Document With...* and select *Stuff Formatter*.

If you have multiple Stata formatters, choose *Configure Default Formatter...* in that same menu to make Stuff the default.

## Apply automatic fixes

Run *Stuff: Fix all auto-fixable problems* from the Command Palette to apply fixes to the current document, including unsaved edits. You can undo all fixes in one step. The file on disk remains unchanged until you save.

Stuff respects [lint rules and suppressions](https://github.com/richardfoltyn/stuff/blob/main/docs/rules.md) and applies safe fixes by default. To include unsafe fixes, set `unsafe-fixes = true` in `stuff.toml`.

## Fix and format on save

To automatically apply fixes and format your code whenever you explicitly save a file, add the following to your user or workspace settings.

```json
{
  "[stata]": {
    "editor.defaultFormatter": "richardfoltyn.stuff-formatter",
    "editor.formatOnSave": true,
    "editor.codeActionsOnSave": {
      "source.fixAll.stuff": "explicit"
    }
  }
}
```

For formatting alone, omit `editor.codeActionsOnSave`. For fixes alone, set `editor.formatOnSave` to `false`.

Both operations apply to the entire document. Files with syntax errors remain unchanged.

You can use a separate extension for Stata syntax highlighting. Stuff supports local files with the Stata language ID and a `.do` or `.ado` extension. It does not format `.mata` files, untitled editors, or selections.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `stuff.enable` | `true` | Start the Stuff language server when you open a Stata file. |
| `stuff.fixAll` | `true` | Offer the `source.fixAll.stuff` code action. Set this to `false` to disable fixes on save and keep the manual command available. |
| `stuff.path` | `[]` | Try these absolute executable paths in order, for example `["/opt/stuff/bin/stuff"]`. |
| `stuff.importStrategy` | `"fromEnvironment"` | Look for `stuff` on `PATH`, then use the bundled copy. Set `"useBundled"` to skip `PATH`. |

A valid `stuff.path` takes precedence over either strategy. In Restricted Mode, the extension ignores both settings and runs only the bundled executable with `--untrusted-workspace`.

## Configuring Stuff

Stuff reads the nearest `stuff.toml` or `.stuff.toml` each time you format a file or apply fixes. This example shows the defaults for line length and indentation.

```toml
line-length = 88  # Same as Ruff's default.
indent-width = 4

[format]
indent-style = "space"  # Use "tab" for tabs.
```

To apply lint and format exclusions to explicitly opened files, set `force-exclude = true` at the top of the file.

### Abbreviations

*Fix all auto-fixable problems* can expand abbreviations. You can control each rule separately.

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

## Troubleshooting

Run *Stuff: Show Logs* to see the selected executable, version, and errors. If formatting works but *Fix all auto-fixable problems* is unavailable, an older `stuff server` may be on your `PATH`. To switch back to the bundled version, clear `stuff.path` and set `stuff.importStrategy` to `"useBundled"`. Run *Stuff: Restart Server* after replacing an executable.

## License

The extension uses the MIT License. The [Stuff logos](https://github.com/richardfoltyn/stuff/blob/main/assets/logos/NOTICE.txt) are excluded. Copyright © 2026 Richard Foltyn. All rights reserved.
