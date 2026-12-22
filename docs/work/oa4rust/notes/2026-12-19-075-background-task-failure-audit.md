# 后台任务失败吞没审计：spawn 的错误/panic 出口（t618）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/shared_http/src/session.rs`（本 note 之外唯一改动）、本 note。
- 结论：**1 个真缺陷已修**（阈值扫描任务把 DB 错误全吞掉，零信号）。

## 1. 枚举

脚本在 `crates/*/src` 里找 `spawn / spawn_blocking` 共 **20 处**，逐处看 JoinHandle 是否保存、任务体是否有错误出口：

| 位置 | 任务 | 判定 |
|---|---|---|
| `shared_http/src/session.rs:138` 阈值扫描（60s） | `if let Ok(client) = pool.get()` / `if let Ok(rows) = query` 两层吞错 | **真缺陷（已修）**：DB 故障时改密/封禁后的会话吊销永久停摆，无日志、无指标、无重试信号 |
| `shared_http/src/session.rs:126` 会话清扫（300s） | 纯内存清理，无错误类型；任务是 detach 的 | **记录（M-low）**：若 panic，任务静默死亡 → 内存只增。建议 supervisor / catch_unwind |
| `cms_assemble_control/src/lib.rs:7732` 浏览量缓冲 flush（60s） | `flush()` 失败时把批次放回 pending（数据不丢），但无日志无退避 | **记录（M-low）**：不会不一致，但长期失败不可见 |
| `processplatform_service_processing/src/lib.rs:4798` 定时任务 ticker | `tick()` 里对 fire 失败 `tracing::warn!` 并保留到下轮重试 | **安全**（有信号 + 重试） |
| `shared_http/src/rate_limit.rs:95` 限流清扫（60s） | `cleanup_in_memory()` 无错误返回 | **安全** |
| 其余 14 处（`shared_db/src/db/mod.rs:871` 黑洞监听、`graceful.rs`、`metrics.rs`、`rate_limit.rs` 测试、`auth/src/password.rs:179` 的 spawn_blocking 由外层 timeout await） | 测试辅助或句柄被 await | **排除**（非生产脱管任务） |

## 2. 修复（最小）

`SessionManager` 新增 `pub(crate) async fn scan_threshold_once(&self) -> Result<usize, AppError>`：
取连接与查询失败都带 `internal_with_source(file:line, err)` 上浮；扫描循环改为

```rust
if let Err(error) = scanner.scan_threshold_once().await {
    tracing::warn!(error = %error, "threshold scan failed; retry next tick");
}
```

注销语义不变（成功路径逐人 `broadcast_logout`），失败时只记录并下轮重试。

## 3. 测试与注入反证

新增 `session::tests::threshold_scan_surfaces_db_failure`：用指向 `127.0.0.1:1` 的池（300ms create timeout）构造 `SessionManager`，断言 `scan_threshold_once()` 返回 `Err`。
GREEN：`test session::tests::threshold_scan_surfaces_db_failure ... ok`

注入反证（把取连接错误改回静默 `return Ok(0)`，随后按 SHA256 还原一致）：

```
thread '…threshold_scan_surfaces_db_failure' panicked:
DB 不可用时必须返回错误而不是静默空转（实际 Ok(0)）
```

## 4. 限制

- 静态扫描 + 人工读代码，不是运行时观测；panic 本身（任务体 unwrap/越界）仍无法被 JoinHandle 丢弃的 detach 任务捕获，只能在 supervisor 层解决（已记录）。
- 未对 cms flush 与会话清扫加改动（记录为 M-low）。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 test -p shared_http` | 194 passed / **2 failed**（`session::tests::t210_null_*` 两条带库用例，本机无 DATABASE_URL） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
