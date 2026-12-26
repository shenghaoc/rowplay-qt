#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the Linux x86_64 AppImage (ADR 0012).
#
#   dist/rowplay-qt-<version>-linux-x86_64.AppImage (+ .sha256)
#
# Necessary tools: the Qt 6.12 `linux_gcc_64` install from the README (qmake
# on PATH or `QMAKE=/path/to/qmake`), cargo, curl and, without a display,
# `xvfb-run` and Mesa. The script downloads linuxdeploy and its Qt plugin
# into tools/package/.cache/ and examines their SHA-256 before it runs them.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT"

# QMAKE must be an absolute path. The build script of qtbridge uses a set
# QMAKE as a file path and does not search PATH. The Qt plugin of
# linuxdeploy reads the same variable.
QMAKE=$(command -v "${QMAKE:-qmake}") || { echo "qmake not found; put it on PATH or set QMAKE" >&2; exit 1; }
export QMAKE
ARCH=$(uname -m)
[ "$ARCH" = x86_64 ] || { echo "only x86_64 is packaged (the linuxdeploy pins below are x86_64 builds)" >&2; exit 1; }

# cargo pkgid prints `<source>#<version>` or `#name@version`. The version
# comes after the last # or @.
VERSION=$(cargo pkgid -p rowplay-app | sed -E 's/.*[#@]//')
APP_ID=io.github.shenghaoc.rowplay
DIST="$ROOT/dist"
APPDIR="$DIST/AppDir"
CACHE="$ROOT/tools/package/.cache"
OUTPUT_NAME="rowplay-qt-$VERSION-linux-x86_64.AppImage"

echo "== rowplay-qt $VERSION, Linux $ARCH, Qt $("$QMAKE" -query QT_VERSION)"

# Pinned tools: the release tag and the SHA-256 of the x86_64 AppImage.
# Change the two fields together.
# Local builds: this linuxdeploy release fails on the RELR-packed system
# libraries of EL10 and Fedora 44. On RHEL 10, NO_STRIP=1 is sufficient for
# a local test build. On Fedora, build in the OS of the release runner with
# rootless podman, and mount a separate directory on /src/target:
#   podman run --rm --security-opt label=disable -v "$PWD":/src \
#     -v "$HOME/.cache/rowplay-ubuntu2404-target":/src/target \
#     -v "$HOME/Qt":"$HOME/Qt":ro -v "$HOME/.cargo":"$HOME/.cargo" \
#     -v "$HOME/.rustup":"$HOME/.rustup" -w /src ubuntu:24.04 bash -c '...'
# The script in '...' installs the apt packages of release.yml and
# build-essential, exports HOME, PATH, QMAKE and LD_LIBRARY_PATH for the
# mounted Qt and runs this script (ADR 0018).
LINUXDEPLOY_URL=https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage
LINUXDEPLOY_SHA256=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
PLUGIN_QT_URL=https://github.com/linuxdeploy/linuxdeploy-plugin-qt/releases/download/1-alpha-20250213-1/linuxdeploy-plugin-qt-x86_64.AppImage
PLUGIN_QT_SHA256=15106be885c1c48a021198e7e1e9a48ce9d02a86dd0a1848f00bdbf3c1c92724

fetch() { # <file name> <url> <sha256>
    local path="$CACHE/$1"
    if [ ! -f "$path" ] || ! echo "$3  $path" | sha256sum -c --status; then
        echo "== fetching $1"
        curl -sSL -o "$path" "$2"
        echo "$3  $path" | sha256sum -c --status || { echo "SHA-256 mismatch for $1" >&2; exit 1; }
    fi
    chmod +x "$path"
}
mkdir -p "$CACHE" "$DIST"
fetch linuxdeploy-x86_64.AppImage "$LINUXDEPLOY_URL" "$LINUXDEPLOY_SHA256"
fetch linuxdeploy-plugin-qt-x86_64.AppImage "$PLUGIN_QT_URL" "$PLUGIN_QT_SHA256"

# 1. Release build
cargo build --release -p rowplay-app

# 2. AppDir skeleton
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/metainfo" \
    "$APPDIR/usr/share/licenses/rowplay-qt"
cp target/release/rowplay-app "$APPDIR/usr/bin/rowplay-qt"
cp "packaging/linux/$APP_ID.desktop" "$APPDIR/usr/share/applications/"
cp assets/icon/rowplay-icon-512.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/$APP_ID.png"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@DATE@/$(date -u +%F)/g" \
    "packaging/linux/$APP_ID.metainfo.xml" > "$APPDIR/usr/share/metainfo/$APP_ID.metainfo.xml"
cp LICENSE LICENSES/*.txt ASSET_PROVENANCE.md "$APPDIR/usr/share/licenses/rowplay-qt/"

# 3. Deploy Qt and pack
# The tools are AppImages. Extract-and-run lets them run without FUSE (the
# GitHub runners). The binary contains the QML, thus the Qt plugin scans the
# sources for imports. The app runs natively on Wayland, thus the script
# deploys the Wayland platform plugins that the Qt install has
# (EXTRA_PLATFORM_PLUGINS) and prints the list. Do not use EXTRA_QT_PLUGINS:
# it is a deprecated alias of EXTRA_QT_MODULES. An install with no Wayland
# plugin gives an xcb-only AppImage.
QT_PLUGINS=$("$QMAKE" -query QT_INSTALL_PLUGINS)
echo "== platform plugins in $QT_PLUGINS/platforms: $(ls "$QT_PLUGINS/platforms" | tr '\n' ' ')"
DEPLOY_DEPS=()
WAYLAND_PLUGINS=""
for candidate in libqwayland.so libqwayland-egl.so libqwayland-generic.so; do
    [ -f "$QT_PLUGINS/platforms/$candidate" ] && WAYLAND_PLUGINS="${WAYLAND_PLUGINS:+$WAYLAND_PLUGINS;}$candidate"
done
if [ -n "$WAYLAND_PLUGINS" ]; then
    export EXTRA_PLATFORM_PLUGINS="$WAYLAND_PLUGINS"
    # libqwayland opens these three plugin directories at runtime. The
    # pinned deployer does not copy them. Without wayland-shell-integration
    # the platform plugin cannot open a top-level window.
    STAGED=""
    for dir in wayland-shell-integration wayland-decoration-client wayland-graphics-integration-client; do
        if [ -d "$QT_PLUGINS/$dir" ]; then
            mkdir -p "$APPDIR/usr/plugins"
            cp -R "$QT_PLUGINS/$dir" "$APPDIR/usr/plugins/"
            DEPLOY_DEPS+=(--deploy-deps-only "$APPDIR/usr/plugins/$dir")
            STAGED="$STAGED $dir"
        else
            echo "warning: $QT_PLUGINS/$dir not found; Wayland support in the AppImage will be incomplete" >&2
        fi
    done
    echo "== Wayland platform plugins: $WAYLAND_PLUGINS deployed alongside xcb; staged:${STAGED:- none}"
else
    echo "== Wayland platform plugins: not in this Qt install; the AppImage is xcb-only (XWayland on Wayland desktops)"
fi
# Linux controls use SVG data URLs for their icons, and a good launch does
# not show that the icons render. Thus the script stages the image-format
# plugin and linuxdeploy deploys its Qt Svg dependency.
SVG_PLUGIN="$QT_PLUGINS/imageformats/libqsvg.so"
[ -f "$SVG_PLUGIN" ] || { echo "Qt Svg image-format plugin not found: $SVG_PLUGIN" >&2; exit 1; }
mkdir -p "$APPDIR/usr/plugins/imageformats"
cp "$SVG_PLUGIN" "$APPDIR/usr/plugins/imageformats/"
DEPLOY_DEPS+=(--deploy-deps-only "$APPDIR/usr/plugins/imageformats")
# The Qt plugin prints "ERROR: Missing qml module" for RowPlay,
# RowPlay.Replay and RowPlay.ReplayAssets and continues. The binary contains
# those modules (ADR 0012), and the launch check loads them.
export APPIMAGE_EXTRACT_AND_RUN=1
export QML_SOURCES_PATHS="$ROOT/qml"
export VERSION
# The path must be absolute: appimagetool resolves a bare OUTPUT name against
# its own working directory.
export LDAI_OUTPUT="$DIST/$OUTPUT_NAME" OUTPUT="$DIST/$OUTPUT_NAME"
(cd "$DIST" && "$CACHE/linuxdeploy-x86_64.AppImage" --appdir "$APPDIR" \
    ${DEPLOY_DEPS[@]+"${DEPLOY_DEPS[@]}"} --plugin qt --output appimage)
[ -f "$APPDIR/usr/plugins/imageformats/libqsvg.so" ] || { echo "AppImage missing Qt Svg image plugin" >&2; exit 1; }
[ -n "$(find "$APPDIR/usr/lib" -maxdepth 1 -name 'libQt6Svg.so*' -print -quit)" ] || { echo "AppImage missing Qt Svg library" >&2; exit 1; }
# The wake and the spray of the replay use Qt Quick 3D Particles. The
# package must contain the QML plugin and the library of the module.
[ -n "$(find "$APPDIR/usr/qml/QtQuick3D/Particles3D" -name '*particles3dplugin*' -print -quit 2>/dev/null)" ] || { echo "AppImage missing the QtQuick3D.Particles3D plugin" >&2; exit 1; }
[ -n "$(find "$APPDIR/usr/lib" -maxdepth 1 -name 'libQt6Quick3DParticles.so*' -print -quit)" ] || { echo "AppImage missing the Qt Quick 3D Particles library" >&2; exit 1; }
[ -f "$DIST/$OUTPUT_NAME" ] || { echo "linuxdeploy produced no $OUTPUT_NAME in $DIST" >&2; ls -la "$DIST" >&2; exit 1; }

# 4. Launch check (xcb, with Xvfb and software Mesa if headless)
check=(cargo run --release --quiet -p rowplay-platform --example launch_check --
       "$DIST/$OUTPUT_NAME" --platform xcb
       --env APPIMAGE_EXTRACT_AND_RUN=1)
if [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    command -v xvfb-run >/dev/null || { echo "no display and no xvfb-run for the launch check" >&2; exit 1; }
    xvfb-run -a -s "-screen 0 1280x800x24" "${check[@]}" \
        --env QSG_RHI_BACKEND=opengl --env LIBGL_ALWAYS_SOFTWARE=1
else
    "${check[@]}"
fi

# 5. Checksum
(cd "$DIST" && sha256sum "$OUTPUT_NAME" > "$OUTPUT_NAME.sha256")
echo "== $(du -h "$DIST/$OUTPUT_NAME" | cut -f1) AppImage"
cat "$DIST/$OUTPUT_NAME.sha256"
