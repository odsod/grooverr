#!/usr/bin/env bash
# Prints what CI does for a change (ADR-0041), one `name=value` in each line: `tools/plan-ci.sh pull_request`, or `push` for `main`.
# The files that each check reads are the `sources` in `mise.toml`.
set -euo pipefail

if [[ $1 == pull_request ]]; then
    # The commit is the merge of the pull request, and the one before it is its base.
    base=HEAD^1
else
    # All since the last release. A merge can take the place of one that waited, or follow one that failed.
    base=$(git describe --tags --abbrev=0 --match 'v*')
fi
changed() { ! git diff --quiet "$base" HEAD -- "$@"; }

affected="--affected --affected-committed --affected-base=$base"
images='["ubuntu-24.04", "ubuntu-24.04-arm"]'
if [[ $1 == pull_request ]]; then
    # It needs the images only if it changes how they are built or linked.
    changed Dockerfile .dockerignore .github tools/{fetch-deadsync,test-image}.sh Cargo.{toml,lock} rust-toolchain.toml \
        web/package.json web/pnpm-{lock,workspace}.yaml || images='[]'
    # These can change what each check does. For `mise.toml`, mise knows it.
    ! changed .github .mise mise.lock tools/plan-ci.sh || affected=
elif changed . ':(exclude)docs' ':(exclude,glob)*.md'; then
    affected=
else
    # Only documents. So there is no image, and then no release.
    images='[]'
fi

if [[ $affected ]]; then
    # shellcheck disable=SC2086
    checks=$(mise run $affected --affected-json 'check:*' ::: test ::: test:web | jq --raw-output '.tasks[].name')
else
    checks=all
fi
needs() { grep --quiet --line-regexp --extended-regexp "all|$1" <<<"$checks" && echo true || echo false; }

echo "affected=$affected"
echo "images=$images"
echo "rust=$(needs 'check:rust|check:licenses|test|test:web')"
echo "browser=$(needs test:web)"
