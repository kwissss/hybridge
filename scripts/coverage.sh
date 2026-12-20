#!/usr/bin/env bash
# Usage: scripts/coverage.sh [all]. Without "all", the report covers only src/bridge, src/config, and src/store.
set -euo pipefail

ignore='(^|/)tests(/|\.rs$)|_tests\.rs$'
if [[ ${1:-} != all ]]; then
	for path in src/*; do
		name=${path#src/}
		case $name in
		bridge | config | config.rs | store | store.rs) ;;
		*) ignore+="|/src/${name//./\\.}(/|$)" ;;
		esac
	done
fi

cargo llvm-cov nextest --locked --branch --no-report
cargo llvm-cov report --branch --ignore-filename-regex "$ignore"
cargo llvm-cov report --branch --ignore-filename-regex "$ignore" --html
echo "coverage report: target/llvm-cov/html/index.html"
