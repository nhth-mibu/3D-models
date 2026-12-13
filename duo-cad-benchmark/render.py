"""Render every run's exported STL(s) the same way, for the infographic.

blender --background --factory-startup --python render.py
Writes runs/<run>/render.png (or a red 'no model' tile is drawn later if no STL exists).
"""
import glob
import math
import os

import bpy
from mathutils import Vector

B = os.path.dirname(os.path.abspath(__file__))
RUNS = sorted(glob.glob(os.path.join(B, "runs", "*-*-p*")))


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 48
    sc.cycles.use_denoising = True
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "OPTIX"
        prefs.get_devices()
        for d in prefs.devices:
            d.use = True
        sc.cycles.device = "GPU"
    except Exception:
        pass
    sc.render.resolution_x = 800
    sc.render.resolution_y = 600
    sc.render.film_transparent = True
    sc.view_settings.view_transform = "Standard"
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.6
    sc.world = w
    return sc


def material():
    m = bpy.data.materials.new("petg")
    m.use_nodes = True
    p = m.node_tree.nodes["Principled BSDF"]
    p.inputs["Base Color"].default_value = (0.95, 0.42, 0.12, 1)  # orange PETG
    p.inputs["Roughness"].default_value = 0.35
    return m


for run in RUNS:
    stls = sorted(glob.glob(os.path.join(run, "*.stl")))
    out = os.path.join(run, "render.png")
    if not stls:
        continue
    sc = reset()
    mat = material()
    objs = []
    for s in stls:
        bpy.ops.wm.stl_import(filepath=s)
        o = bpy.context.selected_objects[0]
        o.data.materials.clear()
        o.data.materials.append(mat)
        objs.append(o)
    # Lay multi-part kits side by side.
    x = 0.0
    for o in objs:
        bb = [o.matrix_world @ Vector(c) for c in o.bound_box]
        minx = min(v.x for v in bb)
        o.location.x += x - minx
        bpy.context.view_layer.update()
        bb = [o.matrix_world @ Vector(c) for c in o.bound_box]
        x = max(v.x for v in bb) + 10
    bpy.context.view_layer.update()
    pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    ctr = (lo + hi) / 2
    size = max((hi - lo).length, 1e-3)
    # Camera: same 3/4 view for every model, distance scaled to fit.
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.lens = 50
    sc.collection.objects.link(cam)
    d = size * 1.6
    direction = Vector((0.9, -1.25, 1.05)).normalized()
    cam.location = ctr + direction * d
    cam.rotation_euler = (ctr - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam.data.clip_end = d * 10
    sc.camera = cam
    for loc, energy in (((1, -1, 2), 3.0), ((-1.5, -0.5, 1), 1.2)):
        l = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
        l.data.energy = energy
        l.rotation_euler = (ctr - (ctr + Vector(loc))).to_track_quat("-Z", "Y").to_euler()
        sc.collection.objects.link(l)
    sc.render.filepath = out
    bpy.ops.render.render(write_still=True)
    print("RENDERED", out)
