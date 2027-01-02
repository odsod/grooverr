# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.4.6", "pillow==12.1.0"]
# ///
"""Makes `src/preview/cel/cel.webp`, all images of the preview in one, from the noteskin Cel of ITGmania.

    uv run --script tools/cel.py <ITGmania>/NoteSkins/dance/cel

The arrows, lifts and mines of Cel are 3D models. The preview needs them only from the front, so this draws each
moment of them once.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

CEL = Path(sys.argv[1])
SHEET = Path(__file__).parent.parent / "src/preview/cel/cel.webp"
CELL = 160
"""The size of an arrow in the sheet, in pixels. `draw.ts` has it too."""
UNITS = 70
"""The units of the game in a cell. An arrow has 64, and its shadow a few more."""
COLORS = [0, 1, 2, 3, 5, 7]
"""The places of the colors in the texture of an arrow: quarters, 8ths, triplets, 16ths, 32nds and 64ths. The others repeat the triplets."""
COLOR_STEP = 0.03125
FRAMES = 32
"""The pictures of an arrow while its color flows through it once."""
MINE_FRAMES = 8
WIDTH = 16
"""How many cells are side by side."""
FLASH = 106
"""The units in the cell of a flash, which is larger than an arrow."""
SMOOTH = 3


def image(name: str) -> Image.Image:
    return Image.open(CEL / name).convert("RGBA")


def meshes(name: str) -> list[tuple[str, np.ndarray, list[list[int]]]]:
    """The name, the corners (x, y, z, u, v, if u moves, if v moves) and the triangles of each mesh of a MilkShape file."""
    lines = iter((CEL / name).read_text("latin1").splitlines())
    count = next(int(line.split()[1]) for line in lines if line.startswith("Meshes:"))
    found = []
    for _ in range(count):
        mesh = next(lines).split('"')[1]
        corners = []
        for _ in range(int(next(lines))):
            flags, *place = next(lines).split()[:6]
            corners.append([*map(float, place), not int(flags) & 1, not int(flags) & 2])
        for _ in range(int(next(lines))):
            next(lines)
        triangles = [[int(each) for each in next(lines).split()[1:4]] for _ in range(int(next(lines)))]
        found.append((mesh, np.array(corners), triangles))
    return found


def front(model: str, texture: str, moves: str = "", across_by: float = 0, down_by: float = 0) -> Image.Image:
    """A model from the front. The texture of the mesh `moves` is moved by these shares of its size."""
    pixels = np.asarray(image(texture))
    height, width = pixels.shape[:2]
    edge = CELL * SMOOTH
    picture = np.zeros((edge, edge, 4), np.uint8)
    nearest = np.full((edge, edge), -np.inf)
    for mesh, corners, triangles in meshes(model):
        right, low = (across_by, down_by) if mesh == moves else (0, 0)
        for triangle in triangles:
            x, y, z, u, v, u_moves, v_moves = corners[triangle].T
            x = x * edge / UNITS + edge / 2
            y = edge / 2 - y * edge / UNITS
            area = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0])
            if abs(area) < 1e-6:
                continue
            # Only the pixels around the triangle.
            box = tuple(slice(max(int(each.min()), 0), min(int(each.max()) + 2, edge)) for each in (y, x))
            down, across = np.mgrid[box] + 0.5
            second = ((across - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (down - y[0])) / area
            third = ((x[1] - x[0]) * (down - y[0]) - (across - x[0]) * (y[1] - y[0])) / area
            parts = np.stack([1 - second - third, second, third])
            at = lambda values: np.tensordot(values, parts, 1)
            color_of = pixels[
                ((at(v) + low * v_moves[0]) % 1 * height).astype(int) % height, ((at(u) + right * u_moves[0]) % 1 * width).astype(int) % width
            ]
            shows = (parts >= -1e-6).all(0) & (at(z) > nearest[box]) & (color_of[..., 3] > 0)
            picture[box][shows] = color_of[shows]
            nearest[box][shows] = at(z)[shows]
    return Image.fromarray(picture).resize((CELL, CELL), Image.Resampling.LANCZOS)


def black(picture: Image.Image) -> Image.Image:
    nothing = Image.new("L", picture.size)
    return Image.merge("RGBA", [nothing, nothing, nothing, picture.getchannel("A")])


def square(inside: Image.Image) -> Image.Image:
    """For a pad whose arrows we do not know."""
    picture = Image.new("RGBA", (CELL, CELL))
    edge = CELL * 3 // 4
    picture.paste("white", (CELL // 8, CELL // 8, CELL // 8 + edge, CELL // 8 + edge))
    picture.paste(inside.resize((edge - 12, edge - 12)), (CELL // 8 + 6, CELL // 8 + 6))
    return picture


def centered(picture: Image.Image, units: float, cell_units: int = UNITS) -> Image.Image:
    edge = round(CELL * units / cell_units)
    cell = Image.new("RGBA", (CELL, CELL))
    cell.paste(picture.resize((edge, edge), Image.Resampling.LANCZOS), ((CELL - edge) // 2, (CELL - edge) // 2))
    return cell


NOTE = "textures/Tap Note parts (mipmaps).png"
gradients = image(NOTE)
left = round(min(next(c for name, c, _ in meshes("_down tap note model.txt") if name == "scroller")[:, 3]) * gradients.width)
stripes = [left + round(color * COLOR_STEP * gradients.width) for color in COLORS]
gray = lambda value: Image.new("RGBA", (1, 1), (value, value, value, 255))
targets = image("_Down Receptor Go 4x1 (doubleres).png")
bright = [centered(targets.crop((frame * 128, 0, frame * 128 + 128, 128)), 64) for frame in range(4)]
# The order of the rows, which `draw.ts` has too. Each group starts a new row.
groups = [
    [
        front("_down tap note model.txt", NOTE, "scroller", color * COLOR_STEP, -frame / FRAMES)
        for color in COLORS
        for frame in range(FRAMES)
    ],
    [front("_mine model.txt", "_mine tex.png", "center", frame / MINE_FRAMES) for frame in range(MINE_FRAMES)],
    [square(gradients.crop((stripe + 2, 0, stripe + 6, gradients.height))) for stripe in stripes],
    [
        *bright,
        black(bright[0]),
        centered(image("Down Tap Explosion Dim W1.png"), 106, FLASH),
        centered(image("down hold explosion.png"), 86, FLASH),
        front("_down tap lift model.txt", "textures/Tap Lift parts (mipmaps).png"),
        square(gray(150)),
        black(square(gray(150))),
        square(gray(255)),
    ],
]
# One row stays empty: a graphics chip also reads the pixels beside an image that it turns.
rows = sum(-(-len(group) // WIDTH) for group in groups) + 1
sheet = Image.new("RGBA", (CELL * WIDTH, CELL * rows + 288))
row = 0
for group in groups:
    for place, picture in enumerate(group):
        sheet.paste(picture, (place % WIDTH * CELL, (row + place // WIDTH) * CELL))
    row += -(-len(group) // WIDTH)
longs = [
    ("Down Hold Body Inactive.png", "Down Hold BottomCap inactive.png"),
    ("Down Hold Body Active.png", "Down Hold BottomCap active.png"),
    ("Down Roll Body Inactive.png", "Down Roll BottomCap Inactive.png"),
    ("_Down Roll Body active 4x1.png", "_Down Roll BottomCap active 4x1.png"),
]
for place, (body, cap) in enumerate(longs):
    # A body of 128 is there twice, so that all have the same height.
    for top in (0, 128) if image(body).height == 128 else (0,):
        sheet.paste(image(body).crop((0, 0, 64, image(body).height)), (place * CELL, CELL * rows + top))
    sheet.paste(image(cap).crop((0, 0, 64, 32)), (place * CELL, CELL * rows + 256))
sheet.save(SHEET, lossless=True, method=6)
