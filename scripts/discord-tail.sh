#!/usr/bin/env bash
# Prints the latest messages of a Discord channel as the bot sees them, read-only.
# Usage: scripts/discord-tail.sh <guild|officer|admin|channel-id> [count]
set -euo pipefail

env_file=.env
target=${1:?usage: scripts/discord-tail.sh <guild|officer|admin|channel-id> [count]}
count=${2:-10}

env_value() {
	sed -n "s/^$1=//p" "$env_file" | tail -n 1 | tr -d "\"'"
}

case $target in
guild) channel=$(env_value HYBRIDGE__DISCORD__GUILD_CHANNEL) ;;
officer) channel=$(env_value HYBRIDGE__DISCORD__OFFICER_CHANNEL) ;;
admin) channel=$(env_value HYBRIDGE__DISCORD__ADMIN_CHANNEL) ;;
*) channel=$target ;;
esac
token=$(env_value HYBRIDGE__DISCORD__TOKEN)
if [[ -z $channel || -z $token ]]; then
	echo "$env_file needs HYBRIDGE__DISCORD__TOKEN and the channel ID for $target" >&2
	exit 2
fi

# The header comes from a file descriptor, so the token never shows in the process list.
curl --fail-with-body --silent --show-error \
	--header @<(printf 'Authorization: Bot %s\n' "$token") \
	--header 'User-Agent: DiscordBot (https://github.com/kwissss/hybridge, 0)' \
	"https://discord.com/api/v10/channels/$channel/messages?limit=$count" |
	jq -r 'def hex: [recurse(if . >= 16 then (. / 16 | floor) else empty end) | . % 16]
			| reverse | map("0123456789ABCDEF"[.:. + 1]) | join("") | ("000000" + .)[-6:];
		reverse[] |
		"\(.timestamp[11:19]) \(.author.username)\(if .author.bot then " [bot]" else "" end): \(.content)",
		(.embeds[]? | "  embed #\(.color // 0 | hex) \(.author.name // .title // "")"
			+ (if .description then " | \(.description | gsub("\n"; " / "))" else "" end)
			+ (if .fields then (.fields | map(" | \(.name)=\(.value | gsub("\n"; " "))") | join("")) else "" end)),
		(if .reactions then "  reactions: \(.reactions | map("\(.emoji.name)\(if .me then "*" else "" end)") | join(" "))" else empty end)'
