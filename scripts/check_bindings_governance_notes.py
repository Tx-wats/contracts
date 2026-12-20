#!/usr/bin/env python3
"""
scripts/check_bindings_governance_notes.py — Verify the WatcherRegistry
TypeScript bindings' hand-maintained "Governance surface notes" comment
(bindings/watcher-registry/src/index.ts) doesn't reference a contract
entrypoint or `AdminAction` variant that no longer exists.

The entrypoint/variant names are extracted directly from
contracts/watcher-registry/src/lib.rs — the compiled source of truth —
rather than from contracts/watcher-registry/spec.golden.json, which can go
stale relative to lib.rs (see issue #765).
"""

import os
import re
import sys

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
LIB_RS = os.path.join(REPO_ROOT, "contracts", "watcher-registry", "src", "lib.rs")
INDEX_TS = os.path.join(REPO_ROOT, "bindings", "watcher-registry", "src", "index.ts")


def snake_to_camel(name: str) -> str:
    head, *tail = name.split("_")
    return head + "".join(word.capitalize() for word in tail)


def extract_fn_names(lib_rs: str) -> set:
    with open(lib_rs, "r", encoding="utf-8") as f:
        content = f.read()
    return set(re.findall(r"pub fn (\w+)\(", content))


def extract_admin_action_variants(lib_rs: str) -> set:
    with open(lib_rs, "r", encoding="utf-8") as f:
        content = f.read()
    match = re.search(r"pub enum AdminAction\s*\{(.*?)\n\}", content, re.DOTALL)
    if not match:
        return set()
    return set(re.findall(r"(\w+)\s*\(", match.group(1)))


def extract_governance_notes(index_ts: str) -> str:
    with open(index_ts, "r", encoding="utf-8") as f:
        content = f.read()
    match = re.search(
        r"Governance surface notes.*?\n(.*?)\n \*\s*\n \* @see",
        content,
        re.DOTALL,
    )
    if not match:
        raise SystemExit("Could not find 'Governance surface notes' block in index.ts")
    return match.group(1)


def main():
    fn_names = extract_fn_names(LIB_RS)
    camel_names = {snake_to_camel(n) for n in fn_names}
    admin_action_variants = extract_admin_action_variants(LIB_RS)

    known_identifiers = fn_names | camel_names | admin_action_variants | {"AdminAction"}

    notes = extract_governance_notes(INDEX_TS)
    mentioned = set(re.findall(r"`(\w+)`", notes))

    # Argument/type names mentioned alongside method names (e.g. `admin`,
    # `caller`, `guardian`) aren't entrypoints or variants; only flag
    # identifiers that look like a method (camelCase/snake_case with a verb)
    # or a PascalCase variant name.
    suspect = {
        name
        for name in mentioned
        if (name[:1].isupper() or "_" in name or re.match(r"^[a-z]+[A-Z]", name))
        and name not in known_identifiers
    }

    if suspect:
        print(
            "Governance surface notes in bindings/watcher-registry/src/index.ts "
            "reference identifiers not found in contracts/watcher-registry/src/lib.rs:"
        )
        for name in sorted(suspect):
            print(f"  - `{name}`")
        print(
            "\nEither the contract renamed/removed these, or the notes have "
            "drifted. Update the notes (or this script's allowlist, if the "
            "identifier is intentionally not a contract entrypoint)."
        )
        sys.exit(1)

    print("Governance surface notes match contracts/watcher-registry/src/lib.rs.")


if __name__ == "__main__":
    main()
