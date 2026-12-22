# DTO 收敛：cms document_cipher 行族（DocumentCipherRow）

- 日期：2026-12-19
- 任务：t565（DTO 收敛下一族）
- crate：`oa4rust/backend/crates/cms_assemble_control`
- 新增：`src/dto/document_cipher_row.rs`（`DocumentCipherRow` + 5 条契约测试）
- 修改：`src/dto/mod.rs`、`src/lib.rs`

## 1. 选型

重扫后核验的候选与结论：

| 候选 | 结论 |
|---|---|
| `x_cms_document_cipher` 5 键族 ×3（本单选中） | 满足门槛（见 §2） |
| organization `permissionsetting` 5 键 ×3 | **不满足**：`_mockdeletetoget` 的 `name/unit_id/creator` 用裸 `get`，另两处用 `Option` → 同族 NULL 读法不一致 |
| organization `unit` 6 键 ×4 | **不满足**：`level/sort` 在不同 handler 里分别是字符串与数字 → 形状不稳定 |
| organization `group` 6 键 ×6 | 已收敛（GroupRow），剩余是有意保留的 NULL 语义例外 |
| `{value}` / `{id,updated}` / `{count,data}` / `{id}` 包装族 | **不满足**：单键包装 / 入参回显 / 计算值，不是行映射 |
| program_center 其余 12 处 | 上一单（t558）后只剩包装、回执与 collect 的混合面 |

## 2. 门槛逐项

- **3 处以上**：恰好 3 处（`document_cipher_publish_content`、
  `document_cipher_publish_content_mockputtopost`、`document_cipher_id_permission_read_person_person`）。
- **映射逐字相同**：三处 `Map::from_iter` 完全一致。
- **SELECT 精确投影**：三处都是
  `SELECT id, doc_id, cipher_text, person_id, create_time::text FROM x_cms_document_cipher WHERE ...`，
  5 列全部被消费（无冗余列）。
- **同族 NULL 读法一致**：`id` / `doc_id` 裸 `get`（NULL panic，保持），
  `cipher_text` / `person_id` / `create_time` 为 `Option<String>` + `unwrap_or_default()`（NULL → `""`）。
- **无计算值 / 无入参回显**：全部来自行。

## 3. 改动

新 DTO（`#[serde(rename_all = "camelCase")]`）：

```rust
pub struct DocumentCipherRow {
    pub id: String, pub doc_id: String, pub cipher_text: String,
    pub person_id: String, pub create_time: String,
}
```

三处映射改为 `serde_json::to_value(DocumentCipherRow::from_row(&row)).expect(...)`；
`lib.rs` 加 `use crate::dto::document_cipher_row::DocumentCipherRow;`。

## 4. RED → GREEN

RED（DTO 已建、handler 未迁移，临时 `#[allow(dead_code)]`）：
`dto_contract_document_cipher_handlers_use_dto ... FAILED`（4 passed / 1 failed）。

GREEN：`test result: ok. 5 passed; 0 failed`。

## 5. 注入反证

把 `from_row` 的 `person_id` 列读成 `create_time`：

```
test ...dto_contract_document_cipher_from_row_columns_match_fields ... FAILED
assertion `left == right` failed
test result: FAILED. 4 passed; 1 failed
```

还原后 `restored_sha256=7D37F8B0BABB5640C8511ACF66C22466F99535EA5186D3FECEB6A953E129081B matches_original=True`。

## 6. survey 前后

| 指标（cms_assemble_control） | 前（t543 后） | 后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 165 | **162** |
| 唯一键集 | 103 | 102 |
| `unused_columns`（cms 门禁快照） | 101 | 101 |

三份 `field_inventory_snapshot.py --check` 全部 0/0/0 且**计数未变**
（surface 685/539/65/174；cms 277/166/101/506；mcp 4/0/0/16）：
脚本能把 `DocumentCipherRow::from_row(&row)` 的序列化面归因回 handler，所以没有像上一单那样出现归因漂移。

## 7. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p cms_assemble_control`（一次性 PG 55473，已删） | 0（lib 413 passed / 4 ignored；集成 1/1/1/2/1 passed） |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 8. 限制

- 收益是复用 3 处（投影已是最小集，无收窄空间）。
- 没有在浏览器里点过页面；契约是源码级 + 编译期断言。
