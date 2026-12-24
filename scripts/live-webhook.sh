#!/usr/bin/env bash
# Posts in the guild channel of the live bridge as a member, through a webhook of its own that
# HYBRIDGE__DEBUG__TEST_WEBHOOK names.
# Usage: scripts/live-webhook.sh id
#        scripts/live-webhook.sh say <message>...
# id prints the ID of the webhook, and makes the webhook if the channel has none.
set -euo pipefail

name="hybridge tester"
api=https://discord.com/api/v10
state=${XDG_STATE_HOME:-$HOME/.local/state}/hybridge-live
# Only the main checkout has .env.
env_file=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/.env

usage() {
	sed -n '/^# Usage:/,/ say /s/^# //p' "$0" >&2
	exit 2
}

env_value() {
	sed -n "s/^$1=//p" "$env_file" | tail -n 1 | tr -d "\"'"
}

bot=$(cat "$state/bot" 2>/dev/null || echo HYBRIDGE__DISCORD__TOKEN)
token=$(env_value "$bot")
channel=$(env_value HYBRIDGE__DISCORD__GUILD_CHANNEL)
if [[ -z $token || -z $channel ]]; then
	echo "$env_file needs $bot and HYBRIDGE__DISCORD__GUILD_CHANNEL" >&2
	exit 2
fi

# The header comes from a file descriptor, so the token never shows in the process list.
discord() {
	curl --fail-with-body --silent --show-error \
		--header @<(printf 'Authorization: Bot %s\n' "$token") \
		--header 'User-Agent: DiscordBot (https://github.com/kwissss/hybridge, 0)' \
		--header 'Content-Type: application/json' "$@"
}

# The webhook as JSON, or nothing.
find_webhook() {
	discord "$api/channels/$channel/webhooks" |
		jq --compact-output --arg name "$name" 'map(select(.name == $name and .token)) | first // empty'
}

case ${1:-} in
id)
	webhook=$(find_webhook)
	if [[ -z $webhook ]]; then
		webhook=$(discord --data "$(jq --null-input --arg name "$name" '{name: $name}')" \
			"$api/channels/$channel/webhooks")
	fi
	jq --raw-output .id <<<"$webhook"
	;;
say)
	shift
	[[ $# -gt 0 ]] || usage
	webhook=$(find_webhook)
	if [[ -z $webhook ]]; then
		echo "there is no test webhook, run: scripts/live.sh start --test-webhook" >&2
		exit 1
	fi
	for message in "$@"; do
		# The URL holds the webhook's token, so it stays out of the process list too.
		jq --null-input --arg content "$message" '{content: $content, allowed_mentions: {parse: []}}' |
			curl --fail-with-body --silent --show-error --output /dev/null \
				--header 'Content-Type: application/json' --data @- \
				--config <(jq --raw-output --arg api "$api" \
					'"url = \"\($api)/webhooks/\(.id)/\(.token)\""' <<<"$webhook")
		sleep 3
	done
	;;
*)
	usage
	;;
esac
