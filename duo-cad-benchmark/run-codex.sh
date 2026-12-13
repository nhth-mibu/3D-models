#!/usr/bin/env bash
# One Codex CLI benchmark run (same prompt and Blender bridge as run.sh).
# Usage: run-codex.sh <sculta|blender|solidcraft> <p1-simple|p2-medium|p3-complex|p4-advanced>
set -u
B="$(cd "$(dirname "$0")" && pwd)"
CLI=codex TOOL=$1 P=$2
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
  blender --background --online-mode --command blender_mcp --port 9876 > blender-bridge.log 2>&1 &
  BPID=$!
  for _ in $(seq 30); do grep -q "server started" blender-bridge.log && break; sleep 1; done
fi
# Only this run's MCP server is enabled, and only its tools are pre-approved.
OFF=()
for t in sculta blender solidcraft; do [ "$t" != "$TOOL" ] && OFF+=(-c "mcp_servers.$t.enabled=false"); done

T0=$(date +%s.%N)
timeout 2400 codex exec --json --skip-git-repo-check -s workspace-write -C "$D" \
  -m gpt-6.2-astra -c 'model_reasoning_effort="medium"' \
  "${OFF[@]}" -c "mcp_servers.$TOOL.default_tools_approval_mode=\"approve\"" \
  "$PROMPT" > result.jsonl 2> stderr.log
RC=$?
T1=$(date +%s.%N)

[ -n "$BPID" ] && kill "$BPID" 2>/dev/null
python3 -c "import json;print(json.dumps({'cli':'$CLI','tool':'$TOOL','prompt':'$P','rc':$RC,'wall_s':round($T1-$T0,2)}))" > timing.json
echo "done $CLI $TOOL $P rc=$RC wall=$(python3 -c "print(round($T1-$T0,1))")s"
