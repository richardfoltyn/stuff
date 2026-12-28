# Stuff

Build one Rust binary for linting and formatting Stata source. Use `stuff` as the command name and the installed Ruff 0.17.7 as the compatibility baseline. Both commands consume the same lossless parse. Each can run offline against a project without Stata or Python installed.

The first release targets `.do` and `.ado`. Treat inline data and embedded Mata and Python as protected source. Standalone Mata needs its own grammar. Keep the scope to the two commands and their configuration, rule documentation and cache management.

## Implementation contract

**Mirror Ruff down to source files and Rust APIs wherever Stata permits.** Treat [Ruff 0.17.7 at `68ee7e86`][baseline] as the implementation reference for every feature. Start each feature by reading its upstream entry point, implementation and tests. The [workspace and API mappings](#cargo-workspace) give examples. Apply the same rule to the entire supported implementation.

- Preserve workspace organization, crate dependencies, module paths, file boundaries, re-exports, visibility, names, data ownership, traits, signatures, error types and call order wherever applicable. Match the location and organization of tests and fixtures too.
- In project-owned code, map `ruff` to `stuff`, `python` to `stata`, and language-specific type names such as `PyFormatOptions` to `StataFormatOptions`. Keep language-neutral names such as `Parsed<T>`, `Rule` and `LinterSettings`. Keep upstream names for reused dependencies.
- Adapt the smallest necessary part for Stata grammar, source types and the agreed scope. Omit Python package roots, notebooks, server and graph functionality. Prefer the upstream API for any remaining parameters. Add Stata-specific modules beside their closest counterparts. Keep empty scaffolding and speculative features out of the workspace.
- At each phase boundary, compare the changed paths and signatures against the pinned source. Record material deviations with the upstream path or symbol, the Stuff equivalent and the technical reason. Preserve the relevant license notices when adapting upstream code. [Ruff license][ruff-license]

### Local reference checkouts

Use the existing clones under `~/repos/stuff/.references/` from every worktree. Treat these checkouts as read-only. This directory is Git-ignored and available only in the main working directory. Scope searches to the relevant subdirectory, for example `rg 'fn lint_fix' ~/repos/stuff/.references/ruff/crates/ruff_linter/src`. Cargo, tests and CI must work with a clean checkout of Stuff alone.

| Directory | Revision | Start here |
| --- | --- | --- |
| `ruff` | `68ee7e86` | `crates/ruff/src/lib.rs`, then the corresponding crate and fixtures |
| `sight` | `ba899317` | `src/lexer/`, `src/parser/`, `src/expression-parser/`, `src/command-database/` |
| `rustata` | `fdb05e9f` | `crates/rustata-kernel/src/stata_parser/` and `src/runtime/source.rs` within the kernel crate |
| `repkit` | `3eeeb1a8` | `src/ado/stata_linter_detect.py` |
| `stata-linter` | `0f17f9b2` | `src/stata_linter_utils.py` and `test/test_detect.py` |

## Phases and ownership

**Phase 6D is complete. Release preparation is postponed.** Start with the [current handoff](#current-handoff), [Phase 6 results](#phase-6d-verification), [test suite](#test-suite), [CLI matrix](#phase-4c-cli-parity) and [shared interfaces](#phase-3-interfaces).

Treat each phase as a separate task with a fresh context. One integration owner maintains shared APIs, root Cargo files, the CLI and the current handoff.

**Before each phase commit**, run `cargo fmt --all` and verify formatting with `cargo fmt --all --check`. Delegate `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` to a subagent. Resolve findings and rerun both checks before the final test run. Record the results in the handoff.

**Every phase ends with a Git commit.** After verifying the phase against the table below, update the handoff in `PLAN.md`, stage only the phase's changes and review the staged diff. Include the handoff in the same commit. Use a descriptive subject such as `Phase 1: Set up the Cargo workspace and SSC fixtures`. Verify the commit with `git log -1 --oneline` and check `git status --short` for any missed phase files. Report the commit hash and verification results before handing off. If verification or the commit fails, resolve the failure before marking the phase complete.

| Phase | Owner and scope | Evidence required to finish |
| --- | --- | --- |
| 1. Workspace and fixtures | Integration owner sets up the Cargo workspace, pins dependencies, imports the SSC fixtures and establishes Ruff's CLI entry points. | Build the binary, exercise help and version, verify all ten hashes offline and record the initial dependency tree and stripped size. |
| 2. Shared Stata parser | One owner implements the AST, lexer, parser, trivia and indexes. Start with statement boundaries, then command structure and expressions. | Exercise syntax diagnostics through `stuff check` on an explicit file. Pass the parser and SSC structural assertions below, including explicit checks of opaque ranges. Review the shared API before implementing consumers. |
| 2.1. Parser corrections | Fix the six cases identified in the phase 2 review before using the parser for automatic edits. | Verify subscript and weight boundaries, continued star comments, short delimiter directives, frame blocks, single-line conditions and abbreviated commands. Cover them with regression tests and rerun the SSC suite. |
| 3. End-to-end examples (complete) | Integration owner wired settings, discovery, stdin, diagnostic rendering, fixes and the printer through the CLI. | Verified `ABR003` and four-space block indentation on files and stdin, report, diff and write modes, and second-pass stability. See the [baseline](#phase-3-baseline). |
| 3.1. Review corrections | Protect observable command text and Stata metadata, honor file exclusions and suppressions, and match Ruff's stdin exit behavior. | Reproduce the six review findings, verify the fixes against Stata 19 and Ruff 0.17.7 and rerun the SSC workflow on temporary copies. |
| 4A. Linter (complete) | Implemented `C001`, `ABR001` and `ABR002` and integrated `ABR003` with the shared vocabulary. | Verified independent selection, suppression, safe and unsafe fixes, convergence and all ten SSC files. See [coverage](#phase-4a-vocabulary) and [verification](#phase-4a-verification). |
| 4A.1. Linter review corrections (complete) | Protected names split by block comments and calls that can resolve to macro-generated programs. Honored star-comment suppressions with explanations. | Verified [default fixes and suppression boundaries](#phase-4a1-review-corrections) with Stata 18 and 19 and the SSC workflow. |
| 4B. Formatter (complete) | Implemented the [agreed defaults](#canonical-formatting) with the shared parser and Ruff printer. | Verified [golden outputs, source preservation, idempotence and compatibility with safe fixes](#phase-4b-verification). |
| 4B.1. Formatter review corrections (complete) | Preserve suppression scope in semicolon mode, indent annotated continuations and document the macro assumption. | Check lint results before and after formatting, exact skipped bytes, macro-generated strings in Stata 18 and 19 and second-pass stability. |
| 4C. CLI and integration (complete) | Implemented the [agreed Ruff interface](#phase-4c-cli-parity), configuration, output, suppressions and cache. | Verified [CLI parity, cache behavior and the combined workflow](#phase-4c-verification). |
| 4C.1. CLI review corrections (complete) | Protected output destinations and cache paths, preserved per-file diagnostics, reported suppression writes and refreshed active cache entries. | Verified [mixed inputs, aliases, suppression batches and cache aging](#phase-4c1-review-corrections). |
| 5. Integration audit (complete) | Review phase 4C.1 against Ruff 0.17.7 and Stata 18 and 19. | Eight independent reviews, concrete reproductions, verification and baselines. This read-only audit had no phase commit. |
| 5.1. Correctness and safety (complete) | Addressed the audit's P0 and P1 findings with targeted regressions. | Verified the [corrections](#phase-51-corrections) in both Stata editions, checked filesystem protections and repeated the offline suite and SSC measurements. |
| 5.2. Architecture and code quality (complete) | Reviewed Ruff alignment, consolidated repeated logic and addressed the P2 and P3 findings. | See [corrections](#phase-52-corrections) and [verification and measurements](#phase-52-verification). |
| 6A. Offline corpus (complete) | Pinned the [expanded corpus](#6a-offline-corpus) and extended parser, formatter and CLI coverage. | Verified the original ten-file baseline, 126 source files, two project holdouts and a clean offline export. |
| 6A.1. Parser corrections (complete) | Investigated the eight [Phase 6A refusals](#6a-offline-corpus) in Stata 18 and 19. | [Four more files now pass](#6a1-parser-corrections). Retained five diagnostics in four files where execution fails or depends on macro contents. |
| 6B. Package execution in Stata (complete) | Ran [20 synthetic scenarios](#6b-package-execution-in-stata) on each of Stata SE 18 and 19. | Verified changed commands in 17 of 19 primary distributions, 142 matched comparisons and [explicit coverage limits](#6b-verification). |
| 6C. Installed source sweep (complete) | Ran the [installed source sweep](#6c-installed-source-sweep) on Stata SE 18 and 19. | Verified all 7,966 paths, stable results on 7,608 accepted files and unchanged refused copies and originals. |
| 6C.1. Installed source review (complete) | Investigated the [remaining refusals](#6c1-installed-source-review) by cause in both Stata editions. | Verified 215 newly accepted sources, 143 justified refusals, and no new refusals. Both licensed suites passed. |
| 6D. Generated tests (complete) | Added [property tests and fuzzing](#6d-generated-tests-and-verification), checked recursion limits and fixed two formatter failures. | [Final verification](#phase-6d-verification) passed 192 offline tests, 80,000 fuzz runs and both licensed suites on Stata SE 18 and 19. |

### Sequential work in phase 4

Work through 4A, 4A.1, 4B, 4B.1, 4C and 4C.1 in order on `main`, with one implementation agent at a time unless the user requests delegation. Start each in a fresh context from the preceding verified commit. Delegate builds, Clippy and end-of-task test runs as required by the global instructions. At each handoff, update the active phase and the next task in this plan, include the updated plan in the phase commit and stop for review.

### Resuming in a fresh context

Read the implementation contract, the current handoff and the row for the assigned phase first. Load the relevant sections and upstream files on demand. The integration owner replaces the handoff at each checkpoint. Aim for 200 words covering the phase, branch or revision, completed behavior, checks and outcomes, outstanding failures or decisions, material API deviations and the next task with its files. Keep raw logs, source dumps and conversation history out of the handoff. Follow the user's global instructions to delegate builds and end-of-task test runs to subagents. Return concise failures and relevant paths to the owner.

### Current handoff

Phase 6D is complete on `main`. The [final verification](#phase-6d-verification) extends the generated tests from `282fdb9` with recursion boundaries, narrow formatter layouts and Stata runner failure cases. The shipped CLI and Rust APIs are unchanged since that checkpoint. Rustfmt, strict Clippy and the locked offline release build passed. The workspace and clean export each passed 192 tests. All 126 SSC snapshots matched. Four final fuzz campaigns completed 20,000 runs each. Keep generated inputs offline.

Stata SE 18.5 and 19.5 matched the [6C.1 installed-source reports](#6c1-installed-source-review) in debug and release. On each edition all 20 scenarios ran and 71 comparisons matched. The [6B coverage limits](#6b-verification) remain. Nine package variants are blocked across `asdoc`, `fcollapse` and `outreg2`. Stop for review. Release preparation remains deferred.

### Phase 5.2 corrections

- **Statement grammar.** `stuff_stata_parser/src/parser/command.rs` collects subcommand, argument and assignment roles in one grammar table. Keep the distinction between recognizing a spelling and authorizing an edit. Unrecognized syntax stays opaque. In `parser/{mod,statement}.rs`, distinguish modern brace placement, pre-8 compatibility and unversioned programs whose callers determine the syntax. Modern Stata can ignore text on the opening line of a block. Keep it in place. Preserve literal braces in raw macro values.
- **Comments.** Preserve adjacency before division followed by a block comment. In `4//*note*/2`, a space before the first slash would turn division into a line comment. `stuff_stata_trivia` recognizes the `noqa` marker boundary. `stuff_stata_index/src/indexer.rs` stores physical line and suffix ranges for both the linter and formatter. This replaces repeated lookahead through semicolon-delimited commands and repeated scans of intervening block comments.
- **Malformed input.** Follow `ruff_linter/src/linter.rs::check_path` by checking tokens before gating AST checks on a valid parse. Report independent star-comment diagnostics alongside syntax errors. Withhold all edits in malformed files.
- **Lookup costs.** In `stuff_stata_parser/src/lexer.rs`, a failed quoted macro scan indexes unmatched openings through the end of that physical line. In `stuff_stata_semantic/src/model.rs`, index computed program names by the lengths and spellings of their literal ends. Preserve the file-wide veto separately from positive live bindings.
- **CLI and output.** Match the visibility of Ruff's `check`, `resolve::resolve` and `FormatCommand::partition`. Keep `run` and `run_command` separate without installing Ruff's process-wide logger or issue-reporting hook. Emit the sorted JSON array with Serde's sequence serializer in `stuff/src/printer.rs`. Build replacement edits only for machine output. `format --check` reports validation failures as `format-error` without suggesting an edit. Quiet formatting suppresses logged errors while preserving exit status.
- **Discovery.** As in `ruff_linter/src/settings/types.rs`, distinguish built-in exclusions from user globs. Match the fixed basenames directly. Skip secondary path allocation for ordinary discovered files. `--show-files` and `--show-settings` retain usable inputs next to discovery errors. Keep status 2 when discovery yields only errors to preserve existing reports. Use the same target restrictions for existing stdin aliases and file operations. Missing virtual files retain lexical settings.
- **Worker errors.** Follow `ruff/src/commands/{check,format}.rs` by collecting failures per path. Catch unwinding within each file's worker and preserve sibling results in sorted order. Use `internal-error` for unexpected lint failures, `E902` for lint I/O errors and status 2 for fatal processing failures. Keep suppression preflight strict across the entire batch.
- **Rule metadata.** Match `ruff_linter/src/violation.rs` and `ruff/src/commands/rule.rs` by deriving fix availability from the violation traits. A small Rust table in `stuff_linter/src/codes.rs` connects each code, rule, family and explanation. The abbreviation rules share a declarative macro so the catalogue and diagnostics use the same checked message format without a new procedural macro crate.
- **Formatter validation.** Compare corresponding statement trees, expression roles, varlist joins, options, weights, plots and protected spans in `stuff_stata_formatter/src/validate.rs`. As in Ruff's `ruff_python_formatter/tests/fixtures.rs::ensure_unchanged_ast`, compare syntax across parses. Stuff does this before returning changed source. `ComparableExpr` now takes the source alongside the node so it can compare opaque bytes. The index retains continuation ranges and drops its unused `continuation_line_starts` accessor.
- **Cache compatibility.** `stuff/src/cache.rs` includes `CACHE_REVISION` in the shard key. Bump it when a previously clean result could become invalid without changing the package version or settings. The old binary could cache a modern one-line braced condition as clean, hiding the new diagnostic.

### Phase 5.2 verification

Rustfmt, strict all-target Clippy and the locked offline release build passed. All 148 tests passed with none ignored in the workspace and a fresh export without Git metadata, references, Stata or Python on the toolchain path. Both stripped binaries were byte-identical at 4,560,736 bytes, up 32,768 from `66b6606`. The normal and build dependency tree remains at 96 external packages.

Stata SE 18 and 19 each ran 38 original programs and five variants per program. All 456 runs passed the completion and result checks. A separate set of 160 lint and format probes agreed with Stata's brace acceptance and rejection decisions. Read-only base library scans produced syntax diagnostics in 213 of 3,872 files in 18 and 223 of 4,094 in 19. These totals fell by 13 and 14 with no new rejections. Both `gamma_d2.ado` files now format successfully.

The CLI checks covered 443 combinations of routing, settings, listings, aliases, directives and input boundaries, 521 filesystem and discovery cases, and 120 additional file-versus-stdin comparisons. Another 174 unchanged scenarios retained identical stdout, stderr and status. Caches warmed by the parent no longer mask modern brace errors. The ten SSC hashes matched. Default fixes applied 1,157 edits and formatting changed ten files. The final bytes matched the parent in every file. Both second diffs were empty, repeat writes were byte-stable and all four warm converged modes logged ten hits.

**Release process times in milliseconds.** Follow the [phase 5.1 procedure](#phase-51-verification) with both binaries interleaved. Each cell gives the first launch / median of the next 15. The last column gives the parent's pristine uncached median.

| Command | Pristine `-n` | Pristine cache | Converged `-n` | Converged cache | Parent pristine `-n` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `check` | 12.313 / 11.024 | 11.895 / 11.878 | 8.934 / 8.929 | 9.051 / 4.067 | 11.543 |
| `check --fix` | 15.954 / 15.172 | 16.105 / 15.239 | 10.055 / 8.759 | 8.805 / 4.272 | 15.859 |
| `format --check` | 20.203 / 22.099 | 21.259 / 21.886 | 10.584 / 10.758 | 9.715 / 4.190 | 26.031 |
| `format` | 15.242 / 16.325 | 17.501 / 16.525 | 9.856 / 10.505 | 10.164 / 3.933 | 16.927 |

**Memory and scaling.** On the 4,094 Stata 19 base ado files, uncached JSON lint peak RSS fell from 539,432 to 73,708 KiB and wall time from 0.95 to 0.42 seconds (medians of three runs). The new binary emitted 85,018 lint records compared with 83,838 before. JSON and JSON Lines agreed record for record. Ruff's `ruff_db/src/diagnostic/render/json.rs` uses `collect_seq`. Stuff uses `SerializeSeq` to emit each borrowed report as the CLI visits sorted per-file results. Those results remain in memory.

The table gives median release stdin times in milliseconds for the last three doublings, with five runs for formatting and three for linting. Use `--isolated -n -` and discard both streams. These are synthetic inputs.

| Workload | Sizes | Parent | Phase 5.2 |
| --- | --- | --- | --- |
| Format `display 1;` repeated on one physical line | 2k / 4k / 8k | 12.2 / 35.9 / 122.1 | 4.9 / 8.4 / 16.6 |
| Lint `sum x` followed by inline block comments | 4k / 8k / 16k | 22.6 / 83.6 / 324.8 | 1.2 / 1.8 / 2.1 |
| Lint a quoted string of unmatched backtick and letter pairs | 4k / 8k / 16k | 32.6 / 122.6 / 499.1 | 1.4 / 1.5 / 1.6 |
| Lint computed program definitions followed by as many `sum x` calls | 2k / 4k / 8k | 55.6 / 209.0 / 826.0 | 5.3 / 9.2 / 17.9 |

With 8,192 files across 256 directories and 64 configs, the median of 11 subsequent `check -n --show-files` runs fell from 52.6 to 31.0 ms. The isolated median fell from 24.1 to 17.2 ms. Keep the walker lock for now because overlapping roots share configuration and alias decisions. Ruff's worker-local collection would require preserving those decisions across workers.

### Phase 5.1 corrections

- **Reports.** In `stuff/src/fs.rs`, check destinations before and after creating missing parents. Compare the opened file's identity with every input even when its hard link count is one. A path such as `missing/../report` can expose a symlink after directory creation.
- **Expressions.** In `stuff_stata_parser/src/parser/command.rs`, preserve the right-hand side of `egen` as an opaque expression. A wildcard in a varlist and a multiplication sign can have identical tokens. Even spacing in a real expression can affect a generated variable label. Three new opaque spans in `wgtcollapse-example.do` are the arguments to `egen` on lines 190, 193 and 198.
- **Protected source.** In `stuff_stata_parser/src/{lexer,parser/statement}.rs`, use the same protected-command handling inside single-line conditions. Keep ambiguous input rows through EOF when there is no explicit terminator. Track inline Mata block comments across physical lines and recognize braced Mata and alternative closing markers.
- **Statement boundaries.** Preserve single-line conditions when a macro joins a possible command name. Accept standalone simple modifiers such as `capture noisily` and the bare `#delimit` and `#delimit cr;` forms. Retain the strict diagnostic for unsupported delimiter arguments.
- **Local options.** In `stuff_stata_semantic/src/model.rs`, possible program definitions still veto unsafe edits file-wide. Only an earlier unconditional definition can authorize an option expansion at a direct top-level call. Invalidate those bindings on drops, clears and uncertain dispatch. The parser's set of known declarations only helps locate option spans.
- **Stored results.** `stuff_stata_semantic/src/cmdline.rs` distinguishes literal command reads, potentially sensitive computed keys and weight-expression reads. Protect the original weight expression before an observable `e(wexp)`. For possible command-text reads, exempt simple prefixes removed by Stata and keywords known not to supply stored command lines. Literal `cmdline` reads retain the broader restriction.
- **Directives.** Keep `// fmt: skip` attached across multiline block comments. C001 preserves star comments whose conversion would activate formatter controls. The linter and formatter share the marker recognizer from `stuff_stata_trivia` through `stuff_stata_index`. Keep `noqa` scoped to the physical line.
- **Discovery.** As in Ruff's `ruff_workspace/src/resolver.rs`, include the invocation project in nearest-ancestor lookup and resolve discovered configuration paths at their lexical location. Use canonical identity to detect inheritance cycles. Stuff additionally groups requested names by canonical target before dispatch. Prefer explicit files and then lexical order for reporting. Combine the restrictions from each applicable name before linting or writing.

### Phase 5.1 verification

The new and extended regression checks produced 19 failing tests on `422eb18`. All 136 tests passed with none ignored on the corrected tree and a private export without Git metadata, references, Stata or Python on the toolchain path. Rustfmt, strict all-target Clippy and the locked offline release build passed. Both stripped binaries were byte-identical at 4,527,968 bytes, up 45,056. The normal and build dependency tree still has 96 distinct external packages.

Stata SE 18 and 19 each ran 29 original programs and five variants per program covering default fixes, formatting, both orders and suppression insertion. All 348 runs passed the return-code, completion and case-specific result checks. The filesystem and configuration probes passed 521 cases. In read-only scans of installed ado files, syntax diagnostics affected 226 files in 18 and 237 in 19, down 30 and 31 respectively with no new rejections.

All ten SSC input digests matched. The snapshots contain 8,348 statements and 792 opaque spans. Default fixes still applied 1,157 edits and formatting changed ten files. Cached and uncached second diffs were empty and repeat writes byte-identical. Two final outputs differ from the parent. Computed result reads in `estout.ado` conservatively restrict reflow across the file because programs can execute out of order. A conditional inline Mata call in `reghdfe.ado` keeps its original layout.

**Release process times in milliseconds.** Follow the [4C procedure](#phase-4c-verification) with both binaries interleaved, seed 4, using each binary's own converged copies. Each cell gives the first launch / median of the next 15. The final column gives the parent's pristine uncached median. All four warm converged modes logged ten hits. Changes in formatter coverage affect the timing comparison.

| Command | Pristine `-n` | Pristine cache | Converged `-n` | Converged cache | Parent pristine `-n` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `check` | 11.492 / 11.337 | 12.552 / 12.218 | 9.299 / 9.320 | 9.130 / 4.321 | 11.603 |
| `check --fix` | 16.550 / 16.087 | 16.664 / 15.949 | 9.509 / 9.313 | 10.387 / 4.352 | 15.835 |
| `format --check` | 27.968 / 26.434 | 25.972 / 26.789 | 9.054 / 10.495 | 11.883 / 4.192 | 32.409 |
| `format` | 16.923 / 17.229 | 17.501 / 17.006 | 9.856 / 11.609 | 10.647 / 4.269 | 19.160 |

### Phase 5 audit baseline

The original 120 tests passed offline. The stripped binary measured 4,482,912 bytes with 96 external packages. The [combined workflow](crates/stuff/tests/cli/ssc.rs) applied 1,157 default fixes and formatted ten files. The audit still found four critical failures. Report output could overwrite a source, `egen` formatting changed a row total from 6 to 14, and default fixes could rewrite input data or swallow commands following inline Mata. An end-of-program marker detected lost execution even when Stata returned success.

The installed base ado trees contained 4,419 distinct file contents. Stuff reported syntax diagnostics in 256 of 3,872 files in Stata 18 and 268 of 4,094 in Stata 19. Classify these by cause before treating them as parser defects. All 3,825 successfully formatted Stata 19 files were stable on repetition. This check alone cannot establish equal results.

### Phase 4C.1 review corrections

- **Reports.** Discover inputs before opening a lint report. Compare resolved paths and file identities, including hard links to files found during directory traversal. Reject a missing input that doubles as an output destination. Use device and inode numbers for Unix paths and the existing `same-file` package for redirected stdin and non-Unix paths.
- **Per-file errors.** The resolver returns file-specific failures alongside usable paths. `Diagnostic.kind` distinguishes lint rules, invalid syntax and file errors. Emit `E902` for lint and `io` for format checks in path order alongside the other findings. Missing inputs yield status 1 for ordinary lint checks and 2 for format checks. Invalid project configuration still stops discovery.
- **Suppression writes.** Prepare all edits and check access to the files that need changes before writing. Fail the batch before writes on discovery, read, parse or preflight errors. A later write failure reports each successful and failed path. Each replacement retains the intervening-edit check.
- **Cache isolation.** Before cache initialization, check the root, version directory and shard for symlinks. Use uncached processing if a link is present. This prevents a linked source directory from receiving the cache's wildcard `.gitignore`.
- **Retention.** Refresh hits through the existing cache update queue after one day. This bounds writes on repeated runs and persists recent use even if every lookup hits. A later invocation scanning other files can then prune entries idle for over 30 days without dropping recently reused files.

Rustfmt, strict Clippy, the locked offline release build and all 120 tests passed in the sandbox. The stripped Linux x86-64 binary measured 4,482,912 bytes. Independent checks covered 23 report destination and redirection cases, 12 mixed-input JSON and JSON Lines cases, suppression batches with preflight and late failures, cache symlinks and simulated 32-day aging. Seven small do-files preserved their results after suppression insertion in both Stata 18 and 19. The ten-file SSC workflow applied 1,157 fixes, formatted ten files and produced empty second diffs and byte-identical repeat writes.

### Phase 4C verification

Rustfmt and its check, strict all-target workspace Clippy, the locked offline release build and all **110 tests** passed with none ignored. The stripped Linux x86-64 binary measured **4,409,184 bytes**, up 335,888 from 4B.1. The normal and build dependency tree still has 96 distinct external packages. The CLI uses the existing `ruff_cache` and `walkdir` packages directly and enables clap’s environment support. The linter now uses `ruff_source_file` directly for physical lines. A fresh export without Git metadata or references passed the same offline suite with Stata and Python unavailable. Its stripped release binary was byte-identical.

Compared the release binary with installed Ruff 0.17.7 in **143 paired invocations**. Exit status, stdout and stderr routing, file changes and the tested summary patterns agreed. Compared transformed bytes with language-specific expectations. The help inventories contain the same eight global flags, 36 of 41 check flags and 19 of 23 format flags. The [matrix](#phase-4c-cli-parity) accounts for every omission.

Another 50 invocations of a temporary installation with only Stuff on `PATH` covered invalid configuration, output destinations, read-only sources, bad UTF-8, malformed syntax, exclusions, response files, stdin, docs and cache controls. Invalid transformations left source bytes intact. Tests covered intervening writes, same-size edits with the old timestamp, permission changes, per-file settings, corrupt caches, deterministic parallel output and symlinks.

All ten SSC SHA-256 digests matched (456,139 bytes). On temporary copies the release CLI reported **1,157 safe fixes** (ABR001 857, ABR002 2, ABR003 36 and C001 262). It applied all fixes and formatted **ten files**. Both second diffs were empty with and without caching. Two further writes left identical bytes. Six CRLF and four LF files retained their endings. The structural snapshots and shared preservation assertions passed. Cached and uncached reports, statistics and diffs agreed.

A separate suppression pass on pristine copies added 1,073 directives, reported 28 skipped lines and made no changes on repetition. `--ignore-noqa` recovered all 1,157 findings. Another 120 cases covered CRLF, LF, CR, both delimiter modes and explanations containing codes. Stata SE 18 and 19 ran a targeted do-file before and after eight directives in both delimiter modes. Each run passed assertions for the median (3), weighted mean (11/3), semicolon-delimited mean (6) and regression coefficient (2). Stored regression command text also matched.

**Release wall time in milliseconds.** Each cell shows the first process launch / median of the next 15. Use the [phase 3 procedure](#phase-3-baseline), interleaving the 16 command, corpus and cache combinations in shuffled order (seed 4) on separate temporary copies. Run each command with `--isolated .` and redirect both streams to `/dev/null`. Start enabled runs with empty Stuff caches. Restore pristine inputs before writes outside the timed interval. The converged tree is the result of safe fixes followed by formatting.

| Command | Pristine, `-n` | Pristine, cache | Converged, `-n` | Converged, cache |
| --- | ---: | ---: | ---: | ---: |
| `stuff check` | 29.821 / 28.935 | 32.512 / 31.037 | 22.752 / 23.069 | 22.727 / 8.696 |
| `stuff check --fix` | 50.114 / 47.625 | 47.847 / 47.438 | 24.836 / 23.153 | 27.583 / 8.948 |
| `stuff format --check` | 105.168 / 101.882 | 103.150 / 103.923 | 35.582 / 35.868 | 33.509 / 8.735 |
| `stuff format` | 57.887 / 57.069 | 59.510 / 58.513 | 34.969 / 37.180 | 37.855 / 8.498 |

On pristine inputs report and format-check returned 1 and both write commands returned 0. Findings and pending edits require processing on every run. On converged inputs all commands returned 0 and verbose runs confirmed ten hits each. The pristine uncached `format --check` median rose from 59.931 ms in 4B to 101.882 ms. It now constructs and renders full change diagnostics. Machine load varied between phases, so use the interleaved results for cache comparisons.

### Phase 4C comparison with Ruff 0.17.7

- `ruff/src/{args,lib,resolve}.rs` map to the same paths in `stuff`. Keep `GlobalConfigArgs`, `partition`, `resolve`, `run` and `run_command`. Share file flags and cache controls between commands. Decode inline overrides as typed configuration during argument parsing. Dedicated flags take priority over inline overrides, then explicit or discovered TOML. As in Ruff, the first repeated scalar override wins. The current directory anchors explicitly supplied paths. Discovered paths use their defining configuration directory. The hidden filename wins ties.
- `ruff_workspace/src/{options,configuration,settings,resolver}.rs` retain the existing Stuff boundaries. `Options::metadata` comes from the same declarations as deserialization. `commands/{config,linter,rule}.rs` expose text and JSON for the supported settings and the two families from `stuff_linter/src/registry.rs`. Rule JSON omits upstream source, category and release history. Stata rules have no documentation URLs.
- `ruff/src/{printer,diagnostics,commands/format}.rs` map to a shared local emitter and the same CLI paths. Use `ruff_command_line::TerminalColor` and Unicode locations. For `format --check`, trim common Unicode prefixes and suffixes to produce one safe replacement edit per changed file. Text layout, excerpts, colors and debug logs are simpler than Ruff’s `ruff_db` rendering. Statistics use text or JSON. As in Ruff, JSON Lines statistics with findings return 2. File diffs stay on stdout with `-o`. Stdin writes keep transformed source on stdout and lint summaries on stderr.
- `ruff/src/commands/add_noqa.rs` and `ruff_linter/src/{linter,noqa}.rs` map to the same modules. `add_suppressions_to_path` returns the transformed buffer, count and skipped rows. The CLI owns writes. Combine codes per physical line, keep explanations, use ` -- ` before a new reason and preserve existing comments. A code applies to every matching finding on that line, even across semicolon boundaries. Skip continuations, spanning tokens, metadata, protected code and trailing formatter directives. Reparse and compare executable tokens, delimiters and remaining diagnostics before `write_if_unchanged`. Reject stdin and malformed input. The comparison and rename remain separate operations.
- `ruff/src/cache.rs` maps to `stuff/src/cache.rs`. `PackageCacheMap` groups by project root. `Cache` uses versioned JSON with Ruff’s `CacheKeyHasher`, synchronized updates and sibling-file replacement. No package or notebook model is needed. Keys cover resolved rules, formatting options, mode, paths, permissions, timestamp and source bytes. Effective per-file rules include target restrictions. Reuse only clean lint results and formatted files. Stdin and suppression writes bypass the cache. Reading bytes on hits catches timestamp-preserving edits. Unreadable or corrupt caches fall back to processing. Concurrent writers can lose hits. `clean` removes real `.stuff_cache` directories below the working directory without following symlinks. As in Ruff, custom names require separate cleanup.
- CLI regressions live under `crates/stuff/tests/cli/`, including `cache.rs` for subprocess checks across invocations. Adaptations retain [Ruff’s MIT notice](LICENSE-RUFF).

### Phase 4B.1 review corrections

The formatter protects the physical scope of `// noqa` across semicolon-delimited statements, including commands that share a line. A trailing `// fmt: skip` on a separate terminator line protects the whole logical statement. Simple variable lists reflow between annotated continuations and indent the next term by one additional level. The [macro policy](#canonical-formatting) is documented in `stuff format --help` and covered by the macro fixtures.

Rustfmt, strict Clippy, the locked offline release build and all 94 tests passed. The stripped binary measured 4,073,296 bytes. Independent checks covered 160 suppression cases and 144 annotated continuation cases. Thirteen do-files at widths 18 and 88 under Stata 18 and 19 preserved return codes and observed results in all 52 comparisons, including quote-generating macros marked for suppression. All ten SSC hashes matched. The combined workflow applied 1,157 safe fixes and formatted ten files. Both second diffs were empty and repeat writes were byte-identical.

### Phase 4B verification

Rustfmt and its check, strict all-target Clippy and all **92 tests** passed with none ignored. The parser now recognizes the two layers of the SSC `twoway` example. The ten snapshots still cover 456,139 bytes, 8,348 statements, 1,066 comments and 464 continuations, with 789 opaque ranges (down one). All 684 synthetic combinations and 50 corpus cases (ten files at widths 1, 20, 40, 88 and 120) converged on a second format pass.

The locked offline release build passed without warnings. The stripped Linux x86-64 binary measured **4,073,296 bytes**, up 69,632 from 4A.1. The normal and build dependency tree still has 96 external packages. The formatter now depends directly on the existing local `stuff_stata_semantic` and `stuff_stata_stdlib` crates. A fresh export without Git metadata, reference checkouts or Stata on `PATH` passed the same 92 tests offline and produced a byte-identical release binary.

All ten original SHA-256 digests matched. On temporary copies the [combined workflow](crates/stuff/tests/cli/ssc.rs) applied **1,157 safe fixes** (C001 262, ABR001 857, ABR002 2, ABR003 36) and formatted **all ten** files. Both second diffs were empty. Both repeat writes were byte-identical. Reviewed changes across all packages, including the APC semicolon blocks, the IPFRAKING plot, annotated continuations, long declarations, macro joins and protected regions. All six CRLF and four LF files kept their respective endings.

Stata SE 18 and 19 matched the originals on ten targeted do-files per edition. Nine completed successfully and one intentionally failed with `r(9)`. Comparisons covered return codes, weighted mean (−18.5), coefficient (9), raw arguments, `e(cmdline)`, macro expansion, compound quotes, split names, subscripts, delimiter modes, option parsing including a wildcard, and a two-layer plot.

Release process timings follow the [phase 3 procedure](#phase-3-baseline) on pristine copies. Runs include process startup with normal OS caching and no Stuff result cache. A concurrent local LLM workload skewed these measurements. They are unsuitable for comparisons across phases.

| Release command | First run | Median of next 15 | Exit |
| --- | ---: | ---: | ---: |
| `stuff check --isolated .` | 45.639 ms | 44.630 ms | 1 |
| `stuff check --fix --isolated .` | 49.254 ms | 49.283 ms | 0 |
| `stuff format --check --isolated .` | 56.441 ms | 59.931 ms | 1 |
| `stuff format --isolated .` | 58.397 ms | 63.328 ms | 0 |

**Coverage limits.** Only fully modeled expressions and statically recognizable command parts can be reformatted safely. Dynamic declarations, grouped varlists, raw macro values, display directives, unknown commands, unsupported plot grammars (including `||`), embedded languages and input data retain source slices. Plot recognition covers parenthesized `scatter`, `line` and `connected` with simple names and `function y=` with a parsed expression. Existing local definitions and detected reads of stored command text can prevent edits. Runtime macro expansion and external program definitions remain outside the static model. The soft target can be exceeded by unsplittable terms, comments or continuation markers.

### Phase 4B comparison with Ruff 0.17.7

- `ruff_python_formatter/src/{lib,context,module/mod_module,statement/suite}.rs` map to the same files in `stuff_stata_formatter`. Keep `format_module_source`, `format_module_ast`, `FormatNodeRule::fmt_fields` and `FormatSuite`. The context now borrows the lossless tokens and semantic model inputs. Handwritten dispatch replaces upstream generated node wrappers. The cursor tracks original gaps because Stata can observe token adjacency.
- `ruff_python_formatter/src/expression/{expr_bin_op,expr_unary_op,expr_call,expr_subscript}.rs` retain their paths. `statement/stmt_assign.rs` and `other/{arguments,keyword}.rs` correspond to Stata commands, macro definitions, options, weights and plot layers. `builders.rs` uses `ruff_formatter` groups, conditional elements, fills, indentation and printer widths. Stata breaks need an explicit continuation or semicolon mode. Keep source parentheses and original operator spellings.
- `ruff_python_formatter/src/{comments/format,verbatim}.rs` and `ruff_python_trivia/src/comments.rs` map to formatter gap handling and token-indexed suppression ranges. Line comments and nested block comments have different effects on joins. Raw source slices preserve embedded languages, data, opaque syntax and mixed terminators. Use Ruff's native CR setting for CR-only files.
- `ruff_python_parser/src/parser/{statement,expression}.rs` map to Stata's existing `parser/{command,expression}.rs`. The parser exposes simple parenthesized `twoway` layers and fully parsed matrix right-hand sides. Reuse statement and option positions, expression precedence and AST visitors. `stuff_stata_semantic` now shares shadow checks and the linter's existing stored-command read detection with formatting.
- Ruff's `tests/{fixtures,normalizer}.rs` correspond to [fixtures](crates/stuff_stata_formatter/tests/fixtures.rs) and [output validation](crates/stuff_stata_formatter/src/validate.rs). Direct output snapshots use Ruff's path-based names without adding a snapshot library. Reparse changed buffers before returning them to either CLI path. Compare token spellings, logical boundaries, statement and expression structure, comment placement, metadata columns, macro and block-comment joins, protected and suppressed bytes. Normalize only layout whitespace, blank lines, bare continuations inside statements and ordinary line-comment padding. The CLI writes only after validation and an intervening-edit check.

### Phase 4A.1 review corrections

- Treat a block comment between adjacent name fragments as a potential join. Preserve the original fragments and comments, including nested, chained and multiline comments. Keep the distinction between `sum/*note*/marize` and `sum /*note*/ x` in future formatting rules.
- The parser joins fragments for structural decisions while retaining all raw tokens. The stored-command check also recognizes split reads such as `e(cmd/*note*/line)` and conservatively protects possible reads in bare macro references.
- A macro in a program name can shadow both a command spelling and its expansion. Use the literal prefix and suffix to exclude impossible matches. Withhold call-site edits for possible matches, including options and weights. A fully dynamic program name can suppress abbreviation fixes across the file.
- For a star comment, recognize its own suppression or the first valid whitespace-delimited `// noqa` marker. Ignore later slashes in explanations, including URLs.

Rustfmt, strict Clippy, the locked offline release build and all 74 tests passed. The stripped Linux x86-64 binary measured 4,003,664 bytes. Default fixes preserved return codes and observed output in 39 targeted do-files under both Stata 18 and 19. Separate CLI checks covered 240 combinations of rule selection and fix safety, plus 26 suppression cases. The ten-file SSC workflow still applied 1,157 fixes and formatted six files. Both second diffs were empty and second writes were byte-identical.

### Phase 4A vocabulary

The [development extractor](scripts/extract_stata.py) reads syntax diagrams, option table keys and weight minima from both installed help trees. Run `python3 scripts/extract_stata.py summarize regress describe label syntax` with the desired topics. Review each row against its command, syntax variant and argument form. The binary compiles only the reviewed facts in [builtins.rs](crates/stuff_stata_stdlib/src/builtins.rs) and [options.rs](crates/stuff_stata_stdlib/src/options.rs). Offline builds, tests and runs require no help files, Stata or Python.

- **Versions.** The first inventory is the intersection of Stata 18 and 19. Explicit versions and files without a version use the same common spellings. No edition-specific entries or version switch ship in 4A. Older compatibility modes have no independent inventory.
- **ABR001.** The 22 command targets are `correlate`, `count`, `describe`, `display`, `ereturn`, `estimates`, `forvalues`, `generate`, `global`, `label`, `list`, `local`, `matrix`, `program`, `regress`, `rename`, `return`, `save`, `scalar`, `sort`, `summarize` and `tabulate`. Prefixes cover `bysort`, `capture`, `noisily` and `quietly`. Subcommands are scoped to `program`, `label`, `estimates`, `return` and `ereturn`. Exact spellings take precedence. Installed wrappers are reviewed separately. `rep` remains unresolved.
- **ABR002.** The 44 distinct option names cover 14 commands. Lookup distinguishes flags from parenthesized arguments, `describe` in memory from `using`, one-way from two-way `tabulate` with plain variable names, and `label define` from other subcommands. Unknown names, ambiguous variants and dynamic lists are left alone. Option arguments and declaration spelling stay literal. Calls can resolve even with ABR001 disabled.
- **Local programs.** File-wide shadow checks cover the command spelling and its target. A call following a static definition can use one unconditional `syntax` declaration with optional leading `version` and only simple `display` statements afterwards. Uppercase letters set the minimum, including the required `no` in `noCONStant`. Lowercase names require exact spelling. Skip collisions, duplicate definitions, raw argument inspection, catch-all options and dynamic dispatch. There is no runtime macro expansion, execution-order analysis or cross-file lookup.
- **ABR003.** `Weight::canonical_name` delegates to the four reviewed weight types. Keep generic weights, subscripts and unresolved lists unchanged. Coverage still depends on parsed weight positions, so `svyset` remains opaque.
- **Safety.** A later detected read of `e(cmdline)` or `r(cmdline)` makes call edits unsafe. With a read and a program or block in the same file, conservatively extend that restriction to the whole file because execution can revisit earlier source. This can flag unrelated calls. Static weight declarations stay safe. C001 fixes only standalone single-line star comments in newline mode. Preserve `*!`, continued comments and semicolon-mode stars. A star token can carry its own `* noqa: C001` or trailing `// noqa: C001`.

### Phase 4A verification

Rustfmt and its check, strict Clippy, the locked offline release build and all **68 tests** passed with no ignored tests. The stripped Linux x86-64 binary measured **3,995,472 bytes**, up 73,728 from phase 3.1. The normal and build dependency tree still has 96 external packages. Only the local `stuff_stata_stdlib` and `stuff_stata_semantic` crates were added. A fresh export without Git metadata or reference clones passed the same offline build and 68 tests with Stata and Python absent from `PATH`. Its binary size matched. Ruff lint, formatting and ty passed on the extractor.

Stata SE 18 and 19 agreed on 150 successful `unabcmd` records. Reviewed 23 forwarding files per edition. Of 85 controlled probes per edition, the intended negative cases `rep` and `regress, v(robust)` failed with 199 and 198. Before and after fixes, both editions produced the same comment-boundary markers, median (5006.5), coefficient (286.01678) and parsed local options.

All ten SSC input hashes matched. The parser recognized 37 formerly opaque calls (`eret`, `est`, `ret`, `la`, `lab`, `ren`), leaving 790 opaque ranges. On temporary copies the release CLI applied **1,157 safe fixes** across all ten files (C001 262, ABR001 857, ABR002 2, ABR003 36). Formatting changed six files. Second checks and diffs were clean and second writes were byte-identical. The [combined test](crates/stuff/tests/cli/ssc.rs) checks the expected spellings, trivia, boundaries and protected regions.

Using the [phase 3 timing procedure](#phase-3-baseline) on pristine copies, each measurement includes process startup and normal OS caching.

| Release command | First run | Median of next 15 | Exit |
| --- | ---: | ---: | ---: |
| `stuff check --isolated .` | 15.182 ms | 16.283 ms | 1 |
| `stuff check --fix --isolated .` | 14.398 ms | 15.000 ms | 0 |
| `stuff format --check --isolated .` | 12.720 ms | 12.861 ms | 1 |
| `stuff format --isolated .` | 14.205 ms | 12.938 ms | 0 |

### Phase 4A comparison with Ruff 0.17.7

- `ruff_linter/src/{linter,checkers/tokens,checkers/ast/mod}.rs` map to `check_path`, `check_tokens` and `check_ast` in the same Stuff paths. The four rule modules use `AlwaysFixableViolation`, the shared `LintContext` and Ruff edits. Stuff passes lossless tokens and source directly and omits Python-specific checker arguments. Rule tests use direct range and edit assertions with paired Stata fixtures instead of adding snapshot dependencies.
- `ruff_python_stdlib/src/{builtins,sys/builtin_modules}.rs` and `scripts/generate_builtin_modules.py` map to reviewed command and option tables and a development-only extractor. Stata help diagrams also contain nested values and wrapper names. Manual review and execution probes keep those from becoming inferred aliases.
- `ruff_python_ast/src/nodes.rs` and `ruff_python_parser/src/parser/statement.rs` map to explicit Stata keyword, prefix and subcommand spans. `ruff_python_semantic/src/{model,binding}.rs` map to a small program and option model. `SemanticModel::resolve_names` visits static names in context for both lint and validation. Stata programs can receive unparsed arguments, so unsupported bindings stay unresolved.
- `ruff_linter/src/fix/mod.rs` still maps to `fix_file`. Stuff additionally checks each reparse in `fix/validate.rs`. Only exact marker conversions or full expansions resolving to the same name and role are permitted. Every other token, including each logical boundary, must match literally.

### Phase 3 interfaces

| Consumer | Contract to preserve |
| --- | --- |
| CLI and workspace | Each command partitions arguments, normalizes virtual paths and calls `resolve::resolve`. `project_files_in_path` returns `ProjectFiles` with sorted, deduplicated `ResolvedFile` values, a `Resolver` and per-path discovery errors. For aliases use `path()` for reporting, `target()` for I/O and `linter_settings(&resolver)` to respect both sets of restrictions. Invocation modes come from `RootProject.project.settings`. |
| Linter | `lint_only(path, settings, noqa, source)` returns `LinterResult`. `lint_fix(path, noqa, unsafe_fixes, settings, source)` returns a fallible `FixerResult` with the final diagnostics, `Cow<str>` and per-rule counts. Both call `check_path` with a recovering parse and `Indexer`. Syntax errors prevent AST fixes. Diagnostics and edits use half-open byte ranges in the corresponding buffer. |
| Formatter | `format_module_source(&str, StataFormatOptions) -> Result<Printed, FormatModuleError>` uses `parse_module`, `Indexer::from_tokens` and `format_module_ast`. Changed output must reparse and pass the [phase 4B checks](#phase-4b-comparison-with-ruff-0177), including logical statement boundaries. Only the CLI renders Unicode locations, diffs and writes. |
| Shared AST | `Weight::canonical_name` resolves the four static types. Only edit `Weight.names`. Generic weights, observation indices and unresolved syntax stay untouched. Dynamic lists beginning with a recognizable type are opaque. Both consumers use the same statement ranges and token trivia. |

### Phase 3.1 corrections

- **Weight fixes.** `ABR003` skips calls to statically named programs defined in the same file, including the `reg` through `regres` wrappers for a local `regress`. For calls preceding a detected read of `e(cmdline)` or `r(cmdline)`, the rule reports the abbreviation and requires `--unsafe-fixes` to rewrite it. This conservative source-order check can flag unrelated calls. It cannot resolve runtime-generated names or cross-file dependencies. Static `syntax` weight lists remain eligible for safe fixes.
- **Paths.** Normalize relative patterns and virtual filenames. Preserve the supplied path for settings and reporting, and use the canonical target to deduplicate files and write through symlinks. Check exclusions and per-file ignores under both names.
- **Formatting and CLI.** Preserve the starting column of `*!` comments. Honor `// noqa -- reason` and coded suppressions. Successful stdin formatting returns 0 in write mode, including with `--exit-non-zero-on-format`. Check and diff modes still signal pending changes.

Rustfmt, strict Clippy, the locked offline release build and all 57 tests passed. The stripped Linux x86-64 binary measured 3,921,744 bytes. Independent verification covered 28 path cases and seven symlink cases. Stata 19 confirmed that default fixes preserved the command-text assertion and local program arguments, and that `which` still reported the version in the formatted APC fixture. Eight suppression cases and three stdin modes matched Ruff 0.17.7. The ten-file SSC workflow applied 36 fixes and formatted six files. Both second passes were byte-identical.

### Phase 3 baseline

Rustfmt (`cargo fmt --all` and `cargo fmt --all --check`), strict workspace Clippy, `cargo build --workspace --release --locked --offline` and all **49 tests** passed. The locked offline suite also passed with a fresh target in an export without Git metadata, `.references` or Stata on `PATH`. No test failures or unused Ruff dependency warnings remain.

The [combined CLI test](crates/stuff/tests/cli/ssc.rs) exercises all ten SSC files on temporary copies. The release binary applied **36 safe ABR003 fixes in five files**. Formatting then changed six files and left four unchanged. Both second diffs were empty and both second writes left identical bytes. All ten original hashes passed. The tests compare token kinds and spellings, command boundaries, macros, comments, protected statements and opaque ranges. They also cover invalid input, read-only files, intervening edits, conflicting fixes, stdin streams and nested configuration.

On Linux x86-64 with 16 logical CPUs and rustc 1.100.1 the stripped binary measured **3,852,112 bytes**, up from 874,080 in phase 2.1. `cargo tree -p stuff -e normal,build` included 96 distinct external packages, up from 82. The CLI now uses TOML, globset, ignore, Rayon and similar alongside the pinned Ruff crates.

| Release command | First run | Median of next 15 | Exit |
| --- | ---: | ---: | ---: |
| `stuff check --isolated .` | 24.067 ms | 20.715 ms | 1 |
| `stuff check --fix --isolated .` | 23.560 ms | 21.705 ms | 0 |
| `stuff format --check --isolated .` | 35.289 ms | 37.723 ms | 1 |
| `stuff format --isolated .` | 24.399 ms | 27.335 ms | 0 |

Measure subprocess wall time in a temporary 456,139-byte SSC tree with both output streams redirected to `/dev/null`. Restore pristine inputs before writes outside the timed interval. These are fresh process launches with normal OS caching. No filesystem cache flush or Stuff result cache was used.

### Phase 3 comparison with Ruff 0.17.7

- `ruff_workspace/src/{pyproject,resolver,configuration}.rs` map to `stuff_workspace/src/{stuff_toml,resolver,configuration}.rs`. Two Stata configuration filenames replace Python project metadata. The resolver uses ancestor lookup, `ignore` traversal and an ordered file map. It omits Python package roots, user-level Python defaults and persistent caching.
- `ruff_linter/src/{codes,registry,rule_selector,violation}.rs` map to handwritten rule metadata, selector matching and violation traits for one family. `message::Diagnostic` and `stuff/src/printer.rs` replace `ruff_db` rendering. Full output uses a one-line excerpt and JSON has no documentation URL. `fix/mod.rs` uses published `ruff_diagnostics` edits and isolation. A fresh parse replaces notebook source maps. `fix/validate.rs` compares token streams after canonicalizing only parsed weight names.
- `ruff_python_formatter/src/{generated,comments/mod,verbatim}.rs` map to handwritten node dispatch, suite gaps and verbatim statement interiors. Stata line breaks affect execution. The printer indents only existing boundaries, preserving continuation lines, block comment interiors and original terminators. Literal CR bytes use `FormatElement::SourceCodeSlice` directly because the upstream slice builder requires LF.
- `ruff/src/{diagnostics,commands/format}.rs` map to the corresponding Stuff modules with a shared `fs::write_if_unchanged`. Stage a sibling file, preserve permissions and compare source bytes before rename to avoid truncation on failure. The comparison and rename are separate operations. Ruff adaptations retain the [MIT notice](LICENSE-RUFF).

**Remaining scope at phase 3.** ABR003 follows the existing command grammar. For example, `svyset` is opaque. The formatter accepts the width setting but inserts no wraps. Only trailing physical-line `// noqa` suppressions are implemented. The [command contract](#command-contract) below describes the release target. Phase 4 still owns the other rules, settings and rule documentation commands, CLI parity matrix, automatic suppressions, statistics, output files, color and verbosity, cache controls and decisions on watch, ranges and additional formats.

### Phase 2.1 parser corrections

The parser distinguishes observation subscripts from weight clauses and accepts subscripts in single-line `if` conditions. `ExprSubscript` follows Ruff's `value` and `slice` layout with an optional `column` for Stata matrix indexing. Frame blocks use the existing prefix block representation. The lexer preserves a continued star comment as one token, so `C001` can skip the entire comment if its source range spans multiple physical lines.

The parser accepts `#d`, `#de`, `su`, `g`, `ge`, `inp`, `inpu` and `m:` in their respective contexts. The SSC snapshots now contain 827 opaque ranges, down from 866. The parser recognized 35 matrix expressions, three `su` statements in `oaxaca.ado` and one `_b[_cons]` expression in `reghdfe.ado`.

Rustfmt, strict Clippy, the locked offline release build and all 28 tests passed, including eight new regression tests. The release CLI accepted all ten SSC files. Its acceptance and rejection decisions agreed with Stata 19 on 30 targeted do-files. The stripped Linux x86-64 binary measured 874,080 bytes. The two unused dependency warnings from phase 2 remain until phase 3.

### Phase 2 baseline

At `c078014`, the locked offline release build, Rustfmt, strict Clippy and all 20 tests passed. `stuff check` returned 0 for all ten SSC files and 1 for malformed syntax and invalid UTF-8 with Unicode locations. The stripped Linux x86-64 binary measured 865,888 bytes with 82 external packages in the normal and build dependency tree. The fixtures verified all hashes, exact reconstruction of 456,139 bytes, containment, recovery and the [structural assertions](#test-suite). The [snapshots](crates/stuff_stata_parser/tests/snapshots/) recorded 8,348 statements, 1,066 comments, 464 continuations, 70 inline Mata calls, four Mata blocks, one input block and 866 opaque ranges. Most opacity comes from package-specific commands and dynamic fragments. The command grammar is a subset. Macro expansion and embedded language validation are outside the grammar.

Compared with Ruff 0.17.7:

- `ruff_python_ast/src/generated.rs` maps to handwritten `stuff_stata_ast/src/nodes.rs` for the smaller grammar. `visitor.rs` walks typed nodes and `comparable.rs` compares modeled expressions. Opaque expressions retain identity.
- `ruff_python_parser/src/token_source.rs` supplies individual tokens. Stuff batches significant tokens by logical statement and retains all trivia. `parser/command.rs` handles Stata clauses. `Parsed<T>` owns syntax, tokens and errors together. Only module mode is supported.
- `ruff_python_trivia/src/comment_ranges.rs` and `ruff_python_index/src/indexer.rs` map to comment, continuation, statement and protected ranges. Stuff indexes explicit trivia instead of inferring gaps.
- At the phase 2 checkpoint, `stuff/src/commands/check.rs` checked explicit files with concise diagnostics. Parser fixtures used direct snapshot comparisons to avoid new dependencies. Cargo reported `ruff_formatter` and `ruff_diagnostics` as unused until phase 3.

### Phase 1 baseline

The phase 1 code passed the locked offline release build, Rustfmt, strict Clippy and all five tests in a fresh clone without `.references/`. All ten committed SSC files matched their hashes. Seven packages include notices, records and licenses. Git preserves six CRLF files.

Linux x86-64 stripped size was 763,480 bytes. `cargo tree -e normal,build` showed 82 dependencies. Direct dependencies are anyhow, clap, serde, serde_json, wild and five Ruff crates pinned at 0.0.24. Both `ruff_formatter → ruff_macros` and `ruff_command_line → ty_static` pull in `ruff_python_trivia`. Cargo flagged unused formatter, diagnostics and source-file dependencies included for this baseline.

Compared with Ruff 0.17.7, `main.rs` and `lib.rs` retain argument expansion, dispatch and exit codes. Help, text and JSON version, response files and invalid options passed. `version.rs` omits Git metadata for reproducibility. `args.rs` exposes positional files only for check and format. At the phase 1 checkpoint both returned 2 pending handlers. Global flags, watch, range, cache, additional formats and metadata commands await consumers. CLI tests use direct assertions to keep dependencies small.

## Decisions for the next design discussion

- **4C release scope.** See the [agreed CLI matrix](#phase-4c-cli-parity). Revisit deferrals only when a concrete use case warrants the cost.
- **Future lint work.** The [additional candidates](#additional-candidates) remain proposals. Defer expansion beyond the [reviewed vocabulary](#phase-4a-vocabulary) to a separate decision. The formatter owns line wrapping. There is no line-length diagnostic.

## Line length

Default to **88 columns**, including indentation. Follow Ruff's top-level `line-length` setting and `stuff format --line-length` override. Treat the width as a wrapping target. Allow longer lines when a safe break is unavailable. Test the default at 87, 88 and 89 columns and with a custom width. [Ruff line length](https://docs.astral.sh/ruff/settings/#line-length) · [Black line length](https://black.readthedocs.io/en/stable/the_black_code_style/current_style.html#line-length)

## Indentation

Default to **four spaces per indentation level**. Normalize leading indentation in formatted Stata code to the configured style. Preserve existing indentation and line breaks inside `/* ... */` comments.

Set `indent-style` under `[format]` to `"space"` (default) or `"tab"` (one tab per level). The top-level `indent-width` defaults to 4 and controls the number of spaces per level in space mode and the visual width of tabs for line wrapping and linting. [Ruff indentation settings](https://docs.astral.sh/ruff/settings/#indent-width)

## Canonical formatting

Phase 4B settled the following defaults. Only line length, indentation width and indentation style are configurable. The [input fixtures](crates/stuff_stata_formatter/resources/test/fixtures/stuff/) and [golden outputs](crates/stuff_stata_formatter/tests/snapshots/) illustrate the rules.

**Macro-generated quotes.** Stuff formats the source before macro expansion. It assumes that macros do not supply opening and closing quotes around other source tokens. When they do, spacing or wrapping can change the stored string. Append `// fmt: skip` to the logical statement, or enclose several statements in `// fmt: off` and `// fmt: on`. This applies even when the macros have different names or spaces separate them from the expression.

```stata
local left = char(34)
local right = char(34)
generate text = `left' + a+b + `right'  // fmt: skip
```

- **Expressions.** Use one space around binary operators, including `^`, and around assignment `=`. Keep unary operators tight. Remove alignment padding. Write `local delta = -x[_n - 1] + A[1, 2]`, `inlist(x, 1, 2)` and `if (x > 0) {`. Preserve parentheses and operator spelling. Keep weight assignments tight, as in `[pw=w + 1]`. Preserve the exact right-hand side of `egen`, including varlist wildcards and expressions used in variable labels.
- **Commands.** Use no space before a comma and one after it. Use one space between options and tight parentheses, as in `reg y i.group##c.age L.x x1-x5 [pw=w], vce(cluster id) level(95)`. Preserve factor, time-series and range syntax. Retain strings, compound quotes, macro spelling, nesting, joins and both global macro forms. A macro joined to an operator takes precedence over spacing. Leave unparsed arguments and opaque fragments intact. Only lint expands abbreviations or changes comment markers.
- **Continuations.** Preserve delimiter modes and directive spelling, even for long commands, plots and `syntax`. Rejoin bare continuations where a modeled command fits. Break at clause boundaries, between options or simple varlist terms, and within parsed expressions and argument lists. Use one extra indentation level, with ` ///` before each new break in newline mode. Keep annotated continuations attached. There is no ten-character minimum. In semicolon mode use plain newlines, with `;` attached on single lines and on a separate continuation line for expanded commands.
- **Plots and declarations.** Keep short commands on one line. For multiline `twoway`, put recognized parenthesized layers on separate continuation lines, then graph options. Keep axis titles together when possible. For long `syntax` declarations, place one option per line. Preserve declaration case, option order, defaults, brackets, weight order, trailing slash, catch-all `*` and existing descriptions. Do not invent documentation.
- **Comments.** Indent standalone comments with their suite. Keep `*!` metadata at its original column. Use two spaces before ordinary inline `//` and one after the marker. Preserve text and directives. Keep gaps touching inline block comments and all indentation and line breaks inside block comments. Stata removes these comments without inserting spaces.
- **Suppression.** Recognize standalone `// fmt: off` and `// fmt: on` at logical statement boundaries. Keep the region byte-exact. An unmatched `off` extends to EOF. A trailing `// fmt: skip` protects one logical statement, including its continuations. Only actual line comments count. The parser still checks suppressed syntax. Protect the physical scope of `// noqa`.
- **Vertical spacing and endings.** Preserve one blank line between statements, collapse longer runs and separate top-level programs by one blank line before attached comments or `capture program drop`. Remove leading and trailing blank lines and trailing layout whitespace. Preserve the BOM and existing line endings. In mixed LF/CRLF files use the first retained logical newline for new breaks so deleting a leading blank or rejoining a continuation cannot change the next pass. End nonempty files with one newline. Empty files stay empty. Protected and suppressed bytes take priority.

## Lint rule for star comments

Enable `C001` by default. Report ordinary standalone `*` comments in `stuff check`. With `--fix`, convert `* Note` to `// Note`, preserving indentation and comment text. Insert a separating space when needed so the new marker cannot become `///`. Keep comment marker selection under lint control. Under `[lint]`, set `ignore = ["C001"]` to disable the rule or `unfixable = ["C001"]` to retain diagnostics only.

Exempt `*!` metadata and preserve its original leading whitespace. Stata's `which` displays only markers in column one, even inside program bodies. Offer fixes only for single-line comments in newline mode with unambiguous boundaries. Test continuations, spanning block comments and `#delimit ;` against accidental changes to executable statements. Use `apc_ie.ado` for metadata and semicolon cases. [Stata which](https://www.stata.com/manuals/rwhich.pdf) · [Stata comments][comments]

## Lint rules from the Stata guidelines

### Expand abbreviations

Enable three independently selectable rules by default. `stuff check` reports the precise tokens. `stuff check --fix` applies verified expansions. Preserve variable names, option arguments, comments, strings and macro-generated names.

| Rule | Scope |
| --- | --- |
| `ABR001` | Commands, prefixes and recognized subcommands |
| `ABR002` | Option names at call sites |
| `ABR003` | Weight types in weight specifications and `syntax` weight lists |

`ABR003` expands `aw`, `fw`, `iw` and `pw` to `aweight`, `fweight`, `iweight` and `pweight`, including intermediate abbreviations such as `pwei`. Expand only the weight type token. Preserve the expression, list order and any trailing slash. The first declared weight determines the default. Never infer a specific type from generic `weight`. [Stata weights][language] · [Stata syntax][syntax]

To keep abbreviated weights while expanding commands and options, set the following in `stuff.toml`. Use `unfixable` in place of `ignore` to keep reporting abbreviations without rewriting them.

```toml
[lint]
ignore = ["ABR003"]
```

| Input | Expected result |
| --- | --- |
| `qui sum income, d` | `quietly summarize income, detail` |
| `d income` | `describe income` |
| `reg y x [pw=w], nocons l(90)` | `regress y x [pweight=w], noconstant level(90)` |
| `syntax [aw fw iw pw]` | `syntax [aweight fweight iweight pweight]` |
| `sum reg, d` | `summarize reg, detail` |
| `syntax [, Detail noCONStant]` | Preserve the declaration. Its capitalization defines the caller's permitted abbreviations. |

1. **Build a small, versioned vocabulary.** Use a development-only extractor over the installed Stata 18 and 19 help files. Read SMCL syntax diagrams and option tables, including `{cmdab:su:mmarize}`, `{opt d:etail}` and `{opt l:evel(#)}`. Scope each option to its command, subcommand and syntax variant. Store the canonical name, minimum accepted prefix, explicit exceptions and argument form. Commit reviewed facts and compile the lookup tables into the binary. Skip prose and examples. [Sight extractor][smcl] · [Stata language syntax][language]
2. **Verify accepted spellings.** Query Stata's `unabcmd` on candidate command prefixes during vocabulary maintenance. Review wrapper commands separately. Stata 19 resolves `reg` to `regress` but returns `d` for `d`. Its `d.ado` forwards to `describe`. Reject guesses based on unique prefixes alone, including `rep` for `replace`. Use small controlled examples to verify option spellings. Keep these checks separate from offline CI. [Stata unabcmd][unabcmd]
3. **Resolve in context.** Parse the prefix chain, then the command and subcommand, then the option list. Use the resolved command for option lookup even when `ABR001` is disabled. Pass the original spelling and source range to the linter. Prefer exact names, handle reviewed aliases explicitly and skip ambiguous matches, shadowed names and unresolved syntax. Respect the applicable Stata version. When the version is unknown, restrict fixes to spellings with consistent meanings across supported versions.
4. **Support local programs incrementally.** For a known program with a single static `syntax` declaration, derive its option table from the required capitalized portion. For example, `Detail` permits `d`, `noCONStant` permits `nocons`, and lowercase `replace` requires the full spelling. Preserve the `no` prefix at the call site. Restrict rewrites when programs inspect raw arguments, dispatch dynamically or pass options through. [Stata syntax][syntax]
5. **Validate fixes.** Replace only name spans and reparse, comparing canonical command and option identities, arguments and statement boundaries. Reject fixes that change the parsed operation. Account for observable command text. In Stata 19 the two regression spellings above yield the same coefficient but different `e(cmdline)` strings. Treat edits that can affect downstream use of that text as unsafe. Test shortest, intermediate, full and too-short spellings, collisions, unknown options and a second fix pass.

### Additional candidates

| Area | Proposed diagnostic |
| --- | --- |
| Macros | Check naming conventions for new definitions using a baseline or changed lines. Preserve legacy names. |
| Programs | Check the matching `capture program drop`, header placement, option documentation and a `Returns:` section for returned results. Report missing setup or documentation without generating it. |
| Entry scripts | For explicitly selected entry points, check startup settings, `set linesize 150` before logging, and consistent opening and closing of named text logs. |
| Reproducibility | Flag order-sensitive `by` operations without an explicit within-group key and random operations without a fresh, distinct seed. Start with opt-in diagnostics on statically recognizable cases. |

Keep spacing, line breaks, indentation and the final newline in the formatter. Follow the [agreed defaults](#canonical-formatting).

## Command contract

Match Ruff's spelling, defaults, conflicts, output streams and exit codes for the supported commands. Use the pinned [argument definitions][args] and [dispatch code][dispatch] as the specification.

| Invocation | Observable behavior |
| --- | --- |
| `stuff check [FILES]...` | Report diagnostics. Exit 1 for outstanding violations, including syntax errors. |
| `stuff check --fix` | Apply safe lint fixes, recheck and exit 1 if violations remain. `--unsafe-fixes` opts into unsafe edits. |
| `stuff check --fix-only` | Apply fixes and suppress remaining findings. `--exit-non-zero-on-fix` signals changes. |
| `stuff check --diff` | Print the proposed fixes without writing. Exit 1 only for a nonempty diff on a successful run. |
| `stuff format [FILES]...` | Format in place. `--exit-non-zero-on-format` signals changes. |
| `stuff format --check` or `--diff` | List files needing changes or show a unified diff. Exit 1 if any would change. |
| `stuff check -` or `stuff format -` | Read stdin. Use `--stdin-filename` for path-dependent settings. In write mode send transformed source to stdout and summaries to stderr. |
| `stuff rule CODE`, `stuff rule --all`, `stuff linter`, `stuff config [KEY]` | Describe rules, Stata rule families and settings from the same metadata used at runtime. |
| `stuff clean`, `stuff version`, `stuff help` | Clear Stuff caches, print the version or explain a command. |

Success is 0. Invalid invocations, configuration errors and formatter parse failures return 2. Keep lint fixes independent of formatting. A file can pass one command and fail the other.

- **Discovery.** Default to `.`. Support files, recursive directories, `@argument-files`, ignore files, `--exclude`, `--extend-exclude`, `--force-exclude`, `--respect-gitignore` and its negative form. Explicit paths bypass exclusions unless forced. Deduplicate inputs before writing.
- **Configuration.** Resolve the nearest `.stuff.toml` or `stuff.toml` per file, preferring the hidden name on ties. Use explicit `extend` for inheritance. Resolve discovered paths relative to their config directory and explicitly supplied config paths relative to the working directory. Support `--isolated`, `--config PATH`, repeatable `--config 'key = value'` and dedicated flags in Ruff's precedence order. Mirror its top-level, `[lint]` and `[format]` sections. [Ruff configuration][config]
- **Lint controls.** Implement `--select`, `--ignore`, `--extend-select`, `--per-file-ignores`, `--extend-per-file-ignores`, `--fixable`, `--extend-fixable`, `--unfixable`, `--show-fixes`, `--statistics`, `--show-files`, `--show-settings` and `--exit-zero`. Match prefixes, `ALL` and selector specificity. Recognize suppressions such as `// noqa: CODE` only in actual Stata comments. Test `--ignore-noqa` and automatic suppressions against both delimiter modes.
- **Output.** Start with full, concise, JSON and JSON Lines. Preserve Ruff's field names, 1-based Unicode locations, exclusive end positions and fix applicability. Support `--output-file` for lint, color, verbosity and quiet modes. Test the positive and negative forms of boolean flags.
- **Parity tracking.** Compare `help`, `check --help` and `format --help` against the pinned binary. Classify each option as implemented, pending or language-specific. Track range formatting, watch mode, additional output formats and cache flags explicitly. Introduce version and preview switches when there is behavior for them to control. Reject unsupported options instead of accepting inert flags.

### Phase 4C CLI parity

Compared the installed Ruff 0.17.7 and Stuff at `7e099d2` using `help`, `check --help` and `format --help`. The implemented set includes the negative forms of all paired switches. Unsupported options return 2.

| Area | Present at 4B.1 | Phase 4C result |
| --- | --- | --- |
| Global | `help`, `-h`, `version`, `-V`, `-q`, `--isolated`, repeatable `--config` | Added `-v/--verbose`, `-s/--silent`, `--color`. Verified precedence. |
| Both commands | Paths, `@` files, `-`, `--stdin-filename`, `--exclude`, `--extend-exclude`, `--force-exclude`, `--respect-gitignore`, `--diff` | Added `-n/--no-cache`, `--cache-dir` and `clean`. Skip stdin caching. |
| Lint | `--fix`, `--unsafe-fixes`, `--fix-only`, `--show-fixes`, `-e/--exit-zero`, `--exit-non-zero-on-fix`, `--show-files`, `--show-settings` | Added `--statistics` and `-o/--output-file`. Verified conflicts and streams. |
| Selection | `--select`, `--extend-select`, `--ignore`, `--fixable`, `--extend-fixable`, `--unfixable`, `--per-file-ignores`, `--extend-per-file-ignores` | Verified reset, specificity, inheritance and per-file matching. |
| Suppression | Physical-line `noqa`, `--ignore-noqa` | Added guarded `--add-noqa[=REASON]` in both delimiter modes. Defer `--add-ignore` to keep one syntax. |
| Formatting and output | `--check`, `--line-length`, `--exit-non-zero-on-format`. Lint `--output-format` supports full, concise, JSON and JSON Lines. | Added the same formats to `format --check` and support for `STUFF_OUTPUT_FORMAT`, `STUFF_OUTPUT_FILE`, `STUFF_CACHE_DIR` and `STUFF_NO_CACHE`. |
| Documentation | Text and JSON version | Added `rule CODE`, `rule --all`, `linter` and `config [KEY]` in text and JSON. |
| Deferred | None | Defer `-w/--watch`, `--range`, JUnit, grouped, GitHub, GitLab, Pylint, RDJSON, Azure and SARIF. No preview switch until unstable behavior exists. |
| Outside scope | None | Omit Python `--target-version` and `--extension`, notebooks, `server` and `analyze`. |

## Cargo workspace

Follow Ruff's crate boundaries and module names. Substitute `stuff` for `ruff` and `stata` for `python` in project-owned code. Add each crate when it has a consumer. The CLI owns filesystem effects. The parser, linter and formatter operate on source in memory.

| Under `crates/` | Ruff counterpart and responsibility |
| --- | --- |
| `stuff` | [ruff][cli] — `main.rs`, `args.rs`, `lib.rs`, `resolve.rs`, `commands/{check,check_stdin,format,format_stdin}.rs`, `diagnostics.rs`, `printer.rs`, `cache.rs`. Use clap for arguments and dispatch. |
| `stuff_workspace` | [ruff_workspace][workspace] — deserialize `options.rs`, merge in `configuration.rs`, resolve typed `settings.rs`, discover projects and files in `resolver.rs`. Replace `pyproject.rs` with `stuff_toml.rs`. |
| `stuff_stata_ast` | `ruff_python_ast` — `token.rs`, `nodes.rs`, `visitor.rs`, `comparable.rs`. Keep ranges on every node. |
| `stuff_stata_stdlib` | `ruff_python_stdlib` — versioned command and option lookup shared by the parser and linter. |
| `stuff_stata_parser` | [ruff_python_parser][parser] — `lexer.rs`, `token_source.rs`, `parser/`, `error.rs`, checked and recovering parse APIs. |
| `stuff_stata_trivia`, `stuff_stata_index` | `ruff_python_trivia`, `ruff_python_index` — shared comment, continuation and logical statement ranges derived from tokens. |
| `stuff_linter` | [ruff_linter][linter] — `linter.rs`, `checkers/`, `rules/<family>/rules/`, `codes.rs`, `registry.rs`, `rule_selector.rs`, `settings/`, `noqa.rs`, `fix/`. |
| `stuff_stata_formatter` | [ruff_python_formatter][formatter] — `context.rs`, `comments/`, `statement/`, `expression/`, `verbatim.rs` and node-specific format rules. |
| `stuff_stata_semantic` | `ruff_python_semantic` — file-wide program names, per-program option bindings and static name resolution. |

Reuse six published Ruff crates at `=0.0.24`, the versions in [Ruff 0.17.7][cargo]. Commit the lockfile and upgrade them together.

- `ruff_command_line` provides response file expansion and terminal color selection. `ruff_cache` provides typed cache keys and hashing. Keep the directory name and persisted results local to Stuff.
- `ruff_text_size` and `ruff_source_file` provide byte ranges and line indexing.
- `ruff_diagnostics` provides `Edit`, `Fix` and applicability. Define the small diagnostic record and output adapters locally. Ruff's full diagnostic type lives in `ruff_db`.
- `ruff_formatter` provides `FormatRule`, the document representation and printer. Its derive macros pull in `ruff_python_trivia` at build time. Check the dependency tree and release binary size in the first prototype. [Formatter manifest][engine] · [Macro manifest][macros]

Ruff's workspace crate depends directly on its Python AST, formatter, linter and graph code. Implement its configuration flow locally. Keep a single source of rule metadata. Start with a Rust table or enum and derive CLI lookup, help and selection from it.

### Rust API mapping

Use the same root Cargo layout as Ruff with `members = ["crates/*"]`, shared package metadata, dependencies and lints. Follow these call paths in the corresponding modules. For signatures, start with the definition at the pinned revision and apply the substitutions in the [implementation contract](#implementation-contract). Paths below are relative to `.references/ruff/crates/`.

| Upstream files | API and flow to preserve |
| --- | --- |
| `ruff/src/{main,args,lib,resolve}.rs` | `Args`, `Command`, `CheckCommand`, `FormatCommand`, `GlobalConfigArgs`. Keep `run(Args) -> Result<ExitStatus>` and `run_command` separate. Each command calls `partition` and `resolve::resolve` before dispatching to file or stdin handlers. |
| `ruff_workspace/src/{options,configuration,settings,resolver}.rs` | `Options` → `Configuration::from_options` → `combine` → `into_settings`. Preserve the responsibilities of `RootProject`, `Resolver`, `project_files_in_path` and `Settings`. |
| `ruff_python_parser/src/{lib,lexer,token_source,parser/mod}.rs` | Keep `parse_module(&str) -> Result<Parsed<ModModule>, ParseError>`, `parse(&str, ParseOptions) -> Result<Parsed<Mod>, ParseError>` and `parse_unchecked(&str, ParseOptions) -> Parsed<Mod>`. Expose `syntax()`, `tokens()` and `errors()`. Collect trivia in `TokenSource`. |
| `ruff_python_ast/src/{nodes,visitor}.rs`, `ruff_python_index/src/indexer.rs` | Reuse the `Ranged` contract, typed statement and expression nodes, `Visitor`, `walk_stmt`, `walk_expr` and `Indexer::from_tokens`. Add Stata node variants for programs, commands, prefixes, options, weights, directives and protected content. |
| `ruff/src/diagnostics.rs`, `ruff_linter/src/{linter,fix/mod}.rs` | `lint_path` and `lint_stdin` call `lint_only` or `lint_fix`. Both go through `check_path`. Keep `LinterResult` and `FixerResult` with diagnostics, syntax validity, transformed source and per-rule fix counts. Apply edits through `fix_file`. |
| `ruff_linter/src/{violation,codes,registry,rule_selector}.rs`, `checkers/`, `rules/` | Use `Violation`, `AlwaysFixableViolation`, `Rule`, `RuleSelector` and `LintContext`. Follow Ruff's checker dispatch, rule metadata, diagnostic and edit construction. Use a rule module such as `stuff_linter/src/rules/abbreviations/rules/abbreviated_weight.rs` for `ABR003`. |
| `ruff/src/commands/{format,format_stdin}.rs`, `ruff_python_formatter/src/{lib,context,options}.rs` | Both CLI paths share `format_source`. Keep `format_module_source(&str, StataFormatOptions) -> Result<Printed, FormatModuleError>`. Derive trivia from tokens, call `format_module_ast` with parsed syntax and source, then print. Implement `FormatNodeRule::fmt_fields` in per-node modules with `StataFormatContext`. |

Match the source layout for fixture tests. Use `stuff/tests/cli/{lint,format}.rs`, parser `resources/{valid,invalid}/`, formatter `resources/test/fixtures/`, and linter `resources/test/fixtures/<family>/` within their respective crates. Both parser and formatter use `tests/fixtures.rs`. The parser stores SSC expectations in `tests/snapshots/<package>/` and structural assertions in `tests/ssc/mod.rs`. Share the SSC corpus at the workspace root.

## Findings from the Stata implementations

| Source inspected | What to use |
| --- | --- |
| Sight, TypeScript, GPLv3 | Its [lexer][sight-lex] tracks statement position, prefixes, semicolons and embedded languages. Its [statement parser][sight-parse] recognizes `syntax` declarations and recovers at statement boundaries. Its [expression parser][sight-expr] consumes token slices and preserves unsupported subexpressions locally. Reimplement these ideas in Rust. |
| Rustata, Rust, MIT or Apache 2.0 | [Command parsing][rustata-parse] separates prefixes, arguments, restrictions and options. [SourceCursor][rustata-cursor] tracks multiline quotes and resumes on the same line after a semicolon. Use these as references for edge cases. Its `logical_lines` strips comments and joins lines, and `parse_command_shape` skips embedded bodies. That loses the source mapping needed for edits. Linking the kernel also imports the execution engine. |
| World Bank, Python, MIT | Both the [archived linter][old-lint] and [repkit][new-lint] strip comments using line-based regular expressions. A quoted URL in the SSC corpus exposes the problem. Use the [detectors][detectors] as candidate lint cases, especially implicit conditions and missing values. Evaluate each against parsed syntax and counterexamples before enabling it. |

### Shared parser

1. Retain the original bytes. Index UTF-8 by half-open byte ranges, including source gaps, comments and physical newlines. Preserve a BOM. Diagnose undecodable files without rewriting them. Convert offsets to display locations only at the CLI boundary.
2. Follow Ruff's [token source][token-source]. The parser sees significant tokens while the parse result keeps every token and the original source ranges. Surface logical statement boundaries explicitly. Track newline and semicolon modes, abbreviated `#delimit`, `///`, line-start stars, nested block comments, compound quotes, escapes and nested macro references. A macro can generate punctuation at runtime. Preserve its spelling and adjacency. [Stata comments][comments] · [Delimiters][delimit] · [Macros][macro]
3. Parse blocks, program definitions, control flow, macro definitions and prefix chains first. Distinguish an `if` command from an `if` qualifier. Recognize varlists, weights, `if`, `in`, `using` and options only where the grammar permits. Parse expressions from existing tokens in known expression positions. Preserve case, including `_n` versus `_N`.
4. Distinguish three outcomes. A recognized construct gets a typed node. An unfamiliar command or dynamic fragment gets an opaque range bounded by known syntax. Broken structure gets a diagnostic and recovery at the next reliable boundary. Never guess where an ambiguous block ends. Protect `input` rows, inline and block Mata or Python, and opaque ranges from edits.
5. Expose `parse_unchecked` returning syntax, tokens and errors for linting, and `parse` requiring valid structure for formatting. Load a source file once per pass. Build shared indexes from that parse. A changed buffer starts a fresh pass.

### Lint and format

- Follow Ruff's [checkers and fix loop][lint-loop]. Run enabled token, physical-line and logical-line checks. Run AST checks on valid structure. Apply per-file ignores and comment suppressions. Select eligible fixes deterministically, keep multi-edit fixes atomic, defer conflicts and reparse until stable. Abort on a cycle, iteration limit or new syntax error before writing. A diagnostic can ship without a fix.
- Follow Ruff's [formatting entry points][format-entry]. `format_module_source` parses, collects trivia and calls `format_module_ast`. Attach comments once, lower nodes to printer documents and emit protected source slices verbatim. Check the result before replacing a file. In newline mode an ordinary printer line break can terminate a command, so the Stata layer must own every legal break opportunity. Follow the [canonical formatting rules](#canonical-formatting) and golden fixtures.
- Process independent files in parallel and sort results deterministically. Write a file only after validation and a check for intervening edits. Cache by source identity, resolved settings, mode and tool version. Verify cold and warm runs agree. Follow Ruff's `--no-cache`, `--cache-dir` and `clean` interface.

## Test suite

The [SSC manifest](tests/fixtures/ssc/manifest.toml) pins 115 ado-files and 11 do-files, 125,614 lines and 4,462,698 bytes. The original ten files from seven projects remain a separate baseline of 12,371 lines and 456,139 bytes. Their structural assertions follow below.

Use the verified files committed under `tests/fixtures/ssc/<package>/`. Git preserves upstream line endings and whitespace. Keep attribution, notices and license texts with the originals and exclude them from formatting sweeps and binary releases. Archive URLs can change in place. Review hashes before accepting an update. Parse all fixtures as data offline. [GPLv3 §4][gpl] · [MIT terms][mit]

| Source | First assertions against the pinned file |
| --- | --- |
| `apc_example.do`, `apc_ie.ado` | Find all four delimiter changes on lines 22, 44, 48 and 70 of the example. Parse the ado's multiline `syntax` declaration as one statement. |
| `ipfraking-examples.do`, `wgtcollapse-example.do` | Join continued commands. Preserve all data rows following `input` on line 113 of the second file and resume parsing after `end`. |
| `_fredweb.ado` | Keep the URL on line 38 inside its string. Distinguish the two inline Mata calls from blocks. |
| `esttab.ado`, `estout.ado` | Preserve adjacent nested macros on lines 382 and 472 of `esttab`. Recognize both Mata blocks in `estout`. Check CRLF offsets. |
| `oaxaca.ado`, `byperron.ado` | Protect embedded Mata starting on lines 1229 and 385 respectively. |
| `reghdfe.ado` | Track the delimiter changes at 120 and 190, retain intervening comments and preserve the nested quoting at 393. |

Use Ruff's fixture layout and snapshot approach. Keep whole-file tests compact by recording structural expectations and diagnostics. Use small handwritten fixtures for exact output and failure cases.

- **Parser.** Validate ordered token ranges, node containment, exact source reconstruction and recovery after malformed input. Track opaque spans per file. Fail on new unexplained opacity so treating an entire file as opaque cannot pass. Add targeted cases for Unicode, mixed endings, malformed quotes, dynamic prefixes and embedded Python. [Parser fixtures][parse-tests]
- **Global macro references.** Preserve the author's choice of `$NAME` or `${NAME}` in both `check --fix` and `format`. Accept both spellings without a style diagnostic. Include top-level `foreach item in $ITEMS {` and `forvalues i = 1/$LIMIT {` in regression fixtures. In Stata 19 do-files, adding braces around either macro name caused `r(198)` because Stata interpreted the opening brace as the start of the loop body.
- **Formatter.** Assert exact golden output, unchanged normalized syntax, command boundaries, comment attachment, macro adjacency and byte-identical protected regions. Format twice and require identical results. Require positive cases that change source for every rule. [Formatter fixtures][format-tests]
- **Linter.** Each rule gets positive, negative, suppressed and, where applicable, fix fixtures. Snapshot codes, ranges and edits. Require convergence, test overlapping fixes and verify the default formatter and safe fixes reach a stable result together.
- **CLI.** Run the binary on temporary copies. Compare stdout, stderr, statuses and written bytes against paired Ruff and Stuff scenarios. Cover nested configuration, exclusions, stdin, malformed files, diffs, JSON, parallel ordering and cache invalidation. [CLI fixtures][cli-tests]

## Phase 6 expanded testing

Keep three checks independent. The default Rust suite checks source preservation offline. On licensed hosts, one integration test executes reviewed package scenarios and another formats the installed Stata sources. The library scan can run without any SSC dependencies.

### Package selection

The manifest freezes the union of the July and November 2026 tables on [Stata's What's Hot page][ssc-hot]. Both list `estout`, `reghdfe`, `ftools`, `winsor2`, `outreg2`, `asdoc`, `coefplot` and `ivreg210`. July adds `ppmlhdfe` and `ivreg2`. November adds `ivreghdfe` and `require`. Review future updates explicitly. Never query a live ranking during tests.

The corpus also covers Sun–Abraham and Callaway–Sant’Anna. In Phase 6B give every package in the table a direct invocation, even when another package also uses it as a dependency.

| Packages | Scenario and required observations |
| --- | --- |
| [`ftools`][ftools], `winsor2`, [`require`][require] | Check group totals from `fcollapse`, winsorized values and missing values. Test a satisfied and an unsatisfied package version constraint with installation disabled. |
| `reghdfe`, `ppmlhdfe` | Absorb unit and time effects for continuous and count outcomes. Check coefficients, covariance, sample membership, convergence and predictions. |
| `ivreg2`, `ivreg210`, `ivreghdfe` | Fit an identified IV model with and without absorbed effects as supported. Check the estimation sample, coefficient names, estimates and first-stage results. |
| `estout` (including `esttab`), `outreg2`, `asdoc`, `coefplot` | Use the same regression specification for each. Check nonempty exported tables, headings and cells. For plots compare generated coefficient and interval variables with display disabled. |
| [`eventstudyinteract`][sa-interact], [`eventstudyweights`][sa-weights] | Use explicit event indicators with period −1 omitted. Check `e(b_iw)`, `e(V_iw)` and the separate `e(weights)` matrix, including labels. Exercise never-treated and last-treated controls where supported. |
| [`csdid`][cs-ssc], [`drdid`][drdid], [`csdid2`][csdid2] | Cover a two-period contrast, group-time effects, overall and event-time aggregation. Exercise `estat simple`, `estat event`, `csdid_stats` and `csdid_plot` where shipped. Use separate trees for the [1.x and 2.x implementations of `csdid`][cs-versions]. |
| [`staggered`][staggered] | Run its Callaway–Sant’Anna and Sun–Abraham options separately. Compare each result with its own original. |

### 6A. Offline corpus

**Inventory.** The [manifest](tests/fixtures/ssc/manifest.toml) covers 19 primary distributions (18 package names), four dependencies and five source-only projects. The [shared loader](crates/stuff/tests/ssc/corpus.rs) checks the 23 complete distributions against their `.pkg` records. Keep duplicate filenames in separate package directories. Preserve nested paths when staging. The legacy `csdid-1` requires `drdid`. SSC's [2.0.3 release](tests/fixtures/ssc/csdid/csdid_whatsnew.sthlp) removed that dependency and includes an [MIT notice](tests/fixtures/ssc/csdid/csdid_license.txt) despite the older description in the package record.

Of 382 pinned files, 367 are committed. The other 15 are compiled libraries, archives and sample data. To prepare them separately, run `python3 scripts/prepare_ssc.py`. Use `python3 scripts/prepare_ssc.py --verify` to recheck the ignored `target/ssc/` files offline. Both commands verified all 15. Offline verification also rejected missing and modified copies. Cargo tests run without these assets. SSC serves the originals over HTTP. The digests pin the reviewed bytes and do not authenticate the initial transfer.

**Regression checks.** [Parser fixtures](crates/stuff_stata_parser/tests/ssc/mod.rs) check token reconstruction, containment, diagnostics and opaque ranges. [Formatter fixtures](crates/stuff_stata_formatter/tests/fixtures.rs) verify each outcome and second-pass stability. The [CLI workflow](crates/stuff/tests/cli/ssc.rs) exercises pristine and safely fixed copies independently. Compare allowed spellings, macro adjacency and protected bytes, then require empty second diffs, stable writes and matching final hashes. To review a change, print candidate rows with `STUFF_PRINT_SSC=1 cargo test -p stuff --test cli --locked --offline ssc::combined_workflow -- --exact --nocapture`. Review differences against the [expectations](tests/fixtures/ssc/expectations.toml) before updating them.

| Phase 6A measurement | Result |
| --- | --- |
| Parsed structure including recovery | 56,761 statements, 6,376 opaque ranges and 964 protected nodes |
| Direct formatting | 116 changed, 2 unchanged, 8 refused |
| Default safe fixes | 16,364 applied across 116 files, including the original 1,157 |
| Formatting after fixes | All 118 accepted files changed and converged |
| First holdout run after freezing checks | `coefplot` (151 fixes) and `winsor2` (66 fixes) both changed, preserved protected bytes and converged |

At the 6A checkpoint the eight refusals returned 48 syntax diagnostics and retained their original bytes. See the [6A.1 investigation](#6a1-parser-corrections) for the updated results.

**Verification and Ruff alignment.** Rustfmt, strict all-target Clippy and the locked offline release build passed. All 150 tests passed both in the workspace and in a clean export without Git metadata, references, optional assets, Stata or Python on the toolchain path. With the same Cargo registry path, both release binaries were byte-identical at 4,560,736 bytes. Relocating the registry increased the size by 4,096 bytes through embedded paths. Ruff and ty checked the [preparation script](scripts/prepare_ssc.py). As in Ruff's parser and formatter `tests/fixtures.rs`, the tests check token ranges, syntax and stability. Stuff shares a compact TOML snapshot across crates to preserve path-specific expectations for multi-file Stata packages. The only lockfile changes add the existing TOML dependency to two test targets.

### 6A.1. Parser corrections

Use the [Phase 6A results](#6a-offline-corpus) as the baseline. The probes below ran small reproductions on Stata SE 18 and 19. Check execution of the affected branch and a completion marker. Defining a program successfully can leave an error undiscovered until invocation.

| Source | Evidence and parser decision |
| --- | --- |
| `csdid.ado` and `csdid_stats.ado` | Both versions consumed a [plugin declaration](https://www.stata.com/manuals/pprogram.pdf) in one statement. A deliberately missing plugin produced `r(601)` and the captured call continued. Keep the handle as a program name for shadowing, preserve the raw header and consume no body or `end`. |
| `csdid-1/csdid/csdid_plot.ado` | The loop closes at line 381. The extra brace at 399 caused `r(199)` on invocation. Preserve the error and recover at the next program. |
| `ftools/fcollapse.ado` | The branch at line 56 succeeds when skipped. A weight activates the assignment with a bare equals sign and produces `r(198)`. Keep the missing-expression diagnostic. |
| `require/require.ado` | A supplied version followed by a colon and an optional standalone modifier checks the requested version and preserves the previous return code. Accept the macro argument at line 34. A missing version fails with `r(198)`. |
| `asdoc/asdoc.ado` | A simple display string may terminate at a newline. A trailing quote can also be literal macro data. Lines 98, 1263 and 3852 now parse. At 1812 an empty or plain title produced `r(132)`. At 3785 an empty level produced `r(198)`. Keep both diagnostics because the quotes depend on runtime values. |
| `outreg2/outreg2.ado` | Preserve the literal quote at 1076 and accept the display text at 9429. At 5690 the missing closing apostrophe caused `r(198)` even for an existing string variable. The corrected reference succeeded. Keep the macro diagnostic despite `capture`. |
| `outreg2/shellout.ado` | Stata loaded a program with a standalone block comment through EOF. An inline opener after `end` swallowed the terminator and failed with `r(612)`. Accept standalone comments at a new statement in newline mode. Preserve all 406 bytes from the opening comment through EOF. |

**Implementation.** Follow Ruff's `ruff_python_parser/src/parser/statement.rs` and `ruff_python_ast/src/token.rs` layout. Stuff retains plugin declarations as `StmtProgram` nodes with no body or terminator so their names still shadow built-ins. The command grammar can resolve a lexer error for a matching newline-terminated literal. Expressions and compound quotes retain their diagnostics. The invalid recovery fixture uses `di="bad` because Stata 18 and 19 accept `di "bad` as display text. `BlockCommentToEof` lets the formatter preserve a comment without adding a final newline. `CACHE_REVISION` is now 2. The old cache could hide an extra `end` after a plugin declaration.

**Verification.** Rustfmt, strict all-target Clippy, the locked offline release build and all 160 workspace tests passed. The stripped binary is 4,568,928 bytes, up 8,192. All 382 input hashes matched. Direct formatting changed 119 files, left three unchanged and refused four without writing. Default fixes applied 18,518 edits. All 122 accepted files converged with empty second diffs. The original, formatted, fixed and combined plugin and version probes produced the same return codes and completion markers in both installations.

On the installed base ado trees, rejected files fell from 213 to 176 of 3,872 in Stata 18 and from 223 to 182 of 4,094 in Stata 19. No new syntax diagnostics appeared. Formatting alone and after safe fixes converged on temporary copies of all 37 and 41 newly accepted files. The full automated sweep remains in 6C.

### 6B. Package execution in Stata

| Step | Scope | Evidence |
| --- | --- | --- |
| 6B.1 | Build the runner and the `estout` pilot. | Check known regression results. Reject a changed table cell, premature termination and a command from the wrong package tree. |
| 6B.2 | Exercise the remaining ranked SSC packages. | Compare group statistics, regressions, IV results, plots and exported tables on synthetic data. |
| 6B.3 | Exercise the DiD packages and their postestimation commands. | Verify a known two-period contrast and compare cohort and event-time estimates within each implementation. |
| 6B.4 | Review discrepancies and verify the assembled suite. | Document each limitation, repeat the licensed matrix on Stata SE 18 and 19 and verify the offline suite separately. |

**Running the suite.** The [Rust runner](crates/stuff/tests/stata/main.rs) is an ignored integration test. Prepare the [local assets](#6a-offline-corpus) once. Run the package suite separately for each licensed batch executable. No Stata installation is needed for the default offline tests.

```bash
python3 scripts/prepare_ssc.py
STUFF_STATA=/opt/stata/18/stata-se cargo test --locked --offline -p stuff --test stata -- --ignored --exact packages --nocapture --test-threads=1
STUFF_STATA=/opt/stata/19/stata-se cargo test --locked --offline -p stuff --test stata -- --ignored --exact packages --nocapture --test-threads=1
```

Set `STUFF_STATA_CASE=estout` for the pilot or supply a comma-separated list such as `STUFF_STATA_CASE=csdid,csdid_legacy,csdid2`. Each identifier selects a [TOML case and matching do-file](tests/fixtures/stata/cases/). The runner reports its private working directory. Read `summary.txt` for totals. Inspect the variant's `run.log`, `paths.txt`, `resolved.sha256` and `observations.txt` when diagnosing a discrepancy. On success the runner removes the temporary package trees and retains the evidence.

**Synthetic inputs.** Generate each [dataset](tests/fixtures/stata/data/) once per run and copy its saved bytes to each variant. The [setup](tests/fixtures/stata/setup.do) fixes random and sort seeds and limits MP to one processor. Generators set their own seeds immediately before random draws.

- The six-observation regression has intercept 3, slope 2 and a seventh row excluded by an extended missing value. The labeled cross-section covers ties, outliers, strings, weights and missing values. Check group totals of −92 and 121 and winsorization cutoffs of 2 and 8.
- The balanced panel covers 120 units over eight periods. Groups of 30 first receive treatment in periods 3, 5 or 7, or remain untreated. It includes a relevant instrument, an endogenous regressor, heterogeneous treatment effects and a count outcome with zeros. Each DiD command derives its control coding from the same cohort variable.
- The two-period panel and repeated cross-section have treated and control mean changes of 3 and 1. Both `drdid` specifications must recover the known effect of 2. Compare each estimator with its own original within the same Stata build.

**Isolation and controls.** [Staging](crates/stuff/tests/stata/stage.rs) verifies package hashes and dependencies. For each case run the original, formatted, safely fixed and fixed-then-formatted source in separate [batch processes][stata-batch]. Add one indentation level to direct command invocations in each temporary driver. In a separate caller run with pristine packages, format that driver and require it to match the reviewed fixture byte for byte. This ensures the actual call sites change while the result checks stay constant. Use fresh scratch directories, a private profile and a restricted [ado path][stata-sysdir]. Verify resolution against staged paths and digests, then confirm the commands loaded. Never run vendor examples, install packages during a test or write to the installed libraries.

Check process status and both completion markers, including one inside the driver. A zero exit code alone is insufficient. The pilot exercises a changed export cell, a different existing ado tree with identical bytes and an early driver exit. Report refused entries explicitly. Omit refused helpers from transformed trees so they cannot silently fall back to pristine copies.

**Observations.** Drivers copy declared results before another command overwrites them. [Mata extraction](tests/fixtures/stata/observe.do) records scalars, labeled matrices, selected dataset columns and metadata. The [comparator](crates/stuff/tests/stata/observe.rs) checks labels, storage types, formats, missing codes, order, sample membership and export bytes exactly. Apply the declared absolute and relative tolerances only to estimates and explicitly selected numeric columns. Plot cases compare the plotted values and intervals. Only the explicitly selected integration test launches Stata.

#### 6B verification

Stata SE 18.5 and 19.5 each ran 20 cases covering all 19 primary distributions. The full suites took 30.43 and 152.85 seconds respectively on this host. Each case used fresh processes and compared within one build. The seven DiD cases matched all four variants in both builds.

| Evidence per Stata build | Result |
| --- | --- |
| Package transformations | 17 formatted, 17 safely fixed and 17 combined variants matched the originals. Nine variants were blocked. |
| Caller transformations | 20 matched. Only the 27 direct invocation lines changed before the completion markers. |
| Loaded code | Checked 274 resolved paths and digests. Of 25 declared command files in the transformed cases, 24 changed under formatting and all 25 changed after fixes. `csdid_stats.ado` was already formatted. |
| Outputs | All 71 pairs of observation files and all 10 export pairs matched byte for byte. The cases declare 28 scalars, 63 matrices, 79 dataset columns and four exported tables in total. |
| Failure controls | Changed cell, wrong source path, early exit, absent executable, a zero-exit stub without startup evidence and invalid or empty case filters all failed the corresponding checks. |

The SSC fixtures, local runtime assets, both installed base trees and the user's PLUS tree retained their original hashes. Rustfmt, strict all-target Clippy and the locked offline release build passed. The workspace and a clean export each passed 164 offline tests with only the licensed test ignored. The export had no Stata, Python, references or local assets on its execution path. The release binary remained byte-identical to Phase 6A.1. Run that test explicitly as shown above.

**Coverage boundaries.** The [offline inventory](crates/stuff/tests/stata/cases.rs) checks that the cases cover every primary distribution, match the pinned revisions and declare precisely the refusals in the SSC snapshots. The runner requires evidence of a changed loaded command in every successful package variant. A blocked transformation is reported separately from a successful caller comparison.

| Entry point | Coverage |
| --- | --- |
| `asdoc`, `outreg2` and `fcollapse` | Each original command runs on synthetic data and matches a formatted caller. The [6A.1 refusals](#6a1-parser-corrections) block all three package transformations for each command. |
| `ftools` | The separate `fsort` case exercises transformed code in the same distribution as `fcollapse`. |
| `csdid-1` | Compare transformed estimation, aggregation and saved influence-function results. The refused legacy plot helper is excluded. The `csdid` 2.0.3 and `csdid2` cases verify their own plot outputs separately. |

**Implementation.** Like Ruff's `crates/ruff/tests/cli/main.rs`, the runner invokes the compiled binary on temporary sources. The separate `crates/stuff/tests/stata/` test target handles the external batch process, isolated ado trees and typed result comparison. These Stata-specific responsibilities stay out of the shipped CLI. No new dependencies are required.

### 6C. Installed source sweep

Run the ignored `installed_sources` integration test separately for each licensed batch executable. It uses no SSC files or downloads. Omit `--release` to exercise debug assertions as well.

```bash
STUFF_STATA=/opt/stata/18/stata-se cargo test --release --locked --offline -p stuff --test stata -- --ignored --exact installed_sources --nocapture
STUFF_STATA=/opt/stata/19/stata-se cargo test --release --locked --offline -p stuff --test stata -- --ignored --exact installed_sources --nocapture
```

**Discovery.** [The inventory](crates/stuff/tests/stata/installed/inventory.rs) queries [`c(sysdir_stata)` and `c(sysdir_base)`][stata-creturn] in a private batch session. It walks BASE once under `base/` and the rest of the installation under `stata/`, skipping site and user trees and directory aliases. Both local installations contain only `.ado` files in the supported set. Offline fixtures also cover `.do` files outside BASE, an external BASE, spaces, symlinks and user exclusions.

**Verification.** [The runner](crates/stuff/tests/stata/installed.rs) fingerprints the inputs before invoking the CLI. It passes explicit copies in batches of 64 with `--isolated --no-cache`. No source under test is executed. As in Ruff's `ruff_python_formatter/tests/fixtures.rs`, check structure and second-pass stability. Stuff also [compares](crates/stuff/tests/stata/installed/validation.rs) nesting, expressions, macro adjacency, variable lists and protected bytes, and checks the actual CLI write against the library result. Require identical bytes on the second write and a clean `format --check` accounting for every accepted path. Attempt refused writes individually and check all installed originals again after the sweep.

**Reports.** The private directory printed by the runner contains `installed.jsonl` with the build, relative path, input SHA-256, outcome, first diagnostic and any failure for each file. `installed-summary.json` contains totals and batch failures. A failed batch still fails the test after individual retries. Successful sweeps remove the copies. Keep all vendor source, logs and diffs local.

| Installation | Supported | Reformatted | Already formatted | Refused | Release sweep |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stata SE 18.5 | 3,872 | 3,693 | 3 | 176 | 6.75 s |
| Stata SE 19.5 | 4,094 | 3,909 | 3 | 182 | 8.01 s |

The counts include files common to both releases. Together the installations contain 4,419 distinct supported file contents. Unsupported `.mata`, `.matah` and `.class` counts were 414, 20 and 342 in 18 and 422, 24 and 357 in 19. Rustfmt, strict all-target Clippy and the locked offline release build passed. The stripped size stayed at 4,568,928 bytes. All 169 offline tests passed in the workspace and a clean export. The `estout` pilot and negative controls passed on both installations after the shared setup change.

**Deletion-only diagnostics.** A debug sweep in a clean export exposed three failures in Stata 18. When removing leading spaces or an extra final newline was the only change, [`write_changed`](crates/stuff/src/commands/format.rs) passed an empty string to `Edit::range_replacement`. That violated a debug assertion. The fix uses `Edit::range_deletion` for an empty replacement, matching Ruff's `ruff/src/commands/format.rs`. The [CLI regression](crates/stuff/tests/cli/format.rs) verifies the exact deletion range, empty content and untouched input for JSON and JSON Lines. After the fix, debug sweeps without the SSC fixtures or local assets passed in 43.11 seconds on 18 and 45.74 seconds on 19. The per-file reports matched the release runs byte for byte.

### 6C.1. Installed source review

At `04ba1f6`, 216 distinct path and hash pairs across 183 paths produced syntax diagnostics. The [reviewed baseline](crates/stuff/tests/stata/installed/refusals.tsv) groups the remaining 82 pairs across 73 paths by cause. The sweep still requires an exact match on the relative path, SHA-256, and first diagnostic. A previously refused source that now parses must pass every check for accepted files.

| First diagnostic | 18 before | 18 after | 19 before | 19 after |
| --- | ---: | ---: | ---: | ---: |
| Unterminated string | 96 | 30 | 100 | 30 |
| Unexpected closing brace | 25 | 13 | 27 | 15 |
| Expected a command | 25 | 1 | 25 | 2 |
| Unterminated macro reference | 11 | 11 | 11 | 11 |
| Expected a closing brace | 7 | 8 | 7 | 8 |
| Unbalanced parentheses or brackets | 7 | 5 | 7 | 5 |
| Expected end | 3 | 0 | 3 | 0 |
| Expected an expression | 2 | 2 | 2 | 2 |
| **Total refused** | **176** | **70** | **182** | **73** |
| Total sources | 3,872 | 3,872 | 4,094 | 4,094 |

No previously accepted file became a refusal. Six path and hash pairs now report a later diagnostic already present in the 6C parse. The two versions of `estimates` and the shared `mi_cmd_describe` now reach an incomplete macro. The other changes are a stray closing brace in `fc_describe`, a quoted condition in `finportfolio`, and an ambiguous closing brace in `glm`. The last case accounts for the increase in missing closing braces in both editions.

**Method.** The review grouped all diagnostics by cause, including errors hidden by an earlier diagnostic in the CLI report. Original examples and malformed controls ran in Stata SE 18.5 and 19.5. Each investigation checked branch execution, return codes, observable results, and completion markers. Installed sources were only read or copied. Keep the private copies and logs out of Git.

**Line endings.** In newline mode, a final text item in `display` and the label in `label variable` can end at the physical newline. Both editions printed the text after style changes, column instructions, formatted values, and prior strings. They stored the expected variable label. A raw local can also store an inner compound opener as data for a later command. The [statement parser](crates/stuff_stata_parser/src/parser/statement.rs) resolves only the matching lexical error. A display expression with a missing closing quote returned `r(132)`. A macro in place of the command or style could supply an equals sign and change the result. Unquoted words and misplaced SMCL tags produced `r(111)`, `r(132)`, or `r(198)`. An apparent continuation inside a string left the following line to run as a separate command, producing `r(199)` for a standalone string.

**Macro boundaries.** The [lexer](crates/stuff_stata_parser/src/lexer.rs) keeps a continued evaluated or extended macro in one token, including the annotation after `///`. The branch selected by a continued function call ran and two continued extended references returned the expected values. A missing apostrophe still returned `r(198)`. The probes also extracted a backtick with `gettoken`, replaced one with `subinstr`, and located one inside an expression. A quote appended to a macro-supplied word list or matrix row name can survive in the last word. Check the stored value as well as the return code.

An unclosed reference in a raw assignment or argument can leave a literal backtick in place of the intended value. Other uses failed with `r(7)`, `r(133)`, or `r(199)`. An inner reference can consume the apostrophe of a compound closing quote. Probes dropped arguments, lost suffixes, or failed with `r(198)`. A nested quoted condition tested a literal backtick even with an empty macro. A quoted list succeeded for one expansion and failed for another. Keep these cases conservative.

**End of executable code.** All three missing-`end` reports came from text after a file had exited. The same cause produced apparent string, command, bracket and brace errors in other files. Both Stata editions loaded and ran a program that returned the expected output while skipping a deliberately malformed trailer. The control without the exit failed with `r(612)`. A conditional exit on an untaken branch and an exit in the program body also failed to protect the trailer.

After a terminated program or a final Mata block following a program, a bare top-level `exit` in newline mode protects the remaining documentation. The parser records it with `ProtectedKind::Exit` and the formatter preserves it through EOF, including blank lines and a missing final newline. Prefixed exits and exits with arguments remain ordinary commands.

**SSC review.** Seven [expectations](tests/fixtures/ssc/expectations.toml) changed for `ftab`, `seeout` and five files across the two `ivreg2` distributions. All changes to the transformed files were confined to the exit line and unread examples or change histories. Compared with 6A.1, the new protection removed 1,529 edits, leaving 16,989 default safe fixes. The original ten sources still account for 1,157. A reference to `e(cmdline)` in a change history must have no effect on earlier code. Conversely, an evaluated macro can read that result across a continuation. Both editions returned the actual command line. [Stored result analysis](crates/stuff_stata_semantic/src/cmdline.rs) now distinguishes these cases.

**Prefix blocks.** `novarabbrev` disabled variable abbreviations inside a block and restored them afterward. `break` can precede another modifier in a chain ending in an opening brace. A macro can instead supply a modifier, a whole loop header, or an unrelated command. Changing its contents produced `r(198)` or `r(199)` in place of success. Keep those headers unresolved.

**Observation-wise updates.** The `_byobs` group has its own `update` and `score` statements. A closing brace can carry `if` and `in` in either order. The probes verified the changed values and the untouched observations. Missing targets, equals signs, and expressions failed with `r(198)`. The parser checks the statement boundaries, assignments, and qualifiers, then protects the group from edits. It leaves score options and macro-supplied commands opaque.

**Control flow and syntax versions.** A bare `else` was a no-op. A separate brace group executed for both values of the preceding condition. Compact loops executed in pre-8 syntax. Trailing text after the closing brace stayed on that line and did not execute. Modern Stata rejected the same closing lines with `r(198)` but ignored a stray double quote immediately after an opening brace. An extra closing brace returned `r(199)`. A missing close in an older program could return zero while skipping the remaining commands and their completion marker. Preserve missing closes and ambiguous raw locals in unversioned helpers.

An indirect percent reference in a coefficient subscript resolved the variable and returned the expected slope under versions 2, 3, and 3.1. From version 3.2 the same spelling failed with `r(111)`. The parser uses the explicitly declared version and restores the caller's syntax before reading past the program's `end`.

**Conditions and expressions.** A zero joined to a local macro at the end of a parenthesized condition can test an optional flag. Empty and populated flags selected the expected branches. The [expression parser](crates/stuff_stata_parser/src/parser/expression.rs) locates the following command and keeps the condition opaque. A missing assignment value, malformed comparison, and dangling operator each returned `r(198)`. The mismatched syntax bracket returned `r(197)` and the malformed string comparison returned `r(132)`. Four other path and hash pairs rely on macro text to supply opening parentheses. Supplying the expected text produced the correct values, while an empty expansion failed with `r(132)`.

**Ruff alignment.** As in `ruff_python_parser/src/{lexer,token_source,parser/statement,parser/expression}.rs`, the token source retains trivia and the statement grammar determines expression boundaries. The Stata lexer also needs the version's macro convention and the literal separator context for `gettoken`. The public parse entry points are unchanged. `ProtectedKind::Byobs` and `ProtectedKind::Exit` extend the Stata AST. The counterpart of `ruff_python_formatter/src/statement/suite.rs` suppresses the final newline inside protected tails. `CACHE_REVISION` is 3. A cache warmed by the parent on an unclosed `novarabbrev` block no longer hides the error.

**Verification.** Rustfmt, strict all-target workspace Clippy, and the locked offline release build passed. The offline suite passed 180 tests including the original 169. The two licensed tests ran separately. The [6B limits](#6b-verification) are unchanged. Each edition passed 20 scenarios with 51 package and 20 caller comparisons. The same nine package variants were blocked.

The [installed sweep](#6c-installed-source-sweep) produced identical debug and release reports for each edition. Stata 18 took 48.10 s in debug and 5.74 s in release. Stata 19 took 51.41 s and 7.35 s. Formatting changed 3,799 files on Stata 18 and 4,018 on 19, with three already formatted on each. All original hashes matched. On the 106 and 109 newly accepted copies, default fixes changed 101 and 104 respectively. The original, formatted, fixed, and combined copies matched in nesting, opaque ranges, strings, macro adjacency, and protected bytes. Both edit orders converged to identical files on repeat passes. All 143 refused copies stayed unchanged under formatting, default fixes, and explicitly enabled unsafe fixes.

### 6D. Generated tests and verification

**Generated-test checkpoint.** Run `cargo test --locked --offline -p stuff --test property`. Each [property](crates/stuff/tests/property/main.rs) uses a fixed ChaCha seed, 256 cases and at most 4,096 shrinking iterations per failure. The runner reports the seed and minimized source. All five passed.

| Seed | Generated cases |
| --- | --- |
| 61001 | Adjacent local, global, nested, evaluated and extended macro references, computed names, ordinary and compound quotes |
| 61002 | Recursive expressions, prefixes, nested conditionals and loops, program definitions, version changes, legacy syntax, delimiter transitions, continuations, comments, inline data, Mata, Python, `_byobs` and documentation after `exit` |
| 61003 | Broken statements followed by a known recovery command in files with otherwise fixable findings |
| 61004 | Arbitrary Unicode and Stata fragments, mixed line endings, BOMs and truncation at character boundaries |
| 61005 | Exact `fmt: off`, `fmt: on` and `fmt: skip` bytes and a suppressed abbreviation beside an unsuppressed one |

The [strategies](crates/stuff/tests/property/generation.rs) bound recursive expressions to four levels and compound statements to three generated levels around the leaf examples. They exercise source syntax without expanding macros or interpreting embedded languages. The [checks](crates/stuff/tests/property/checks.rs) reuse the [parser fixture visitor](crates/stuff_stata_parser/tests/validation/mod.rs) for reconstruction, UTF-8 ranges and containment. Compare recovery across parses, statement nesting, expressions, variable-list joins, opaque and protected slices, macro adjacency and lint findings by token position. Replay safe replacements in reverse offset order against the original buffer. Require exact agreement even when names expand or star comments change spelling. Invalid files must retain their syntax errors and bytes with either fix policy. Both edit orders must reach the same stable bytes, allowing reflow after expansion.

**Fuzz campaigns.** The [workspace](fuzz/Cargo.toml) built independently with stable Rust 1.100.1, debug assertions and LLVM coverage on Linux x86-64. Each target started with clean copies of the same 24 original project test files. From the repository root, use Bash with both lockfiles' dependencies already fetched.

```bash
cd fuzz
RUSTFLAGS="-Cpasses=sancov-module -Cllvm-args=-sanitizer-coverage-level=4 -Cllvm-args=-sanitizer-coverage-inline-8bit-counters -Cllvm-args=-sanitizer-coverage-pc-table -Cllvm-args=-sanitizer-coverage-trace-compares" \
    cargo build --release --locked --offline --target x86_64-unknown-linux-gnu
mkdir -p corpus artifacts
for target in stuff_parse_simple stuff_formatter_validity stuff_fix_validity stuff_combined; do
    seeds=$(mktemp -d "corpus/$target.XXXXXXXX")
    mkdir -p "artifacts/$target"
    find ../crates/stuff_{stata_parser,stata_formatter,linter}/resources -type f -name '*.do' |
        LC_ALL=C sort | while read -r path; do cp "$path" "$seeds/${path//\//_}"; done
    "target/x86_64-unknown-linux-gnu/release/$target" "$seeds" \
        -seed=61006 -runs=20000 -max_len=2048 -timeout=5 -rss_limit_mb=1024 \
        -artifact_prefix="artifacts/$target/"
done
```

Run the corresponding binary with the saved artifact as its sole argument to replay. Keep artifacts, corpora and reports private. Counts include initialization and inputs rejected for invalid UTF-8. Mutations can vary with coverage and toolchain changes.

| Target | First campaign | After correction |
| --- | ---: | ---: |
| `stuff_parse_simple` | 20,000 passed | Parser unchanged |
| `stuff_fix_validity` | 20,000 passed | Fixer unchanged |
| `stuff_formatter_validity` | Stopped at 7,788 | 20,000 passed |
| `stuff_combined` | Stopped at 3,449 | 20,000 passed |

Both failures were `InvalidOutput` refusals. Deletion minimization distinguished the causes. In `#d\n*` the added final newline became part of the semicolon-mode star comment. In `su//` a space before joined slashes turned operators into a line comment. The [formatter](crates/stuff_stata_formatter/src/comments/format.rs) now preserves those boundaries. Both originals, their reductions and the additional `d//` reductions replayed successfully. The [offline regression](crates/stuff_stata_formatter/tests/fixtures.rs) also checks a terminated star comment. No generated input went to Stata.

**Ruff alignment.** As in [Ruff 0.17.7][ruff-fuzz], use an isolated Cargo workspace with UTF-8 libFuzzer targets. The locked registry release of `libfuzzer-sys` permits offline builds. Stuff checks lossless reconstruction and recovery in place of Python code generation, joins formatter validity and idempotence in one target, and adds a combined workflow. The integration tests use Proptest as a development dependency for fixed seeds and shrinking in the default suite. Ruff's `ty_python_semantic/src/types/property_tests.rs` uses opt-in QuickCheck. Shared checks live in the test tree so neither framework enters the shipped CLI.

#### Phase 6D verification

**Parser limits.** The [boundary tests](crates/stuff/tests/property/boundaries.rs) exercise 24 cases on the default thread stack. Blocks, single-line conditionals and program definitions accept 128 levels. At level 129 the parser reports `NestingLimit` at the offending statement and recovers at a trailing `count`. Grouping, calls, subscripts and unary operators remain modeled through 127 levels. Deeper expressions stay opaque. Binary expressions ending at token positions 511 and 512 remain modeled, while the case ending at 513 stays opaque. Both edit orders preserve opaque bytes. Files with syntax errors remain unchanged under either fix policy.

**Formatter settings.** All five properties and the formatter and combined fuzz targets now check the defaults, 28 columns with tabs and 26 columns with two-space indentation. A [regression](crates/stuff/tests/property/main.rs) checks that expanding `reg` to `regress` moves the option to an indented continuation in both narrow layouts. As in Ruff's `ruff_python_formatter/tests/fixtures.rs`, the second pass uses the same settings. Stuff also compares both edit orders under each setting. All 1,280 seeded cases passed. Each of the four final fuzz campaigns completed 20,000 runs with seed 61006 and fresh copies of the 24 inputs above. Generated inputs stayed offline.

**Runner controls.** Three offline tests check the [Stata runner](crates/stuff/tests/stata/main.rs). A Unix process returning success without Stata startup evidence fails the initialization check. Staging `asdoc` without `lasdoc.mlib` fails before execution. The [case selector](crates/stuff/tests/stata/cases.rs) rejects zero cases, empty or unknown identifiers and non-Unicode filters. Previously a non-Unicode filter silently selected every case.

Six explicit invocations in the clean export also failed for the expected reasons. With `/usr/bin/true` standing in for Stata, both licensed suites rejected missing startup evidence. The package suite also rejected a missing library, an empty filter, an unknown case and a trailing comma.

**Offline suite.** Rustfmt, strict all-target Clippy and the locked offline release build passed. The workspace and a clean export passed the same 192 tests, including the 180 from 6C.1. Only the two licensed tests were ignored. The export had no Git metadata, reference checkouts or optional assets and no Stata or Python on its toolchain path.

All 382 SSC input hashes and all 126 [snapshot rows](tests/fixtures/ssc/expectations.toml) matched. Direct formatting changed 119 files, left three unchanged and refused four without writing. Default fixes applied 16,989 edits across 120 files, including 1,157 edits in the original ten. All 122 accepted files converged with empty second diffs. The two holdouts both changed and converged, with 151 fixes in `coefplot` and 66 in `winsor2`.

**Installed sources.** The debug and release reports matched the [6C.1 baseline](#6c1-installed-source-review) byte for byte on both editions. All original hashes matched and no batches failed.

| Stata SE | Paths | Reformatted | Already formatted | Refused | Debug | Release |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 18.5 | 3,872 | 3,799 | 3 | 70 | 44.56 s | 5.49 s |
| 19.5 | 4,094 | 4,018 | 3 | 73 | 48.76 s | 6.97 s |

**Package execution.** Stata SE 18.5 and 19.5 each ran 20 original scenarios across 19 distributions. On each edition 51 package variants and 20 formatted callers matched their originals. All 71 observation pairs and 10 export pairs matched byte for byte. Every successful formatted case changed at least one loaded command. Formatting changed 24 of 25 command files and safe fixes changed all 25. Only `csdid_stats.ado` was already formatted. The fixtures, runtime assets, both BASE trees and PLUS retained their original hashes.

Transformation coverage remains at 17 of 19 distributions. The [four SSC refusals](#6a1-parser-corrections) block all three package variants for `asdoc`, `outreg2` and `fcollapse` and exclude the legacy `csdid_plot.ado` helper. The three callers matched, and `fsort` exercised transformed `ftools` code. If all loaded sources in a future case are already formatted, exercise a reviewed layout variation in a temporary copy and verify it against the original.

## Release criteria

- Compare the workspace tree and Rust APIs against the pinned counterpart for each shipped feature. Explain remaining structural differences in the implementation handoff.
- Verify the supported CLI options, configuration and exit statuses through the installed binary. Include failed writes, invalid input and excluded files. Check that failed transformations preserve the original bytes and that stdin and diff modes leave files untouched.
- Run the full pinned offline corpus through parsing, linting, safe fixes and formatting on temporary copies. Retain the ten-file baseline for comparisons. Require the [Phase 6 checks](#phase-6-expanded-testing), including separate results from licensed hosts.
- Verify the locked workspace build and offline suite with dependencies already fetched, the reference directory absent and Stata unavailable. Compare stripped size, dependency tree and cold and warm timings for the same corpus with the phase baselines.

[baseline]: https://github.com/astral-sh/ruff/tree/68ee7e86ace3143d849d0b76b1e62da668a8dc91
[ssc-hot]: https://www.stata.com/features/overview/whats-hot-ssc-archive/
[ftools]: https://github.com/sergiocorreia/ftools
[require]: https://github.com/sergiocorreia/stata-require
[sa-interact]: https://github.com/lsun20/EventStudyInteract/blob/main/eventstudyinteract.sthlp
[sa-weights]: https://github.com/lsun20/EventStudyWeights/blob/master/eventstudyweights.sthlp
[cs-ssc]: https://ideas.repec.org/c/boc/bocode/s458976.html
[drdid]: https://ideas.repec.org/c/boc/bocode/s458977.html
[csdid2]: https://github.com/friosavila/stpackages/blob/main/csdid2.pkg
[cs-versions]: https://psantanna.com/csdid/
[staggered]: https://github.com/mcaceresb/stata-staggered
[stata-batch]: https://www.stata.com/support/faqs/unix/batch-mode/
[stata-sysdir]: https://www.stata.com/manuals/psysdir.pdf
[stata-creturn]: https://www.stata.com/manuals/pcreturn.pdf
[ruff-fuzz]: https://github.com/astral-sh/ruff/tree/68ee7e86ace3143d849d0b76b1e62da668a8dc91/fuzz/fuzz_targets
[ruff-license]: https://github.com/astral-sh/ruff/blob/0.17.7/LICENSE
[smcl]: https://github.com/jbearak/sight/blob/ba899317f322016339402d3e9382ab333330ffba/src/command-database/smcl-extractor.ts
[language]: https://www.stata.com/manuals/u11.pdf
[unabcmd]: https://www.stata.com/manuals/punabcmd.pdf
[syntax]: https://www.stata.com/manuals/psyntax.pdf
[args]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff/src/args.rs
[dispatch]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff/src/lib.rs
[config]: https://docs.astral.sh/ruff/configuration/#config-file-discovery
[cli]: https://github.com/astral-sh/ruff/tree/0.17.7/crates/ruff/src
[workspace]: https://github.com/astral-sh/ruff/tree/0.17.7/crates/ruff_workspace/src
[parser]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_python_parser/src/lib.rs
[linter]: https://github.com/astral-sh/ruff/tree/0.17.7/crates/ruff_linter/src
[formatter]: https://github.com/astral-sh/ruff/tree/0.17.7/crates/ruff_python_formatter/src
[cargo]: https://github.com/astral-sh/ruff/blob/0.17.7/Cargo.toml
[engine]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_formatter/Cargo.toml
[macros]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_macros/Cargo.toml
[sight-lex]: https://github.com/jbearak/sight/blob/ba899317f322016339402d3e9382ab333330ffba/src/lexer/index.ts
[sight-parse]: https://github.com/jbearak/sight/blob/ba899317f322016339402d3e9382ab333330ffba/src/parser/index.ts
[sight-expr]: https://github.com/jbearak/sight/blob/ba899317f322016339402d3e9382ab333330ffba/src/expression-parser/index.ts
[rustata-parse]: https://github.com/AIEconomist/rustata/blob/fdb05e9f24df9d99a5ac96a5ff32fd64a948b8a8/crates/rustata-kernel/src/stata_parser/parser.rs
[rustata-cursor]: https://github.com/AIEconomist/rustata/blob/fdb05e9f24df9d99a5ac96a5ff32fd64a948b8a8/crates/rustata-kernel/src/runtime/source.rs
[old-lint]: https://github.com/worldbank/stata-linter/blob/0f17f9b28348185e0c4a70c8ee9dfbb6328d3631/src/stata_linter_utils.py
[new-lint]: https://github.com/worldbank/repkit/blob/3eeeb1a85fd52bcd9ada74839e3f727ab888d349/src/ado/stata_linter_utils.py
[detectors]: https://github.com/worldbank/repkit/blob/3eeeb1a85fd52bcd9ada74839e3f727ab888d349/src/ado/stata_linter_detect.py
[token-source]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_python_parser/src/token_source.rs
[comments]: https://www.stata.com/manuals/pcomments.pdf
[delimit]: https://www.stata.com/manuals/pdelimit.pdf
[macro]: https://www.stata.com/manuals/pmacro.pdf
[lint-loop]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/linter.rs#L525
[format-entry]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_python_formatter/src/lib.rs#L143
[gpl]: https://spdx.org/licenses/GPL-3.0-only.html
[mit]: https://opensource.org/license/mit
[parse-tests]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_python_parser/tests/fixtures.rs
[format-tests]: https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_python_formatter/tests/fixtures.rs
[cli-tests]: https://github.com/astral-sh/ruff/tree/0.17.7/crates/ruff/tests/cli
