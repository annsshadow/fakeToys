# DTO 收敛：program_center 的 application 行族（ApplicationRow）

- 日期：2026-12-19
- 任务：t552（DTO 收敛下一族，与 t532/t543 同纪律）
- crate：`oa4rust/backend/crates/program_center_core_entity`（此前**没有** `dto/` 目录）
- 新增：`src/dto/mod.rs`、`src/dto/application_row.rs`（`ApplicationRow` + 5 条契约测试）

## 1. 选型

重扫后满足「形状稳定 × 复用≥3 × NULL 语义一致」的多键族里，本 crate 有 **5 个族各 ×3**
（`application` / `agent` / `script` / `invoke` / `structure`），是键集最集中的未拆分 crate，
且符合任务「优先尚未有 dto/ 目录」的指引。本轮只拆一个：**application**
（`application_list` / `application_create` / `application_update` 三处逐字相同；
`application_delete` 是 `{id}` 回执，不属行族）。

其它候选仍不满足门槛的理由：organization group 6 键（已收敛 + NULL 语义例外）、
`{value}` / `{id,updated}` 等包装与回执、person 5 键（NULL 不一致）、unit 6 键（形状不稳）、
service_processing 7 键（`row_to_json` 全列消费）。

## 2. 数据源是 SeaORM Model，不是裸 SQL Row

`Entity::find()` 取实体全列，没有可手写的 SELECT 投影，因此契约测试按本仓 SeaORM DTO 的既有口径改写
（并在模块 doc 里写明）：

| 任务模板要求 | 本族的等价断言 |
|---|---|
| serde 键 == SELECT 别名 | serde 键 == `KEYS` 常量（= legacy 手写 Map 的键集），且三处调用的**接收者**正确（`m` / `&model` / `&updated`） |
| from_row 列 == 字段 | `from_model` 读的模型字段 == DTO 字段（snake_case） |
| NULL 逐字段 | 7 个字段都是实体里非 Option 的 `String` → 默认序列化为 `""` |
| 每 handler 恰 1 次 | 三个 handler 各恰好 1 次 `ApplicationRow::from_model` |
| （额外）实体覆盖 | DTO 字段 == 实体全部业务列（排除只在 WHERE 用的 `deleted_at`） |

## 3. DTO

```rust
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub sub_category: String,   // JSON: subCategory
    pub version: String,
    pub publisher: String,
    pub creator_person: String, // JSON: creatorPerson
}
```

`from_model(m: &Model)` 逐字段 `.clone()`；三处映射改为
`serde_json::to_value(ApplicationRow::from_model(...)).expect("ApplicationRow 必须可序列化")`。
`lib.rs` 加 `pub mod dto;`，`handlers/application.rs` 加
`use crate::dto::application_row::ApplicationRow;`。

## 4. RED → GREEN

RED（DTO 已建、handler 未迁移，临时 `#[allow(dead_code)]`）：

```
test ...dto_contract_application_handlers_use_dto ... FAILED
assertion `left == right` failed
```

GREEN：5 条契约测试全过（`5 passed; 0 failed`）。

## 5. survey 前后

| 指标（program_center_core_entity） | 前 | 后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 27 | 24 |
| 唯一键集 | 9 | 8 |
| 字段清单 `handlers` | 24 | 22 |
| `serialized_keys` | 24 | 21 |
| `unbacked_keys` | 113 | 92 |
| `unparsed` | 9 | 11 |
| `unused_columns` | 0 | 0 |

说明（不夸大）：`unbacked_keys −21`、`serialized_keys −3`、`unparsed +2`、`handlers −2`
是**工具归因**变化 —— 手写 Map 变成 `serde_json::to_value(Dto::from_model(..))` 后，
脚本在 handler 处看不到逐字面量的序列化键，于是这些面记到 unparsed。
**响应形状没有变**（键集与取值逐字段相同，由 5 条契约测试钉住）；没有把它当成“契约变好”。

## 6. 注入反证

`from_model` 里把 `sub_category: m.sub_category.clone()` 改成 `m.category.clone()`：

```
test ...dto_contract_application_from_model_fields_match ... FAILED
test ...dto_contract_application_covers_entity_columns ... FAILED
assertion `left == right` failed: from_model 读的字段必须与 DTO 字段一致
assertion `left == right` failed: DTO 字段必须覆盖实体全部业务列（不含 deleted_at）
```

还原后 `restored_sha256=124C8B6F5734DBC73D5ED592A496E7533241C9C6D406FED97F3B52914084C5D1 matches_original=True`。

## 7. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p program_center_core_entity`（一次性 PG 55471，已删） | 0（lib 30 passed） |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 8. 限制

- 没有做 `select_only` 收窄：SeaORM 取部分列要 `FromQueryResult`/局部模型，属改结构，本轮只做无损搬迁。
- 其余 4 个族（agent/script/invoke/structure）留待后续。
