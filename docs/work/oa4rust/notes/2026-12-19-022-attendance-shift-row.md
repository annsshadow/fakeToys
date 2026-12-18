# attendance 班次行族 DTO 收敛（ShiftRow，第 10 批）

- 日期：2026-12-18（工作树取证时间）
- 任务：t408
- crate：`oa4rust/backend/crates/attendance_assemble_control`
- 新增：`src/dto/shift_row.rs`（`ShiftRow` + 5 条契约测试）

## 1. 选型：Top 候选与理由

DTO backlog 文档已收尾，本轮重扫全 backend 的 `Map::from_iter`（74 个 crate，按 `(键集, row.get 列集)` 分组），
Top 候选与判定：

| 候选族 | 复用 | 可删列 | 判定 |
|---|--:|--:|---|
| organization_assemble_control `{id,name,unitId,type,creator,createTime}` | 6 | group_id | **排除**：GroupRow 已收敛，剩余 6 处是 NULL 语义不同、有意保留手写的例外 |
| general_assemble_control `{value}` | 4 | id | **排除**：`{value}` 是单键回执（计算值/入参回显），不满足「无计算值/无回显」 |
| `{id,updated}` / `{id,saved}` / `{id,deleted}` / `{deleted}`（cms、file 等） | 5–20 | 0 | **排除**：写回执/状态对象，非行映射 |
| `{count,data}` / `{id}`（organization_core、program_center 等） | 4–6 | 0 | **排除**：ActionResult 包装 |
| process_express `{credential,count}` | 6 | 0 | **排除**：入参回显 + 计算值（SELECT 是 COUNT(*)） |
| attendance_assemble_control `{id,shiftName,onDutyTime,offDutyTime,workTime,serialNo}` | 2 | **4** | **选中**：②③④ 全满足，① 只有 2 |

诚实说明：**没有任何剩余族同时满足 ①（复用≥3）与 ②（可删列）**。所有复用 ≥3 的族要么已收敛过，
要么是包装/回执（被 ④ 排除），要么 NULL 语义不一致（organization unit 族的 level/sort 在不同 handler
里分别是字符串与数字）。在「宁缺毋滥」与「必须带真实收益」之间，本轮选了唯一有真实收窄的族，
并在此写明它只满足 3/4 条。

file:line（迁移前）：

- `v2_shift_get`：`attendance_assemble_control/src/lib.rs:5544`（SELECT）、`:5553-5588`（映射）
- `v2_shift_list_page_size`：`attendance_assemble_control/src/lib.rs:5698`（SELECT）、`:5711-5746`（映射）

## 2. 键映射表（旧 → 新）

无重命名，逐字段一一对应：

| 旧手写 JSON 键 | DTO 字段 | 列 | 读取方式 |
|---|---|---|---|
| id | id | id | 裸 `row.get`（NULL panic，保持） |
| shiftName | shiftName | shift_name | `Option<String>` → `""` |
| onDutyTime | onDutyTime | on_duty_time | `Option<String>` → `""` |
| offDutyTime | offDutyTime | off_duty_time | `Option<String>` → `""` |
| workTime | workTime | work_time | `Option<i32>` → `0`（JSON number） |
| serialNo | serialNo | serial_no | `Option<i64>` → `0`（JSON number） |

响应 JSON 的键与值类型逐字段不变。

## 3. 收敛表

| handler | SELECT 原投影 | 收敛后 | 删除列 |
|---|---|---|---|
| `v2_shift_get` | `id, shift_name, on_duty_time, off_duty_time, work_time, serial_no, properties_json, operator, create_time, update_time` | `id, shift_name, on_duty_time, off_duty_time, work_time, serial_no` | `properties_json`、`operator`、`create_time`、`update_time` |
| `v2_shift_list_page_size` | 已经是 6 列 | 不变 | 无（只换映射） |

## 4. 删列前的读取点确认（全文件）

在 `lib.rs` 全文搜 `"<列名>"`：

| 列 | 全文命中 | 在 `v2_shift_get` 内 |
|---|--:|---|
| properties_json | 0 | 0 |
| operator | 0 | 0 |
| create_time | 12 | 0（都在其它查询） |
| update_time | 1 | 0（其它查询） |

`v2_shift_get` 的 WHERE 只有 `id = $1`，无 ORDER BY、无 JOIN、无回调消费方。

## 5. 契约测试（`dto/shift_row.rs`）

1. `dto_contract_shift_fields_match_select`：serde 键 == SELECT 别名（两处）。
2. `dto_contract_shift_projection_narrowed`：两处投影都恰好 6 列，不得再含上述 4 列。
3. `dto_contract_shift_from_row_columns_match_fields`：from_row 只读 6 列。
4. `dto_contract_shift_null_semantics`：文本 NULL→`""`、数值 NULL→0 且仍是 number。
5. `dto_contract_shift_handlers_use_dto`：每个 handler 恰好 1 次 `from_row`，无手写 camelCase 残留。

## 6. RED → GREEN 原文

迁移 1/2 处（list 已迁移、get 未迁移）时：

```
v2_shift_get: SELECT 仍投影未被消费的 properties_json，收窄收益丢失：["id", "shift_name", "on_duty_time", "off_duty_time", "work_time", "serial_no", "properties_json", "operator", "create_time", ""]
assertion `left == right` failed: v2_shift_get: 目标 handler 必须恰好调用 1 次 ShiftRow::from_row
  left: 0
 right: 1
test result: FAILED. 2 passed; 3 failed;
```

迁移后：

```
test dto::shift_row::dto_contract_tests::dto_contract_shift_fields_match_select ... ok
test dto::shift_row::dto_contract_tests::dto_contract_shift_from_row_columns_match_fields ... ok
test dto::shift_row::dto_contract_tests::dto_contract_shift_handlers_use_dto ... ok
test dto::shift_row::dto_contract_tests::dto_contract_shift_null_semantics ... ok
test dto::shift_row::dto_contract_tests::dto_contract_shift_projection_narrowed ... ok
test result: ok. 5 passed; 0 failed;
```

## 7. 注入反证（字节级还原）

把 `properties_json` 加回 `v2_shift_get` 的 SELECT：

```
original_sha256=EA281915D347275F85D90361E403A091D23BF3C57BB98BA6342C9653B073116B
v2_shift_get: SELECT 仍投影未被消费的 properties_json，收窄收益丢失：["id", "shift_name", "on_duty_time", "off_duty_time", "work_time", "serial_no", "properties_json"]
test result: FAILED. 0 passed; 1 failed;
```

还原后：

```
restored_sha256=EA281915D347275F85D90361E403A091D23BF3C57BB98BA6342C9653B073116B
matches_original=True
test result: ok. 5 passed; 0 failed;
```

## 8. 门禁（exit code）

| 命令 | 退出码 |
|---|---|
| `cargo +1.100.1 check -p attendance_assemble_control --all-targets` | 0 |
| `cargo +1.100.1 test -p attendance_assemble_control`（一次性 PG 55461，跑完已删） | 0（lib 244 passed / 15 ignored；集成套件全 ok） |
| `cargo +1.100.1 fmt --check` | 0 |
| `python scripts/field_inventory_snapshot.py --check`（默认 / cms / mcp） | 0 / 0 / 0（unused_columns 65 / 101 / 0，未变） |

本 crate 的 `unused_columns`（同一脚本版本，HEAD 归档 vs 当前）：**113 → 109（−4）**，
`v2_shift_get` 的 unused 从 `['create_time','operator','properties_json','update_time']` 变为 `[]`。

生成物：本改动不增删路由，openapi / parity / mcp 生成物无漂移。

## 9. 限制

- ① 复用数只有 2（见 §1 的诚实说明）。
- 只覆盖这一族；本 crate 其余 117 处 `Map::from_iter` 多为包装、回执或语义不稳定的异构映射。
- `create_time` 等列仍存在于其它查询，本批只删 `v2_shift_get` 的投影。
