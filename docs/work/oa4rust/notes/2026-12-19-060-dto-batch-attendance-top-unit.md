# DTO 收敛：attendance topUnit 统计行族（StatisticShowTopUnitRow）

- 日期：2026-12-19
- 任务：t532（DTO backlog 下一 crate）
- crate：`oa4rust/backend/crates/attendance_assemble_control`
- 新增：`src/dto/statistic_show_top_unit_row.rs`（`StatisticShowTopUnitRow` + 5 条契约测试）

## 1. 选型（backlog 已收尾，按密度 × 键集稳定性重扫）

DTO backlog 文档（`docs/work/oa4rust/audits/2026-12-16-002-oa4rust-dto-backlog.md`）早在
2026-12-16 收尾，之后又做了 10 批。本轮重扫 74 个 crate 后：

- `(id, year, month, status)` 族在 `attendance_assemble_control` 中恰好 **3 处**，
  三处映射代码**逐字相同**，均为 `Option<String>` + `unwrap_or_default()`（NULL → `""`）；
- 三处 SELECT 都是同一张表 `x_attendance_statisticshow` 的
  `id, unit_id, year, month, status`，`unit_id` 只用于 WHERE（`unit_id IS NULL`），不被映射消费；
- 无计算值、无入参回显、无 SeaORM Model 混入。

对照同轮其它 Top：`organization_assemble_control` 的 group 6 键族（group 已收敛且剩余是
有意保留的 NULL 语义例外）、`general_assemble_control {value}` / `cms {id,updated}` 等写回执、
`{count,data}` / `{id}` 包装、`processplatform_service_processing` 里被 `row_to_json` 全列消费的
7 键族 —— 都不满足「复用≥3 + 形状稳定 + NULL 语义一致 + 非包装/回显」。

## 2. survey（本 crate）

| 指标 | 迁移前 | 迁移后 |
|---|--:|--:|
| `Map::from_iter` 处数 | 117 | 114 |
| 唯一键集 | 93 | 92 |
| `(id, year, month, status)` 族 | 3 | 0（改走 DTO） |
| 字段清单 `unused_columns`（同脚本版本） | 109 | 109 |

`unused_columns` 不变是预期的：本族没有删列（`unit_id` 被 WHERE 依赖，按口径保留），收益是
「同一形状复用 3 处」。

## 3. 收敛表

| handler | SELECT | DTO 键 | 备注 |
|---|---|---|---|
| `statisticshow_filter_topUnitMonth_list_id_next_count` | `id, unit_id, year, month, status` | id/year/month/status | `year/month` 也在 WHERE/ORDER 里 |
| `statisticshow_filter_topUnitMonth_list_id_prev_count` | 同上 | 同上 | 同上 |
| `statisticshow_topUnit_name_year_month` | 同上 | 同上 | `unit_id` 既在 SELECT 又在 WHERE |

键映射：无重命名（id→id、year→year、month→month、status→status），响应 JSON 逐键不变。

## 4. 不满足门槛的候选（逐条理由）

- `organization_assemble_control` 6 键 group 族（复用 6）：`GroupRow` 已收敛；剩余 6 处是
  **NULL 语义不同**（有的 `id/name` 裸 `get`、有的 `Option`）而有意保留的手写，不硬转。
- `general_assemble_control {value}`（复用 4）、`cms {id,updated}/{id,saved}/{id,created}/{id,deleted}`
  （各 5–7）、`{count,data}`/`{id}` 包装族：**入参回显 / 计算值 / 单键包装**，不是行映射。
- `organization_assemble_control` 5 键 person 族（复用 3）：三处 **NULL 语义不一致**
  （`name` 一处裸 `get`、另两处 `Option`）。
- `organization_assemble_control` 6 键 unit 族（复用 4）：**形状不稳定**（`level`/`sort`
  在不同 handler 里分别是字符串与数字）。
- `processplatform_service_processing` 7 键 work/task 族（复用 2、看似可删 9 列）：
  行被 `row_to_json` 整体序列化，删列会真的丢字段。

## 5. 注入反证

把 `from_row` 里 `status` 读的列改成 `unit_id`：

```
test dto::statistic_show_top_unit_row::dto_contract_tests::dto_contract_top_unit_from_row_columns_match_fields ... FAILED
thread '...' panicked at ...statistic_show_top_unit_row.rs:108:9:
assertion `left == right` failed
test result: FAILED. 4 passed; 1 failed
```

还原后 `restored_sha256=AE3114390D3889981FE9E13A75754AA97EACD23EACDE4261E8A83EB7789B5785 matches_original=True`。

## 6. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0（仅既有 unused dependency 警告） |
| `cargo +1.100.1 clippy -p attendance_assemble_control --all-targets` | 0 |
| `cargo +1.100.1 test -p attendance_assemble_control`（一次性 PG 55468，已删） | 0（lib 249 passed / 15 ignored；集成 2/5/2/3/2/4 passed） |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0（计数未变：685/539/65/174；282/166/101/497；4/0/0/16） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 7. 限制

- 本族是**纯复用**收益（无投影收窄），因为它已经是最小可读列集；`unit_id` 因 WHERE 依赖保留。
- 只做了这一族；本 crate 其余 114 处多为包装、写回执或形状不稳定的异构映射（见 §4）。
- 未在浏览器里点过页面；契约测试是源码级 + 编译期。
