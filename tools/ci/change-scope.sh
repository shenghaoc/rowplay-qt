#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# CI change scope: finds if a pull request changes code or only
# documentation. Prints `code=true` or `code=false`, which the CI workflow
# appends to $GITHUB_OUTPUT. docs/ci-and-releases.md gives the policy.
#
#   tools/ci/change-scope.sh --diff <base-ref>   classify <base-ref>...HEAD
#   tools/ci/change-scope.sh < paths             classify one path per line
#
# A path is documentation only if no build, test or tool reads it. The
# allow-list names those paths. All other paths are code, and an empty
# change list is code. A path on the deny-list is code: asset_hashes.rs
# reads ASSET_PROVENANCE.md as the asset contract. Markdown in assets/,
# tests/fixtures/ and i18n/ is code, because the manifest tests examine
# those directories. Tool READMEs are documentation. Before you change the
# lists, make sure that no script or test reads the path. A path that git
# quotes (for example, non-ASCII) matches nothing, thus it is code.
# tools/ci/test-change-scope.sh has a test for each case.
set -euo pipefail

docs='^(docs/|LICENSES/|LICENSE$|\.github/pull_request_template\.md$|[^/]+\.md$|tools/([^/]+/)*README\.md$)'
deny='^ASSET_PROVENANCE\.md$'

if [ "${1:-}" = "--diff" ]; then
  [ -n "${2:-}" ] || { echo "usage: $0 --diff <base-ref>" >&2; exit 2; }
  # --no-renames: a rename must count its old path also. With rename
  # detection, a code file moved into docs/ shows only the new path and
  # passes as documentation.
  changed=$(git diff --no-renames --name-only "$2...HEAD")
else
  changed=$(cat)
fi
printf '%s\n' "$changed" >&2

code=false
if [ -z "$changed" ]; then
  code=true
else
  while IFS= read -r path; do
    if grep -qE "$deny" <<< "$path" || ! grep -qE "$docs" <<< "$path"; then
      echo "code: $path" >&2
      code=true
    fi
  done <<< "$changed"
fi
echo "code=$code"
