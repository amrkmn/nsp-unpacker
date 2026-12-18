#!/usr/bin/env bash
set -euo pipefail

BIN_NAME="${1:?usage: stage-build-artifact.sh <bin-name> <artifact-name>}"
ARTIFACT_NAME="${2:?usage: stage-build-artifact.sh <bin-name> <artifact-name>}"

mkdir -p staging
cp "target/release/${BIN_NAME}" "staging/${ARTIFACT_NAME}"
