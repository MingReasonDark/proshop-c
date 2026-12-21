"""Draws the pictures the QR code brushes plugin carries, their map, and the asset they go in.

    python -I tools/brush_pictures/run.py            # draw every group into plugins/ibis-brushes/pictures
    python -I tools/brush_pictures/run.py --check    # fail if a drawn picture, the map or the asset differs
    python -I tools/brush_pictures/run.py --preview DIR   # also draw the recipes' pictures into DIR

Every picture is drawn here by our own code: shapes, curves and shaped noise with a few numbers each.
A brush's code names a picture only by a digest (the MD5 of its pixels); map.tsv says which of our
pictures stands for each digest, what it is used as and its group. One module a group; each lists
its pictures (see common.Picture). Pictures that pack badly (grains) are kept as numbers instead
(see generated.Recipe): recipes.tsv, which the plugin draws them from when it loads.

The PNGs go in the plugin's package as one asset, assets/pictures.bin (see bundle), which the plugin
reads at run time: inside its module they would take it over the app's cap on one."""
import os
import re
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import blots  # noqa: E402
import blur_shapes  # noqa: E402
import bokeh  # noqa: E402
import braids  # noqa: E402
import chains  # noqa: E402
import chalks  # noqa: E402
import colour_kit  # noqa: E402
import flats  # noqa: E402
import gradients  # noqa: E402
import grains  # noqa: E402
import nets  # noqa: E402
import objects  # noqa: E402
import papers  # noqa: E402
import plants  # noqa: E402
import round_tips  # noqa: E402
import scatter  # noqa: E402
import sparkles  # noqa: E402
import speckles  # noqa: E402
import stamps_detail  # noqa: E402
import stamps_geo  # noqa: E402
import stitches  # noqa: E402
import tiles  # noqa: E402
from common import KINDS, png, to_bytes  # noqa: E402
from generated import numbers_line  # noqa: E402

GROUPS = [tiles, round_tips, gradients, grains, scatter, blur_shapes, bokeh, nets, flats, stamps_geo, stamps_detail]
# the colour patterns
GROUPS += [chains, braids, objects, plants, sparkles, stitches]
# groups drawn by the plugin from their numbers (each lists RECIPES)
RECIPE_GROUPS = [papers, chalks, blots, speckles]
RECIPES = 'recipes.tsv'
RECIPE_HEADER = '# digest\tname\tkind\tgroup\tnumbers\tcheck (mean coverage, then 4 x 4 block means, as drawn here)\n'
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, 'plugins', 'ibis-brushes', 'pictures')
MAP = 'map.tsv'
HEADER = '# digest\tfile\tkind\tgroup\n'
ASSET = os.path.join(ROOT, 'plugins', 'ibis-brushes', 'assets', 'pictures.bin')
USES = {'pattern-mono': 0, 'pattern-colour': 1, 'texture': 2, 'blur': 3}


def bundle(rows, drawn):
    """The pictures in `rows` (map.tsv's, in its order) packed as the plugin reads them (its
    src/pictures.rs): b'PICS', their count (a u32, little-endian), a row each (its digest's 16 bytes,
    its use, its PNG's length as a u32), then the PNGs (`drawn`, by file) in that order."""
    index, pngs = [], []
    for row in rows:
        digest, file, kind, _ = row.rstrip('\n').split('\t')
        index.append(bytes.fromhex(digest) + bytes([USES[kind]]) + struct.pack('<I', len(drawn[file])))
        pngs.append(drawn[file])
    return b'PICS' + struct.pack('<I', len(rows)) + b''.join(index) + b''.join(pngs)


def pictures():
    seen, files = set(), set()
    for group in GROUPS:
        for p in group.PICTURES:
            assert re.fullmatch(r'[0-9a-f]{32}', p.digest), p
            assert p.kind in KINDS, p
            assert p.digest not in seen and p.file not in files, p
            seen.add(p.digest)
            files.add(p.file)
            yield p


def recipe_rows(seen, preview):
    rows = []
    for group in RECIPE_GROUPS:
        for r in group.RECIPES:
            assert re.fullmatch(r'[0-9a-f]{32}', r.digest) and r.kind in KINDS, r
            assert r.digest not in seen, r
            seen.add(r.digest)
            cov = to_bytes(r, r.draw())
            c = 255.0 - cov.astype(float)
            blocks = c.reshape(4, c.shape[0] // 4, 4, c.shape[1] // 4).mean(axis=(1, 3)).ravel()
            check = ' '.join(f'{v:.3f}' for v in [c.mean(), *blocks])
            rows.append(f'{r.digest}\t{r.name}\t{r.kind}\t{r.group}\t{numbers_line(r.numbers)}\t{check}\n')
            if preview:
                with open(os.path.join(preview, r.name + '.png'), 'wb') as f:
                    f.write(png(cov))
    return RECIPE_HEADER + ''.join(sorted(rows))


def main(check: bool, preview=None) -> int:
    os.makedirs(OUT, exist_ok=True)
    rows, wrong, drawn = [], [], {}
    for p in pictures():
        # the colour patterns are drawn in at most 256 colours and packed as indexed PNGs
        encode = colour_kit.indexed_png if p.digest in colour_kit.ARGS else png
        data = encode(to_bytes(p, p.draw()))
        path = os.path.join(OUT, p.file)
        rows.append(f'{p.digest}\t{p.file}\t{p.kind}\t{p.group}\n')
        drawn[p.file] = data
        if check:
            if not os.path.isfile(path) or open(path, 'rb').read() != data:
                wrong.append(p.file)
        else:
            with open(path, 'wb') as f:
                f.write(data)
    table = HEADER + ''.join(sorted(rows))
    asset = bundle(sorted(rows), drawn)
    path = os.path.join(OUT, MAP)
    recipes = recipe_rows({r.split('\t')[0] for r in rows}, preview)
    if check:
        if not os.path.isfile(path) or open(path, encoding='utf-8').read() != table:
            wrong.append(MAP)
        kept = os.path.join(OUT, RECIPES)
        if not os.path.isfile(kept) or open(kept, encoding='utf-8').read() != recipes:
            wrong.append(RECIPES)
        if not os.path.isfile(ASSET) or open(ASSET, 'rb').read() != asset:
            wrong.append(os.path.relpath(ASSET, OUT))
        drawn = {r.split('\t')[1] for r in rows} | {MAP, RECIPES}
        wrong += [f'{n} (not drawn here)' for n in os.listdir(OUT) if n not in drawn]
        for w in wrong:
            print(f'differs: {w}')
        return 1 if wrong else 0
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(table)
    with open(os.path.join(OUT, RECIPES), 'w', encoding='utf-8', newline='\n') as f:
        f.write(recipes)
    os.makedirs(os.path.dirname(ASSET), exist_ok=True)
    with open(ASSET, 'wb') as f:
        f.write(asset)
    size = sum(os.path.getsize(os.path.join(OUT, r.split('\t')[1])) for r in rows)
    print(f'{len(rows)} pictures, {size} bytes ({len(asset)} packed), and {recipes.count(chr(10)) - 1} recipes, in {OUT}')
    return 0


if __name__ == '__main__':
    args = sys.argv[1:]
    sys.exit(main('--check' in args, args[args.index('--preview') + 1] if '--preview' in args else None))
