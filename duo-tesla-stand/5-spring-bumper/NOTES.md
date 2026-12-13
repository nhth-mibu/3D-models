# 5 - Spring bumper (compliant flexure spacer)

A self-centering compliant-flexure ledge spacer that rests against the front retaining ledge of one Model Y Juniper charging slot and holds the folded iPhone Duo's bottom end `SHIFT` (20.0) mm away from the ledge so its MagSafe coil aligns with the car's coil (`Y = SHIFT + 56.5`). Left and right bowed S-flexure arms compress automatically against the slot side walls to keep the phone centered without adhesives or hardware. Nothing sits under the phone: the pocket has no floor and the phone rests directly on the charging pad.

- Overall `112.00 x 42.00 x 8.50 mm` (`W x D x H`, uncompressed span `SLOT_W + 4.0`). Volume `12.22 cm3` (`12217.36 mm3`), about `15.5 g` solid PETG at `1.27 g/cm3`.
- Central body (`72.0 mm` waist width, `H = 8.5 mm` tall): pocket matches folded iPhone Duo (`84.10 x 117.80 x 11.30`, `R11.52`) + `0.5 mm` per side (`PKW = 85.10`, `PKR = 12.02`). The phone-facing front wall leans back `4 deg` to match the Duo's `~3.2 deg` camera-bump tilt so the bottom edge contacts first.
- Corner cups & lead-in: `3.2 mm` side walls around the `R12.02` corners taper smoothly from `8.5 mm` down to `GH = 4.0 mm` at `Y = SHIFT + 22 = 42.0 mm`, leaving `2.5 mm` clearance before the Ø64 mm coil keep-out (`44.5 .. 108.5 mm`). A continuous `1.6 mm` 45 deg upper lead-in bevel rings the front wall, corner cups, and tapered side guides for blind one-handed drop-in.
- USB-C notch: `14.0 mm` wide, centered on `X = 0`, down to a `2.0 mm` floor through the front block.
- Compliant flexure arms: left & right rear-swept cubic-Bezier S-flexures (`WALL_T = 2.0 mm` leaf thickness, `ARM_H = 6.0 mm` tall, parabolic root fillet) extending outward to rounded `R1.5 mm` contact skids at `X = ±56.0 mm` (`112.0 mm` span). Compresses cleanly down to `100 mm` (`1.3 mm` cup clearance at full compression) and fits `102-116 mm` slots while gliding smoothly into flocked walls without snagging.

## Print
PETG or ASA (`petg_teal`), 0.4 mm nozzle, 0.2 mm layers, 4 perimeters (prints the `2.0 mm` flexure leaves as solid concentric walls without infill gaps), 25-30% gyroid in the central block, no supports.
Print flat on `Z = 0` as exported; zero overhangs, brim not needed.

## Changing SHIFT and SLOT_W
Edit `SHIFT`, `SLOT_W`, and related tuning parameters at the top of `spring-bumper.sculta` (and `SHIFT` / `SLOT_W` in `check.sculta`), then re-export:

    sculta eval --strict --unit mm spring-bumper.sculta --out spring-bumper.3mf --render spring-bumper-iso.png --view iso
    sculta eval --strict --unit mm spring-bumper.sculta --out spring-bumper.stl --render spring-bumper-quad.png --view quad
    sculta eval --strict --scene --unit mm check.sculta --render check.png --view quad

Keep `SHIFT + GL <= SHIFT + 56.5 - 32` (`GL <= 24.5 mm`) to stay clear of the Ø64 mm coil keep-out window, and set `SLOT_W` to your measured slot width (`FLEX_O = 2.0 mm` adds `4.0 mm` total uncompressed pre-load).

## Assumptions
- The front retaining ledge face (`Y = 0`) is roughly vertical and at least `~5 mm` tall; the flexure arms center the spacer laterally against the slot side walls (`X = ±SLOT_W/2`).
- The car's MagSafe coil center sits `~76.5 mm` from the front ledge (`SHIFT + 56.5`).
- Phone tilt from camera lens rings (`~5.72 mm` proud at `~102.5 mm` from bottom edge): `~3.2 deg`.
- `check.png`: dark pad + front ledge, translucent slot side walls at `X = ±54.0 mm` showing `2.0 mm` per-side flexure engagement, ghost Duo (blue, tilted `3.2 deg`), bright green Ø64 mm coil keep-out disc (`Y = 44.5 .. 108.5 mm`), and `spacer` in position.
