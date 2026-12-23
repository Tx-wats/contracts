#!/usr/bin/env bash
# scripts/check-changelog-pr.sh — Fail a PR that changes contract sources without touching CHANGELOG.md
#
# Usage: scripts/check-changelog-pr.sh BASE_SHA HEAD_SHA
#
# Contract sources are `contracts/<crate>/src/**/*.rs`, minus test-only modules
# (tests.rs, proptests.rs, regression_tests.rs). Run by .github/workflows/changelog.yml
# on every PR; the workflow skips PRs labelled `skip-changelog` (the opt-out).
set -euo pipefail

BASE="${1:?usage: $0 BASE_SHA HEAD_SHA}"
HEAD="${2:?usage: $0 BASE_SHA HEAD_SHA}"

changed=$(git diff --name-only "${BASE}...${HEAD}")

contract_changes=$(printf '%s\n' "${changed}" \
  | grep -E '^contracts/[^/]+/src/.+\.rs$' \
  | grep -Ev '/(tests|proptests|regression_tests)\.rs$' || true)

if [[ -z "${contract_changes}" ]]; then
  echo "✅ No contract source changes; CHANGELOG.md not required"
  exit 0
fi

if printf '%s\n' "${changed}" | grep -Fxq 'CHANGELOG.md'; then
  echo "✅ Contract sources changed and CHANGELOG.md was updated"
  exit 0
fi

echo "error: this PR changes contract sources but does not touch CHANGELOG.md:" >&2
while IFS= read -r file; do
  echo "  ${file}" >&2
done <<< "${contract_changes}"
cat >&2 <<'MSG'

Add an entry under '## [Unreleased]' in CHANGELOG.md. If the change has no
user-visible effect, add the 'skip-changelog' label to this PR instead.
MSG
exit 1
