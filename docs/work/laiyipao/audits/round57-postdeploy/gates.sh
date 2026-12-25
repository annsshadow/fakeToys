#!/usr/bin/env bash
set -uo pipefail
cd "${WORKSPACE:-$(git rev-parse --show-toplevel)}" || exit 9
echo "=== Go门禁 ==="
cd laiyipao/server
go test ./internal/domain -run "TestNoInfraIdentifiersInRepo|TestNoRealSecretsInRepo" -v 2>&1 | tail -40
echo "GATES_EXIT=${PIPESTATUS[0]}"
