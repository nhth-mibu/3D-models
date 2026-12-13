# 8 - Reversible Flip Spacer (Bare or Case)

A monolithic, reversible 2-in-1 spacer for one Model Y Juniper charging slot. Rotate it
180 deg in-plane (around Z) to switch between a bare folded iPhone Duo (Mode A, 20 mm
shift) and a cased folded iPhone Duo with a 2.5 mm thick case (Mode B, 17.5 mm shift),
keeping the phone's MagSafe coil centred at the same ~76.5 mm offset from the front
ledge in both configurations. Nothing sits under the phone; the phone rests directly on
the pad.

- Overall: **106.0 x 33.5 x 8.5 mm** (W x D x H), wings tapering to **4.0 mm** at tips.
- Volume: **8.016 cm3** (`8015.868 mm3`), estimated **10.2 g** solid PETG (at 1.27 g/cm3).
- **Mode A (native, `y = 0` against ledge, marked `20`)**:
  - Bottom stop at `Y = 20.0 mm` (`SHIFT_BARE`), corner pocket `85.1 mm` wide (`R12.02`,
    `0.5 mm` clearance per side), wings run `13.5 mm` past stop to `Y = 33.5 mm`.
- **Mode B (rotated 180 deg around Z, `y = 33.5` against ledge, marked `17.5`)**:
  - Bottom stop at `Y = 17.5 mm` (`SHIFT_CASE = SHIFT_BARE - CASE_T`), corner pocket
    `90.1 mm` wide (`R14.52`), wings run `16.0 mm` past stop to `Y = 33.5 mm`.
- **Shared features**:
  - Central spine (`4.0 mm` thick at `Z = 0`, `2.81 mm` at `Z = 8.5 mm` due to 4 deg back-lean
    on both stop walls matching the phone's ~3.2 deg camera-bump tilt).
  - Central `14.0 mm` wide USB-C pass-through notch down to a `2.0 mm` floor, usable in
    both orientations.
  - Recessed `20` and `17.5` mode labels on the upper wing plateaus (0.6 mm deep), oriented
    upright when that mode is active.
  - Ends at `33.5 mm` from the ledge; the 64 mm coil keep-out starts at `44.5 mm`
    (`11.0 mm` Y-clearance, `24.5 mm` / `27.0 mm` 3D minimum clearance in Mode A / Mode B).

## Print

- Material: PETG or ASA (0.4 mm nozzle, 0.2 mm layer height, 4 walls, 30% gyroid infill).
- Orientation: flat on `Z = 0` as exported (`flip-bare-or-case.3mf` / `.stl`).
- Supports / brim: none required (all wing tapers <= 41 deg, zero overhangs, flat base).

## Changing SHIFT, CASE_T, or SLOT_W

Edit the parameters at the top of `flip-bare-or-case.sculta` (`SHIFT`, `CASE_T`, `SLOT_W`,
`CLR`), then re-export with:

    sculta eval --strict --unit mm flip-bare-or-case.sculta --out flip-bare-or-case.3mf --render flip-bare-or-case-iso.png --view iso
    sculta eval --strict --unit mm flip-bare-or-case.sculta --out flip-bare-or-case.stl --render flip-bare-or-case-quad.png --view quad
    sculta eval --strict --unit mm --scene check.sculta --render check.png --view quad

Keep `SHIFT_BARE + WING_A = 2*SHIFT - CASE_T - SPINE_T` below `SHIFT + 56.5 - 32`
(i.e. `SHIFT - CASE_T - SPINE_T <= 24.5 mm`) to stay clear of the 64 mm coil keep-out.
`WIDTH = SLOT_W - 2.0` gives `1.0 mm` side clearance inside the `108.0 mm` charging slot.

## Assumptions

- Folded iPhone Duo: `84.10 x 117.80 x 11.30 mm`, `R11.52`, ~3.2 deg camera-bump tilt.
- Case wall thickness: `CASE_T = 2.5 mm` on bottom and sides (outer cased size `89.1 x 122.8 x 15.0 mm`).
- Tesla Model Y Juniper 2025 EU slot width `108.0 mm`; car coil centred ~`76.5 mm` from the front ledge.
- `check.png` shows both modes side-by-side: Mode A (left bay, bare ghost Duo) and Mode B (right bay, rotated 180 deg, cased ghost Duo), with bright green 64 mm coil keep-out discs.
