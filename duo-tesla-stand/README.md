# iPhone Duo on Tesla Model Y Juniper Qi pad: eight stand designs

The folded Duo is short (117.8 mm), so its coil sits ~20 mm short of where a regular iPhone's
coil lands on the car pad. Each design shifts the phone ~20 mm away from the front ledge without
putting anything under the coil. Every design has .step (preferred), .3mf and .stl. All pass Sculta --strict (watertight). Print in PETG or ASA.

| # | Folder | What | Size (mm) | Notes |
|---|---|---|---|---|
| 1 | 1-ledge-spacer | U-block against the ledge, cups the phone's bottom end | 100 x 44 x 8 | simplest, ~20 g |
| 2 | 2-dropin-cradle | open frame filling the slot, rails + end stop | 108 x 142 x 10 | needs slot >= 108 wide, 143 long |
| 3 | 3-phone-boot | sleeve that stays on the phone, adds 20 mm length | 89.5 x 14.9 x 38 | works in any car/pad, adds 1.2 mm under the bottom end |
| 4 | 4-adjustable-stop | base + movable stop, 12-30 mm in 2 mm steps | 107 x 42 x 4 + stop | use to find the right SHIFT, ~10 g; base corners R12/R4 |

Assumption: SHIFT = 20 mm (car coil ~77 mm from ledge; Duo coil 56.5 mm from its bottom edge).
Change SHIFT at the top of each .sculta and re-run `sculta eval --strict --unit mm` (see each NOTES.md).
BRIEF.md has the phone data, taken from Apple's iPhone Duo dimensional drawing (developer.apple.com accessory guidelines; not included here).

## Additional designs (5–8)

See `overview-5-8.png` for ISO renders and pad/coil-window checks of designs 5–8 (all pass `sculta eval --strict --unit mm` with `WT=ok NM=0` and zero material under the Ø64 mm coil window).

| # | Folder | What | Size (mm) | Notes |
|---|---|---|---|---|
| 5 | 5-spring-bumper | self-centering ledge spacer with bowed S-flexure side arms | 112.0 x 42.0 x 8.5 | auto-clamps `102–116 mm` slots, ~15.5 g |
| 6 | 6-dual-bay-bridge | saddle spacer hooking over the center console divider | 122.9 x 42.0 x 14.2 | support-free 45° bridge, clears passenger bay, ~27.9 g |
| 7 | 7-camera-stabilizer | asymmetric vented perimeter cradle with upper-left brace | 106.0 x 143.8 x 8.0 | clears camera island & top/side buttons, ~27.8 g |
| 8 | 8-flip-bare-or-case | 2-in-1 reversible flip spacer (rotate 180° for bare vs. 2.5 mm case) | 106.0 x 33.5 x 8.5 | `20 mm` bare / `17.5 mm` cased shift, ~10.2 g |
