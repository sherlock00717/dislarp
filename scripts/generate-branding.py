#!/usr/bin/env python3
"""Palette-driven branding generator.

Reads assets/branding/palettes.json and assets/branding/source/cat.svg plus
assets/branding/simplified-cat.svg, and emits per-variant SVGs under
assets/branding/variants/<slug>/.

Color replacement is applied to both fill and stroke attributes. The darkest and
lightest source colors are checked to remain distinct in every variant.

PNG/ICO export is intentionally NOT performed here: it requires a rasterizer
(ImageMagick/rsvg-convert/cairosvg/Pillow) which is not available in this
environment. Run the export step on a host that has one of those tools.
"""
import json, os, re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PALETTE = os.path.join(ROOT, "assets", "branding", "palettes.json")
SOURCE = os.path.join(ROOT, "assets", "branding", "source", "cat.svg")
SIMPLIFIED = os.path.join(ROOT, "assets", "branding", "simplified-cat-redo.svg")
OUT = os.path.join(ROOT, "assets", "branding", "variants")

def recolor(svg, mapping):
    def repl(m):
        attr = m.group(1)
        color = m.group(2)
        new = mapping.get(color.lower(), color)
        return '{}="{}"'.format(attr, new)
    return re.sub(r'(fill|stroke)="(#[0-9A-Fa-f]{6})"', repl, svg)

def main():
    data = json.load(open(PALETTE))
    src_colors = [c.lower() for c in data["source_colors"]]
    os.makedirs(OUT, exist_ok=True)
    cat = open(SOURCE).read()
    simp = open(SIMPLIFIED).read()
    for slug, v in data["variants"].items():
        colors = v["colors"]
        assert len(colors) == len(src_colors) == 9
        mapping = {src_colors[i]: colors[i].lower() for i in range(9)}
        # darkest/lightest distinct check
        assert colors[0].lower() != colors[-1].lower(), slug
        assert len(set(c.lower() for c in colors)) == 9, slug
        d = os.path.join(OUT, slug)
        os.makedirs(d, exist_ok=True)
        open(os.path.join(d, "icon.svg"), "w").write(recolor(cat, mapping))
        open(os.path.join(d, "simplified.svg"), "w").write(recolor(simp, mapping))
        print("generated", slug, "->", d)
    print("done")

if __name__ == "__main__":
    main()
