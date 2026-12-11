# SPDX-License-Identifier: GPL-3.0-or-later
# Source me: B = Blender 5 (any 5.x), W = repo root as a Windows path.
B="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.3/blender.exe}"
W=$(pwd -W)
X="$W/explore/athlete-silhouette"
bl() { "$B" -b --factory-startup --python-exit-code 1 "$@" 2>&1 | grep -v "^Blender \|^Read blend\|^$\|  blend  "; }
