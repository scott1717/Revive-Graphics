"""Check a packaged native executable in a real window on an isolated desktop.

The optional --system-input mode moves the mouse and presses Z. Use it only in
a dedicated test session. Without it, the same window receives scripted winit
user events. Captures come from the exact RGBA frames presented by the host.
"""
import argparse
import ctypes
import os
from pathlib import Path
import queue
from types import SimpleNamespace
import subprocess
import sys
import tempfile
import threading
import time

from PIL import Image
from visual import validate


class NoSystemInput(Exception):
    """No permission or OS-level delivery available to this runner."""


def native_input(pid, action, state):
    if action == "old":
        x, y = 252, 148
    else:
        x, y = 309, 179
    x = round(state.x + x * state.scale)
    y = round(state.y + y * state.scale)
    if sys.platform == "darwin":
        import Quartz as q
        if not getattr(q, "CGPreflightPostEventAccess", lambda: False)():
            raise NoSystemInput("macOS Accessibility permission unavailable")
        if action == "z":
            for down in (True, False):
                q.CGEventPostToPid(pid, q.CGEventCreateKeyboardEvent(None, 6, down))
        else:
            point = (x / state.scale, y / state.scale)
            for event in (q.kCGEventMouseMoved, q.kCGEventLeftMouseDown, q.kCGEventLeftMouseUp):
                q.CGEventPostToPid(pid, q.CGEventCreateMouseEvent(None, event, point, 0))
                time.sleep(0.03)
    elif sys.platform == "win32":
        u = ctypes.windll.user32
        u.SetProcessDPIAware()
        u.GetForegroundWindow.restype = ctypes.c_void_p
        focused = ctypes.c_ulong()
        u.GetWindowThreadProcessId(ctypes.c_void_p(u.GetForegroundWindow()), ctypes.byref(focused))
        if focused.value != pid:
            raise NoSystemInput("The demo is not the foreground window")
        if action == "z":
            for flag in (0, 2):
                u.keybd_event(0x5A, 0, flag, 0)
        else:
            if not u.SetCursorPos(x, y):
                raise NoSystemInput("No interactive Windows desktop")
            time.sleep(0.05)
            for flag in (2, 4):
                u.mouse_event(flag, 0, 0, 0, 0)
    else:
        def xdo(*args):
            return subprocess.check_output(["xdotool", *args], timeout=3, text=True).strip()
        window = xdo("search", "--onlyvisible", "--all", "--pid", str(pid), "--name", "^Revive Graphics M0$")
        if not window.isdecimal():
            raise NoSystemInput("The demo has no unique X11 window")
        xdo("windowfocus", window)
        if action == "z":
            xdo("key", "z")
        else:
            xdo("mousemove", str(x), str(y))
            xdo("click", "1")


def compare_pdf(sheet, output, scale):
    """Align captured page regions with MuPDF's independent 288 dpi rendering."""
    import pymupdf
    from PIL import ImageChops, ImageFilter, ImageStat

    def normalized(image, bounds, size):
        # Match the logical grid and soften differences in subpixel edge coverage.
        return image.resize(size, Image.Resampling.LANCZOS, box=bounds).filter(ImageFilter.GaussianBlur(0.5))

    results = []
    with pymupdf.open(sheet) as pdf:
        assert len(pdf) == 1
        for percent, x, y, w, h in [(100, 96, 114, 420, 200), (125, 43.5, 428, 525, 250)]:
            pix = pdf[0].get_pixmap(matrix=pymupdf.Matrix(4, 4), alpha=False,
                                    clip=pymupdf.Rect(x, y, x + w, y + h))
            printed = Image.frombytes("RGB", (pix.width, pix.height), pix.samples)
            assert printed.size == (4*w, 4*h), "PDF sample is cropped"
            bounds = tuple(coord * scale for coord in (24, 24, 24+w, 24+h))
            with Image.open(output / f"{percent}.png") as capture:
                screen = normalized(capture.convert("RGB"), bounds, (w, h))
            diff = ImageChops.difference(screen, normalized(printed, None, (w, h)))
            rms = max(ImageStat.Stat(diff).rms)
            assert rms < 8, f"Native and PDF charts differ at {percent}% (RMS {rms:.2f})"
            results.append(f"{percent}% PDF vs window, largest channel RMS {rms:.2f} / 255")
    return "\n".join(results) + "\n"


def exercise(process, buffers, out, system_input, log):
    messages = queue.Queue()

    def receive():
        for line in process.stdout:
            messages.put(line.strip())
        messages.put("closed")

    threading.Thread(target=receive, daemon=True).start()
    deadline = time.monotonic() + 30

    def send(command):
        process.stdin.write(command + "\n")
        process.stdin.flush()

    fields = "us requests builds zoom alpha selected width height scale x y pending".split()

    def wait(kind):
        until = min(deadline, time.monotonic() + 8)
        while time.monotonic() < until:
            try:
                line = messages.get(timeout=max(0.001, until - time.monotonic()))
            except queue.Empty:
                break
            log.write(line + "\n")
            if line == "closed":
                raise RuntimeError(f"Native app exited early with status {process.poll()}")
            tag, *values = line.split()
            if tag != kind:
                continue
            if tag == "input":
                return tuple(map(int, values))
            state = SimpleNamespace(**dict(zip(fields, map(float, values), strict=True)))
            assert state.builds == 1, "Layout rebuilt while presenting"
            return state
        raise TimeoutError(f"Missing {kind} in the native app's event log")

    def status():
        send("status")
        return wait("status")

    def capture(percent, selected):
        send(str(percent))
        state = wait("capture")
        assert state.zoom == percent / 100 and state.selected == state.alpha == int(selected)
        size = (int(state.width), int(state.height))
        image = Image.frombytes("RGBA", size, (buffers / f"{percent}.rgba").read_bytes())
        image.save(out / f"{percent}.png")
        validate(image.convert("RGB"), zoom=state.zoom, selected=selected, scale=state.scale)

    def input_event(command, hit=True):
        if system_input:
            try:
                native_input(process.pid, command, status())
                us, handled = wait("input")
            except (ImportError, OSError, subprocess.SubprocessError) as exc:
                raise NoSystemInput(str(exc)) from exc
        else:
            send(command)
            us, handled = wait("input")
        assert bool(handled) == hit, (command, handled)
        return us

    def fade(command, target):
        start = input_event(command)
        alphas = []
        while True:
            state = wait("frame")
            assert state.selected == target
            alphas.append(state.alpha)
            if state.alpha == target and not state.pending:
                break
        elapsed = state.us - start
        assert 200_000 <= elapsed < 1_000_000, elapsed
        assert any(0 < alpha < 1 for alpha in alphas), "No intermediate fade frame"
        assert alphas == sorted(alphas, reverse=not target)
        return elapsed / 1000

    wait("frame")
    time.sleep(0.3)
    scale = status().scale
    capture(100, False)
    fade_in = fade("old", 1)
    input_event("z")
    assert wait("frame").zoom == 1.25
    capture(125, True)
    input_event("old", hit=False)
    before = status()
    assert before.alpha == before.selected == 1
    send("resize")
    while True:
        after = wait("frame")
        if (after.width, after.height) != (before.width, before.height):
            break
    assert after.zoom == 1.25 and after.selected
    fade_out = fade("new", 0)
    input_event("z")
    assert wait("frame").zoom == 1
    time.sleep(0.15)
    idle = status()
    time.sleep(2)
    end = status()
    assert end.us - idle.us >= 2_000_000
    assert end.pending == idle.pending == 0 and end.requests == idle.requests
    assert end.alpha == end.selected == 0
    send("quit")
    assert process.wait(timeout=5) == 0
    report = f"""OS {sys.platform}, software rendering via tiny-skia and softbuffer
Input {'OS-injected pointer and keyboard' if system_input else 'synthetic winit user events'}
Verified both presented buffers at device scale {end.scale:g}
Verified chord alignment, clipped rule, staff, noteheads, stem joins and selection
Fade-in completion {fade_in:.2f} ms, fade-out completion {fade_out:.2f} ms including frame scheduling
Verified keyboard zoom, old and new hit points, native window resize
Static layout builds 1, app-requested frames in two idle seconds 0
Hardware pinch untested
"""
    if sheet := os.environ.get("REVIVE_PDF"):
        report += compare_pdf(sheet, out, scale)
    return report


def run(executable, output, system_input):
    with tempfile.TemporaryDirectory() as work:
        buffers = Path(work) / "buffers"
        trace = "native.log" if system_input else "synthetic.log"
        with (output / trace).open("w") as log:
            app = subprocess.Popen([executable, "--probe", buffers], cwd=work, stdin=subprocess.PIPE,
                                   stdout=subprocess.PIPE, text=True)
            try:
                return exercise(app, buffers, output, system_input, log)
            finally:
                if app.poll() is None:
                    app.kill()
                app.wait(timeout=5)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--system-input", action="store_true", help="Dedicated desktop only")
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("The acceptance test requires Python assertions")
    executable = args.executable.resolve(strict=True)
    output = args.evidence.resolve()
    output.mkdir(exist_ok=True, parents=True)
    try:
        report = run(executable, output, args.system_input)
    except NoSystemInput as exc:
        warning = f"OS input unavailable ({exc}). Retrying with synthetic input.\n"
        print("::warning::" + warning.strip())
        report = warning + run(executable, output, False)
    print(report)
    (output / "report.txt").write_text(report, encoding="utf-8")


if __name__ == "__main__":
    main()
