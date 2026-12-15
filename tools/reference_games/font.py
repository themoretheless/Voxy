"""Build the original CC0 display typeface shared by the three example games.

Run with Python 3 and fontTools. Assets are checked in, so playing or exporting
does not depend on Python. Contours are on a ten-unit grid, top left origin.
"""
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


# Exterior paths and counters. Short diagonal cuts keep the small sizes readable.
O = "10,0 42,0 52,10 52,60 42,70 10,70 0,60 0,10 / 13,13 13,57 39,57 39,13"
FORMS = {
    " ": "",
    "A": "0,70 0,11 11,0 41,0 52,11 52,70 39,70 39,45 13,45 13,70 / 13,13 13,33 39,33 39,13",
    "B": "0,0 41,0 51,10 51,28 44,35 52,42 52,60 42,70 0,70 / 13,12 13,29 38,29 38,12 / 13,41 13,58 39,58 39,41",
    "C": "10,0 41,0 51,10 51,22 38,22 38,13 13,13 13,57 38,57 38,48 51,48 51,60 41,70 10,70 0,60 0,10",
    "D": "0,0 38,0 52,14 52,56 38,70 0,70 / 13,13 13,57 34,57 39,52 39,18 34,13",
    "E": "0,0 48,0 48,13 13,13 13,29 42,29 42,41 13,41 13,57 48,57 48,70 0,70",
    "F": "0,0 47,0 47,13 13,13 13,30 41,30 41,43 13,43 13,70 0,70",
    "G": "10,0 42,0 52,10 52,21 39,21 39,13 13,13 13,57 39,57 39,43 26,43 26,31 52,31 52,60 42,70 10,70 0,60 0,10",
    "H": "0,0 13,0 13,28 39,28 39,0 52,0 52,70 39,70 39,41 13,41 13,70 0,70",
    "I": "0,0 14,0 14,70 0,70",
    "J": "35,0 48,0 48,60 38,70 10,70 0,60 0,45 13,45 13,57 35,57",
    "K": "0,0 13,0 13,28 19,28 37,0 52,0 30,34 54,70 38,70 19,41 13,41 13,70 0,70",
    "L": "0,0 13,0 13,57 45,57 45,70 0,70",
    "M": "0,0 15,0 32,34 49,0 64,0 64,70 51,70 51,24 36,54 28,54 13,24 13,70 0,70",
    "N": "0,0 14,0 41,46 41,0 54,0 54,70 40,70 13,24 13,70 0,70",
    "O": O,
    "P": "0,0 41,0 51,10 51,35 41,45 13,45 13,70 0,70 / 13,13 13,32 38,32 38,13",
    "Q": "10,0 42,0 52,10 52,56 59,63 50,73 44,67 41,70 10,70 0,60 0,10 / 13,13 13,57 32,57 24,49 33,40 39,46 39,13",
    "R": "0,0 41,0 51,10 51,32 41,42 36,42 54,70 38,70 21,43 13,43 13,70 0,70 / 13,13 13,30 38,30 38,13",
    "S": "10,0 40,0 50,10 50,19 37,19 37,12 13,12 13,27 40,30 51,40 51,60 41,70 10,70 0,60 0,50 13,50 13,58 38,58 38,42 11,39 0,29 0,10",
    "T": "0,0 52,0 52,13 33,13 33,70 19,70 19,13 0,13",
    "U": "0,0 13,0 13,57 39,57 39,0 52,0 52,60 42,70 10,70 0,60",
    "V": "0,0 14,0 29,52 44,0 58,0 36,70 22,70",
    "W": "0,0 14,0 21,49 31,16 43,16 53,49 60,0 74,0 61,70 46,70 37,39 28,70 13,70",
    "X": "0,0 15,0 28,24 41,0 56,0 36,34 57,70 42,70 28,45 14,70 0,70 20,34",
    "Y": "0,0 15,0 28,27 41,0 56,0 35,41 35,70 21,70 21,41",
    "Z": "0,0 50,0 50,12 17,57 50,57 50,70 0,70 0,58 33,13 0,13",
    "0": O,
    "1": "0,13 16,0 26,0 26,57 39,57 39,70 0,70 0,57 13,57 13,18 0,28",
    "2": "10,0 40,0 50,10 50,32 40,42 13,46 13,57 50,57 50,70 0,70 0,43 10,34 37,30 37,13 13,13 13,21 0,21 0,10",
    "3": "0,0 40,0 50,10 50,27 42,35 50,43 50,60 40,70 0,70 0,57 37,57 37,41 14,41 14,29 37,29 37,13 0,13",
    "4": "29,0 44,0 44,41 52,41 52,53 44,53 44,70 31,70 31,53 0,53 0,40 / 14,41 31,41 31,17",
    "5": "0,0 49,0 49,13 13,13 13,27 40,27 50,37 50,60 40,70 0,70 0,57 37,57 37,39 0,39",
    "6": "10,0 43,0 43,13 13,13 13,27 40,27 50,37 50,60 40,70 10,70 0,60 0,10 / 13,39 13,57 37,57 37,39",
    "7": "0,0 48,0 48,12 21,70 6,70 33,13 0,13",
    "8": "10,0 40,0 50,10 50,28 43,35 50,42 50,60 40,70 10,70 0,60 0,42 7,35 0,28 0,10 / 13,12 13,29 37,29 37,12 / 13,41 13,58 37,58 37,41",
    "9": "10,0 40,0 50,10 50,60 40,70 7,70 7,57 37,57 37,43 10,43 0,33 0,10 / 13,13 13,31 37,31 37,13",
    ".": "0,56 14,56 14,70 0,70",
    ":": "0,15 14,15 14,29 0,29 / 0,45 14,45 14,59 0,59",
    "-": "0,29 34,29 34,41 0,41",
    "/": "24,0 36,0 12,70 0,70",
    "+": "16,13 28,13 28,29 44,29 44,41 28,41 28,57 16,57 16,41 0,41 0,29 16,29",
    ">": "0,16 8,7 37,35 8,63 0,54 19,35",
    "<": "0,35 29,7 37,16 18,35 37,54 29,63",
    "!": "0,0 14,0 13,48 1,48 / 0,56 14,56 14,70 0,70",
}


def build():
    font = FontBuilder(1000, isTTF=True)
    cmap = {ord(k): f"uni{ord(k):04X}" for k in FORMS}
    glyphs = {}
    metrics = {}
    for name, form in [(".notdef", O), *((cmap[ord(k)], v) for k, v in FORMS.items())]:
        pen = TTGlyphPen(None)
        width = 21
        if form:
            width = 0
            for contour in form.split("/"):
                for i, coords in enumerate(contour.split()):
                    x, y = map(int, coords.split(","))
                    width = max(width, x)
                    (pen.lineTo if i else pen.moveTo)((x * 10 + 50, (70 - y) * 10))
                pen.closePath()
        glyphs[name] = pen.glyph()
        metrics[name] = (width * 10 + 100, 50 if form else 0)
    for code in range(ord("a"), ord("z") + 1):
        cmap[code] = cmap[code - 32]
    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap(cmap)
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics(metrics)
    font.setupHorizontalHeader(ascent=850, descent=-150)
    font.setupNameTable({
        "familyName": "Voxy Axis", "styleName": "Bold", "uniqueFontIdentifier": "VoxyAxis-Bold-1",
        "fullName": "Voxy Axis Bold", "psName": "VoxyAxis-Bold", "version": "Version 1.0",
        "licenseDescription": "CC0-1.0",
    })
    font.setupOS2(sTypoAscender=850, sTypoDescender=-150, usWinAscent=850, usWinDescent=150,
                  usWeightClass=700, sCapHeight=700)
    font.setupPost()
    font.font.recalcTimestamp = False
    font.font["head"].created = font.font["head"].modified = 3800000000
    for project in sorted((Path(__file__).resolve().parents[2] / "examples").glob("reference-*")):
        if not (project / "project.voxy").exists():
            continue
        path = project / "fonts" / "axis.ttf"
        path.parent.mkdir(exist_ok=True)
        font.save(path)
        print(path, path.stat().st_size)


if __name__ == "__main__":
    build()
