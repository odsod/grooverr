#!/usr/bin/env bash
# Starts an image as the README does, and adds a game that it can only read: `tools/test-image.sh grooverr`.
set -euo pipefail

game=$(mktemp --directory)
mkdir --parents "$game"/{courses,playlists,songs/Pack/Song,save/profiles/one}
printf '[userprofile]\nGuid=0a0a0a0a-0000-4000-8000-000000000001\nDisplayName=Ann\n' >"$game/save/profiles/one/profile.ini"
printf '#TITLE:Song;\n#BPMS:0=120;\n#NOTES:dance-single::Easy:1::\n1000\n0000\n0000\n0000\n;\n' >"$game/songs/Pack/Song/song.sm"
# Names, rights, times and content.
files() { (cd "$game" && find . -printf '%p %m %T@\n' | sort && find . -type f -exec sha256sum {} + | sort); }
before=$(files)

container=$(docker run --detach --user "$(id -u):$(id -g)" --security-opt label=disable --volume "$game:/data/deadsync:ro" "$1")
trap 'docker rm --force --volumes "$container" >/dev/null; rm -r "$game"' EXIT

health=starting
for _ in {1..60}; do
    health=$(docker inspect --format '{{.State.Health.Status}}' "$container")
    [[ $health == starting ]] || break
    sleep 1
done
if [[ $health != healthy ]]; then
    docker logs "$container"
    echo "The image is $health." >&2
    exit 1
fi
docker exec "$container" curl --fail --silent http://localhost:9481/ping
echo
# Without its page, the program says so with an error.
docker exec "$container" curl --fail --silent --show-error http://localhost:9481/ | grep --quiet '<div id="root">'

key=
# Such as `call GameService/DetectGames '{}'`.
call() {
    docker exec "$container" curl --fail-with-body --silent --show-error --header "Authorization: Bearer $key" \
        --json "$2" "http://localhost:9481/grooverr.v1.$1"
}
call UserService/CreateUser '{"id": "ann", "user": {"displayName": "Ann", "password": "only for a test"}}' >/dev/null
key=$(docker exec "$container" grooverr create-api-key ann Test)
call GameService/DetectGames '{}' | grep --quiet '"directory":"/data/deadsync"'
call GameService/CreateGame '{"game": {"type": "DEADSYNC", "directory": "/data/deadsync"}}' | grep --quiet '"profileCount":1'
call SongFolderService/CreateSongFolder '{"songFolder": {"directory": "/data/deadsync/songs"}}' >/dev/null
for _ in {1..30}; do
    songs=$(call SongService/ListSongs '{"parent": "packs/-"}')
    [[ $songs != *'"totalSize":1'* ]] || break
    sleep 1
done
[[ $songs == *'"totalSize":1'* ]] || { echo "The song does not show: $songs" >&2; exit 1; }

docker stop --timeout 30 "$container" >/dev/null
[[ $(files) == "$before" ]] || { echo "A file of the game has changed." >&2; exit 1; }
# 0 only if it stopped by itself.
exit "$(docker inspect --format '{{.State.ExitCode}}' "$container")"
