#!/usr/bin/env python3
"""Writes the companion package's "Test scene" sample: a small TerraForge scene bundle
(export-notes.md section 13) for checking that nothing comes out mirrored in Unity.

What to look for in Unity, seen from above with TerraForge's camera:
- A tall red marker stands at the +X, +Z corner (TerraForge x = 124, z = 124).
- A row of rocks runs from the (0, 0) corner along +X; a shorter row of bushes runs along +Z.
- A dirt path runs along +X at z = 30. The hill is in the +X half.
- The morning sun comes from +X (sunrise direction 90, time 8:00).

Run: python3 make_test_scene.py <output folder>
"""
import json, math, os, struct, sys

W = D = 63          # points
SPACING = 2.0       # metres, so the ground is 124 x 124 m
CELLS = 62          # plant cells, 2 m each

def height(x, z):
    hill = 18.0 * math.exp(-(((x - 90) / 22) ** 2 + ((z - 60) / 26) ** 2))
    return 2.0 + hill + 0.6 * math.sin(x * 0.11) * math.cos(z * 0.09)

def main(out):
    os.makedirs(os.path.join(out, "terrain"), exist_ok=True)
    os.makedirs(os.path.join(out, "plants"), exist_ok=True)
    heights = [height(i * SPACING, k * SPACING) for k in range(D) for i in range(W)]
    with open(os.path.join(out, "terrain", "heights.f32"), "wb") as f:
        f.write(struct.pack("<%df" % len(heights), *heights))

    grass, dirt, rock = bytearray(W * D), bytearray(W * D), bytearray(W * D)
    for k in range(D):
        for i in range(W):
            x, z = i * SPACING, k * SPACING
            at = k * W + i
            slope = abs(height(x + 1, z) - height(x - 1, z)) + abs(height(x, z + 1) - height(x, z - 1))
            r = min(1.0, max(0.0, (slope - 0.6) * 1.5))
            d = 1.0 if abs(z - 30) < 4 else 0.0
            g = max(0.0, 1.0 - r - d)
            total = g + d + r or 1.0
            grass[at], dirt[at], rock[at] = (round(v / total * 255) for v in (g, d, r))
    for name, data in (("layer_0.u8", grass), ("layer_1.u8", dirt), ("layer_2.u8", rock)):
        with open(os.path.join(out, "terrain", name), "wb") as f:
            f.write(bytes(data))

    cover = bytearray(CELLS * CELLS)
    for cz in range(CELLS):
        for cx in range(CELLS):
            x, z = (cx + 0.5) * 2.0, (cz + 0.5) * 2.0
            if abs(z - 30) > 6 and x < 60:     # grass only in the -X half, away from the path
                cover[cz * CELLS + cx] = 200
    with open(os.path.join(out, "plants", "grass_tuft.u8"), "wb") as f:
        f.write(bytes(cover))

    objects, next_id = [], 1
    def add(asset, x, z, yaw=0.0, scale=1.0, offset=0.0):
        nonlocal next_id
        objects.append({"id": next_id, "asset": asset, "x": x, "z": z, "ground_offset": offset,
                        "yaw": yaw, "scale": scale, "slope_follow": 0.0})
        next_id += 1
    add("marker", 124.0, 124.0)
    for n in range(8):
        add("rock", 4.0 + n * 6.0, 4.0, yaw=n * 30.0)
    for n in range(4):
        add("bush", 4.0, 10.0 + n * 6.0)
    for n, (x, z) in enumerate(((80, 90), (95, 100), (70, 105), (100, 80))):
        add("pine_tree", float(x), float(z), yaw=n * 47.0, scale=1.0 + 0.1 * n)

    scene = {
        "format": "terraforge-scene",
        "version": 1,
        "name": "Mirror test",
        "weather": "weather.json",
        "terrain": {
            "width": W, "depth": D, "spacing": SPACING,
            "heights": "terrain/heights.f32",
            "layers": [
                {"name": "Grass", "color": [0.16, 0.30, 0.08], "weights": "terrain/layer_0.u8"},
                {"name": "Dirt", "color": [0.30, 0.20, 0.10], "weights": "terrain/layer_1.u8"},
                {"name": "Rock", "color": [0.32, 0.31, 0.29], "weights": "terrain/layer_2.u8"},
            ],
            "ground_color": "",
        },
        "assets": [
            {"id": "marker", "name": "Marker", "mesh": ""},
            {"id": "rock", "name": "Rock", "mesh": ""},
            {"id": "bush", "name": "Bush", "mesh": ""},
            {"id": "pine_tree", "name": "Pine tree", "mesh": ""},
            {"id": "grass_tuft", "name": "Grass tuft", "mesh": ""},
        ],
        "objects": objects,
        "plants": {
            "cell_size": 2.0, "width": CELLS, "depth": CELLS,
            "kinds": [{"asset": "grass_tuft", "coverage": "plants/grass_tuft.u8", "per_cell": 6.0,
                       "min_scale": 0.8, "max_scale": 1.3, "stiffness": 1.0}],
        },
    }
    with open(os.path.join(out, "scene.json"), "w") as f:
        json.dump(scene, f, indent=2)
        f.write("\n")

    weather = {
        "time_of_day": 8.0, "clouds": 0.4, "fog": 0.05, "fog_height": 30.0, "fog_floor": 0.0,
        "rain": 0.0, "snow": 0.0, "wind_speed": 4.0, "wind_from": 225.0, "gusts": 0.3,
        "ground_follows_weather": True, "wetness": 0.0, "snow_cover": 0.0,
        "sunrise": 6.0, "sunset": 18.0, "highest_sun": 60.0, "sunrise_direction": 90.0,
    }
    with open(os.path.join(out, "weather.json"), "w") as f:
        json.dump(weather, f, indent=2)
        f.write("\n")

if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "TestScene")
