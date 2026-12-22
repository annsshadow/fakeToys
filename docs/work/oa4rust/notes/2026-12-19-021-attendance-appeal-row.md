# attendance 申诉行族 DTO 收敛（AppealRow）

- 日期：2026-12-18（工作树取证时间）
- 任务：t403（DTO backlog 第 9 批）
- crate：`oa4rust/backend/crates/attendance_assemble_control`
- 新增：`src/dto/appeal_row.rs`（`AppealRow` + 5 条契约测试）

## 1. 选型：队列已尽，按「密度 × 键集稳定性」重挑

`docs/work/oa4rust/audits/2026-12-16-002-oa4rust-dto-backlog.md` 的队列在 2026-12-16 已收尾
（「DTO 收敛线关闭」），之后又做了 8 批（t338/t346/t350/t356/t363 等）。
本轮重新扫描全 backend 的 `Map::from_iter` 族，候选里唯一同时满足
「复用 ≥3 + SELECT 有可删列 + 形状稳定 + NULL 语义一致」的是本族：

- `(id, personId, status)` 3 处，且两处 SELECT 里有从未被消费的 `creator`；
- 同 crate 其它高频族要么已收敛过，要么形状不稳定（`level`/`sort` 在不同 handler 里分别是字符串与数字），
  要么只是 `{count,data}` / `{id}` 这类 ActionResult 包装（不可无损转换）。

## 2. survey（本 crate）

| 指标 | 迁移前 | 迁移后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 122 | 119 |
| 唯一键集 | 95 | 94 |
| `(id, personId, status)` 族 | 3 | 0（改走 DTO） |
| 字段清单 `unused_columns`（同脚本版本） | 115 | 113 |

## 3. 收敛表

| handler | SELECT 原投影 | 收敛后 | 删除列 |
|---|---|---|---|
| `attendanceappealInfo_filter_list_id_next_count` | `id, person_id, appeal_status, creator, create_time` | `id, person_id, appeal_status, create_time` | `creator` |
| `attendanceappealInfo_filter_list_id_prev_count` | 同上 | 同上 | `creator` |
| `attendanceappealInfo_manager_list_id_next_count` | 同上 | 不变（`creator` 在 WHERE 里：`creator = $2`） | 无 |

DTO 键集：`{id, personId, status}`（`appeal_status` → JSON 键 `status`，legacy 重命名）。

保留理由：

- `create_time` 是 keyset 游标的排序键（`keyset_next_where` / `ks.order_by` 生成 WHERE 与 ORDER BY），三处都保留；
- `manager` 一处 WHERE 有 `creator = 'manager'`，故该处 `creator` 保留；
- 同 crate 的 `attendanceappealInfo_id` 是 4 键（多 `creator`），形状不同，不在本族内。

## 4. 契约测试（`dto/appeal_row.rs`）

1. `dto_contract_appeal_fields_match_select`：serde 键 == SELECT 别名。
   唯一的重命名 `appeal_status → status` 在比对前显式归一，并单独断言"必须有 appeal_status"；
   辅助列用归一化名 `createTime` / `creator` 标注。
2. `dto_contract_appeal_projection_narrowed`：next/prev 的投影恰为 3 个 DTO 列 + `create_time`，不得再含 `creator`。
3. `dto_contract_appeal_from_row_columns_match_fields`：`from_row` 只读 `id/person_id/appeal_status`。
4. `dto_contract_appeal_null_semantics`：3 字段 NULL → `""`，并有 `Option::None → null` 的回归保护。
5. `dto_contract_appeal_handlers_use_dto`：每个 handler 恰好 1 次 `from_row`，且无手写 `personId`/`status` 键。

## 5. RED → GREEN 原文

迁移前（DTO 与测试已加、handler 未迁移）：

```
---- dto::appeal_row::dto_contract_tests::dto_contract_appeal_projection_narrowed stdout ----
attendanceappealInfo_filter_list_id_next_count: SELECT 仍投影未被消费的 creator，收窄收益丢失：["id", "person_id", "appeal_status", "creator", "create_time"]

---- dto::appeal_row::dto_contract_tests::dto_contract_appeal_handlers_use_dto stdout ----
assertion `left == right` failed: attendanceappealInfo_filter_list_id_next_count: 目标 handler 必须恰好调用 1 次 AppealRow::from_row
  left: 0
 right: 1
test result: FAILED. 2 passed; 3 failed;
```

迁移后：

```
test dto::appeal_row::dto_contract_tests::dto_contract_appeal_fields_match_select ... ok
test dto::appeal_row::dto_contract_tests::dto_contract_appeal_from_row_columns_match_fields ... ok
test dto::appeal_row::dto_contract_tests::dto_contract_appeal_handlers_use_dto ... ok
test dto::appeal_row::dto_contract_tests::dto_contract_appeal_null_semantics ... ok
test dto::appeal_row::dto_contract_tests::dto_contract_appeal_projection_narrowed ... ok
test result: ok. 5 passed; 0 failed;
```

## 6. 门禁（exit code）

| 命令 | 退出码 |
|---|---|
| `cargo +1.100.1 check -p attendance_assemble_control --all-targets` | 0 |
| `cargo +1.100.1 test -p attendance_assemble_control`（带一次性 PG，跑完已删） | 0（lib 239 passed / 15 ignored；integration 各套件全 ok） |
| `cargo +1.100.1 fmt --check` | 0 |
| `python scripts/field_inventory_snapshot.py --check`（默认 / cms / mcp 三份） | 0 / 0 / 0 |
| `cd oa4rust && pnpm test`（全量 vitest） | 0（347 files / 2627 tests passed） |

无库时 `tests/detail_person_scope.rs` 会因连接被拒失败（`ConnectionRefused`），属环境原因，带库后 2 passed。

## 7. 生成物

本改动不动路由/端点，`openapi` / `parity` / `mcp` 生成物无漂移（三份字段清单 --check 全 0）。

## 8. 限制

- 只收敛了这一族；本 crate 其余 119 处 `Map::from_iter` 多为 ActionResult 包装、写回执或形状不稳定的异构映射。
- 契约测试里 `appeal_status → status` 的重命名是 legacy 契约，若将来统一改成 `appealStatus`，需要同时改前端与测试。
