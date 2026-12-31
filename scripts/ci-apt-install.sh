#!/usr/bin/env bash
# Install Ubuntu packages on a GitHub Actions runner without getting stuck on a slow mirror.
#
# Usage: scripts/ci-apt-install.sh <package>...
#
# The runners' Azure mirror normally delivers everything in seconds, but now and then drops to
# under 100 kB/s, which held jobs up for 4 to 28 minutes. apt's own timeout only notices a
# connection that is fully silent, so each download gets a time limit. A retry skips the Azure
# mirror, and packages that already arrived are kept. The last attempt has no time limit: slow
# is better than failed. Only downloads are ever interrupted, never dpkg.
set -euo pipefail

[ $# -gt 0 ] || { echo "usage: $0 <package>..." >&2; exit 2; }

LIMIT="${APT_DOWNLOAD_LIMIT:-60}"
MIRRORS="${APT_MIRRORS_FILE:-/etc/apt/apt-mirrors.txt}"
ATTEMPTS=3

download() {
    local limit=(timeout --kill-after=10 "$1")
    shift
    sudo "${limit[@]}" apt-get update \
        && sudo "${limit[@]}" apt-get install -y --no-install-recommends --download-only "$@"
}

for attempt in $(seq "$ATTEMPTS"); do
    # A limit of 0 turns `timeout` off.
    [ "$attempt" -lt "$ATTEMPTS" ] || LIMIT=0
    if download "$LIMIT" "$@"; then
        break
    fi
    [ "$attempt" -lt "$ATTEMPTS" ] || { echo "::error::Could not download the Ubuntu packages." >&2; exit 1; }
    echo "::warning::Ubuntu package download failed or took over ${LIMIT}s (attempt $attempt of $ATTEMPTS); trying again."
    # Keep Azure if it is the only mirror listed.
    if grep -v azure "$MIRRORS" 2>/dev/null | grep -q '^http'; then
        sudo sed -i '/azure/d' "$MIRRORS"
    fi
done

sudo apt-get install -y --no-install-recommends "$@"
