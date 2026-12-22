#!/usr/bin/env bash
AB="${AGENT_BROWSER:-agent-browser}"
S=lyp-r12probe
D=docs/laiyipao/audits/round12-growth-guidance/screenshots
for P in equipment/equipment gems/gems bag/bag; do
  N=$(echo $P | cut -d/ -f1)
  "$AB" --session "$S" open "http://127.0.0.1:5174/#/pages/$P" >/dev/null 2>&1
  sleep 3
  "$AB" --session "$S" screenshot "$D/probe-$N.png" >/dev/null 2>&1
  echo "SHOT $N"
done
echo CAPTURE_DONE
