---
name: stuff-formatter
description: Lint, format, or apply safe fixes to Stata .do and .ado files with the stuff CLI. Use it to explain Stuff diagnostics and project settings.
---

# Lint and format Stata with Stuff

Run `stuff` from the project directory. It analyzes source without running Stata.
Pass the requested paths explicitly. Omitting them checks or formats the entire
current directory recursively.

## Review without editing source

```sh
stuff check --no-fix --no-fix-only --output-format json analysis.do
stuff format --check analysis.do
```

Keep both `--no-fix` and `--no-fix-only` for reviews. A `stuff.toml` can enable
either setting. Read each JSON diagnostic's `filename`, `location`, `code`, and
`message`. Use the installed binary to investigate a finding or unexpected settings.

```sh
stuff rule ABR001
stuff config
stuff check --show-settings analysis.do
```

## Preview and apply changes

```sh
stuff check --diff --no-unsafe-fixes analysis.do
stuff format --diff analysis.do
```

The lint diff shows only available fixes. Run the review command to find
violations without fixes. Each preview uses the current file on disk.

Stuff formats expressions before Stata expands macros. If macros supply quotes,
spacing changes can alter the resulting string. Inspect those statements and
use a trailing `// fmt: skip` when their exact text must be preserved.

For formatting alone, run `stuff format`. When applying lint fixes, **always
follow `stuff check --fix` with `stuff format` on the same files**. Expanding
abbreviations such as `gen` to `generate` can push a line past the configured
width, even if the file was already formatted. The formatter adjusts line breaks
after expansion.

Keep `--no-unsafe-fixes` unless the user explicitly requests unsafe fixes.

```sh
stuff check --fix --no-unsafe-fixes analysis.do
stuff format analysis.do
```

Inspect the resulting diff and rerun the review commands. Report any remaining
findings.

## Unsaved buffers

Pipe the buffer to stdin and supply its intended path for configuration lookup.
The first command returns diagnostics. The second returns formatted source on
stdout and leaves the file on disk untouched.

```sh
stuff check --no-fix --no-fix-only --output-format json --stdin-filename analysis.do -
stuff format --stdin-filename analysis.do -
```

## Exit codes

- `0` means success. Write commands can succeed after making changes.
- `1` means lint findings for a review, pending formatting for `format --check`,
  or a nonempty diff for `--diff`. Continue with independent checks.
- `2` means the command failed. Inspect diagnostics and stderr before retrying.
