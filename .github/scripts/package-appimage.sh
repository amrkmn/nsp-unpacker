#!/usr/bin/env bash
set -euo pipefail

TAG="${1:?usage: package-appimage.sh <tag> <target> <bin-name>}"
TARGET="${2:?usage: package-appimage.sh <tag> <target> <bin-name>}"
BIN_NAME="${3:?usage: package-appimage.sh <tag> <target> <bin-name>}"

APPIMAGETOOL_VERSION="${APPIMAGETOOL_VERSION:-1.9.1}"
REPO="${GITHUB_REPOSITORY:-amrkmn/nsp-unpacker}"
REPO_OWNER="${REPO%%/*}"
REPO_NAME="${REPO##*/}"
NAME="nsp-unpacker-${TAG}-${TARGET}"
UPDATE_INFO="gh-releases-zsync|${REPO_OWNER}|${REPO_NAME}|latest|nsp-unpacker-*-${TARGET}.AppImage.zsync"

rm -rf AppDir
mkdir -p \
  dist \
  AppDir/usr/bin \
  AppDir/usr/lib \
  AppDir/usr/share/applications \
  AppDir/usr/share/icons/hicolor/scalable/apps \
  AppDir/usr/share/licenses/nsp-unpacker/licenses

cp "target/release/${BIN_NAME}" AppDir/usr/bin/
cp LICENSE AppDir/usr/share/licenses/nsp-unpacker/
cp licenses/* AppDir/usr/share/licenses/nsp-unpacker/licenses/
cp assets/linux/nsp-unpacker.desktop AppDir/nsp-unpacker.desktop
cp assets/linux/nsp-unpacker.desktop AppDir/usr/share/applications/nsp-unpacker.desktop
cp assets/linux/nsp-unpacker.svg AppDir/nsp-unpacker.svg
cp assets/linux/nsp-unpacker.svg AppDir/usr/share/icons/hicolor/scalable/apps/nsp-unpacker.svg
ln -sf nsp-unpacker.svg AppDir/.DirIcon

for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0; do
  lib_path=$(ldd "target/release/${BIN_NAME}" | awk -v l="$lib" '$1 == l { print $3 }')
  if [ -n "$lib_path" ] && [ -f "$lib_path" ]; then
    cp -L "$lib_path" AppDir/usr/lib/
  fi
done

cat << 'EOF' > AppDir/AppRun
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="${LD_LIBRARY_PATH:+${LD_LIBRARY_PATH}:}${HERE}/usr/lib"
exec "${HERE}/usr/bin/nsp-unpacker" "$@"
EOF
chmod +x AppDir/AppRun

if [ ! -x appimagetool-x86_64.AppImage ]; then
  curl -fSL -o appimagetool-x86_64.AppImage \
    "https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_VERSION}/appimagetool-x86_64.AppImage"
  chmod +x appimagetool-x86_64.AppImage
fi

(
  cd dist
  ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 ../appimagetool-x86_64.AppImage \
    -u "${UPDATE_INFO}" \
    ../AppDir \
    "${NAME}.AppImage"
)
