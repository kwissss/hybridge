#!/usr/bin/env python3
"""Print the traces of the last scripts/live.sh start --trace as trees.

Usage: scripts/live-traces.py [<span name>]

Equal trees show once with their number, without times and with the spans of one parent in
alphabetical order, because work of different queues starts in any order. So diff can compare two
builds. With a span name, each trace that has such a span shows on its own, in order of time and
with durations.
"""

import collections
import datetime
import json
import os
import pathlib
import sys
import urllib.error
import urllib.parse
import urllib.request

LIMIT = 1000


def read_spans() -> list[dict]:
    home = os.environ.get("XDG_STATE_HOME") or pathlib.Path.home() / ".local/state"
    traced = pathlib.Path(home) / "hybridge-live/traced"
    if not traced.exists():
        sys.exit("no traced run yet, start one with: scripts/live.sh start --trace")
    query = urllib.parse.urlencode(
        {
            "query.service_name": "hybridge",
            "query.start_time_min": traced.read_text().strip(),
            "query.start_time_max": datetime.datetime.now(datetime.UTC).isoformat(),
            "query.num_traces": LIMIT,
        }
    )
    url = f"http://127.0.0.1:16686/api/v3/traces?{query}"
    try:
        with urllib.request.urlopen(url, timeout=20) as answer:
            found = json.load(answer)["result"]["resourceSpans"]
    except urllib.error.HTTPError as error:
        if error.code == 404:
            sys.exit("Jaeger has no traces of the last traced run")
        sys.exit(f"Jaeger answered {error.code}")
    except OSError as error:
        sys.exit(f"cannot reach Jaeger: {error}")
    scopes = [scope for resource in found for scope in resource["scopeSpans"]]
    return [span for scope in scopes for span in scope["spans"]]


def main() -> None:
    wanted = sys.argv[1] if len(sys.argv) > 1 else None
    spans = sorted(read_spans(), key=lambda span: int(span["startTimeUnixNano"]))
    known = {span["spanId"] for span in spans}
    children = collections.defaultdict(list)
    roots = []
    for span in spans:
        parent = span.get("parentSpanId")
        (children[parent] if parent in known else roots).append(span)

    def tree(span: dict, depth: int = 0) -> str:
        line = "  " * depth + span["name"]
        if wanted:
            took = int(span["endTimeUnixNano"]) - int(span["startTimeUnixNano"])
            line += f" {took / 1e6:.0f} ms"
        if span.get("status", {}).get("code") in (2, "STATUS_CODE_ERROR"):
            line += " (error)"
        below = [tree(child, depth + 1) for child in children[span["spanId"]]]
        return "\n".join([line, *(below if wanted else sorted(below))])

    if wanted:
        traces = {span["traceId"] for span in spans if span["name"] == wanted}
        if not traces:
            sys.exit(f"no span has the name {wanted}")
        for root in roots:
            if root["traceId"] in traces:
                print(tree(root), end="\n\n")
    else:
        counted = collections.Counter(tree(root) for root in roots)
        for text, count in sorted(counted.items()):
            print(f"{text}\n  = {count} times\n")
    if len({span["traceId"] for span in spans}) >= LIMIT:
        print(f"only {LIMIT} traces are shown", file=sys.stderr)


if __name__ == "__main__":
    main()
