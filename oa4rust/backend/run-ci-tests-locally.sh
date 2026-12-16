#!/usr/bin/env bash
# 在 Linux 容器里复现 oa4rust CI 的核心测试 job（unit-tests / integration-tests）
# 与 quality job 的三把字段清单门禁（surface / cms_assemble_control / mcp_server）。
# Windows 宿主因 printpdf 依赖 mingw 链接上限跑不了 cargo test，CI Ubuntu 才是判据；
# 本脚本让本地容器与 CI 同构，避免「改完只能等 CI 判」。
#
# 前置：带 Rust 1.100.1 的容器（见 rust-toolchain.toml）+ 网络可达的 PostgreSQL，
#       二者互通；字段清单门禁还需 python3。本脚本不内嵌任何主机/端口/凭据，
#       全部由 DATABASE_URL 传入。
#
# 用法（在容器内执行）：
#   export DATABASE_URL='postgres://<user>:<pass>@<host>:<port>/<db>'
#   bash /workspace/oa4rust/backend/run-ci-tests-locally.sh
#
# 可选环境变量：
#   BACKEND_DIR          容器内 backend 路径（默认 /workspace/oa4rust/backend）
#   LOG_DIR              日志目录（默认 /tmp/oa4rust-ci-local）
#   SKIP_MIGRATE=1       库已初始化时跳过 --migrate-only
#   SKIP_INTEGRATION=1   只跑单测
#   SKIP_FIELDS=1        跳过三份字段清单 --check + --self-test
#   RUST_MIN_STACK / RUST_LOG / DATABASE_DIALECT 可覆盖默认值

set -uo pipefail

BACKEND_DIR="${BACKEND_DIR:-/workspace/oa4rust/backend}"
LOG_DIR="${LOG_DIR:-/tmp/oa4rust-ci-local}"

if [[ -z "${DATABASE_URL:-}" ]]; then
  echo "ERROR: DATABASE_URL 未设置；请先 export DATABASE_URL='postgres://<user>:<pass>@<host>:<port>/<db>'" >&2
  exit 2
fi
export DATABASE_URL
export DATABASE_DIALECT="${DATABASE_DIALECT:-postgres}"
export RUST_MIN_STACK="${RUST_MIN_STACK:-67108864}"
export RUST_LOG="${RUST_LOG:-warn}"

# rustup 官方镜像的 cargo 在 /usr/local/cargo/bin；若已在 PATH 则不改。
if ! command -v cargo >/dev/null 2>&1; then
  export PATH="/usr/local/cargo/bin:$PATH"
fi

cd "$BACKEND_DIR" || { echo "ERROR: 无法进入 $BACKEND_DIR" >&2; exit 2; }
mkdir -p "$LOG_DIR"

fails=0
record() {
  local label="$1" code="$2"
  if [[ "$code" -eq 0 ]]; then
    echo "PASS  $label (exit=0)"
  else
    echo "FAIL  $label (exit=$code)"
    fails=$((fails + 1))
  fi
}
summary() {
  grep -E "test result:|FAILED|panicked|^error(\[|:)|failures:" "$1" | tail -40 || true
}

# 与 CI unit-tests job 的 Apply migrations 步骤同构。
if [[ "${SKIP_MIGRATE:-0}" != "1" ]]; then
  echo "===== [migrate-only] ====="
  cargo run --bin oa4rust -- --migrate-only > "$LOG_DIR/migrate.log" 2>&1
  code=$?
  summary "$LOG_DIR/migrate.log"
  record "migrate-only" "$code"
fi

# 与 CI unit-tests job 的 Run unit tests 步骤同构。
echo "===== [unit-tests: cargo test --workspace --lib --no-fail-fast] ====="
cargo test --workspace --lib --no-fail-fast > "$LOG_DIR/unit.log" 2>&1
code=$?
summary "$LOG_DIR/unit.log"
record "unit-tests" "$code"

# 与 CI integration-tests job 的三条命令同构。
if [[ "${SKIP_INTEGRATION:-0}" != "1" ]]; then
  echo "===== [integration: parity --lib] ====="
  cargo test -p parity --lib > "$LOG_DIR/parity.log" 2>&1
  code=$?
  summary "$LOG_DIR/parity.log"
  record "integration:parity" "$code"

  echo "===== [integration: u2_probe] ====="
  cargo test --test u2_probe > "$LOG_DIR/u2_probe.log" 2>&1
  code=$?
  summary "$LOG_DIR/u2_probe.log"
  record "integration:u2_probe" "$code"

  echo "===== [integration: integration_runner] ====="
  cargo test --test integration_runner > "$LOG_DIR/integration_runner.log" 2>&1
  code=$?
  summary "$LOG_DIR/integration_runner.log"
  record "integration:integration_runner" "$code"
fi

# 与 CI quality job 的三把字段清单门禁同构：每把尺子既 --check（SELECT 投影、
# 序列化键、DTO 字段漂移即红）又 --self-test（注入改动必须红，证明尺子有牙齿）。
# 三份快照分别是 surface（默认路径）、cms_assemble_control、mcp_server（后两者
# 快照在 backend 根目录，因 scripts/** 被 .gitignore 忽略）。
if [[ "${SKIP_FIELDS:-0}" != "1" ]]; then
  field_gate() {
    local label="$1"; shift
    echo "===== [fields: $label] ====="
    local code=0
    python3 scripts/field_inventory_snapshot.py "$@" --check > "$LOG_DIR/fields_${label}_check.log" 2>&1 || code=$?
    summary "$LOG_DIR/fields_${label}_check.log"
    python3 scripts/field_inventory_snapshot.py "$@" --self-test > "$LOG_DIR/fields_${label}_selftest.log" 2>&1 || code=$((code + 1))
    summary "$LOG_DIR/fields_${label}_selftest.log"
    record "fields:$label" "$code"
  }

  field_gate surface
  field_gate cms \
    --source crates/cms_assemble_control/src \
    --snapshot field_inventory.cms_assemble_control.snapshot.json \
    --crate cms_assemble_control
  field_gate mcp \
    --source crates/mcp_server/src \
    --snapshot field_inventory.mcp_server.snapshot.json \
    --crate mcp_server
fi

echo "===== SUMMARY ====="
echo "logs: $LOG_DIR"
if [[ "$fails" -ne 0 ]]; then
  echo "RESULT: FAIL ($fails stage(s) failed)"
  exit 1
fi
echo "RESULT: ALL PASS"
