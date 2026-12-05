#!/usr/bin/env bash
# Usage: check-no-c-deps.sh [cargo tree args...]   (TARGET overrides the target triple)
set -euo pipefail

target="${TARGET:-wasm32-unknown-unknown}"
allow='^(js-sys|web-sys|linux-raw-sys|windows-sys|dirs-sys|libbz2-rs-sys|libz-rs-sys|wasm-bindgen.*)$'

offenders=$(
  cargo tree --workspace --target "$target" -e normal,build --prefix none "$@" \
    | awk '{print $1}' | sort -u \
    | grep -E '(-sys$|^cc$|^cmake$|^bindgen$|^pkg-config$|^nasm-rs$)' \
    | grep -Ev "$allow" || true
)

if [[ -n "$offenders" ]]; then
  echo "C dependencies found for $target:" >&2
  echo "$offenders" >&2
  echo "Find the path with: cargo tree --target $target -i <crate>" >&2
  exit 1
fi
echo "no C dependencies ($target)"
