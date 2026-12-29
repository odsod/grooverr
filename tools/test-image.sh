#!/usr/bin/env bash
# Starts an image with empty folders, and waits until its own health check passes: `tools/test-image.sh grooverr`.
set -euo pipefail

container=$(docker run --detach "$1")
trap 'docker rm --force "$container" >/dev/null' EXIT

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
docker stop --timeout 30 "$container" >/dev/null
# 0 only if it stopped by itself.
exit "$(docker inspect --format '{{.State.ExitCode}}' "$container")"
