#!/usr/bin/env bash
# Copyright (c) Microsoft. All rights reserved.

set -euo pipefail
cd "$(dirname "$0")"

command=${1:-}
if [ "$#" -gt 0 ]; then
  shift
fi

case "$command" in
  build:native)
    # Run inside the Rust workspace so its pinned toolchain applies.
    cd ../rust
    cargo build --locked -p agent-hooks-ffi --release "$@"
    ;;
  build)
    go build "$@" ./...
    ;;
  lint)
    unformatted=$(gofmt -l .)
    if [ -n "$unformatted" ]; then
      printf 'gofmt violations:\n%s\n' "$unformatted" >&2
      exit 1
    fi
    go vet ./...
    ;;
  test)
    bash ./dev.sh build
    go test ./... -skip 'DraftSuite' "$@"
    ;;
  test:draft)
    go test ./... -run 'DraftSuite' "$@"
    ;;
  *)
    echo "Usage: bash dev.sh {build:native|build|lint|test|test:draft} [tool arguments...]" >&2
    exit 1
    ;;
esac
