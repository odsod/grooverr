#!/usr/bin/env bash
# Prints the version of the next release: year, month, and a number that starts at 1 in each month, such as `2026.12.3`.
# It reads the names of the tags from standard input: `git ls-remote --tags origin | tools/next-version.sh`.
set -euo pipefail

month=$(date --utc +%Y.%-m)
last=$(sed --quiet "s|^.*refs/tags/v${month//./\\.}\.\([0-9]*\)$|\1|p" | sort --numeric-sort | tail --lines=1)
echo "$month.$((${last:-0} + 1))"
