#!/usr/bin/env python3
"""Draw the peekapaw cat's layers and pack them into one texture.

Every part is original vector art written here, in the coordinates of the
660x690 canvas it is shown on, so a part's place on the cat is where it is
drawn. The motion lives in `crates/bongocat-layered-cat`.

    uv run --with resvg-py==0.6.0 --with pillow==13.0.0 tools/peekapaw-art/build.py
"""

import io
import json
from pathlib import Path

import resvg_py
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "resources/models/peekapaw"
CANVAS = (660, 690)
SCALE = 1.5
ATLAS = 2048
GAP = 4

INK = "#5f3d33"
STROKE = f'stroke="{INK}" stroke-width="7" stroke-linejoin="round" stroke-linecap="round"'

DEFS = """
<linearGradient id="fur" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#fffaf1"/><stop offset=".62" stop-color="#fff3e2"/><stop offset="1" stop-color="#f9dfc6"/>
</linearGradient>
<linearGradient id="ginger" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#ffbf78"/><stop offset="1" stop-color="#f29a50"/>
</linearGradient>
<linearGradient id="pink" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#ffc9c4"/><stop offset="1" stop-color="#ff9fa0"/>
</linearGradient>
<linearGradient id="iris" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#2b1a1c"/><stop offset=".55" stop-color="#47292a"/><stop offset="1" stop-color="#a4604a"/>
</linearGradient>
<radialGradient id="cheek"><stop offset="0" stop-color="#ff8f92" stop-opacity=".78"/>
  <stop offset=".6" stop-color="#ff9a9a" stop-opacity=".42"/><stop offset="1" stop-color="#ff9a9a" stop-opacity="0"/></radialGradient>
<linearGradient id="board" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#8ed6cb"/><stop offset="1" stop-color="#5fb8b0"/>
</linearGradient>
<linearGradient id="bell" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#ffe28a"/><stop offset="1" stop-color="#f7b53c"/>
</linearGradient>
<linearGradient id="heart" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#ff9db0"/><stop offset="1" stop-color="#f9627f"/>
</linearGradient>
"""

HEAD = "M300 188C402 188 494 252 494 352C494 440 412 480 300 480C188 480 106 440 106 352C106 252 198 188 300 188Z"
BODY = "M300 440C388 440 424 520 428 590C431 650 392 668 300 668C208 668 169 650 172 590C176 520 212 440 300 440Z"
EAR = "M126 304C110 236 110 170 128 144C138 130 154 132 168 143C204 170 240 196 262 222Z"
EAR_INNER = "M146 262C138 220 138 188 146 172C150 165 157 166 163 171C184 187 204 204 218 220Z"
TAIL = "M392 640C470 650 520 604 516 540C513 498 548 480 570 504"
HEART = "M0 14C-22 -2 -20 -20 -8 -20C-3 -20 0 -16 0 -13C0 -16 3 -20 8 -20C20 -20 22 -2 0 14Z"


def flip(svg):
    return f'<g transform="translate(600 0) scale(-1 1)">{svg}</g>'


def ear(patch):
    fill = "url(#ginger)" if patch else "url(#fur)"
    return f'<path d="{EAR}" fill="{fill}" {STROKE}/><path d="{EAR_INNER}" fill="url(#pink)"/>'


def eye(x):
    return f"""<ellipse cx="{x}" cy="364" rx="29" ry="35" fill="url(#iris)"/>
    <ellipse cx="{x}" cy="386" rx="17" ry="9" fill="#d98a62" opacity=".55"/>
    <ellipse cx="{x + 9}" cy="349" rx="10.5" ry="12" fill="#fff"/>
    <circle cx="{x - 11}" cy="376" r="5.5" fill="#fff" opacity=".9"/>"""


def keyboard():
    keys = []
    for row, (y, count, inset) in enumerate([(596, 11, 0), (619, 10, 4), (642, 0, 0)]):
        left, right = 112 - row * 6, 488 + row * 6
        if count:
            step = (right - left) / count
            for i in range(count):
                keys.append((left + i * step + 3, y, step - 6, 17))
        else:
            for x, w in [(left + 3, 56), (left + 65, 40), (left + 111, 166), (left + 283, 40), (right - 59, 56)]:
                keys.append((x, y, w, 17))
    caps = "".join(
        f'<rect x="{x:.1f}" y="{y + 4}" width="{w:.1f}" height="{h}" rx="5" fill="#3f9089"/>'
        f'<rect x="{x:.1f}" y="{y}" width="{w:.1f}" height="{h}" rx="5" fill="#fffaf0"/>'
        for x, y, w, h in keys
    )
    return f"""<path d="M112 582H488C499 582 504 588 506 598L514 656C516 670 508 678 494 678H106C92 678 84 670 86 656L94 598C96 588 101 582 112 582Z"
      fill="url(#board)" {STROKE}/><path d="M112 590H488" stroke="#c6f0e8" stroke-width="4" stroke-linecap="round"/>{caps}"""


# A paw is drawn around (300, 300) and an arm between (300, 200) and (300, 300);
# the rig places both.
PAW = "M300 254C334 254 352 276 352 303C352 330 332 345 300 345C268 345 248 330 248 303C248 276 266 254 300 254Z"
ARM = "M272 190C272 172 328 172 328 190V310C328 330 272 330 272 310Z"


def bubble():
    return """<path d="M426 22H620C636 22 648 34 648 50V82C648 98 636 110 620 110H494C486 122 474 131 458 135C464 127 467 118 466 110H426C410 110 398 98 398 82V50C398 34 410 22 426 22Z"
      fill="#5f3d33" opacity=".16" transform="translate(0 5)"/>
    <path d="M426 20H620C636 20 648 32 648 48V80C648 96 636 108 620 108H494C486 120 474 129 458 133C464 125 467 116 466 108H426C410 108 398 96 398 80V48C398 32 410 20 426 20Z"
      fill="#fffdf8" stroke="#5f3d33" stroke-width="6" stroke-linejoin="round"/>"""


# The names are outlined by the rasterizer from a system font; they are plain
# text rather than the products' logos.
def label(text):
    return (
        f'<text x="544" y="75" text-anchor="middle" font-family="Arial Rounded MT Bold" '
        f'font-size="34" fill="{INK}">{text}</text>'
    )


# name: (left, top, width, height), svg. Order is back to front.
PARTS = {
    "tail": ((362, 452, 242, 220), f"""
        <path d="{TAIL}" fill="none" stroke="{INK}" stroke-width="51" stroke-linecap="round"/>
        <path d="{TAIL}" fill="none" stroke="#fff1de" stroke-width="37" stroke-linecap="round"/>
        <path d="M516 540C513 498 548 480 570 504" fill="none" stroke="#f6a65c" stroke-width="37" stroke-linecap="round"/>
        <path d="M499 576Q512 583 524 578" fill="none" stroke="#f6a65c" stroke-width="10" stroke-linecap="round"/>"""),
    "body": ((160, 430, 280, 246), f"""
        <path d="{BODY}" fill="url(#fur)" {STROKE}/>
        <path d="M300 520C340 520 362 560 362 604C362 640 338 660 300 660C262 660 238 640 238 604C238 560 260 520 300 520Z" fill="#fffdf8" opacity=".85"/>"""),
    "collar": ((206, 462, 188, 74), f"""
        <path d="M216 470C250 496 350 496 384 470L388 490C350 518 250 518 212 490Z" fill="#ef6f7c" {STROKE}/>
        <circle cx="300" cy="513" r="16" fill="url(#bell)" stroke="{INK}" stroke-width="5"/>
        <path d="M286 512H314" stroke="{INK}" stroke-width="4"/><circle cx="300" cy="520" r="3.5" fill="{INK}"/>"""),
    "ear_left": ((104, 126, 170, 186), ear(True)),
    "ear_right": ((326, 126, 170, 186), flip(ear(False))),
    "head": ((60, 180, 480, 308), f"""
        <clipPath id="head"><path d="{HEAD}"/></clipPath>
        <path d="{HEAD}" fill="url(#fur)"/>
        <g clip-path="url(#head)">
          <path d="M90 180H262C262 238 224 304 172 318C140 326 112 316 90 330Z" fill="url(#ginger)"/>
          <path d="M100 440C180 500 420 500 500 440V500H100Z" fill="#f3cfae" opacity=".45"/>
          <path d="M300 180V232M331 184Q333 206 328 220" stroke="#f0a35e" stroke-width="13" stroke-linecap="round" fill="none"/>
          <path d="M269 184Q268 206 272 220" stroke="#dd8138" stroke-width="13" stroke-linecap="round" fill="none"/>
          <path d="M496 316Q474 314 464 322M500 342Q480 339 470 346" stroke="#f3b27a" stroke-width="10" stroke-linecap="round" fill="none"/>
        </g>
        <path d="{HEAD}" fill="none" {STROKE}/>
        <g stroke="{INK}" stroke-width="4.5" stroke-linecap="round" opacity=".7">
          <path d="M138 392Q104 384 76 386M140 412Q108 414 82 424M462 392Q496 384 524 386M460 412Q492 414 518 424"/></g>"""),
    "blush": ((116, 380, 368, 66), """
        <ellipse cx="164" cy="413" rx="42" ry="28" fill="url(#cheek)"/><ellipse cx="436" cy="413" rx="42" ry="28" fill="url(#cheek)"/>"""),
    "eye_left": ((184, 322, 72, 84), eye(220)),
    "eye_right": ((344, 322, 72, 84), eye(380)),
    "eyes_closed": ((180, 340, 240, 50), f"""
        <path d="M192 364Q220 388 248 364M352 364Q380 388 408 364" fill="none" {STROKE}/>"""),
    "eyes_happy": ((180, 334, 240, 56), f"""
        <path d="M192 378Q220 334 248 378M352 378Q380 334 408 378" fill="none" stroke="{INK}" stroke-width="8.5" stroke-linecap="round" stroke-linejoin="round"/>"""),
    "eyes_squint": ((180, 330, 240, 66), f"""
        <path d="M196 344L242 364L196 384M404 344L358 364L404 384" fill="none" stroke="{INK}" stroke-width="8.5" stroke-linecap="round" stroke-linejoin="round"/>"""),
    "nose": ((282, 384, 36, 26), """
        <path d="M288 392C288 387 312 387 312 392C312 399 304 405 300 405C296 405 288 399 288 392Z" fill="#ef7f86"/>
        <ellipse cx="296" cy="392" rx="4" ry="2" fill="#ffc6c6"/>"""),
    "mouth": ((262, 398, 76, 40), f"""
        <path d="M300 404V412M300 412C297 428 276 428 272 415M300 412C303 428 324 428 328 415" fill="none" stroke="{INK}" stroke-width="5.5" stroke-linecap="round"/>"""),
    "mouth_open": ((262, 398, 76, 62), f"""
        <path d="M280 417C284 412 316 412 320 417C322 440 312 452 300 452C288 452 278 440 280 417Z" fill="#a8434a" stroke="{INK}" stroke-width="5.5" stroke-linejoin="round"/>
        <path d="M288 441Q300 429 312 441Q308 449 300 449Q292 449 288 441Z" fill="#ff9aa0"/>
        <path d="M300 404V412M300 412C297 424 278 424 272 413M300 412C303 424 322 424 328 413" fill="none" stroke="{INK}" stroke-width="5.5" stroke-linecap="round"/>"""),
    "keyboard": ((78, 574, 444, 112), keyboard()),
    "arm": ((262, 170, 76, 160), f"""
        <linearGradient id="fade" gradientUnits="userSpaceOnUse" x1="0" y1="178" x2="0" y2="232"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff"/></linearGradient>
        <mask id="shoulder"><rect x="250" y="160" width="100" height="180" fill="url(#fade)"/></mask>
        <path d="{ARM}" fill="#fff6e8" {STROKE} mask="url(#shoulder)"/>"""),
    "paw": ((240, 246, 120, 108), f"""
        <path d="{PAW}" fill="url(#fur)" {STROKE}/>
        <path d="M283 324V339M317 324V339" stroke="{INK}" stroke-width="5.5" stroke-linecap="round"/>"""),
    "paw_up": ((240, 246, 120, 108), f"""
        <path d="{PAW}" fill="url(#fur)" {STROKE}/>
        <path d="M284 260V276M316 260V276" stroke="{INK}" stroke-width="5.5" stroke-linecap="round"/>"""),
    "paw_beans": ((240, 246, 120, 108), f"""
        <path d="{PAW}" fill="url(#fur)" {STROKE}/>
        <path d="M300 296C314 296 325 307 325 318C325 328 314 330 300 330C286 330 275 328 275 318C275 307 286 296 300 296Z" fill="url(#pink)"/>
        <ellipse cx="271" cy="292" rx="8" ry="10" fill="url(#pink)" transform="rotate(-24 271 292)"/>
        <ellipse cx="290" cy="279" rx="8" ry="10" fill="url(#pink)" transform="rotate(-6 290 279)"/>
        <ellipse cx="311" cy="279" rx="8" ry="10" fill="url(#pink)" transform="rotate(6 311 279)"/>
        <ellipse cx="329" cy="292" rx="8" ry="10" fill="url(#pink)" transform="rotate(24 329 292)"/>"""),
    "heart": ((260, 264, 80, 72), f"""
        <g transform="translate(300 304) scale(1.45)"><path d="{HEART}" fill="url(#heart)" stroke="#fff" stroke-width="3.5" stroke-linejoin="round"/>
        <ellipse cx="-9" cy="-10" rx="3" ry="4" fill="#fff" opacity=".8" transform="rotate(35 -9 -10)"/></g>"""),
    "sparkle": ((264, 264, 72, 72), """
        <path d="M300 268C303 290 310 297 332 300C310 303 303 310 300 332C297 310 290 303 268 300C290 297 297 290 300 268Z" fill="#ffd257" stroke="#fff" stroke-width="4" stroke-linejoin="round"/>"""),
    "sweat": ((462, 196, 52, 66), """
        <path d="M492 204C502 222 508 232 506 242C503 256 482 256 478 243C475 232 484 220 492 204Z" fill="#a9dcf5" stroke="#fff" stroke-width="4" stroke-linejoin="round"/>
        <path d="M486 240Q488 247 494 247" fill="none" stroke="#fff" stroke-width="3.5" stroke-linecap="round"/>"""),
    "bubble": ((390, 12, 266, 132), bubble()),
    "badge_finished": ((410, 38, 56, 56), """
        <circle cx="438" cy="65" r="22" fill="#4dbb8b"/><path d="M428 66L435.500 73.500L449 58" fill="none" stroke="#fff" stroke-width="6.500" stroke-linecap="round" stroke-linejoin="round"/>"""),
    "badge_attention": ((410, 38, 56, 56), """
        <circle cx="438" cy="65" r="22" fill="#f59a33"/><path d="M438 53V67" stroke="#fff" stroke-width="7" stroke-linecap="round"/><circle cx="438" cy="77.500" r="4" fill="#fff"/>"""),
    "label_claude": ((464, 40, 176, 50), label("Claude")),
    "label_codex": ((464, 40, 176, 50), label("Codex")),
    "label_t3": ((464, 40, 176, 50), label("T3 Code")),
}


def rasterize(rect, svg):
    x, y, w, h = rect
    size = (round(w * SCALE), round(h * SCALE))
    document = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size[0]}" height="{size[1]}" '
        f'viewBox="{x} {y} {w} {h}"><defs>{DEFS}</defs>{svg}</svg>'
    )
    image = Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=document)))).convert("RGBA")
    assert image.size == size, (image.size, size)
    return image


def main():
    images = {name: rasterize(rect, svg) for name, (rect, svg) in PARTS.items()}
    # Shelf packing, tallest first.
    atlas = Image.new("RGBA", (ATLAS, ATLAS))
    x = y = GAP
    shelf = 0
    parts = {}
    for name in sorted(images, key=lambda n: (-images[n].height, n)):
        image = images[name]
        if x + image.width + GAP > ATLAS:
            x, y, shelf = GAP, y + shelf + GAP, 0
        atlas.paste(image, (x, y))
        parts[name] = {"rect": list(PARTS[name][0]), "atlas": [x, y, image.width, image.height]}
        x += image.width + GAP
        shelf = max(shelf, image.height)
    height = y + shelf + GAP
    assert height <= ATLAS
    atlas = atlas.crop((0, 0, ATLAS, height))
    OUTPUT.mkdir(parents=True, exist_ok=True)
    atlas.save(OUTPUT / "texture.png", optimize=True)
    layers = {"version": 1, "canvas": list(CANVAS), "parts": {name: parts[name] for name in PARTS}}
    (OUTPUT / "cat.layers.json").write_text(json.dumps(layers, indent=2) + "\n")
    print(f"{len(parts)} parts, atlas {ATLAS}x{height}")


if __name__ == "__main__":
    main()
