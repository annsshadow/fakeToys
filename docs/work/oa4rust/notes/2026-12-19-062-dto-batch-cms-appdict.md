# DTO 收敛：cms surface appdict 行族（AppDictRow）

- 日期：2026-12-19
- 任务：t543（DTO 收敛下一族，与 t532 同纪律）
- crate：`oa4rust/backend/crates/cms_assemble_control`
- 新增：`src/dto/app_dict_row.rs`（`AppDictRow` + 5 条契约测试）

## 1. 选型

重扫各 crate 的 `Map::from_iter` 后，满足「形状稳定 × SELECT 精确投影 × 复用≥3 × NULL 语义一致」的是
`x_cms_surface_appdict` 的 7 键行：

- 唯一手写点：`appdict_row_to_value`（`src/lib.rs`）；
- 消费方 3 个：`appdict_data_get`（共用读 helper，被
  `searchfilter_list_publish_filter_category_categoryId` 等多个分支调用）、
  `anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag`、
  `anonymous_surface_appdict_list_appInfo_appInfoFlag`；
- 三处 SELECT 完全相同：`id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text`。

其它候选仍不满足：organization group 6 键（已收敛 + NULL 语义例外）、`{value}` / `{id,updated}` 等包装与回执、
person 5 键（NULL 语义不一致）、unit 6 键（形状不稳定）、service_processing 7 键（`row_to_json` 全列消费）。

## 2. DTO 与 NULL 语义（逐字段）

| JSON 键 | 字段 | 列 | 读法 |
|---|---|---|---|
| id | id | id | 裸 `get`（NULL panic，保持） |
| appInfoFlag | app_info_flag | app_info_flag | 裸 `get` |
| appDictFlag | app_dict_flag | app_dict_flag | 裸 `get` |
| pathLevels | path_levels | path_levels | `Option<Vec<String>>` → `[]` |
| dataValue | data_value | data_value | `Option<String>` → `""` |
| creator | creator | creator | `Option<String>` → `""` |
| createTime | create_time | create_time | `Option<String>` → `""` |

无重命名之外的类型变化；响应 JSON 逐键不变。

## 3. 迁移

`appdict_row_to_value` 的函数体改为：

```rust
fn appdict_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    serde_json::to_value(AppDictRow::from_row(row)).expect("AppDictRow 必须可序列化")
}
```

调用点（3 处）一个不改。`lib.rs` 顶部按本 crate 风格加
`use crate::dto::app_dict_row::AppDictRow;`（`dto/mod.rs` 只声明模块，不 re-export）。

## 4. 契约测试

1. `dto_contract_app_dict_fields_match_select`：serde 键 == 三处 SELECT 别名（SQL 用 `\` 续行时，
   测试侧把续行归一成空格——与其它 DTO 契约同法，不改 SQL）。
2. `dto_contract_app_dict_projection_is_stable`：三处投影恰好 7 列。
3. `dto_contract_app_dict_from_row_columns_match_fields`。
4. `dto_contract_app_dict_null_semantics`：default 值逐字段断言 + helper 必须走 `from_row`。
5. `dto_contract_app_dict_handlers_use_dto`：`from_row` 全仓仅 1 次；3 个直接消费点各命中 1 次；
   `searchfilter_...` 经 `appdict_data_get` 消费（≥1 次，多分支）。

RED（DTO 已建、helper 未迁移）：4 failed / 1 passed，含
`helper 必须改走 AppDictRow::from_row` 与 `from_row 只应在 helper 里出现一次（left: 0, right: 1）`。
GREEN：5 passed。

## 5. survey 前后

| 指标（cms_assemble_control） | 前 | 后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 166 | 165 |
| 唯一键集 | 103 | 103 |
| `unused_columns` | 101 | 101 |
| 字段清单 `handlers` | 282 | 277 |
| 字段清单 `unparsed` | 497 | 506 |
| `selects` / `serialized_keys` / `unbacked_keys` | 166 / 131 / 238 | 166 / 131 / 238 |

`handlers −5`、`unparsed +9` 的解释：helper 里的内联 `Map::from_iter` 变成了
`serde_json::to_value(AppDictRow::from_row(row))`，字段清单脚本在 helper 处不再能归因「序列化键/row 读取」，
于是这些面从 handler 记到 unparsed。**响应形状没有变**（DTO 键与列一一对应，由 5 条契约测试与逐字段 NULL 断言钉住）；
`unused_columns` 不变也说明没有新增未消费列。cms 快照已 `--write` 重钉，三份 `--check` 均 0。

## 6. 注入反证

把 `from_row` 的 `data_value` 读成 `creator`：

```
test dto::app_dict_row::dto_contract_tests::dto_contract_app_dict_from_row_columns_match_fields ... FAILED
assertion `left == right` failed
test result: FAILED. 4 passed; 1 failed
```

还原后 `restored_sha256=A748CCEEC289B8C7FF2459F14F3B522EA21948D77894A0C1AE494B60D5C6D998 matches_original=True`。

## 7. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p cms_assemble_control`（一次性 PG 55470，已删） | 0（lib 408 passed / 4 ignored；集成 1/1/1/2/1 passed） |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 8. 限制

- 收益是「一个 DTO 服务 3 个消费点」，不是 3 份手抄映射的合并；键集总数不变（该 7 键形状唯一）。
- 字段清单的 handler/unparsed 迁移是工具归因变化，不是运行时变化；如需让工具重新看见，需要在脚本里支持
  `serde_json::to_value(Dto::from_row(..))` 的跨函数归因（不在本单）。
