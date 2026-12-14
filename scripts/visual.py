"""Read the actual output as pixels. No calls to the Rust scene or renderer."""
from itertools import groupby
from math import ceil, floor


def require(ok, message):
    if not ok:
        raise AssertionError(message)


def validate(image, origin=(24, 24), zoom=1.0, selected=False, scale=1.0):
    """Check one complete chart in a PIL screenshot or rasterized Letter sheet."""
    image = image.convert("RGB")
    x0, y0 = (c * scale for c in origin)
    k = zoom * scale
    require(x0 + 420 * k <= image.width + 1 and y0 + 200 * k <= image.height + 1,
            f"cropped chart in {image.size} at {origin}, zoom {zoom}, scale {scale}")

    def x(u):
        return x0 + k * u

    def y(v):
        return y0 + k * v

    def pixels(l, t, r, b):
        return list(image.crop((floor(x(l)), floor(y(t)), ceil(x(r)), ceil(y(b)))).get_flattened_data())

    def dark(p):
        return max(p) < 185

    def white(p):
        return min(p) > 235

    def mark(u, v, radius=0.85):
        return any(map(dark, pixels(u-radius, v-radius, u+radius, v+radius)))

    # A scope leak hides the lyric or the staff. An absent clip extends the rule.
    for u in (49, 99, 192, 263, 370):
        require(mark(u, 48), f"missing rule at {u}")
    for u in (30, 44, 376, 390):
        require(not mark(u, 48), f"rule exceeds clip at {u}")
    for u in (48, 192):
        chord = pixels(u, 69, u+13, 89)
        require(any(g > r+40 and b > r+30 for r,g,b in chord), f"chord at {u}")
        require(any(map(dark, pixels(u, 115, u+11, 128))), f"lyric at {u}")
        require(not any(map(dark, pixels(u-9, 69, u-1, 89))), f"misplaced chord at {u}")

    for i, char in enumerate("We lift our voices together"):
        if char != " ":
            u = 48 + 12*i
            require(any(map(dark, pixels(u, 113, u+11, 129))), f"missing character {i}")
    for u in (196, 228, 260):
        p = image.getpixel((int(x(u)), int(y(135))))
        require((p[0] > 230 and p[0]-p[2] > 65) if selected else white(p),
                f"wrong highlight at {u} (expected selected={selected}): {p}")
    for u in (189, 267):
        require(white(image.getpixel((int(x(u)), int(y(135))))), "highlight overflow")

    for u in (49, 120, 211, 370):
        column = (dark(image.getpixel((int(x(u)), j))) for j in range(ceil(y(147)), floor(y(190))))
        groups = sum(1 for ink, _ in groupby(column) if ink)
        require(groups == 5, f"expected five staff lines at x={u}, found {groups}")
        for v in range(152, 185, 8):
            require(mark(u,v), f"staff gap at {(u,v)}")
        require(not mark(44, 160) and not mark(376, 160), "staff too long")

    # Both heads have ink on the sides and only the half note has a white center.
    for u, v in ((144, 180), (264, 156)):
        require(mark(u+1, v) and mark(u+8, v), f"notehead outline at {u}")
    require(all(map(dark, pixels(147.5, 179, 150, 181))), "quarter note is not solid")
    require(any(map(white, pixels(267, 155, 270, 157))), "half note lacks counter")
    for u, start, end in ((152.88, 152, 179), (264.56, 157, 184)):
        # Each physical row must contain ink across the stem, including its join.
        for j in range(ceil(y(start)), floor(y(end))):
            row = [image.getpixel((i, j)) for i in range(floor(x(u-1)), ceil(x(u+1)))]
            require(any(map(dark, row)), f"stem gap at x={u}, row={j}")
