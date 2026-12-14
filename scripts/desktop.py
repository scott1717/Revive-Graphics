"""Native builds share a single driver. Python 3.12 or newer is required."""
import argparse
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent.parent
DEMO = "revive-graphics-demo"
TARGET = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
BIN = DEMO + (".exe" if sys.platform == "win32" else "")
APP = Path("Revive Graphics M0.app/Contents")
BINARY = APP / "MacOS" / BIN if sys.platform == "darwin" else Path(BIN)


def call(*cmd, **kwargs):
    print("+", *cmd, flush=True)
    subprocess.run(cmd, check=True, **kwargs)


def fonts():
    for line in Path("fonts/SHA256SUMS").read_text().splitlines():
        expected, filename = line.split()
        if hashlib.sha256(Path(filename).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Font checksum does not match: {filename}")


def artifact(name, default, folder):
    path = Path(os.getenv(name, default)).resolve()
    if not path.is_relative_to(folder) or path == folder:
        raise SystemExit(f"{name} must be inside {folder}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.unlink(missing_ok=True)
    return path


def stage_files(source, stage, revision):
    dest = stage / BINARY
    dest.parent.mkdir(exist_ok=True, parents=True)
    shutil.copy2(source, dest)
    if sys.platform == "darwin":
        with (stage / APP / "Info.plist").open("wb") as plist:
            plistlib.dump(dict(CFBundleExecutable=BIN, CFBundleName="Revive Graphics M0",
                               CFBundleIdentifier="com.github.scott1717.revive-graphics-demo",
                               CFBundleShortVersionString="0.1.0", CFBundleVersion="1",
                               CFBundlePackageType="APPL", NSHighResolutionCapable=True), plist)
        (stage / APP / "Resources").mkdir()
    for f in Path("fonts").glob("*-LICENSE.txt"):
        shutil.copy2(f, stage / f.name)
    license_names = ["Bravura-LICENSE.txt", "DejaVu-LICENSE.txt"]
    if not all((stage / name).stat().st_size for name in license_names):
        raise SystemExit("Both font licenses must be included")
    launch = "Open Revive Graphics M0.app" if sys.platform == "darwin" else f"Launch {BIN}"
    guide = f"""Revive Graphics M0
Source {revision}
Target {TARGET}

{launch}. The app is unsigned. DejaVu Sans Mono and Bravura are embedded.
Click voices to fade the highlight in and out. Press Z to zoom and resize the window.
For a Letter sheet use "./{BINARY}" --export-pdf sheet.pdf from this folder.
Print at Actual Size (100%), portrait, with fit disabled.
"""
    (stage / "START.txt").write_text(guide, encoding="utf-8")
    if sys.platform == "darwin":
        for name in [*license_names, "START.txt"]:
            shutil.copy2(stage / name, stage / APP / "Resources" / name)


def extract(archive, dest):
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as z:
            z.extractall(dest)
    else:
        with tarfile.open(archive, "r:gz") as tar:
            tar.extractall(dest, filter="data")
    result = (dest / BINARY).resolve(strict=True)
    if not os.access(result, os.X_OK):
        raise SystemExit("Lost execute permissions")
    return result


def package(platform):
    from pdf_check import verify
    folder = (ROOT / "dist" / platform).resolve()
    suffix = ".zip" if platform == "windows" else ".tar.gz"
    archive = artifact("REVIVE_ARCHIVE", folder / f"{DEMO}-{TARGET}{suffix}", folder)
    sheet = artifact("REVIVE_PDF", folder / f"Revive-Graphics-M0-{platform}.pdf", folder)
    if not archive.name.endswith(suffix) or sheet.suffix != ".pdf":
        raise SystemExit("Unexpected archive or PDF extension")
    env = os.environ.copy()
    if platform == "windows":
        # Link the MSVC runtime into the executable for clean machines.
        env["RUSTFLAGS"] = env.get("RUSTFLAGS", "") + " -C target-feature=+crt-static"
    call("cargo", "build", "--release", "--locked", "-p", DEMO, "--bin", DEMO, "--target", TARGET, env=env)
    source = Path(os.getenv("CARGO_TARGET_DIR", "target")) / TARGET / "release" / BIN
    revision = os.getenv("GITHUB_SHA") or subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp).resolve()
        if root.is_relative_to(ROOT):
            raise SystemExit("Use a system temporary directory outside the checkout")
        stage, work = root / "stage", root / "launch"
        work.mkdir()
        stage_files(source, stage, revision)
        if platform == "windows":
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
                for item in stage.iterdir():
                    z.write(item, item.name)
        else:
            with tarfile.open(archive, "w:gz") as tar:
                for item in stage.iterdir():
                    tar.add(item, arcname=item.name)
        exe = extract(archive, root / "unpacked")
        call(exe, "--export-pdf", sheet, cwd=work, timeout=30)
        verify(sheet)
    print(f"Archive {archive}\nPDF {sheet}")


def live(platform):
    archive = Path(os.environ["REVIVE_ARCHIVE"]).resolve(strict=True)
    with tempfile.TemporaryDirectory() as temp:
        exe = extract(archive, Path(temp))
        command = [sys.executable, "scripts/live.py", str(exe), "dist/live-evidence"]
        if os.getenv("GITHUB_ACTIONS") == "true":
            command.append("--system-input")
        if platform == "linux" and not os.getenv("DISPLAY"):
            command = ["xvfb-run", "-a", *command]
        call(*command, timeout=100)


def main():
    os.chdir(ROOT)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=["macos", "windows", "linux"])
    parser.add_argument("action", choices=["build", "run", "test", "check", "package", "live"])
    parser.add_argument("args", nargs="*")
    args = parser.parse_args()
    if args.platform != {"darwin":"macos", "linux":"linux", "win32":"windows"}[sys.platform]:
        parser.error("Select the script for this operating system")
    fonts()
    if args.action == "run":
        call("cargo", "run", "--locked", "-p", DEMO, "--", *args.args)
    elif args.action == "package":
        package(args.platform)
    elif args.action == "live":
        live(args.platform)
    else:
        if args.action == "check":
            call("cargo","fmt","--all","--","--check")
            call("cargo","clippy","--workspace","--locked","--all-targets","--","-D","warnings")
        if args.action in ("check", "build"):
            call("cargo","build","--locked","--workspace")
        if args.action in ("check", "test"):
            call("cargo","test","--workspace","--locked")


if __name__ == "__main__":
    main()
