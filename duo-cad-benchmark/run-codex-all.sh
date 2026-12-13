#!/usr/bin/env bash
# The 12 Codex runs. Waits for run-all.sh (Claude + agy) to finish first:
# runs share the Blender bridge port and must not overlap, or the timings get noisy.
B="$(cd "$(dirname "$0")" && pwd)"
until grep -q "ALL DONE" "$B/run-all.log" 2>/dev/null; do sleep 20; done
for P in p1-simple p2-medium p3-complex p4-advanced; do
  for TOOL in sculta blender solidcraft; do
    [ -f "$B/runs/codex-$TOOL-$P/timing.json" ] && continue
    "$B/run-codex.sh" "$TOOL" "$P"
  done
done
echo "CODEX ALL DONE"
