#!/usr/bin/env bash
# Prints the latest messages of a Discord channel, read-only, as the bot of the last live:start
# sees them.
# Usage: scripts/discord-tail.sh <guild|officer|log|dm:<user-id>|channel-id> [count]
set -euo pipefail

# Only the main checkout has .env.
env_file=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/.env
target=${1:?usage: scripts/discord-tail.sh <guild|officer|log|dm:<user-id>|channel-id> [count]}
count=${2:-10}

env_value() {
	sed -n "s/^$1=//p" "$env_file" | tail -n 1 | tr -d "\"'"
}

bot=$(cat "${XDG_STATE_HOME:-$HOME/.local/state}/hybridge-live/bot" 2>/dev/null || echo HYBRIDGE__DISCORD__TOKEN)
token=$(env_value "$bot")
if [[ -z $token ]]; then
	echo "$env_file needs $bot" >&2
	exit 2
fi

# The header comes from a file descriptor, so the token never shows in the process list.
discord() {
	curl --fail-with-body --silent --show-error \
		--header @<(printf 'Authorization: Bot %s\n' "$token") \
		--header 'User-Agent: DiscordBot (https://github.com/kwissss/hybridge, 0)' \
		"$@"
}

case $target in
guild) channel=$(env_value HYBRIDGE__DISCORD__GUILD_CHANNEL) ;;
officer) channel=$(env_value HYBRIDGE__DISCORD__OFFICER_CHANNEL) ;;
log) channel=$(env_value HYBRIDGE__DISCORD__LOG_CHANNEL) ;;
# Discord returns the existing DM channel of the bot and the member, so this creates nothing new.
dm:*)
	channel=$(discord --request POST --header 'Content-Type: application/json' \
		--data "{\"recipient_id\":\"${target#dm:}\"}" \
		https://discord.com/api/v10/users/@me/channels | jq -r .id)
	;;
*) channel=$target ;;
esac
if [[ -z $channel ]]; then
	echo "$env_file needs the channel ID for $target" >&2
	exit 2
fi

discord "https://discord.com/api/v10/channels/$channel/messages?limit=$count" |
	jq -r 'def hex: [recurse(if . >= 16 then (. / 16 | floor) else empty end) | . % 16]
			| reverse | map("0123456789ABCDEF"[.:. + 1]) | join("") | ("000000" + .)[-6:];
		reverse[] |
		"\(.timestamp[11:19]) \(.author.username)\(if .author.bot then " [bot]" else "" end): \(.content)",
		(.embeds[]? | "  embed #\(.color // 0 | hex) \(.author.name // .title // "")"
			+ (if .description then " | \(.description | gsub("\n"; " / "))" else "" end)
			+ (if .fields then (.fields | map(" | \(.name)=\(.value | gsub("\n"; " "))") | join("")) else "" end)),
		(.components[]? | .. | objects | select(.type == 10) | "  text | \(.content | gsub("\n"; " / "))"),
		(if .reactions then "  reactions: \(.reactions | map("\(.emoji.name)\(if .me then "*" else "" end)") | join(" "))" else empty end)'
