AB="${AGENT_BROWSER:-agent-browser}"
D=docs/laiyipao/audits/round14-advice-action-h5/screenshots
$AB --session lyp-r14 open http://127.0.0.1:5174/#/pages/battles/battles
$AB --session lyp-r14 set viewport 390 844
$AB --session lyp-r14 wait 3000
$AB --session lyp-r14 screenshot $D/browser-battles.png
$AB --session lyp-r14 open http://127.0.0.1:5174/#/pages/reactions/reactions
$AB --session lyp-r14 set viewport 390 844
$AB --session lyp-r14 wait 3000
$AB --session lyp-r14 screenshot $D/browser-reactions.png
echo CAPTURE_DONE
