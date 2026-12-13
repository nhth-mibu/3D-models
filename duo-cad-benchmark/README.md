# Sculta vs Blender vs SolidCraft: AI agents building 3D prints

36 runs, 13 Dec 2026: an AI agent builds the same iPhone Duo charging spacer for the Tesla Model Y Juniper (2025, EU) wireless pad at four complexity levels, through each CAD app's MCP server, from three CLIs.

- **Apps**: Sculta (`sculta-mcp`), Blender 5.3.1 (official Blender Lab MCP server v1.0.3, headless bridge), SolidCraft (built-in `solidcraft-cli mcp --headless`).
- **CLIs**: Claude Code and Antigravity CLI (agy), both on Claude Sonnet 5.5 medium; Codex CLI on gpt-6.2-astra medium.
- **Levels** (`prompts/`): 1 spacer block, 2 U-spacer with cheeks and cable slot, 3 full cradle with coil window and vents, 4 two-part adjustable kit (dovetail rail with detents + sliding stop). All share `prompts/_context.md`.

## Results

Full table: [results.md](results.md) (also `.csv`, `.json`). Averages over all completed runs:

| App | Time / part | Fresh tokens | Total tokens | Model calls |
|---|---:|---:|---:|---:|
| Sculta | 103 s | 41k | 385k | 10.8 |
| Blender | 116 s | 43k | 276k | 7.7 |
| SolidCraft | 128 s | 76k | 895k | 26.3 |

| CLI | Time / part | Fresh tokens | Total tokens |
|---|---:|---:|---:|
| Codex CLI (gpt-6.2-astra) | 89 s | 23k | 349k |
| Antigravity CLI (Sonnet 5.5) | 104 s | 57k | 351k |
| Claude Code (Sonnet 5.5) | 155 s | 79k | 857k |

Fresh tokens = not read from the prompt cache (new input, cache writes, output). All 36 parts are watertight; Blender cannot export STEP. Dimensional correctness was not graded: at levels 2 and 3 the agents read the prompt differently, so volumes differ.

Each `runs/<cli>-<app>-<level>/` holds the prompt, the CLI's raw result, the exported STL/STEP (plus `.blend`/`.sc` where the app saved one) and `render.png`. `infographic/` has the page source and the renders used in it.

## Re-run

```
./run.sh <claude|agy> <sculta|blender|solidcraft> <p1-simple|p2-medium|p3-complex|p4-advanced>
./run-codex.sh <sculta|blender|solidcraft> <level>
uv run collect.py          # results.md / .csv / .json, mesh stats via trimesh
blender --background --factory-startup --python render.py
```
`run-all.sh` and `run-codex-all.sh` run the whole suite one run at a time.
