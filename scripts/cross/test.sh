#!/usr/bin/env bash
# Called inside the cross-build container by scripts/cross.sh.
set -euo pipefail

target="${1}"
if [[ "${target}" == aarch64-unknown-linux-gnu ]]; then
    # Cargo runs each test harness under QEMU. The harnesses also spawn Stuff.
    export STUFF_TEST_RUNNER="${CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER}"
fi

export RUST_TEST_THREADS=1
exec cargo test --workspace --locked --offline --target "${target}" --no-fail-fast
