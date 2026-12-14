# Revive Graphics M0

One Rust chart runs in a native window, a browser canvas and two placements on a vector PDF sheet. The portable library has no window, graphics or browser dependencies.

## Try the demo

Sign in to GitHub. Open a successful [desktop run](https://github.com/scott1717/Revive-Graphics/actions/workflows/m0-desktop.yml) and use **Summary → Artifacts** or the links under your platform. Download the application and the separate Letter PDF. For the same revision, open the [web workflow](https://github.com/scott1717/Revive-Graphics/actions/workflows/m0-web.yml) and download the tested site and Chromium evidence. A maintainer can select **Run workflow** for a fresh set after [downloads expire](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/download-workflow-artifacts).

| Platform | Launch after extraction | Headless export from that directory |
| --- | --- | --- |
| Windows x64 | Extract the ZIP, open `revive-graphics-demo.exe` | `.\revive-graphics-demo.exe --export-pdf sheet.pdf` |
| Apple silicon | Extract the tar.gz, open **Revive Graphics M0.app** | `"./Revive Graphics M0.app/Contents/MacOS/revive-graphics-demo" --export-pdf sheet.pdf` |
| Ubuntu 24.04 x64 | `tar -xzf ARCHIVE.tar.gz` then `./revive-graphics-demo` | `./revive-graphics-demo --export-pdf sheet.pdf` |

The apps include both fonts. Windows may show SmartScreen and macOS may show Gatekeeper because the demos have no publisher signature or notarization. Verify the source and run before opening. On Ubuntu use a graphical session with X11 or Wayland, libX11, libxcb, libwayland-client, libxkbcommon, libxkbcommon-x11 and libxcursor. No display or printer is needed for export.

Click **voices** once. The gold highlight takes 200 ms to appear. Press unmodified **Z** for 125%, click the old position (no change), then the new word to fade out. Press **Z** again to return to 100%. Resize to crop. At either zoom look for G over W, C over v, five staff lines, a solid note with an up-stem and a hollow note with a down-stem. The wheel zooms around the pointer. Desktop pinch uses the latest pointer as anchor when the platform delivers a pinch. Keyboard zoom works independently.

For [the web download](WEB.md), extract the ZIP and open a terminal beside `index.html`. Run `python3 -m http.server 8080 --bind 127.0.0.1` or `py -3 -m http.server 8080 --bind 127.0.0.1` on Windows. Open [the demo](http://127.0.0.1:8080/) in Chromium. Stop with Ctrl+C. GitHub Pages is off.

## Print comparison

Print each platform's own sheet on the same printer with **Letter, portrait, Actual size (100%)**, fit disabled. At 100% the upper staff measures 4½ inches between endpoints and the lower staff measures 5⅝ inches. Measure the upper one first. Overlay the three pages and compare the chord origins, head openings, stem joins and the highlight in the lower sample only. Physical printing is a manual check.

## Build on one desktop

Install Rust with rustup, Git and Python 3.13. CI uses Rust 1.95.0 with rustfmt and Clippy. Run `rustup toolchain install 1.95.0 --component clippy,rustfmt` and `rustup override set 1.95.0` in your checkout to reproduce it. The web tools are independent.

| Native toolchain | Driver |
| --- | --- |
| Windows PowerShell, MSVC C++ build tools, Windows SDK, x64 MSVC Rust | `./scripts/windows.ps1` |
| macOS with Xcode command line tools and SDK | `./scripts/macos.sh` |
| Ubuntu 24.04, packages below | `./scripts/linux.sh` |

On Ubuntu run `sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libx11-dev libx11-xcb-dev libxcb-shm0-dev libxkbcommon-x11-0 libxcursor1`. For automated X11 input add `xvfb xauth xdotool`.

Append an operation to the driver. For example, run `./scripts/macos.sh check`.

| Operation | Result |
| --- | --- |
| `build` | Locked debug build of both packages |
| `run` | Launch the debug demo, or add `-- --export-pdf sheet.pdf` |
| `test` | Run the headless workspace suite with the lockfile |
| `check` | Check font hashes, formatting, Clippy with warnings denied, build and tests |
| `package` | Compile a release, archive it, extract outside the checkout and run a bounded PDF export in a fresh working directory. MuPDF checks both samples at 288 dpi. Outputs go under `dist/<os>/`. |

For packaging, create and activate a Python virtual environment and run `python -m pip install -r scripts/desktop-requirements.txt`. CI provides `REVIVE_ARCHIVE` and `REVIVE_PDF` paths under the platform directory. The optional `live` operation reopens that archive on a graphical desktop with `REVIVE_ARCHIVE` set. It sends scripted window events locally. In CI it attempts OS input first and reports any synthetic fallback. See the window evidence for the actual input method. Captures record the buffer sent to the window.

To debug, use `build` and launch `target/debug/revive-graphics-demo` (add `.exe` on Windows) under LLDB, GDB or Visual Studio. Set a source breakpoint at the `Event::Click` arm in `ChartView::input` in `demo/src/lib.rs`. Click **voices**. Inspect the logical coordinate, transform, fade and monotonic microseconds. The native route enters through `desktop/input.rs`, then the same `Adapter::release` as the canvas.

## Design

- [revive-graphics](src/lib.rs) defines only two portable traits. A **View** borrows a **Painter**. The host owns a concrete **Surface** and presents after the borrow ends.
- [ChartView](demo/src/lib.rs) owns the music fixture and cached glyph runs. [Recording tests](demo/tests/contract.rs) check layout and input. The same tests also exercise real pixels.
- The [software surface](demo/src/raster.rs) uses tiny-skia on all four targets. This keeps the raster path and glyph outlines shared across Rust and Wasm, with no GPU requirement or readback. Native windows use winit and softbuffer. The browser presents one RGBA buffer per requested frame. [PDF export](demo/src/pdf.rs) writes vector paths using the same font outlines. GPU acceleration and browser PDF export are outside this implementation.
- The embedded fonts and their redistribution terms are in [fonts](fonts/README.md). The [web guide](WEB.md) covers building, testing and serving the site.
