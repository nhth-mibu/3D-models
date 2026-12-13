"""U-shaped ledge spacer for iPhone Duo (folded), Tesla Model Y Juniper pad.

Run inside Blender. Units: 1 Blender unit = 1 mm.
Axes: y=0 is the face on the car ledge, +y goes away from the ledge,
z=0 is the print bed / slot floor, x=0 is the centreline.
"""
from math import asin, atan2, cos, sin, pi, sqrt
import bpy
import bmesh

# ---- top-level parameters (mm) ----
SHIFT = 20.0            # ledge face -> phone bottom end
SLOT_W = 108.0          # car slot width

# phone
PHONE_W, PHONE_L, PHONE_T, PHONE_R = 84.10, 117.80, 11.30, 11.5
CLR = 0.5

# part
BASE_T = 2.4            # nominal base thickness (inside the solid ledge block)
WALL_H = 8.0            # overall height from the bed
CHEEK_T, CHEEK_H, WRAP = 2.4, 6.0, 12.0   # CHEEK_H is from the bed
SLOT_CABLE_W, SLOT_CABLE_H = 14.0, 6.0
FILLET, CHAMFER = 2.0, 0.6

PART_W = SLOT_W - 8.0


def loft(name, rings):
    """Closed solid from equal-length (x, y, z) rings."""
    bm = bmesh.new()
    vr = [[bm.verts.new(p) for p in r] for r in rings]
    n = len(vr[0])
    for a, b in zip(vr, vr[1:]):
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((a[i], a[j], b[j], b[i]))
    bm.faces.new(list(reversed(vr[0])))
    bm.faces.new(vr[-1])
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def arc(cx, cy, r, a0, a1, n):
    return [(cx + r * cos(a0 + (a1 - a0) * i / n),
             cy + r * sin(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]


def wall_ring(z, inset):
    """Rounded rectangle PART_W x SHIFT, R = FILLET, shrunk by inset."""
    r = FILLET - inset
    x = PART_W / 2 - FILLET
    y0, y1 = FILLET, SHIFT - FILLET
    pts = (arc(x, y1, r, 0, pi / 2, 16) + arc(-x, y1, r, pi / 2, pi, 16)
           + arc(-x, y0, r, pi, 1.5 * pi, 16) + arc(x, y0, r, 1.5 * pi, 2 * pi, 16))
    return [(px, py, z) for px, py in pts]


def cheek_ring(z, inset, side):
    """One cheek in plan view: follows the phone corner radius."""
    cx, cy = PHONE_W / 2 - PHONE_R, SHIFT + PHONE_R
    ri = PHONE_R + CLR + inset
    ro = PHONE_R + CLR + CHEEK_T - inset
    y_end = SHIFT + WRAP - inset
    y_start = SHIFT - 0.3                       # buried in the ledge block
    # R2 fillet on the outer end corner, tangent to end face and outer arc
    r0 = PHONE_R + CLR + CHEEK_T
    fy = SHIFT + WRAP - FILLET
    fx = cx + sqrt((r0 - FILLET) ** 2 - (fy - cy) ** 2)
    fr = FILLET - inset
    phi = atan2(fy - cy, fx - cx)
    if inset == 0:
        a_in = 0.0
        corner = (cx + ri, y_end)
        a0 = pi / 2
    else:
        # chamfered ring: inner face runs straight into the fillet arc
        lo, hi = fx, cx + ri + 1
        for _ in range(60):
            x = (lo + hi) / 2
            y = fy + sqrt(max(fr ** 2 - (x - fx) ** 2, 0))
            if (x - cx) ** 2 + (y - cy) ** 2 < ri ** 2:
                lo = x
            else:
                hi = x
        corner = (x, y)
        a_in = asin((y - cy) / ri)
        a0 = atan2(y - fy, x - fx)
    pts = (arc(cx, cy, ri, asin((y_start - cy) / ri), a_in, 48)
           + [corner]
           + arc(fx, fy, fr, a0, phi, 16)
           + arc(cx, cy, ro, phi, asin((y_start - cy) / ro), 48)[1:])
    return [(side * px, py, z) for px, py in pts]


def boolean(target, tool, op):
    m = target.modifiers.new(op, 'BOOLEAN')
    m.operation, m.object, m.solver = op, tool, 'EXACT'
    bpy.context.view_layer.objects.active = target
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.meshes.remove(tool.data)


def build():
    scene = bpy.data.scenes.get("Spacer") or bpy.data.scenes.new("Spacer")
    bpy.context.window.scene = scene
    for ob in list(scene.collection.objects):
        bpy.data.objects.remove(ob)
    scene.unit_settings.system = 'METRIC'
    scene.unit_settings.scale_length = 0.001
    scene.unit_settings.length_unit = 'MILLIMETERS'

    part = loft("part", [wall_ring(0, 0), wall_ring(WALL_H - CHAMFER, 0),
                         wall_ring(WALL_H, CHAMFER)])
    for side in (1, -1):
        cheek = loft("cheek", [cheek_ring(0, 0, side),
                               cheek_ring(CHEEK_H - CHAMFER, 0, side),
                               cheek_ring(CHEEK_H, CHAMFER, side)])
        boolean(part, cheek, 'UNION')

    # cable slot, centred on the port; 45 deg flare gives the top chamfer
    z0 = PHONE_T / 2 - SLOT_CABLE_H / 2
    w = SLOT_CABLE_W / 2
    zc, e = WALL_H - CHAMFER, 1.0
    sect = [(-w, z0), (w, z0), (w, zc), (w + CHAMFER + e, WALL_H + e),
            (-w - CHAMFER - e, WALL_H + e), (-w, zc)]
    cutter = loft("cut", [[(x, y, z) for x, z in sect] for y in (-2, SHIFT + 2)])
    boolean(part, cutter, 'DIFFERENCE')
    return part


part = build()
