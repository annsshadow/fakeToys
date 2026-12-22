# DTO 收敛：file_core_entity 的 file_file 6 键摘要行（FileSummaryRow）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t580（DTO 收敛下一族，门槛同 t565/t573）
- crate：`oa4rust/backend/crates/file_core_entity`（此前没有 `dto/` 目录）
- 新增：`src/dto/mod.rs`、`src/dto/file_summary_row.rs`（`FileSummaryRow` + 5 条契约测试）
- 修改：`src/lib.rs`（3 处映射 + 导入 + `pub mod dto;`）

## 1. 选型与门槛

选中 `file_file` 的 6 键摘要行，恰好 3 处映射（接收者两处 `m`、一处 `model`），
覆盖 `file_list` / 附件列表 / `file_create` 回显。

| 门槛 | 本族 |
|---|---|
| ≥3 处 | 3 处 ✓ |
| 映射逐字相同 | 语义逐字相同（`m` / `m` / `model` 只是接收者名不同）✓ |
| SELECT 列全消费 | 数据源是 SeaORM `Model`，实体全列由 `Entity::find()` 取；本端点消费 6 列 ✓（其余 5 列见 §2） |
| 同族 NULL 读法一致 | `extension` 三处都是 `Option<String>.unwrap_or_default()`；`length` 三处都是非 Option `i64` ✓ |
| 无计算值 / 入参回显 | 全部来自模型行 ✓ |

被排除的候选（逐条理由）：

| 候选 | 理由 |
|---|---|
| `jpush_core_entity` device 4 键 ×3 | **映射形状不同**：一处 `try_get::<String>("", "platform")`、一处 `m.platform.clone()`、一处来自局部变量（`id`/`user_id`/`platform`/`token`）的回显 → 既不「逐字相同」也含入参回显 |
| organization `permissionsetting` 5 键 ×3 | 同族 NULL 读法不一致（`_mockdeletetoget` 裸读 vs 另两处 `Option`），统一会改行为 → 按任务要求继续排除 |
| organization `unit` 6 键 ×4 | `level`/`sort` 在不同 handler 里分别是字符串与数字 → 形状不稳定 |
| organization `group` 6 键 ×6 | 已收敛 |
| `{value}` / `{id,updated}` / `{count,data}` / `{id}` 包装族 | 单键包装、入参回显、计算值 → 非行映射 |

## 2. 实体列与「已声明不暴露列」

`file_file` 实体 11 列：`id, name, person, reference_id, reference_type, extension, length,
mime_type, create_time, update_time, deleted_at`。

本端点响应只含 6 列；其余 5 列（`reference_id`、`mime_type`、`create_time`、`update_time`、
`deleted_at`）**不在响应里**（历史契约，本轮不改）。
契约断言不是「任意子集」，而是：

```
entity_columns == DTO 字段 ∪ UNMAPPED（后者逐列写死在测试里）
```

这样若实体新增列（或 DTO 漏读一列），测试必红。

## 3. 命名（t573 教训）

先在全 backend 的 `struct <Type>` 里查是否与既有类型互为子串：`FileSummaryRow` 没有任何
包含/被包含关系（`FileRow`、`FileInfoRow` 等都不是它的子串，反之亦然）。
不用 `FileCardRow` 之类与既有 `PersonCardRow` 同后缀的名字。

## 4. 改动

新 DTO（`#[serde(rename_all = "camelCase")]`）：

```rust
pub struct FileSummaryRow {
    pub id: String, pub name: String, pub person: String,
    pub reference_type: String, pub extension: String, pub length: i64,
}
```

`from_model`：4 个字符串 clone、`extension.clone().unwrap_or_default()`、`length` 直读。
三处映射改为 `serde_json::to_value(FileSummaryRow::from_model(...)).expect(...)`。

## 5. RED → GREEN

RED（DTO 已建、handler 未迁移，临时 `#[allow(dead_code)]`）：
`dto_contract_file_summary_handlers_use_dto ... FAILED`（4 passed / 1 failed）。

GREEN：`test result: ok. 5 passed; 0 failed`。

## 6. 注入反证

把 `from_model` 的 `extension` 读成 `mime_type`：

```
test ...dto_contract_file_summary_covers_mapped_entity_columns ... FAILED
test ...dto_contract_file_summary_from_model_fields ... FAILED
assertion `left == right` failed
test result: FAILED
```

还原后 `restored_sha256=3FA599B2774FF29647131799900A63A48732A38D12A19BDEC4853F011FD70CA6 matches_original=True`。

## 7. survey 前后

| 指标（file_core_entity） | 前 | 后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 8 | 5 |
| 唯一键集 | 4 | 3 |

三份 `field_inventory_snapshot.py --check` 全部 0/0/0 且计数未变
（surface 685/539/65/174；cms 277/166/101/506；mcp 4/0/0/16）。

## 8. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p file_core_entity`（一次性 PG 55475，已删） | 0（41 passed） |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 9. 限制

- 没有做 `select_only` 收窄（SeaORM 取部分列需 `FromQueryResult`/局部模型，属改结构）。
- 未在浏览器实点页面。
