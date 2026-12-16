# general_assemble_control 行映射审计与 DTO 收敛说明（t61）

## 审计口径

按 backlog（2026-12-16-002）继续 DTO 收敛。对 `src/lib.rs` 全量扫描 `serde_json::Map::from_iter`：

- 共 62 处 `Map::from_iter`，分布在 55 个函数。
- 其中 **31 处是 SELECT 行映射**（25 个函数，含 `row.get` / `row_to_json` 取值）；其余 31 处是写操作结果对象或动态对象（无 `Row`、无 NULL→"" 语义）。
- 行映射按 JSON 键集分组，只有两个族复用 ≥3 且 SELECT 精确、形状稳定、NULL 语义一致，符合「最小 DTO」收敛门槛。

## 已转换（2 个 DTO / 8 处）

| DTO | 键集（9/6 键） | 处数 | SELECT 投影 | NULL 语义 |
|---|---|---:|---|---|
| `AreaRow` | id / name / parentId / level / province / city / district / creator / createTime | 5 | `SELECT id, name, parent_id, level, province, city, district, creator, create_time FROM x_general_assemble_area ...`（5 处逐字一致，仅 WHERE/ORDER 不同） | 9 字段全部 NULL→"" |
| `InvoiceRow` | id / name / flag / status / creator / createTime | 3 | `SELECT id, name, flag, status, creator, create_time FROM x_general_assemble_invoice ...`（3 处逐字一致） | 6 字段全部 NULL→"" |

- `AreaRow` 覆盖：`area_list`、`area_list_province_province`、`area_list_province_province_city_city`、`area_list_province_province_city_city_district_district`、`area_get`。
- `InvoiceRow` 覆盖：`invoice_download_flag_flag`、`invoice_get_id`、`invoice_list_paging_page_size_size`。
- `from_row` 严格复刻旧语义：所有字段 `row.get::<_, Option<String>>(col).unwrap_or_default()`（NULL→""，无裸 get）。SELECT 投影本就精确（列数 == DTO 字段数），无需再收窄。
- `area_get` / `invoice_*` 的 `None` 分支保持 `ActionResult::error(...)` 不变，只替换 `Some(row)` / 列表映射体内的 JSON 构造。
- 契约测试（`dto_contract_*`，6 个）覆盖三项：① serde 键 == SELECT 别名（逐函数）；② `from_row` 读列 == DTO 字段；③ 逐字段 NULL→""（含 `assert_legacy_null_semantics` 与完整 JSON 断言）。

## 保留手写（逐条理由）

### A. 行映射但复用 <3（不建 DTO）

- `attendscope_list` / `attendscope_get`（×2，5 键 `{createTime,creator,id,name,unitId}`）：仅 2 处，复用不足；两处 SELECT 相同，若日后出现第 3 个同族点可再收敛。
- `generalfile_download_flag_flag` / `generalfile_flag_flag`（×2，6 键 `{createTime,creator,flag,id,name,size}`）：仅 2 处；另有 `generalfile_flag_flag_binary_base64`（7 键，多 `content`）与这两个形状不同，不能并入同一 DTO。
- `worktime_*` 族：`worktime_indefinedholiday_date` / `worktime_isholiday_date`（×2，3 键 `{date,indefined,isHoliday}`）、`worktime_indefinedworkday_date` / `worktime_isworkday_date`（×2，3 键 `{date,indefined,isWorkday}`）、`worktime_isworktime_date`（1 键族 `{date,indefined,isWorktime}`）、`worktime_forwarddays_start_start_days_days`（8 键）、`worktime_forwardminutes_start_start_minutes_minutes`（6 键）——每个键集复用 1–2 次；且部分字段为计算值（由入参日期/分钟数推导，非纯列直读），建 DTO 无复用收益且会混淆「列直读」与「计算值」语义。
- 单处行映射族（各 1 处）：`get_general_control_status`、`general_control_list`、`get_module_permissions`、`ecnet_check`、`excel_excelName_excelName`、`excel_excelName_excelName_sheetList`、`excel_result_flag`、`generalfile_flag_flag_binary_base64`、`office_html_to_word_result_flag`、`qrcode_list`、`qrcode_get`、`securityclearance_get`。键集各异、复用=1，不满足 ≥3 门槛。

### B. 非行映射（写结果 / 动态对象，31 处）

- 写操作结果 `{id}` / `{deleted,id}` / `{value}` / `{id,message}` 等：`general_control_create/save/delete`、`attendscope_create/save/delete`、`area_create/update/delete`、`excel_upload(_with_url)`、`invoice_create/delete/update_*`、`invoice_upload(_for_create/_with_url)`、`office_html_to_word`、`qrcode_*`、`securityclearance_*`、`upgrade_*` 等——值来自 `uuid`、`rows_affected`、请求体回显或固定布尔，无 `Row`、无 SELECT、无 NULL 语义，不属于行映射 DTO 收敛范围。
- `get_general_control_status` 的第二个 `Map::from_iter`（错误态对象）、`worktime_minutesofworkday`（单值计算返回）：键集动态或为标量计算结果，保留手写。

## 指标

- 字段清单 `--check` 前后一致：`field-inventory: OK (handlers=557, selects=541, serialized_keys=81, unbacked_keys=103, unused_columns=328, unparsed=7)`——无需 `--write`，`unused_columns` 未上升。
- 响应 JSON 形状、键名、键序完全不变（DTO 的 serde rename 与手写键一一对应；`serde_json::Map` 的 BTreeMap 排序口径与 `to_value` 一致）。
- 本轮只改 `oa4rust/backend/crates/general_assemble_control/` 下的 `src/lib.rs`、`src/dto/`、`DTO_CONVERSION_NOTES.md`（含临时扫描脚本 `oa4rust/backend/_t61_*.py`，收尾时删除；未 git add/commit/push）。
