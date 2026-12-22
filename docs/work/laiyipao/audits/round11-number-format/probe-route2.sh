#!/usr/bin/env bash
AB="${AGENT_BROWSER:-agent-browser}"
S=lyp-r11probe2
"$AB" --session "$S" open >/dev/null 2>&1
echo "R=$("$AB" --session "$S" network route "**/recommendations*" --body "{\"probe\":123}" --allow-origin http://127.0.0.1:5174 2>&1 | head -1)" > docs/laiyipao/audits/round11-number-format/probe2.txt 2>&1
"$AB" --session "$S" open "http://127.0.0.1:5174/" >/dev/null 2>&1
sleep 2
echo "FETCH=$("$AB" --session "$S" eval "fetch('http://127.0.0.1:8080/api/v1/me/recommendations?context=skills').then(r=>r.text()).then(t=>t.slice(0,80))" 2>&1 | tail -3)" >> docs/laiyipao/audits/round11-number-format/probe2.txt 2>&1
echo PROBE_DONE >> docs/laiyipao/audits/round11-number-format/probe2.txt
