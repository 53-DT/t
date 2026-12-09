#!/usr/bin/env python3
"""Generates the built-in UI font data (Stage 3a text engine).

Outputs (checked in; the build only uses these, this script is for regeneration):
  assets/font/ui_atlas.a8       raw 8-bit alpha atlas, ATLAS_W x ATLAS_H, row-major
  assets/font/ui_glyphs.bin     glyph table (little endian), format below
  src/text/arabic_tables.rs     Arabic contextual forms (base -> isolated/final/initial/medial)

Source fonts: DejaVu Sans + DejaVu Sans Bold (Bitstream Vera licence, see THIRD_PARTY.md).
Coverage: Basic Latin, Latin-1, Latin Extended-A, Vietnamese (U+1EA0..1EF9 + O-horn U-horn),
combining diacritics, Greek, Cyrillic, Arabic/Persian (+ presentation forms and the lam-alef
ligatures), digits (Western, Arabic-Indic, Persian) and a set of UI symbols.
NOT covered: CJK, Devanagari, Thai, Burmese (DejaVu has no glyphs for them; later stage).

glyph table format:
  header  : b"NFG1", u32 atlas_w, u32 atlas_h, u32 font_size, u32 count          (20 bytes)
  entries : count x struct '<IHHHHhhHH' = cp, x, y, w, h, bx, by, adv16, style     (20 bytes)
            x,y,w,h = atlas rectangle (padded by 1 px), bx = left bearing, by = distance from the
            baseline UP to the top of the rectangle, adv16 = advance * 16, style 0 regular 1 bold.

Needs Pillow + fontTools. Run from the repository root:
  python3 tools/gen-font-atlas.py [dir-with-DejaVu-fonts]
"""
import os
import struct
import sys
import unicodedata

from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

D = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/truetype/dejavu"
FILES = ("DejaVuSans.ttf", "DejaVuSans-Bold.ttf")
SIZE = 40
PAD = 1
ATLAS_W = 2048

# ---- which code points -------------------------------------------------------------------
cps = set()


def add(lo, hi=None):
    for c in range(lo, (hi if hi is not None else lo) + 1):
        cps.add(c)


add(0x20, 0x7E)
add(0xA0, 0xFF)
add(0x100, 0x17F)
add(0x1A0, 0x1A1)
add(0x1AF, 0x1B0)
add(0x218, 0x21B)
add(0x1E9E)
add(0x1EA0, 0x1EF9)
add(0x300, 0x36F)
add(0x370, 0x3FF)
add(0x400, 0x45F)
add(0x490, 0x491)
# punctuation, currency, arrows, shapes, symbols used by the UI
for c in (0x2010, 0x2011, 0x2012, 0x2013, 0x2014, 0x2015, 0x2018, 0x2019, 0x201A, 0x201C, 0x201D, 0x201E,
          0x2020, 0x2022, 0x2026, 0x2030, 0x2039, 0x203A, 0x20AC, 0x2116, 0x2122, 0x2190, 0x2191, 0x2192,
          0x2193, 0x21B5, 0x21E7, 0x2212, 0x2260, 0x2264, 0x2265, 0x232B, 0x25A0, 0x25B2, 0x25B6, 0x25BC,
          0x25C0, 0x25CF, 0x2605, 0x2606, 0x266A, 0x2699, 0x26A0, 0x2713, 0x2715, 0xFFFD):
    cps.add(c)
# Arabic / Persian base letters and punctuation
add(0x60C)
add(0x61B)
add(0x61F)
add(0x640)
add(0x621, 0x63A)
add(0x641, 0x64A)
add(0x64B, 0x652)  # harakat (marks)
add(0x660, 0x669)
add(0x66A, 0x66C)
add(0x670)
add(0x67E)  # peh
add(0x686)  # tcheh
add(0x698)  # jeh
add(0x6A9)  # keheh
add(0x6AF)  # gaf
add(0x6BE)  # heh doachashmee
add(0x6C1)
add(0x6CC)  # farsi yeh
add(0x6D2)
add(0x6F0, 0x6F9)

cmaps = [TTFont(os.path.join(D, f)).getBestCmap() for f in FILES]

# Arabic contextual forms from the Unicode compatibility decompositions.
forms = {}  # base -> {'isolated','final','initial','medial'}
for cp in list(range(0xFB50, 0xFE00)) + list(range(0xFE70, 0xFF00)):
    dec = unicodedata.decomposition(chr(cp))
    if not dec.startswith("<"):
        continue
    tag, _, rest = dec.partition(" ")
    tag = tag.strip("<>")
    parts = rest.split()
    if tag not in ("isolated", "final", "initial", "medial") or len(parts) != 1:
        continue
    base = int(parts[0], 16)
    if base in cps:
        forms.setdefault(base, {})[tag] = cp
ARABIC_BASE_SET = sorted(b for b in forms if 0x600 <= b <= 0x6FF)

# keep only forms present in BOTH fonts, then add them to the glyph set
table = []
for base in ARABIC_BASE_SET:
    f = forms[base]
    row = [base]
    for k in ("isolated", "final", "initial", "medial"):
        cp = f.get(k, 0)
        if cp and all(cp in cm for cm in cmaps):
            row.append(cp)
        else:
            row.append(0)
    if row[1:] == [0, 0, 0, 0]:
        continue
    table.append(row)
# tatweel joins on both sides and maps to itself
table.append([0x640, 0x640, 0x640, 0x640, 0x640])
table.sort()
for row in table:
    for cp in row[1:]:
        if cp:
            cps.add(cp)
# lam-alef ligatures: (alef variant, isolated ligature, final ligature)
LAM_ALEF = []
for alef, name in ((0x622, "ARABIC LIGATURE LAM WITH ALEF WITH MADDA ABOVE"),
                   (0x623, "ARABIC LIGATURE LAM WITH ALEF WITH HAMZA ABOVE"),
                   (0x625, "ARABIC LIGATURE LAM WITH ALEF WITH HAMZA BELOW"),
                   (0x627, "ARABIC LIGATURE LAM WITH ALEF")):
    iso = unicodedata.lookup(name + " ISOLATED FORM")
    fin = unicodedata.lookup(name + " FINAL FORM")
    LAM_ALEF.append((alef, ord(iso), ord(fin)))
    cps.add(ord(iso))
    cps.add(ord(fin))

cps = sorted(c for c in cps if all(c in cm for cm in cmaps))

# ---- render + pack ------------------------------------------------------------------------
items = []  # dicts with image + metrics
for style, fname in enumerate(FILES):
    font = ImageFont.truetype(os.path.join(D, fname), SIZE, layout_engine=ImageFont.Layout.BASIC)
    for cp in cps:
        ch = chr(cp)
        adv16 = int(round(font.getlength(ch) * 16))
        l, t, r, b = font.getbbox(ch, anchor="ls")
        if r <= l or b <= t:
            items.append(dict(cp=cp, style=style, img=None, w=0, h=0, bx=0, by=0, adv16=adv16))
            continue
        w, h = (r - l) + 2 * PAD, (b - t) + 2 * PAD
        im = Image.new("L", (w, h), 0)
        ImageDraw.Draw(im).text((-l + PAD, -t + PAD), ch, font=font, fill=255, anchor="ls")
        items.append(dict(cp=cp, style=style, img=im, w=w, h=h, bx=l - PAD, by=-t + PAD, adv16=adv16))

order = sorted((i for i in items if i["img"] is not None), key=lambda i: (-i["h"], -i["w"], i["cp"], i["style"]))
x = y = shelf_h = 0
for it in order:
    if x + it["w"] > ATLAS_W:
        x, y, shelf_h = 0, y + shelf_h + 1, 0
    it["x"], it["y"] = x, y
    x += it["w"] + 1
    shelf_h = max(shelf_h, it["h"])
atlas_h = ((y + shelf_h + 1) + 3) // 4 * 4
if atlas_h > 4096:
    sys.exit("atlas too tall: %d" % atlas_h)
atlas = Image.new("L", (ATLAS_W, atlas_h), 0)
for it in order:
    atlas.paste(it["img"], (it["x"], it["y"]))

os.makedirs("assets/font", exist_ok=True)
open("assets/font/ui_atlas.a8", "wb").write(atlas.tobytes())
with open("assets/font/ui_glyphs.bin", "wb") as f:
    f.write(b"NFG1" + struct.pack("<IIII", ATLAS_W, atlas_h, SIZE, len(items)))
    for it in sorted(items, key=lambda i: (i["style"], i["cp"])):
        f.write(struct.pack("<IHHHHhhHH", it["cp"], it.get("x", 0), it.get("y", 0), it["w"], it["h"],
                            it["bx"], it["by"], it["adv16"], it["style"]))

# ---- Arabic tables as Rust -----------------------------------------------------------------
with open("src/text/arabic_tables.rs", "w") as f:
    f.write("// GENERATED by tools/gen-font-atlas.py - do not edit.\n")
    f.write("// (base, isolated, final, initial, medial); 0 = the form does not exist / is not in the font.\n")
    f.write("pub const FORMS: &[(u32, u32, u32, u32, u32)] = &[\n")
    for row in table:
        f.write("    (0x%04X, 0x%04X, 0x%04X, 0x%04X, 0x%04X),\n" % tuple(row))
    f.write("];\n\n")
    f.write("/// (alef variant, lam+alef isolated ligature, lam+alef final ligature)\n")
    f.write("pub const LAM_ALEF: &[(u32, u32, u32)] = &[\n")
    for a, i, fi in LAM_ALEF:
        f.write("    (0x%04X, 0x%04X, 0x%04X),\n" % (a, i, fi))
    f.write("];\n")

print("glyph code points:", len(cps), "entries:", len(items), "atlas", ATLAS_W, "x", atlas_h,
      "bytes", ATLAS_W * atlas_h, "arabic base letters:", len(table))
