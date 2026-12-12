#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Removes the Microsoft apt sources of the runner image. Run it before each
# `apt-get update` on a Linux runner. The jobs install nothing from these
# sources, and an index that gives an error makes the full update fail
# (docs/ci-and-releases.md). If there is no such source, the script does
# nothing.
set -euo pipefail

files=$(grep -rlF packages.microsoft.com /etc/apt/sources.list.d || true)
while IFS= read -r file; do
  [ -n "$file" ] || continue
  echo "removing apt source $file"
  sudo rm -f -- "$file"
done <<< "$files"
