"""Makes the trees' pictures: twigs put together from photographed leaves, and bark.

pack.py RAW OUT [LOOK]

RAW holds the textures fetched by build.sh. Writes to OUT:
- twigs.png (2048 x 2048, RGBA): four cells of 1024: beech, oak / maple, spruce. A twig grows from
  the middle of its cell's lower edge upwards. The colour is a factor on the tree's own colour
  (128 = as it is, the mean of the leaves); alpha = covered. Colours reach beyond the leaves'
  edges, so mipmaps show no dark rims.
- bark.jpg, bark_conifer.jpg (512 x 512, repeating).
"""
import math
import random
import sys

import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage

CELL = 1024
raw, out = sys.argv[1], sys.argv[2]


def leaves(name, least=2500):
    """The single leaves of a picture, cut out, stem down."""
    colour = Image.open(f"{raw}/{name}_1K-JPG_Color.jpg").convert("RGB")
    mask = np.asarray(Image.open(f"{raw}/{name}_1K-JPG_Opacity.jpg").convert("L"))
    labels, n = ndimage.label(mask > 128)
    found = []
    for i, box in enumerate(ndimage.find_objects(labels)):
        own = labels[box] == i + 1
        if own.sum() < least:
            continue
        y, x = box
        cut = colour.crop((x.start, y.start, x.stop, y.stop)).convert("RGBA")
        alpha = Image.fromarray((own * mask[box]).astype("uint8")).filter(ImageFilter.MinFilter(3))
        cut.putalpha(alpha)
        found.append(cut)
    return found


def toned(img, k):
    a = np.asarray(img).astype(float)
    a[..., :3] = np.clip(a[..., :3] * k, 0, 255)
    return Image.fromarray(a.astype("uint8"), "RGBA")


def paste(cell, leaf, at, angle, length, k):
    """A leaf with its stem end at `at`, pointing along `angle` (0 = up, clockwise)."""
    s = length / leaf.height
    leaf = leaf.resize((max(2, round(leaf.width * s)), max(2, round(length))), Image.LANCZOS)
    side = 2 * (max(leaf.size) + 2)
    pad = Image.new("RGBA", (side, side))
    pad.paste(leaf, ((side - leaf.width) // 2, side // 2 - leaf.height))
    pad = toned(pad.rotate(-math.degrees(angle), Image.BICUBIC), k)
    x, y = round(at[0] - side / 2), round(at[1] - side / 2)
    sx, sy = max(0, -x), max(0, -y)
    ex, ey = min(side, CELL - x), min(side, CELL - y)
    if ex > sx and ey > sy:
        cell.alpha_composite(pad, (x + sx, y + sy), (sx, sy, ex, ey))


def stroke(cell, a, b, width, colour):
    from PIL import ImageDraw

    ImageDraw.Draw(cell).line([tuple(a), tuple(b)], fill=colour + (255,), width=max(1, round(width)))


def twig(rng, kinds, size, shoots):
    """A broad-leaved branch: a stem, shoots left and right in turn, on them smaller ones, all with
    leaves of their true size (a branch is about 2 m long); shoots differ in length, so the outline
    is ragged and the sky shows between them. The back ones are darker."""
    cell = Image.new("RGBA", (CELL, CELL))
    step = 44
    lines = []

    def grow(start, ang, n, bend, width):
        line = [start]
        for _ in range(n):
            ang += bend + rng.uniform(-0.13, 0.13)
            x, y = line[-1]
            q = (x + step * math.sin(ang), y - step * math.cos(ang))
            if not (45 < q[0] < CELL - 45 and q[1] > 45):
                break
            line.append(q)
        lines.append((line, width))
        return line

    stem = grow((CELL / 2, CELL - 1), 0.0, 20, 0.0, 9)
    for i in range(shoots):
        t = 2.0 + i * (len(stem) - 3.5) / shoots + rng.uniform(-0.3, 0.3)
        k = min(int(t), len(stem) - 2)
        side = -1 if i % 2 else 1
        f = i / shoots
        ang = side * rng.uniform(0.8, 1.2)
        n = round((11 - 6.5 * f) * rng.uniform(0.6, 1.1) * min(1.0, 0.55 + 2 * f))
        shoot = grow(stem[k], ang, max(3, n), -side * 0.05, 4)
        for j in range(1, len(shoot) - 1):
            if rng.random() < 0.7:
                turn = rng.choice((-1, 1)) * rng.uniform(0.6, 1.1)
                p, q = shoot[j], shoot[j + 1]
                along = math.atan2(q[0] - p[0], p[1] - q[1])
                grow(p, along + turn, rng.randint(1, 4), 0.0, 2)
    todo = []
    for line, _ in lines:
        bare = 2 if line is stem else 0
        for p, q in list(zip(line, line[1:]))[bare:]:
            along = math.atan2(q[0] - p[0], p[1] - q[1])
            for j in range(3):
                f = (j + rng.random()) / 3
                at = (p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f)
                side = 1 if rng.random() < 0.5 else -1
                todo.append((at, along + side * rng.uniform(0.3, 1.4)))
        todo.append((line[-1], 0.0))
    rng.shuffle(todo)

    # Leaves hang and turn: seen more or less from the side.
    def leaf(at, ang, tone):
        one = rng.choice(kinds)
        one = one.resize((max(8, round(one.width * rng.uniform(0.45, 1.0))), one.height))
        paste(cell, one, at, ang, size * rng.uniform(0.65, 1.15), tone)

    for at, ang in todo[: len(todo) // 3]:
        leaf(at, ang + rng.uniform(-0.8, 0.8), rng.uniform(0.45, 0.65))
    for line, width in lines:
        for j, (p, q) in enumerate(zip(line, line[1:])):
            stroke(cell, p, q, max(2, width * (1 - j / 24)), (62, 52, 38))
    for at, ang in todo:
        leaf(at, ang, rng.uniform(0.7, 1.25))
    return cell


def spray(rng, kinds):
    """A spruce branch: the stem up the middle, side twigs to both sides, shorter to the tip."""
    cell = Image.new("RGBA", (CELL, CELL))
    n = 26
    for layer in (0.6, 1.0):
        for i in range(n):
            f = i / n
            y = CELL - 8 - f * 840
            reach = 450 * math.sin(math.pi * min(1.0, 0.22 + 0.78 * f)) ** 0.6 * (1.08 - 0.55 * f)
            for side in (-1, 1):
                if layer < 1 and rng.random() < 0.4:
                    continue
                ang = side * (1.12 - 0.45 * f + rng.uniform(-0.12, 0.12))
                paste(cell, rng.choice(kinds), (CELL / 2, y + rng.uniform(-16, 16)), ang,
                      max(100, reach * rng.uniform(0.9, 1.12)), layer * rng.uniform(0.85, 1.12))
        stroke(cell, (CELL / 2, CELL - 1), (CELL / 2, 220), 7, (70, 52, 36))
    paste(cell, kinds[0], (CELL / 2, 260), 0.0, 250, 1.0)
    return cell


def factor(cell):
    """Colours as a factor on the leaves' mean, spread beyond the edges."""
    a = np.asarray(cell).astype(float)
    solid = a[..., 3] > 127
    mean = a[solid][:, :3].mean(axis=0)
    # Brightness and a little of the hue: the hue is the tree's own.
    rgb = a[..., :3]
    grey = (rgb @ [0.3, 0.59, 0.11]) / (mean @ [0.3, 0.59, 0.11])
    hue = rgb / np.maximum(rgb @ [0.3, 0.59, 0.11], 1)[..., None]
    hue /= mean / (mean @ [0.3, 0.59, 0.11])
    f = grey[..., None] * (1 + 0.6 * (np.clip(hue, 0.5, 2.0) - 1))
    f /= f[solid].mean(axis=0)
    idx = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
    f = f[idx[0], idx[1]]
    return np.dstack([np.clip(f * 128, 0, 255), a[..., 3]]).round().astype("uint8")


rng = random.Random(5)
beech = leaves("LeafSet024")
oak = leaves("LeafSet016")
maple = leaves("LeafSet010")
# Its twigs lie on their sides, the stem end to the right: turn it down.
spruce = [s.rotate(-90, expand=True) for s in leaves("LeafSet019")]
cells = [
    twig(rng, beech, 58, 15),
    twig(rng, oak, 68, 14),
    twig(rng, maple, 76, 14),
    spray(rng, spruce[1:] if len(spruce) > 2 else spruce),
]
# Nothing touches the cells' edges but the stem's foot (no bleeding between them).
for c in cells:
    a = np.asarray(c).copy()
    a[:3, :, 3] = 0
    a[:, :3, 3] = 0
    a[:, -3:, 3] = 0
    a[-1:, :, 3] = 0
    c.paste(Image.fromarray(a, "RGBA"))
f = [factor(c) for c in cells]
atlas = np.vstack([np.hstack(f[:2]), np.hstack(f[2:])])
Image.fromarray(atlas, "RGBA").save(f"{out}/twigs.png", optimize=True)
for name, to in (("bark_brown_02", "bark"), ("pine_bark", "bark_conifer")):
    img = Image.open(f"{raw}/{name}.jpg").convert("RGB").resize((512, 512), Image.LANCZOS)
    if to == "bark_conifer":
        # Spruces are greyer than the pine in the photograph.
        img = Image.blend(img, img.convert("L").convert("RGB"), 0.65)
    img.save(f"{out}/{to}.jpg", quality=86)
for c, n in zip(f, ("beech", "oak", "maple", "spruce")):
    print(n, "covered", round(float((c[..., 3] > 127).mean()), 3))
if len(sys.argv) > 3:
    look = Image.new("RGB", (2048, 2048), (150, 180, 215))
    a = atlas.astype(float)
    rgb = np.clip(a[..., :3] / 128 * [78, 112, 45], 0, 255).astype("uint8")
    look.paste(Image.fromarray(rgb), (0, 0), Image.fromarray(atlas[..., 3]))
    look.save(sys.argv[3])
