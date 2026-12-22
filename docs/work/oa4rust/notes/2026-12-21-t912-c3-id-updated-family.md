# C3 收敛 cms `["id","updated"]` 族 7 处（t912）

- 日期：2026-12-21
- 任务：t912（attempt 2，`a0e4637f-de7e-42e1-850a-4ad413c22912`），来源 t901 survey
  `docs/work/oa4rust/notes/2026-12-21-t901-c3-next-survey.md` 第 2 行。
- 纪律：未碰 `.local.keys`，未做任何 git 操作。

## 1. 取证：7 处的键集与值来源

`crates/cms_assemble_control/src/lib.rs` 中键集恰为 `["id","updated"]` 的 7 处
（t903 之前的 survey 行号 → 本次改前行号）：

| # | survey 行号 | 改前行号 | handler 名 |
|---|---|---|---|
| 1 | 8682 | 8685 | `document_u2_update` |
| 2 | 9543 | 9547 | `file_u2_update` |
| 3 | 9986 | 9992 | `script_u2_update` |
| 4 | 10152 | 10160 | `view_u2_update` |
| 5 | 10309 | 10319 | `viewfieldconfig_u2_update` |
| 6 | 11265 | 11277 | `design_appdict_update_u3` |
| 7 | （survey 省略号） | 12113 | `file_update_u3` |

值来源（逐处核对）：

- `id`：7 个 handler 的签名都是
  `axum::extract::Path(id): axum::extract::Path<String>`，即**路径参数**；值恒为
  `Value::String(id)`。
- `updated`：**常量** `Value::Bool(true)`，表示写操作已生效；不是时间字段，也不是
  行字段（survey 写的「布尔/时间」是形状猜测，实测只有布尔）。
- 没有 SELECT 行参与构造。更新语句用的是 `UPDATE ... WHERE id = $1`，但回执不读
  行；`affected == 0` 时提前返回 `ActionResult::error(...)`。

**结论：族内一致，但不是行 DTO。** 按任务要求 1 先取证后，`from_row（严格按
SELECT 列）` 在这里没有可读的列；硬写一个 `from_row` 只能从行里编造两列，属于
伪实现。因此本族收敛为「DTO + 字面量构造」，不提供 `from_row`。

## 2. 新 DTO

`crates/cms_assemble_control/src/dto/id_updated.rs`：

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IdUpdated {
    pub id: String,
    pub updated: bool,
}
```

- 无 `from_row`：上述取证结论写在模块注释里。
- 无构造函数：handler 里必须保留字面量 `IdUpdated { id, updated: true }`，字段
  清单工具只把字面量构造计入键（t885 口径）；改成方法调用会让这些 handler 从
  快照里整条消失。
- 已在 `dto/mod.rs` 注册，`lib.rs` 引入 `use crate::dto::id_updated::IdUpdated;`。

## 3. handler 替换

7 处

```rust
Ok(Json(ActionResult::success(Value::Object(
    serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("updated".to_string(), Value::Bool(true)),
    ]),
))))
```

统一替换为

```rust
Ok(Json(ActionResult::success(serde_json::to_value(
    IdUpdated { id, updated: true },
)
.expect("IdUpdated 必须可序列化"))))
```

外层信封不变，响应 JSON 逐键不变：仍是 `{"id":"<id>","updated":true}`。

**未纳入本族**（键集不同，保持原样）：

- `lib.rs:222`：`updated` + `config`。
- `lib.rs:2711`、`2927`：`docId` + `fieldName` + `updated`。
- `lib.rs:9217`、`11174`：`updated` 是受影响行数 `Value::Number`（另一个键分别是
  `categoryId`、`docId`）。

## 4. 契约测试

`id_updated.rs` 内 4 条：

1. `id_updated_serializes_exactly_two_keys`：serde 键恰好 `id`/`updated`，`id` 是
   字符串、`updated` 是布尔；`serialized_keys` 与之一致。
2. `id_updated_false_stays_bool`：`false` 序列化为布尔 `false` 而不是 `null`。
3. `id_updated_used_exactly_once_per_handler`：全文件 `IdUpdated {` 字面量总数
   == 7；逐个 handler 恰 1 次，且无残留 `"updated".to_string()` 手写映射。
4. `id_updated_always_reports_true`：每一处字面量都报告 `updated: true`，没有
   `updated: false`（写回执只在成功路径产生）。

## 5. 注入反证

把一处 `IdUpdated { id, updated: true }` 改成 `updated: false`：

- 只有 `id_updated_always_reports_true` 变红（`3 passed; 1 failed`），原文
  `panicked at crates\cms_assemble_control\src\dto\id_updated.rs:126`。
- 还原后 SHA256 与注入前一致：
  `0D5DBAE37DE1B9566B6A289237F10662CDCE5AF1CDB0A8A6003D4222247C8109`。

注意：第一次还原后用 `Copy-Item` 覆盖，文件 mtime 回到旧值，cargo 增量缓存误判
「未变化」，带库全量跑时仍用注入过的 `include_str!` 内容报 1 failed；把文件 mtime
刷新后同一 SHA 下 4 passed，随后重跑带库全量全绿。SHA 证明内容从未不同。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo check --workspace --all-targets` | exit 0 |
| `cargo test -p cms_assemble_control`（带库） | exit 0：lib 420 passed / 4 ignored；各集成目标 0 failed |
| `python scripts/field_inventory_snapshot.py --check`（surface） | exit 0，零漂移 |
| `... --check --crate cms_assemble_control` | exit 0，零漂移 |
| `... --check --crate mcp_server` | exit 0，零漂移 |
| `node scripts/check-docs-integrity.mjs` | exit 0，失效 0（tracked 7623） |

- 带库说明：临时 PostgreSQL 16 容器，先建 `schema_migrations` 表，再按文件名顺序
  应用 `migrations/` 下 126 条正向迁移（跳过 `*_rollback.sql` 与 `archive/`），与
  `shared_db::migrate` 口径一致；`DATABASE_URL` 指向该库（本地 dummy 凭据），测试
  后已停止并删除容器。
- 未跑 `cargo test --workspace`：Windows 宿主链接 printpdf 失败（README 已记载，
  判据以 CI Ubuntu 为准）；目标 crate 已带库完整跑过。
