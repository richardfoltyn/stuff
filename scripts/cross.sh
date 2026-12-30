#!/usr/bin/env bash
# Cross-compile and test Stuff on x86-64 Fedora 45 with Docker Engine and Buildx.
#
# - setup builds one local image for both targets and caches Cargo dependencies.
# - build produces Windows x64 and Linux ARM64 release binaries under target/cross/.
# - test runs the full offline workspace suite under Wine and QEMU on request.
# - run forwards arguments and stdin to Stuff on the selected target.
#
# Build and test both targets by default, or select windows or arm64.
# Only setup needs network access. See scripts/README.md for examples.

set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/cross.sh setup
       scripts/cross.sh build [windows|arm64]
       scripts/cross.sh test [windows|arm64]
       scripts/cross.sh run <windows|arm64> [stuff arguments...]

Run setup once and after changes to the toolchain or Cargo.lock.
Build and test default to both targets. Run uses the release profile.
EOF
}

# Only "run" forwards extra arguments to Stuff. Catch typos before invoking Docker.
action="${1:-help}"
case "${action}" in
    help|-h|--help) usage; exit 0 ;;
    setup) [[ $# == 1 ]] || { usage >&2; exit 2; } ;;
    build|test) [[ $# -le 2 ]] || { usage >&2; exit 2; } ;;
    run) [[ $# -ge 2 ]] || { usage >&2; exit 2; } ;;
    *) usage >&2; exit 2 ;;
esac
shift

# Map short names to the Rust targets installed in the image. Cargo selects
# MinGW and Wine for Windows, or the AArch64 linker and QEMU for Linux.
windows=x86_64-pc-windows-gnu
arm64=aarch64-unknown-linux-gnu
if (( $# == 0 )); then
    targets=("${windows}" "${arm64}")
else
    case "${1}" in
        windows) targets=("${windows}") ;;
        arm64) targets=("${arm64}") ;;
        *) usage >&2; exit 2 ;;
    esac
    shift
fi

# Resolve paths relative to this script so callers can use any working directory.
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
output="${root}/target/cross"

# Build Wine's home under the caller's identity. Tag the image with that
# identity so users sharing a Docker daemon keep their own file ownership.
uid="$(id -u)"
gid="$(id -g)"
image="stuff-cross:${uid}-${gid}"

# Use live sources, including uncommitted changes. Only the cross-build
# directory is writable. Limit SELinux relabeling to that directory.
container=(docker run --rm --init --pull=never
    --volume "${root}:/src:ro" --volume "${output}:/out:z")

# Setup is the only networked step. Keep the Cargo registry in /out so
# subsequent containers can reuse it without baking the checkout into the image.
if [[ "${action}" == setup ]]; then
    docker buildx build --load --tag "${image}" --build-arg "USER_ID=${uid}" \
        --build-arg "GROUP_ID=${gid}" "${root}/scripts/cross"
    mkdir -p "${output}"
    exec "${container[@]}" "${image}" cargo fetch --locked
fi

if [[ ! -d "${output}/cargo" ]] || ! docker image inspect "${image}" >/dev/null 2>&1; then
    echo "Run scripts/cross.sh setup first." >&2
    exit 1
fi

# Enforce offline operation for build scripts and test subprocesses as well as Cargo.
container+=(--network none)
if [[ "${action}" == run ]]; then
    # Forward stdin without a TTY so format - and the LSP keep exact line endings.
    # Cargo rebuilds changed sources and runs the binary under the target runner.
    exec "${container[@]}" -i "${image}" cargo run --quiet --release --locked --offline \
        -p stuff --target "${targets[0]}" -- "${@}"
fi

# Each target gets a fresh container. Cargo separates the cached binaries
# by target triple under /out and reuses them on the next invocation.
status=0
for target in "${targets[@]}"; do
    echo "==> ${action} ${target}" >&2
    if [[ "${action}" == build ]]; then
        "${container[@]}" "${image}" cargo build --release --locked --offline -p stuff --target "${target}"
    else
        # Try both platforms even if the first suite fails.
        "${container[@]}" "${image}" bash scripts/cross/test.sh "${target}" || status=$?
    fi
done
exit "${status}"
