"""Drop-in cradle for a folded iPhone Duo, Tesla Model Y Juniper wireless pad.

Run inside Blender. 1 unit = 1 mm. X across the slot, Y from the front (ledge)
edge toward the far end, Z up. Prints flat face down as modelled.
"""
import math
import bpy
import bmesh
from mathutils import Vector

# ---------------- top-level parameters ----------------
SHIFT = 20.0     # moves the phone away from the ledge
SLOT_W = 108.0   # outer frame width

OUT_DIR = "/home/ntmb/Documents/3D/duo-cad-benchmark/runs/claude-blender-p3-complex"

PHONE_W, PHONE_L, PHONE_T, PHONE_R = 84.10, 117.80, 11.30, 11.5
CLEAR = 0.5
COIL_FROM_BOTTOM = 56.5
FLOOR = 2.0
FRAME_R = 8.0
WALL_T = 1.6
WALL_H, LOW_H = 6.0, 3.0           # heights above the floor top
SIDE_BTN_FROM_TOP, SIDE_LOW_LEN = 43.0, 14.0
VOL_FROM_LEFT, VOL_GAP = (44.0 + 58.0) / 2, 16.0
NOTCH_W = 14.0
HOLE_D = 64.0
VENT_W, VENT_L = 4.0, 20.0
VENT_COLS, VENT_ROWS = 3, 5        # 15 slots, long axis across the slot
VENT_COL_PITCH, VENT_WEB = 24.0, 1.6
HOLE_GAP = 3.1
R_IN, R_TOP = 1.0, 0.8

# ---------------- derived ----------------
FRAME_L = SHIFT + PHONE_L + 1 + 4
A = PHONE_W / 2 + CLEAR            # pocket half width
Y0 = SHIFT                         # pocket front face
Y1 = SHIFT + PHONE_L + 2 * CLEAR   # pocket far face
PR = PHONE_R + CLEAR
COIL_Y = SHIFT + COIL_FROM_BOTTOM  # phone resting against the pocket front


def new_object(name, verts, faces):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-4)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def loft(name, rings):
    """Closed solid from equal-length rings, capped at both ends."""
    n = len(rings[0])
    verts = [v for ring in rings for v in ring]
    faces = [list(range(n))[::-1],
             [(len(rings) - 1) * n + i for i in range(n)]]
    for k in range(len(rings) - 1):
        for i in range(n):
            j = (i + 1) % n
            faces.append([k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i])
    return new_object(name, verts, faces)


def rounded_rect(x0, y0, x1, y1, r, z, seg=24):
    pts = []
    for cx, cy, a0 in ((x1 - r, y0 + r, -90), (x1 - r, y1 - r, 0),
                       (x0 + r, y1 - r, 90), (x0 + r, y0 + r, 180)):
        for i in range(seg + 1):
            a = math.radians(a0 + 90 * i / seg)
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a), z))
    return pts


# ---------------- pocket outline, by arc length ----------------
def line(p, q):
    p, q = Vector(p), Vector(q)
    d = (q - p).normalized()
    n = Vector((d.y, -d.x))        # outward for a CCW path
    return ((q - p).length, lambda t: (p + d * t, n), False)


def arc(cx, cy, a0):
    def f(t):
        a = math.radians(a0) + t / PR
        n = Vector((math.cos(a), math.sin(a)))
        return Vector((cx, cy)) + n * PR, n
    return (PR * math.pi / 2, f, True)


PATH = [
    line((0, Y0), (A - PR, Y0)), arc(A - PR, Y0 + PR, -90),
    line((A, Y0 + PR), (A, Y1 - PR)), arc(A - PR, Y1 - PR, 0),
    line((A - PR, Y1), (-A + PR, Y1)), arc(-A + PR, Y1 - PR, 90),
    line((-A, Y1 - PR), (-A, Y0 + PR)), arc(-A + PR, Y0 + PR, 180),
    line((-A + PR, Y0), (0, Y0)),
]
STARTS = [0.0]
for seg_ in PATH:
    STARTS.append(STARTS[-1] + seg_[0])


def at(s):
    for i, (length, f, _) in enumerate(PATH):
        if s <= STARTS[i + 1] + 1e-9:
            return f(s - STARTS[i])
    raise ValueError(s)


def wall_segment(name, s0, s1, height, round0=False, round1=False):
    """Sweep the wall section from s0 to s1. A rounded end gets R_IN on its
    pocket-side vertical corner. The top outside edge is always R_TOP."""
    ss = {s0, s1}
    for i, (length, _, curved) in enumerate(PATH):
        for k in range((48 if curved else 1) + 1):
            s = STARTS[i] + length * k / (48 if curved else 1)
            if s0 < s < s1:
                ss.add(s)
    for k in range(13):
        d = R_IN * (1 - math.cos(math.radians(90 * k / 12)))
        if round0:
            ss.add(s0 + d)
        if round1:
            ss.add(s1 - d)
    top = FLOOR + height
    zc, uc = top - R_TOP, WALL_T - R_TOP

    def arc_z(u):
        return zc + math.sqrt(max(R_TOP ** 2 - (u - uc) ** 2, 0)) if u > uc else top

    rings = []
    for s in sorted(ss):
        ui = 0.0
        for flag, d in ((round0, s - s0), (round1, s1 - s)):
            if flag and d < R_IN:
                ui = max(ui, R_IN - math.sqrt(max(R_IN ** 2 - (R_IN - d) ** 2, 0)))
        prof = [(ui, FLOOR - 0.5), (WALL_T, FLOOR - 0.5)]
        for k in range(13):
            a = math.radians(90 * k / 12)
            u, z = uc + R_TOP * math.cos(a), zc + R_TOP * math.sin(a)
            if u < ui:
                u, z = ui, arc_z(ui)
            prof.append((u, z))
        prof.append((ui, arc_z(ui)))
        p, n = at(s)
        rings.append([(p.x + n.x * u, p.y + n.y * u, z) for u, z in prof])
    return loft(name, rings)


def boolean(target, tool, op):
    mod = target.modifiers.new("b", "BOOLEAN")
    mod.operation, mod.object, mod.solver = op, tool, "MANIFOLD"
    bpy.context.view_layer.objects.active = target
    bpy.ops.object.modifier_apply(modifier=mod.name)
    bpy.data.objects.remove(tool, do_unlink=True)


# ---------------- build ----------------
for name in [o.name for o in bpy.data.objects if o.name.startswith(("cradle", "wall", "tool"))]:
    bpy.data.objects.remove(bpy.data.objects[name], do_unlink=True)

# floor plate with rounded top outside edge
rings = [rounded_rect(-SLOT_W / 2, 0, SLOT_W / 2, FRAME_L, FRAME_R, 0)]
for k in range(13):
    a = math.radians(90 * k / 12)
    i = R_TOP * (1 - math.cos(a))
    rings.append(rounded_rect(-SLOT_W / 2 + i, i, SLOT_W / 2 - i, FRAME_L - i,
                              FRAME_R - i, FLOOR - R_TOP + R_TOP * math.sin(a)))
cradle = loft("cradle", rings)

# coil hole (polygon circumscribes the 64 circle)
N = 256
hr = HOLE_D / 2 / math.cos(math.pi / N)
circle = [(hr * math.cos(2 * math.pi * i / N), COIL_Y + hr * math.sin(2 * math.pi * i / N))
          for i in range(N)]
boolean(cradle, loft("tool_hole", [[(x, y, z) for x, y in circle] for z in (-1, FLOOR + 1)]),
        "DIFFERENCE")

# vents, between the coil hole and the far wall
row0 = COIL_Y + HOLE_D / 2 + HOLE_GAP
for c in range(VENT_COLS):
    for r in range(VENT_ROWS):
        x = (c - (VENT_COLS - 1) / 2) * VENT_COL_PITCH
        y = row0 + r * (VENT_W + VENT_WEB)
        rings = [rounded_rect(x - VENT_L / 2, y, x + VENT_L / 2, y + VENT_W,
                              VENT_W / 2 - 1e-5, z) for z in (-1, FLOOR + 1)]
        boolean(cradle, loft("tool_vent", rings), "DIFFERENCE")

# walls
side0 = STARTS[2] - (Y0 + PR)                      # s = side0 + y on the right side
top0 = STARTS[4] + (A - PR)                        # s = top0 - x on the far end
btn_y = SHIFT + PHONE_L - SIDE_BTN_FROM_TOP
vol_x = -PHONE_W / 2 + VOL_FROM_LEFT
low0 = side0 + btn_y - SIDE_LOW_LEN / 2
low1 = side0 + btn_y + SIDE_LOW_LEN / 2
corner_r, corner_l = STARTS[3], STARTS[6]          # where the far corners meet the sides
gap0, gap1 = top0 - (vol_x + VOL_GAP / 2), top0 - (vol_x - VOL_GAP / 2)
OVL = 1.5                                          # low pieces run under tall ones
walls = [
    wall_segment("wall_a", NOTCH_W / 2, low0, WALL_H, round0=True, round1=True),
    wall_segment("wall_low", low0 - OVL, low1 + OVL, LOW_H),
    wall_segment("wall_c", low1, corner_r, WALL_H, round0=True, round1=True),
    wall_segment("wall_d", corner_r - OVL, gap0, LOW_H, round1=True),
    wall_segment("wall_e", gap1, corner_l + OVL, LOW_H, round0=True),
    wall_segment("wall_f", corner_l, STARTS[-1] - NOTCH_W / 2, WALL_H, round0=True, round1=True),
]
for w in walls:
    boolean(cradle, w, "UNION")

# clean up boolean slivers
bm = bmesh.new()
bm.from_mesh(cradle.data)
bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-4)
bmesh.ops.triangulate(bm, faces=bm.faces)
bm.to_mesh(cradle.data)
bm.free()

bpy.ops.object.select_all(action="DESELECT")
cradle.select_set(True)
bpy.context.view_layer.objects.active = cradle
bpy.ops.wm.stl_export(filepath=OUT_DIR + "/part.stl", export_selected_objects=True,
                      global_scale=1.0, ascii_format=False)
