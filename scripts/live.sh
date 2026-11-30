#!/usr/bin/env bash
# Runs the bridge against real Hypixel and Discord with the accounts in .env.
# Usage: scripts/live.sh start [image] | stop | log [lines] | metrics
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
	if [[ $image == hybridge:live ]]; then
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
		--env HYBRIDGE__METRICS__PORT=9090 --read-only --cap-drop ALL \
		--volume hybridge-config:/config \
		--publish 127.0.0.1:8080:8080 --publish 127.0.0.1:9090:9090 \
		"$image" >/dev/null
	for _ in $(seq 60); do
		if [[ $(docker container inspect --format '{{.State.Running}}' "$name") != true ]]; then
			echo "the bridge exited, see: scripts/live.sh log" >&2
			exit 1
		fi
		if curl --silent localhost:8080/health | grep --quiet '"ready":true'; then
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
*)
	echo "usage: scripts/live.sh start [image] | stop | log [lines] | metrics" >&2
	exit 2
	;;
esac
