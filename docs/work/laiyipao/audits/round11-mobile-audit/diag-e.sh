#!/bin/bash
AB="${AGENT_BROWSER:-agent-browser}"
D="${WORKSPACE:-$(git rev-parse --show-toplevel)}/docs/laiyipao/audits/round11-mobile-audit"
"$AB" --session lyp-m11diag-e open 'about:blank' >/dev/null 2>&1
"$AB" --session lyp-m11diag-e set viewport 390 844 >/dev/null 2>&1
"$AB" --session lyp-m11diag-e --init-script "$D/auth-init.js" open "http://127.0.0.1:5174/#/pages/enemies/enemies" >/dev/null 2>&1
sleep 3
echo '=== 08-enemies DIAG ==='
"$AB" --session lyp-m11diag-e eval --stdin < "$D/diag-vertical.js" 2>&1 | head -1
"$AB" --session lyp-m11diag-e screenshot "$D/screenshots/08-enemies-vertical.png" 2>&1 | head -1
