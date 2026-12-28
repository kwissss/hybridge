#!/usr/bin/env bash
# Prints a live answer of the Hypixel API, read-only, with the API key of .env.
# Usage: scripts/hypixel-api.sh <player|status|profiles|guild> <player name or UUID> [jq filter]
#        scripts/hypixel-api.sh museum <SkyBlock profile ID> [jq filter]
#        scripts/hypixel-api.sh resources/<path, such as skyblock/election> [jq filter]
# A filter can use $uuid, for example '.profiles[].members[$uuid].leveling'.
set -euo pipefail
# A trace of the commands would show the key.
set +x

# Hypixel's API policy forbids that a coding agent makes requests or reads the answers. Claude Code
# sets CLAUDECODE in the commands that it runs.
if [[ -n ${CLAUDECODE:-} ]]; then
	echo "Hypixel's API policy does not allow a coding agent to run this. Ask the maintainer, see docs/agents/live-tests.md" >&2
	exit 2
fi

usage() {
	sed -n '/^# Usage:/,/^# A filter/s/^# //p' "$0" >&2
	exit 2
}

# Only the main checkout has .env.
env_file=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/.env
api=https://api.hypixel.net/v2
key=
uuid=

case ${1:-} in
player | status | profiles | guild | museum)
	[[ $# -ge 2 && $# -le 3 && $2 =~ ^[A-Za-z0-9_-]+$ ]] || usage
	key=$(sed -n 's/^HYBRIDGE__HYPIXEL__API_KEY=//p' "$env_file" | tail -n 1 | tr -d "\"'")
	if [[ -z $key ]]; then
		echo "$env_file needs HYBRIDGE__HYPIXEL__API_KEY" >&2
		exit 2
	fi
	uuid=${2//-/}
	if [[ $1 != museum && ! $uuid =~ ^[0-9a-f]{32}$ ]]; then
		uuid=$(curl --disable --fail-with-body --silent --show-error \
			"https://api.minecraftservices.com/minecraft/profile/lookup/name/$2" | jq --raw-output .id)
	fi
	case $1 in
	profiles) path="skyblock/profiles?uuid=$uuid" ;;
	museum) path="skyblock/museum?profile=$2" ;;
	guild) path="guild?player=$uuid" ;;
	*) path="$1?uuid=$uuid" ;;
	esac
	filter=${3:-.}
	;;
resources/*)
	[[ $# -le 2 ]] || usage
	path=$1
	filter=${2:-.}
	;;
*) usage ;;
esac

# The header comes from a file descriptor, so the key never shows in the process list. Without
# --disable, a "verbose" in ~/.curlrc would print it.
curl --disable --fail-with-body --silent --show-error \
	--header @<([[ -z $key ]] || printf 'API-Key: %s\n' "$key") "$api/$path" |
	jq --arg uuid "$uuid" "$filter"
