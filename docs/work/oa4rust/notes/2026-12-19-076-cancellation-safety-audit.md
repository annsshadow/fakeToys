# 请求取消安全性审计：客户端断开 / 超时后的半完成副作用（t622）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/*/src`
- 结论：**未确认到「取消后留下不可恢复不一致」的具体缺陷；零代码改动**（本 note 之外未写仓库）。系统性的 M 级风险与后续建议见 §4。

## 1. 超时层（确实会让 handler 半途被 drop）

`shared_http/src/middleware/timeout.rs:58` 用 `tower_http::timeout::TimeoutLayer` 包在 router 上；客户端断开时 axum 也会 drop handler future。所以「future 被取消」是真实存在的路径。

## 2. 扫描（脚本，事务体与 handler 体）

- 全部路由 handler 中，先用 SQL 字面量统计「多写」的函数：**86 个**，其中 **60 个**没有 `transaction()`。
- 但逐个读代码后发现，多数「多写」是**互斥分支**，每个请求只执行一条：
  - `update_file_entity`（file_assemble_control/lib.rs:642）：`if has_name && has_path … else if …` 链，每请求恰好一条 UPDATE。
  - `recycle_id_delete`（:3399）：文件域或文档域二选一，每请求恰好一条 DELETE。
- 真正的多步顺序写在事务里的居多（`task_complete`、`work_delete`、`person_reserve_delete`、`work_start`、`task_transfer` 等 26 个）。

## 3. 判据核对

- **事务内多写**：取消时 tx 未 commit → PG 回滚 → 无残留（`task_complete` / `work_delete` / `work_v3_retract_body` 等）。
- **单条 autocommit 写**：取消要么没发出去、要么已提交，不存在「一半」。
- **外部副作用**（LDAP/短信/webhook/文件）出现在写之前的位点：LDAP 登录（`ldap` crate）是读侧；短信网关发送在 `personal/regist.rs`，先发后写库（发码失败不会写库，反过来「发出去了但本地失败」只是多一条验证码记录，可重试）。
- 未发现「外部副作用已发生但本地未记」且不可恢复的确定案例。

## 4. 系统性风险（记录，未修）

1. **60 个无事务的多写 handler 里仍有可能是顺序写**（本轮只核实了 2 个是互斥分支，未穷举 60 个全部）。在 TimeoutLayer 下，若某个 handler 真是「先写 A 再写 B」，超时会留下 A。建议后续：把这 60 个逐个定性，真顺序写的包进 `transaction()`。
2. **detach 的后台任务不受取消保护**（见 t618 note 075）。
3. 客户端超时 vs 服务端继续跑：服务端 future 在客户端断开时被 drop，但在 `spawn_blocking`（bcrypt 等）里的工作无法取消 - 它们本身无共享状态写，安全。

## 5. 未做的验证（如实）

- 没有写「可取消 future 先 poll 一半再 drop」的测试：本轮没有确认到需要修的具体 handler，测试没有对象（不造假）。
- 未跑并发压测。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

无代码改动，未起一次性 PG。未碰 `.local.keys`，未 git add/commit/push。
