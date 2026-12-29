"""Writes the licences of every crate built into plugin.wasm: notices.py <cargo> <file>.

MIT, BSD and Apache-2.0 want their notices to travel with the program. Taken from the crates as cargo keeps them, so
nothing is fetched.
"""

import json
import subprocess
import sys
from pathlib import Path

TARGET = "wasm32-wasip2"
LICENCE_FILES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")
ASSETS = ("LICENSE", "README")


def built_in(cargo: str) -> list[dict]:
    """The packages linked into the plugin: no build scripts, no macros, nothing optional left out, not the plugin."""
    said = json.loads(asked(cargo, "metadata", "--format-version", "1", "--filter-platform", TARGET))
    # The metadata tells of what is optional too; the tree names what is built.
    tree = asked(cargo, "tree", "--target", TARGET, "-e", "no-proc-macro,normal", "--prefix", "none", "-f", "{p}")
    built = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    packages = [package for package in said["packages"] if (package["name"], f"v{package['version']}") in built]
    others = [package for package in packages if package["id"] != said["resolve"]["root"]]
    return sorted(others, key=lambda package: (package["name"], package["version"]))


def asked(cargo: str, *words: str) -> str:
    """What cargo answers, by the lock file as it is."""
    return subprocess.run([cargo, *words, "--locked"], check=True, capture_output=True, text=True).stdout


def licences(package: dict) -> list[Path]:
    """The licence files of a package, those of the typefaces, tables and colour profiles it brings among them."""
    folder = Path(package["manifest_path"]).parent
    found = [path for path in sorted(folder.iterdir()) if path.name.upper().startswith(LICENCE_FILES)]
    # What a crate brings names its makers beside its licence.
    found += [path for path in sorted(folder.glob("assets/**/*")) if any(word in path.name.upper() for word in ASSETS)]
    return [path for path in found if path.is_file()]


def main() -> None:
    """Writes the file, each text once with the crates it is from."""
    cargo, file = sys.argv[1:]
    texts: dict[str, list[str]] = {}
    lines, without = [], []
    packages = built_in(cargo)
    for package in packages:
        name = f"{package['name']} {package['version']}"
        lines.append(f"- {name}: {package['license']}, https://crates.io/crates/{package['name']}/{package['version']}")
        found = licences(package)
        if not found:
            # Some leave the file out of one crate of several from the same place.
            same = [other for other in packages if other["repository"] == package["repository"] and other != package]
            found = next(filter(None, map(licences, same)), []) if package["repository"] else []
        for path in found:
            texts.setdefault(path.read_text(encoding="utf-8", errors="replace").strip(), []).append(name)
        if not found:
            without.append(name)
    lead = "plugin.wasm holds these crates, unchanged. The source of each is at its address."
    parts = [lead, "\n".join(lines)]
    if without:
        parts.append("Without a licence file of their own, under the licence named above: " + ", ".join(without) + ".")
    parts.extend(f"{'=' * 80}\n{', '.join(names)}\n{'=' * 80}\n\n{text}" for text, names in texts.items())
    Path(file).write_text("\n\n".join(parts) + "\n", encoding="utf-8")
    print(f"{len(lines)} crates, {len(texts)} texts, {len(without)} without one: {', '.join(without)}")


if __name__ == "__main__":
    main()
