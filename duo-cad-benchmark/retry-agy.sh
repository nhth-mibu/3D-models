#!/usr/bin/env bash
# Re-run agy runs that ended in a quota error (429 RESOURCE_EXHAUSTED), after the Codex suite.
B="$(cd "$(dirname "$0")" && pwd)"
until grep -q "CODEX ALL DONE" "$B/run-codex-all.log" 2>/dev/null; do sleep 20; done
for d in "$B"/runs/agy-*-p*; do
  grep -q "usage limit reached\|RESOURCE_EXHAUSTED" "$d/result.json" 2>/dev/null || continue
  n=$(basename "$d"); TOOL=$(echo "$n" | cut -d- -f2); P=$(echo "$n" | cut -d- -f3-)
  "$B/run.sh" agy "$TOOL" "$P"   # run.sh moves the failed attempt to runs/_old
done
echo "RETRY DONE"
