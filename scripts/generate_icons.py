#!/usr/bin/env python3
"""Generate crisp Stay Awake application and system tray PNG icons using pure Python stdlib."""
import math
import os
import struct
import zlib

OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "src-tauri", "icons")
os.makedirs(OUT_DIR, exist_ok=True)


def write_png(path, width, height, rgba_bytes):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(rgba_bytes[y * stride : (y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def clamp(v, lo=0.0, hi=1.0):
    return max(lo, min(hi, v))


def smoothstep(edge0, edge1, x):
    t = clamp((x - edge0) / (edge1 - edge0))
    return t * t * (3.0 - 2.0 * t)


def mix(a, b, t):
    return a + (b - a) * t


def blend(dst, src_rgb, src_a):
    sa = clamp(src_a)
    da = dst[3]
    out_a = sa + da * (1.0 - sa)
    if out_a < 1e-6:
        return [0.0, 0.0, 0.0, 0.0]
    return [
        (src_rgb[0] * sa + dst[0] * da * (1.0 - sa)) / out_a,
        (src_rgb[1] * sa + dst[1] * da * (1.0 - sa)) / out_a,
        (src_rgb[2] * sa + dst[2] * da * (1.0 - sa)) / out_a,
        out_a,
    ]


def sd_rounded_box(px, py, bx, by, r):
    qx = abs(px) - bx + r
    qy = abs(py) - by + r
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r


def sd_segment(px, py, ax, ay, bx, by):
    pax, pay = px - ax, py - ay
    bax, bay = bx - ax, by - ay
    h = clamp((pax * bax + pay * bay) / (bax * bax + bay * bay + 1e-9))
    return math.hypot(pax - bax * h, pay - bay * h)


def render_app_icon(size):
    """Dark rounded squircle with a crisp luminous emerald power/awake arc & center pulse dot."""
    buf = bytearray(size * size * 4)
    aa = 1.6 / size
    for y in range(size):
        for x in range(size):
            px = (x + 0.5) / size - 0.5
            py = (y + 0.5) / size - 0.5
            c = [0.0, 0.0, 0.0, 0.0]

            # Outer rounded square background
            d_box = sd_rounded_box(px, py, 0.44, 0.44, 0.19)
            a_box = 1.0 - smoothstep(-aa, aa, d_box)
            if a_box > 0.0:
                grad_t = clamp((py + 0.45) / 0.9)
                bg = (
                    mix(0.085, 0.035, grad_t),
                    mix(0.115, 0.055, grad_t),
                    mix(0.145, 0.080, grad_t),
                )
                # Subtle radial teal glow inside
                r_glow = math.hypot(px, py + 0.04)
                glow = math.exp(-r_glow * r_glow * 12.0) * 0.24
                bg = (
                    clamp(bg[0] + glow * 0.10),
                    clamp(bg[1] + glow * 0.78),
                    clamp(bg[2] + glow * 0.58),
                )
                c = blend(c, bg, a_box)

                # Inner hairline border
                d_border = abs(d_box + 0.014) - 0.008
                a_border = (1.0 - smoothstep(-aa, aa, d_border)) * 0.28 * a_box
                c = blend(c, (0.35, 0.85, 0.68), a_border)

                # Power ring arc (gap at top: angles around -pi/2)
                r = math.hypot(px, py - 0.015)
                ang = math.atan2(py - 0.015, px)
                # Top is -pi/2; gap width +-0.58 rad
                dist_from_top = abs(math.atan2(math.sin(ang + math.pi / 2), math.cos(ang + math.pi / 2)))
                ring_radius = 0.215
                ring_half_w = 0.036
                if dist_from_top >= 0.58:
                    d_ring = abs(r - ring_radius) - ring_half_w
                else:
                    # Rounded end caps at +-0.58 from top
                    cap_a1 = -math.pi / 2 + 0.58
                    cap_a2 = -math.pi / 2 - 0.58
                    d1 = math.hypot(px - math.cos(cap_a1) * ring_radius, (py - 0.015) - math.sin(cap_a1) * ring_radius)
                    d2 = math.hypot(px - math.cos(cap_a2) * ring_radius, (py - 0.015) - math.sin(cap_a2) * ring_radius)
                    d_ring = min(d1, d2) - ring_half_w

                # Soft glow around arc
                arc_glow = math.exp(-max(d_ring, 0.0) * 18.0) * 0.30
                c = blend(c, (0.16, 0.90, 0.62), arc_glow * a_box)

                a_ring = (1.0 - smoothstep(-aa, aa, d_ring)) * a_box
                fg_t = clamp((py + 0.24) / 0.48)
                fg = (mix(0.45, 0.14, fg_t), mix(0.98, 0.80, fg_t), mix(0.76, 0.56, fg_t))
                c = blend(c, fg, a_ring)

                # Vertical top stem
                d_stem = sd_segment(px, py, 0.0, -0.275, 0.0, -0.075) - 0.036
                stem_glow = math.exp(-max(d_stem, 0.0) * 18.0) * 0.28
                c = blend(c, (0.20, 0.92, 0.66), stem_glow * a_box)
                a_stem = (1.0 - smoothstep(-aa, aa, d_stem)) * a_box
                c = blend(c, (0.58, 1.0, 0.82), a_stem)

                # Crisp subtle center dot (represents awake / active cursor)
                d_dot = math.hypot(px, py - 0.045) - 0.036
                a_dot = (1.0 - smoothstep(-aa, aa, d_dot)) * 0.92 * a_box
                c = blend(c, (0.92, 1.0, 0.96), a_dot)

            idx = (y * size + x) * 4
            buf[idx] = int(clamp(c[0]) * 255 + 0.5)
            buf[idx + 1] = int(clamp(c[1]) * 255 + 0.5)
            buf[idx + 2] = int(clamp(c[2]) * 255 + 0.5)
            buf[idx + 3] = int(clamp(c[3]) * 255 + 0.5)
    return bytes(buf)


def render_tray_icon(size, style):
    """Crisp high-contrast tray icon (transparent background) for GNOME top bar."""
    buf = bytearray(size * size * 4)
    aa = 0.9 / size
    colors = {
        "idle": (0.78, 0.83, 0.89),
        "active": (0.20, 0.88, 0.60),
        "paused": (0.96, 0.72, 0.22),
        "error": (0.96, 0.36, 0.36),
    }
    fg = colors[style]

    for y in range(size):
        for x in range(size):
            px = (x + 0.5) / size - 0.5
            py = (y + 0.5) / size - 0.5
            c = [0.0, 0.0, 0.0, 0.0]

            if style == "active":
                d_bg = math.hypot(px, py) - 0.44
                a_bg = (1.0 - smoothstep(-aa, aa, d_bg)) * 0.14
                c = blend(c, fg, a_bg)

            r = math.hypot(px, py - 0.03)
            ang = math.atan2(py - 0.03, px)
            dist_from_top = abs(math.atan2(math.sin(ang + math.pi / 2), math.cos(ang + math.pi / 2)))
            ring_r = 0.295
            ring_w = 0.056
            if dist_from_top >= 0.64:
                d_ring = abs(r - ring_r) - ring_w
            else:
                a1 = -math.pi / 2 + 0.64
                a2 = -math.pi / 2 - 0.64
                d1 = math.hypot(px - math.cos(a1) * ring_r, (py - 0.03) - math.sin(a1) * ring_r)
                d2 = math.hypot(px - math.cos(a2) * ring_r, (py - 0.03) - math.sin(a2) * ring_r)
                d_ring = min(d1, d2) - ring_w
            a_ring = 1.0 - smoothstep(-aa, aa, d_ring)
            c = blend(c, fg, a_ring)

            d_stem = sd_segment(px, py, 0.0, -0.355, 0.0, -0.145) - 0.056
            a_stem = 1.0 - smoothstep(-aa, aa, d_stem)
            c = blend(c, fg, a_stem)

            if style == "active":
                d_dot = math.hypot(px, py - 0.085) - 0.052
                c = blend(c, (0.94, 1.0, 0.97), 1.0 - smoothstep(-aa, aa, d_dot))
            elif style == "paused":
                d_b1 = sd_rounded_box(px + 0.068, py - 0.085, 0.036, 0.095, 0.014)
                d_b2 = sd_rounded_box(px - 0.068, py - 0.085, 0.036, 0.095, 0.014)
                c = blend(c, fg, 1.0 - smoothstep(-aa, aa, min(d_b1, d_b2)))
            elif style == "error":
                d_dot = math.hypot(px, py - 0.11) - 0.055
                c = blend(c, fg, 1.0 - smoothstep(-aa, aa, d_dot))

            idx = (y * size + x) * 4
            buf[idx] = int(clamp(c[0]) * 255 + 0.5)
            buf[idx + 1] = int(clamp(c[1]) * 255 + 0.5)
            buf[idx + 2] = int(clamp(c[2]) * 255 + 0.5)
            buf[idx + 3] = int(clamp(c[3]) * 255 + 0.5)
    return bytes(buf)


def write_ico(path, images_with_sizes):
    """Write a valid multi-resolution Windows .ico file with embedded PNG payloads."""
    png_entries = []
    for size, rgba_bytes in images_with_sizes:
        raw = bytearray()
        stride = size * 4
        for y in range(size):
            raw.append(0)
            raw.extend(rgba_bytes[y * stride : (y + 1) * stride])
        ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)

        def chunk(tag, data):
            return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

        png_data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
        png_entries.append((size, png_data))

    header = struct.pack("<HHH", 0, 1, len(png_entries))
    offset = 6 + 16 * len(png_entries)
    dir_entries = bytearray()
    payload = bytearray()

    for size, png_data in png_entries:
        dim_byte = 0 if size >= 256 else size
        dir_entries.extend(struct.pack("<BBBBHHII", dim_byte, dim_byte, 0, 0, 1, 32, len(png_data), offset))
        payload.extend(png_data)
        offset += len(png_data)

    with open(path, "wb") as f:
        f.write(header)
        f.write(dir_entries)
        f.write(payload)


def main():
    for fname, sz in [("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)]:
        write_png(os.path.join(OUT_DIR, fname), sz, sz, render_app_icon(sz))
    ico_sizes = [(sz, render_app_icon(sz)) for sz in (16, 24, 32, 48, 64, 128, 256)]
    write_ico(os.path.join(OUT_DIR, "icon.ico"), ico_sizes)
    for style in ("idle", "active", "paused", "error"):
        write_png(os.path.join(OUT_DIR, f"tray-{style}.png"), 48, 48, render_tray_icon(48, style))
    print(f"Generated icons (including Windows icon.ico) in {OUT_DIR}")


if __name__ == "__main__":
    main()
