# Development environment

## Fedora 45 setup

From the repository root, run [the bootstrap script](bootstrap-fedora.sh) as your regular user.

```sh
scripts/bootstrap-fedora.sh
```

The script uses `sudo dnf install` for the following packages. Pass `--yes` to skip the DNF confirmation.

- `rust`, `cargo`, and `gcc` compile and link Stuff.
- `rust-src` provides the standard library sources that rust-analyzer needs in editors such as Zed.
- `rustfmt` formats Rust code. `clippy` checks Rust and `ShellCheck` checks Bash scripts.
- `git` manages the checkout and `gh` provides the GitHub CLI. The maintenance scripts use `python3`.

The script then runs `cargo fetch --locked` as your user. After setup, you can build and check the workspace offline.

```sh
cargo build --locked --offline -p stuff
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
```

See the [testing guide](../docs/testing.md) for the full suite.

## Cross-platform checks

On x86-64 Fedora 45, start Docker Engine with Buildx available. Run these commands from the repository root.

```sh
scripts/cross.sh setup
scripts/cross.sh build
scripts/cross.sh test
```

### Docker image

Setup builds one local image for both targets. Its tag is `stuff-cross:<uid>-<gid>`, using your numeric user and group IDs so you own the build outputs. Run `docker image ls stuff-cross` to see it.

The [Dockerfile](cross/Dockerfile) pins the official `rust:1.100.0-slim-trixie` image (Debian 13) by digest. It adds MinGW-w64 and Wine for Windows x64, plus the AArch64 GCC toolchain, ARM64 glibc, and QEMU for Linux ARM64.

Setup also fetches the locked Rust dependencies. Repeat it after changing the Dockerfile or `Cargo.lock`, or after deleting `target/cross/`. Other commands run offline in disposable containers with the checkout mounted read-only. The image and the Cargo cache under `target/cross/` persist between runs.

### Running checks

Build and test default to both targets. Pass `windows` or `arm64` to select one.

| Target | Local release build |
| --- | --- |
| `windows` | `target/cross/x86_64-pc-windows-gnu/release/stuff.exe` |
| `arm64` | `target/cross/aarch64-unknown-linux-gnu/release/stuff` |

The ARM64 build currently requires glibc 2.34. Use it for local testing.

```sh
scripts/cross.sh test arm64
scripts/cross.sh run windows --version
printf 'gen x=1\n' | scripts/cross.sh run arm64 format -
```

Only `scripts/cross.sh test` runs the Docker tests. It runs the full offline workspace suite for each selected target. Rust selects platform-specific tests, and the two licensed Stata tests stay ignored. A plain `cargo test` runs on the host.

Cargo runs the ARM64 test harnesses through QEMU. The shared test helper uses `STUFF_TEST_RUNNER` to launch each Stuff subprocess through QEMU too. No host emulator setup is required.
