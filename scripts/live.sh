#!/usr/bin/env bash
# Runs the bridge against real Hypixel and Discord with the accounts in .env.
# Usage: scripts/live.sh start [--volume <name>] [--without-members-intent] [--test-webhook]
#                             [--test-player <name>] [--trace] [image | --patch <file>]
#        scripts/live.sh volume [--other-bot] <new volume> <image> [<source volume>]
#        scripts/live.sh stop | reconnect | log [lines] | game <line>... | metrics | db <sql>
# --patch builds from a temporary copy of the repo with a unified diff applied, for a throwaway
# change such as a test line. The repo itself stays as it is.
# --without-members-intent runs the bot of LIVE_TOKEN_WITHOUT_MEMBERS_INTENT. Give it a volume of its
# own, because each bot has its own emojis and the database records them.
# --test-webhook lets the bridge read the messages of scripts/live-webhook.sh say as a member's.
# It also turns on raw commands, so that game sends its lines into the game as they are, such as
# 'g online', 3 seconds apart, and shows the log of that time. Admins then have /raw too.
# --test-player links that webhook to a Minecraft account, such as the bridge account, which is in the
# guild. Without it, --test-webhook takes such a link away.
# --trace sends the traces to the Jaeger container, for scripts/live-traces.py.
# reconnect closes the connection to Hypixel from outside, so the bridge sees a lost connection and
# logs in again, and shows the log of that time. Discord stays connected.
# volume makes a volume with a new database from the image, and copies the Microsoft login and the
# emoji records from the source volume, hybridge-config by default. --other-bot leaves the emoji
# records out, for a new volume that another bot than the source's will use. A login can change while
# a bridge runs, so only the volume that ran last has the newest one.
set -euo pipefail

name=hybridge-live
# Holds the saved logs, the bot and the volume of the last start for live:discord and live:db, and
# the time of the last start with --trace for live:traces.
state=${XDG_STATE_HOME:-$HOME/.local/state}/hybridge-live
# Only the main checkout has .env.
env_file=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/.env

usage() {
	sed -n '/^# Usage:/,/ db <sql>$/s/^# //p' "$0" >&2
	exit 2
}

env_value() {
	sed -n "s/^$1=//p" "$env_file" | tail -n 1 | tr -d "\"'"
}

# Docker makes a missing volume without a word, so a typing mistake would start an empty bridge.
need_volume() {
	if ! docker volume inspect "$1" >/dev/null 2>&1; then
		echo "there is no volume $1, make it with: scripts/live.sh volume" >&2
		exit 2
	fi
}

# Runs SQL from standard input. The arguments are the docker options and then the database.
sqlite() {
	docker build --quiet --tag hybridge:sqlite - >/dev/null <<-'EOF'
		FROM alpine:3
		RUN apk add --no-cache sqlite
	EOF
	docker run --rm --interactive --network none "${@:1:$#-1}" hybridge:sqlite sqlite3 "${@: -1}"
}

player_uuid() {
	local answer status
	# set -e does not reach into the $() of the caller, and an answer cut off here still has status 200.
	answer=$(curl --silent --show-error --max-time 10 --write-out '\n%{http_code}' \
		"https://api.minecraftservices.com/minecraft/profile/lookup/name/$1") || exit
	status=${answer##*$'\n'}
	if [[ $status == 404 ]]; then
		echo "Mojang knows no player $1" >&2
		exit 2
	elif [[ $status != 200 ]]; then
		echo "Mojang answered with status $status, try again later" >&2
		exit 1
	fi
	jq --exit-status --raw-output '.id | if test("^[0-9a-f]{32}$") then . else error("not a UUID") end' \
		<<<"${answer%$'\n'*}"
}

# The bridge reads the links at its start and keeps them in memory, so it must not run. An empty
# uuid only takes the link away.
link_test_webhook() {
	local volume=$1 webhook=$2 uuid=$3 database linked
	# sqlite3 would make a missing database as root, and the bridge could not write to it.
	database=$(docker run --rm --network none --volume "$volume:/config" alpine:3 \
		sh -c 'if [ -s /config/hybridge.db ]; then echo yes; else echo no; fi')
	if [[ $database == no ]]; then
		[[ -n $uuid ]] || return 0
		echo "the volume $volume has no database yet, start the bridge once without --test-player" >&2
		exit 2
	fi
	# A player has one link, so the link of a real member stays as it is, and then the webhook keeps
	# its old link too.
	linked=$(
		sqlite --volume "$volume:/config" /config/hybridge.db <<-EOF
			.bail on
			BEGIN;
			DELETE FROM links WHERE discord = $webhook
			AND NOT EXISTS (SELECT 1 FROM links WHERE uuid = '$uuid' AND discord != $webhook);
			INSERT INTO links (discord, uuid) SELECT $webhook, '$uuid'
			WHERE '$uuid' != '' AND NOT EXISTS (SELECT 1 FROM links WHERE uuid = '$uuid');
			SELECT changes();
			COMMIT;
		EOF
	)
	if [[ -n $uuid && $linked == 0 ]]; then
		echo "the player of --test-player is linked to a Discord member already" >&2
		exit 2
	fi
}

stop() {
	# docker stop sends SIGTERM, so the bridge posts its waiting lines and the offline notice.
	if docker container inspect "$name" >/dev/null 2>&1; then
		docker stop "$name" >/dev/null
		local log
		log=$state/$(date +%Y%m%d-%H%M%S).log
		# The log can hold names and chat lines.
		(
			umask 077
			mkdir -p "$state"
			docker logs "$name" >"$log" 2>&1
		)
		echo "log: $log"
		docker rm "$name" >/dev/null
	fi
}

need_bridge() {
	if ! docker container inspect "$name" >/dev/null 2>&1; then
		echo "no live bridge, start it with: scripts/live.sh start. The logs of earlier runs are in $state" >&2
		exit 1
	fi
}

# The arguments go to docker logs.
show_log() {
	docker logs "$@" "$name" 2>&1 |
		jq --raw-output --unbuffered 'select(
			.level == "WARN" or .level == "ERROR"
			or (.fields.message | IN("chat line", "sending a command", "alert", "readiness changed", "shutting down"))
			or (.fields.message == "Discord request" and (.fields.status | startswith("2") | not))
		) | select((.fields.message | tostring | contains("WrongType")) | not)
		| "\(.timestamp[11:23]) \(.level) \(.fields.message): \(.fields.line // .fields.command // .fields.alert // .fields.ready // .fields.reason // .fields.error // .fields.errors
			// (.fields | select(.route) | "\(.method) \(.route) \(.status)") // "")"'
}

case ${1:-} in
start)
	shift
	image=hybridge:live
	patch_file=
	volume=hybridge-config
	bot=HYBRIDGE__DISCORD__TOKEN
	test_webhook=false
	test_player=
	test_uuid=
	trace=false
	options=()
	while [[ $# -gt 0 ]]; do
		case $1 in
		--volume)
			volume=${2:?usage: scripts/live.sh start --volume <name>}
			need_volume "$volume"
			shift
			;;
		--without-members-intent) bot=LIVE_TOKEN_WITHOUT_MEMBERS_INTENT ;;
		--test-webhook) test_webhook=true ;;
		--test-player)
			test_player=${2:?usage: scripts/live.sh start --test-webhook --test-player <name>}
			shift
			;;
		--trace)
			trace=true
			# The name jaeger resolves only on a network that a person made.
			network=$(docker inspect --format '{{if .State.Running}}{{range $name, $_ := .NetworkSettings.Networks}}{{println $name}}{{end}}{{end}}' jaeger 2>/dev/null |
				grep --extended-regexp --invert-match '^(bridge|host|none)?$' | head -n 1 || true)
			if [[ -z $network ]]; then
				echo "no running container jaeger on a network of its own, start it, or make it with: docker run --detach --name jaeger --network <network> --publish 127.0.0.1:16686:16686 jaegertracing/jaeger" >&2
				exit 2
			fi
			options+=(--network "$network" --env OTEL_EXPORTER_OTLP_TRACES_ENDPOINT=http://jaeger:4318/v1/traces)
			;;
		--patch)
			patch_file=$(realpath "${2:?usage: scripts/live.sh start --patch <file>}")
			shift
			;;
		-*) usage ;;
		*) image=$1 ;;
		esac
		shift
	done
	if [[ -n $test_player ]] && ! [[ $test_webhook == true && $test_player =~ ^[A-Za-z0-9_]{1,16}$ ]]; then
		usage
	fi
	token=$(env_value "$bot")
	if [[ -z $token ]]; then
		echo "$env_file needs $bot" >&2
		exit 2
	fi
	# Before the stop, so that a typing mistake leaves a running bridge alone.
	if [[ -n $test_player ]]; then
		test_uuid=$(player_uuid "$test_player")
	fi
	if [[ -n $patch_file ]]; then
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
	mkdir -p "$state"
	echo "$bot" >"$state/bot"
	echo "$volume" >"$state/volume"
	if [[ $trace == true ]]; then
		# Whole seconds would include the last spans of a bridge that this start replaced.
		date --utc +%FT%T.%NZ >"$state/traced"
	fi
	if [[ $test_webhook == true ]]; then
		webhook=$("$(dirname "$0")/live-webhook.sh" id)
		options+=(--env "HYBRIDGE__DEBUG__TEST_WEBHOOK=$webhook" --env HYBRIDGE__DEBUG__RAW_COMMANDS=true)
		link_test_webhook "$volume" "$webhook" "$test_uuid"
	fi
	# live:log shows chat lines, sends, and Discord requests, which the bridge logs at debug level.
	log_level=$(env_value RUST_LOG)
	log_level=${log_level:-info,hybridge::minecraft=debug},hybridge::discord::http=debug
	# The published port and live:metrics expect the default metrics port.
	# An --env without a value takes it from the environment, so the token never shows in the
	# process list.
	HYBRIDGE__DISCORD__TOKEN=$token RUST_LOG=$log_level \
		docker run --detach --name "$name" --env-file "$env_file" \
		--env HYBRIDGE__DISCORD__TOKEN --env RUST_LOG \
		"${options[@]}" --env HYBRIDGE__METRICS__PORT=9090 --read-only --tmpfs /tmp --cap-drop ALL \
		--volume "$volume:/config" \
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
volume)
	shift
	emojis=true
	if [[ ${1:-} == --other-bot ]]; then
		emojis=false
		shift
	fi
	[[ $# -eq 2 || $# -eq 3 ]] || usage
	volume=$1
	image=$2
	source=${3:-hybridge-config}
	need_volume "$source"
	if docker volume inspect "$volume" >/dev/null 2>&1; then
		echo "the volume $volume already exists" >&2
		exit 2
	fi
	container=
	trap '[[ -z $container ]] || docker rm --force "$container" >/dev/null; docker volume rm "$volume" >/dev/null' EXIT
	docker volume create "$volume" >/dev/null
	# Without a network, the bridge makes its database but asks nobody on Discord for a login.
	container=$(docker run --detach --network none --read-only --tmpfs /tmp --cap-drop ALL \
		--env HYBRIDGE__DISCORD__TOKEN=none --volume "$volume:/config" "$image")
	# A stop before the bridge listens would leave a run in the database that looks like a crash.
	for _ in $(seq 30); do
		if grep --quiet '"listening"' <<<"$(docker logs "$container" 2>&1)"; then
			listening=true
			break
		fi
		sleep 1
	done
	if [[ -z ${listening:-} ]]; then
		docker logs "$container" >&2
		echo "$image did not start" >&2
		exit 1
	fi
	docker stop "$container" >/dev/null
	{
		echo ".bail on"
		echo "ATTACH '/source/hybridge.db' AS source;"
		echo "BEGIN;"
		echo "INSERT INTO microsoft_token (id, token) SELECT id, token FROM source.microsoft_token;"
		echo "SELECT 'Microsoft logins: ' || changes();"
		if [[ $emojis == true ]]; then
			echo "INSERT INTO mark_art (emoji, art) SELECT emoji, art FROM source.mark_art;"
			echo "SELECT 'mark emojis: ' || changes();"
			echo "INSERT INTO head_art (emoji, art, checked) SELECT emoji, art, checked FROM source.head_art;"
			echo "SELECT 'head emojis: ' || changes();"
		fi
		echo "COMMIT;"
	} | sqlite --volume "$volume:/config" --volume "$source:/source:ro" /config/hybridge.db
	docker rm "$container" >/dev/null
	trap - EXIT
	;;
stop)
	stop
	;;
reconnect)
	need_bridge
	# Building the image first keeps the time of the package download out of the log.
	docker build --quiet --tag hybridge:ss - >/dev/null <<-'EOF'
		FROM alpine:3
		RUN apk add --no-cache iproute2-ss
	EOF
	since=$(date --utc +%FT%T.%NZ)
	closed=$(docker run --rm --network "container:$name" --cap-add NET_ADMIN hybridge:ss \
		ss --no-header --kill --tcp dport = :25565)
	if [[ -z $closed ]]; then
		echo "no connection to Hypixel was open, or the kernel cannot close one from outside" >&2
		exit 1
	fi
	# The bridge sends limbo first after each login. Its readiness also needs Discord.
	for _ in $(seq 60); do
		if docker logs --since "$since" "$name" 2>&1 |
			jq --exit-status --slurp 'any(.[]; .fields.message == "sending a command" and .fields.line == "limbo")' >/dev/null; then
			# The online line goes out 2 seconds after the login.
			sleep 5
			show_log --since "$since"
			exit 0
		fi
		sleep 1
	done
	show_log --since "$since"
	echo "the bridge did not log in again within 60 seconds" >&2
	exit 1
	;;
log)
	need_bridge
	show_log | tail -n "${2:-40}"
	;;
game)
	shift
	[[ $# -gt 0 ]] || usage
	for line in "$@"; do
		# Discord cuts the space at the end of "/raw ", and the bridge would relay the rest.
		[[ $line == *[![:space:]]* ]] || usage
	done
	# A bridge that does not know raw lines from the webhook would write them into guild chat.
	if [[ $(docker container inspect --format '{{.State.Running}}' "$name" 2>/dev/null) != true ]] ||
		! docker logs "$name" 2>&1 | grep 'the test webhook can send raw lines into the game' >/dev/null; then
		echo "live:game needs a running bridge of this version or later, start it with: scripts/live.sh start --test-webhook" >&2
		exit 1
	fi
	since=$(date --utc +%FT%T.%NZ)
	"$(dirname "$0")/live-webhook.sh" say "${@/#//raw }"
	show_log --since "$since"
	# The bridge sends lines of its own too, so only the raw ones count, each with one INFO entry.
	sent=$(docker logs --since "$since" "$name" 2>&1 |
		jq --slurp 'map(select(.level == "INFO" and .fields.message == "sending a command"
			and .span."hybridge.minecraft.command" == "raw")) | length')
	if ((sent < $#)); then
		echo "the bridge did not send every line, see the reason with: mise run live:discord log" >&2
		exit 1
	fi
	;;
metrics)
	curl --silent localhost:9090/metrics | grep --invert-match '^#'
	;;
db)
	# The bridge keeps its state in memory and writes whole tables, so stop it before a write.
	sql=${2:?usage: scripts/live.sh db <sql>}
	volume=$(cat "$state/volume" 2>/dev/null || echo hybridge-config)
	echo "volume: $volume" >&2
	printf '%s\n' "$sql" | sqlite --volume "$volume:/config" /config/hybridge.db
	;;
*)
	usage
	;;
esac
