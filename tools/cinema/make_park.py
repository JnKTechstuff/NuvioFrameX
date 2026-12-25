"""Builds FramePlayerX's park in Blender: an open-air cinema on a wide meadow
at night, its inflatable screen seen from a picnic blanket.

    blender -b --factory-startup --python tools/cinema/make_park.py -- \\
        --models target/cinema-models --out DIR --export

The picnic things are Poly Haven's (CC0), as is the photograph the far trees
are cut out of; the grass is ambientCG's (CC0); the blankets, the screens and
the food van are made here. --models is the folder holding them:
polyhaven/<asset>/*.gltf, ambientcg/Grass004/, art/moonlit_golf.jpg and
fonts/ (see docs/DEVELOPMENT.md). --export bakes the lighting and writes the player's
room files into DIR; --preview renders views from the blanket instead.

You may sit anywhere along a lane down the middle of the meadow: the player
moves your blanket and the grass round you there. That grass is a picture of
real blades as they look from the blanket: the player draws one sample a
pixel, and real ones would sparkle. The sky isn't in the files: the player
draws it, with the aurora's stars, behind the far trees.

Blender axes: x right, y towards the screen, z up; metres.
"""
import argparse
import json
import math
import random
import struct
import sys
import zlib
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
import make_cinema as mc  # noqa: E402
import make_den as den  # noqa: E402

# Your eyes, sitting on the blanket where the player starts you.
EYE = Vector((0.0, -0.35, 0.86))
# How near the screen and how far from it you may sit, and where you start.
NEAREST, FARTHEST, START = 16.0, 45.0, 26.0
SCREEN_Y = EYE.y + START
# The picture's width, its bottom edge's height and the radius of the tube
# round it, metres.
SCREEN = (25.0, 1.40, 0.7)
# The meadow runs this far; the trees stand past it.
MEADOW = 120.0
TREES = 150.0

WARM = (1.0, 0.58, 0.27)
# How bright a lantern's flame and a candle's jar are.
FLAME, JAR = 9.0, 1.9


# ----------------------------------------------------------------- materials

RED, CREAM, NAVY = (0.36, 0.025, 0.025), (0.62, 0.54, 0.40), (0.02, 0.035, 0.10)
GREEN, MUSTARD, BLACK = (0.025, 0.09, 0.045), (0.55, 0.36, 0.06), (0.012, 0.012, 0.014)
# The blankets' patterns: runs of threads, (colour, threads), and whether
# they run both ways.
WOOLS = {
    "Red check": (((RED, 60), (NAVY, 14), (RED, 8), (CREAM, 4), (RED, 8), (NAVY, 14), (RED, 60),
                   (GREEN, 24), (MUSTARD, 3), (GREEN, 24)), True),
    "Navy check": (((NAVY, 50), (GREEN, 22), (NAVY, 8), (CREAM, 3), (NAVY, 8), (GREEN, 22),
                    (NAVY, 50), (BLACK, 18)), True),
    "Cream check": (((CREAM, 64), (RED, 10), (CREAM, 10), (RED, 10), (CREAM, 64), (NAVY, 16)), True),
    "Mustard stripe": (((MUSTARD, 40), (CREAM, 12), (MUSTARD, 12), (CREAM, 12)), False),
    "Green check": (((GREEN, 56), (NAVY, 20), (MUSTARD, 4), (NAVY, 20), (GREEN, 56), (CREAM, 6)), True),
}


def wool(name, sett, both):
    """A woven blanket: each thread shows over or under the ones across it,
    stepping along as a twill does."""
    runs = np.concatenate([np.tile(np.array(colour, np.float32), (threads, 1))
                           for colour, threads in sett])
    n = len(runs)
    along, across = np.broadcast_to(runs[None], (n, n, 3)), np.broadcast_to(runs[:, None], (n, n, 3))
    k = np.arange(n)
    over = (((k[None] + k[:, None]) // 2) % 2)[..., None]
    pixels = np.where(over, along, across) if both else along * (0.9 + 0.1 * over)
    rgba = np.concatenate([pixels, np.ones((n, n, 1), np.float32)], axis=2).astype(np.float32)
    image = bpy.data.images.new(name, n, n, float_buffer=True)
    image.pixels.foreach_set(rgba.ravel())
    image.update()
    m = mc.material(name, (1, 1, 1), 1.0)
    nodes, links, bsdf = mc.nodes_of(m)
    uv = nodes.new("ShaderNodeUVMap")
    uv.uv_map = "UVMap"
    scale = nodes.new("ShaderNodeVectorMath")
    scale.operation = "SCALE"
    scale.inputs["Scale"].default_value = 5.0
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = image
    links.new(uv.outputs["UV"], scale.inputs[0])
    links.new(scale.outputs["Vector"], tex.inputs["Vector"])
    links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    return m


def ground_material():
    """The meadow under the blades, and past them: a photographed lawn,
    darker and lighter in wide patches."""
    m = mc.material("Meadow", (1, 1, 1), 1.0)
    nodes, links, bsdf = mc.nodes_of(m)
    bsdf.inputs["Specular IOR Level"].default_value = 0.0
    place = nodes.new("ShaderNodeNewGeometry")
    scale = nodes.new("ShaderNodeVectorMath")
    scale.operation = "SCALE"
    scale.inputs["Scale"].default_value = 1.0 / 1.9
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(str(den.MODELS / "ambientcg/Grass004/Grass004_2K-JPG_Color.jpg"))
    patches = nodes.new("ShaderNodeTexNoise")
    patches.inputs["Scale"].default_value = 0.23
    patches.inputs["Detail"].default_value = 5.0
    value = nodes.new("ShaderNodeMapRange")
    value.inputs["To Min"].default_value = 0.10
    value.inputs["To Max"].default_value = 0.22
    tint = nodes.new("ShaderNodeHueSaturation")
    tint.inputs["Hue"].default_value = 0.53
    tint.inputs["Saturation"].default_value = 1.4
    links.new(place.outputs["Position"], scale.inputs[0])
    links.new(scale.outputs["Vector"], tex.inputs["Vector"])
    links.new(place.outputs["Position"], patches.inputs["Vector"])
    links.new(patches.outputs[0], value.inputs["Value"])
    links.new(tex.outputs["Color"], tint.inputs["Color"])
    links.new(value.outputs["Result"], tint.inputs["Value"])
    links.new(tint.outputs["Color"], bsdf.inputs["Base Color"])
    return m


def blade_material():
    m = mc.material("Blade", (1, 1, 1), 0.9)
    nodes, links, bsdf = mc.nodes_of(m)
    bsdf.inputs["Specular IOR Level"].default_value = 0.1
    tint = nodes.new("ShaderNodeVertexColor")
    tint.layer_name = "Tint"
    links.new(tint.outputs["Color"], bsdf.inputs["Base Color"])
    return m


def build_materials():
    mats = {name: wool(name, *pattern) for name, pattern in WOOLS.items()}
    mats |= {
        "Meadow": ground_material(),
        "Blade": blade_material(),
        "Inflatable": mc.material("Inflatable", (0.040, 0.043, 0.052), 0.45),
        "Skirt": mc.material("Skirt", (0.024, 0.025, 0.029), 0.8),
        "Rope": mc.material("Rope", (0.085, 0.085, 0.085), 0.8),
        "Speaker": mc.material("Speaker", (0.022, 0.022, 0.025), 0.8),
        "Sage": mc.material("Sage", (0.13, 0.21, 0.165), 0.6),
        "Cream": mc.material("Cream", (0.58, 0.52, 0.40), 0.7),
        "Red": mc.material("Red", (0.40, 0.045, 0.04), 0.8),
        "Gold": mc.material("Gold", (0.52, 0.34, 0.10), 0.6),
        "Dark": mc.material("Dark", (0.018, 0.020, 0.020), 0.9),
        "Rubber": mc.material("Rubber", (0.035, 0.036, 0.038), 0.9),
        "Tile": mc.material("Tile", (0.55, 0.53, 0.48), 0.6),
        "Grout": mc.material("Grout", (0.30, 0.28, 0.25), 0.9),
        "Timber": mc.material("Timber", (0.26, 0.14, 0.065), 0.7),
        "Steel": mc.material("Steel", (0.30, 0.31, 0.32), 0.5),
        "Popcorn": mc.material("Popcorn", (0.70, 0.55, 0.24), 0.9),
        "Bulb": mc.material("Bulb", (0, 0, 0), 0.6, emission=(1.0, 0.62, 0.30), strength=5.0),
        "Flame": mc.material("Flame", (0, 0, 0), 0.6, emission=(1.0, 0.55, 0.22), strength=FLAME),
        "Sky": mc.material("Sky", (0, 0, 0), 1.0),
    }
    mats["Jar"] = candle_jar()
    return mats


def candle_jar():
    """A jar with a candle at its foot: amber, darker towards its lid."""
    m = mc.material("Jar", (0, 0, 0), 0.6, emission=(1, 1, 1), strength=JAR)
    nodes, links, bsdf = mc.nodes_of(m)
    place, height = nodes.new("ShaderNodeNewGeometry"), nodes.new("ShaderNodeSeparateXYZ")
    links.new(place.outputs["Position"], height.inputs["Vector"])
    span = nodes.new("ShaderNodeMapRange")
    span.inputs["From Min"].default_value, span.inputs["From Max"].default_value = 0.05, 0.21
    links.new(height.outputs["Z"], span.inputs["Value"])
    fade = nodes.new("ShaderNodeValToRGB")
    fade.color_ramp.elements[0].color = (1.0, 0.56, 0.20, 1)
    fade.color_ramp.elements[1].color = (0.26, 0.085, 0.02, 1)
    links.new(span.outputs["Result"], fade.inputs["Fac"])
    links.new(fade.outputs["Color"], bsdf.inputs["Emission Color"])
    return m


# ------------------------------------------------------------------ blankets

def draped(shapes):
    """Cloths `shapes` (width, depth, how rumpled, how finely), dropped onto
    the ground: meshes lying round their middles. Each starts longer than
    the ground it lands on, so it settles into folds, one corner thrown a
    little over itself."""
    scene = bpy.context.scene
    bpy.ops.mesh.primitive_plane_add(size=80)
    floor = bpy.context.object
    floor.modifiers.new("Ground", "COLLISION")
    floor.collision.thickness_outer = 0.006
    floor.collision.cloth_friction = 25
    cloths = []
    for k, (width, depth, rumple, fine) in enumerate(shapes):
        bpy.ops.mesh.primitive_grid_add(x_subdivisions=int(width * 34), y_subdivisions=int(depth * 34),
                                        size=1, location=(k * 6 - 15, 0, 0))
        cloth = bpy.context.object
        shift = Vector((k * 17.3, 5.1, 0.0))
        for v in cloth.data.vertices:
            x, y = v.co.x, v.co.y
            at = Vector((x * width, y * depth, 0.0))
            edge = max(abs(x), abs(y)) * 2
            wave = noise.noise(at * fine + shift) + 0.5 * noise.noise(at * fine * 2.3 + shift)
            corner = max(0.0, (x + y) * (1 if k % 2 else -1) - (0.78 if k else 0.90))
            v.co = Vector((
                at.x * (0.93 + 0.03 * noise.noise(Vector((y * 3, k * 9.0, 0.0)))) - corner * 1.2,
                at.y * (0.94 + 0.04 * noise.noise(Vector((x * 3, k * 7.0, 4.0)))),
                0.05 + rumple * (1 + wave) * (0.5 + 0.7 * edge) + corner * 1.4))
        settings = cloth.modifiers.new("Cloth", "CLOTH")
        wool_ = settings.settings
        wool_.quality, wool_.mass, wool_.air_damping = 6, 0.35, 2.0
        wool_.tension_stiffness, wool_.compression_stiffness = 25, 18
        wool_.shear_stiffness, wool_.bending_stiffness = 8, 1.6
        collision = settings.collision_settings
        collision.use_self_collision = True
        collision.self_distance_min = collision.distance_min = 0.006
        cloths.append(cloth)
    scene.frame_start, scene.frame_end = 1, 60
    for frame in range(1, 46):
        scene.frame_set(frame)
    graph = bpy.context.evaluated_depsgraph_get()
    meshes = []
    for cloth in cloths:
        mesh = bpy.data.meshes.new_from_object(cloth.evaluated_get(graph))
        middle = sum((v.co for v in mesh.vertices), Vector()) / len(mesh.vertices)
        # On the grass, not in it.
        mesh.transform(Matrix.Translation((-middle.x, -middle.y, 0.03)))
        for p in mesh.polygons:
            p.use_smooth = True
        meshes.append(mesh)
    for o in (floor, *cloths):
        bpy.data.objects.remove(o, do_unlink=True)
    scene.frame_set(1)
    return meshes


class Picnic:
    """A blanket and what stands on it, about (0, 0): one mesh a thing until
    `joined`."""

    def __init__(self, cloth, mat, most, c):
        self.c, self.lamps = c, []
        mesh = cloth.copy()
        mesh.materials.clear()
        mesh.materials.append(mat)
        obj = bpy.data.objects.new("Blanket", mesh)
        c.objects.link(obj)
        self.tree = BVHTree.FromPolygons([v.co for v in mesh.vertices],
                                         [p.vertices for p in mesh.polygons])
        simplify(obj, most)
        # Laid flat, a cloth is its own texture layout.
        obj["unwrapped"] = True
        self.parts = [obj]

    def height(self, x, y):
        hit = self.tree.ray_cast(Vector((x, y, 2.0)), Vector((0.0, 0.0, -1.0)))[0]
        return hit.z if hit else 0.03

    def put(self, asset, x, y, yaw=0.0, up=0.0, scale=1.0, most=3000, pick=None):
        """Stands a model on the blanket at (x, y)."""
        obj = den.place(den.import_model(asset, pick=pick, most=most), (x, y), yaw,
                        bottom=self.height(x, y) + 0.004 + up, scale=scale)
        for m in obj.data.materials:
            den.not_metal(m)
        self.add(obj)
        return obj

    def add(self, obj):
        for col in list(obj.users_collection):
            col.objects.unlink(obj)
        self.c.objects.link(obj)
        self.parts.append(obj)

    def lantern(self, mats, x, y, yaw, scale=0.8, most=3000):
        """A lantern with a candle lit in it."""
        self.put("wooden_lantern_01", x, y, yaw, scale=scale, most=most)
        foot = self.height(x, y)
        self.parts.append(mc.cylinder("Flame", (x, y, foot + 0.27 * scale), 0.009, 0.035,
                                      mats["Flame"], 10, self.c))
        self.lamps.append(Vector((x, y, foot + 0.30 * scale)))

    def jar(self, mats, x, y):
        """A candle in a jar, all of it aglow: a lantern's thin bars would
        flicker as far off as the others sit."""
        foot = self.height(x, y)
        for name, z, r, h, mat in (("Jar foot", 0.015, 0.07, 0.03, "Dark"), ("Glass", 0.115, 0.062, 0.17, "Jar"),
                                   ("Jar lid", 0.215, 0.066, 0.03, "Dark")):
            self.parts.append(mc.cylinder(name, (x, y, foot + z), r, h, mats[mat], 14, self.c))
        self.lamps.append(Vector((x, y, foot + 0.27)))

    def move(self, x, y, yaw):
        self.at = Matrix.Translation((x, y, 0.0)) @ Matrix.Rotation(math.radians(yaw), 4, "Z")


def simplify(obj, most):
    """Brings `obj` down to about `most` triangles."""
    obj.data.calc_loop_triangles()
    count = len(obj.data.loop_triangles)
    if count > most:
        d = obj.modifiers.new("Fewer faces", "DECIMATE")
        d.ratio = most / count
        mc.apply_modifiers(obj)


BURGUNDY = ("wine_bottles_01_burgundy",)


def your_picnic(mats, cloth, c):
    p = Picnic(cloth, mats["Red check"], 14000, c)
    p.put("wicker_basket_01", -1.0, 0.60, 28, scale=1.25, most=16000)
    p.put("carved_wooden_plate", 0.02, 0.75)
    for x, y, yaw in ((-0.04, 0.73, 20), (0.07, 0.80, 130), (0.08, 0.69, 75)):
        p.put("croissant", x, y, yaw, 0.03)
    for x, y in ((-0.36, 0.61), (-0.45, 0.68), (-0.33, 0.72)):
        p.put("food_apple_01", x, y, x * 900)
    p.put("wine_bottles_01", -0.62, 0.87, 10, most=6000, pick=BURGUNDY)
    p.put("plastic_thermos", 0.52, 0.87, 30, most=6000)
    p.lantern(mats, 1.05, 0.77, 20, most=9000)
    p.put("throw_pillows_01", 1.0, -0.45, 200, scale=0.9, most=6000)
    p.move(0.0, 0.25, 4.0)
    return p


# The cushions of the picnics that have some, dyed.
CUSHIONS = {0: (0.42, 0.36, 0.26), 2: (0.05, 0.13, 0.17), 4: (0.36, 0.16, 0.05)}


def other_picnics(mats, cloths, c):
    """Five picnics, repeated about the meadow."""
    kinds = []
    for k, (name, lit) in enumerate((("Navy check", True), ("Mustard stripe", False), ("Red check", True),
                                     ("Cream check", True), ("Green check", False))):
        p = Picnic(cloths[k], mats[name], 2600, c)
        p.put("wicker_basket_02" if k % 2 else "wicker_basket_01", -0.5, 0.35, 35 * k, most=3500)
        if lit:
            p.jar(mats, 0.55, 0.40)
        if k in CUSHIONS:
            cushions = p.put("throw_pillows_01", 0.35, -0.35, 160 + 40 * k, scale=0.85, most=1600)
            for i, m in enumerate(cushions.data.materials):
                cushions.data.materials[i] = m.copy()
                den.dye(cushions.data.materials[i], CUSHIONS[k])
        if k != 2:
            p.put("wine_bottles_01", -0.05, 0.45, most=900, pick=BURGUNDY)
            p.put("food_apple_01", 0.12, 0.2, 50, most=300)
        if k in (1, 3):
            p.put("plastic_thermos", 0.3, 0.42, 20, most=800)
        kinds.append(p)
    return kinds


# Where the other blankets lie, each a kind of picnic and its turn: well
# apart, and off the lane yours moves along.
SPOTS = [(0, -5.6, 4.2, 14), (3, 6.4, 3.2, -20), (2, 5.2, 10.6, 8), (0, -4.9, 11.4, -12),
         (1, 11.2, 9.6, -30), (2, -11.4, 9.0, 25), (3, 8.8, 16.2, 12), (4, -9.0, 16.8, -6),
         (0, 16.2, 15.0, -18), (1, 18.4, 4.4, 10), (0, -18.4, 2.6, -14), (4, -6.6, -4.4, 18),
         (2, 7.0, -5.2, -10), (3, 13.4, -2.2, 35), (2, -13.6, -3.4, -28), (0, 5.6, -12.2, 5),
         (1, -5.4, -11.8, 22), (4, 12.2, -11.6, -8), (3, -12.8, -12.4, 30), (2, -6.6, -19.6, -15),
         (0, 6.8, -20.4, 12), (3, 15.4, -20.0, -22), (1, -16.6, -20.8, 6), (2, 24.6, 10.2, 0),
         (4, -23.6, -7.0, 12), (0, 23.0, -8.5, -25)]


# ------------------------------------------------------------------- screens

def inflatable(mats, c):
    """The inflatable screen, as at film nights in British parks: one fat
    black tube standing on the grass round the picture, a rippled skirt
    below it, ropes from its corners and speakers at its sides."""
    width, bottom, tube = SCREEN
    height = width * 9 / 16
    y = SCREEN_Y
    half, low, top = width / 2 + tube + 0.15, tube * 0.9, bottom + height + tube + 0.15
    parts, path = [], []
    big, small = 1.4 * tube, 1.1 * tube
    for x, z, start, r in ((half - big, top - big, 0, big), (-half + big, top - big, 90, big),
                           (-half + small, low + small, 180, small), (half - small, low + small, 270, small)):
        for k in range(7):
            a = math.radians(start + 15 * k)
            path.append(Vector((x + r * math.cos(a), y + 0.75 * tube, z + r * math.sin(a))))
    path.append(path[0].copy())
    fine = []
    for a, b in zip(path, path[1:]):
        steps = max(1, round((b - a).length / 1.2))
        fine += [a.lerp(b, k / steps) for k in range(steps)]
    parts.append(den.tube("Frame", [*fine, fine[0].copy()], tube, mats["Inflatable"], c))
    for side in (-1, 1):
        parts.append(den.tube("Leg", [Vector((side * half * 0.7, y + 1.6 * tube, top * 0.72)),
                                      Vector((side * half * 0.7, y + 1.6 * tube + 0.4 * top, 0.4))],
                              tube * 0.65, mats["Inflatable"], c))
        for a, b in (((side * half, y - 0.2, top + 0.2), (side * (half + 0.42 * top), y - 0.56 * top, 0.0)),
                     ((side * half, y - 0.2, top * 0.56), (side * (half + 0.32 * top), y - 0.35 * top, 0.0)),
                     ((side * half, y + 1.3, top + 0.2), (side * (half + 0.4 * top), y + 0.6 * top, 0.0))):
            parts.append(ribbon("Rope", a, b, 0.065, mats["Rope"], c))
        x, foot = side * (half + 2.0), 0.0
        for w, h in ((1.2, 0.9), (0.9, 0.7), (0.9, 0.7)):
            parts.append(mc.box("Speaker", (x - w / 2, y - 1.2, foot), (x + w / 2, y - 0.4, foot + h),
                                mats["Speaker"], collection=c))
            foot += h + 0.02
    # The black round the picture and the skirt below it are one sheet across
    # the middle of the tube: the player's depth tells things apart only some
    # 20 cm at this distance, and two sheets would show through each other.
    bm = bmesh.new()
    columns = round(width * 7)
    rows = [(low, 1.0), ((low + bottom) / 2, 0.8), (bottom - 0.2, 0.0), (bottom + height + tube, 0.0)]
    sheet = [[bm.verts.new(((k / columns - 0.5) * (width + 1.2 * tube),
                             y + 0.75 * tube + 0.07 * deep * math.sin(k * 0.9), z))
              for k in range(columns + 1)] for z, deep in rows]
    for a, b in zip(sheet, sheet[1:]):
        for k in range(columns):
            bm.faces.new((a[k], a[k + 1], b[k + 1], b[k]))
    parts.append(mc.to_object("Skirt", bm, [mats["Skirt"]], c, smooth=True))
    for p in parts[0].data.polygons:
        p.use_smooth = True
    return mc.join(parts, "Screen")


# ----------------------------------------------------------------------- van

# Where the food van stands and how it is turned: off to the left, facing
# the blankets.
VAN = (-26.0, 12.0, 70.0)
# Half its length and depth, and its hatch: how far it reaches either side
# and between which heights.
LONG, DEEP = 2.45, 1.05
HATCH, SILL, LINTEL = 1.80, 1.12, 2.34


def open_front(obj):
    """Takes away what of `obj` faces -y, where a sheet stands before it."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.normal_update()
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.normal.y < -0.9], context="FACES")
    bm.to_mesh(obj.data)
    bm.free()
    return obj


def ribbon(name, a, b, wide, mat, c):
    """A rope from `a` to `b`, flat and facing where you sit: the far side of
    a round one would show through it."""
    a, b = Vector(a), Vector(b)
    side = (b - a).cross(EYE - (a + b) / 2).normalized() * wide / 2
    bm = bmesh.new()
    f = bm.faces.new([bm.verts.new(v) for v in (a - side, b - side, b + side, a + side)])
    f.normal_update()
    if f.normal.dot(EYE - a) < 0:
        f.normal_flip()
    return mc.to_object(name, bm, [mat], c)


def corners(x0, z0, x1, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


class Van:
    """A food van at work, about (0, 0) facing -y.

    It stands too far off for the player to draw what is small in it, one
    sample a pixel, or to tell things apart less than 30 cm in depth. So its
    front, its back wall and its signs are single sheets (`sheets`, each with
    how far before and behind it to look), and all that is on them (`rich`)
    is only there to be painted onto them."""

    def __init__(self, mats, c):
        self.mats, self.c = mats, c
        self.rich, self.plain, self.sheets = [], [], []
        self.body()
        self.inside()
        self.counter()
        self.outside()

    def box(self, name, lo, hi, mat, group=None):
        o = mc.box(name, lo, hi, self.mats[mat], collection=self.c)
        (self.rich if group is None else group).append(o)
        return o

    def rod(self, name, centre, radius, height, mat, group=None, segments=16):
        o = mc.cylinder(name, centre, radius, height, self.mats[mat], segments, self.c)
        (self.rich if group is None else group).append(o)
        return o

    def words(self, text, font, size, x, y, z, mat):
        """`text` centred on (x, z), standing at `y` and read from -y."""
        curve = bpy.data.curves.new(text, "FONT")
        curve.body, curve.size = text, size
        curve.align_x = curve.align_y = "CENTER"
        curve.font = bpy.data.fonts.load(str(den.MODELS / "fonts" / font), check_existing=True)
        shape = mc.link(bpy.data.objects.new(text, curve), self.c)
        bpy.context.view_layer.update()
        mesh = bpy.data.meshes.new_from_object(
            shape.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        bpy.data.objects.remove(shape, do_unlink=True)
        mesh.transform(Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.pi / 2, 4, "X"))
        mesh.materials.clear()
        mesh.materials.append(self.mats[mat])
        o = bpy.data.objects.new(f"Words {text}", mesh)
        self.c.objects.link(o)
        self.rich.append(o)

    def arrow(self, x, y, z):
        """An arrow to the left, painted with a brush."""
        shape = ((-0.20, 0.0), (0.0, -0.10), (0.0, -0.02), (0.20, -0.03), (0.20, 0.03), (0.0, 0.02), (0.0, 0.10))
        self.flat("Arrow", y, [(x + dx, z + dz) for dx, dz in shape], "Cream")

    def wheels(self, front):
        """Two wheels standing out from the side under one mudguard, and
        what holds it level while it is parked."""
        guard = [(-0.86 + 0.34 * (1 - math.cos(a)), 0.36 + 0.38 * math.sin(a))
                 for a in (math.pi / 2 * k / 8 for k in range(9))]
        guard += [(-x, z) for x, z in reversed(guard)]
        self.flat("Wheel well", front - 0.03, [(guard[0][0], 0.42), *guard[1:-1], (guard[-1][0], 0.42)], "Dark")
        bm = bmesh.new()
        inner = [(x * 0.955, z - 0.05 * min(1.0, 4 * (z - 0.36))) for x, z in guard]
        rings = [[bm.verts.new((x, y, z)) for x, z in line]
                 for line, y in ((guard, front), (guard, front - 0.24), (inner, front - 0.24), (inner, front))]
        for a, b in zip(rings, rings[1:]):
            for k in range(len(guard) - 1):
                bm.faces.new((a[k], a[k + 1], b[k + 1], b[k]))
        self.plain.append(mc.to_object("Mudguard", bm, [self.mats["Cream"]], self.c))
        r = 0.32
        ring = lambda x, size: [(x + size * math.cos(a), r + size * math.sin(a))
                                for a in (math.tau * k / 32 for k in range(32))]
        for x in (-0.38, 0.38):
            tyre = mc.cylinder("Tyre", (0, 0, 0), r, 0.18, self.mats["Rubber"], 32, self.c)
            tyre.data.transform(Matrix.Translation((x, front - 0.10, r)) @ Matrix.Rotation(math.pi / 2, 4, "X"))
            self.plain.append(open_front(tyre))
            for size, mat, out in ((r, "Rubber", 0.0), (0.245, "Cream", 0.004), (0.195, "Dark", 0.008),
                                   (0.175, "Steel", 0.012), (0.07, "Cream", 0.030)):
                self.flat("Wheel", front - 0.21 - out, ring(x, size), mat)
            for k in range(8):
                a = math.tau * k / 8
                hole = [(px + 0.122 * math.cos(a), pz + 0.122 * math.sin(a)) for px, pz in ring(x, 0.021)]
                self.flat("Wheel", front - 0.226, hole, "Dark")
        self.sheet("Wheels", front - 0.20, [ring(x, r) for x in (-0.38, 0.38)], 0.08, 0.02, 1.5)
        for x in (-LONG + 0.22, LONG - 0.28):
            self.box("Steady", (x, front + 0.10, 0.0), (x + 0.06, front + 0.16, 0.42), "Steel", self.plain)
        self.box("Jockey post", (LONG + 0.66, -0.03, 0.10), (LONG + 0.72, 0.03, 0.78), "Steel", self.plain)
        self.box("Jockey wheel", (LONG + 0.60, -0.04, 0.0), (LONG + 0.78, 0.04, 0.18), "Dark", self.plain)
        # Its shadow: the grass is painted without it.
        self.box("Under it", (-LONG + 0.1, 0.0, 0.0), (LONG - 0.1, 0.05, 0.42), "Dark", self.plain)

    def face(self, name, points, seen, mat):
        """One flat piece, lit on the side towards `seen`."""
        bm = bmesh.new()
        f = bm.faces.new([bm.verts.new(v) for v in points])
        f.normal_update()
        if f.normal.dot(Vector(seen)) < 0:
            f.normal_flip()
        self.plain.append(mc.to_object(name, bm, [self.mats[mat]], self.c))

    def flat(self, name, y, outline, mat, group=None):
        """A flat piece of `outline`, (x, z) corners, facing -y at `y`."""
        bm = bmesh.new()
        bm.faces.new([bm.verts.new((x, y, z)) for x, z in outline])
        o = mc.to_object(name, bm, [self.mats[mat]], self.c)
        (self.rich if group is None else group).append(o)
        return o

    def sheet(self, name, y, outlines, before, behind, finer=1.0):
        """A sheet of pieces, each an outline of (x, z) corners, at `y`,
        facing -y, its texture `finer` than its size alone would have it."""
        bm = bmesh.new()
        for outline in outlines:
            bm.faces.new([bm.verts.new((x, y, z)) for x, z in outline])
        o = mc.to_object(name, bm, [self.mats["Dark"]], self.c)
        # Its texture lies on it as it stands.
        uv = o.data.uv_layers.new(name="UVMap")
        for loop, at in zip(o.data.loops, uv.data):
            v = o.data.vertices[loop.vertex_index].co
            at.uv = (v.x, v.z)
        o["unwrapped"] = True
        across = [x for outline in outlines for x, _ in outline]
        o["wide"] = finer * (max(across) - min(across))
        self.sheets.append((o, (before, before + behind)))
        return o

    def model(self, asset, x, y, z, yaw=0.0, scale=1.0, most=2500, pick=None, group=None):
        o = den.place(den.import_model(asset, pick=pick, most=most), (x, y), yaw, bottom=z, scale=scale)
        for m in o.data.materials:
            den.not_metal(m)
        for col in list(o.users_collection):
            col.objects.unlink(o)
        self.c.objects.link(o)
        (self.rich if group is None else group).append(o)
        return o

    def popcorn(self, x, y, z, size=1.0):
        """A striped box of popcorn."""
        w, h = 0.055 * size, 0.17 * size
        for k in range(5):
            self.box("Popcorn box", (x - w + 0.4 * w * k, y - w, z), (x - w + 0.4 * w * (k + 1), y + w, z + h),
                     "Red" if k % 2 == 0 else "Cream")
        rng = random.Random(round(x * 1000))
        for _ in range(9):
            self.rod("Popcorn", (x + rng.uniform(-0.8, 0.8) * w, y + rng.uniform(-0.8, 0.8) * w,
                                 z + h + rng.uniform(0, 0.02) * size), 0.018 * size, 0.03 * size, "Popcorn", segments=7)

    def body(self):
        front = -DEEP
        # Painted: boards below, a cream rail, the posts and the band over
        # the hatch.
        for x0, z0, x1, z1 in self.front_pieces():
            self.box("Side", (x0, front, z0), (x1, front + 0.03, z1), "Sage")
        for k in range(1, 33):
            x = -LONG + k * 2 * LONG / 33
            self.box("Board", (x - 0.006, front - 0.002, 0.42), (x + 0.006, front, 1.02), "Dark")
        for z0, z1 in ((0.42, 0.47), (1.02, SILL), (LINTEL, LINTEL + 0.06), (2.68, 2.74)):
            self.box("Rail", (-LONG, front - 0.02, z0), (LONG, front, z1), "Cream")
        self.words("popcorn  ·  toasties  ·  ices  ·  hot chocolate", "Limelight-Regular.ttf", 0.19,
                   0.0, front - 0.012, 0.885, "Cream")
        self.box("Board", (-2.36, front - 0.03, 1.28), (-1.88, front, 2.22), "Timber")
        self.box("Board", (-2.33, front - 0.035, 1.31), (-1.91, front - 0.03, 2.19), "Dark")
        for k, line in enumerate(("TONIGHT", "gates 7", "film at dusk", "bring a", "blanket!")):
            self.words(line, "AmaticSC-Bold.ttf", 0.19 if k == 0 else 0.155, -2.12, front - 0.038,
                       2.07 - 0.165 * k, "Gold" if k == 0 else "Cream")
        self.box("Poster", (1.93, front - 0.01, 1.42), (2.32, front, 2.05), "Cream")
        self.words("ices", "Limelight-Regular.ttf", 0.17, 2.125, front - 0.014, 1.92, "Red")
        for z, r, mat in ((1.73, 0.085, "Cream"), (1.60, 0.055, "Popcorn")):
            scoop = self.rod("Ice", (0, 0, 0), r, 0.008, mat)
            scoop.data.transform(Matrix.Translation((2.125, front - 0.014, z)) @ Matrix.Rotation(math.pi / 2, 4, "X"))
        self.wheels(front)
        self.sheet("Front", front - 0.02, [corners(*p) for p in self.front_pieces()], 0.10, 0.12, 1.4)
        # The rest of the shell: ends, back, floor and a bowed roof.
        arch = [(-DEEP + 2 * DEEP * k / 10, 2.74 + 0.30 * math.sin(math.pi * k / 10)) for k in range(11)]
        bm = bmesh.new()
        rows = [[bm.verts.new((x, y, z)) for y, z in arch] for x in (-LONG, LONG)]
        for k in range(10):
            bm.faces.new((rows[0][k], rows[1][k], rows[1][k + 1], rows[0][k + 1]))
        self.plain.append(mc.to_object("Roof", bm, [self.mats["Cream"]], self.c))
        for x in (-LONG, LONG):
            self.face("End", [(x, -DEEP, 0.42), (x, DEEP, 0.42), *((x, y, z) for y, z in reversed(arch))],
                      (x, 0, 0), "Cream")
        self.face("Back", [(-LONG, DEEP, 0.42), (LONG, DEEP, 0.42), (LONG, DEEP, 2.74), (-LONG, DEEP, 2.74)],
                  (0, 1, 0), "Cream")

    @staticmethod
    def front_pieces():
        """The front round the hatch: (x0, z0, x1, z1) each."""
        return [(-LONG, 0.42, LONG, SILL), (-LONG, SILL, -HATCH, LINTEL), (HATCH, SILL, LONG, LINTEL),
                (-LONG, LINTEL, LONG, 2.74)]

    def inside(self):
        wall, wide = DEEP - 0.2, LONG - 0.15
        self.box("Wall", (-wide, wall, SILL - 0.2), (wide, wall + 0.05, 2.5), "Tile")
        for k in range(1, 31):
            x = -wide + 2 * wide * k / 31
            self.box("Grout", (x - 0.004, wall - 0.002, SILL - 0.2), (x + 0.004, wall, 2.5), "Grout")
        for k in range(1, 14):
            z = SILL - 0.2 + 0.105 * k
            self.box("Grout", (-wide, wall - 0.002, z - 0.004), (wide, wall, z + 0.004), "Grout")
        low, high = 1.46, 1.88
        for z, x0, x1 in ((low, -wide, wide), (high, -wide, -0.72), (high, 0.72, wide)):
            self.box("Shelf", (x0, wall - 0.26, z - 0.035), (x1, wall, z), "Timber")
        # The menu between the upper shelves.
        self.box("Menu", (-0.66, wall - 0.03, 1.62), (0.66, wall, 2.36), "Timber")
        self.box("Menu", (-0.62, wall - 0.035, 1.66), (0.62, wall - 0.03, 2.32), "Dark")
        for k, (what, price) in enumerate((("popcorn", "4"), ("cheese toastie", "7"), ("hot chocolate", "4"),
                                           ("ice cream", "3"))):
            self.words(what, "AmaticSC-Bold.ttf", 0.165, -0.14, wall - 0.04, 2.21 - 0.15 * k, "Cream")
            self.words(price, "AmaticSC-Bold.ttf", 0.165, 0.50, wall - 0.04, 2.21 - 0.15 * k, "Gold")
        y = wall - 0.13
        for k in range(5):
            self.popcorn(-2.12 + 0.17 * k, y, low)
        for k, mat in enumerate(("Red", "Popcorn", "Sage", "Gold", "Red", "Tile")):
            x = -1.14 + 0.17 * k
            self.rod("Sweets", (x, y, low + 0.085), 0.068, 0.17, mat)
            self.rod("Lid", (x, y, low + 0.185), 0.072, 0.03, "Steel")
        self.model("carrot_cake", 0.12, y, low, 20, scale=1.1)
        self.model("tea_set_01", 0.62, y, low, 0, scale=0.9, most=6000)
        self.model("bananas", 1.12, y, low, 40, scale=1.2)
        for k in range(4):
            self.model("lemon", 1.42 + 0.08 * (k % 3), y - 0.05 + 0.08 * (k // 3), low, 50 * k)
        self.model("plastic_thermos", 1.76, y, low, 30)
        self.model("plastic_thermos", 1.94, y, low, 200)
        self.model("wine_bottles_01", -1.62, y, high, 0, most=9000)
        for k in range(4):
            self.rod("Cups", (-1.10 + 0.11 * k, y, high + 0.11 + 0.02 * (k % 2)), 0.042, 0.22 + 0.04 * (k % 2), "Cream")
        self.model("wicker_basket_01", 1.12, y, high, 0, scale=1.1, most=6000)
        for k in range(5):
            self.model("croissant", 0.98 + 0.07 * k, y - 0.03 + 0.04 * (k % 2), high + 0.07, 60 * k, scale=0.9, most=900)
        for k in range(4):
            self.popcorn(1.58 + 0.17 * k, y, high, 0.95)
        self.sheet("Back wall", wall - 0.30, [corners(-wide, SILL - 0.1, wide, 2.44)], 0.05, 0.40, 1.2)
        # The room round it.
        # Half a metre inside its shell, or from farther back one would show
        # through the other.
        for x, near, far in ((-HATCH - 0.12, wall, -DEEP + 0.1), (HATCH + 0.12, -DEEP + 0.1, wall)):
            self.face("End", [(x, near, 0.9), (x, far, 0.9), (x, far, 2.5), (x, near, 2.5)], (-x, 0, 0), "Cream")
        self.face("Ceiling", [(-wide, -DEEP + 0.05, 2.46), (wide, -DEEP + 0.05, 2.46), (wide, wall, 2.46),
                              (-wide, wall, 2.46)], (0, 0, -1), "Cream")
        self.lamps = []
        for x in (-1.15, 0.0, 1.15):
            self.rod("Shade", (x, -0.25, 2.30), 0.15, 0.12, "Dark", self.plain, 20)
            self.rod("Bulb", (x, -0.25, 2.21), 0.075, 0.09, "Bulb", self.plain, 14)
            self.lamps.append(Vector((x, -0.25, 2.12)))

    def counter(self):
        y = -DEEP + 0.32
        self.box("Counter", (-HATCH - 0.05, -DEEP - 0.40, SILL - 0.08), (HATCH + 0.05, -DEEP - 0.02, SILL + 0.03),
                 "Timber", self.plain)
        # A popcorn cart's glass box, a coffee machine, cake under a dome and
        # a till: few, and large enough to stay still from the blankets.
        self.box("Popper", (-1.62, y - 0.22, SILL), (-1.06, y + 0.22, SILL + 0.16), "Red", self.plain)
        self.box("Popcorn heap", (-1.58, y - 0.18, SILL + 0.16), (-1.10, y + 0.18, SILL + 0.44), "Popcorn", self.plain)
        self.box("Popper top", (-1.62, y - 0.22, SILL + 0.60), (-1.06, y + 0.22, SILL + 0.72), "Red", self.plain)
        for x in (-1.60, -1.12):
            self.box("Popper post", (x, y - 0.20, SILL + 0.16), (x + 0.05, y - 0.15, SILL + 0.60), "Gold", self.plain)
        self.box("Coffee machine", (0.72, y - 0.20, SILL + 0.06), (1.42, y + 0.24, SILL + 0.50), "Steel", self.plain)
        self.box("Coffee machine", (0.76, y - 0.26, SILL + 0.30), (1.38, y - 0.18, SILL + 0.42), "Dark", self.plain)
        self.rod("Cake stand", (0.18, y, SILL + 0.06), 0.17, 0.12, "Cream", self.plain, 20)
        self.rod("Cake", (0.18, y, SILL + 0.20), 0.14, 0.16, "Timber", self.plain, 20)
        self.rod("Icing", (0.18, y, SILL + 0.30), 0.145, 0.05, "Cream", self.plain, 20)
        self.box("Till", (-0.52, y - 0.12, SILL), (-0.22, y + 0.12, SILL + 0.24), "Dark", self.plain)

    def outside(self):
        # A striped awning, one cloth, its front edge hanging down.
        bm = bmesh.new()
        count = 15
        line = [(-DEEP - 0.03, 2.66), (-DEEP - 0.6, 2.56), (-DEEP - 1.15, 2.44), (-DEEP - 1.17, 2.24)]
        rows = [[bm.verts.new(((k / count - 0.5) * 4.1, y, z)) for k in range(count + 1)] for y, z in line]
        for a, b in zip(rows, rows[1:]):
            for k in range(count):
                bm.faces.new((a[k], a[k + 1], b[k + 1], b[k])).material_index = k % 2
        self.plain.append(mc.to_object("Awning", bm, [self.mats["Red"], self.mats["Cream"]], self.c))
        # Its name over it, lit round with bulbs like a picture house's.
        y, x, z0, z1 = -DEEP + 0.05, 1.95, 2.98, 3.70
        self.box("Name board", (-x, y, z0), (x, y + 0.04, z1), "Gold")
        self.box("Name board", (-x + 0.05, y - 0.01, z0 + 0.05), (x - 0.05, y, z1 - 0.05), "Dark")
        self.box("Name board", (-x + 0.15, y - 0.02, z0 + 0.15), (x - 0.15, y - 0.01, z1 - 0.15), "Cream")
        self.words("THE INTERVAL", "Limelight-Regular.ttf", 0.47, 0.0, y - 0.03, (z0 + z1) / 2 - 0.02, "Red")
        across, up = 24, 4
        spots = [(-x + 0.10 + (2 * x - 0.20) * k / across, z) for k in range(across + 1) for z in (z0 + 0.10, z1 - 0.10)]
        spots += [(side, z0 + 0.10 + (z1 - z0 - 0.20) * k / up) for k in range(1, up) for side in (-x + 0.10, x - 0.10)]
        for bx, bz in spots:
            bulb = self.rod("Bulb", (0, 0, 0), 0.026, 0.02, "Bulb", segments=10)
            bulb.data.transform(Matrix.Translation((bx, y - 0.02, bz)) @ Matrix.Rotation(math.pi / 2, 4, "X"))
        self.sheet("Name", y - 0.06, [corners(-x, z0, x, z1)], 0.06, 0.12)
        for side in (-1.5, 1.5):
            self.box("Name post", (side - 0.05, y + 0.35, 2.8), (side + 0.05, y + 0.45, 3.4), "Dark", self.plain)
        self.box("Tow bar", (LONG, -0.08, 0.42), (LONG + 0.9, 0.08, 0.54), "Dark", self.plain)
        # Crates of stock and a board on the grass.
        crates = ((-3.15, 0.0, "Timber"), (-3.10, 0.36, "Timber"), (-3.85, 0.0, "Sage"))
        for x, z, mat in crates:
            open_front(self.box("Crate", (x, -0.55, z), (x + 0.55, -0.1, z + 0.35), mat, self.plain))
            self.box("Crate", (x, -0.505, z), (x + 0.55, -0.50, z + 0.35), "Dark")
            for k in range(3):
                self.box("Slat", (x, -0.515, z + 0.01 + 0.115 * k), (x + 0.55, -0.505, z + 0.105 + 0.115 * k), mat)
            for side in (0.0, 0.50):
                self.box("Slat", (x + side, -0.53, z), (x + side + 0.05, -0.515, z + 0.35), mat)
        self.sheet("Crates", -0.55, [corners(x, z, x + 0.55, z + 0.35) for x, z, _ in crates], 0.05, 0.08, 1.3)
        self.box("Board", (2.95, -1.62, 0.02), (3.60, -1.58, 1.05), "Timber")
        self.box("Board", (2.99, -1.63, 0.06), (3.56, -1.62, 1.01), "Dark")
        for line, z, mat in (("popcorn", 0.76, "Gold"), ("this way", 0.50, "Cream")):
            self.words(line, "AmaticSC-Bold.ttf", 0.26, 3.275, -1.64, z, mat)
        self.arrow(3.275, -1.64, 0.24)
        self.sheet("A-board", -1.68, [corners(2.95, 0.02, 3.60, 1.05)], 0.06, 0.12, 2.5)

    def stand(self, x, y, yaw):
        """Puts it on the meadow and lights it."""
        at = Matrix.Translation((x, y, 0.0)) @ Matrix.Rotation(math.radians(yaw), 4, "Z")
        for o in (*self.rich, *self.plain, *(s for s, _ in self.sheets)):
            o.data.transform(at)
        for lamp in self.lamps:
            den.point_light("Van light", at @ lamp, 17.0, 0.07, (1.0, 0.76, 0.48))
        # From under its awning onto its side, and what its bulbs throw on the
        # name.
        for height, lit, power in ((2.30, 0.7, 26.0), (3.36, 3.34, 9.0)):
            den.area_light("Van light", at @ Vector((0.0, -DEEP - 0.95, height)), at @ Vector((0.0, -DEEP, lit)),
                           power, 3.6, 0.1, (1.0, 0.76, 0.48))
        for sheet, _ in self.sheets:
            sheet.hide_render = True


# -------------------------------------------------------------------- meadow

def tuft(rng, count, reach, mat):
    """`count` blades of grass about (0, 0), thinning out over `reach`."""
    corners, faces, tints = [], [], []
    for _ in range(count):
        x, y, a = rng.gauss(0, reach), rng.gauss(0, reach), rng.uniform(0, math.tau)
        h, w = rng.uniform(0.025, 0.065), 0.0035
        lean = rng.uniform(0.2, 0.8) * h
        ca, sa, first = math.cos(a), math.sin(a), len(corners)
        corners += [(x - sa * w, y + ca * w, 0.0), (x + sa * w, y - ca * w, 0.0),
                    (x + ca * lean * 0.4 + sa * w * 0.7, y + sa * lean * 0.4 - ca * w * 0.7, h * 0.6),
                    (x + ca * lean * 0.4 - sa * w * 0.7, y + sa * lean * 0.4 + ca * w * 0.7, h * 0.6),
                    (x + ca * lean, y + sa * lean, h)]
        faces += [(first, first + 1, first + 2, first + 3), (first + 3, first + 2, first + 4)]
        k = rng.random()
        tints += [(0.04 + 0.06 * k, 0.085 + 0.07 * k, 0.02 + 0.018 * k, 1.0)] * 5
    mesh = bpy.data.meshes.new("Tuft")
    mesh.from_pydata(corners, [], faces)
    mesh.materials.append(mat)
    mesh.color_attributes.new("Tint", "FLOAT_COLOR", "POINT").data.foreach_set(
        "color", np.array(tints, np.float32).ravel())
    return mesh


def grow_grass(mats, c):
    """Blades out to where one is too small to see from the blanket."""
    rng = random.Random(11)
    for count, reach, near, far, step in ((5200, 0.42, 0.0, 5.5, 0.62), (5200, 0.85, 5.0, 20.0, 1.3),
                                          (5200, 1.7, 19.0, 44.0, 2.8)):
        kinds = [tuft(rng, count, reach, mats["Blade"]) for _ in range(5)]
        for i in range(-int(far / step) - 1, int(far / step) + 2):
            for j in range(-int(far / step) - 1, int(far / step) + 2):
                x, y = (i + rng.uniform(-0.5, 0.5)) * step, (j + rng.uniform(-0.5, 0.5)) * step
                if near < math.hypot(x, y) < far:
                    o = bpy.data.objects.new("Tuft", rng.choice(kinds))
                    c.objects.link(o)
                    o.location = (x, y + EYE.y, -0.004)
                    o.rotation_euler = (0.0, 0.0, rng.uniform(0, math.tau))
                    o.scale = (1.0, 1.0, rng.uniform(0.8, 1.1))


# The painted ground's rows in its texture: each a third of the way round,
# with a margin past its ends, from just below the horizon to this far down.
ROWS, ROW_MARGIN, DOWN = 3, 1.5, 56.0
GROUND_SIZE = 4096


def ground_uv(turn, down, row):
    """Where the ground seen `turn` degrees clockwise from the screen and
    `down` below the horizon lies in its texture, in `row`."""
    each = 360.0 / ROWS
    u = (turn - row * each + ROW_MARGIN) / (each + 2 * ROW_MARGIN)
    v = (row + (down / DOWN) * 0.976 + 0.012) / ROWS
    return u, 1.0 - v


def ground_mesh(mat, c):
    """The meadow as rings about your eyes, its texture laid as you see it."""
    rings, r = [], MEADOW
    nearest = EYE.z / math.tan(math.radians(DOWN))
    while r > nearest:
        rings.append(r)
        r /= 1.15
    rings.append(nearest)
    around = 120
    bm = bmesh.new()
    layer = bm.loops.layers.uv.new("UVMap")
    corners = [[bm.verts.new((EYE.x + r * math.sin(math.tau * k / around),
                              EYE.y + r * math.cos(math.tau * k / around), 0.0))
                for k in range(around)] for r in rings]
    downs = [math.degrees(math.atan2(EYE.z, r)) for r in rings]
    for i in range(len(rings) - 1):
        for k in range(around):
            row = k * ROWS // around
            face = bm.faces.new((corners[i][k], corners[i + 1][k], corners[i + 1][(k + 1) % around],
                                 corners[i][(k + 1) % around]))
            for loop, (ring, step) in zip(face.loops, ((i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1))):
                loop[layer].uv = ground_uv(360.0 * step / around, downs[ring], row)
    return mc.to_object("Ground", bm, [mat], c)


def paint_ground(out, samples):
    """The ground's texture: the meadow all round as your eyes see it, in
    ROWS rows from the top. Your picnic lights and shades it but isn't in the
    picture, and nothing else is there: it goes with you, past the others."""
    scene = bpy.context.scene
    each = GROUND_SIZE / (360.0 / ROWS + 2 * ROW_MARGIN)
    width, height = round(each * 360.0), round(GROUND_SIZE / ROWS * 0.976)
    camera = bpy.data.objects.new("Round", bpy.data.cameras.new("Round"))
    mc.link(camera)
    camera.location = EYE
    # Its middle looks at the screen.
    camera.rotation_euler = (math.radians(90), 0.0, 0.0)
    lens = camera.data
    lens.type = "PANO"
    lens.panorama_type = "EQUIRECTANGULAR"
    lens.latitude_min, lens.latitude_max = math.radians(-DOWN), 0.0
    lens.longitude_min, lens.longitude_max = -math.pi, math.pi
    lens.clip_start = 0.02
    lens.clip_end = 1000.0
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = width, height
    scene.render.resolution_percentage = 100
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.image_settings.file_format = "PNG"
    raw = out / "ground-raw.png"
    scene.render.filepath = str(raw)
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(str(raw))
    flat = np.empty(width * height * 4, np.float32)
    image.pixels.foreach_get(flat)
    # From the top row down, starting where you face.
    seen = np.roll(flat.reshape(height, width, 4)[::-1, :, :3], -(width // 2), axis=1)
    # Past the meadow's edge it is sky: the grass runs on instead, or that
    # paler line would show through as the texture shrinks with distance.
    edge = math.ceil(1.2 * math.degrees(math.atan2(EYE.z, MEADOW)) / DOWN * height)
    seen[:edge] = seen[edge]
    sheet = np.zeros((GROUND_SIZE, GROUND_SIZE, 3), np.float32)
    for row in range(ROWS):
        start = round((row * 360.0 / ROWS - ROW_MARGIN) * each)
        columns = np.arange(start, start + GROUND_SIZE) % width
        top, bottom = round(row * GROUND_SIZE / ROWS), round((row + 1) * GROUND_SIZE / ROWS)
        # Its top and bottom lines run on into the gap between rows.
        lines = np.arange(top, bottom) - round((row + 0.012) * GROUND_SIZE / ROWS)
        sheet[top:bottom] = seen[np.clip(lines, 0, height - 1)][:, columns]
    bpy.data.images.remove(image)
    raw.unlink()
    return sheet


def save_picture(sheet, path, quality=95):
    """Writes `sheet` (rows from the top, colours as shown) as a JPEG."""
    height, width = sheet.shape[:2]
    image = bpy.data.images.new(path.stem, width, height, alpha=False)
    rgba = np.ones((height, width, 4), np.float32)
    rgba[..., :3] = sheet[::-1]
    image.pixels.foreach_set(rgba.ravel())
    image.filepath_raw = str(path)
    image.file_format = "JPEG"
    image.save(quality=quality)
    bpy.data.images.remove(image)
    print("Wrote", path.name, flush=True)


# --------------------------------------------------------------- the far trees

# The band of the photograph kept, degrees below and above the horizon, laid
# as SKY_ROWS rows; how far the photograph is turned, putting its lodge
# behind the screen and its moon behind you.
BAND = (-2.0, 19.0)
SKY_ROWS = 2
SKY_SIZE = (4096, 1024)
PHOTO_TURN = 72.0
# A village past the trees: its lights' turns clockwise from the screen and
# heights above the horizon, degrees, and how bright they are.
VILLAGE = [(274.0, 1.7, 0.5), (275.4, 1.3, 0.8), (276.1, 2.1, 0.35), (277.8, 1.5, 0.6),
           (278.5, 1.1, 0.4), (280.2, 1.9, 0.9), (281.1, 1.4, 0.3), (283.6, 1.6, 0.5),
           (118.0, 1.2, 0.5), (119.4, 1.6, 0.7), (120.1, 1.0, 0.35), (122.3, 1.4, 0.6),
           (226.0, 1.3, 0.4), (227.7, 1.7, 0.6)]


def sky_uv(turn, height, row):
    """Where the sky `turn` degrees clockwise from the screen, `height` of
    the way up the band, lies in its texture, in `row`."""
    each = 360.0 / SKY_ROWS
    u = (turn - row * each + ROW_MARGIN) / (each + 2 * ROW_MARGIN)
    return u, 1.0 - (row + 0.03 + 0.94 * (1.0 - height)) / SKY_ROWS


def sky_mesh(mat, c):
    """The sky's dome round your eyes: upright as high as the trees, then
    closing overhead, where its texture is clear."""
    around = 96
    low, high = (TREES * math.tan(math.radians(a)) for a in BAND)
    bm = bmesh.new()
    layer = bm.loops.layers.uv.new("UVMap")

    def ring(r, z):
        return [bm.verts.new((EYE.x + r * math.sin(math.tau * k / around),
                              EYE.y + r * math.cos(math.tau * k / around), EYE.z + z))
                for k in range(around)]

    rings = [ring(TREES, low), ring(TREES, high)]
    far = math.hypot(TREES, high)
    for a in (28, 40, 53, 67, 80):
        rings.append(ring(far * math.cos(math.radians(a)), far * math.sin(math.radians(a))))
    top = bm.verts.new((EYE.x, EYE.y, EYE.z + far))
    for i in range(len(rings) - 1):
        for k in range(around):
            row = k * SKY_ROWS // around
            face = bm.faces.new((rings[i][k], rings[i][(k + 1) % around], rings[i + 1][(k + 1) % around],
                                 rings[i + 1][k]))
            for loop, (step, up) in zip(face.loops, ((k, i), (k + 1, i), (k + 1, i + 1), (k, i + 1))):
                loop[layer].uv = sky_uv(360.0 * step / around, 1.0 if up else 0.0, row)
    for k in range(around):
        face = bm.faces.new((rings[-1][k], rings[-1][(k + 1) % around], top))
        for loop in face.loops:
            loop[layer].uv = sky_uv(90.0, 1.0, 0)
    return mc.to_object("Sky dome", bm, [mat], c)


def paint_trees(path):
    """Writes the sky's texture from the photograph: red, how much of the sky
    shows past the trees; green, a village's lights among them."""
    photo = bpy.data.images.load(str(den.MODELS / "art" / "moonlit_golf.jpg"))
    w, h = photo.size
    flat = np.empty(w * h * 4, np.float32)
    photo.pixels.foreach_get(flat)
    rgb = flat.reshape(h, w, 4)[::-1, :, :3]
    bpy.data.images.remove(photo)
    width, height = SKY_SIZE
    each = 360.0 / SKY_ROWS
    line = height // SKY_ROWS

    def sample(turns, ups):
        """The photograph `turns` clockwise from the screen, `ups` above the
        horizon, degrees, smoothed between its pixels."""
        x = ((0.5 - (90.0 - turns + PHOTO_TURN) / 360.0) % 1.0) * w - 0.5
        y = np.clip((90.0 - ups) / 180.0 * h - 0.5, 0, h - 2)
        x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
        fx, fy = (x - x0)[..., None], (y - y0)[..., None]
        at = lambda dy, dx: rgb[y0 + dy, (x0 + dx) % w]
        return ((at(0, 0) * (1 - fx) + at(0, 1) * fx) * (1 - fy)
                + (at(1, 0) * (1 - fx) + at(1, 1) * fx) * fy)

    step = lambda a, b, v: (lambda t: t * t * (3 - 2 * t))(np.clip((v - a) / (b - a), 0, 1))
    low, high = (math.tan(math.radians(a)) for a in BAND)
    sheet = np.zeros((height, width, 3), np.float32)
    for row in range(SKY_ROWS):
        turns = row * each - ROW_MARGIN + (np.arange(width) + 0.5) / width * (each + 2 * ROW_MARGIN)
        up = np.clip(1.0 - ((np.arange(line) + 0.5) / line - 0.03) / 0.94, 0.0, 1.0)
        ups = np.degrees(np.arctan(low + (high - low) * up))
        seen = sample(np.broadcast_to(turns, (line, width)), np.broadcast_to(ups[:, None], (line, width)))
        light = seen @ np.array((0.3, 0.6, 0.1), np.float32)
        # The open sky above each column, evened out along the horizon.
        clear = np.median(sample(np.broadcast_to(turns, (24, width)),
                                 np.broadcast_to(np.linspace(20, 27, 24)[:, None], (24, width)))
                          @ np.array((0.3, 0.6, 0.1), np.float32), axis=0)
        ratio = light / np.convolve(np.pad(clear, 200, "wrap"), np.ones(401) / 401, "valid")
        blue = seen[..., 2] / np.maximum(seen[..., :2].max(-1), 1e-3)
        # Bright and not green: the haze over the hills is pink.
        sky = step(0.66, 0.86, ratio) * step(0.68, 0.86, blue)
        # The moon's glow is sky too.
        sky[(ups > 8.5)[:, None] & (np.abs((turns + 180.0) % 360.0 - 180.0) < 9.0)[None]] = 1.0
        # Not the points of it between leaves, which would look like stars in
        # the trees: only what is left of it three pixels wide, and joins the
        # open sky.
        around = lambda v, pick: pick([np.roll(v, (i, j), (0, 1)) for i in (-1, 0, 1)
                                       for j in (-1, 0, 1)], axis=0)
        sky = np.minimum(sky, around(around(sky, np.min), np.max))
        open_sky, joined = sky > 0.5, np.zeros(sky.shape, bool)
        joined[ups > 17.0] = True
        while True:
            more = joined | (open_sky & around(joined, np.max))
            if (more == joined).all():
                break
            joined = more
        sky = np.where(around(joined, np.max), sky, 0.0)
        # Nor masts and twigs a pixel wide, which would sparkle.
        sky = np.maximum(sky, around(around(sky, np.max), np.min))
        # Nor the water tower, a ball on the skyline: treetops instead.
        off = turns - 270.3
        crowns = (5.35 + 0.30 * np.sin(off * 2.9) + 0.16 * np.sin(off * 8.3 + 1.0) + 0.07 * np.sin(off * 23.0)
                  + 0.5 * (off / 1.3) ** 2)
        tower = (np.abs(off) < 1.5)[None] & (ups[:, None] > crowns[None])
        sky = np.where(tower | (up[:, None] > 0.985), 1.0, sky)
        # Trees keep a trace of their leaves; under them it is dark.
        leaves = 0.05 + 0.10 * np.clip(light / 0.5, 0, 1)
        sheet[row * line:(row + 1) * line, :, 0] = sky + (1 - sky) * leaves
        # A few windows and lamps of a village, each a soft point.
        for at, above, bright in VILLAGE:
            dx = (turns - at) * math.cos(math.radians(above)) / 0.055
            dy = (ups - above) / 0.055
            sheet[row * line:(row + 1) * line, :, 1] += (
                bright * np.exp(-0.5 * np.minimum(dy[:, None] ** 2 + dx[None] ** 2, 60.0))
                * (1 - sky)).astype(np.float32)
    shown = np.where(sheet <= 0.0031308, 12.92 * sheet, 1.055 * np.maximum(sheet, 1e-9) ** (1 / 2.4) - 0.055)
    rows = (np.clip(shown, 0, 1) * 255 + 0.5).astype(np.uint8)
    # Each row told from the one above, which these flat areas shrink to
    # almost nothing.
    above = np.vstack([np.zeros((1, width, 3), np.uint8), rows[:-1]])
    lines = b"".join(b"\2" + r.tobytes() for r in (rows - above))

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data)))

    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(lines, 9)) + chunk(b"IEND", b""))
    print("Wrote", path.name, flush=True)


# --------------------------------------------------------------------- scene

class Park:
    """Everything in it, in the collections the export bakes."""

    def __init__(self, mats, c):
        self.mats, self.c = mats, c
        cloths = draped([(3.1, 2.6, 0.20, 1.25), (2.1, 1.7, 0.22, 1.9), (2.3, 1.6, 0.25, 1.6),
                         (1.9, 1.9, 0.22, 2.1), (2.4, 1.9, 0.20, 1.7), (2.0, 1.8, 0.23, 1.8)])
        self.yours = your_picnic(mats, cloths[0], c)
        self.kinds = other_picnics(mats, cloths[1:], c)
        self.screen = inflatable(mats, c)
        self.van = Van(mats, c)
        self.van.stand(*VAN)
        grow_grass(mats, c)
        self.ground = ground_mesh(mats["Meadow"], c)
        # Past the painted ground's nearest ring, under your blanket.
        self.under = den.plane("Under", [(-2, -2, -0.002), (2, -2, -0.002), (2, 2, -0.002), (-2, 2, -0.002)],
                               mats["Meadow"], c)
        for lamp in self.yours.lamps:
            den.point_light("Your lantern", self.yours.at @ lamp, 7.0, 0.03, WARM)
        for kind, x, y, yaw in SPOTS:
            at = Matrix.Translation((x, y, 0.0)) @ Matrix.Rotation(math.radians(yaw), 4, "Z")
            for lamp in self.kinds[kind].lamps:
                den.point_light("Lantern", at @ lamp, 6.0, 0.03, WARM)
        self.power = {o: o.data.energy for o in den.LIGHTS}

    def light(self, *names):
        """Lights the lamps called `names` and puts out the rest, their
        flames with them."""
        for o, power in self.power.items():
            o.data.energy = power if o.name.split(".")[0] in names else 0.0
        for name, strength in (("Flame", FLAME), ("Jar", JAR)):
            glow = next(n for n in self.mats[name].node_tree.nodes if n.type == "BSDF_PRINCIPLED")
            glow.inputs["Emission Strength"].default_value = strength if "Your lantern" in names else 0.0


def night(scene):
    """The faint light of the sky, from all round."""
    world = bpy.data.worlds.new("Night")
    scene.world = world
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs["Color"].default_value = (0.066, 0.082, 0.110, 1.0)
    back.inputs["Strength"].default_value = 2.0


def settings(scene):
    scene.render.engine = "CYCLES"
    mc.use_gpu(scene)
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.6
    night(scene)


def merged(parts, name, at=None):
    """`parts` as one object, turned and moved by `at`."""
    obj = mc.join(parts, name) if len(parts) > 1 else parts[0]
    if at is not None:
        obj.matrix_world = at
    return obj


def bake_all(name, size, jobs, samples, path, margin):
    """make_cinema's `baked` for `jobs` of an object, what is painted onto it
    from what stands about it (or None) and how far before and behind it to
    look for that. A sheet painted that way isn't there for the others."""
    passes = []
    for kind, n in (("COMBINED", samples), ("DIFFUSE", 16), ("NORMAL", 16)):
        image = bpy.data.images.new(f"{name} {kind.lower()}", size, size, alpha=False, float_buffer=True)
        for obj, source, reach in jobs:
            if source:
                obj.hide_render = False
            mc.bake(obj, image, kind, n, (source,) if source else (), reach or (0.03, 0.08), margin)
            if source:
                obj.hide_render = True
        passes.append(image)
    mc.denoise(*passes, path, 95)


def export(park, out, samples):
    scene = bpy.context.scene
    settings(scene)
    mc.origin = lambda: EYE.copy()
    mc.GLOW, mc.OUT, mc.WHITE, mc.BENDS = {"Sky"}, set(), set(), set()
    mc.DETAIL = {name: (mc.WOVEN, 0.22, 0.12) for name in WOOLS}
    mc.DETAIL["Meadow"] = (mc.CARPET, 0.18, 0.35)

    def laid_out(parts, sides=None):
        """Gives `parts` their places in a texture, each as large as its
        entry of `sides`, or its own size."""
        for k, o in enumerate(parts):
            if sides:
                o["side"] = sides[k]
            den.uv_layers(o, ("UVMap", "Atlas"))
        den.atlas_uvs(parts)

    def ready(obj):
        obj.data.uv_layers.active = obj.data.uv_layers["Atlas"]
        obj.data.uv_layers["UVMap"].active_render = True
        return obj

    def gone(texture, objs):
        """Each of `objs`' shares of lantern light, from the textures
        `texture` baked with and without them."""
        unlit = out / f"{texture}-dark.jpg"
        lit, dark = mc.light_shown(mc.picture(out / f"{texture}.jpg")), mc.light_shown(mc.picture(unlit))
        unlit.unlink()
        return [mc.lamp_share(o, lit, dark) for o in objs]

    laid_out(park.yours.parts)
    yours = ready(merged(park.yours.parts, "Your picnic", park.yours.at))
    # Everything else shares a texture, larger the larger it looks from where
    # you may sit: its size over its distance. Lettering has room to spare.
    span = lambda o: math.sqrt(den.surface_area(o))
    sheets = [sheet for sheet, _ in park.van.sheets]
    shared = [park.screen, *sheets, *park.van.plain]
    sides = [span(park.screen) / START * 0.4, *(o["wide"] / 26.0 * 1.5 for o in sheets),
             *(span(o) / 26.0 for o in park.van.plain)]
    for kind in park.kinds:
        shared += kind.parts
        sides += [span(o) / 5.5 for o in kind.parts]
    laid_out(shared, sides)
    screen = ready(park.screen)
    van = ready(merged(park.van.plain, "Van"))
    rich = merged(park.van.rich, "Van in full")
    sheets = [ready(o) for o in sheets]
    # Each kind of picnic is baked where it lies nearest to where you start;
    # elsewhere its copies stand in for it.
    kinds = []
    for k, kind in enumerate(park.kinds):
        spots = sorted((s for s in SPOTS if s[0] == k), key=lambda s: math.hypot(s[1], s[2]))
        at = [Matrix.Translation((x, y, 0.0)) @ Matrix.Rotation(math.radians(yaw), 4, "Z")
              for _, x, y, yaw in spots]
        obj = ready(merged(kind.parts, f"Picnic {k}", at[0]))
        for m in at[1:]:
            copy = bpy.data.objects.new(obj.name, obj.data)
            park.c.objects.link(copy)
            copy.matrix_world = m
        kinds.append((obj, [(x, y, 0.0, math.radians(yaw)) for _, x, y, yaw in spots]))
    bpy.context.view_layer.update()
    sky = sky_mesh(park.mats["Sky"], park.c)
    sky.hide_render = True
    paint_trees(out / "sky.png")
    # The ground and your picnic, which go with you: nothing else is there.
    others = [o for o in park.c.objects if o.type == "MESH" and not o.hide_render
              and o not in (park.ground, park.under, yours) and not o.name.startswith("Tuft")]
    for o in others:
        o.hide_render = True
    yours.visible_camera = False
    park.light("Your lantern")
    grass = paint_ground(out, samples)
    save_picture(grass, out / "cinema-hall.jpg")
    park.light()
    grass_gone = mc.lamp_share(park.ground, mc.light_shown(grass), mc.light_shown(paint_ground(out, 32)))
    yours.visible_camera = True
    for o in list(park.c.objects):
        if o.name.startswith("Tuft"):
            bpy.data.objects.remove(o, do_unlink=True)
    mc.baked("Near dark", mc.SHARE, [(yours, ())], 64, out / "near-dark.jpg", 95, margin=6)
    park.light("Your lantern")
    mc.baked("Near", 4096, [(yours, ())], samples, out / "near.jpg", 95, margin=24)
    (yours_gone,) = gone("near", [yours])
    # The picnics are baked as one, a copy standing in for them.
    for o in others:
        o.hide_render = False
    several = []
    for o, _ in kinds:
        copy = bpy.data.objects.new(o.name, o.data.copy())
        park.c.objects.link(copy)
        copy.data.transform(o.matrix_world)
        several.append(copy)
        o.hide_render = True
    several = ready(mc.join(several, "Several"))
    jobs = [(several, None, None), (screen, None, None), (van, None, None),
            *((sheet, rich, reach) for sheet, (_, reach) in zip(sheets, park.van.sheets))]
    park.light("Van light")
    bake_all("Props dark", mc.SHARE, jobs, 64, out / "props-dark.jpg", 4)
    park.light("Van light", "Your lantern", "Lantern")
    bake_all("Props", 4096, jobs, samples, out / "props.jpg", 12)
    far = [mc.decimated(o, f"{o.name} far", 0.3, park.c) for o, _ in kinds]
    shares = gone("props", [*(o for o, _ in kinds), *far])
    bpy.data.objects.remove(rich, do_unlink=True)
    # One mesh: the sheets cover what is behind them.
    van = ready(mc.join([van, *sheets], "Van"))
    # Yours first: those the player moves with you.
    records = [
        mc.mesh_record(park.ground, 0, 0, 0.0, 1e9, [tuple(EYE)], True, grass_gone),
        mc.mesh_record(yours, 2, 0, 0.0, 1e9, [tuple(EYE)], True, yours_gone),
        mc.mesh_record(screen, 1, 0, 0.0, 1e9, [tuple(EYE)], True),
        mc.mesh_record(van, 1, 1, 0.0, 1e9, [tuple(EYE)], True),
    ]
    for k, (obj, places) in enumerate(kinds):
        records.append(mc.mesh_record(obj, 1, 1, 0.0, NEAR_PICNIC, places, False, shares[k]))
        records.append(mc.mesh_record(far[k], 1, 1, NEAR_PICNIC, 1e9, places, False, shares[len(kinds) + k]))
    records.append(mc.mesh_record(sky, 3, 0, 0.0, 1e9, [tuple(EYE)], True))
    mc.detail_texture(out / "detail.png")
    (out / "cinema.bin").write_bytes(
        b"FPXC" + struct.pack("<III", 4, len(records), 4) + b"".join(records))
    width, bottom, _ = SCREEN
    (out / "params.json").write_text(json.dumps({
        "screen_width": width, "screen_height": width * 9 / 16,
        "screen_center": list(mc.to_player(Vector((0.0, SCREEN_Y, bottom + width * 9 / 32)))),
        "max_curvature": 0.0, "seats": [list(mc.to_player(EYE))],
        "distances": {"nearest": NEAREST, "farthest": FARTHEST}, "yours": [0, 1],
        "sky": len(records) - 1,
        # As the aurora: it is night already, and black round the stars
        # would look like a hole in the ground.
        "dimmed": 0.2,
        # Nothing comes nearer your eyes, sitting there.
        "near": 0.2,
    }, indent=2) + "\n")
    print("Exported to", out, flush=True)


# Copies of a picnic nearer than this are drawn whole.
NEAR_PICNIC = 13.0


def preview(park, out, samples):
    scene = bpy.context.scene
    settings(scene)
    for o in park.yours.parts:
        o.matrix_world = park.yours.at
    for k, kind in enumerate(park.kinds):
        spots = [s for s in SPOTS if s[0] == k]
        for o in kind.parts:
            for _, x, y, yaw in spots:
                copy = bpy.data.objects.new(o.name, o.data)
                park.c.objects.link(copy)
                copy.matrix_world = (Matrix.Translation((x, y, 0.0))
                                     @ Matrix.Rotation(math.radians(yaw), 4, "Z"))
            o.hide_render = True
    park.light("Your lantern", "Lantern", "Van light")
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    # The sky is the player's to draw.
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = 1600, 1000
    camera = mc.link(bpy.data.objects.new("Eye", bpy.data.cameras.new("Eye")))
    camera.data.lens_unit = "FOV"
    camera.data.angle = math.radians(95)
    camera.data.clip_start = 0.03
    camera.data.clip_end = 1000.0
    scene.camera = camera
    for name, look in (("seat", (0.0, 1.0, 0.09)), ("down", (0.05, 1.0, -0.85)),
                       ("left", (-1.0, 0.25, 0.08)), ("behind", (0.5, -1.0, 0.08))):
        camera.location = EYE
        camera.rotation_euler = Vector(look).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(out / f"park-{name}.png")
        bpy.ops.render.render(write_still=True)
        print("Rendered", scene.render.filepath, flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--preview", action="store_true")
    parser.add_argument("--export", action="store_true",
                        help="bake and write the player's room files into DIR")
    parser.add_argument("--samples", type=int, default=None,
                        help="path tracing samples: 64 for previews, 256 for baking")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    den.MODELS = args.models.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    c = bpy.data.collections.new("Park")
    bpy.context.scene.collection.children.link(c)
    park = Park(build_materials(), c)
    if args.preview:
        preview(park, out, args.samples or 64)
    if args.export:
        export(park, out, args.samples or 256)


if __name__ == "__main__":
    main()
