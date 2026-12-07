"""Subset the pinned Google Fonts Noto Sans SC TTF to the visible Chinese UI.

Usage: python scripts/subset-cjk.py <NotoSansSC[wght].ttf>
Python build dependencies: fonttools, brotli. Neither is needed by the app.
Upstream: google/fonts@2894aab31764f10f29c421bdfd2340d3b382d384/ofl/notosanssc
"""
import pathlib
import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont


root = pathlib.Path(__file__).resolve().parent.parent
sources = ("src/index.html", "src/i18n.js", "docs/index.html",
           "docs/playground/sandbox.js", "docs/showcase/index.html")
text = "".join((root / path).read_text(encoding="utf-8") for path in sources)
chars = {ord(ch) for ch in text
         if 0x2E80 <= ord(ch) <= 0x9FFF or 0xF900 <= ord(ch) <= 0xFFEF}
font = instantiateVariableFont(TTFont(sys.argv[1]), {"wght": (400, 700)})
options = subset.Options()
options.hinting = False
options.layout_features = ["locl", "kern", "mark", "mkmk"]
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=chars)
subsetter.subset(font)
font.flavor = "woff2"
output = root / "src/assets/fonts/NotoSansSC-UI.woff2"
font.save(output)
print(f"{len(chars)} UI code points; {output.stat().st_size:,} bytes")
