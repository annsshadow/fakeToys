#!/usr/bin/env bash
set -u
AB="${AGENT_BROWSER:-agent-browser}"
SESSION=lyp-r10c2
OUT=docs/laiyipao/audits/round10-causality/screenshots
"$AB" --session "$SESSION" open "http://127.0.0.1:5174/#/pages/gems/gems" >/dev/null 2>&1
"$AB" --session "$SESSION" set viewport 390 844 >/dev/null 2>&1
sleep 2
"$AB" --session "$SESSION" screenshot "$OUT/after-03-gems.png" >/dev/null 2>&1
echo RECAPTURE_DONE
