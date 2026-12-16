# attendance_assemble_control 行映射审计与 DTO 收敛说明（t59）

## 选择理由

backlog 优先队列第 7 位（前 6 个 crate 已完成）。逐处读源码统计：`src/lib.rs` 原有 169 处 `Map::from_iter` / 108 键集，全部来自裸 SQL `Row`（`row.get::<_, Option<String>>(col).unwrap_or_default()`），有明确 SELECT 投影列与 NULL→"" 语义，符合 `from_row` 收敛条件。

按「形状稳定 × SELECT 精确 × 复用≥3」门槛选出 4 族（全部 4 字段 NULL→""，严格复刻旧语义）：

| 键集（serde camelCase） | 处数 | DTO | SELECT 列 |
|---|---:|---|---|
| `{date,id,personId,status}` | 12 | `AttendanceDetailRow` | id, person_id, date, status |
| `{id,status,workDate}` | 5 | `StatisticDayRow` | id, work_date, status |
| `{id,month,status,unitId,year}` | 4 | `StatisticMonthRow` | id, unit_id, year, month, status |
| `{createTime,creator,id,personId,unitId}` | 3 | `AttendanceAdminRow` | id, person_id, unit_id, creator, create_time |

## 已转换（1 模块 / 4 DTO / 24 处）

新建 `src/dto/{mod.rs,contract.rs,attendance_detail_row.rs,statistic_day_row.rs,statistic_month_row.rs,attendance_admin_row.rs}`，`lib.rs` 增 `mod dto;` 与 4 个 DTO 的 `use`。逐处把 `Value::Object(Map::from_iter([...]))` 改为 `serde_json::to_value(DTO::from_row(row)).expect(...)`；值表达式与旧代码逐字段一致（4 字段均 `row.get::<_,Option<String>>().unwrap_or_default()`），JSON 键名/键序/形状不变。两个空态分支也用 DTO 构造（`mobilepreview` 用 `AttendanceDetailRow { id, person_id, date, status }` 显式填请求值，`attendanceadmin_list_all` 用 `AttendanceAdminRow::default()`），保证与正常分支同形状。24 处 = 22 处 `from_row` + 2 处空态构造。

契约测试三项 × 4 DTO = 12 项：① serde 键 == 每个目标函数数据 SELECT 别名（`assert_fields_match_aliases`）；② `from_row` 读取列 == DTO 字段（`row_get_columns` 精确比对）；③ 逐字段 NULL 语义（`assert_legacy_null_semantics` + 全默认值 `json!` 等值断言）。

## 已收窄 SELECT 投影（6 处）

这 6 处 DTO 只序列化 4/3 列，但 SELECT 多取了 `unit_id`（仅在 WHERE 用作过滤，未被序列化）。确认函数体内无任何 `row.get("unit_id")`、无 DISTINCT/GROUP BY/UNION、无动态 SELECT 后收窄：

- `attendancedetail_filter_list_topUnit`：`SELECT id, person_id, date, status, unit_id` → 去掉 `unit_id`。
- `statisticshow_filter_topUnitDay_list_id_next_count` / `_prev_count` / `statisticshow_topUnit_day_name_year_month` / `statisticshow_unit_day_topUnit_name_date` / `statisticshow_unit_day_name_year_month`：`SELECT id, unit_id, work_date, status` → 去掉 `unit_id`。

另 `attendancedetail_mobile_filter_list_page_page_count_count` 的 `SELECT id, person_id, date, status, unit_id, file_id, create_time` 是 `format!` 动态 SELECT（投影含 WHERE/LIMIT 占位），按任务口径不动动态 SELECT，保留原样。

## 保留手写（逐类理由）

剩余 145 处 `Map::from_iter` 均不符合「行映射 DTO」门槛，分类保留：

1. **异构聚合/统计对象**：`v2_my_statistic` 的 `{person,month,detailByStatus,recordCount}`、`{detailDeleted,syncRecordDeleted}`、`{status,count}` 等，值为 Number/Array/Bool 与字符串混合，非行映射；一个函数内多分支形状各异，无法统一为单一 DTO。
2. **写操作状态/结果对象**：`{id,deleted}`（delete 系列）、`{value:true,syncId}`、`{value:true,rowsRecalculated}`、`{id,created/saved}`、`{count,data}`（列表包装）等，值为 Bool/Number 或入参回显，与行 DTO 语义不同，复用建 DTO 收益极低。
3. **异构行映射**：`ddqy_sync_list` / `workplace_id` / `v2_groupschedule_post` / `v2_mobile_pre_check` 等，各分支键集不同、含 `try_get` 降级、裸 `row.get`（无 NULL 兜底）、`i64` 计数等，NULL 语义不统一，强行合并会改变行为；逐条键集复用均 < 3。
4. **单处行映射**：各 `*_list_all` / `*_id` / `*_filter_list_*`（attendanceappealInfo / attendanceemployeeconfig / attendanceschedulesetting / attendanceselfholiday / attendancesetting / attendancestatisticalcycle / attendancestatisticrequirelog / attendanceworkdayconfig / statisticshow_personMonth 等）形状虽稳定但每族仅 1 处，不满足复用≥3，暂无收敛收益。
5. **create 回显 / 计算值**：`*_create` 系列回显请求入参、`selfholidaysimple_docId_docId` 的 `from_str::<Value>` 解析值、`statistic_do` 的多源聚合，均非 SELECT 行直映射。

## 指标与验证

字段清单 `--check` 前后一致：`handlers=557, selects=541, serialized_keys=81, unbacked_keys=103, unused_columns=328, unparsed=7`，无需 `--write`。响应 JSON 形状、键名、键序完全不变。

门禁：`cargo +1.100.1 fmt -p attendance_assemble_control` / `check --all-targets` / `clippy --all-targets -- -D warnings` / 字段清单 `--check` 全绿。本机该 crate 可链接测试：`cargo test -p attendance_assemble_control --lib` ⇒ 195 passed / 0 failed / 15 ignored；其中 12 个 DTO 契约测试全部通过（`dto::` 过滤 12 passed）。
