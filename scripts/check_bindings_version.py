#!/usr/bin/env python3
"""Check that each TypeScript bindings package's version matches its contract crate.

Issue #768: the watcher-registry bindings package drifted to 0.1.0 while the
watcher-registry contract crate moved on to 0.2.0, with nothing catching the
mismatch. This compares each bindings package.json's "version" against the
"version" in the Cargo.toml of the contract crate it binds, for every
(contract, bindings) pair below.

Exits non-zero and prints every mismatch if any pair disagrees.
"""

import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent

# (contract crate dir, bindings package dir), both relative to REPO_ROOT.
PAIRS = [
    ("contracts/watcher-registry", "bindings/watcher-registry"),
    ("contracts/alert-registry", "bindings/alert-registry"),
]


def cargo_version(crate_dir: Path) -> str:
    text = (crate_dir / "Cargo.toml").read_text()
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', text)
    if not match:
        raise SystemExit(f"no version found in {crate_dir / 'Cargo.toml'}")
    return match.group(1)


def package_version(bindings_dir: Path) -> str:
    data = json.loads((bindings_dir / "package.json").read_text())
    return data["version"]


def main() -> int:
    mismatches = []
    for contract_rel, bindings_rel in PAIRS:
        contract_dir = REPO_ROOT / contract_rel
        bindings_dir = REPO_ROOT / bindings_rel
        contract_ver = cargo_version(contract_dir)
        bindings_ver = package_version(bindings_dir)
        if contract_ver != bindings_ver:
            mismatches.append(
                f"  {bindings_rel}: package.json version {bindings_ver!r} "
                f"!= {contract_rel}/Cargo.toml version {contract_ver!r}"
            )
        else:
            print(f"OK: {bindings_rel} ({bindings_ver}) matches {contract_rel}")

    if mismatches:
        print("Bindings/contract version mismatch:", file=sys.stderr)
        for line in mismatches:
            print(line, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
