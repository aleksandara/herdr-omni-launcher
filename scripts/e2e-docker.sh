#!/usr/bin/env bash
set -euo pipefail

IMAGE_NAME="herdr-omni-launcher-e2e"
docker build -f Dockerfile.e2e -t "$IMAGE_NAME" .
docker run --rm "$IMAGE_NAME"
