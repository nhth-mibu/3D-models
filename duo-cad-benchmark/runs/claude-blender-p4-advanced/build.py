"""Adjustable spacer kit (base rail + sliding stop). Run inside Blender; units are mm."""
import bpy, bmesh, math, os
from mathutils import Vector, Matrix

# ---------------- top-level parameters (mm) ----------------
SHIFT = 20.0      # stop back face from the rail front edge (places the slider in the assembly)
SLOT_W = 108.0    # car slot width
OUT = "/home/ntmb/Documents/3D/duo-cad-benchmark/runs/claude-blender-p4-advanced"

SHIFT_MIN, SHIFT_MAX, PITCH = 12.0, 30.0, 2.0
CLR = 0.25        # dovetail clearance, normal to each mating face
RAIL_W, RAIL_D, RAIL_H = SLOT_W - 2.0, 40.0, 4.0
CH_W, CH_D = 60.0, 2.4
FLOOR = RAIL_H - CH_D
COT = 1 / math.tan(math.radians(60))
SIN = math.sin(math.radians(60))
NOTCH_R = 0.8
SL_L, WALL_T, WALL_W, WALL_H = 20.0, 3.0, 70.0, 10.0
ZB = FLOOR + CLR
WALL_Z0 = RAIL_H + CLR
SLOT_CW, SLOT_CH = 14.0, 6.0
PHONE_T, COIL_FROM_BOTTOM, COIL_R = 11.3, 56.5, 32.0
T_W, T_T, T_L, T_GAP = 10.0, 1.2, 10.0, 0.6          # detent tongue
BUMP_R, BUMP_P, BUMP_S = 0.7, 0.9, WALL_T            # bump sits under the stop face
TEXT_X = RAIL_W / 2 - 6.5                            # outside stop wall and phone

# ---------------- own scene (other scenes are left alone) ----------------
old = bpy.data.scenes.get("DuoSpacer")
if old:
    for o in list(old.collection.objects):
        bpy.data.objects.remove(o, do_unlink=True)
sc = old or bpy.data.scenes.new("DuoSpacer")
bpy.context.window.scene = sc
sc.unit_settings.system = 'METRIC'
sc.unit_settings.scale_length = 0.001
sc.unit_settings.length_unit = 'MILLIMETERS'
col = sc.collection


def mk(name, verts, faces):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    col.objects.link(o)
    return o


def prism(name, pts, axis, a, b):
    """Extrude a 2D outline: axis 'x' takes (y,z), 'y' takes (x,z), 'z' takes (x,y)."""
    f = {'x': lambda p, t: (t, p[0], p[1]), 'y': lambda p, t: (p[0], t, p[1]),
         'z': lambda p, t: (p[0], p[1], t)}[axis]
    n = len(pts)
    v = [f(p, a) for p in pts] + [f(p, b) for p in pts]
    faces = [list(range(n)), list(range(n, 2 * n))]
    faces += [[i, (i + 1) % n, (i + 1) % n + n, i + n] for i in range(n)]
    return mk(name, v, faces)


def box(name, x0, x1, y0, y1, z0, z1):
    return prism(name, [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 'z', z0, z1)


def boolean(o, tool, op):
    m = o.modifiers.new("b", 'BOOLEAN')
    m.operation, m.object, m.solver = op, tool, 'EXACT'
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(tool, do_unlink=True)


def arc(cx, cy, r, a0, a1, n=24):
    ang = [math.radians(a0 + (a1 - a0) * i / n) for i in range(n + 1)]
    return [(cx + r * math.cos(a), cy + r * math.sin(a)) for a in ang]


# ---------------- Part A: base rail ----------------
hw = RAIL_W / 2
outline = (arc(hw - 4, 4, 4, -90, 0) + arc(hw - 12, RAIL_D - 12, 12, 0, 90, 36)
           + arc(-hw + 12, RAIL_D - 12, 12, 90, 180, 36) + arc(-hw + 4, 4, 4, 180, 270))
A = prism("part_a", outline, 'z', 0, RAIL_H)
# coil keep-out relief in the back edge (worst case = SHIFT_MIN)
boolean(A, prism("relief", arc(0, SHIFT_MIN + COIL_FROM_BOTTOM, COIL_R, 0, 360, 256)[:-1],
                 'z', -1, RAIL_H + 1), 'DIFFERENCE')


def cw(z):
    return CH_W / 2 - (z - FLOOR) * COT


boolean(A, prism("channel", [(-cw(FLOOR), FLOOR), (cw(FLOOR), FLOOR),
                             (cw(RAIL_H + 1), RAIL_H + 1), (-cw(RAIL_H + 1), RAIL_H + 1)],
                 'y', -1, RAIL_D + 1), 'DIFFERENCE')
for i in range(int(round((SHIFT_MAX - SHIFT_MIN) / PITCH)) + 1):
    p = SHIFT_MIN + i * PITCH
    prof = [(p - NOTCH_R, FLOOR + 0.01)] + arc(p, FLOOR, NOTCH_R, 180, 360) + [(p + NOTCH_R, FLOOR + 0.01)]
    boolean(A, prism("notch", prof, 'x', -CH_W / 2, CH_W / 2), 'DIFFERENCE')
# remove the 0.006 wide ledge each notch leaves under the flank
bm = bmesh.new()
bm.from_mesh(A.data)
for v in bm.verts:
    if abs(v.co.z - (FLOOR + 0.01)) < 1e-4 and abs(abs(v.co.x) - CH_W / 2) < 2e-3:
        v.co.x = math.copysign(cw(FLOOR + 0.01), v.co.x)
bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-4)
bm.to_mesh(A.data)
bm.free()
# embossed numbers, 3 tall, 0.4 raised
for n in (12, 16, 20, 24, 28):
    cu = bpy.data.curves.new("t", 'FONT')
    cu.body, cu.size, cu.align_x, cu.offset = str(n), 4.0, 'CENTER', 0.04
    to = bpy.data.objects.new("t", cu)
    col.objects.link(to)
    me = bpy.data.meshes.new_from_object(to.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(to)
    bpy.data.curves.remove(cu)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    xs, ys = [v.co.x for v in bm.verts], [v.co.y for v in bm.verts]
    s = 3.0 / (max(ys) - min(ys))
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2
    for v in bm.verts:
        v.co = Vector(((v.co.x - cx) * s + TEXT_X, (v.co.y - cy) * s + n, RAIL_H - 0.1))
    r = bmesh.ops.extrude_face_region(bm, geom=bm.faces[:])
    for v in [g for g in r['geom'] if isinstance(g, bmesh.types.BMVert)]:
        v.co.z = RAIL_H + 0.4
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new("num%d" % n, me)
    col.objects.link(o)
    boolean(A, o, 'UNION')


# ---------------- Part B: sliding stop (y is measured from the wall front face) --------
def sw(z):
    return CH_W / 2 - CLR / SIN - (z - FLOOR) * COT


def trap(z0, z1):
    return [(-sw(z0), z0), (sw(z0), z0), (sw(z1), z1), (-sw(z1), z1)]


B = prism("part_b", trap(ZB, RAIL_H), 'y', 0, SL_L)
boolean(B, prism("neck", trap(RAIL_H - 0.1, WALL_Z0 + 0.1), 'y', 0, WALL_T), 'UNION')
boolean(B, box("wall", -WALL_W / 2, WALL_W / 2, 0, WALL_T, WALL_Z0, WALL_Z0 + WALL_H), 'UNION')
zc = RAIL_H + PHONE_T / 2      # USB-C port centre with the phone back at rail height
boolean(B, box("cable", -SLOT_CW / 2, SLOT_CW / 2, -1, WALL_T + 1,
               zc - SLOT_CH / 2, zc + SLOT_CH / 2), 'DIFFERENCE')
# relief above the tongue with a 45 deg run-out, so it self-supports printed on the wall face
zt, half = ZB + T_T, T_W / 2 + T_GAP
boolean(B, prism("over", [(-1, zt), (T_L, zt), (T_L + (WALL_Z0 - zt), WALL_Z0), (-1, WALL_Z0)],
                 'x', -half, half), 'DIFFERENCE')
for sg in (-1, 1):
    a, b = sorted((sg * T_W / 2, sg * half))
    boolean(B, prism("slit", [(a, -1), (b, -1), (b, T_L), ((a + b) / 2, T_L + T_GAP / 2), (a, T_L)],
                     'z', ZB - 1, WALL_Z0), 'DIFFERENCE')
# detent bump: R0.7 nose, 45 deg flanks
k, cz = BUMP_R * math.sqrt(0.5), ZB - (BUMP_P - BUMP_R)
foot = (BUMP_S - k) - (ZB - (cz - k))
boolean(B, prism("bump", [(foot - 0.1, ZB + 0.1)] + arc(BUMP_S, cz, BUMP_R, 225, 315, 16)
                 + [(2 * BUMP_S - foot + 0.1, ZB + 0.1)], 'x', -T_W / 2, T_W / 2), 'UNION')
B.location.y = SHIFT - WALL_T


# ---------------- export (A flat on its base, B on the stop's front face) ----------------
def export(o, name, mat):
    c = o.copy()
    c.data = o.data.copy()
    col.objects.link(c)
    c.location = (0, 0, 0)
    c.data.transform(mat)
    mn = Vector([min(v.co[i] for v in c.data.vertices) for i in range(3)])
    mx = Vector([max(v.co[i] for v in c.data.vertices) for i in range(3)])
    c.data.transform(Matrix.Translation((-(mn.x + mx.x) / 2, -(mn.y + mx.y) / 2, -mn.z)))
    bpy.ops.object.select_all(action='DESELECT')
    c.select_set(True)
    bpy.context.view_layer.objects.active = c
    bpy.ops.wm.stl_export(filepath=os.path.join(OUT, name + ".stl"),
                          export_selected_objects=True, global_scale=1.0, use_scene_unit=False)
    bpy.data.objects.remove(c)


export(A, "part_a", Matrix.Identity(4))
export(B, "part_b", Matrix.Rotation(math.pi / 2, 4, 'X'))

result = {}
for o in (A, B):
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    result[o.name] = {"nonmanifold_edges": sum(not e.is_manifold for e in bm.edges),
                      "volume_mm3": round(bm.calc_volume(signed=True), 1)}
    bm.free()
bpy.data.libraries.write(os.path.join(OUT, "spacer_kit.blend"), {sc}, fake_user=True)
