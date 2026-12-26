#!/bin/sh
set -eu
cd /opt/stacks/laokuai-friends
name=laokuai-friends-272
case "${1:-status}" in
  status)
    docker inspect "$name" -f 'state={{.State.Status}} started={{.State.StartedAt}} restarts={{.RestartCount}}'
    docker exec "$name" /opt/et/easytier-core --version
    docker exec "$name" /opt/et/easytier-cli -p 127.0.0.1:15927 -o json peer list-foreign | python3 -c 'import json,sys; d=json.load(sys.stdin);print("group present:", "lk-friends-v1" in str(d))'
    ;;
  up)
    [ "$(id -u)" = 0 ]
    [ -s secret.env ] && [ "$(stat -c %a secret.env)" = 600 ]
    grep -Eq '^ET_NETWORK_SECRET=[A-Za-z0-9_-]{16,64}$' secret.env
    printf '%s  %s\n' f49cfa5474989eddae1bff258846437fc9cee2b5d0ea5dbe0343e63c36aa9366 bin/easytier-core 04c8b19a8c3058b09d6abbf2b4fdc08f8b17ad75e2b8b256a4e8d9df7bbee6b6 bin/easytier-cli | sha256sum -c -
    if docker container inspect "$name" >/dev/null 2>&1 || ss -Hlun 'sport = :3478' | grep -q .; then echo 'target occupied'; exit 2; fi
    limit=${RELAY_BYTES_PER_SECOND:-375000}
    case "$limit" in ''|*[!0-9]*) exit 2;; esac
    [ "$limit" -ge 16000 ] && [ "$limit" -le 750000 ]
    if [ -f console.env ]; then
      [ "$(stat -c %a console.env)" = 600 ]
      [ -d managed ] && [ -n "$(find managed -maxdepth 1 -name '*.toml' -print -quit)" ]
      set -- --env-file console.env -v "$PWD/managed:/managed:rw" --entrypoint /opt/et/easytier-core sha256:a40c03cbb81c59bfb0e0887ab0b1859727075da7b9cc576a1cec2c771f38c5fb --config-dir /managed --machine-id "$(cat machine-id)" --hostname Laokuai-Hub --rpc-portal 127.0.0.1:15927 --console-log-level error
    else
      set -- --env-file secret.env --entrypoint /opt/et/easytier-core sha256:a40c03cbb81c59bfb0e0887ab0b1859727075da7b9cc576a1cec2c771f38c5fb --hostname LK-Hub --instance-name lk-hub --network-name lk-bootstrap --private-mode true --secure-mode true --no-tun --rpc-portal 127.0.0.1:15927 --listeners udp://0.0.0.0:3478 tcp://0.0.0.0:11015 --relay-network-whitelist lk-friends-v1 --foreign-relay-bps-limit "$limit" --instance-recv-bps-limit "$limit" --stun-servers --console-log-level error
    fi
    docker run -d --name "$name" --label app=laokuai-friends --restart unless-stopped --read-only --user 65534:65534 --cap-drop ALL --security-opt no-new-privileges --memory=160m --pids-limit 96 --log-driver local --log-opt max-size=3m --log-opt max-file=2 --tmpfs /tmp:rw,noexec,nosuid,size=8m -v "$PWD/bin:/opt/et:ro" -p 3478:3478/udp -p 11015:11015/tcp "$@"
    ;;
  down)
    [ "$(docker inspect -f '{{index .Config.Labels "app"}}' "$name")" = laokuai-friends ]
    docker stop "$name"
    docker rm "$name"
    ;;
  *) exit 2 ;;
esac
