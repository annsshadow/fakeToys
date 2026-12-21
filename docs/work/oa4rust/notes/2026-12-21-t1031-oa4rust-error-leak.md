# oa4rust 错误响应泄漏审计（t1031）

- 日期：2026-12-21
- 范围：`oa4rust/backend/crates/shared_db/src/error.rs`（唯一改动）

## 1. 取证：错误出口

| 出口 | 位置 | 行为 |
|---|---|---|
| `AppError::into_response` | `shared_db/src/error.rs:176-230+` | 变体 → (HTTP 状态, prompt 异常类名)；5xx 写日志（method/path/trace_id/error/source） |
| 响应体 message | `error.rs:139-145` `response_message()` | **改前**：仅 `InternalWithSource` 洗成 "internal server error"，其余用 `to_string()` |
| 日志 source | `error.rs:123-131` `source_for_log()` | `Database`/`InternalAnyhow`/`InternalWithSource` 的原文（含 SQL）**只进日志** |

## 2. 判定表

| 判据 | 结论 | 依据 |
|---|---|---|
| 500 含 SQL/表名/driver 原文 | **真缺陷（已修）** | `Database` 的 Display 是 `database error: {0}`，`InternalAnyhow` 是 `internal error: {0}`；改前它们直接成为响应 message |
| 500 含文件路径/堆栈 | 否 | `InternalWithSource` 早已固定文案；路径只在日志 |
| 400 未带字段名 | 约定一致 | `BadRequest(String)` 由 handler 写具体原因（如 "month must be 1-12"），语义在调用点保证 |
| 401/403/404 混淆 | 约定一致 | 401 = 未认证、403 = 已认证无权限、404 = 资源不存在，枚举一一对应（`:195-201`） |
| 内部错误码与 HTTP 状态不一致 | 约定一致 | 5xx 一律 `ExceptionInternal`；`Unavailable`/`MissingConfig` 是 503 且刻意带上下文（部署问题） |

## 3. 修复（最小）

`response_message()` 现在把 `InternalWithSource | Database | InternalAnyhow | Internal` 全部固定为 `internal server error`；详细内容仍走 `source_for_log` 进日志。`Unavailable`/`MissingConfig`（503，部署可定位）保持不变。

## 4. 测试与注入反证

新增 `#[cfg(test)] mod t1031_error_leak_tests`：`AppError::InternalAnyhow(anyhow!("SQL: SELECT secret FROM x_person WHERE id = 1"))` 与 `AppError::Database(sqlx::Error::RowNotFound)` 的 `response_message()` 不得含 `x_person`/`SELECT`/driver 原文，且等于固定文案。

- GREEN：`test error::t1031_error_leak_tests::internal_errors_do_not_leak_sql_or_driver_text ... ok`
- **注入反证**（把 Database/InternalAnyhow 还原成 `to_string()`，SHA256 还原一致）：
```
thread '…t1031_error_leak_tests::internal_errors_do_not_leak_sql_or_driver_text' panicked at …error.rs:443:
不得泄漏表名: internal error: SQL: SELECT secret FROM x_person WHERE id = 1
test result: FAILED. 0 passed; 1 failed
```

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 test -p shared_db t1031`（无库用例） | 0（1 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |
