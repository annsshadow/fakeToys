# C3 收敛 cms `["id"]` 族 6 处（t917）

- 日期：2026-12-21
- 任务：t917（attempt 2，`49c2095a-f85d-415d-ac5e-ede196fb57b9`），来源 t901 survey
  `docs/work/oa4rust/notes/2026-12-21-t901-c3-next-survey.md`。
- 纪律：未碰 `.local.keys`，未做任何 git 操作。

## 1. 取证：6 处的键集与值来源

`crates/cms_assemble_control/src/lib.rs` 中键集恰为 `["id"]` 的 6 处：

| # | survey 行号 | 改前行号 | handler 名 | id 来源 |
|---|---|---|---|---|
| 1 | 7503 | 7504 | `input_create_impl` | 服务端生成（`INSERT INTO x_cms_appinfo ... &[&id, &alias]`） |
| 2 | 7529 | 7530 | `input_cover_impl` | 服务端生成（同表 upsert） |
| 3 | 10055 | 10055 | `templateform_u2_create` | 服务端生成（`INSERT INTO x_cms_templateform`） |
| 4 | 10119 | 10120 | `view_u2_create` | 服务端生成（`INSERT INTO x_cms_view...`） |
| 5 | 10204 | 10204 | `viewcategory_u2_create` | 服务端生成（`INSERT INTO x_cms_viewcategory`） |
| 6 | 11224 | 11225 | `design_appdict_create_u3` | 服务端生成（`INSERT INTO x_cms_surface_appdict`） |

- 6 处都是 INSERT 成功后的创建回执：`id` 是服务端生成的 String，值为
  `Value::String(id)`；不是 SELECT 行字段，也没有时间字段（无 NULL 行语义）。
- 键集逐字一致，形状与 processplatform 的 `IdRow` 相同：`{"id": "<id>"}`。

## 2. 为什么不在 cms 侧复用 processplatform 的 IdRow

- `crates/processplatform_assemble_surface/src/lib.rs`：`mod dto;`（私有）。
- `crates/processplatform_assemble_surface/src/dto/mod.rs`：
  `pub(crate) mod id_row;`（crate 内可见）。
- `crates/cms_assemble_control/Cargo.toml` 没有依赖该 crate；
  `shared` / `shared_db` / `shared_http` / `shared_testkit` 也没有这个 DTO。

要复用就得先放宽别家 crate 的可见性、再给 cms 加一个重依赖，只为一个字段的
DTO 不划算，也超出本单范围。因此 cms 侧建同形独立 DTO，注释里写明原因。

## 3. 新 DTO

`crates/cms_assemble_control/src/dto/id_row.rs`：

```rust
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdRow {
    pub id: String,
}
```

- 无 `from_row`：没有查询行。
- handler 里保留字面量 `IdRow { id }`（t885 口径：字段清单工具只把字面量构造
  计入键；改成方法调用会让 handler 从快照里消失）。
- 已在 `dto/mod.rs` 注册，`lib.rs` 引入 `use crate::dto::id_row::IdRow;`。

## 4. handler 替换

6 处

```rust
Ok(Json(ActionResult::success(Value::Object(
    serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
))))
```

统一替换为

```rust
Ok(Json(ActionResult::success(serde_json::to_value(
    IdRow { id },
)
.expect("IdRow 必须可序列化"))))
```

外层信封不变，响应 JSON 逐键不变：仍是 `{"id":"<id>"}`。

## 5. 契约测试

`id_row.rs` 内 4 条：

1. `id_row_serializes_exactly_one_key_id`：serde 键恰好 `id` 且为字符串；
   `serialized_keys` 与之一致。
2. `id_row_default_is_empty_string_not_null`：默认值是空串而不是 `null`。
3. `id_row_used_exactly_once_per_handler`：全文件 `IdRow {` 字面量总数 == 6；
   逐个 handler 恰 1 次，且无残留 `"id".to_string()` 手写映射。
4. `id_row_literal_passes_handler_id`：每一处字面量内部必须恰好是 `id`
   （不允许改成常量/别的表达式）。

## 6. 注入反证

把一处 `IdRow { id }` 改成 `IdRow { id: String::new() }`：

- 只有 `id_row_literal_passes_handler_id` 变红（`3 passed; 1 failed`），原文：
  `assertion left == right failed: 第 1 处 IdRow 字面量必须原样回传 id，实际是：id: String::new()`
- 还原后 SHA256 与注入前一致：
  `D36254ACA18C4D13FC9C513DBBF71B58274D79AD9973FC7BCF429F5AC3658231`。

## 7. 门禁

| 命令 | 结果 |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo check --workspace --all-targets` | exit 0 |
| `cargo test -p cms_assemble_control`（带库） | exit 0：lib 424 passed / 4 ignored；各集成目标 0 failed |
| `python scripts/field_inventory_snapshot.py --check`（surface） | exit 0，零漂移 |
| `... --check --crate cms_assemble_control` | exit 0，零漂移 |
| `... --check --crate mcp_server` | exit 0，零漂移 |
| `node scripts/check-docs-integrity.mjs` | exit 0，失效 0（tracked 7629） |

- 带库说明：临时 PostgreSQL 16 容器，先建 `schema_migrations` 表，再按文件名顺序
  应用 `migrations/` 下 126 条正向迁移（跳过 `*_rollback.sql` 与 `archive/`），与
  `shared_db::migrate` 口径一致；`DATABASE_URL` 指向该库（本地 dummy 凭据），测试
  后已停止并删除容器。
- 未跑 `cargo test --workspace`：Windows 宿主链接 printpdf 失败（README 已记载，
  判据以 CI Ubuntu 为准）；目标 crate 已带库完整跑过。
