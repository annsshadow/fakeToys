#!/bin/bash
AB="${AGENT_BROWSER:-agent-browser}"
D="${WORKSPACE:-$(git rev-parse --show-toplevel)}/docs/laiyipao/audits/round12-after"
S=lyp-r12-detail100
echo CLICK=$("$AB" --session $S click '.battle-row.tap.lose' 2>&1 | head -1)
sleep 2
echo '=== DETAIL PROBE ==='
"$AB" --session $S eval --stdin < "$D/detail-probe.js" 2>&1 | head -1
"$AB" --session $S screenshot "$D/screenshots/r12-detail100-defeat-review.png" 2>&1 | tail -1
echo EXPAND_DONE
