#!/usr/bin/env python3
"""Генерация иконок и splash-логотипа Atlas без внешних сервисов."""
from __future__ import annotations

import math
import os
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
FONT = ROOT / "assets" / "fonts" / "Unbounded.ttf"
RES = ROOT / "android" / "app" / "src" / "main" / "res"

BG_TOP = (7, 16, 24)
BG_BOTTOM = (4, 6, 11)
CYAN = (55, 240, 255)
VIOLET = (139, 92, 255)
MAGENTA = (255, 61, 139)


def gradient(size: int) -> Image.Image:
    img = Image.new("RGB", (size, size), BG_BOTTOM)
    d = ImageDraw.Draw(img)
    for y in range(size):
        t = y / max(1, size - 1)
        d.line([(0, y), (size, y)], fill=(
            int(BG_TOP[0] * (1 - t) + BG_BOTTOM[0] * t),
            int(BG_TOP[1] * (1 - t) + BG_BOTTOM[1] * t),
            int(BG_TOP[2] * (1 - t) + BG_BOTTOM[2] * t),
        ))
    glow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse([size * 0.18, -size * 0.35, size * 1.05, size * 0.55],
               fill=(*CYAN, 40))
    glow = glow.filter(ImageFilter.GaussianBlur(size * 0.09))
    img = Image.alpha_composite(img.convert("RGBA"), glow)
    return img


def ring_layer(size: int, stroke: int) -> Image.Image:
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    pad = size * 0.19
    d.ellipse([pad, pad, size - pad, size - pad], outline=(*CYAN, 255), width=stroke)
    outer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    od = ImageDraw.Draw(outer)
    pad2 = size * 0.10
    od.ellipse([pad2, size * 0.36, size - pad2, size * 0.64],
               outline=(*VIOLET, 255), width=max(2, int(stroke * 0.8)))
    outer = outer.rotate(-24, resample=Image.BICUBIC, center=(size / 2, size / 2))
    layer = Image.alpha_composite(layer, outer)
    return layer


def letter_a(size: int, scale: float = 1.0) -> Image.Image:
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    try:
        font = ImageFont.truetype(str(FONT), int(size * 0.74 * scale))
        font.set_variation_by_axes([700])
    except Exception:
        font = ImageFont.truetype(str(FONT), int(size * 0.74 * scale))
    d = ImageDraw.Draw(layer)
    text = "A"
    box = d.textbbox((0, 0), text, font=font)
    x = (size - (box[2] - box[0])) / 2 - box[0]
    y = (size - (box[3] - box[1])) / 2 - box[1]
    d.text((x, y), text, font=font, fill=(233, 252, 255, 255))
    return layer


def orbit_dot(size: int) -> Image.Image:
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    r = size * 0.018
    cx, cy = size * 0.80, size * 0.235
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(*MAGENTA, 255))
    return layer


def compose(size: int, content_scale: float, with_bg: bool) -> Image.Image:
    big = size * 2
    base = gradient(big) if with_bg else Image.new("RGBA", (big, big), (0, 0, 0, 0))

    stroke = max(2, int(big * 0.010 * content_scale))
    rings = ring_layer(big, stroke)
    rings = rings.resize((int(big * content_scale),) * 2, Image.LANCZOS)
    a = letter_a(big, content_scale)
    dot = orbit_dot(big)

    content = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    content.alpha_composite(rings, ((big - rings.width) // 2,) * 2)
    content.alpha_composite(a)
    content.alpha_composite(dot)

    glow = content.filter(ImageFilter.GaussianBlur(big * 0.035))
    base.alpha_composite(glow)
    base.alpha_composite(content)
    return base.resize((size, size), Image.LANCZOS)


def monochrome(size: int) -> Image.Image:
    big = size * 2
    rings = ring_layer(big, max(2, int(big * 0.012))).convert("RGBA")
    a = letter_a(big, 0.92)
    layer = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    layer.alpha_composite(rings)
    layer.alpha_composite(a)
    white = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    white.paste((255, 255, 255, 255), (0, 0), layer.getchannel("A"))
    return white.resize((size, size), Image.LANCZOS)


def save(img: Image.Image, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, "PNG", optimize=True)


def main() -> None:
    densities = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
    fg_densities = {"mdpi": 108, "hdpi": 162, "xhdpi": 216, "xxhdpi": 324, "xxxhdpi": 432}

    master = compose(1024, 0.80, True)
    save(master, ROOT / "assets" / "icon" / "icon.png")

    for name, px in densities.items():
        save(master.resize((px, px), Image.LANCZOS), RES / f"mipmap-{name}" / "ic_launcher.png")
        save(master.resize((px, px), Image.LANCZOS), RES / f"mipmap-{name}" / "ic_launcher_round.png")

    for name, px in fg_densities.items():
        save(compose(px, 0.52, False), RES / f"mipmap-{name}" / "ic_launcher_foreground.png")
        save(monochrome(px), RES / f"mipmap-{name}" / "ic_launcher_monochrome.png")

    save(gradient(1024), RES / "drawable-nodpi" / "ic_launcher_background.png")
    save(compose(512, 0.80, False), RES / "drawable-nodpi" / "splash_logo.png")

    anydpi = RES / "mipmap-anydpi-v26"
    anydpi.mkdir(parents=True, exist_ok=True)
    adaptive = """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
    <monochrome android:drawable="@mipmap/ic_launcher_monochrome" />
</adaptive-icon>
"""
    (anydpi / "ic_launcher.xml").write_text(adaptive, encoding="utf-8")
    (anydpi / "ic_launcher_round.xml").write_text(adaptive, encoding="utf-8")

    print(f"icons written to {RES}")


if __name__ == "__main__":
    main()
