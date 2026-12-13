# 4 - Adjustable stop (tune without reprinting)

Two printed pieces, no screws:

- **Base** (grey, 107 x 42 x 4 mm): a U-frame. The back bar sits against the car's front ledge, and the end wings (SLOT_W - 1 = 107 mm wide) centre it in the slot. Two 4 mm rails run along the outside of the phone. Each rail has 2 mm-pitch teeth on its inner face and an engraved scale on top: 12-28 on the right rail, 14-30 on the left.
- **Stop / slider** (orange, 93.7 x 16 x 8 mm): an 8 mm wall that cups the Duo's bottom end. Its corners follow the phone's R11.5 corners (+0.5 mm clearance), and 4 mm side shoes guide the phone. There is a 13 mm USB-C notch with a 2 mm floor. Teeth on the shoes drop between the rail teeth (0.3 mm flank clearance), which locks the stop at any even setting from 12 to 30 mm.

Nothing sits under the phone: the stop sits behind its bottom edge, and the rails and shoes run beside it. The pad is clear of material from the bottom edge of the phone onward. The coil keep-out circle (64 mm) clears every part (see check.png).

## Files
- `adjustable-stop.sculta`: parametric source. SHIFT, SLOT_W, D_MIN/D_MAX, clearances, heights and the base corner radii (RB = 12 at the ledge end, RE = 4 at the arm ends) are at the top. `PRINT = 0` gives the assembled view.
- `adjustable-stop.3mf` / `.stl`: both pieces flat on the bed in print orientation. `base.stl` and `slider.stl` are the pieces on their own.
- `preview-quad.png` is the print layout, `assembled-iso.png` shows the set at 20 mm, and `check.png` shows the set with a ghost Duo and the coil keep-out disc.

## Print
PETG (or ASA). 0.4 nozzle, 0.2 mm layers, 3 walls, 20-30 % infill, no supports, both pieces flat as exported. Weight is about 10 g in total (base 4.7 g, stop 5.2 g).
If the teeth bind, scale the stop 99 % in X. If they are loose, lower CL in the script.

## Finding the setting in the car
1. Put the base in one slot, back bar against the front ledge.
2. Drop the stop in at **20**. The scale number level with the front face of the tall wall is the setting.
3. Put the folded Duo back-down in the cup, then check whether the car shows charging and how fast the phone charges.
4. If it doesn't charge, lift the stop out and drop it back 2 mm further (22, 24 ...) or nearer (18, 16 ...). Try each setting until charging is solid. The window where it charges is often several settings wide, so use its middle. Then leave the stop there.

## Assumptions and caveats
- Assumed setting is 20 mm (Duo coil 56.5 mm from its bottom edge, against a car coil about 76 mm from the ledge). Neither the coil position nor the slot geometry is published.
- The base is 105-107 mm wide. If the slot is narrower than about 106 mm, lower SLOT_W (the wings shrink to the rails at 105.9 mm), or lower AW/SW and re-export.
- The stop is held by the teeth and by the phone pressing it toward the ledge. Nothing stops it lifting straight up, so with no phone in place it can rattle. A dab of Blu-Tack under it fixes that if needed.
- The cable needs a right-angle USB-C plug. At settings under about 20 mm, a straight plug will not fit between the phone and the ledge.
- The scale digits are 2.6 mm tall and 0.6 mm deep, so they print best with a 0.2 mm layer or finer.
