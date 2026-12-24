#!/usr/bin/env python3
"""Derive every icon size from the ten 1024 px app icons beside this script.

`icons/<cat>.png` shows the mark a pressed forehead leaves, `<cat>-plain.png`
does not. The packaged icons are the grey cat with the mark; the running macOS app
switches between all ten. Needs macOS, for `iconutil`.

    uv run --with resvg-py==0.6.0 --with pillow==13.0.0 tools/peekapaw-art/icons.py
"""

import io
import subprocess
import tempfile
from pathlib import Path

import resvg_py
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SOURCES = Path(__file__).resolve().parent / "icons"
ICONS = ROOT / "resources/icons"
DEFAULT = "grey.png"
# The Dock and the app switcher draw at most 128 points, twice that on Retina.
RUNNING = 256

FACE = (
    "M40 196 C24 150 24 78 36 34 C38 24 50 22 58 30 L98 66 "
    "C118 60 138 60 158 66 L198 30 C206 22 218 24 220 34 "
    "C232 78 232 150 216 196 C196 238 60 238 40 196 Z"
)
EYES = '<ellipse cx="88" cy="146" rx="17" ry="23"/><ellipse cx="168" cy="146" rx="17" ry="23"/>'


def glyph(body: str) -> Image.Image:
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">{body}</svg>'
    return Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=svg)))).convert("RGBA")


def main() -> None:
    (ICONS / "app").mkdir(parents=True, exist_ok=True)
    for source in sorted(SOURCES.glob("*.png")):
        icon = Image.open(source).convert("RGBA")
        icon.resize((RUNNING, RUNNING), Image.LANCZOS).save(ICONS / "app" / source.name, optimize=True)

    default = Image.open(SOURCES / DEFAULT).convert("RGBA")
    with tempfile.TemporaryDirectory(suffix=".iconset") as directory:
        for points in (16, 32, 128, 256, 512):
            for scale, suffix in ((1, ""), (2, "@2x")):
                size = points * scale
                name = f"icon_{points}x{points}{suffix}.png"
                default.resize((size, size), Image.LANCZOS).save(Path(directory) / name)
        output = ICONS / "logo-macos.icns"
        subprocess.run(["iconutil", "-c", "icns", "-o", output, directory], check=True)
    # Windows icons fill their square; the margin belongs to the macOS shape.
    left, top, right, bottom = default.getchannel("A").getbbox()
    side = max(right - left, bottom - top)
    square = Image.new("RGBA", (side, side))
    square.paste(default.crop((left, top, right, bottom)), ((side - right + left) // 2, 0))
    square.save(ICONS / "logo-windows.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 256)])
    default.resize((256, 256), Image.LANCZOS).save(ROOT / "docs/images/icon.png", optimize=True)

    # The menu bar tints a template image, so only its shape counts.
    mask = f'<mask id="m"><rect width="256" height="256" fill="#fff"/><g fill="#000">{EYES}</g></mask>'
    glyph(f'{mask}<path d="{FACE}" mask="url(#m)"/>').save(ICONS / "tray-macos.png", optimize=True)
    # Windows does not tint, so this one carries its own contrast.
    glyph(
        f'<path d="{FACE}" fill="#fff" stroke="#2b2430" stroke-width="16" stroke-linejoin="round"/>'
        f'<g fill="#2b2430">{EYES}</g>'
    ).save(ICONS / "tray-windows.png", optimize=True)


if __name__ == "__main__":
    main()
