# Ledge spacer block for iPhone Duo on the Model Y Juniper wireless pad.
# Run inside Blender. Units: 1 BU = 1 mm. X = width, +Y = away from ledge, Z = up.
import bpy, bmesh, math, os

# --- parameters (mm) ---
SHIFT  = 20.0          # depth: how far the phone moves away from the ledge
SLOT_W = 108.0         # car slot width
SIDE_GAP = 4.0         # gap per side between block and slot
WIDTH  = SLOT_W - 2 * SIDE_GAP   # 100 at SLOT_W = 108
HEIGHT = 8.0
EDGE_R = 2.0           # radius of the vertical edges
ARC_SEG = 24           # segments per 90 degree corner

scene = bpy.data.scenes.get("LedgeSpacer") or bpy.data.scenes.new("LedgeSpacer")
scene.unit_settings.system = 'METRIC'
scene.unit_settings.scale_length = 0.001
scene.unit_settings.length_unit = 'MILLIMETERS'
old = bpy.data.objects.get("part")
if old:
    bpy.data.objects.remove(old, do_unlink=True)

# rounded rectangle, counter-clockwise, ledge face at y = 0
pts = []
for cx, cy, a0 in ((WIDTH/2-EDGE_R, SHIFT-EDGE_R, 0), (-WIDTH/2+EDGE_R, SHIFT-EDGE_R, 90),
                   (-WIDTH/2+EDGE_R, EDGE_R, 180), (WIDTH/2-EDGE_R, EDGE_R, 270)):
    for i in range(ARC_SEG + 1):
        a = math.radians(a0 + 90 * i / ARC_SEG)
        pts.append((cx + EDGE_R * math.cos(a), cy + EDGE_R * math.sin(a)))

bm = bmesh.new()
bot = [bm.verts.new((x, y, 0.0)) for x, y in pts]
top = [bm.verts.new((x, y, HEIGHT)) for x, y in pts]
bm.faces.new(bot[::-1])
bm.faces.new(top)
n = len(pts)
for i in range(n):
    j = (i + 1) % n
    bm.faces.new((bot[i], bot[j], top[j], top[i]))
bm.normal_update()
me = bpy.data.meshes.new("part")
bm.to_mesh(me)
bm.free()
part = bpy.data.objects.new("part", me)
scene.collection.objects.link(part)
