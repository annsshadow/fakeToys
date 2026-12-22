# DTO 收敛：program_center 剩余四族（agent / script / invoke / structure）

- 日期：2026-12-19
- 任务：t558（续 t552，同一 crate）
- crate：`oa4rust/backend/crates/program_center_core_entity`
- 新增：`src/dto/{agent_row,script_row,invoke_row,structure_row,contract_support}.rs`
- 修改：`src/dto/mod.rs`、`src/handlers/{agent,script,invoke,structure}.rs`

## 1. 逐族核验（四族全部满足门槛）

三处映射的形状（键与读法）在每族内逐字相同，`delete` 的单键回执不算行族。

| 族 | JSON 键 | 模型字段 | 实体列 | 备注 |
|---|---|---|---|---|
| agent | id,name,type,alias,description,validated,enable,cron（8） | id,name,alias,description,validated,enable,cron（7） | 同 7 + deleted_at | `type` 是常量 `"agent"`，不是列；`validated`/`enable` 是 bool |
| script | id,name,alias,validated,creatorPerson（5） | id,name,alias,validated,creator_person（5） | 同 5 + deleted_at | `validated` bool |
| invoke | id,name,alias,category,validated,creatorPerson（6） | id,name,alias,category,validated,creator_person（6） | 同 6 + deleted_at | `validated` bool |
| structure | id,name,type,storage,length,description（6） | id,name,extension,storage,length,description（6） | 同 6 + deleted_at | `type` ← `extension.unwrap_or_default()`；`length` ← `Option<i64>.unwrap_or(0)` → JSON 数字 |

门槛逐项：形状稳定（三处逐字相同）✓；精确投影/等价口径（实体全列，DTO 覆盖全部业务列）✓；
复用 ≥3（各 3 处）✓；NULL 语义一致（同族三处同一读法）✓。

## 2. 改动

- 每族一个 DTO + `from_model`，字段名保持 legacy 驼峰（`#[serde(rename_all = "camelCase")]`，
  `type` 单独 rename）。
- handler 里 12 处 `Value::Object(Map::from_iter([...]))` 改为
  `serde_json::to_value(Dto::from_model(...)).expect("... 必须可序列化")`，
  接收者分别是 `m` / `&model` / `&updated`。
- 新增 `dto/contract_support.rs`（`#[cfg(test)]`）：四族共用的契约工具
  （`handler_body`、`json_keys`、`from_model_fields`、`entity_columns`、
  `assert_one_from_model_per_handler`），避免四份复制。

## 3. 契约测试（沿用 t552 的等价口径）

每族 5 条：KEYS 常量 == serde 键；`from_model` 读的模型字段 == 字段常量；DTO 字段 == 实体业务列
（排除 `deleted_at`）；NULL 逐字段（含 `structure.length` 必须是 JSON 数字、`agent.type` 常量来源）；
每处 handler 恰 1 次且接收者正确。

**RED（迁移前）**：四个族的 `..._handlers_use_dto` 全红，原文如
`assertion left == right failed: agent_list: 必须恰好调用 1 次 AgentRow::from_model(m)`。

**GREEN（迁移后）**：`test result: ok. 25 passed; 0 failed`。

## 4. 注入反证

把 `StructureRow::from_model` 的 `extension` 读成 `storage`：

```
test ...dto_contract_structure_from_model_fields ... FAILED
assertion `left == right` failed
test result: FAILED. 4 passed; 1 failed
```

还原后 `restored_sha256=6A5891E6DF5CD461E33DEDB01E3732FD98E3A77FCDF4A19F85CBF24A9122C893 matches_original=True`。

## 5. survey 前后

| 指标（program_center_core_entity） | 前（t552 后，note 063） | 后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 24 | **12** |
| 唯一键集 | 8 | **4** |
| `unused_columns`（本 crate 私有快照） | 0 | 0 |

本 crate 不在三份门禁快照里，故用私有快照对比；三份门禁快照全部 `--check` 0/0/0
（surface 685/539/65/174；cms 277/166/101/506；mcp 4/0/0/16，均未变）。

## 6. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 test -p program_center_core_entity`（一次性 PG 55472，已删） | 0（lib 50 passed） |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 7. 限制

- 未做 `select_only` 收窄（SeaORM 取部分列需 `FromQueryResult`/局部模型，属改结构）。
- `dto/application_row.rs`（t552）仍用自己的测试工具；本轮没有回头改它（避免动已绿的判据）。
- 本 crate 剩余 12 处 `Map::from_iter` 是 `{count,data}` 包装、`{id}` 回执与 collect 的混合面，不在行族门槛内。
