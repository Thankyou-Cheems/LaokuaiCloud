#!/bin/sh
set -eu
cd "$(dirname "$0")"
test -r data/keys.json
docker run -d --name laokuai-access09 --restart unless-stopped \
  --network homelab_web --user 1000:1000 --read-only --cap-drop ALL \
  --security-opt no-new-privileges --memory 128m --pids-limit 40 \
  --mount type=bind,src="$PWD/data",dst=/data \
  --mount type=bind,src="$PWD/service.cjs",dst=/app/service.cjs,readonly \
  "${NODE_IMAGE:-node:22.23.4-alpine3.24}" node /app/service.cjs
