#!/usr/bin/env bash
# All 24 runs, one at a time, interleaved so no tool always runs first.
# Skips a run that already has a timing.json, so it can be resumed.
B="$(cd "$(dirname "$0")" && pwd)"
for P in p1-simple p2-medium p3-complex p4-advanced; do
  for CLI in claude agy; do
    for TOOL in sculta blender solidcraft; do
      [ -f "$B/runs/$CLI-$TOOL-$P/timing.json" ] && continue
      "$B/run.sh" "$CLI" "$TOOL" "$P"
    done
  done
done
echo ALL DONE
