#!/bin/sh
set -eu

# This worker intentionally has an independent lock/JS ABI: the iced fork
# pins web-sys 0.3.85, whereas SQLite OPFS requires web-sys 0.3.105.
sqlite_bindgen=${SQLITE_WASM_BINDGEN:-${CARGO_HOME:-$HOME/.cargo}/sqlite-wasm-bindgen/bin/wasm-bindgen}
if [ ! -x "$sqlite_bindgen" ] || [ "$("$sqlite_bindgen" --version)" != 'wasm-bindgen 0.2.128' ]; then
  echo 'SQLite worker needs wasm-bindgen-cli 0.2.128 (isolated from the app CLI).' >&2
  echo 'Install: cargo install wasm-bindgen-cli --version 0.2.128 --locked --root "${CARGO_HOME:-$HOME/.cargo}/sqlite-wasm-bindgen"' >&2
  echo 'Or set SQLITE_WASM_BINDGEN to a matching executable.' >&2
  exit 1
fi
sqlite_target=${SQLITE_CARGO_TARGET_DIR:-target/sqlite-worker}
cargo build --locked --release --target wasm32-unknown-unknown \
  --manifest-path web/sqlite-worker/Cargo.toml --target-dir "$sqlite_target" \
  --features "${SQLITE_WORKER_FEATURES:-}"
sqlite_staging=$(printf '%s\n' "${TRUNK_STAGING_DIR:?}" | sed 's|^\\\\?\\||')
mkdir -p "$sqlite_staging/sqlite_worker_pkg"
"$sqlite_bindgen" --target web --out-dir "$sqlite_staging/sqlite_worker_pkg" \
  --out-name ocs_electrical_db_worker \
  "$sqlite_target/wasm32-unknown-unknown/release/ocs_electrical_db_worker.wasm"
cp web/ocs-electrical-db.js web/ocs-electrical-db-worker.js "$sqlite_staging/"
