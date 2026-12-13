# Brief: iPhone Duo on the Tesla Model Y Juniper wireless pad

Shared facts for all four designs. Units: mm.

## iPhone Duo (Apple dimensional drawing, 2026-09, and apple.com/iphone-duo/specs)
Charging happens **folded** (MagSafe/Qi2 coil behind the back glass of the folded phone).

- Folded body: **84.10 wide x 117.80 long x 11.30 thick** (spec says 11.3; drawing shows 11.30 incl. both halves). 254 g.
- Corner radius in plan view about 11.5 (4x R11.52 outer); edges well rounded.
- Back view, origin at top-left corner (camera end = "top"):
  - Camera island: from top edge down to **34.7**, from left edge to about **69.4** (pill shape). Plateau protrudes **3.64** from back glass; lens glass rings protrude **5.72**. Lens centres at (15.25, 15.25) and (32.98, 15.25), ring dia ~16.2.
  - MagSafe coil centre: **x = 41.30** from left (essentially centred), **y = 61.31** from top, i.e. **56.5 from the bottom edge**. Keep-out circle dia 61.5 (no metal/magnets there).
  - Taptic engine keep-out lower right, 98.9-110.1 from top.
- USB-C port centred on the bottom end (42.7 from one side), keep 14 mm clear outward if cable access is wanted.
- Volume buttons on the **top end** (44-58 from left, front view), so an end stop at the camera end needs a gap there. Side button and Camera Control on the right long side (front view) ~ 42.9 from top, length ~9.3 and ~8.6. Hinge on the left long side (front view). Leave both long sides mostly free near those spots or keep rails low (<= 4 mm) there.
- Apple: case material under the back max 2.1 mm for full charging; no magnets except MagSafe; no metal.

Because of the camera island, a folded Duo on a flat pad rests tilted: bottom edge on the pad, lens rings touching. Gap at the coil centre is then about 3.4 mm, which most Qi chargers tolerate. **No design may put material under the phone's coil area** (keep a clear window at least 64 mm dia around the coil), and nothing may lift the phone off the pad more than ~1 mm at the coil.

## Tesla Model Y Juniper (2025, EU) wireless charger
- Two Qi pads side by side in the centre console just below the screen (part 1761810-00-C/-D, shared with Model 3 Highland). Phones lie back-down in portrait, sloped, with their bottom end resting against a front ledge/lip. Up to 15 W (BPP/EPP, no magnets).
- Exact slot geometry and coil position are **not published**. Aftermarket two-slot pad cover (Spigen) measures about 242 x 200 mm overall, so each slot is roughly 105-115 mm wide.
- Working assumption: the car's coil centre sits where a regular iPhone's MagSafe centre lands (~75-80 mm from the ledge). The Duo's coil is 56.5 mm from its bottom edge, so it falls short by about **20 mm**. The core job is to shift the folded Duo ~20 mm away from the ledge, keep it centred and stop it sliding, without adding material under the coil.
- Make the shift (`SHIFT`, default 20) and any slot width (`SLOT_W`, default 108) top-of-file parameters so the user can re-export after measuring.

## Printing
- Print in PETG or ASA (summer cabin heat softens PLA). FDM, 0.4 nozzle: walls >= 1.6 mm, no unsupported overhangs > 45 deg in print orientation, flat face down.
- Add 0.5 mm clearance per side around the phone.
