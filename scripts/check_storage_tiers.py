#!/usr/bin/env python3
"""
scripts/check_storage_tiers.py — Every `DataKey` variant must be accessed
through exactly one storage tier (`persistent`, `instance`, or `temporary`)
everywhere in its contract's source (#777).

A key written through one tier and read (or removed) through another
silently behaves as if the entry never existed on the read/remove side —
Soroban's storage tiers are separate namespaces, so e.g.
`storage().instance().get(&k)` never sees a value written by
`storage().persistent().set(&k, ...)`. This check would have caught the
`WatcherScope`/`WatcherInfo` tier mismatch fixed alongside this script:
`set_watcher_scope`/`set_watcher_info` wrote through `persistent()`, but
`load_watcher_scope` (backing `get_watcher_scope` and
`is_watcher_authorized_for`) and `delete_watcher_metadata` read/removed
through `instance()`.

`DataKey::PendingAdminTransfer` is the one deliberate exception in
AlertRegistry: its own doc comment explains it is intentionally stored in
instance storage even though it is a `DataKey` variant (for historical
on-chain-encoding reasons), so it is allow-listed here.
"""

import os
import re
import sys

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))

SOURCE_FILES = [
    os.path.join(REPO_ROOT, "contracts", "alert-registry", "src", "lib.rs"),
    os.path.join(REPO_ROOT, "contracts", "watcher-registry", "src", "lib.rs"),
]

TIERS = ("persistent", "instance", "temporary")

# (file basename, DataKey variant) pairs that are deliberately accessed
# through more than one tier. Keep this list short and documented at the
# point of use; every entry here is a real, intentional exception, not a
# workaround for this script.
ALLOWED_MULTI_TIER = {
    # AlertRegistry's own doc comment on this variant explains it is kept in
    # instance storage (alongside every other mutator's call), even though
    # it is a DataKey variant rather than an instance_key symbol.
    ("lib.rs", "PendingAdminTransfer"): {"instance"},
}

# Matches `storage().<tier>()` followed, possibly after further chained
# calls or a line break, by `.get/.set/.remove/.has/.extend_ttl(&DataKey::Variant`.
PATTERN = re.compile(
    r"storage\(\)\s*\.\s*(" + "|".join(TIERS) + r")\(\)"
    r"(?:\s*\.\s*\w+\([^)]*\))*"
    r"\s*\.\s*(?:get|set|remove|has|extend_ttl)(?:::<[^(]*>)?\(\s*&?DataKey::(\w+)",
    re.DOTALL,
)


def find_tier_usages(path: str) -> dict:
    """Return {variant: {tier, ...}} for every DataKey variant in `path`."""
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    usages = {}
    for tier, variant in PATTERN.findall(content):
        usages.setdefault(variant, set()).add(tier)
    return usages


def main():
    has_error = False
    for path in SOURCE_FILES:
        if not os.path.exists(path):
            print(f"ERROR: source file not found: {path}")
            sys.exit(1)

        basename = os.path.basename(path)
        rel = os.path.relpath(path, REPO_ROOT)
        print(f"--- Checking {rel} ---")
        usages = find_tier_usages(path)
        if not usages:
            print("  (no inline `DataKey::Variant` storage-call usages found)")
            continue

        for variant in sorted(usages):
            tiers = usages[variant]
            allowed = ALLOWED_MULTI_TIER.get((basename, variant))
            if len(tiers) > 1 and tiers != allowed:
                print(
                    f"\u274c ERROR: DataKey::{variant} in {rel} is accessed "
                    f"through more than one storage tier: {sorted(tiers)}"
                )
                has_error = True
            else:
                print(f"  DataKey::{variant}: {sorted(tiers)}")

    if has_error:
        print(
            "\n\u274c Storage-tier check failed: a DataKey variant is written "
            "and read/removed through different storage tiers. Either make "
            "every access use the same tier, or add a documented exception "
            "to ALLOWED_MULTI_TIER in this script."
        )
        sys.exit(1)

    print("\n\u2705 Every DataKey variant uses exactly one storage tier.")
    sys.exit(0)


if __name__ == "__main__":
    main()
