# 7 - Camera stabilizer (asymmetric anti-wobble vented perimeter cradle)

A 100 % open-floor perimeter cradle for one Model Y Juniper charging slot that holds the folded iPhone Duo's bottom end `SHIFT` (`20.0`) mm away from the front retaining ledge (`Y = 0`), while stabilizing the opposite upper-left corner (`-X`, screen-up) against diagonal rocking caused by the top-right (`+X`) protruding camera island. Nothing sits under the phone: the `85.1 x 118.3 mm` pocket floor is completely open so the phone lies directly on the pad and the 64 mm MagSafe coil keep-out (`Y = 44.5 .. 108.5 mm`) has `10.55 mm` radial clearance.

- **Dimensions**: `106.00 x 143.80 x 8.00 mm` (`W x D x H`; fits `SLOT_W = 108.0 mm` with `1.0 mm` side clearance).
- **Volume & mass**: `21.87 cm3` (`21873.105 mm3`), about `27.8 g` solid PETG at `1.27 g/cm3` (~20 g at 30 % gyroid infill + 4 walls).
- **Bottom riser bar** (`Y = 0 .. 20.0 mm`, `H_BOT = 8.0 mm`):
  - Phone-facing wall leans back `4 deg` to match the phone's `~3.2 deg` camera-bump tilt so the bottom edge meets the stop cleanly.
  - Centred `14.0 mm` USB-C pass-through notch down to a `2.0 mm` floor (`Z = 2.0 .. 8.0 mm`).
  - Four vertical rounded-rectangle weight-saving/ventilation cutouts (`14 x 13 mm` inner, `15 x 13.5 mm` outer) keeping all walls `>= 2.94 mm` and flat on `Z = 0` with zero overhangs.
- **Side guide rails** (`X = ±42.55 .. ±53.00 mm`, `H_RAIL = 3.6 mm`, `Y = 0 .. 143.80 mm`):
  - Strictly `<= 4.0 mm` tall to clear the left-edge hinge and right-edge Side button / Camera Control (`y_phone = 33 .. 75 mm`, `2.82 mm` vertical clearance).
  - Five top-down cylindrical airflow scallops per side (`Y = 52, 64, 76, 88, 100 mm`, dipping to `Z = 1.8 mm`) aligned with the coil zone (`Y = SHIFT + 26 .. SHIFT + 86 mm`) so heat escapes sideways.
- **Asymmetric upper stabilization zone** (`Y = 110 .. 143.80 mm`):
  - **Upper-left corner brace** (`-X` side, opposite camera island): ramps from `3.6 mm` to `H_TOP = 6.5 mm` (`Y = 110 .. 116 mm`) to cradle the upper-left `R12` corner and resist lateral/diagonal twist when tapping the screen.
  - **Top volume-button relief**: completely open `24 mm` gap across `X = -2.0 .. +22.0 mm` (generously clearing volume buttons at `X = +2.3 .. +15.7 mm`) with `1.2 mm` chamfered wall tips.
  - **Upper-right camera-island corner** (`+X` side): remains low at `H_RAIL = 3.6 mm`, wrapping the `R12` corner with `0.48 mm` clearance to the protruding camera plateau/lenses.

## Print
PETG or ASA (`petg_sage`, `0.4 mm` nozzle, `0.2 mm` layers, `4` walls, `30 %` gyroid infill, **no supports**).
Print flat on `Z = 0` as exported; every cutout, scallop, and ramp is self-supporting with zero overhangs `> 45 deg`. Brim not needed.

## Changing SHIFT, SLOT_W, and others
Edit the top of `camera-stabilizer.sculta` (`SHIFT`, `SLOT_W`, `H_BOT`, `H_RAIL`, `H_TOP`, `CLR`), then re-export:

    sculta eval --strict --unit mm camera-stabilizer.sculta --out camera-stabilizer.3mf --render camera-stabilizer-iso.png --view iso
    sculta eval --strict --unit mm camera-stabilizer.sculta --out camera-stabilizer.stl --render camera-stabilizer-quad.png --view quad
    sculta eval --strict --unit mm --scene check.sculta --render check.png --view quad

Notes on tuning:
- Keep `H_RAIL <= 4.0 mm` so side rails never interfere with the left hinge or right-side buttons.
- Keep `SLOT_W - 2.0` slightly narrower than your slot width (default `106.0 mm` for `108.0 mm` slot) for smooth self-centring.
- At `3.2 deg` camera-bump tilt, the phone's upper-left back corner rises to `Z ~ 5.9 .. 6.57 mm`; `H_TOP = 6.5 mm` meets its lower rim, and can be raised (e.g. `10 .. 12 mm`) if deeper vertical corner engagement is desired.

## Assumptions
- Front retaining ledge face at `Y = 0` is roughly vertical and at least `~5 mm` tall.
- Car MagSafe coil sits ~`76.5 mm` from the ledge (`SHIFT + 56.5` with `SHIFT = 20.0`).
- Phone back tilt from twin lens rings (`5.72 mm` protrusion near `y_phone = 102.5 mm`) is `~3.2 deg` (`rot(3.2, 0, 0)`).
- `check.png`: sage PETG cradle (`spacer`), dark `pad` & `ledge`, translucent blue ghost Duo (`duo`) + camera island/lenses (`duo_cam`), bright green Ø64 mm coil keep-out (`coil_disc`), and orange button markers (`btn_markers`).
