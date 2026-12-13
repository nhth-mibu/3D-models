# 2 - Drop-in cradle frame

An open frame that drops into one Model Y Juniper charging slot and holds the folded iPhone Duo
SHIFT mm further from the car ledge, so the Duo's coil (56.5 mm from its bottom edge) lands over the
car's coil. Nothing sits under the phone: the whole phone footprint (+0.5 mm per side) is an open window,
so the phone lies directly on the car pad, as it would without the frame.

- Front bar (108 x 20 x 8, open-top cells): sits against the car ledge; its back face sets SHIFT.
- Side rails (4 mm high, about 11.5 wide): centre the phone; finger scoops at mid-length (down to 1.6 mm).
- End stop (10 mm high) at the camera end, with a 36 mm centred gap (2.5 mm bridge) for the volume buttons.
- Corner posts with R12 fillets that follow the phone's corners add stiffness.
- Overall 108 x 142.3 x 10 mm, 24.0 cm3, about 30 g solid PETG (less with infill).

## Files
- `dropin-cradle.sculta`: the source. `dropin-cradle.3mf` / `.stl`: printable, already in print orientation.
- `dropin-cradle-quad.png`, `dropin-cradle-iso.png`: previews.
- `check.sculta` / `check.png`: the cradle with a ghost Duo (tilted 3.2 deg on its lens rings) and the 64 mm coil keep-out (green). Not for printing.

## Print
PETG or ASA, 0.4 nozzle, 0.2 layers, 3 walls, 20-30 % infill, no supports, flat side down as exported.
The bar cells are open at the top, so there are no bridges or overhangs.

## Changing it
Edit the top of `dropin-cradle.sculta`, then re-export:

    sculta eval --strict --unit mm dropin-cradle.sculta --out dropin-cradle.3mf

- `SLOT_W`: measured slot width (the rails get wider or narrower; keep it at least about 95).
- `SHIFT`: ledge-to-phone distance (default 20). The bar cells need SHIFT >= about 8.
- `CL`: clearance per side (0.5).
To re-check, copy the new parameters into `check.sculta` as well (it is the main script plus a ghost).

## Assumptions
- The car's slot is a flat-bottomed recess with a front ledge, at least 143 mm long, and walls at least 4-10 mm high to hold the frame. None of this is measured.
- Without a phone case. With a case, increase PW/PL/PR in the script.
- The volume buttons are near the centre of the top end. The 36 mm gap covers 44-58 mm measured from either side.
- No USB-C cutout in the front bar. The phone charges wirelessly.
