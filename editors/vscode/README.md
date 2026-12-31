<p align="center">
  <img src="https://raw.githubusercontent.com/richardfoltyn/stuff/main/assets/logos/stuff-logo-256x108.png" alt="Stuff" width="256" height="108">
</p>

Format Stata `.do` and `.ado` files and apply lint fixes in VS Code. The extension includes [Stuff](https://github.com/richardfoltyn/stuff), so you can use it without installing Stata, Rust, or a separate CLI.

## Format a file

1. Install the VSIX with **Extensions: Install from VSIX...** in the Command Palette.
2. Open a `.do` or `.ado` file. The language mode should be Stata.
3. Run **Format Document With...** and select **Stuff Formatter**.

If you have multiple Stata formatters, choose **Configure Default Formatter...** in that same menu to make Stuff the default.

## Fix lint problems

Run **Stuff: Fix all auto-fixable problems** in the Command Palette to apply `stuff check --fix` to the current buffer, including unsaved edits. You can undo the fixes in one step. The command leaves the file on disk unchanged until you save.

Fix All respects [lint rules and suppressions](https://github.com/richardfoltyn/stuff/blob/main/docs/rules.md) and applies safe fixes by default. To include unsafe fixes, set `unsafe-fixes = true` in `stuff.toml`.

## Fix and format on save

Add these settings to apply Stuff's fixes and then format the file when you explicitly save it. For example, Fix All expands `gen x=1` to `generate x=1`, and formatting adds the spaces in `generate x = 1`.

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

Both operations apply to the entire document and read the file's project settings on each request. To apply lint and format exclusions to explicitly opened files, set `force-exclude = true`. Files with syntax errors remain unchanged.

You can use a separate extension for Stata syntax highlighting. Stuff supports local files with the Stata language ID and a `.do` or `.ado` extension. It does not format `.mata` files, untitled editors, or selections.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `stuff.enable` | `true` | Start the Stuff language server when you open a Stata file. |
| `stuff.fixAll` | `true` | Offer the Fix All source action. Set this to `false` to disable fixes on save and keep the manual command available. |
| `stuff.path` | `[]` | Try these absolute executable paths in order, for example `["/opt/stuff/bin/stuff"]`. |
| `stuff.importStrategy` | `"fromEnvironment"` | Look for `stuff` on `PATH`, then use the bundled copy. Set `"useBundled"` to skip `PATH`. |

A valid `stuff.path` takes precedence over either strategy. In Restricted Mode, the extension ignores both settings and runs only the bundled executable with `--untrusted-workspace`.

## Troubleshooting

Run **Stuff: Show Logs** to see the selected executable, version, and errors. If formatting works but Fix All is unavailable, an older `stuff server` may be on your `PATH`. To switch back to the bundled version, clear `stuff.path` and set `stuff.importStrategy` to `"useBundled"`. Run **Stuff: Restart Server** after replacing an executable.

## License

The extension uses the MIT License. The [Stuff logos](https://github.com/richardfoltyn/stuff/blob/main/assets/logos/NOTICE.txt) are excluded. Copyright © 2026 Richard Foltyn. All rights reserved.
