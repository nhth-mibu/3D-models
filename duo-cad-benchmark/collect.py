# /// script
# requires-python = ">=3.10"
# dependencies = ["trimesh", "numpy", "networkx", "scipy"]
# ///
"""Collect speed, tokens and model complexity of every run into results.csv / results.json / results.md."""
import csv
import glob
import json
import os
import sys

import trimesh

B = os.path.dirname(os.path.abspath(__file__))


def agy_model_calls(cid):
    """agy reports num_turns=1 always; count its model generations from the saved conversation (read-only)."""
    import sqlite3
    db = os.path.expanduser(f"~/.gemini/antigravity-cli/conversations/{cid}.db")
    if not cid or not os.path.exists(db):
        return None
    c = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    try:
        return c.execute("select count(*) from gen_metadata").fetchone()[0]
    finally:
        c.close()
rows = []
for d in sorted(glob.glob(os.path.join(B, "runs", "*-*-p*"))):
    tj = os.path.join(d, "timing.json")
    if not os.path.exists(tj):
        continue
    t = json.load(open(tj))
    row = dict(cli=t["cli"], tool=t["tool"], prompt=t["prompt"], rc=t["rc"], wall_s=t["wall_s"])
    try:
        r = json.load(open(os.path.join(d, "result.json")))
    except Exception:
        r = {}
    if t["cli"] == "codex":
        # JSONL events; input_tokens already includes cached_input_tokens (OpenAI convention).
        inp = cached = out = reason = turns = tools = 0
        final = False
        for line in open(os.path.join(d, "result.jsonl"), errors="replace"):
            try:
                ev = json.loads(line)
            except Exception:
                continue
            if ev.get("type") == "turn.completed":
                u = ev.get("usage", {})
                inp += u.get("input_tokens", 0)
                cached += u.get("cached_input_tokens", 0)
                out += u.get("output_tokens", 0)
                reason += u.get("reasoning_output_tokens", 0)
                turns += 1
            it = ev.get("item", {})
            if ev.get("type") == "item.completed" and it.get("type") == "mcp_tool_call":
                tools += 1
            if it.get("phase") == "final_answer":
                final = True
        row.update(
            ok=(t["rc"] == 0 and final),
            turns=tools + 1,  # model calls ~ MCP tool calls + final answer
            input_tok=inp - cached,
            cache_write_tok=0,
            cache_read_tok=cached,
            output_tok=out,
            thinking_tok=0,  # reasoning tokens are already inside output_tokens
            cost_usd=None,
            reported_s=None,
        )
    elif t["cli"] == "claude":
        u = r.get("usage", {})
        row.update(
            ok=(not r.get("is_error", True)),
            turns=r.get("num_turns"),
            input_tok=u.get("input_tokens", 0),
            cache_write_tok=u.get("cache_creation_input_tokens", 0),
            cache_read_tok=u.get("cache_read_input_tokens", 0),
            output_tok=u.get("output_tokens", 0),
            thinking_tok=None,
            cost_usd=r.get("total_cost_usd"),
            reported_s=round(r.get("duration_ms", 0) / 1000, 1),
        )
    else:
        u = r.get("usage", {})
        row.update(
            ok=(r.get("status") == "SUCCESS"),
            turns=agy_model_calls(r.get("conversation_id")),
            input_tok=u.get("input_tokens", 0),
            cache_write_tok=0,
            cache_read_tok=u.get("cache_read_tokens", 0),
            output_tok=u.get("output_tokens", 0),
            thinking_tok=u.get("thinking_tokens", 0),
            cost_usd=None,
            reported_s=round(r.get("duration_seconds", 0), 1),
        )
    row["total_tok"] = sum((row[k] or 0) for k in ("input_tok", "cache_write_tok", "cache_read_tok", "output_tok", "thinking_tok"))
    row["fresh_tok"] = sum((row[k] or 0) for k in ("input_tok", "cache_write_tok", "output_tok", "thinking_tok"))

    # Model complexity, measured the same way for every tool from the exported meshes.
    meshes = sorted(glob.glob(os.path.join(d, "*.stl")) + glob.glob(os.path.join(d, "*.3mf")))
    stls = [m for m in meshes if m.endswith(".stl")] or meshes
    tris = verts = 0
    vol = 0.0
    wt = bool(stls)
    bodies = 0
    ext = None
    for m in stls:
        try:
            mesh = trimesh.load(m, force="mesh")
        except Exception:
            wt = False
            continue
        tris += len(mesh.faces)
        verts += len(mesh.vertices)
        vol += abs(mesh.volume) if mesh.is_volume else 0.0
        wt = wt and bool(mesh.is_watertight)
        bodies += len(mesh.split(only_watertight=False))
        e = mesh.extents
        ext = e if ext is None else [max(a, b) for a, b in zip(ext, e)]
    row.update(
        files=len(stls),
        step=bool(glob.glob(os.path.join(d, "*.step")) + glob.glob(os.path.join(d, "*.stp"))),
        triangles=tris,
        vertices=verts,
        volume_mm3=round(vol, 1),
        watertight=wt,
        bodies=bodies,
        size_mm="x".join(f"{v:.1f}" for v in ext) if ext is not None else "",
    )
    rows.append(row)

if not rows:
    sys.exit("no runs yet")
keys = list(rows[0].keys())
with open(os.path.join(B, "results.csv"), "w", newline="") as f:
    w = csv.DictWriter(f, keys)
    w.writeheader()
    w.writerows(rows)
json.dump(rows, open(os.path.join(B, "results.json"), "w"), indent=1)

md = ["| CLI | App | Prompt | OK | Wall s | Turns | Total tok | Fresh tok | Output tok | Triangles | Volume mm³ | Watertight | STEP | Size mm |",
      "|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|---|"]
for r in rows:
    md.append(f"| {r['cli']} | {r['tool']} | {r['prompt']} | {'yes' if r['ok'] else 'no'} | {r['wall_s']:.0f} | {r['turns']} | "
              f"{r['total_tok']:,} | {r['fresh_tok']:,} | {r['output_tok']:,} | {r['triangles']:,} | {r['volume_mm3']:,} | "
              f"{'yes' if r['watertight'] else 'no'} | {'yes' if r['step'] else 'no'} | {r['size_mm']} |")
open(os.path.join(B, "results.md"), "w").write("\n".join(md) + "\n")
print("\n".join(md))
