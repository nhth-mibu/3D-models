# 3 - Phone boot (length extender)

A cup that slides onto the bottom end of the folded iPhone Duo and stays on it.
It adds `SHIFT` (20 mm) below the phone, so with the boot resting against the
Tesla pad ledge the Duo's coil sits about where a regular iPhone's coil does.

- Size: 89.5 wide x 14.9 thick x 38 tall (SHIFT 20 + 18 mm pocket).
- Pocket: 84.7 x 11.9 (0.3 mm clearance per side), R11.82 corners following the phone outline.
- Back wall 1.2 mm, flush with the extension block, so the whole back of the boot is one flat face.
  It raises the phone's bottom end by 1.2 mm; the boot top ends 18 mm up the phone,
  7.75 mm short of the coil keep-out circle (which starts 25.75 mm from the bottom edge).
- Front: 3 mm U-shaped lip around the outer screen; two small bumps (0.45 mm) on the lip
  press the phone onto the back wall. Four vertical friction ribs (0.35 mm) on the side walls.
- USB-C slot 14 mm wide, open to the front and through the bottom end, so a cable can be
  plugged in and led out the front (the bottom face rests on the ledge).
- Volume 26.9 cm3, about 34 g of PETG at 100 % (roughly 20-25 g at 4 walls / 20 % infill).

## Print
- Files: `phone-boot.3mf` / `phone-boot.stl`, already in print orientation: the bottom end
  (ledge face) on the bed, pocket opening up. All walls vertical, the bottom corners are
  45 deg chamfers, no bridges, no supports.
- PETG or ASA, 0.4 nozzle, 0.2 mm layers, 4 walls, 20-30 % infill, no supports.
- Test-fit first: if too tight, raise `clearance` or lower `RIB`; if loose, raise `RIB`.

## Changing SHIFT
Edit the parameters at the top of `phone-boot.sculta`, then:

    sculta eval --strict --unit mm phone-boot.sculta --out phone-boot.3mf
    sculta eval --strict --unit mm phone-boot.sculta --out phone-boot.stl

Other parameters: `clearance`, `DEPTH` (keep < 20), `BACK`, `SIDE`, `FRONT`, `LIP`, `RIB`, `SLOT_W`.
`check.sculta` is a copy plus a translucent phone ghost and the coil keep-out disc
(render with `--scene --render check.png --view quad`); update it too if you change values.

## Assumptions
- Phone corners are a plain R11.52 in plan; edge rounding in thickness ignored (pocket is square-edged, so it only gets roomier).
- Phone back rests directly on the 1.2 mm back wall; the 1.2 mm lift at the bottom end is accepted (brief allows <= 1.2).
- USB-C plug body fits within a 14 x ~9 mm channel; a right-angle cable is best.
- Lip bumps touch the outer screen glass at its very bottom edge (within 3 mm).
