#!/bin/bash
AB="${AGENT_BROWSER:-agent-browser}"
D="${WORKSPACE:-$(git rev-parse --show-toplevel)}/docs/laiyipao/audits/round11-mobile-audit"
echo '=== REACTIONS VERT ==='
"$AB" --session lyp-m11v2-07 eval --stdin < "$D/diag-vertical.js" 2>&1 | head -1
sleep 1
"$AB" --session lyp-m11v2-07 screenshot "$D/screenshots/07-reactions-vertical.png" 2>&1 | head -1
echo '=== ENEMIES VERT ==='
"$AB" --session lyp-m11v2-08 eval --stdin < "$D/diag-vertical.js" 2>&1 | head -1
sleep 1
"$AB" --session lyp-m11v2-08 screenshot "$D/screenshots/08-enemies-vertical.png" 2>&1 | head -1
