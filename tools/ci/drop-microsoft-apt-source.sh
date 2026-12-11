#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Removes the runner image's Microsoft apt sources; run it before every
# `apt-get update` on a Linux runner. We install nothing from them, and an
# index that answers with an error fails the whole update
# (docs/ci-and-releases.md, "The Microsoft apt source"). Does nothing where
# there is no such source.
set -euo pipefail

files=$(grep -rlF packages.microsoft.com /etc/apt/sources.list.d || true)
while IFS= read -r file; do
  [ -n "$file" ] || continue
  echo "removing apt source $file"
  sudo rm -f -- "$file"
done <<< "$files"
