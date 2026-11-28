#!/usr/bin/env bash
set -euo pipefail

image=hybridge:test
name=hybridge-image-test
port=${IMAGE_TEST_PORT:-18080}

docker build -t "$image" .

user=$(docker image inspect "$image" --format '{{.Config.User}}')
if [ "$user" != 65532:65532 ]; then
  echo "default user is '$user', want 65532:65532" >&2
  exit 1
fi

trap 'docker logs "$name"; docker rm -f "$name" >/dev/null' EXIT
# distroless/static has no dynamic loader, so this start also proves that the binary is static.
docker run -d --name "$name" \
  --user 12345:12345 --read-only --cap-drop ALL --security-opt no-new-privileges \
  -e HYBRIDGE__DISCORD__TOKEN=test -p "$port:8080" "$image"
curl -fsS --retry 10 --retry-connrefused --retry-delay 1 "localhost:$port/healthz/liveness"
echo
readiness=$(curl -s -o /dev/null -w '%{http_code}' "localhost:$port/healthz/readiness")
if [ "$readiness" != 503 ]; then
  echo "readiness returned $readiness, want 503" >&2
  exit 1
fi

docker stop --timeout 5 "$name" >/dev/null
code=$(docker inspect "$name" --format '{{.State.ExitCode}}')
if [ "$code" != 0 ]; then
  echo "exit code after SIGTERM is $code, want 0" >&2
  exit 1
fi
