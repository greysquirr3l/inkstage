"""Turns the painted originals in art/painted/ into the PNGs the game loads.

    python3 art/painted/build.py [output folder, normally assets]

Every picture keeps the canvas size, footing and position of the drawing it replaces, which are
read from the SVGs in art/. Needs Pillow, numpy, scipy and rsvg-convert.
"""
import io, subprocess, sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as nd

PAINTED = Path(__file__).resolve().parent
ART = PAINTED.parent
OUT = Path(sys.argv[1] if len(sys.argv) > 1 else ART.parent / "assets").resolve()
SIZES = {"frog": (632, 680), "guard": (630, 840), "stranger": (630, 840), "hero": (1015, 1000)}
SCENES = {
    "cell/back": (2100, 900), "cell/floor": (1750, 1000), "cell/side": (934, 700),
    "cell/bars": (252, 900), "cell/chain": (114, 500), "cell/straw": (426, 220),
    "tavern/back": (2100, 900), "tavern/floor": (1750, 1000), "tavern/side": (934, 700),
    "tavern/fire": (297, 420), "tavern/lantern": (267, 400), "tavern/patrons": (816, 480),
    "tavern/table": (1220, 500), "woods/sky": (2160, 900), "woods/far": (2040, 850),
    "woods/near": (2090, 950), "woods/ground": (1616, 1000), "woods/log": (1080, 360),
    "woods/fern": (518, 450),
}
# Expressions: only these ellipses (centre x, y, radius x, y) are taken from the edited painting,
# so the rest of the character cannot shimmer between frames.
FACES = {
    "stranger": {n: [(448, 470, 100, 150)] for n in ("talk_1", "blink", "amused_1", "stern")},
    "guard": {n: [(440, 475, 125, 95)] for n in ("talk_1", "smug")},
    "frog": {"talk_1": [(505, 520, 250, 95)],
             "blink": [(365, 312, 95, 95), (651, 312, 95, 95)],
             "unimpressed": [(365, 312, 95, 95), (651, 312, 95, 95)]},
}
# Frames that are another frame, squashed a little like a breath: name -> (source, squash).
BREATHS = {
    "stranger": {"idle_2": ("idle_1", .996), "talk_2": ("idle_1", .996), "amused_2": ("amused_1", .996)},
    "guard": {"idle_2": ("idle_1", .996), "talk_2": ("idle_1", .996), "shout_2": ("shout_1", .99)},
    "frog": {"idle_2": ("idle_1", .994), "talk_2": ("idle_1", .994), "croak_1": ("blink", 1.02)},
    "hero": {"idle_2": ("idle_1", .996), "blink": ("idle_1", 1), "talk_1": ("idle_1", 1),
             "walk_4": ("walk_2", 1)},
}


def drawing(name, size):
    svg = subprocess.run(["rsvg-convert", "-w", str(size[0]), "-h", str(size[1]), ART / f"{name}.svg"],
                         capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(svg)).convert("RGBA")


def box(image):
    solid = np.asarray(image)[..., 3] > 128
    ys, xs = np.where(solid.any(1))[0], np.where(solid.any(0))[0]
    return int(xs[0]), int(ys[0]), int(xs[-1]) + 1, int(ys[-1]) + 1


def tidy(image, smallest=.0008):
    """Drops specks and smears that background removal left behind."""
    n = np.asarray(image).copy()
    labels, count = nd.label(n[..., 3] > 200)
    sizes = np.bincount(labels.ravel()); sizes[0] = 0
    keep = nd.binary_dilation((sizes >= sizes.max() * smallest)[labels] & (labels > 0), iterations=2)
    n[..., 3] = np.where(keep, n[..., 3], 0)
    return Image.fromarray(n)


def cut_out(image, holes):
    """Removes the flat grey backdrop, from the edges inwards, and from enclosed gaps."""
    n = np.asarray(image.convert("RGB")).astype(float)
    grey = np.median(np.concatenate([n[:20].reshape(-1, 3), n[:, :20].reshape(-1, 3)]), 0)
    far = np.abs(nd.gaussian_filter(n, (.7, .7, 0)) - grey).max(2)
    labels, _ = nd.label(far < 34)
    edge = np.unique(np.concatenate([labels[0], labels[-1], labels[:, 0], labels[:, -1]]))
    back = np.isin(labels, edge[edge > 0])
    if holes:
        # Only low down, between limbs: higher up, grey is more likely to be steel.
        low = np.arange(n.shape[0])[:, None] > n.shape[0] * .55
        inner, _ = nd.label((far < 9) & ~back & low)
        sizes = np.bincount(inner.ravel()); sizes[0] = 0
        back |= nd.binary_dilation((sizes > 150)[inner], iterations=2) & (far < 34)
    alpha = nd.gaussian_filter(nd.binary_erosion(~back, iterations=1).astype(float), .7)
    return tidy(Image.fromarray(np.dstack([n, alpha * 255]).round().astype("uint8"), "RGBA"), .002)


def place(image, scale, size, middle, bottom):
    """Puts the picture's own point (middle x, bottom y) where the drawing had its feet."""
    big = image.resize((round(image.width * scale), round(image.height * scale)), Image.LANCZOS)
    canvas = Image.new("RGBA", size)
    canvas.paste(big, (round(middle[1] - middle[0] * scale), round(bottom[1] - bottom[0] * scale)))
    return canvas


def bag(image):
    """The hero's yellow smiley: centre x, and the height of the figure above the feet."""
    n = np.asarray(image).astype(int)
    yellow = (n[..., 0] > 200) & (n[..., 1] > 160) & (n[..., 2] < 110) & (n[..., 3] > 200)
    labels, _ = nd.label(nd.binary_closing(yellow, iterations=3))
    sizes = np.bincount(labels.ravel()); sizes[0] = 0
    ys, xs = np.where(labels == sizes.argmax())
    return (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2, ys.max() - ys.min()


def actor(who):
    size, frames = SIZES[who], {}
    folder = PAINTED / "actors" / who
    master = tidy(Image.open(folder / "idle_1.png").convert("RGBA"), .01)
    if who == "stranger":  # background removal bit a hole in her cloak; an edited copy still has it
        n = np.asarray(master).copy()
        inside = nd.binary_fill_holes(n[..., 3] > 128)
        gap = nd.binary_dilation(inside & (n[..., 3] < 250), iterations=2) & nd.binary_erosion(inside, iterations=3)
        n[gap, :3] = np.asarray(Image.open(folder / "blink.png").convert("RGB"))[gap]
        n[gap, 3] = 255
        master = Image.fromarray(n)
    old, new = box(drawing(f"actors/{who}/idle_1", size)), box(master)
    scale = (old[3] - old[1]) / (new[3] - new[1])
    middle, bottom = ((new[0] + new[2]) / 2, (old[0] + old[2]) / 2), (new[3], old[3])
    frames["idle_1"] = place(master, scale, size, middle, bottom)
    face_x, face_y, face_h = bag(master) if who == "hero" else (0, 0, 0)
    for path in sorted(folder.glob("*.png")):
        name = path.stem
        if name == "idle_1":
            continue
        image = Image.open(path)
        if name in FACES.get(who, {}):
            mask = Image.new("L", master.size)
            for x, y, rx, ry in FACES[who][name]:
                ImageDraw.Draw(mask).ellipse((x - rx, y - ry, x + rx, y + ry), fill=255)
            edited = Image.composite(image.convert("RGB"), master.convert("RGB"),
                                     mask.filter(ImageFilter.GaussianBlur(9)))
            edited.putalpha(master.getchannel("A"))
            frames[name] = place(edited, scale, size, middle, bottom)
            continue
        cut = cut_out(image, holes=who != "stranger")
        feet = box(cut)[3]
        if who == "stranger":  # her cloak ends in a straight line; anything lower is a smear
            cut.paste((0, 0, 0, 0), (0, new[3], cut.width, cut.height)); feet = new[3]
        s, mid = scale, middle
        if name == "croak_2":  # puffed up, but still inside the picture
            s = min(scale, (old[3] - 4) / (feet - box(cut)[1]))
        if who == "hero":
            x, y, h = bag(cut)
            # Paintings vary a little in size: match both the figure's height and the bag's.
            if "drink" not in name:
                s = scale * (((new[3] - face_y) / (feet - y)) * (face_h / h)) ** .5
            ox = bag(drawing(f"actors/hero/{name}", size))[0]
            mid = (x, ox)
        frames[name] = place(cut, s, size, mid, (feet, old[3]))
    for name, (source, squash) in BREATHS[who].items():
        image = frames[source]
        h = round(size[1] * squash)
        moved = Image.new("RGBA", size)
        moved.paste(image.resize((size[0], h), Image.LANCZOS), (0, round(old[3] * (1 - squash))))
        frames[name] = moved
    for name, image in frames.items():
        save(image, f"actors/{who}/{name}.png")


def scene(name):
    size, image = SCENES[name], Image.open(PAINTED / "scenes" / f"{name}.png")
    if image.mode == "RGB":
        n = np.asarray(image).astype(int)
        bars = ((n[..., 0] > 180) & (n[..., 1] < 90) & (n[..., 2] > 180)).mean(1) > .02
        rows = np.where(~bars)[0]
        trim = 2 if bars.any() else 0
        image = image.crop((0, rows[0] + trim, image.width, rows[-1] + 1 - trim))
        return save(image.resize(size, Image.LANCZOS), f"scenes/{name}.png")
    image = tidy(image.convert("RGBA"))
    old = box(drawing(f"scenes/{name}", size))
    image = image.crop(box(image)).resize((old[2] - old[0], old[3] - old[1]), Image.LANCZOS)
    canvas = Image.new("RGBA", size)
    canvas.paste(image, old[:2])
    save(canvas, f"scenes/{name}.png")


def save(image, name):
    path = OUT / name
    path.parent.mkdir(parents=True, exist_ok=True)
    image.save(path, optimize=True)


if __name__ == "__main__":
    with ProcessPoolExecutor() as pool:
        jobs = [pool.submit(actor, a) for a in SIZES] + [pool.submit(scene, s) for s in SCENES]
        for job in jobs:
            job.result()
    print(f"{len(SCENES)} scene pictures and {len(SIZES)} actors written to {OUT}")
