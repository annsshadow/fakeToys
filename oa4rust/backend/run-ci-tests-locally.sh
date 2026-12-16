#!/usr/bin/env bash
# 在 Linux 容器里复现 oa4rust CI 的两个核心测试 job（unit-tests / integration-tests）。
# Windows 宿主因 printpdf 依赖 mingw 链接上限跑不了 cargo test，CI Ubuntu 才是判据；
# 本脚本让本地容器与 CI 同构，避免「改完只能等 CI 判」。
#
# 前置：带 Rust 1.100.1 的容器（见 rust-toolchain.toml）+ 网络可达的 PostgreSQL，
#       二者互通。本脚本不内嵌任何主机/端口/凭据，全部由 DATABASE_URL 传入。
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

echo "===== SUMMARY ====="
echo "logs: $LOG_DIR"
if [[ "$fails" -ne 0 ]]; then
  echo "RESULT: FAIL ($fails stage(s) failed)"
  exit 1
fi
echo "RESULT: ALL PASS"
