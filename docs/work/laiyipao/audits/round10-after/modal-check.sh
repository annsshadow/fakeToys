#!/bin/bash
AB="${AGENT_BROWSER:-agent-browser}"
D="${WORKSPACE:-$(git rev-parse --show-toplevel)}/docs/laiyipao/audits/round10-after"
echo '=== LEGEND PE ==='
"$AB" --session lyp-r10-legend eval --stdin < "$D/js-pe.js" 2>&1 | head -1
echo '=== SKILLS BTN ==='
"$AB" --session lyp-r10x-skills eval --stdin < "$D/js-btn.js" 2>&1 | head -1
echo '=== CLICK COMPARE ==='
"$AB" --session lyp-r10x-skills click '.r7-impact .r7-btn.primary' 2>&1 | head -1
sleep 1
"$AB" --session lyp-r10x-skills eval --stdin < "$D/js-modal.js" 2>&1 | head -1
"$AB" --session lyp-r10x-skills screenshot "$D/screenshots/r10-skills-compare.png" 2>&1 | head -1
