# SPDX-License-Identifier: GPL-3.0-or-later
# Exploration environment for explore/venue on Windows (Git Bash): Qt 6.12.1
# first on PATH with 6.11.2 removed, as the surroundings stack needs.
QT612="$HOME/Qt/6.12.1/msvc2022_64"
PATH="$(echo "$PATH" | tr ':' '\n' | grep -v '/Qt/6.11.2/' | paste -sd: -)"
export PATH="$QT612/bin:$PATH"
export QMAKE="$(cygpath -m "$QT612")/bin/qmake.exe"
export LANG=C.UTF-8
