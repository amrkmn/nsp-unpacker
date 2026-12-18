#!/usr/bin/env bash
set -euo pipefail

TAG="${1:?usage: package-unix.sh <tag> <target> <bin-name>}"
TARGET="${2:?usage: package-unix.sh <tag> <target> <bin-name>}"
BIN_NAME="${3:?usage: package-unix.sh <tag> <target> <bin-name>}"

NAME="nsp-unpacker-${TAG}-${TARGET}"

rm -rf "dist/${NAME}"
mkdir -p "dist/${NAME}/licenses"
cp "target/release/${BIN_NAME}" "dist/${NAME}/"
cp LICENSE "dist/${NAME}/"
cp licenses/* "dist/${NAME}/licenses/"
tar -C dist -czf "dist/${NAME}.tar.gz" "${NAME}"
