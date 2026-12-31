# Lint rules

`stuff check` enables all four rules by default. Use `stuff check --diff` to preview fixes and `stuff check --fix` to apply safe fixes.

| Code | What it checks | Before | After |
| --- | --- | --- | --- |
| `ABR001` | Abbreviated commands, prefixes, and subcommands | `qui sum price` | `quietly summarize price` |
| `ABR002` | Abbreviated options | `summarize price, d` | `summarize price, detail` |
| `ABR003` | Abbreviated weight types | `regress y x [pw=w]` | `regress y x [pweight=w]` |
| `C001` | Standalone star comments | `* Load data` | `// Load data` |

Stuff leaves ambiguous abbreviations alone. If a program reads the original command text through `e(cmdline)` or `r(cmdline)`, Stuff can mark expansions as unsafe and skip them by default.

`C001` preserves `*!` metadata, continued comments, and star comments under `#delimit ;`.
Both `C001` and `stuff format` preserve section fences such as `* -----`. They also preserve any standalone comment that starts with three or more consecutive stars, including `*** Heading` and `*****DEFINE GLOBALS*****`.

## Select or suppress rules

```sh
stuff check --select ABR .       # Check only abbreviations
stuff check --ignore C001 .      # Allow star comments
stuff rule ABR002                # Explain one rule
```

To suppress a rule on one line, append a `noqa` comment.

```stata
sum price  // noqa: ABR001
```

To disable a rule for a project, add it to `stuff.toml`.

```toml
[lint]
ignore = ["C001"]
```
