#!/usr/bin/env bash
set -euo pipefail

image=${1:-hybridge:test}
name=image-test-${image//[^a-zA-Z0-9_.-]/-}

user=$(docker image inspect "$image" --format '{{.Config.User}}')
if [ "$user" != 65532:65532 ]; then
	echo "default user is '$user', want 65532:65532" >&2
	exit 1
fi

binary=$(mktemp)
copy=$(docker create "$image")
docker cp -q "$copy:/hybridge" "$binary"
docker rm "$copy" >/dev/null
if ! grep -Eq 'statically linked|static-pie linked' <<<"$(file "$binary")"; then
	file "$binary" >&2
	echo "the binary is not static" >&2
	exit 1
fi
rm -f "$binary"

cleanup() {
	local code=$?
	if [ "$code" != 0 ]; then
		docker logs "$name" || true
	fi
	docker rm -f "$name" >/dev/null 2>&1 || true
}
docker rm -f "$name" >/dev/null 2>&1 || true
trap cleanup EXIT
docker run -d --name "$name" \
	--user 12345:12345 --read-only --cap-drop ALL --security-opt no-new-privileges \
	--tmpfs /config:uid=12345,gid=12345,mode=0700 \
	-e HYBRIDGE__DISCORD__TOKEN=test -e HYBRIDGE__DISCORD__GUILD_CHANNEL=1 -p 127.0.0.1::8080 -p 127.0.0.1::9090 "$image"
# Docker picks free host ports, so image tests in other worktrees can run at the same time.
health=$(docker port "$name" 8080/tcp | head -n 1)
metrics_port=$(docker port "$name" 9090/tcp | head -n 1)
curl -fsS --retry 10 --retry-all-errors --retry-delay 1 "$health/healthz/liveness"
echo
readiness=$(curl -s -o /dev/null -w '%{http_code}' "$health/healthz/readiness")
if [ "$readiness" != 503 ]; then
	echo "readiness returned $readiness, want 503" >&2
	exit 1
fi

metrics=$(curl -fsS -w '\n%{content_type}' "$metrics_port/metrics")
case "$(tail -n 1 <<<"$metrics")" in
"text/plain; version=0.0.4"*) ;;
*)
	echo "metrics content type is '$(tail -n 1 <<<"$metrics")', want text/plain; version=0.0.4" >&2
	exit 1
	;;
esac
if ! grep -Eq '^hybridge_build_info\{(.*,)?version="[^"]+"(,.*)?\} 1$' <<<"$metrics"; then
	echo "metrics have no hybridge_build_info sample:" >&2
	echo "$metrics" >&2
	exit 1
fi
if ! grep -Eq '^target_info\{(.*,)?service_name="hybridge"(,.*)?\} 1$' <<<"$metrics"; then
	echo "metrics have no target_info sample with service_name=\"hybridge\":" >&2
	echo "$metrics" >&2
	exit 1
fi

docker stop --timeout 5 "$name" >/dev/null
code=$(docker inspect "$name" --format '{{.State.ExitCode}}')
if [ "$code" != 0 ]; then
	echo "exit code after SIGTERM is $code, want 0" >&2
	exit 1
fi
