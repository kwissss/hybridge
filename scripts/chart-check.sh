#!/usr/bin/env bash
# Lints and tests the Helm chart, and checks that its README matches values.yaml.
set -euo pipefail

chart=charts/hybridge
unittest_version=v1.2.1
# The plugin stays in the project, so the check changes no global Helm setup.
export HELM_PLUGINS="${HELM_PLUGINS:-$PWD/.helm-plugins}"
if ! helm unittest --help >/dev/null 2>&1; then
	helm plugin install https://github.com/helm-unittest/helm-unittest --version "$unittest_version" --verify=false >/dev/null
fi

helm lint --strict "$chart" --set discord.existingSecret=hybridge
helm unittest --strict "$chart"
python3 -I scripts/check-chart-values.py
helm-docs --chart-search-root charts
if ! git diff --exit-code -- "$chart/README.md"; then
	echo "chart check: $chart/README.md is out of date. Run mise run chart and commit the README." >&2
	exit 1
fi
