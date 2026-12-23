#!/usr/bin/env python3
"""Turn surveyed circuit centrelines and elevation tiles into Mumina circuit data.

    python3 scripts/gen_circuits.py GEO_DIR OUT_DIR [circuit ...]

GEO_DIR holds `f1-circuits.geojson` from https://github.com/bacinger/f1-circuits (MIT), saved
as `f1.geojson`. The other circuits were traced from OpenStreetMap (ODbL) into
`scripts/circuits/<circuit>.csv`. Elevation tiles are fetched into GEO_DIR/tiles on first
use: Terrain Tiles on AWS (https://registry.opendata.aws/terrain-tiles/). Needs numpy and
Pillow. The output belongs in `crates/mumina-racing/src/circuits/survey`.

Every circuit is rotated and scaled uniformly to fill the 1500 x 800 m Grand layout.
North, chirality and corner angles stay true to the survey. Legs that would merge at game
scale are pushed apart. The surveyed relief becomes the smooth hills under the terrain
(`Track::hills`), at true scale or somewhat above it, and at most 56 m along the lap.
"""
import json
import math
import subprocess
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

W, H, GRID = 1500, 800, 25
HILL_STEP = 0.25  # metres per stored unit of height
RELIEF = 56.0  # most metres between the lowest and highest point of a lap
SPACING = 10.0  # metres between stored centreline points
ZOOM = 13

# Start, Sainte Devote, Beau Rivage, Massenet, Casino, Mirabeau, the hairpin, Portier, the
# tunnel, the chicane, the harbour front and Antony Noghes. Neighbouring legs are drawn closer
# together in height than they are.
MONACO = [(0, 7), (340, 9), (500, 12), (620, 17), (800, 29), (950, 39), (1120, 43), (1250, 42)]
MONACO += [(1480, 32), (1560, 30), (1630, 28), (1770, 25), (1850, 18), (1960, 10), (2470, 8)]
MONACO += [(2690, 5), (3000, 6), (3150, 5), (3350, 3), (3800, 3), (3960, 5)]

# start: metres to move the start line past the first survey point. half: road half-width in
# the game. crossing: the lap passes over itself. rise: height relative to the horizontal
# scale, 1 being true to life. Gentle circuits need more before a driver feels anything.
# detail: extra steepness of single climbs where the tallest circuits have to be squeezed.
# spots: approximate heights of the road by hand, as (metres into the game's lap, metres above
# the sea), where the tiles measure rooftops and cliffs instead of the street.
CIRCUITS = {
    "spa": dict(f1="be-1925", rise=1.0, detail=1.4),
    "monza": dict(f1="it-1922", rise=1.0),
    "monaco": dict(f1="mc-1929", start_vertex=117, half=8.5, rise=1.0, spots=MONACO),
    "suzuka": dict(f1="jp-1962", crossing=True, rise=1.5),
    "silverstone": dict(f1="gb-1948", start=3125, rise=2.0),
    "interlagos": dict(f1="br-1940", rise=1.2),
    "laguna_seca": dict(start=400, rise=1.3),
    "nordschleife": dict(start=18850, half=8.0, rise=1.3, detail=2.0),
    "le_mans": dict(half=9.0, rise=2.5),
    "bathurst": dict(half=9.0, rise=1.0, detail=3.5),
    "kyalami": dict(f1="za-1961", start=-75, rise=1.3),
    "shanghai": dict(f1="cn-2004", start=-170, rise=1.5),
    "kemora": dict(start=1064, half=9.0, rise=1.2),
    "kirkkotie": dict(start=1500, half=8.0, rise=2.0),
}


def survey(geo, name, spec):
    if "f1" in spec:
        features = json.loads((geo / "f1.geojson").read_text())["features"]
        line = next(f for f in features if f["properties"]["id"] == spec["f1"])
        c = np.array(line["geometry"]["coordinates"])[:, :2]
    else:
        c = np.loadtxt(Path(__file__).parent / "circuits" / f"{name}.csv", delimiter=",")
    if np.hypot(*(c[0] - c[-1])) < 1e-5:
        c = c[:-1]
    return np.roll(c, -spec.get("start_vertex", 0), axis=0)


def resample(p, step):
    q = np.vstack([p, p[:1]])
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(q, axis=0).T))]
    n = max(8, round(d[-1] / step))
    s = np.arange(n) * d[-1] / n
    return np.c_[np.interp(s, d, q[:, 0]), np.interp(s, d, q[:, 1])]


def smooth(p, sigma):
    """Gaussian blur along the closed line, sigma in samples."""
    r = int(3 * sigma) + 1
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    k /= k.sum()
    return sum(w * np.roll(p, i, axis=0) for i, w in zip(range(-r, r + 1), k))


def sharpen(z, detail):
    """Exaggerate single climbs and dips, but not the lie of the land across the map."""
    r = np.arange(-12, 13)
    k = np.exp(-0.5 * (r / 5) ** 2)
    k /= k.sum()
    wide = np.pad(z, 12, mode="edge")
    wide = np.apply_along_axis(lambda v: np.convolve(v, k, "valid"), 0, wide)
    wide = np.apply_along_axis(lambda v: np.convolve(v, k, "valid"), 1, wide)
    return z + (detail - 1) * (z - wide)


def heading(p):
    d = np.roll(p, -1, 0) - np.roll(p, 1, 0)
    return np.degrees(np.arctan2(d[:, 1], d[:, 0]))


def fit(p, margin):
    """The rotation that fills the canvas while the grid points along a 15 degree step."""
    best = None
    for a in np.arange(0, 360, 1.0):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        q = p @ np.array([[c, s], [-s, c]])
        scale = min((W - 2 * margin) / np.ptp(q[:, 0]), (H - 2 * margin) / np.ptp(q[:, 1]))
        d = q[4] - q[-8]
        off = abs((math.degrees(math.atan2(d[1], d[0])) + 7.5) % 15 - 7.5)
        if off < 1.0 and (best is None or scale > best[0] + 1e-9):
            best = (scale, a)
    return best


def crossings(p):
    """Index pairs where the closed line crosses itself."""
    q = np.roll(p, -1, 0)
    side = lambda a, b, c: np.sign((b - a)[..., 0] * (c - a)[..., 1] - (b - a)[..., 1] * (c - a)[..., 0])
    a, b, c, d = p[:, None], q[:, None], p[None], q[None]
    hit = (side(a, b, c) * side(a, b, d) < 0) & (side(c, d, a) * side(c, d, b) < 0)
    return [(i, j) for i, j in np.argwhere(hit) if i < j]


def separate(p, gap, crossing):
    """Push legs apart until both roads and a verge fit between them, except at a flyover."""
    n = len(p)
    step = np.hypot(*(p[1] - p[0]))
    along = np.abs(np.arange(n)[:, None] - np.arange(n)[None, :])
    along = np.minimum(along, n - along) * step
    far = along > gap * 2.6
    if crossing:
        around = lambda i: np.minimum(abs(np.arange(n) - i), n - abs(np.arange(n) - i)) * step < 65
        for i, j in crossings(p):
            pair = around(i)[:, None] & around(j)[None, :]
            far &= ~(pair | pair.T)
    for _ in range(400):
        d = p[:, None] - p[None, :]
        r = np.hypot(d[..., 0], d[..., 1])
        close = far & (r < gap)
        if not close.any():
            break
        push = np.where(close, (gap - r) / np.maximum(r, 0.1) * 0.5, 0.0)
        strongest = np.abs(push * r).argmax(1)
        i = np.arange(n)
        move = d[i, strongest] * push[i, strongest][:, None]
        p = p + smooth(move, 4) * 0.8
    return p


class Terrain:
    def __init__(self, cache):
        self.cache, self.tiles = cache, {}
        cache.mkdir(exist_ok=True)

    def tile(self, x, y):
        if (x, y) not in self.tiles:
            f = self.cache / f"{ZOOM}-{x}-{y}.png"
            if not f.exists():
                url = f"https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{ZOOM}/{x}/{y}.png"
                with urllib.request.urlopen(url, timeout=30) as r:
                    f.write_bytes(r.read())
            rgb = np.asarray(Image.open(f).convert("RGB")).astype(float)
            self.tiles[x, y] = rgb[..., 0] * 256 + rgb[..., 1] + rgb[..., 2] / 256 - 32768
        return self.tiles[x, y]

    def at(self, lon, lat):
        n = 2**ZOOM * 256
        x = (lon + 180) / 360 * n
        y = (1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n
        x, y = int(x), int(y)
        return self.tile(x // 256, y // 256)[y % 256, x % 256]


def spline(points):
    """Weights of the hill grid at each point: the uniform cubic B-spline of `track::hill`."""
    cols, lines = W // GRID + 1, H // GRID + 1
    m = np.zeros((len(points), cols * lines))
    row = np.arange(len(points))

    def split(v, n):
        v = np.clip(v / GRID, 0, n - 1)
        i = v.astype(int)
        u = v - i
        w = 1 - u
        return i, [w**3 / 6, (3 * u**3 - 6 * u**2 + 4) / 6, (3 * w**3 - 6 * w**2 + 4) / 6, u**3 / 6]

    i, across = split(points[:, 0], cols)
    j, down = split(points[:, 1], lines)
    for b, wy in enumerate(down):
        for a, wx in enumerate(across):
            at = np.clip(j + b - 1, 0, lines - 1) * cols + np.clip(i + a - 1, 0, cols - 1)
            np.add.at(m, (row, at), wx * wy)
    return m


def grade(h, limit, step):
    """The closest profile around the closed lap that is nowhere steeper than `limit`."""
    n = len(h)
    along = np.r_[0, np.cumsum(np.tile(limit, 3)[:-1])] * step
    three = np.tile(h, 3)
    middle = along[n : 2 * n, None]
    climb = np.abs(middle - along[None, :])
    return ((three + climb).min(1) + (three - climb).max(1)) / 2


def hills(z, p, half, unit, low, high, spots):
    """Fit the hill grid to the surveyed heights `z`, with a level cross-section and a
    drivable grade along the road `p`, and a start straight that is close to flat."""
    cols, lines = W // GRID + 1, H // GRID + 1
    relief = (high - low) * unit
    base = min(max((62 - relief) / 2, 3), 9)
    top = base + relief

    def place(z):
        v = base + (z - low) * unit
        # Ground far above or below the road flattens out instead of being cut off.
        v = np.where(v > top, top + (63.5 - top) * np.tanh((v - top) / (63.5 - top)), v)
        return np.where(v < base, base * (1 + np.tanh((v - base) / base)), v)

    ground = place(z).ravel()
    grid = np.array([(i * GRID, j * GRID) for j in range(lines) for i in range(cols)], float)
    even = spline(grid)
    # Second differences keep the sides of the road smooth.
    bend = []
    at = lambda i, j: j * cols + i
    for j in range(lines):
        for i in range(cols):
            for di, dj in ((1, 0), (0, 1)):
                if 0 < i * di + j * dj < (cols - 1) * di + (lines - 1) * dj:
                    row = np.zeros(cols * lines)
                    row[at(i, j)] = -2
                    row[at(i - di, j - dj)] = row[at(i + di, j + dj)] = 1
                    bend.append(row)
    bend = np.array(bend)

    road = resample(p, 4.0)
    n = len(road)
    step = np.hypot(*(np.roll(road, -1, 0) - road).T).mean()
    d = np.roll(road, -1, 0) - np.roll(road, 1, 0)
    d /= np.hypot(*d.T)[:, None]
    side = np.c_[-d[:, 1], d[:, 0]]
    centre = spline(road)

    def fit(a, b):
        return np.linalg.solve(a.T @ a, a.T @ b)

    first = fit(np.vstack([even, 0.05 * bend]), np.r_[ground, np.zeros(len(bend))])
    profile = centre @ first
    s = np.arange(n) * step
    if spots:
        profile = place(np.interp(s, *zip(*spots), period=n * step))
    s = np.where(s > n * step / 2, s - n * step, s)
    limit = np.where((s > -130) & (s < 60), 0.012, 0.25)
    profile = smooth(grade(smooth(profile[:, None], 3)[:, 0], limit, step)[:, None], 4)[:, 0]
    edge = [spline(road + side * o) for o in (-half, half)]
    # The banks may give way to the road. Further out the survey counts.
    away = np.hypot(*(grid[:, None] - road[None]).transpose(2, 0, 1)).min(1)
    trust = 0.06 + 0.19 * np.clip((away - 25) / 50, 0, 1)
    a = np.vstack([4 * centre, *(3 * e for e in edge), trust[:, None] * even, 0.12 * bend])
    b = np.r_[4 * profile, 3 * profile, 3 * profile, trust * ground, np.zeros(len(bend))]
    stored = np.clip(np.round(fit(a, b) / HILL_STEP), 0, 255).astype(int)
    driven = centre @ stored * HILL_STEP
    slope = np.abs(np.roll(driven, -1) - driven) / step
    lean = np.abs((edge[1] - edge[0]) @ stored) * HILL_STEP / (2 * half)
    return stored, np.ptp(driven), slope.max(), lean.max()


def rows(values, width=96):
    out, line = [], "   "
    for v in values:
        item = f" {v},"
        if len(line) + len(item) > width:
            out.append(line)
            line = "   "
        line += item
    return "\n".join([*out, line])


def build(geo, out, name):
    spec = CIRCUITS[name]
    half = spec.get("half", 10.0)
    c = survey(geo, name, spec)
    lon0, lat0 = c.mean(0)
    kx, ky = 111320 * math.cos(math.radians(lat0)), 110574
    raw = np.c_[(c[:, 0] - lon0) * kx, -(c[:, 1] - lat0) * ky]
    real = np.hypot(*(np.roll(raw, -1, 0) - raw).T).sum()
    margin = 34 + half
    even = resample(raw, real / 800)
    even = np.roll(even, -round(spec.get("start", 0) / real * len(even)), axis=0)
    scale, angle = fit(even, margin)
    a = math.radians(angle)
    rot = np.array([[math.cos(a), math.sin(a)], [-math.sin(a), math.cos(a)]])
    q = raw @ rot * scale
    mid = (q.max(0) + q.min(0)) / 2
    centre = np.array([W / 2, H / 2 + 4])
    line = resample(q - mid + centre, 2.0)
    line = np.roll(line, -round(spec.get("start", 0) * scale / 2.0), axis=0)
    p = smooth(line, 3.0)
    p = separate(p, 2 * half + 7, spec.get("crossing", False))
    p = smooth(resample(p, 2.0), 2.0)
    lap = np.hypot(*(np.roll(p, -1, 0) - p).T).sum()

    terrain = Terrain(geo / "tiles")

    def ground(x, y):
        e, s = (np.array([x, y]) - centre + mid) / scale @ rot.T
        return terrain.at(lon0 + e / kx, lat0 - s / ky)

    cols, lines = W // GRID + 1, H // GRID + 1
    # Average each grid cell so single noisy survey samples don't become bumps.
    o = (-GRID / 3, 0, GRID / 3)
    z = np.array(
        [
            [np.mean([ground(i * GRID + u, j * GRID + v) for u in o for v in o]) for i in range(cols)]
            for j in range(lines)
        ]
    )

    def sample(z, x, y):
        i, j = min(int(x / GRID), cols - 2), min(int(y / GRID), lines - 2)
        u, v = x / GRID - i, y / GRID - j
        return (z[j, i] * (1 - u) + z[j, i + 1] * u) * (1 - v) + (z[j + 1, i] * (1 - u) + z[j + 1, i + 1] * u) * v

    def reach(z):
        road = [sample(z, x, y) for x, y in p]
        return min(road), max(road)

    spots = spec.get("spots")
    low, high = reach(z)
    if spots:
        low, high = min(h for _, h in spots), max(h for _, h in spots)
    sharp = sharpen(z, spec.get("detail", 1.0))
    span = (low, high) if spots else reach(sharp)
    unit = min(RELIEF / (span[1] - span[0]), scale * spec["rise"])
    heights, relief, steepest, lean = hills(sharp, p, half, unit, *span, spots)

    p = resample(p, SPACING)
    d = heading(p)[0]
    source = "bacinger/f1-circuits, MIT, copyright (c) 2019-2025 Tomislav Bacinger" if "f1" in spec else "(c) OpenStreetMap contributors, Open Database License 1.0"
    relief_source = "Terrain Tiles on AWS, the road itself approximated by hand" if spots else "Terrain Tiles on AWS"
    out.mkdir(parents=True, exist_ok=True)
    (out / f"{name}.rs").write_text(
        f"""//! Generated by `scripts/gen_circuits.py`. Do not edit.
//! Centreline: {source}. Elevation: {relief_source}.
//! {real:.0f} m surveyed, {lap:.0f} m in the game (scale {scale:.2f}, rotated {angle:.0f}°),
//! {low:.0f}-{high:.0f} m above sea level, {relief:.0f} m of relief in the game.
use super::Survey;

pub(crate) const DATA: Survey = Survey {{
    half: {half:.1f},
    line: LINE,
    heights: HEIGHTS,
}};

/// Centreline in decimetres, x and y alternating, from the start line in driving order.
const LINE: &[u16] = &[
{rows([round(v * 10) for v in p.ravel()])}
];

/// `Track::hills`: a height every {GRID} m, {cols} to a row.
const HEIGHTS: &[u8] = &[
{rows(heights)}
];
"""
    )
    subprocess.run(["rustfmt", "--edition", "2024", str(out / f"{name}.rs")], check=True)
    print(f"{name}: real {real:.0f} m, lap {lap:.0f} m, scale {scale:.2f}, start heading {d:.1f}, "
          f"height {low:.0f}-{high:.0f} m, relief {relief:.0f} m, steepest {steepest:.0%}, lean {lean:.0%}, x {np.ptp(p[:,0]):.0f} y {np.ptp(p[:,1]):.0f}, {len(p)} points")


if __name__ == "__main__":
    geo, out = Path(sys.argv[1]), Path(sys.argv[2])
    for circuit in sys.argv[3:] or CIRCUITS:
        build(geo, out, circuit)
