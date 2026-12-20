#!/usr/bin/env python3
"""Check that the chart refuses unsafe values through Helm's public interface."""

import subprocess
from pathlib import Path

chart = Path(__file__).resolve().parents[1] / "charts/hybridge"
base = ["helm", "template", "hybridge", str(chart)]
secret = ["discord.existingSecret=hybridge"]
cases = [
    ("a missing token Secret", [], "existingSecret"),
    ("two bridges for one account", [*secret, "replicaCount=2"], "replicaCount"),
    (
        "discarding an existing claim",
        [*secret, "persistence.enabled=false", "persistence.existingClaim=keep"],
        "existingClaim",
    ),
    (
        "the token as a plain value",
        [*secret, "env.HYBRIDGE__DISCORD__TOKEN=x"],
        "HYBRIDGE__DISCORD__TOKEN",
    ),
    (
        "a variable that is no setting",
        [*secret, "env.DISCORD_TOKEN=x"],
        "DISCORD_TOKEN",
    ),
    ("metrics on the health port", [*secret, "metrics.port=8080"], "port"),
    (
        "an incomplete data source",
        [*secret, "persistence.dataSourceRef.kind=Restore"],
        "dataSourceRef",
    ),
    (
        "a data source for an existing claim",
        [
            *secret,
            "persistence.existingClaim=keep",
            "persistence.dataSourceRef.kind=Restore",
            "persistence.dataSourceRef.name=keep",
        ],
        "dataSourceRef",
    ),
    (
        "a data source for an emptyDir",
        [
            *secret,
            "persistence.enabled=false",
            "persistence.dataSourceRef.kind=Restore",
            "persistence.dataSourceRef.name=keep",
        ],
        "dataSourceRef",
    ),
    ("an unknown controller type", [*secret, "controller.type=daemonset"], "type"),
    ("an unknown value", [*secret, "replicas=1"], "replicas"),
]
for name, values, field in cases:
    args = [*base]
    for value in values:
        args.extend(["--set", value])
    rendered = subprocess.run(args, text=True, capture_output=True, check=False)
    assert rendered.returncode != 0 and field in rendered.stderr, (
        name,
        rendered.stdout,
        rendered.stderr,
    )
    print(f"Rejected {name}")
