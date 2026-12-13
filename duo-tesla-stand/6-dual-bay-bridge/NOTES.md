# 6 - Dual-Bay Bridge

A center-divider-anchored saddle spacer for the driver-side charging bay of a
Tesla Model Y Juniper (2025 EU). It butts against the front retaining ledge (`Y = 0`)
and hooks cleanly over the center divider ridge (`DIV_W = 12.0 mm`, `DIV_H = 6.5 mm`)
via a slim `TAB_W = 3.2 mm` anchor foot dipping down onto the passenger-bay pad,
positively locking the spacer in X and Y without adhesive or pads while holding the
folded iPhone Duo's bottom edge at `SHIFT = 20.0 mm`.

- **Overall**: `122.90 x 42.00 x 14.20 mm` (W x D x H; `X = -53.50 .. +69.40`, `Y = 0 .. 42.00`, `Z = 0 .. 14.20`).
- **Volume & Mass**: `21.94 cm3` (`21941.08 mm3`), `27.9 g` solid PETG at `1.27 g/cm3` (~21–24 g at 4 walls / 30% gyroid).
- **Driver-bay pocket**: `PKW = 85.10 mm` (`84.10 + 2 x 0.5 mm` clearance), `PKR = 12.02 mm` corner radius, `H = 9.0 mm` tall corner cups tapering down to `GH = 4.0 mm` side guides ending at `Y = SHIFT + 22.0 = 42.0 mm` (`22.78 mm` 3D clearance to the Ø64 mm MagSafe coil keep-out starting at `Y = 44.5 mm`).
- **4 deg phone-wall lean**: matches the Duo's ~3.2 deg camera-island tilt so the phone's bottom edge contacts cleanly at `Z = 0` without binding at the top.
- **USB-C notch**: `14.0 mm` wide, centred at `X = 0`, with a `2.0 mm` floor through the full `SHIFT = 20.0 mm` front wall.
- **Saddle bridge (`Y = 0 .. 20.0 mm`)**:
  - `12.4 mm` wide tunnel (`DIV_W + 2 x 0.2 mm` clearance) with `6.5 mm` vertical sidewalls (`DIV_H`) and a **45 deg pitched gable inner roof** peaking at a `2.0 mm` flat ceiling (`Z = 11.7 mm`, `<= 3 mm` bridge span).
  - Outer bridge crest at `Z = 14.2 mm` (`>= 2.5 mm` roof thickness, `>= 3.04 mm` perpendicular 45 deg walls), sloping at 45 deg into the `TAB_W = 3.2 mm` far-side anchor foot (`X = 66.2 .. 69.4 mm`, flat on `Z = 0`).
  - Far-side foot leaves `11.60 mm` clearance to a centred `78 x 163 x 8.5 mm` standard iPhone in the passenger bay (`X = SLOT_W + DIV_W = 120.0 mm`).

## Print
PETG or ASA, 0.4 mm nozzle, 0.2 mm layers, 4 walls, 30 % gyroid, **no supports**.
Print flat on `Z = 0` as exported (both the driver-bay base and far-side anchor foot sit on `Z = 0`; all bridge overhangs are `<= 45 deg` with only a `2.0 mm` inner ceiling bridge). Brim not needed.

## Changing SHIFT, SLOT_W, and divider specs
Edit the top of `dual-bay-bridge.sculta` (`SHIFT`, `SLOT_W`, `DIV_W`, `DIV_H`, `TAB_W`, `H`), then:

    sculta eval --strict --unit mm dual-bay-bridge.sculta --out dual-bay-bridge.3mf --render dual-bay-bridge-iso.png --view iso
    sculta eval --strict --unit mm dual-bay-bridge.sculta --out dual-bay-bridge.stl --render dual-bay-bridge-quad.png --view quad
    sculta eval --strict --unit mm --scene check.sculta --render check.png --view quad

Keep `SHIFT + GL` below `SHIFT + 56.5 - 32` (`44.5 mm` coil keep-out), i.e. `GL <= 24`.

## Assumptions
- Driver and passenger slots are `SLOT_W = 108.0 mm` wide separated by a `DIV_W = 12.0 mm` x `DIV_H = 6.5 mm` center divider ridge, with a front retaining ledge at `Y = 0`.
- Car coil sits at `(0, 76.5 mm)` (`SHIFT = 20.0 + 56.5 mm`); keep-out circle is Ø64 mm (`Y = 44.5 .. 108.5 mm`).
- Duo tilt from twin camera lenses (`~5.72 mm` protrusion at `Y = 102.5 mm` from bottom edge): ~3.2 deg.
- `check.png`: dark dual-bay pad + front ledge + center divider, slate-violet spacer, translucent blue ghost Duo (tilted 3.2 deg), bright green Ø64 mm coil disc, and translucent grey ghost standard iPhone (`78 x 163 x 8.5 mm`) in the passenger bay.
