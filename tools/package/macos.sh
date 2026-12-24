#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds rowplay-qt.app and a .dmg on macOS.
#
#   dist/rowplay-qt.app                                the deployed bundle
#   dist/rowplay-qt-<version>-macos-<arch>.dmg         compressed disk image
#   dist/rowplay-qt-<version>-macos-<arch>.dmg.sha256
#
# Necessary tools: a Qt 6.12 framework install with `macdeployqt` (found
# through `qmake` on PATH or `QMAKE=/path/to/qmake`), cargo, and the Xcode
# command line tools (`codesign`, `hdiutil`, `otool`). The signature is
# ad-hoc. If `ROWPLAY_MAC_SIGN_IDENTITY` names a Developer ID certificate in
# the keychain, the script signs with the hardened runtime and a secure
# timestamp.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT"

# QMAKE must be an absolute path, as in linux.sh: the build script of
# qtbridge uses a set QMAKE as a file path.
QMAKE=$(command -v "${QMAKE:-qmake}") || { echo "qmake not found; put it on PATH or set QMAKE" >&2; exit 1; }
QT_BINS=$("$QMAKE" -query QT_INSTALL_BINS)
QT_LIBS=$("$QMAKE" -query QT_INSTALL_LIBS)
QT_PREFIX=$("$QMAKE" -query QT_INSTALL_PREFIX)
MACDEPLOYQT="$QT_BINS/macdeployqt"
[ -x "$MACDEPLOYQT" ] || { echo "macdeployqt not found at $MACDEPLOYQT" >&2; exit 1; }

# cargo pkgid prints `<source>#<version>` or `#name@version`. The version
# comes after the last # or @.
VERSION=$(cargo pkgid -p rowplay-app | sed -E 's/.*[#@]//')
MIN_MACOS=$(sed -n 's/^QMAKE_MACOSX_DEPLOYMENT_TARGET *= *//p' "$QT_PREFIX/mkspecs/qconfig.pri")
[ -n "$MIN_MACOS" ] || { echo "QMAKE_MACOSX_DEPLOYMENT_TARGET not found in $QT_PREFIX/mkspecs/qconfig.pri" >&2; exit 1; }
ARCH=$(uname -m)
DIST="$ROOT/dist"
APP="$DIST/rowplay-qt.app"
DMG="$DIST/rowplay-qt-$VERSION-macos-$ARCH.dmg"

echo "== rowplay-qt $VERSION, macOS $ARCH, Qt $("$QMAKE" -query QT_VERSION), minimum macOS $MIN_MACOS"

# 1. Release build (build.rs emits the @executable_path/../Frameworks rpath)
cargo build --release -p rowplay-app

# 2. Bundle skeleton
rm -rf "$APP" && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/licenses"
cp target/release/rowplay-app "$APP/Contents/MacOS/rowplay-qt"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@MIN_MACOS@/$MIN_MACOS/g" \
    packaging/macos/Info.plist > "$APP/Contents/Info.plist"
cp assets/icon/rowplay-qt.icns "$APP/Contents/Resources/"
printf 'APPL????' > "$APP/Contents/PkgInfo"
cp LICENSE LICENSES/*.txt ASSET_PROVENANCE.md "$APP/Contents/Resources/licenses/"

# 3. Deploy Qt into the bundle
SIGN_ARGS=()
if [ -n "${ROWPLAY_MAC_SIGN_IDENTITY:-}" ]; then
    SIGN_ARGS=(-codesign="$ROWPLAY_MAC_SIGN_IDENTITY" -hardened-runtime -timestamp)
fi
# The `+` expansion lets bash 3.2 of macOS accept an empty array with set -u.
"$MACDEPLOYQT" "$APP" -qmldir="$ROOT/qml" -libpath="$QT_LIBS" -always-overwrite -verbose=1 ${SIGN_ARGS[@]+"${SIGN_ARGS[@]}"}

# macdeployqt copies each QtSql driver plugin with the QtQuick QML tree. The
# ODBC, PostgreSQL and Mimer drivers link libraries that are not on the
# machine, which causes the "can't open file" errors above. rowplay-qt does
# not use QtSql, thus the script removes the drivers.
rm -rf "$APP/Contents/PlugIns/sqldrivers"

# The wake and the spray of the replay use Qt Quick 3D Particles. The bundle
# must contain the QML plugin and the framework of the module.
[ -n "$(find "$APP/Contents/Resources/qml/QtQuick3D/Particles3D" -name '*particles3dplugin*' -print -quit 2>/dev/null)" ] || { echo "bundle missing the QtQuick3D.Particles3D plugin" >&2; exit 1; }
[ -d "$APP/Contents/Frameworks/QtQuick3DParticles.framework" ] || { echo "bundle missing QtQuick3DParticles.framework" >&2; exit 1; }

# 4. No file in the bundle can refer to the Qt install
leaks=0
while IFS= read -r -d '' macho; do
    if otool -l "$macho" 2>/dev/null | grep -F "$QT_LIBS" >/dev/null; then
        echo "still references the Qt install: ${macho#"$APP"/}" >&2
        leaks=$((leaks + 1))
    fi
done < <(find "$APP" -type f \( -perm -u+x -o -name '*.dylib' \) -print0)
if [ "$leaks" -ne 0 ]; then
    echo "$leaks Mach-O file(s) reference $QT_LIBS; the bundle is not self-contained" >&2
    exit 1
fi
echo "== otool scan: no Mach-O references $QT_LIBS"

# 5. Launch check with cocoa, the only platform plugin in the bundle
# (macdeployqt deploys no offscreen plugin). A window shows for
# approximately 2 seconds. ROWPLAY_LAUNCH_PLATFORM overrides the platform.
cargo run --release --quiet -p rowplay-platform --example launch_check -- \
    "$APP/Contents/MacOS/rowplay-qt" \
    ${ROWPLAY_LAUNCH_PLATFORM:+--platform "$ROWPLAY_LAUNCH_PLATFORM"}

# 6. Disk image and checksum
rm -f "$DMG"
hdiutil create -quiet -volname "rowplay $VERSION" -srcfolder "$APP" -ov -format UDZO "$DMG"
(cd "$DIST" && shasum -a 256 "$(basename "$DMG")" > "$(basename "$DMG").sha256")
echo "== $(du -sh "$APP" | cut -f1) bundle, $(du -h "$DMG" | cut -f1) dmg"
cat "$DMG.sha256"
