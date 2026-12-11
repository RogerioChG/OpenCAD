#!/usr/bin/env bash
# Builds a local OpenCAD executable for manual testing, without packaging
# it as an AppImage. The binary runs on this machine with the system's
# graphics libraries; it is not a release artifact.
#
# Usage: scripts/build-test-executable.sh [output-dir]
# Default output: ../dist next to the repository.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-"$repo/../dist"}"
features="${OCD_FEATURES:-electrical-project}"

cd "$repo"
cargo build --release --locked --features "$features" --bin OpenCADStudio

mkdir -p "$out"
exe="$out/OpenCAD-teste"
cp -f target/release/OpenCADStudio "$exe.tmp"
mv -f "$exe.tmp" "$exe"
chmod +x "$exe"

rev="$(git rev-parse --short HEAD)"
dirty=""
git diff --quiet HEAD -- 2>/dev/null || dirty=" (com alterações locais)"
{
    "$exe" --version 2>/dev/null | head -n 1 || true
    echo "commit: $rev$dirty"
    echo "features: $features"
    echo "compilado: $(TZ=America/Sao_Paulo date '+%Y-%m-%d %H:%M:%S %Z')"
    (cd "$out" && sha256sum "$(basename "$exe")")
} > "$exe.txt"

cat "$exe.txt"
echo "Executável: $exe"
