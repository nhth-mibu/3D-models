#!/usr/bin/env bash
# One benchmark run.
# Usage: run.sh <claude|agy> <sculta|blender|solidcraft> <p1-simple|p2-medium|p3-complex|p4-advanced>
set -u
B="$(cd "$(dirname "$0")" && pwd)"
CLI=$1 TOOL=$2 P=$3
D="$B/runs/$CLI-$TOOL-$P"
if [ -e "$D" ]; then mkdir -p "$B/runs/_old"; mv "$D" "$B/runs/_old/$CLI-$TOOL-$P-$(date +%s)"; fi
mkdir -p "$D"; cd "$D"
case $TOOL in sculta) NAME=Sculta;; blender) NAME=Blender;; solidcraft) NAME=SolidCraft;; esac
PROMPT="Use $NAME, through its MCP server \"$TOOL\", to build the 3D-printable part below. Do all modelling, checking and export with that MCP server's tools; do not use the shell or any other CAD tool. Write output files to this folder: $D

$(cat "$B/prompts/$P.md")

$(cat "$B/prompts/_context.md")"
printf '%s\n' "$PROMPT" > prompt.txt

BPID=""
if [ "$TOOL" = blender ]; then
  # Fresh headless Blender with the official MCP add-on bridge for every run.
  blender --background --online-mode --command blender_mcp --port 9876 > blender-bridge.log 2>&1 &
  BPID=$!
  for _ in $(seq 30); do grep -q "server started" blender-bridge.log && break; sleep 1; done
fi
if [ "$CLI" = agy ]; then
  for t in sculta blender solidcraft; do
    if [ "$t" = "$TOOL" ]; then agy mcp enable "$t" >/dev/null; else agy mcp disable "$t" >/dev/null; fi
  done
fi

T0=$(date +%s.%N)
if [ "$CLI" = claude ]; then
  timeout 2400 claude -p "$PROMPT" --model sonnet --effort medium --output-format json \
    --strict-mcp-config --mcp-config "$B/mcp/$TOOL.json" \
    --allowedTools "mcp__$TOOL" Read Write Edit Glob Grep > result.json 2> stderr.log
else
  agy -p "$PROMPT" --model claude-sonnet-5-5-medium --mode auto --output-format json \
    --print-timeout 2400s > result.json 2> stderr.log
fi
RC=$?
T1=$(date +%s.%N)

[ -n "$BPID" ] && kill "$BPID" 2>/dev/null
if [ "$CLI" = agy ]; then for t in sculta blender solidcraft; do agy mcp enable "$t" >/dev/null; done; fi
python3 -c "import json;print(json.dumps({'cli':'$CLI','tool':'$TOOL','prompt':'$P','rc':$RC,'wall_s':round($T1-$T0,2)}))" > timing.json
echo "done $CLI $TOOL $P rc=$RC wall=$(python3 -c "print(round($T1-$T0,1))")s"
