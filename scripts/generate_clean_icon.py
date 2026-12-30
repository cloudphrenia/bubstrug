#!/usr/bin/env python3
"""Generate a clean, original placeholder 512x512 RGBA PNG app icon (zero SWF assets)."""
import math, struct, zlib, sys

def write_png(path, w, h, rgba):
    def chunk(ctype, cdata):
        return struct.pack(">I", len(cdata)) + ctype + cdata + struct.pack(">I", zlib.crc32(ctype + cdata) & 0xFFFFFFFF)
    raw = bytearray()
    stride = w * 4
    for y in range(h):
        raw.append(0)
        raw.extend(rgba[y*stride:(y+1)*stride])
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", ihdr))
        f.write(chunk(b"IDAT", zlib.compress(bytes(raw), 9)))
        f.write(chunk(b"IEND", b""))

def main():
    out_path = sys.argv[1]
    w = h = 512
    rgba = bytearray(w * h * 4)
    # Rounded square macOS icon silhouette + clean geometric arcade bubble & upward chevron
    margin = 42.0
    corner_r = 104.0
    half = w * 0.5
    inner_half = half - margin - corner_r

    for y in range(h):
        for x in range(w):
            px = x + 0.5
            py = y + 0.5
            dx = max(abs(px - half) - inner_half, 0.0)
            dy = max(abs(py - half) - inner_half, 0.0)
            sd_box = math.hypot(dx, dy) - corner_r
            if sd_box > 1.0:
                continue
            box_a = max(0.0, min(1.0, 0.5 - sd_box))

            # Background slate-indigo vertical gradient
            t = py / h
            r = 34.0 * (1.0 - t) + 18.0 * t
            g = 38.0 * (1.0 - t) + 20.0 * t
            b = 54.0 * (1.0 - t) + 32.0 * t

            # Subtle gold border ring inside rounded square
            if -14.0 < sd_box < -4.0:
                r, g, b = 232.0, 195.0, 62.0

            # Large stylized glossy bubble centered slightly above middle
            bcx, bcy, br = 256.0, 218.0, 118.0
            bd = math.hypot(px - bcx, py - bcy)
            if bd < br + 1.0:
                ba = max(0.0, min(1.0, br + 0.5 - bd))
                # Phong-like highlight offset upper-left
                hd = math.hypot(px - (bcx - 38.0), py - (bcy - 40.0)) / (br * 1.45)
                lit = max(0.0, 1.0 - hd)
                cr = min(255.0, 145.0 + 110.0 * lit)
                cg = min(255.0, 26.0 + 115.0 * (lit ** 2.2))
                cb = min(255.0, 32.0 + 100.0 * (lit ** 2.6))
                # Specular glint dot
                spec = math.hypot(px - (bcx - 42.0), py - (bcy - 44.0))
                if spec < 24.0:
                    s = (1.0 - spec / 24.0) ** 2
                    cr = cr + (255.0 - cr) * s * 0.75
                    cg = cg + (255.0 - cg) * s * 0.75
                    cb = cb + (255.0 - cb) * s * 0.75
                r = r * (1.0 - ba) + cr * ba
                g = g * (1.0 - ba) + cg * ba
                b = b * (1.0 - ba) + cb * ba

            # Upward golden harpoon chevron + shaft below bubble
            shaft = abs(px - 256.0) < 9.0 and 330.0 <= py <= 436.0
            chev_y = py - 300.0
            chev = (0.0 <= chev_y <= 48.0) and (abs(px - 256.0) <= chev_y * 0.95) and (abs(px - 256.0) >= max(0.0, (chev_y - 22.0) * 0.95))
            if shaft or chev:
                r, g, b = 250.0, 222.0, 72.0

            o = (y * w + x) * 4
            rgba[o] = int(max(0, min(255, r)))
            rgba[o+1] = int(max(0, min(255, g)))
            rgba[o+2] = int(max(0, min(255, b)))
            rgba[o+3] = int(round(box_a * 255))

    write_png(out_path, w, h, bytes(rgba))

if __name__ == "__main__":
    main()
