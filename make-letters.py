"""Makes assets/fonts/InstrumentSans-Export.ttf, the letters of exported drawings (PDF, DWFx,
pictures): Instrument Sans fixed at its normal weight, with the signs it lacks (such as the
² of m² or the ± of tolerances) taken from Inter. Both are under the SIL Open Font License,
with no reserved names; the result is too.

Needs fontTools (pip install fonttools). Run from the repository's top folder:
    python3 make-letters.py
"""
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools import subset

OUT = "assets/fonts/InstrumentSans-Export.ttf"
# the ranges a drawing's words may use: Latin letters, punctuation, sub- and superscripts,
# signs of money and of measures, arrows, mathematical signs and other technical signs
RANGES = [(0x20, 0x24F), (0x2000, 0x206F), (0x2070, 0x209F), (0x20A0, 0x20CF), (0x2100, 0x214F), (0x2150, 0x218F), (0x2190, 0x21FF), (0x2200, 0x22FF), (0x2300, 0x23FF)]

base = instantiateVariableFont(TTFont("assets/fonts/InstrumentSans.ttf"), {"wght": 400, "wdth": 100})
upem = base["head"].unitsPerEm
have = set(base.getBestCmap())

inter = TTFont("assets/fonts/Inter-Regular.ttf")
lack = sorted(c for c in inter.getBestCmap() if c not in have and any(a <= c <= b for a, b in RANGES))
opts = subset.Options()
opts.layout_features = []
opts.notdef_outline = True
sub = subset.Subsetter(opts)
sub.populate(unicodes=lack)
sub.subset(inter)
scale_upem(inter, upem)

glyf, hmtx, order = base["glyf"], base["hmtx"], base.getGlyphOrder()
src_set, src_cmap = inter.getGlyphSet(), inter.getBestCmap()
added = []
for c in lack:
    name = src_cmap[c]
    new = f"inter.{name}"
    if new not in glyf.glyphs:
        rec = DecomposingRecordingPen(src_set)
        src_set[name].draw(rec)
        pen = TTGlyphPen(None)
        rec.replay(pen)
        glyf.glyphs[new] = pen.glyph()
        order.append(new)
        hmtx.metrics[new] = (inter["hmtx"].metrics[name][0], 0)
        added.append(c)
    for t in base["cmap"].tables:
        if t.isUnicode() and (t.format == 12 or c <= 0xFFFF):
            t.cmap[c] = new
base.setGlyphOrder(order)
glyf.glyphOrder = order
# each new letter's left side bearing is where its outline starts
for name in order[len(order) - len(added):]:
    g = glyf[name]
    g.recalcBounds(glyf)
    hmtx.metrics[name] = (hmtx.metrics[name][0], getattr(g, "xMin", 0))
base["maxp"].numGlyphs = len(order)
base["hhea"].numberOfHMetrics = len(order)
# a plain name: the fixed normal weight of the family
names = base["name"]
for rec in list(names.names):
    if rec.nameID in (1, 4):
        rec.string = "Instrument Sans"
    elif rec.nameID == 6:
        rec.string = "InstrumentSans-Regular"
    elif rec.nameID == 2:
        rec.string = "Regular"
names.names = [r for r in names.names if r.nameID not in (16, 17, 25)]
if "STAT" in base:
    del base["STAT"]
base.save(OUT)
print(f"{OUT}: {len(order)} letters, {len(added)} signs from Inter")
