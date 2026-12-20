# C3 收敛 cms `["deleted"]` 族 17 处（t903）

- 日期：2026-12-21
- 任务：t903（attempt 4，`b0e83664-42cc-49a8-9423-7cff6e445fbd`），来源 t901 survey
  `docs/work/oa4rust/notes/2026-12-21-t901-c3-next-survey.md`。
- 纪律：未碰 `.local.keys`，未做任何 git 操作。

## 1. 取证：17 处的写法与语义

`crates/cms_assemble_control/src/lib.rs` 里键集恰为 `["deleted"]`、值为常量
`Value::Bool(true)` 的回执共 17 处：

| 写法 | 数量 | 位置（改前行号） |
|---|---|---|
| 单行 `Map::from_iter([("deleted".to_string(), Value::Bool(true))])`，外层 `Value::Object(...)` | 16 | 563, 3341, 6490, 6921, 8586, 9390, 9573, 9890, 10016, 10080, 10174, 10229, 10331, 10400, 11282, 12123 |
| 多行 tuple（`(\n "deleted".to_string(),\n Value::Bool(true),\n)`），外层 `Value::Object(...)` | 1 | 502–505（`delete_by_id`） |

语义全部是删除回执：`soft_delete_by_id` 软删、`DELETE FROM ...` 硬删或
appdict/字段删除成功后的 `{"deleted": true}`。无行来源、无 NULL 分支、无计算列。

**排除的近似项**（不是本族）：

- `lib.rs:539-540`：同 map 里还有 `count`（受影响行数）。
- `lib.rs:2292`、`5805`、`5828`、`9468`、`11488`：`deleted` 的值是
  `Value::Number(affected)`（受影响行数），不是布尔常量。
- `lib.rs:2758-2761`：map 里还有 `docId` / `fieldName`。
- `lib.rs:1015`、`1067`、`1119`、`1171`、`1223`：值是 `Value::Bool(deleted)`，
  来自 `shared::crud_delete` 的返回值（计算值，不是常量 true）。

## 2. 新 DTO

新增 `crates/cms_assemble_control/src/dto/deleted_row.rs`：

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct DeletedRow {
    pub deleted: bool,
}
```

- 无 `from_row`：这些 handler 没有查询行，值是常量。
- 注释写明 t885 口径：handler 里必须保留字面量 `DeletedRow { deleted: true }`，
  字段清单工具只把字面量构造计入键；改成方法调用会让这些 handler 从快照里消失。
- 在 `dto/mod.rs` 注册，`lib.rs` 引入
  `use crate::dto::deleted_row::DeletedRow;`。

## 3. 批量替换

用容忍空白的正则（单行/多行、逗号与空格任意）匹配整个
`Value::Object(Map::from_iter([...]))` 表达式，替换为：

```rust
serde_json::to_value(DeletedRow { deleted: true }).expect("DeletedRow 必须可序列化")
```

- 第一次匹配 1 处（多行形式），修正正则里 `]` 与 `Value::Object` 闭括号之间的
  可选逗号后匹配剩余 16 处；最终 17 处全部替换，旧模式 0 处残留。
- 外层信封（`ActionResult::success` / `Json`）保持不变，响应 JSON 逐键不变：
  仍是 `{"deleted": true}`（`DeletedRow` 只有一个布尔字段）。

**`delete_by_id` 特例**：该 helper 无调用方（本身带 `#[allow(dead_code)]`），
返回类型从 `Result<Value, AppError>` 改为 `Result<Json<DeletedRow>, AppError>`，
函数体为 `Ok(Json(DeletedRow { deleted: true }))`。原因：字段清单工具只对签名里
含 `Json` / `ActionResult` 的函数按 DTO 字面量计键；只改字面量而不含这两个词时
该 handler 会整条从快照里消失。响应体仍是 `{"deleted": true}`，只是多了 `Json`
包装（仅影响 content-type）。

## 4. 契约测试

`deleted_row.rs` 内 3 条：

1. `deleted_row_serializes_exactly_one_bool_key`：serde 键恰好一个 `deleted`、
   值为布尔 `true`、形状稳定。
2. `deleted_row_default_is_false_bool`：默认值是布尔 `false` 而不是 `null`。
3. `deleted_row_used_exactly_once_per_handler`：全文件
   `DeletedRow { deleted: true }` 字面量总数 == 17；逐个 handler（用比
   `contract::function_body` 更严的本地 `handler_body`，非 pub helper 也在下一个
   函数处截断）断言恰好 1 次、且没有残留 `"deleted".to_string()` 手写映射。

## 5. 注入反证

把其中一处 `DeletedRow { deleted: true }` 改成 `false`：

- 只 `deleted_row_used_exactly_once_per_handler` 变红（`2 passed; 1 failed`），
  原文：`assertion left == right failed: lib.rs 里 DeletedRow 字面量总数必须与 FAMILY 一致（防止漏列/多列 handler）`。
- 还原后 SHA256 与注入前一致：
  `B34B5C23CF7B20C15FE00B275035D68A5E98C3F3D90E12A43042FA4E54077F70`。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo check --workspace --all-targets` | exit 0 |
| `cargo test -p cms_assemble_control`（带库） | exit 0：lib 416 passed / 4 ignored；各集成目标 0 failed |
| `python scripts/field_inventory_snapshot.py --check`（surface） | exit 0，无漂移 |
| `... --check --crate cms_assemble_control` | exit 0，无漂移 |
| `... --check --crate mcp_server` | exit 0，无漂移 |
| `node scripts/check-docs-integrity.mjs` | exit 0，失效 0（tracked 7616） |

- 带库说明：用一个临时 PostgreSQL 16 容器，先建 `schema_migrations` 表，再按文件名
  顺序应用 `migrations/` 下 126 条正向迁移（跳过 `*_rollback.sql` 与 `archive/`），
  与 `shared_db::migrate` 的口径一致；`DATABASE_URL` 指向该库（本地 dummy 凭据）。
  测试结束后已停止容器。
- 未跑 `cargo test --workspace`：Windows 宿主链接 printpdf 会失败（仓库 README
  已记载，判据以 CI Ubuntu 为准）；目标 crate 已带库完整跑过。
- 另：`attendance_assemble_control` 快照存在与本单无关的既有漂移
  （`v2_shift_get` 的 select/unused 列），本单只改 cms，未处理。
