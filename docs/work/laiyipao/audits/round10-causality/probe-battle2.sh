#!/usr/bin/env bash
AB="${AGENT_BROWSER:-agent-browser}"
S=lyp-r10b2
"$AB" --session "$S" open "http://127.0.0.1:5174/#/pages/battle/battle" >/dev/null 2>&1
"$AB" --session "$S" set viewport 390 844 >/dev/null 2>&1
sleep 2
"$AB" --session "$S" eval "document.body.innerText.slice(0,2500)" > docs/laiyipao/audits/round10-causality/battle-probe.txt 2>&1
echo DONE
