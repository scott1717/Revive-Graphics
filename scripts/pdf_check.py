"""Reopen vector sheets with MuPDF, check both placements and compare multiple OS exports."""
from pathlib import Path
import sys
import pymupdf
from PIL import Image, ImageChops
from visual import require, validate


def verify(path):
    with pymupdf.open(path) as doc:
        require(doc.is_pdf and not doc.is_repaired and len(doc)==1, "expected one valid PDF page")
        page = doc[0]
        require(tuple(page.rect)==(0,0,612,792), "expected US Letter portrait")
        require(not page.get_images() and len(page.get_drawings()) >= 10, "expected vector paths")
        pix = page.get_pixmap(matrix=pymupdf.Matrix(4,4), alpha=False)
        im = Image.frombytes("RGB", (pix.width, pix.height), pix.samples)
    validate(im, (96,114), scale=4)
    validate(im, (43.5,428), 1.25, True, 4)
    print(f"{path}: Letter, two vector charts, music, lyric, chords, clip and highlight OK")
    return im


def compare(paths):
    first = verify(paths[0])
    for p in paths[1:]:
        delta = ImageChops.difference(first, verify(p))
        max_delta = max(peak for _, peak in delta.getextrema())
        print(f"{p}: maximum channel difference from {paths[0]} at 288 dpi = {max_delta}")
        require(max_delta <= 4, "different PDF geometry or color")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("usage: pdf_check.py SHEET.pdf [OTHER.pdf ...]")
    compare(list(map(Path,sys.argv[1:])))
