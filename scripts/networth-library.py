#!/usr/bin/env python3
"""Check or update the files of skyhelper-networth in assets/skyhelper-networth.

Usage: scripts/networth-library.py [update]

Without an argument it fails when the files are not the unchanged ones of VERSION. It needs no
network. With `update` it fetches VERSION from npm, writes the files that the calculation of a
profile needs, and writes the totals that the tests expect with the library on Node.js. It names
each file that src/networth/host.js replaces and that has changed in the library.
"""

import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

# Renovate raises it, and then `mise run networth:update` has to run on its branch.
VERSION = "2.14.0"

ROOT = pathlib.Path(__file__).resolve().parent.parent
FOLDER = ROOT / "assets/skyhelper-networth"
MANIFEST = "manifest.json"
START = "calculators/ProfileNetworthCalculator.js"
# src/networth/host.js has its own version of these, because they need Node.js or the network.
REPLACED = {"helper/decode.js", "helper/prices.js", "managers/NetworthManager.js"}
# src/networth/host.js has a stand-in for each of these modules of Node.js.
STAND_INS = {"fs", "path"}
REQUIRE = re.compile(r"\brequire\(\s*['\"]([^'\"]+)['\"]\s*\)")


def needed(package: pathlib.Path) -> list[str]:
    """The files that the calculation of a profile loads, without the replaced ones."""
    found: set[str] = set()
    waiting = [START]
    while waiting:
        path = waiting.pop()
        if path in found or path in REPLACED:
            continue
        found.add(path)
        for name in REQUIRE.findall((package / path).read_text()):
            if name in STAND_INS:
                continue
            if not name.startswith("."):
                sys.exit(
                    f"{path} needs {name}, which src/networth/host.js does not have"
                )
            file = (package / path).parent / name
            if not file.is_file():
                file = file.with_name(file.name + ".js")
            waiting.append(str(file.resolve().relative_to(package.resolve())))
    return sorted(found)


def digest(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def update() -> None:
    with tempfile.TemporaryDirectory() as folder:
        install = [
            "npm",
            "install",
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
            "--prefix",
        ]
        subprocess.run([*install, folder, f"skyhelper-networth@{VERSION}"], check=True)
        modules = pathlib.Path(folder, "node_modules")
        package = modules / "skyhelper-networth"
        lock = json.loads(pathlib.Path(folder, "package-lock.json").read_text())
        replaced = {file: digest(package / file) for file in sorted(REPLACED)}
        before = json.loads((FOLDER / MANIFEST).read_text())["replaced"]
        for file, value in replaced.items():
            if value != before.get(file):
                print(
                    f"{file} has changed: compare it with its version in src/networth/host.js"
                )
        files = ["LICENSE", *needed(package)]
        shutil.rmtree(FOLDER)
        for file in files:
            (FOLDER / file).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(package / file, FOLDER / file)
        manifest = {
            "version": VERSION,
            "integrity": lock["packages"]["node_modules/skyhelper-networth"][
                "integrity"
            ],
            "sha256": {file: digest(FOLDER / file) for file in files},
            "replaced": replaced,
        }
        (FOLDER / MANIFEST).write_text(json.dumps(manifest, indent=2) + "\n")
        subprocess.run(
            ["node", ROOT / "scripts/networth-totals.cjs", modules], check=True
        )


def problems() -> list[str]:
    manifest = json.loads((FOLDER / MANIFEST).read_text())
    if manifest["version"] != VERSION:
        return [f"the files are of version {manifest['version']}, not {VERSION}"]
    hashes = manifest["sha256"]
    present = {
        str(path.relative_to(FOLDER)) for path in FOLDER.rglob("*") if path.is_file()
    }
    present.discard(MANIFEST)
    found = [f"{file} is missing" for file in sorted(hashes.keys() - present)]
    found += [
        f"{file} is not in {MANIFEST}" for file in sorted(present - hashes.keys())
    ]
    for file in sorted(present & hashes.keys()):
        if digest(FOLDER / file) != hashes[file]:
            found.append(f"{file} has changed")
    return found


def main() -> None:
    match sys.argv[1:]:
        case []:
            if found := problems():
                for problem in found:
                    print(f"assets/skyhelper-networth: {problem}", file=sys.stderr)
                sys.exit("Run mise run networth:update.")
        case ["update"]:
            update()
        case _:
            sys.exit(__doc__)


main()
