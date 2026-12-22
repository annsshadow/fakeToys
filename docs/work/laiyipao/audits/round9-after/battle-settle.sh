#!/bin/bash
AB="${AGENT_BROWSER:-agent-browser}"
S=lyp-r9-h5; D='docs/laiyipao/audits/round9-after/'; SHOT='${WORKSPACE:-$(git rev-parse --show-toplevel)}/docs/laiyipao/audits/round9-after/screenshots'
j(){ "$AB" --session "$S" eval --stdin < "$D/$1" 2>&1 | head -1; }
echo '=== RESTART BATTLE L1 ==='
"$AB" --session "$S" open 'http://127.0.0.1:5174/#/pages/battle/battle?level=1' >/dev/null 2>&1; sleep 6
echo "SPEED: $(j speed8.js)"
for i in $(seq 1 25); do
  R=$(j next-wave.js)
  SP=$(j settle-probe.js)
  echo "ROUND $i: $R | $SP"
  case "$SP" in *'"nextLevel":"前往'*) echo '=== SETTLED ==='; break;; esac
  sleep 3
done
echo '=== FINAL SETTLE PROBE ==='
j settle-probe.js
"$AB" --session "$S" screenshot "$SHOT/r9-h5-settle-nextlevel.png" >/dev/null 2>&1; echo SHOT_DONE
echo '=== ERRORS ==='
"$AB" --session "$S" errors --json 2>&1 | head -3
echo SETTLE_DONE
