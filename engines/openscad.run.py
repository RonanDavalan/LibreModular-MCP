# openscad.run.py — l'amorce du moteur `openscad` : exporte la pièce, relit le maillage ou le dessin et en dessine une vue PNG.
# Pourquoi : la vue que le modèle regarde est rendue par l'amorce elle-même, avec la bibliothèque standard seule, et la pièce est mesurée en même temps.
import json
import math
import os
import re
import struct
import subprocess
import sys
import zlib

program, script = sys.argv[1], sys.argv[2]
shared = os.environ["LMM_SHARED_DIR"]
os.environ["OPENSCADPATH"] = shared
defines = []
for name in ("LMM_WORK_DIR", "LMM_SHARED_DIR"):
    defines += ["-D", "%s=%s" % (name, json.dumps(os.environ[name], ensure_ascii=False))]

# L'image : sa taille, le suréchantillonnage qui adoucit les bords et la marge autour de la pièce.
WIDTH, HEIGHT, SAMPLES, MARGIN = 800, 600, 2, 30
BACKGROUND = (255, 255, 229)
SURFACE = (249, 215, 44)
# La vue de trois quarts, en degrés : autour de la verticale puis vers le dessus.
TURN, TILT = 25.0, 55.0
LIGHT = (-0.35, 0.45, 0.82)


def export(path):
    return subprocess.run(
        [program, "-o", path] + defines + [script], stderr=subprocess.PIPE
    )


def stop(done):
    sys.stderr.buffer.write(done.stderr)
    code = done.returncode
    sys.exit(code if code >= 0 else 128 - code)


def read_triangles(path):
    corners = []
    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            words = line.split()
            if len(words) == 4 and words[0] == "vertex":
                corners.append((float(words[1]), float(words[2]), float(words[3])))
    return [corners[i : i + 3] for i in range(0, len(corners) - 2, 3)]


def read_outlines(path):
    """Les contours du SVG qu'OpenSCAD écrit : des chemins faits de points, y vers le bas."""
    with open(path, encoding="utf-8", errors="replace") as handle:
        text = handle.read()
    outlines = []
    for data in re.findall(r'\sd="([^"]*)"', text):
        for part in data.split("M"):
            points = [
                (float(x), float(y))
                for x, y in re.findall(r"(-?[\d.eE+-]+),(-?[\d.eE+-]+)", part)
            ]
            if len(points) > 2:
                outlines.append(points)
    return outlines


def extent(points):
    low = [min(p[axis] for p in points) for axis in range(len(points[0]))]
    high = [max(p[axis] for p in points) for axis in range(len(points[0]))]
    return low, high


def framing(points):
    """La transformation qui fait tenir `points` dans l'image suréchantillonnée, centrés."""
    (left, bottom), (right, top) = extent([p[:2] for p in points])
    width, height = WIDTH * SAMPLES, HEIGHT * SAMPLES
    margin = MARGIN * SAMPLES
    scale = min(
        (width - 2 * margin) / max(right - left, 1e-9),
        (height - 2 * margin) / max(top - bottom, 1e-9),
    )
    x0 = width / 2 - scale * (left + right) / 2
    y0 = height / 2 - scale * (bottom + top) / 2
    return lambda x, y: (x0 + scale * x, y0 + scale * y)


def spans(outlines, row):
    """Les intervalles d'une ligne de pixels à l'intérieur des contours, règle pair-impair."""
    y = row + 0.5
    crossings = []
    for points in outlines:
        previous = points[-1]
        for point in points:
            (x1, y1), (x2, y2) = previous[:2], point[:2]
            if (y1 <= y) != (y2 <= y):
                crossings.append(x1 + (y - y1) * (x2 - x1) / (y2 - y1))
            previous = point
    crossings.sort()
    width = WIDTH * SAMPLES
    for first, last in zip(crossings[::2], crossings[1::2]):
        start = max(0, math.ceil(first - 0.5))
        end = min(width, math.ceil(last - 0.5))
        if start < end:
            yield start, end


def rows_covered(points):
    ys = [p[1] for p in points]
    return range(
        max(0, int(min(ys))), min(HEIGHT * SAMPLES, int(math.ceil(max(ys))) + 1)
    )


def blank():
    return [bytearray(BACKGROUND * (WIDTH * SAMPLES)) for _ in range(HEIGHT * SAMPLES)]


def draw_solid(triangles):
    turn, tilt = math.radians(TURN), math.radians(TILT)

    def view(p):
        x = p[0] * math.cos(turn) + p[1] * math.sin(turn)
        y = -p[0] * math.sin(turn) + p[1] * math.cos(turn)
        # Le troisième nombre est la proximité : plus il est grand, plus le point est devant.
        return (
            x,
            y * math.cos(tilt) + p[2] * math.sin(tilt),
            -y * math.sin(tilt) + p[2] * math.cos(tilt),
        )

    seen = [[view(p) for p in triangle] for triangle in triangles]
    place = framing([p for triangle in seen for p in triangle])
    picture = blank()
    nearest = [[-math.inf] * (WIDTH * SAMPLES) for _ in range(HEIGHT * SAMPLES)]
    length = math.sqrt(sum(c * c for c in LIGHT))
    light = [c / length for c in LIGHT]
    scale = place(1, 0)[0] - place(0, 0)[0]
    for a, b, c in seen:
        u = [b[i] - a[i] for i in range(3)]
        v = [c[i] - a[i] for i in range(3)]
        n = (
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        )
        size = math.sqrt(sum(k * k for k in n))
        # Une face vue par la tranche ne couvre aucun pixel.
        if size == 0 or abs(n[2]) < 1e-9 * size:
            continue
        facing = 1 if n[2] > 0 else -1
        lit = max(0.0, facing * sum(n[i] * light[i] for i in range(3)) / size)
        colour = bytes(min(255, int(k * (0.35 + 0.65 * lit))) for k in SURFACE)
        corners = [place(p[0], p[1]) for p in (a, b, c)]
        x0, y0 = corners[0]
        dx, dy = -n[0] / n[2] / scale, -n[1] / n[2] / scale
        for row in rows_covered(corners):
            depth_row = nearest[row]
            line = picture[row]
            for start, end in spans([corners], row):
                depth = a[2] + dx * (start + 0.5 - x0) + dy * (row + 0.5 - y0)
                for column in range(start, end):
                    if depth > depth_row[column]:
                        depth_row[column] = depth
                        line[3 * column : 3 * column + 3] = colour
                    depth += dx
    # La première ligne de l'image est le haut de la vue.
    picture.reverse()
    return picture


def draw_flat(outlines):
    place = framing([p for points in outlines for p in points])
    placed = [[place(*p) for p in points] for points in outlines]
    picture = blank()
    for row in rows_covered([p for points in placed for p in points]):
        for start, end in spans(placed, row):
            picture[row][3 * start : 3 * end] = bytes(SURFACE) * (end - start)
    # Un trait sombre le long des contours.
    ink = bytes((60, 60, 40))
    for points in placed:
        previous = points[-1]
        for point in points:
            steps = int(max(abs(point[0] - previous[0]), abs(point[1] - previous[1]))) + 1
            for step in range(steps + 1):
                x = previous[0] + (point[0] - previous[0]) * step / steps
                y = previous[1] + (point[1] - previous[1]) * step / steps
                for row in (int(y), int(y) + 1):
                    for column in (int(x), int(x) + 1):
                        if 0 <= row < HEIGHT * SAMPLES and 0 <= column < WIDTH * SAMPLES:
                            picture[row][3 * column : 3 * column + 3] = ink
            previous = point
    return picture


def save(picture, path):
    raw = bytearray()
    for top in range(0, HEIGHT * SAMPLES, SAMPLES):
        raw.append(0)
        block = picture[top : top + SAMPLES]
        # Les échantillons d'un pixel, canal par canal, moyennés.
        parts = [
            line[channel + 3 * shift :: 3 * SAMPLES]
            for channel in range(3)
            for line in block
            for shift in range(SAMPLES)
        ]
        each = SAMPLES * SAMPLES
        channels = [
            bytes(sum(values) // each for values in zip(*parts[i * each : (i + 1) * each]))
            for i in range(3)
        ]
        row = bytearray(3 * WIDTH)
        for channel in range(3):
            row[channel::3] = channels[channel]
        raw += row

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    with open(path, "wb") as handle:
        handle.write(
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(raw), 6))
            + chunk(b"IEND", b"")
        )


model = os.path.join(shared, "openscad.stl")
done = export(model)
flat = done.returncode != 0 and b"is not a 3D object" in done.stderr
if flat:
    model = os.path.join(shared, "openscad.svg")
    done = export(model)
if done.returncode != 0:
    stop(done)
sys.stderr.buffer.write(done.stderr)
sys.stderr.flush()
shapes = read_outlines(model) if flat else read_triangles(model)
if not shapes:
    sys.exit("no geometry to draw in " + model)
save(draw_flat(shapes) if flat else draw_solid(shapes), os.path.join(shared, "openscad.png"))
low, high = extent([p for shape in shapes for p in shape])
measure = {"size": [round(high[i] - low[i], 4) for i in range(len(low))]}
measure["paths" if flat else "triangles"] = len(shapes)
print("LMM_RESULT: " + json.dumps(measure))
