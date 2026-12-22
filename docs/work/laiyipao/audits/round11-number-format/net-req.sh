#!/usr/bin/env bash
AB="${AGENT_BROWSER:-agent-browser}"
S=lyp-r11c
"$AB" --session "$S" network requests 2>&1 | grep -iE "recommend|impact" | head -25
