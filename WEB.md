# Revive Graphics M0 Web

## Run the tested download

Open **Actions → Revive Graphics M0 Web → a successful run → Summary**. Sign in to GitHub to download `revive-graphics-web.zip` or the Chromium evidence. For expired artifacts a maintainer can use **Run workflow** from the workflow page.

Extract the ZIP. In a terminal in the directory containing `index.html`, run `python3 -m http.server 8080 --bind 127.0.0.1` or on Windows `py -3 -m http.server 8080 --bind 127.0.0.1`. Open [the local demo](http://127.0.0.1:8080/) in Chromium. Stop the server with Ctrl+C. Another static HTTP server with the `application/wasm` MIME type also works. Direct `file://` loading is unsupported.

Click **voices** to fade the selection in or out over 200 ms. Press unmodified **Z** to switch between 100% and 125%. Resize the viewport to crop. An unmodified wheel zooms about the pointer. Browser shortcuts, including browser zoom, stay available. Reload to reset the page.

## Build, package and verify

Use Bash on Linux or macOS, Rust 1.95.0 with rustup, Python 3.13 and wasm-bindgen-cli 0.2.114. The workflow fetches a checksum-verified Linux CLI. A developer can build that tool locally with Cargo.

```sh
rustup toolchain install 1.95.0 --target wasm32-unknown-unknown
rustup override set 1.95.0
cargo install --locked --version 0.2.114 wasm-bindgen-cli
python3 -m venv .venv
source .venv/bin/activate
python3 -m pip install -r scripts/web-requirements.txt
python3 -m playwright install --only-shell chromium
./scripts/web.sh build
./scripts/web.sh package
site="$(mktemp -d)"
python3 -m zipfile -e dist/revive-graphics-web.zip "$site"
./scripts/web.sh test "$site"
```

On a fresh Ubuntu runner add `--with-deps` to the Playwright installation command. The build stages only static files in `dist/web/`. Packaging builds again and puts `index.html` at the ZIP root. The test serves the specified extraction under a loopback URL subpath, blocks external requests and checks its digest before and after exercising the demo. It writes `100.png`, `125.png`, `125-dpr2.png` and `report.txt` to `dist/web-evidence/`. A failed run exits nonzero. GitHub Pages publishing is disabled.

## How it works

Rust compiles the shared chart, input adapter and tiny-skia software rasterizer to `wasm32-unknown-unknown`. Both fonts are embedded and the ZIP contains both licenses. This keeps glyph placement and outline handling identical to desktop builds and avoids a second rendering engine or a GPU requirement. Canvas 2D presents the entire opaque RGBA frame from Wasm memory in one call. Browser compositing may use hardware independently.

The host converts DOM pointer events into canvas-relative CSS units. It applies display density only to the drawing surface. Each event goes directly to Rust with monotonic microseconds from `performance.now()`. The loader coalesces draw requests with `requestAnimationFrame`. To debug, set a browser breakpoint at `demo.release` in `main.js`, then inspect the canvas `data-frame` attribute. Use the desktop debugger for source breakpoints in the same Rust handler.
