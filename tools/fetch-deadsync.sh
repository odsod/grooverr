#!/usr/bin/env bash
# Gets the crates of DeadSync without its test files, and tells Cargo to use them.
#
# Cargo always gets the submodules of a git dependency, and that of DeadSync has many gigabytes of songs. No setting of Cargo
# turns this off. So this gets only the folder `crates` of the same commit, 200 MB, and replaces the source in the
# `config.toml` of `CARGO_HOME`. `Cargo.toml` and `Cargo.lock` stay as they are.
set -euo pipefail

cargo_home=${CARGO_HOME:-$HOME/.cargo}
folder=$cargo_home/deadsync
config=$cargo_home/config.toml

# The commit is only in `Cargo.lock`, and so are the names of the crates that we use.
lock=$(realpath "$(dirname "$0")/../Cargo.lock")
source=$(grep --only-matching --max-count=1 'git+https://github.com/pnn64/deadsync?[^"]*' "$lock")
used=$(grep --before-context=2 --fixed-strings "$source" "$lock" | sed --quiet 's/^name = //p')
commit=${source#*#}
source=${source%#*}
url=${source#git+}
url=${url%\?*}

rm -rf "$folder"
mkdir -p "$folder"
git init --quiet "$folder/repo"
cd "$folder/repo"
git remote add origin "$url"
git sparse-checkout set --cone crates
git fetch --quiet --depth 1 --filter=blob:none origin "$commit"
git checkout --quiet FETCH_HEAD

# What Cargo calls a directory source: a folder for each crate, with a list of checksums. Git has checked the files already, so
# the list is empty. Cargo reads all crates in it, and some of the others need the whole workspace of DeadSync.
mkdir "$folder/crates"
git ls-files 'crates/*Cargo.toml' | while read -r manifest; do
    name=$(sed --quiet 's/^name = //p' "$manifest" | head --lines=1)
    if grep --quiet --line-regexp --fixed-strings "$name" <<<"$used"; then
        crate=$(dirname "$manifest")
        echo '{"files":{},"package":null}' >"$crate/.cargo-checksum.json"
        ln --symbolic "../repo/$crate" "$folder/crates/${name//\"/}"
    fi
done

# In place of what an earlier run wrote.
touch "$config"
sed --in-place '/^# DeadSync: begin/,/^# DeadSync: end/d' "$config"
cat >>"$config" <<EOF
# DeadSync: begin
[source."$source"]
git = "$url"
rev = "${source#*rev=}"
replace-with = "deadsync"

[source.deadsync]
directory = "$folder/crates"
# DeadSync: end
EOF
