"""End-to-end test for an extracted, read-only site. Run via scripts/web.sh."""
import base64
import hashlib
import io
import math
import os
from pathlib import Path
import signal
import socketserver
import subprocess
import sys
import threading
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib.metadata import version

from PIL import Image
from playwright.sync_api import sync_playwright

from visual import validate

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "dist/web-evidence"
PREFIX = "/scores/m0/"
FILES = {
    "index.html": "text/html",
    "main.js": "text/javascript",
    "revive.js": "text/javascript",
    "revive_bg.wasm": "application/wasm",
    "Bravura-LICENSE.txt": "text/plain",
    "DejaVu-LICENSE.txt": "text/plain",
}


def site_digest(site):
    assert set(p.name for p in site.iterdir()) == FILES.keys(), "Incomplete or dirty site"
    assert all(p.is_file() and not p.is_symlink() for p in site.iterdir())
    for font in ["Bravura-LICENSE.txt", "DejaVu-LICENSE.txt"]:
        assert (site / font).read_bytes() == (ROOT / "fonts" / font).read_bytes()
    return {f: hashlib.sha256((site / f).read_bytes()).hexdigest() for f in FILES}


class LoopbackServer(ThreadingHTTPServer):
    def server_bind(self):
        # Avoid HTTPServer's reverse DNS lookup in an offline test.
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address


def handler(site):
    class Assets(BaseHTTPRequestHandler):
        def do_GET(self):
            name = self.path.removeprefix(PREFIX) or "index.html"
            if not self.path.startswith(PREFIX) or name not in FILES:
                self.send_error(404)
                return
            data = (site / name).read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", FILES[name])
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    return Assets


def read(page):
    return page.evaluate("JSON.parse(document.querySelector('canvas').dataset.frame)")


def settle(page, **expected):
    page.wait_for_function("""expected => {
        const raw = document.querySelector('canvas')?.dataset.frame;
        if (!raw) return false;
        const s = JSON.parse(raw);
        return !s.scheduled && Object.entries(expected).every(([k,v]) => s[k] === v);
    }""", arg=expected)
    state = read(page)
    assert state["builds"] == 1, state
    return state


def capture(page, filename, zoom, selected, scale=1, cdp=None):
    if cdp is None:
        png = page.screenshot(path=OUT / filename)
    else:
        # The CDP override changes the live device metrics independently of
        # Playwright's cached viewport. Capture the whole physical viewport.
        png = base64.b64decode(cdp.send("Page.captureScreenshot")["data"])
        (OUT / filename).write_bytes(png)
    with Image.open(io.BytesIO(png)) as image:
        validate(image.convert("RGB"), zoom=zoom, selected=selected, scale=scale)


def quiet(page):
    # A missed click can legitimately schedule no callbacks.
    page.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")


def click_fade(page, x, y, selected):
    # Observe the actual color in the clear top margin of the highlight on
    # each presented frame. No production test API or timer override required.
    page.evaluate("""() => {
        const c = document.querySelector('canvas');
        const ctx = c.getContext('2d');
        window.samples = [];
        window.probe = new MutationObserver(() => {
            const s = JSON.parse(c.dataset.frame);
            const px = Math.floor((24 + 228 * s.zoom) * s.scale);
            const py = Math.floor((24 + 110 * s.zoom) * s.scale);
            samples.push([s.opacity, ctx.getImageData(px, py, 1, 1).data[2]]);
        });
        probe.observe(c, { attributes: true, attributeFilter: ['data-frame'] });
    }""")
    page.mouse.click(x, y)
    settle(page, selected=selected, opacity=int(selected))
    samples = page.evaluate("() => { probe.disconnect(); return samples; }")
    assert any(0 < a < 1 and 143 < blue < 254 for a, blue in samples), samples
    assert all((b[0] - a[0]) * (1 if selected else -1) >= 0
               for a, b in zip(samples, samples[1:])), samples
    assert (samples[-1][1] < 150 if selected else samples[-1][1] == 255), samples
    return len(samples)


def wheel_samples(page):
    # Instrument the JS -> Rust boundary only in this context. DOM mouse
    # implementations may round synthetic client coordinates to integers.
    before = read(page)["frames"]
    samples = page.evaluate("""async () => {
        const { CanvasDemo } = await import('./revive.js');
        const canvas = document.querySelector('canvas');
        const events = [];
        const wheel = CanvasDemo.prototype.wheel;
        const clock = performance.now.bind(performance);
        const base = Math.ceil(clock()) * 1000;
        CanvasDemo.prototype.wheel = function(...input) {
            const handled = wheel.apply(this, input);
            events.push([...input.slice(0, 3), input[3] - base, this.zoom(), handled]);
            return handled;
        };
        try {
            for (const [us, steps] of [[250, .5], [1500, 1.5], [4125, -.25],
                                        [4125, 1.25], [13375, 2]]) {
                performance.now = () => (base + us) / 1000;
                const event = new WheelEvent('wheel', { deltaY: -steps * 100, cancelable: true });
                Object.defineProperties(event, {
                    clientX: { value: 252.5 }, clientY: { value: 148.25 }
                });
                canvas.dispatchEvent(event);
            }
        } finally {
            delete performance.now;
            CanvasDemo.prototype.wheel = wheel;
        }
        return events;
    }""")
    quiet(page)
    assert len(samples) == 5, samples
    expected = 1
    for sample, delta, time in zip(samples, [.5, 1.5, -.25, 1.25, 2],
                                   [250, 1500, 4125, 4125, 13375]):
        expected *= 1.1 ** delta
        assert sample[:4] == [delta, 252.5, 148.25, time], sample
        assert sample[5] and math.isclose(sample[4], expected, abs_tol=1e-11), sample
    state = read(page)
    assert state["frames"] == before + 1, state
    assert abs(state["zoom"] - 1.61051) < 1e-10, state
    # Probe the displayed left edge of voices after all anchored transforms.
    left = 252.5 + (192 - 228.5) * state["zoom"]
    page.mouse.click(math.floor(left), 148)
    quiet(page)
    assert not read(page)["selected"]
    page.mouse.click(math.ceil(left), 148)
    settle(page, selected=True, opacity=1)


def exercise(browser, url, report):
    context = browser.new_context(viewport={"width": 640, "height": 340},
                                  device_scale_factor=1, service_workers="block")
    context.set_default_timeout(8_000)
    errors = []
    resources = set()

    def restrict(route):
        if route.request.url.startswith(url):
            route.continue_()
        else:
            errors.append(f"External resource {route.request.url}")
            route.abort()

    context.route("**/*", restrict)
    page = context.new_page()
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("requestfailed", lambda r: errors.append(f"Failed {r.url}"))
    page.on("response", lambda r: resources.add(r.url) if r.ok else errors.append(str(r.status)))
    page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
    try:
        page.goto(url)
        assert page.title() == "Revive Graphics M0"
        settle(page, zoom=1, opacity=0, scale=1, selected=False)
        assert resources == {url + path for path in ["", "main.js", "revive.js", "revive_bg.wasm"]}
        capture(page, "100.png", 1, False)
        report.append("PASS local Wasm, clipped rule, chords and lyric, staff, both noteheads and stems")

        page.mouse.move(252, 148)
        page.mouse.down()
        page.locator("canvas").blur()
        page.mouse.up()
        quiet(page)
        assert not read(page)["selected"]
        fade_in = click_fade(page, 252, 148, True)
        assert page.evaluate("document.activeElement === document.querySelector('canvas')")
        page.keyboard.press("Shift+z")
        page.locator("canvas").dispatch_event("keydown", {"key": "z", "repeat": True})
        quiet(page)
        assert read(page)["zoom"] == 1
        page.keyboard.press("z")
        settle(page, zoom=1.25, selected=True, opacity=1)
        capture(page, "125.png", 1.25, True)
        page.mouse.click(252, 148)
        quiet(page)
        assert read(page)["selected"] and not read(page)["scheduled"]
        fade_out = click_fade(page, 309, 179, False)
        page.keyboard.press("z")
        settle(page, zoom=1, selected=False)
        report.append(f"PASS focus loss, shortcut filters, Z, old/new hit points and live fades "
                      f"({fade_in} in, {fade_out} out frames)")

        page.keyboard.press("z")
        settle(page, zoom=1.25)
        page.set_viewport_size({"width": 320, "height": 180})
        page.wait_for_function("document.querySelector('canvas').width === 320")
        settle(page, zoom=1.25)
        cdp = context.new_cdp_session(page)
        cdp.send("Emulation.setDeviceMetricsOverride",
                 {"width": 660, "height": 340, "deviceScaleFactor": 2, "mobile": False})
        settle(page, zoom=1.25, scale=2)
        assert page.evaluate("document.querySelector('canvas').width") == 1320
        page.mouse.click(354, 179)
        quiet(page)
        assert not read(page)["selected"]
        page.mouse.click(264, 179)
        settle(page, selected=True, opacity=1)
        capture(page, "125-dpr2.png", 1.25, True, 2, cdp)
        page.mouse.click(309, 179)
        settle(page, selected=False, opacity=0)
        page.keyboard.press("z")
        state = settle(page, zoom=1, scale=2)
        page.evaluate("new Promise(resolve => setTimeout(resolve, 2050))")
        idle = read(page)["requests"] - state["requests"]
        assert idle == 0 and read(page)["builds"] == 1
        report.append(f"PASS resize, DPR 2, half-open hit region, static layout builds 1, idle requests {idle} over 2.05 s")
        wheel_samples(page)
        report.append("PASS five synthetic fractional zoom samples, times, anchor and one repaint")
        assert not errors, errors
        report.append("PASS no external requests or uncaught errors")
    except Exception:
        report.extend(errors)
        try:
            page.screenshot(path=OUT / "failure.png", timeout=2000)
        except Exception:
            pass
        raise
    finally:
        context.close()


def timeout(signum, frame):
    raise TimeoutError("Chromium package test exceeded 90 seconds")


def main(site):
    if not __debug__:
        raise RuntimeError("Python assertions must be enabled")
    if site in (OUT, *OUT.parents):
        raise RuntimeError("Evidence must be outside the extracted site")
    OUT.mkdir(parents=True, exist_ok=True)
    for name in ["100.png", "125.png", "125-dpr2.png", "failure.png", "report.txt"]:
        (OUT / name).unlink(missing_ok=True)
    commit = os.getenv("GITHUB_SHA") or subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True
    ).stdout.strip() or "local working tree"
    if not os.getenv("GITHUB_SHA") and subprocess.run(
        ["git", "status", "--porcelain"], cwd=ROOT, capture_output=True, text=True
    ).stdout:
        commit += " + local working tree changes"
    report = [f"Source {commit}", "Rust target wasm32-unknown-unknown",
              "tiny-skia software rasterization, Canvas 2D presentation, GPU use unconfirmed",
              f"Playwright {version('playwright')}"]
    try:
        digest = site_digest(site)
        with LoopbackServer(("127.0.0.1", 0), handler(site)) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            signal.signal(signal.SIGALRM, timeout)
            signal.alarm(90)
            try:
                with sync_playwright() as playwright:
                    browser = playwright.chromium.launch(
                        timeout=15_000, channel=os.getenv("REVIVE_BROWSER_CHANNEL")
                    )
                    report.append(f"Chromium {browser.version}")
                    try:
                        exercise(browser, f"http://127.0.0.1:{server.server_port}{PREFIX}", report)
                    finally:
                        browser.close()
            finally:
                signal.alarm(0)
                server.shutdown()
                thread.join()
        assert digest == site_digest(site), "Test changed the site"
        report.append(f"PASS site unchanged, Wasm SHA-256 {digest['revive_bg.wasm']}")
    except Exception:
        report.append("FAIL\n" + traceback.format_exc())
        raise
    finally:
        (OUT / "report.txt").write_text("\n".join(report) + "\n", encoding="utf-8")
        print(*report, sep="\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(strict=True))
