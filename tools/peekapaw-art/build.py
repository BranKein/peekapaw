#!/usr/bin/env python3
"""Draw the five peekapaw cats' layers and pack each cat into one texture.

The cats share every shape formula; `CATS` holds what differs. Coordinates are
those of the 640x620 canvas the cat is shown on, so a part's place on the cat is
where it is drawn. The motion lives in `crates/peekapaw-layered-cat`.

    uv run --with resvg-py==0.6.0 --with pillow==13.0.0 tools/peekapaw-art/build.py

A cover is a frame of the real renderer. Capture each into the model's
`resources/cover.png` with `peekapaw-overlay capture-cover <id> <file>`, then run
this script with `covers` to fit them to the model library's card.
"""

import math
import io
import json
import re
import sys
from pathlib import Path

import resvg_py
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
MODELS = ROOT / "resources/models"
CANVAS = (640, 620)
SCALE = 2
ATLAS = 2048
TALLEST = 2304
GAP = 4

INK = "#2b2430"
X, HY = 300, 208
EY = HY + 4  # the line the eyes sit on

ROUND, SLIT, DROWSY = "round", "slit", "drowsy"
# Pupil half-size and how much it grows when dilated, how far it travels with
# the gaze, how low it sits, and the glint's place and radius.
EYES = {
    ROUND: {"pupil": [12, 13], "dilate": [4, 4], "travel": [7, 7], "drop": 0, "glint": [5, -6, 4.6], "lid": False},
    SLIT: {"pupil": [6, 16], "dilate": [8, 2], "travel": [9, 6], "drop": 0, "glint": [4, -7, 3.8], "lid": False},
    DROWSY: {"pupil": [12, 15], "dilate": [3, 0], "travel": [7, 5], "drop": 3, "glint": [4, -2, 4.2], "lid": True},
}

# c fur, t its shade; hw/hh head and bw body half-sizes, eh ear height, ex half
# the distance between the eyes; kb keyboard case, keys and accent; sock paws.
CATS = {
    "calico": dict(
        c="#fffaf1", t="#dcc6b0", ear="#f4b3a8", hw=92, hh=77, bw=112, eh=50, eye=ROUND, iris="#d99b3c",
        kb=("#3f6f78", "#fff8ec", "#f3a24f"), ear_l="#ef9445", ear_r="#4a4148", tail="#4a4148",
        head='<path d="M190 60 L292 60 C300 130 284 176 250 186 C226 193 205 192 190 184Z" fill="#ef9445"/>'
             '<path d="M326 60 L420 60 L420 192 C372 190 332 150 326 60Z" fill="#4a4148"/>',
        body='<path d="M330 300 C385 290 440 330 440 420 L440 470 C390 460 350 400 330 300Z" fill="#ef9445"/>'),
    "tuxedo": dict(
        c="#2f3038", t="#54555f", ear="#8d6f7c", hw=86, hh=74, bw=100, eh=62, eye=SLIT, iris="#8fc46a",
        kb=("#e9eef0", "#4c5764", "#8fc46a"), sock="#fff", sock_t="#cfcfd6", tail="#2f3038",
        mouth="#54555f", whisker="#8b8c97", lash="#a9a3ad", happy="#8fc46a",
        head='<path d="M300 170 C318 196 356 200 356 236 C356 262 330 275 300 275 C270 275 244 262 244 236 C244 200 282 196 300 170Z" fill="#fff"/>',
        body='<path d="M250 250 L350 250 C362 310 336 366 300 384 C264 366 238 310 250 250Z" fill="#fff"/>'),
    "grey": dict(
        c="#8d9bab", t="#6b7888", ear="#d9a7ab", hw=108, hh=80, bw=128, eh=34, ex=48, cheek=True, eye=ROUND, iris="#f0a13c",
        kb=("#4d5f78", "#fdf6e3", "#f0a13c"), tail="#8d9bab", mouth="#4f5b69", whisker="#e4e9ee", nose="#5d6876"),
    "siamese": dict(
        c="#f3e6d3", t="#cdb69d", ear="#7a5a50", hw=82, hh=73, bw=92, eh=72, eye=SLIT, iris="#6cb2e0",
        kb=("#6d5a85", "#fbf5ff", "#6cb2e0"), sock="#5a433e", sock_t="#7a5f58", long_socks=True,
        ear_l="#5a433e", ear_r="#5a433e", tail="#5a433e", mouth="#c9a593", whisker="#a88f80", nose="#2f2224", lash="#a9a3ad",
        head='<radialGradient id="mask"><stop offset=".5" stop-color="#5a433e"/><stop offset="1" stop-color="#5a433e" stop-opacity="0"/></radialGradient>'
             '<ellipse cx="300" cy="228" rx="82" ry="64" fill="url(#mask)"/>'),
    "cheese": dict(
        c="#f3a357", t="#d67f35", ear="#fbd3b8", hw=96, hh=78, bw=116, eh=46, eye=DROWSY, iris="#7da65a",
        kb=("#fff6e6", "#5b86a8", "#f3a357"), sock="#fff6ea", sock_t="#e2c3a5", tail="#f3a357", mouth="#a45f2c", whisker="#fff",
        head='<ellipse cx="300" cy="247" rx="50" ry="36" fill="#fff6ea"/><g fill="#d67f35"><rect x="294" y="122" width="12" height="42" rx="6"/>'
             '<rect x="270" y="126" width="11" height="30" rx="5.5" transform="rotate(-6 275 126)"/><rect x="319" y="126" width="11" height="30" rx="5.5" transform="rotate(6 325 126)"/>'
             '<path d="M196 206 q26 2 36 10 q-20 4 -36 2z M404 206 q-26 2 -36 10 q20 4 36 2z"/></g>',
        body='<path d="M262 250 L338 250 C346 310 330 350 300 362 C270 350 254 310 262 250Z" fill="#fff6ea"/>'
             '<g fill="none" stroke="#d67f35" stroke-width="12" stroke-linecap="round"><path d="M182 372 q30 -2 46 12 M176 412 q30 -2 46 12 M418 372 q-30 -2 -46 12 M424 412 q-30 -2 -46 12"/></g>',
        head_back='<g fill="#d67f35"><rect x="294" y="122" width="12" height="62" rx="6"/><rect x="266" y="126" width="11" height="48" rx="5.5"/><rect x="323" y="126" width="11" height="48" rx="5.5"/></g>',
        body_back='<path fill="none" stroke="#d67f35" stroke-width="12" stroke-linecap="round" d="M182 372 q50 -6 76 8 M176 412 q50 -6 76 8 M418 372 q-50 -6 -76 8 M424 412 q-50 -6 -76 8 M300 300 v34 M300 352 v30"/>',
        body_lie='<path fill="none" stroke="#d67f35" stroke-width="12" stroke-linecap="round" d="M318 350 q10 26 4 50 M358 348 q10 28 4 54 M398 352 q12 26 6 48"/>'),
}
# The walking cat's own markings, in the units `walking` draws it in.
WALK_MARKS = {
    "calico": '<path d="M-84 -70 H0 C8 -24 -14 6 -48 2 C-80 0 -90 -30 -84 -70Z" fill="#ef9445"/>'
              '<path d="M26 -60 C60 -60 92 -90 104 -110 L122 -60 C104 -20 60 -8 40 -18 C28 -26 24 -44 26 -60Z" fill="#4a4148"/>',
    "tuxedo": '<path d="M112 -120 H190 V60 H96 C120 20 126 -40 112 -120Z" fill="#fff"/>',
    "cheese": '<path d="M126 -120 H190 V60 H92 C122 24 134 -40 126 -120Z" fill="#fff6ea"/><g fill="none" stroke="#d67f35" stroke-width="11" stroke-linecap="round">'
              '<path d="M-56 -56 q10 20 2 42 M-26 -56 q10 20 2 42 M4 -52 q10 20 2 40 M34 -50 q10 18 3 36"/></g>',
}
# How much rounder or slimmer the belly is, and canvas pixels to one of those units.
WALK_BELLY = {"grey": 1.1, "tuxedo": .95, "siamese": .95}
WALK = 1.18
# From behind, the calico's patches are the front's, seen from the other side.
CATS["calico"].update(
    head_back=f'<g transform="matrix(-1 0 0 1 600 0)">{CATS["calico"]["head"]}</g>',
    body_back=f'<g transform="matrix(-1 0 0 1 600 0)">{CATS["calico"]["body"]}</g>',
    body_lie='<path d="M330 330 C318 392 356 428 410 410 C452 396 470 380 480 340Z" fill="#ef9443"/>')


def both(draw):
    return draw(-1) + draw(1)


def blend(color, other, share):
    channels = ((int(color[i:i + 2], 16), int(other[i:i + 2], 16)) for i in (1, 3, 5))
    return "#" + "".join(f"{round(a + (b - a) * share):02x}" for a, b in channels)


def ellipse(x, y, rx, ry, fill):
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{fill}"/>'


def fade(name, color, top, bottom):
    """A vertical gradient from nothing to `color`."""
    return (f'<linearGradient id="{name}" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="{top}" y2="{bottom}">'
            f'<stop offset="0" stop-color="{color}" stop-opacity="0"/><stop offset="1" stop-color="{color}"/></linearGradient>')


HEART = "M420 96c-9 -20 -36 -10 -28 11c5 12 19 18 28 27c9 -9 23 -15 28 -27c8 -21 -19 -31 -28 -11z"


YARNS = {
    "yarn": ("#ee6b78", "#c94354", "#ffb0b6"),
    "yarn_blue": ("#6fa8ea", "#4a7fc0", "#bcdcff"),
    "yarn_gold": ("#f4b942", "#cf9420", "#ffe2a0"),
    "yarn_green": ("#7cc49a", "#4f9a6e", "#c6ecd4"),
    "yarn_violet": ("#b48ae0", "#8a5fba", "#e0ccf7"),
}


def yarn(ball, thread, light):
    return (f'<g transform="translate(300 300)"><circle r="34" fill="{ball}"/><g fill="none" stroke="{thread}" stroke-width="3.6" stroke-linecap="round">'
            '<path d="M-31 -10 C-12 -26 14 -26 30 -12 M-33 3 C-12 -12 14 -12 33 1 M-29 16 C-10 2 12 2 28 17"/>'
            f'<path d="M-6 33 C8 18 14 4 12 -10 M8 32 C22 20 27 8 26 -2" stroke="{light}"/></g></g>')


def spiral(color):
    at = lambda i: (300 + math.cos(i * .36) * i * .48, 300 + math.sin(i * .36) * i * .48)
    return '<path fill="none" stroke="%s" stroke-width="4.6" stroke-linecap="round" d="M%s"/>' % (color, " L".join("%.1f %.1f" % at(i) for i in range(45)))


def walking(name, cat):
    """The parts of the side view on four legs, facing right with its middle at (300, 300)."""
    c, t = cat["c"], cat["t"]
    sock, sock_t = cat.get("sock", c), cat.get("sock_t", t)
    belly, width = 65 * WALK_BELLY.get(name, 1), 29.25 * (1.08 if name == "grey" else 1)
    # Rump, dipped back, shoulders, neck up to the head, chest, tucked belly.
    body = (f"M-122 6 C-124 -34 -96 -52.7 -62 -48.7 C-24 -43.7 16 -36.7 50 -44.7 C78 -52.7 84 -84 104 -100 L168 -76 "
            f"C164 -40 150 -8 132 18 C116 46 84 {belly + 4} 40 {belly} C-6 {belly - 5} -40 {belly - 14} -76 {belly - 4} C-104 {belly} -120 34 -122 6Z")
    body = re.sub(r"(-?[\d.]+) (-?[\d.]+)", lambda m: f"{max(float(m[1]), 60 - (60 - float(m[1])) * .83)} {m[2]}", body)
    at = lambda art: f'<g transform="translate(300 300) scale({WALK})">{art}</g>'
    chin = f'<ellipse cx="142" cy="-103" rx="{(cat["hw"] + 3) * .887}" ry="{(cat["hh"] + 3) * .887}" fill="{t}" opacity=".5"/>'

    def leg(fur, foot):
        """A straight strip for the rig to bend; a sock has a sharp edge."""
        w = width * WALK
        half, length = w / 2, 140
        art = f'<path d="M{half} {half}v{length}" stroke="{fur}" stroke-width="{w}" stroke-linecap="round"/>'
        if foot != fur:
            art += f'<path d="M{half} {half + length}v.01" stroke="{foot}" stroke-width="{w}" stroke-linecap="round"/><path d="M{half} {half + length * .75}V{half + length}" stroke="{foot}" stroke-width="{w}"/>'
        return (0, 0, w, length + w), art

    haunch = lambda color: ((258, 243, 84, 114), at(ellipse(0, 0, 33.35, 45.8, color)))
    paw = lambda color: ((270, 280, 60, 40), at(ellipse(0, 0, width * .72, width * .42, color)))
    box = (185, 155, 325, 235)
    return {
        "walk_body": (box, at(f'<path d="{body}" fill="{c}"/>')),
        "walk_marks": (box, at(f'<clipPath id="walk"><path d="{body}"/></clipPath><g clip-path="url(#walk)">{WALK_MARKS.get(name, "")}{chin}</g>')),
        "walk_leg": leg(c, sock),
        "walk_leg_far": leg(t, sock_t),
        "walk_haunch": haunch(c),
        "walk_haunch_far": haunch(t),
        "walk_paw": paw(sock),
        "walk_paw_far": paw(sock_t),
    }


def noticed(outline, fill):
    """A notice with its shadow."""
    return f'<path d="{outline}" fill="#1c2340" opacity=".14" transform="translate(0 5)"/><path d="{outline}" fill="{fill}"/>'


def parts(cat):
    """name: (left, top, width, height), svg."""
    c, t, hw, hh, bw = cat["c"], cat["t"], cat["hw"], cat["hh"], cat["bw"]
    sock, sock_t = cat.get("sock", c), cat.get("sock_t", t)
    ex = max(cat.get("ex", 0), 43)
    case, keys, accent = cat["kb"]
    lash, happy = cat.get("lash", INK), cat.get("happy", INK)

    def head_path(dy=0):
        y, cheek = HY + dy, "cheek" in cat
        k, low = (1, .78) if cheek else (.9, .66)
        return (f"M{X} {y - hh} C{X + hw * .58} {y - hh} {X + hw * .98} {y - hh * .6} {X + hw} {y + hh * .08} "
                f"C{X + hw} {y + hh * low} {X + hw * .6 * k} {y + hh} {X} {y + hh} "
                f"C{X - hw * .6 * k} {y + hh} {X - hw} {y + hh * low} {X - hw} {y + hh * .08} "
                f"C{X - hw * .98} {y - hh * .6} {X - hw * .58} {y - hh} {X} {y - hh}Z")

    neck = hw * .66
    body = (f"M{X - neck} 235 C{X - neck - 6} 300 {X - bw} 350 {X - bw} 430 C{X - bw} 482 {X - bw + 26} 500 {X - bw + 64} 500 "
            f"L{X + bw - 64} 500 C{X + bw - 26} 500 {X + bw} 482 {X + bw} 430 C{X + bw} 350 {X + neck + 6} 300 {X + neck} 235Z")
    lw = bw * 1.42
    loaf = (f"M{X} 352 C{X + lw * .62} 340 {X + lw} 388 {X + lw} 446 C{X + lw} 486 {X + lw - 22} 504 {X + lw - 60} 504 "
            f"L{X - lw + 60} 504 C{X - lw + 22} 504 {X - lw} 486 {X - lw} 446 C{X - lw} 388 {X - lw * .62} 340 {X} 352Z")

    def ear_points(q):
        return [(X + q * hw * .34, HY - hh * .8), (X + q * hw * .72, HY - hh * .82 - cat["eh"]), (X + q * hw * .84, HY - hh * .34)]

    def ear_fill(q):
        return cat.get("ear_l" if q < 0 else "ear_r", c)

    def ear(q, fill, inner):
        points = ear_points(q)
        gx, gy = (sum(p[i] for p in points) / 3 for i in (0, 1))
        shape = lambda k: "L".join(f"{gx + (x - gx) * k} {gy + (y - gy) * k}" for x, y in points)
        return (f'<path d="M{shape(1)}Z" fill="{fill}" stroke="{fill}" stroke-width="16" stroke-linejoin="round"/>'
                f'<path d="M{shape(.52)}Z" fill="{inner}" stroke="{inner}" stroke-width="9" stroke-linejoin="round"/>')

    def ear_folded(q):
        """The tip has flopped forward over a round crease, a little darker than the coat."""
        fill, inner = ear_fill(q), cat["ear"]
        flap = blend(fill, t, .3) if fill == c else blend(fill, "#000000", .1)
        mix = lambda u, v, k: tuple(u[i] + (v[i] - u[i]) * k for i in (0, 1))
        at = lambda point: f"{point[0]} {point[1]}"
        a, tip, b = ear_points(q)
        left, right = mix(a, tip, .5), mix(b, tip, .62)
        crest = mix(mix(left, right, .5), tip, .52)
        end = mix(mix(a, b, .62), crest, .42)
        # Both sides of the flap swell a little on their way to its round end.
        out, back = (mix(mix(side, end, .5), crest, -.12) for side in (left, right))
        hang = f"{at(left)} Q{at(crest)} {at(right)} Q{at(back)} {at(end)} Q{at(out)} {at(left)}Z"
        opening = "L".join(map(at, (mix(a, b, .24), mix(left, right, .3), mix(left, right, .7), mix(a, b, .74))))
        return (f'<path d="M{at(a)} L{at(left)} Q{at(crest)} {at(right)} L{at(b)}Z" fill="{fill}" stroke="{fill}" stroke-width="16" stroke-linejoin="round"/>'
                f'<path d="M{opening}Z" fill="{inner}" stroke="{inner}" stroke-width="8" stroke-linejoin="round"/>'
                f'<path d="M{hang}" fill="{flap}" stroke="{flap}" stroke-width="15" stroke-linejoin="round"/>')

    def eye_hole(q):
        x, y = X + q * ex, EY
        if cat["eye"] == ROUND:
            return ellipse(x, y, 24, 24, "#000")
        if cat["eye"] == SLIT:
            return (f'<path d="M{x - q * 25} {y + 5} C{x - q * 20} {y - 22} {x + q * 14} {y - 28} {x + q * 25} {y - 5} '
                    f'C{x + q * 24} {y + 22} {x - q * 14} {y + 26} {x - q * 25} {y + 5}Z"/>')
        top = y - 19  # wide open; the lid covers what a drowsy eye hides
        return f'<path d="M{x - 25} {top} Q{x} {top - 7} {x + 25} {top} C{x + 25} {y + 29} {x - 25} {y + 29} {x - 25} {top}Z"/>'

    nose_y = HY + hh * .4
    face = (f'<path d="{head_path()}" fill="{c}"/><clipPath id="head"><path d="{head_path()}"/></clipPath><g clip-path="url(#head)">{cat.get("head", "")}</g>'
            f'<path d="M{X - 7} {nose_y - 3} h14 q3 0 1 3 l-5 6 q-3 3 -6 0 l-5 -6 q-2 -3 1 -3z" fill="{cat.get("nose", "#e58a86")}"/>')
    # The eyes are seen through holes in the head, which clips a pupil that
    # looks sideways; the lids are the head's own pixels, moved behind the holes.
    holed = f'<mask id="holes"><rect width="640" height="620" fill="#fff"/>{both(eye_hole)}</mask><g mask="url(#holes)">{face}</g>'
    lid_x, lid_w = X - ex - 28, 2 * ex + 56

    def whiskers(q):
        return "".join(
            f'<path d="M{X + q * hw * .72} {nose_y + a} q{q * 22} {b * .3 - 3} {q * 46} {b}" fill="none" stroke="{cat.get("whisker", "#b9a28f")}" stroke-width="2.4" stroke-linecap="round"/>'
            for a, b in ((-4, -7), (8, 1), (20, 9)))

    def shade(outline, tilt):
        return f'<clipPath id="under"><path d="{outline}"/></clipPath><g clip-path="url(#under)"><path transform="{tilt}" d="{head_path(9)}" fill="{t}" opacity=".5"/></g>'

    def marked(outline, move, extra=""):
        return (f'<clipPath id="fur"><path d="{outline}"/></clipPath><path d="{outline}" fill="{c}"/>'
                f'<g clip-path="url(#fur)"><g transform="{move}">{cat.get("body", "")}</g>{extra}</g>')

    # A leg is a straight strip here and is bent along a curve by the rig. Its
    # path runs from y=26.5 to 26.5 + length, with a round cap beyond each end.
    def leg(length, rim, fill, sock_from, sock_fade):
        at = lambda k: 26.5 + length * k
        line = lambda start, stroke, width: f'<path d="M26.5 {at(start)}V{at(1)}" fill="none" stroke="{stroke}" stroke-width="{width}" stroke-linecap="round"/>'
        art = fade("rim", t, *map(at, rim)) + line(0, "url(#rim)", 49) + fade("fill", c, *map(at, fill)) + line(0, "url(#fill)", 43)
        if "long_socks" in cat:
            art += fade("sock", sock, *map(at, sock_fade)) + line(sock_from, "url(#sock)", 43)
        return (0, 0, 53, length + 53), art

    def paw(up):
        ry, shift, toe = (27, -1.5, -21) if up else (21, -2.5, 5)
        toes = both(lambda q: f'<path d="M{X + q * 8} {X + toe} v{10 if up else 9}" stroke="{sock_t}" stroke-width="3" stroke-linecap="round"/>')
        return (268, 270, 64, 60), ellipse(X, X, 29, ry, sock_t) + ellipse(X, X + shift, 27.5, 25 if up else 18.5, sock) + toes

    def keyboard():
        art = f'<rect x="118" y="506" width="364" height="86" rx="15" fill="{case}"/>'
        for row, widths in enumerate(([23] * 12, [33] + [23] * 11, [33, 23, 23, 141, 23, 23, 33])):
            x, f = 131, 338 / (sum(widths) + 5 * (len(widths) - 1))
            for i, w in enumerate(widths):
                lit = (row, i) in ((0, 0), (2, 6))
                art += f'<rect x="{x}" y="{517 + row * 22}" width="{w * f}" height="17" rx="4.5" fill="{accent if lit else keys}"/>'
                x += (w + 5) * f
        # The cat sits behind it, so the keyboard faces away from us. Its shadow does not.
        return f'<rect x="118" y="520" width="364" height="80" rx="15" fill="#000" opacity=".13"/><g transform="rotate(180 300 549)">{art}</g>'

    def cover_eyes(sides, edge):
        """Fur over the part of these open eyes that lies above a line."""
        holes = "".join(eye_hole(q).replace("/>", ' fill="#fff" stroke="#fff" stroke-width="5"/>', 1) if "fill=" not in eye_hole(q)
                        else eye_hole(q).replace('fill="#000"', 'fill="#fff" stroke="#fff" stroke-width="5"') for q in sides)
        above = "".join(f'<path d="{edge(q)}"/>' for q in sides)
        return (f'<clipPath id="above">{above}</clipPath><mask id="open"><g clip-path="url(#above)">{holes}</g></mask>'
                f'<g mask="url(#open)">{face}</g>')

    angry = cover_eyes((-1, 1), lambda q: f"M{X + q * (ex - 32)} {EY - 1} L{X + q * (ex + 32)} {EY - 18} V{EY - 40} H{X + q * (ex - 32)}Z") + both(
        lambda q: f'<path d="M{X + q * (ex - 25)} {EY - 1} L{X + q * (ex + 25)} {EY - 15}" stroke="{lash}" stroke-width="6" stroke-linecap="round"/>')

    def wink(q):
        return cover_eyes((q,), lambda _: f"M{X} {EY - 60} H{X + q * 160} V{EY + 60} H{X}Z") + (
            f'<path d="M{X + q * ex - 19} {EY + 7} q19 -20 38 0" fill="none" stroke="{lash}" stroke-width="6" stroke-linecap="round"/>')

    # The side view, for lying down with the head on the left.
    side = "M176 504 C150 470 168 404 226 386 C282 360 372 354 428 380 C486 408 506 504 470 504Z"
    haunch = (f'<path d="M388 504 C366 470 384 432 424 430 C462 428 484 458 478 490" fill="none" stroke="{t}" stroke-width="4" stroke-linecap="round" opacity=".8"/>'
              f'<g transform="translate(84 195)">{{}}</g>')

    def paw_lie():
        return ellipse(X, X + 2, 29, 18, sock_t) + ellipse(X, X, 27, 16, sock) + f'<path d="M{X - 7} {X + 5} v9 M{X + 7} {X + 5} v9" stroke="{sock_t}" stroke-width="3.2" stroke-linecap="round"/>'

    def shade_lie(x, y, turn):
        return ((150, 340, 190, 168), shade(side, f"translate({x - 300} {y - 208}) rotate({turn} 300 208)"))

    def strip(length, *strokes):
        """A straight strip for the rig to bend, with a round cap beyond each end."""
        half = max(width for _, width in strokes) / 2
        return (0, 0, 2 * half, length + 2 * half), "".join(
            f'<path d="M{half} {half}v{length}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round"/>' for color, width in strokes)

    tucked = both(lambda q: f'<path d="M{288 + q * 6} 507 C{288 + q * 8} 478 {288 + q * 74} 474 {288 + q * 80} 507" fill="{sock}" stroke="{sock_t}" stroke-width="3.5"/>')
    tail_x = X + lw
    wrapped = "".join(
        f'<path d="M{tail_x - 26} {474 - d} C{tail_x + 26} {512 - d * 1.5} {tail_x - 34} {516 - d * 1.5} {tail_x - 84} {508 - d * 1.5}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round"/>'
        for d, color, width in ((0, t, 33), (2, cat["tail"], 28)))
    lines = lambda d, color, width: both(lambda q: f'<path d="{d(X + q * ex, q)}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>')
    eyes_box = (X - ex - 30, EY - 30, 2 * ex + 60, 62)
    head_box = (X - hw - 4, HY - hh - 4, 2 * hw + 8, 2 * hh + 8)
    body_box = (X - bw - 4, 230, 2 * bw + 8, 274)
    loaf_box = (X - lw - 4, 340, 2 * lw + 8, 168)

    return {
        "tail": ((0, 0, 34, 234), f'<path d="M17 17V217" stroke="{cat["tail"]}" stroke-width="30" stroke-linecap="round"/>'),
        "tail_wrapped": ((tail_x - 106, 450, 122, 82), wrapped),
        "hind": ((260, 476, 80, 42), ellipse(X, 497, 36, 18, sock_t) + ellipse(X, 494.5, 34, 16, sock)),
        "body": (body_box, marked(body, "")),
        "body_loaf": (loaf_box, marked(loaf, "translate(300 504) scale(1.42 .6) translate(-300 -500)", tucked)),
        "shade": ((X - hw - 6, 230, 2 * hw + 12, 74), shade(body, "")),
        "shade_asleep": ((X - hw - 14, 230, 2 * hw + 28, 124), shade(body, "translate(6 44) rotate(7 300 280)")),
        "shade_loaf": ((X - hw - 26, 340, 2 * hw + 30, 96), shade(loaf, "translate(-14 132) rotate(-3 300 280)")),
        "keyboard": ((114, 502, 372, 102), keyboard()),
        "key": ((284, 288, 32, 24), f'<rect x="288.500" y="291.500" width="23" height="17" rx="4.500" fill="{accent}"/>'),
        "mouse": ((44, 520, 56, 72), ellipse(72, 556, 25, 33, case) + f'<rect x="68" y="563" width="8" height="15" rx="4" fill="{accent}"/>'),
        "leg": leg(104, (-.13, .53), (-.34, .19), .5, (.29, .78)),
        "leg_up": leg(200, (.02, .4), (-.1, .12), .7, (.5, .8)),
        "paw": paw(False),
        "paw_up": paw(True),
        "ear_left": ((X - hw * .9 - 14, HY - hh * .82 - cat["eh"] - 12, hw * .62 + 26, cat["eh"] + hh * .5 + 24), ear(-1, ear_fill(-1), cat["ear"])),
        "ear_right": ((X + hw * .34 - 12, HY - hh * .82 - cat["eh"] - 12, hw * .62 + 26, cat["eh"] + hh * .5 + 24), ear(1, ear_fill(1), cat["ear"])),
        "ear_folded_left": ((X - hw * .9 - 24, HY - hh * .82 - cat["eh"] - 12, hw * .62 + 36, cat["eh"] + hh * .5 + 24), ear_folded(-1)),
        "ear_folded_right": ((X + hw * .34 - 12, HY - hh * .82 - cat["eh"] - 12, hw * .62 + 36, cat["eh"] + hh * .5 + 24), ear_folded(1)),
        # Seen from behind, the left ear is on the right.
        "ear_back_left": ((X - hw * .9 - 14, HY - hh * .82 - cat["eh"] - 12, hw * .62 + 26, cat["eh"] + hh * .5 + 24), ear(-1, ear_fill(1), ear_fill(1))),
        "ear_back_right": ((X + hw * .34 - 12, HY - hh * .82 - cat["eh"] - 12, hw * .62 + 26, cat["eh"] + hh * .5 + 24), ear(1, ear_fill(-1), ear_fill(-1))),
        "iris": ((lid_x, EY - 28, lid_w, 58), f'<rect x="{lid_x}" y="{EY - 28}" width="{lid_w}" height="58" fill="{cat["iris"]}"/>'),
        "pupil": ((282, 282, 36, 36), ellipse(X, X, 16, 16, INK)),
        "glint": ((292, 292, 16, 16), ellipse(X, X, 6, 6, "#fff")),
        "lid_upper": ((lid_x, EY - 28, lid_w, 32), face),
        "lid_lower": ((lid_x, EY + 4, lid_w, 26), face),
        # The eyes' own openings, drawn together towards the line they shut at.
        "lids": ((lid_x, EY - 28, lid_w, 58), holed),
        "head": (head_box, holed),
        "lid_line": (eyes_box, lines(lambda x, q: f"M{x - 26} {EY - 7} Q{x} {EY - 15} {x + 26} {EY - 7}", INK, 5)),
        "eyes_closed": (eyes_box, lines(lambda x, q: f"M{x - 17} {EY + 2} q17 9 34 0", lash, 5)),
        "eyes_happy": (eyes_box, lines(lambda x, q: f"M{x - 17} {EY + 6} q17 -19 34 0", happy, 6)),
        "eyes_squint": (eyes_box, lines(lambda x, q: f"M{x + q * 14} {EY - 11} L{x - q * 13} {EY + 1} L{x + q * 14} {EY + 13}", lash, 6)),
        "mouth": ((276, nose_y + 6, 48, 18), f'<path d="M{X - 13} {nose_y + 12} q6.5 7 13 0 q6.5 7 13 0" fill="none" stroke="{cat.get("mouth", "#8c7466")}" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/>'),
        "mouth_angry": ((276, nose_y + 4, 48, 22), f'<path d="M{X - 13} {nose_y + 18} q6.5 -8 13 0 q6.5 -8 13 0" fill="none" stroke="{cat.get("mouth", "#8c7466")}" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/>'),
        "mouth_o": ((284, nose_y + 4, 32, 26), f'<ellipse cx="{X}" cy="{nose_y + 17}" rx="6" ry="7" fill="none" stroke="{cat.get("mouth", "#8c7466")}" stroke-width="3.2"/>'),
        "eyes_angry": (eyes_box, angry),
        "eyes_smile": (eyes_box, lines(lambda x, q: f"M{x - 19} {EY + 7} q19 -20 38 0", lash, 6)),
        "eye_wink_left": ((X - ex - 30, EY - 30, 60, 62), wink(-1)),
        "eye_wink": ((X + ex - 30, EY - 30, 60, 62), wink(1)),
        "head_back": (head_box, f'<clipPath id="head"><path d="{head_path()}"/></clipPath><path d="{head_path()}" fill="{c}"/><g clip-path="url(#head)">{cat.get("head_back", "")}</g>'),
        "body_back": (body_box, f'<clipPath id="fur"><path d="{body}"/></clipPath><path d="{body}" fill="{c}"/><g clip-path="url(#fur)">{cat.get("body_back", "")}</g>' + shade(body, "")),
        "tail_back": strip(230, (t, 35), (cat["tail"], 29)),
        "body_lie": ((150, 340, 366, 180), f'<clipPath id="fur"><path d="{side}"/></clipPath><path d="{side}" fill="{c}"/><g clip-path="url(#fur)">{cat.get("body_lie", "")}</g>' + haunch.format(paw_lie())),
        "shade_lie_rest": shade_lie(196, 416, -7),
        "shade_lie_flop": shade_lie(192, 430, -27),
        "shade_lie_bat": shade_lie(198, 404, -9),
        "shade_lie_hug": shade_lie(200, 388, 8),
        "arm": strip(100, (t, 43), (c, 37)),
        "paw_lie": ((268, 280, 64, 42), paw_lie()),
        **{name: ((264, 264, 72, 72), yarn(*colors)) for name, colors in YARNS.items()},
        # For the jobs beside the keyboard. White is colored by the rig.
        "wheel_stand": ((258, 292, 84, 86), '<path d="M267 370.500 L300 300 L333 370.500" fill="none" stroke="#8d7f9d" stroke-width="7.500" stroke-linecap="round" stroke-linejoin="round"/>'),
        "wheel": ((234, 234, 132, 132), '<g fill="none" stroke="#a897c2"><circle cx="300" cy="300" r="60" stroke-width="7.500"/>' + "".join(
            f'<path d="M240 300 H360" stroke-width="2.700" opacity=".55" transform="rotate({a} 300 300)"/>' for a in (0, 45, 90, 135)) + "</g>"),
        "mouse_run": ((268, 276, 82, 46), '<g transform="translate(300 300)"><path d="M20 4 q24 0 26 -16" fill="none" stroke="#e8a5a0" stroke-width="4" stroke-linecap="round"/><ellipse cy="2" rx="26" ry="16" fill="#fff"/><circle cx="-8" cy="-13" r="8" fill="#fff"/><circle cx="-8" cy="-13" r="4.5" fill="#f0b5b0"/><circle cx="-18" cy="-1" r="2.8" fill="#2b2430"/><circle cx="-27" cy="4" r="3" fill="#e8867f"/></g>'),
        "mouse_leg": ((294, 294, 12, 22), '<path d="M300 300 v10" stroke="#e8a5a0" stroke-width="5" stroke-linecap="round"/>'),
        "paper": ((234, 272, 132, 50), '<rect x="238" y="278" width="124" height="36" rx="5" fill="#1c2340" opacity=".12" transform="translate(0 4)"/>' + "".join(
            f'<rect x="{238 + j}" y="{306 - j * 11}" width="122" height="10" rx="3" fill="{("#fff", "#f1ece2")[j % 2]}"/>' for j in range(3)) + '<rect x="248" y="276" width="42" height="8" fill="#f3f3f8"/>'),
        "paper_cover": ((234, 270, 132, 20), '<path fill="#fff" fill-rule="evenodd" d="M242 274 H358 a5 5 0 0 1 5 5 V281 a5 5 0 0 1 -5 5 H242 a5 5 0 0 1 -5 -5 V279 a5 5 0 0 1 5 -5Z M253 277 a3 3 0 0 0 0 6 H285 a3 3 0 0 0 0 -6Z"/>'),
        "drop": ((284, 296, 32, 38), '<path d="M300 300 c10.500 15.750 12.600 28.350 0 29.400 c-12.600 -1 -10.500 -13.650 0 -29.400Z" fill="#6fb6ea"/>'),
        "sigh": ((276, 280, 48, 50), '<g transform="translate(140 18)" fill="none" stroke="#fff" stroke-width="7" stroke-linecap="round"><path d="M176 270 q-26 4 -34 22 M168 294 q-14 4 -18 14"/></g>'),
        "spiral": ((274, 274, 52, 52), spiral(lash)),
        "thread": strip(110, ("#d8505f", 5)),
        "mark_angry": ((266, 266, 68, 68), '<path transform="translate(300 300)" fill="none" stroke="#e5484d" stroke-width="8" stroke-linecap="round" d="M-22 -8 Q-7 -7 -8 -22 M8 -22 Q7 -7 22 -8 M22 8 Q7 7 8 22 M-8 22 Q-7 7 -22 8"/>'),
        "mark_surprise": ((270, 256, 60, 88), '<g transform="rotate(12 300 300)" fill="#e5484d"><path d="M291 269 Q291 262 300 262 Q309 262 309 269 L305.500 309 Q305 313 300 313 Q295 313 294.500 309Z"/><circle cx="300" cy="328" r="8"/></g>'),
        # Drawn for the right paw, at (300, 300): motion below it, the hit beyond it.
        "swat": ((228, 270, 142, 130), '<path fill="none" stroke="#fff" stroke-width="7" stroke-linecap="round" opacity=".9" d="M238 366 Q286 370 322 340 M260 392 Q314 392 348 356"/>'
                                       '<path stroke="#ffd257" stroke-width="7" stroke-linecap="round" d="M336 280 l18 -7 M342 304 h22 M334 326 l16 12"/>'),
        "mouth_open": ((280, 280, 40, 40), f'<clipPath id="mouth"><ellipse cx="300" cy="300" rx="14" ry="16"/></clipPath>{ellipse(X, X, 14, 16, "#8f3f49")}<g clip-path="url(#mouth)">{ellipse(X, 314, 12, 10, "#ee7f8b")}</g>'),
        "whiskers_left": ((X - hw * .72 - 50, nose_y - 18, 54, 52), whiskers(-1)),
        "whiskers_right": ((X + hw * .72 - 4, nose_y - 18, 54, 52), whiskers(1)),
        "heart": ((386, 76, 68, 62), f'<path d="{HEART}" fill="#ee7f8b"/>'),
        "sparkle": ((276, 276, 48, 48), f'<path d="M300 278 Q303 297 322 300 Q303 303 300 322 Q297 303 278 300 Q297 297 300 278Z" fill="{accent}" stroke="#fff" stroke-width="3" stroke-linejoin="round"/>'),
        # Drawn with a light edge so it reads on a dark desktop as well.
        "z": ((276, 276, 48, 48), f'<path d="M286 286H313L287 314H314" fill="none" stroke="#fff" stroke-width="17" stroke-linecap="round" stroke-linejoin="round"/>'
                                  f'<path d="M286 286H313L287 314H314" fill="none" stroke="{INK}" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/>'),
        # The notices stand where they belong beside the head. All writing is the system's.
        "notice_round": ((394, 6, 306, 156), noticed("M430 12H664a30 30 0 0 1 30 30V84a30 30 0 0 1 -30 30H462C446 132 424 146 402 150C416 138 422 124 422 108a30 30 0 0 1 -22 -28V42a30 30 0 0 1 30 -30Z", "#fff")),
        "notice_pill": ((378, 30, 328, 110), noticed("M425 34H671a29 29 0 0 1 0 58H425a29 29 0 0 1 0 -58Z", "#2b2733") + ellipse(402, 112, 8, 8, "#2b2733") + ellipse(388, 130, 4.5, 4.5, "#2b2733")),
        # The rig colors it by what it says; the tape keeps its own color.
        "notice_note": ((410, 20, 240, 142), '<path d="M414 24H640V128L618 150H414Z" fill="#1c2340" opacity=".13" transform="translate(4 6)"/>'
                                             '<path d="M414 24H640V128L618 150H414Z" fill="#fff"/><path d="M640 128H618V150Z" opacity=".12"/>'),
        "note_tape": ((486, 6, 82, 34), '<rect x="490" y="10" width="74" height="26" rx="3" fill="#ff9d8c" opacity=".75"/>'),
        "notice_card": ((380, 6, 294, 146), noticed("M422 12H644a24 24 0 0 1 24 24V104a24 24 0 0 1 -24 24H424L384 142L398 104V36a24 24 0 0 1 24 -24Z", "#fff")),
        "badge_finished": ((276, 276, 48, 48), f'{ellipse(X, X, 21, 21, "#3fb27f")}<path d="M291.2 300.8l6.3 6.700l11.800 -13.400" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>'),
        "badge_attention": ((276, 276, 48, 48), f'{ellipse(X, X, 21, 21, "#f0913a")}<path d="M300 289.500V301" stroke="#fff" stroke-width="5.500" stroke-linecap="round"/>{ellipse(X, 310, 3.2, 3.2, "#fff")}'),
        "badge_track": ((276, 276, 48, 48), '<circle cx="300" cy="300" r="18" fill="none" stroke="#fff" stroke-width="6" opacity=".25"/>'),
        "badge_arc": ((276, 276, 48, 48), '<path d="M300 282 a18 18 0 0 1 18 18" fill="none" stroke="#fff" stroke-width="6" stroke-linecap="round"/>'),
        "print": ((280, 280, 40, 40), ellipse(X, 305, 9, 7.5, "#fff") + "".join(ellipse(X + x, X + y, r, r, "#fff") for x, y, r in ((-10, -4, 4), (-3.6, -9, 4.2), (3.6, -9, 4.2), (10, -4, 4)))),
    }, {"head": [hw, hh], "ear": cat["eh"], "body": bw, "eye": ex, **EYES[cat["eye"]]}


def rasterize(rect, svg):
    x, y, w, h = rect
    size = (round(w * SCALE), round(h * SCALE))
    document = f'<svg xmlns="http://www.w3.org/2000/svg" width="{size[0]}" height="{size[1]}" viewBox="{x} {y} {w} {h}">{svg}</svg>'
    image = Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=document)))).convert("RGBA")
    assert image.size == size, (image.size, size)
    return image


def bleed(atlas):
    """Give the clear texels around an edge its color.

    The Metal renderer filters straight alpha, which would otherwise mix their
    black into every outline.
    """
    around = atlas.convert("RGBa").filter(ImageFilter.BoxBlur(2)).convert("RGBA")
    around.putalpha(0)
    return Image.composite(atlas, around, atlas.getchannel("A").point(lambda a: 255 if a else 0))


def build(name, cat):
    art, shape = parts(cat)
    art |= walking(name, cat)
    # Whole texels, so a part is neither stretched nor shifted.
    art = {part: ([int(x // 1), int(y // 1), int(-(-(x % 1 + w) // 1)), int(-(-(y % 1 + h) // 1))], svg) for part, ((x, y, w, h), svg) in art.items()}
    images = {}
    for part, (rect, svg) in art.items():
        image = rasterize(rect, svg)
        # Only what shows takes up texture. A strip keeps its box, which the rig measures.
        if rect[:2] != [0, 0]:
            left, top, right, bottom = (edge // SCALE for edge in image.getbbox())
            right, bottom = min(right + 1, rect[2]), min(bottom + 1, rect[3])
            rect[:] = [rect[0] + left, rect[1] + top, right - left, bottom - top]
            image = image.crop([edge * SCALE for edge in (left, top, right, bottom)])
        images[part] = image
    # Shelf packing, tallest first, each on the first shelf with room for it.
    atlas = Image.new("RGBA", (ATLAS, TALLEST))
    shelves = []
    height = GAP
    places = {}
    for part in sorted(images, key=lambda n: (-images[n].height, n)):
        image = images[part]
        shelf = next((shelf for shelf in shelves if shelf[0] + image.width + GAP <= ATLAS), None)
        if shelf is None:
            shelf = [GAP, height]
            shelves.append(shelf)
            height += image.height + GAP
            assert height <= TALLEST, height
        x, y = shelf
        atlas.paste(image, (x, y))
        places[part] = {"rect": art[part][0], "atlas": [x, y, image.width, image.height]}
        shelf[0] += image.width + GAP
    output = MODELS / name
    output.mkdir(parents=True, exist_ok=True)
    bleed(atlas.crop((0, 0, ATLAS, height))).save(output / "texture.png", optimize=True)
    layers = {"version": 1, "canvas": list(CANVAS), "shape": shape, "parts": {part: places[part] for part in art}}
    (output / "cat.layers.json").write_text(json.dumps(layers, indent=2) + "\n")
    model = {"Version": 3, "FileReferences": {"Moc": "cat.layers.json", "Textures": ["texture.png"]}}
    (output / "cat.model3.json").write_text(json.dumps(model, indent=2) + "\n")
    print(f"{name}: {len(art)} parts, atlas {ATLAS}x{height}")


def fit_cover(name):
    """The card is wide and fills itself, which would cut off the ears."""
    path = MODELS / name / "resources/cover.png"
    cat = Image.open(path).convert("RGBA")
    cat = cat.crop(cat.getbbox())
    height = cat.height + 40
    cover = Image.new("RGBA", (round(height * 1.8), height))
    cover.alpha_composite(cat, ((cover.width - cat.width) // 2, 20))
    cover.save(path, optimize=True)


if __name__ == "__main__":
    for name, cat in CATS.items():
        if sys.argv[1:] == ["covers"]:
            fit_cover(name)
        else:
            build(name, cat)
