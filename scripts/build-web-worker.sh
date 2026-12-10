#!/bin/sh
set -eu

# Functional browser checks can reuse the app's debug dependency cache.
# Distribution builds keep the release parser unless explicitly overridden.
case "${OCS_WEB_WORKER_PROFILE:-release}" in
  release)
    cargo build --locked --release --target wasm32-unknown-unknown --package ocs_web_worker
    worker_profile=release
    ;;
  debug)
    cargo build --locked --target wasm32-unknown-unknown --package ocs_web_worker
    worker_profile=debug
    ;;
  *) echo 'OCS_WEB_WORKER_PROFILE must be release or debug' >&2; exit 1 ;;
esac
# On Windows, Trunk passes an extended-length path (\\?\C:\...) that MSYS sh
# tools cannot handle; strip the prefix so local web builds work there too.
# CI (Linux) paths never carry the prefix and pass through unchanged.
staging=$(printf '%s\n' "${TRUNK_STAGING_DIR:?}" | sed 's|^\\\\?\\||')
worker_out="${staging:?}/worker_pkg"
mkdir -p "$worker_out"
wasm-bindgen \
  --target web \
  --out-dir "$worker_out" \
  --out-name ocs_web_worker \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/$worker_profile/ocs_web_worker.wasm"

sh scripts/build-sqlite-worker.sh

# Stamp the SHA-256 hash of Trunk's generated inline module bootstrapper into
# the app shell's Content-Security-Policy meta tag.
if command -v python3 >/dev/null 2>&1; then
  python3 scripts/stamp-web-csp.py "${staging:?}/index.html"
else
  python scripts/stamp-web-csp.py "${staging:?}/index.html"
fi
