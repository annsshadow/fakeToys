#!/usr/bin/env bash
AB="${AGENT_BROWSER:-agent-browser}"
S=lyp-r10settle
"$AB" --session "$S" eval "document.body.innerText.slice(0,1800)" > docs/laiyipao/audits/round10-causality/settle-state.txt 2>&1
echo STATE_DONE
