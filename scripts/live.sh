#!/usr/bin/env bash
# Runs the bridge against real Hypixel and Discord with the accounts in .env.
# Usage: scripts/live.sh start [image | --patch <file>] | stop | log [lines] | metrics | db <sql>
# --patch builds from a temporary copy of the repo with a unified diff applied, for a throwaway
# change such as a test line. The repo itself stays as it is.
set -euo pipefail

name=hybridge-live

stop() {
	# docker stop sends SIGTERM, so the bridge posts its waiting lines and the offline notice.
	if docker container inspect "$name" >/dev/null 2>&1; then
		docker stop "$name" >/dev/null
		docker rm "$name" >/dev/null
	fi
}

case ${1:-} in
start)
	image=${2:-hybridge:live}
	if [[ $image == --patch ]]; then
		patch_file=$(realpath "${3:?usage: scripts/live.sh start --patch <file>}")
		copy=$(mktemp -d)
		trap 'rm -rf "$copy"' EXIT
		git ls-files --cached --others --exclude-standard -z |
			rsync --archive --from0 --files-from=- ./ "$copy/"
		(cd "$copy" && git apply "$patch_file")
		docker build --quiet --tag hybridge:live "$copy" >/dev/null
		image=hybridge:live
	elif [[ $image == hybridge:live ]]; then
		docker build --quiet --tag hybridge:live . >/dev/null
	fi
	stop
	# live:log shows chat lines and sends, which the bridge logs at debug level.
	log_level=()
	if ! grep --quiet '^RUST_LOG=' .env; then
		log_level=(--env "RUST_LOG=info,hybridge::minecraft=debug")
	fi
	# The published port and live:metrics expect the default metrics port.
	docker run --detach --name "$name" --env-file .env "${log_level[@]}" \
		--env HYBRIDGE__METRICS__PORT=9090 --read-only --tmpfs /tmp --cap-drop ALL \
		--volume hybridge-config:/config \
		--publish 127.0.0.1:8080:8080 --publish 127.0.0.1:9090:9090 \
		"$image" >/dev/null
	for _ in $(seq 60); do
		if [[ $(docker container inspect --format '{{.State.Running}}' "$name") != true ]]; then
			echo "the bridge exited, see: scripts/live.sh log" >&2
			exit 1
		fi
		if grep --quiet '"ready":true' <<<"$(curl --silent localhost:8080/health)"; then
			curl --silent localhost:8080/health
			echo
			exit 0
		fi
		sleep 1
	done
	echo "not ready after 60 seconds, see: scripts/live.sh log" >&2
	exit 1
	;;
stop)
	stop
	;;
log)
	docker logs "$name" 2>&1 |
		jq --raw-output --unbuffered 'select(
			.level == "WARN" or .level == "ERROR"
			or (.fields.message | IN("chat line", "sending a command", "alert", "readiness changed", "shutting down"))
		) | select((.fields.message | tostring | contains("WrongType")) | not)
		| "\(.timestamp[11:23]) \(.level) \(.fields.message): \(.fields.line // .fields.command // .fields.alert // .fields.ready // .fields.reason // .fields.error // .fields.errors // "")"' |
		tail -n "${2:-40}"
	;;
metrics)
	curl --silent localhost:9090/metrics | grep --invert-match '^#'
	;;
db)
	# The bridge keeps its state in memory and writes whole tables, so stop it before a write.
	sql=${2:?usage: scripts/live.sh db <sql>}
	printf '%s\n' "$sql" |
		docker run --rm --interactive --volume hybridge-config:/config alpine:3 \
			sh -c 'apk add --quiet sqlite >/dev/null && sqlite3 /config/hybridge.db'
	;;
*)
	echo "usage: scripts/live.sh start [image | --patch <file>] | stop | log [lines] | metrics | db <sql>" >&2
	exit 2
	;;
esac
