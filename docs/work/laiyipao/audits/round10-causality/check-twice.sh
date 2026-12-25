#!/usr/bin/env bash
AB="${AGENT_BROWSER:-agent-browser}"
S=lyp-r10twice
"$AB" --session "$S" eval "document.body.innerText.slice(0,1500)" > docs/laiyipao/audits/round10-causality/twice-state.txt 2>&1
echo STATE_DONE
