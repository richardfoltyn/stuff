#!/usr/bin/env bash
# Bootstrap a Fedora 45 checkout for native development.
#
# - Install Rust, its standard library sources, and the repository tools with DNF.
# - Fetch the locked workspace dependencies into the caller's Cargo cache.
# - Leave builds, tests, and the optional Docker setup to the developer.

set -euo pipefail

usage="Usage: scripts/bootstrap-fedora.sh [--yes]"
if [[ "${1:-}" == -h || "${1:-}" == --help ]]; then
    echo "${usage}"
    echo "Pass --yes to accept the DNF transaction without prompting."
    exit 0
fi
if (( $# > 1 )) || [[ $# -eq 1 && "${1}" != --yes ]]; then
    echo "${usage}" >&2
    exit 2
fi

if [[ ! -f /etc/fedora-release ]]; then
    echo "This script requires Fedora." >&2
    exit 1
fi

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
packages=(
    # Fedora's Rust toolchain, including standard library sources for rust-analyzer.
    rust cargo rustfmt clippy rust-src gcc
    # Repository access and the Python and Bash maintenance scripts.
    git gh python3 ShellCheck
)

# Only the package installation needs elevated privileges.
dnf_command=(dnf install)
if (( EUID != 0 )); then
    dnf_command=(sudo "${dnf_command[@]}")
fi
if [[ "${1:-}" == --yes ]]; then
    dnf_command+=(--assumeyes)
fi
"${dnf_command[@]}" "${packages[@]}"

cargo fetch --locked
