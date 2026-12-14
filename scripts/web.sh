#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
if [[ ${1-} == test && $# -eq 2 ]]; then
    # Interpret the extraction path relative to the caller.
    exec python3 "$root/scripts/chromium.py" "$2"
fi
cd "$root"
site=dist/web
archive=dist/revive-graphics-web.zip
case "${1-}" in
    build|package)
        [[ $(wasm-bindgen --version) == "wasm-bindgen 0.2.114" ]] || {
            echo "Install wasm-bindgen-cli 0.2.114 (see WEB.md)" >&2
            exit 1
        }
        target=wasm32-unknown-unknown
        cargo build --locked --release --lib -p revive-graphics-demo --target "$target"
        rm -rf "$site"
        mkdir -p "$site"
        wasm-bindgen --target web --no-typescript --out-name revive --out-dir "$site" \
            "${CARGO_TARGET_DIR:-target}/$target/release/revive_graphics_demo.wasm"
        cp web/index.html web/main.js fonts/Bravura-LICENSE.txt fonts/DejaVu-LICENSE.txt "$site"
        if [[ $1 == package ]]; then
            (cd "$site" && python3 -m zipfile -c "../${archive##*/}" ./*)
            echo "$archive"
        else
            echo "$site/"
        fi
        ;;
    *) echo "Usage: $0 build | package | test <extracted-site>" >&2; exit 2 ;;
esac
