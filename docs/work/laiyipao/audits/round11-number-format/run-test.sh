cd ${WORKSPACE:-$(git rev-parse --show-toplevel)}/laiyipao/miniapp
pnpm test > ../docs/laiyipao/audits/round11-number-format/test-final.log 2>&1
echo "EXIT=$?" >> ../docs/laiyipao/audits/round11-number-format/test-final.log
