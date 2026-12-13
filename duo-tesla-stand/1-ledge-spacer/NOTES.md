# 1 - Ledge spacer (minimal)

A U-shaped block that sits against the front ledge of one Model Y charging slot and
holds the folded iPhone Duo's bottom end SHIFT (20) mm away from the ledge, so the
Duo's coil (56.5 mm from its bottom edge) lands where a normal iPhone's would.
Nothing sits under the phone: the pocket has no floor, the phone lies on the pad.

- Overall 100 x 44 x 8 mm (W x depth x height). Volume 15.9 cm3, about 20 g solid PETG.
- Pocket: phone outline + 0.5 mm per side, R12 corners, 8 mm tall corner cup.
  The phone-facing wall leans back 4 deg to match the phone's ~3.2 deg tilt
  (camera bump), so the phone's bottom edge, not its top edge, meets the wall.
- Side guides: 4 mm tall, run to 24 mm past the phone's bottom end, ~7.5 mm wide.
- USB-C notch: 14 mm wide, centred, down to a 2 mm floor, through the full block,
  so a cable plug fits (cable then has to go up over the ledge).
- Underside: two 0.8 mm recesses for thin silicone / felt pads (stick-on, ~36 x 15 mm).
- Ends at 44 mm from the ledge; the 64 mm coil keep-out starts at 44.5 mm. Clear.

## Print
PETG or ASA, 0.4 nozzle, 0.2 mm layers, 4 walls, 30 % gyroid, no supports.
Flat face down as exported (the recesses are short bridges). Brim not needed.

## Changing SHIFT and others
Edit the top of `ledge-spacer.sculta` (SHIFT, CLR, WIDTH, H, GH, GL), then:

    sculta eval --strict --unit mm ledge-spacer.sculta --out ledge-spacer.3mf
    sculta eval --strict --unit mm ledge-spacer.sculta --out ledge-spacer.stl --render ledge-spacer-quad.png --view quad

Keep SHIFT + GL below SHIFT + 56.5 - 32 (coil window), i.e. GL <= 24.
Set WIDTH to about SLOT_W - 1 if you want it to self-centre between the slot's sides.

## Assumptions
- The ledge face is roughly vertical and at least ~5 mm tall; the block just butts against it.
- The car's coil sits ~76 mm from the ledge (brief working assumption).
- Phone tilt from lens rings (5.72 mm) at ~102.5 mm from the bottom edge: ~3.2 deg.
- check.png: ghost Duo (blue), pad (dark), ledge, green disc = 64 mm coil window.
