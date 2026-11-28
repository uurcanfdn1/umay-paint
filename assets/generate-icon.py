"""Generate the Umay Paint app icon without any third-party Python packages."""

from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path


OUT = Path(__file__).resolve().parent


def inside_round_square(x: float, y: float, left: float, top: float, right: float, bottom: float, radius: float) -> bool:
    cx = min(max(x, left + radius), right - radius)
    cy = min(max(y, top + radius), bottom - radius)
    return (x - cx) ** 2 + (y - cy) ** 2 <= radius ** 2


def ellipse(x: float, y: float, cx: float, cy: float, rx: float, ry: float) -> bool:
    return ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1


def distance_to_segment(x: float, y: float, x0: float, y0: float, x1: float, y1: float) -> float:
    vx, vy = x1 - x0, y1 - y0
    t = max(0.0, min(1.0, ((x - x0) * vx + (y - y0) * vy) / (vx * vx + vy * vy)))
    return math.hypot(x - (x0 + t * vx), y - (y0 + t * vy))


def pixel(x: float, y: float) -> tuple[int, int, int, int]:
    if not inside_round_square(x, y, 12, 12, 244, 244, 50):
        return (0, 0, 0, 0)

    color = (26, 39, 47, 255)
    if inside_round_square(x, y, 17, 17, 239, 239, 45):
        color = (30, 52, 60, 255)

    # The painter's palette is the unmistakable Paint app silhouette.
    if ellipse(x, y, 122, 130, 93, 83):
        color = (228, 241, 239, 255)
    if ellipse(x, y, 122, 130, 86, 76):
        color = (251, 253, 249, 255)
    for cx, cy, radius, ink in [
        (83, 87, 15, (245, 113, 108, 255)),
        (121, 74, 15, (251, 186, 66, 255)),
        (163, 95, 15, (92, 197, 148, 255)),
        (75, 137, 15, (76, 159, 239, 255)),
        (98, 177, 14, (159, 123, 237, 255)),
    ]:
        if ellipse(x, y, cx, cy, radius, radius):
            color = ink
    # An ergonomic thumb hole in the bottom-right.
    if ellipse(x, y, 160, 165, 20, 20):
        color = (31, 53, 61, 255)

    # Paintbrush spanning the palette: deep outline, teal handle and gold tip.
    brush = distance_to_segment(x, y, 112, 202, 209, 71)
    if brush <= 11:
        color = (42, 58, 65, 255)
    if brush <= 7:
        color = (29, 166, 170, 255)
    if distance_to_segment(x, y, 181, 108, 192, 93) <= 10:
        color = (228, 236, 236, 255)
    if distance_to_segment(x, y, 194, 92, 211, 64) <= 10:
        color = (239, 166, 78, 255)
    if ellipse(x, y, 213, 62, 7, 13):
        color = (255, 203, 107, 255)
    return color


def render(size: int) -> bytes:
    # 3x supersampling smooths downscaled icons and round contours.
    scale = 3 if size <= 64 else 2
    rgba = bytearray()
    for y in range(size):
        for x in range(size):
            sums = [0, 0, 0, 0]
            for sy in range(scale):
                for sx in range(scale):
                    sample = pixel((x + (sx + 0.5) / scale) * 256 / size, (y + (sy + 0.5) / scale) * 256 / size)
                    for c in range(4):
                        sums[c] += sample[c]
            rgba.extend(v // (scale * scale) for v in sums)
    return bytes(rgba)


def png(size: int, rgba: bytes) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    rows = b"".join(b"\0" + rgba[y * size * 4 : (y + 1) * size * 4] for y in range(size))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def dib(size: int, rgba: bytes) -> bytes:
    # Standard Windows ICO bitmap payload (BGRA XOR + 1-bit AND mask).
    xor = bytearray()
    mask = bytearray()
    mask_stride = ((size + 31) // 32) * 4
    for y in range(size - 1, -1, -1):
        row = rgba[y * size * 4 : (y + 1) * size * 4]
        for x in range(size):
            r, g, b, a = row[x * 4 : x * 4 + 4]
            xor.extend((b, g, r, a))
        row_mask = bytearray(mask_stride)
        for x in range(size):
            if row[x * 4 + 3] < 128:
                row_mask[x // 8] |= 1 << (7 - x % 8)
        mask.extend(row_mask)
    header = struct.pack("<IIIHHIIIIII", 40, size, size * 2, 1, 32, 0, len(xor) + len(mask), 0, 0, 0, 0)
    return header + xor + mask


def main() -> None:
    image = render(256)
    (OUT / "umay-paint.png").write_bytes(png(256, image))
    sizes = [16, 24, 32, 48, 64, 256]
    # Windows Vista and newer accepts compressed PNG payloads in ICO files.
    # This keeps the icon small while preserving all six icon dimensions.
    images = [png(size, render(size)) for size in sizes]
    icon = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    position = 6 + len(images) * 16
    for size, content in zip(sizes, images):
        icon.extend(struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(content), position))
        position += len(content)
    for content in images:
        icon.extend(content)
    (OUT / "umay-paint.ico").write_bytes(icon)
    print(f"Generated PNG and ICO for Umay Paint ({len(icon)} bytes)")


if __name__ == "__main__":
    main()
