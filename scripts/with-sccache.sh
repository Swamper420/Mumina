#!/usr/bin/env bash
# Run a cargo command with a compiler cache shared by all worktrees of this repository:
#   scripts/with-sccache.sh cargo check-core
#
# Meant for several worktrees next to each other: third-party crates compile once. In a single
# checkout plain cargo is faster, because sccache cannot be combined with incremental builds.
set -euo pipefail

[ $# -gt 0 ] || { echo "usage: $0 <command> [args...]" >&2; exit 2; }
command -v sccache > /dev/null || { echo "sccache is not installed" >&2; exit 1; }

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export RUSTC_WRAPPER=sccache
export CARGO_INCREMENTAL=0
# Strip the checkout's parent from paths, so worktrees beside each other get the same cache keys.
export SCCACHE_BASEDIRS="${SCCACHE_BASEDIRS:-$(dirname "$ROOT")}"
exec "$@"
