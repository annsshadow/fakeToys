# 写方法假成功第二批：v2/list/create 分页族核对（t446）

- 日期：2026-12-19
- 来源：`docs/work/oa4rust/notes/2026-12-19-030-write-method-routes-audit.md`（t437 §3 30 条）与 `2026-12-19-031-write-method-fake-success-batch1.md`（t440 已收 7 条）
- 范围：只读核对 `oa4rust/backend/crates/processplatform_assemble_surface`（本单未改产品代码）

## 1. t437 §3 剩余的条目

t437 的 30 条里，t440 收了 6 行（涉及 7 个 handler），剩下的是**同一族**：

| 端点族（POST） | handler | file:line |
|---|---|---|
| `/read/v2/list/create/{id}/{next,prev}/{count}` | read_v2_list_create_id_next_count / _prev_count | `read.rs:686` / `:708` |
| `/readcompleted/v2/list/create/{id}/{next,prev}/{count}` | readcompleted_v2_list_create_id_* | `readcompleted.rs:653` / `:675` |
| `/review/v2/list/create/{id}/{next,prev}/{count}` | review_v2_list_create_id_* | `review.rs:273` / `:295` |
| `/task/v2/list/create/{id}/{next,prev}/{count}` | task_v2_list_create_id_* | `task.rs:749` / `:771` |
| `/taskcompleted/v2/list/create/{id}/{next,prev}/{count}` | taskcompleted_v2_list_create_id_* | `taskcompleted.rs:729` / `:751` |

共 **10 个 handler**（每族 next/prev 各一，路由有多种形态）。

## 2. 逐个核对

以 `read.rs:686-727` 为样本（其余四族同型，逐文件同构）：

```rust
pub async fn read_v2_list_create_id_next_count(pool, Path((id, _count))) -> ... {
    let rows = client.query(
        "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_READ WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
        &[&id]).await?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}
```

- **不是「假成功」**：它真的查库并返回真实行，只是聚合在 POST 下（`list/create` 是分页列表，语义是读）。
- **前端无调用方**：`v2/list/create` 在 `oa4rust/frontend` 全量（排除 node_modules/dist）**0 命中**。
- **同 crate 有真实的列表实现**：`read_v2_list_create_paging_page_size_size_core`（`read.rs:682` 调用）等分页 core。
- **缺会话/归属门**：handler 只取 `pool + Path`，匿名即可按 id 读到 `PP_C_READ` 等表的行（与 t437 审计同类）。

## 3. 判定：不属于 (a)/(b)/(c) 任一支，需产品/安全拍板（本单未强改）

- 不是 (a)「无真实实现」：它们本身就是真实 SELECT，没有可委托的「更真」实现。
- 不是 (b)「全仓无真实实现 → 501」：把真实列表接口改成 501 会打断未知调用方（SDK 直连路径的用户）。
- 也不是 (c)「无业务语义」：列表有真实业务含义。

**真正的缺口是缺会话门/归属过滤（IDOR 面）**，这属于行为变更，需要拍板方向：

1. 加 `u4_require_session` + 归属收窄（推荐：读是合法的，只是要登录并只看自己的）；
2. 或按 (b) 会话门 + 501（放弃这些兼容路径）；
3. 或不动（视为 legacy 兼容面，仅记录）。

## 4. 若拍板后的可证伪验收（带库）

- 匿名请求 → 401（现在：200 + 别人的行）。
- 登录非属主 → 403 或空列表（按拍板方向）。
- 属主 → 200 且只含自己的行。
- 注入：把 `u4_require_session` 去掉 → 上述 401 断言精确变红。
- 门禁：`cargo check --all-targets`、`fmt --check`、`clippy --all-targets`、`field_inventory --check`、一次性 PG16 定向测试。

## 5. 本单实际产出与限制

- 只读核对完成；**没有改代码**：本族 10 个 handler 的处置需要上面第 3 节的方向拍板，硬改任一支都会违背「宁缺毋滥」或打断兼容面。
- 因此本单**未能产出**「一条委托类 + 一条 501 类」的红→绿：剩余条目全部归同一族，且两支都不合适。这不是漏做，而是核对后的结论。
- 未跑 cargo/clippy/带库测试（无代码改动）；`node scripts/check-docs-integrity.mjs` exit 0。
