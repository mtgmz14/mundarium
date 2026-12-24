#!/usr/bin/env python3
"""Builds the icon files from pictures of the emblem.

    cargo run --release -p mundarium -- studio --emblem DIR
    python3 tools/icons.py DIR assets/icon

Only the standard library is needed. Small sizes go into the .ico as plain bitmaps, because older resource compilers and
parts of Windows do not read PNG there; the largest one is a PNG, as Windows expects.
"""
import struct
import sys
import zlib
from pathlib import Path


def rgba(path):
    """Pixels of an 8-bit RGBA picture without interlacing."""
    data = Path(path).read_bytes()
    pos, idat, size = 8, b"", (0, 0)
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos : pos + 8])
        body = data[pos + 8 : pos + 8 + n]
        pos += 12 + n
        if kind == b"IHDR":
            w, h, depth, colour = struct.unpack(">IIBB", body[:10])
            assert (depth, colour) == (8, 6), path
            size = (w, h)
        elif kind == b"IDAT":
            idat += body
    w, h = size
    raw, out, last = zlib.decompress(idat), [], bytearray(w * 4)
    for y in range(h):
        kind, row = raw[y * (w * 4 + 1)], bytearray(raw[y * (w * 4 + 1) + 1 : (y + 1) * (w * 4 + 1)])
        for x in range(w * 4):
            a, b = row[x - 4] if x >= 4 else 0, last[x]
            c = last[x - 4] if x >= 4 else 0
            p = a + b - c
            near = min((abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c))[2]
            row[x] = row[x] + (0, a, b, (a + b) // 2, near)[kind] & 255
        out.append(bytes(row))
        last = row
    return w, h, out


def bitmap(path):
    w, h, rows = rgba(path)
    body = b"".join(bytes(v for x in range(0, w * 4, 4) for v in (r[x + 2], r[x + 1], r[x], r[x + 3])) for r in reversed(rows))
    mask = bytes((w + 31) // 32 * 4 * h)
    return struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, len(body) + len(mask), 0, 0, 0, 0) + body + mask


def main(src, dst):
    src, dst = Path(src), Path(dst)
    dst.mkdir(parents=True, exist_ok=True)
    parts = [(n, bitmap(src / f"emblem-{n}.png")) for n in (16, 24, 32, 48, 64, 128)] + [(256, (src / "emblem-256.png").read_bytes())]
    at, head, body = 6 + 16 * len(parts), struct.pack("<HHH", 0, 1, len(parts)), b""
    for n, data in parts:
        head += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), at + len(body))
        body += data
    (dst / "mundarium.ico").write_bytes(head + body)
    kinds = [(b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)]
    body = b"".join(k + struct.pack(">I", 8 + len(d)) + d for k, d in ((k, (src / f"emblem-{n}.png").read_bytes()) for k, n in kinds))
    (dst / "mundarium.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)
    for n in (64, 256, 512):
        (dst / f"mundarium-{n}.png").write_bytes((src / f"emblem-{n}.png").read_bytes())
    print(*sorted(f"{p.name} {p.stat().st_size}" for p in dst.iterdir()), sep="\n")


if __name__ == "__main__":
    main(*sys.argv[1:3])
