# organization_assemble_control 行映射审计与 DTO 收敛说明（t89）

## 选择理由

backlog（2026-12-16-002）虽把本 crate 标为「已处理」，但复核发现 `src/dto/` 仅含 `role.rs` + `contract.rs`，身份行族（来自 `x_org_identity` / `x_org_duty` 的六键映射）从未处理、也无放弃记录。该族满足三条件：复用高（23 处）、SELECT 投影精确（固定 6 列 `id, name, unit_id, identity_id, creator, create_time::text`，无冗余列可收窄）、NULL 语义一致（22 处完全相同）。故本轮选它收敛。

括号平衡解析全 crate `Map::from_iter` 块共 82 处，其中身份形状（`identityId` 键）23 处。逐块规范化（去空白）比对：22 处逐字一致，1 处 NULL 语义不同（见保留项）。

身份行键集（6 键）：`{id, name, unitId, identityId, creator, createTime}`。

## 已转换（1 DTO / 22 处）

新建 `src/dto/identity.rs` 定义 `IdentityRow`（`#[serde(rename_all = "camelCase")]`），`dto/mod.rs` 注册 `pub(crate) mod identity;`，`lib.rs` 增 `use crate::dto::identity::IdentityRow;`。22 处 `Value::Object(Map::from_iter([...]))` 统一替换为 `serde_json::to_value(IdentityRow::from_row(row)).expect("IdentityRow 必须可序列化")`。

SELECT 投影已是最小六列（动态 `WHERE`/`ORDER BY` 用 `format!`，但投影列固定），无需收窄。`from_row` 逐列严格复刻 legacy NULL 语义：

- `id` / `name`：裸 `row.get`（NULL → panic，与旧代码一致）；
- `unit_id` / `identity_id` / `creator` / `create_time`：`row.get::<_, Option<String>>(...).unwrap_or_default()`（NULL → `""`）。

JSON 键名、键序、值与旧手写完全一致，形状不变。

已转换的 22 个 handler：`identity_list_like_mockputtopost`、`identity_list_like_pinyin`、`identity_list_like_pinyin_mockputtopost`、`identity_list_pinyininitial`、`identity_list_pinyininitial_mockputtopost`、`identity_flag`、`identity_flag_mockputtopost`、`unitduty_flag`、`unitduty_update_member`、`unitduty_list_flag_prev_count`、`unitduty_list_flag_next_count`、`unitduty_list_unit_unitFlag`、`unitduty_list_name_name`、`unitduty_list_like`、`unitduty_list_identity_identityFlag`、`identity_list_flag_unitduty_name_unitDutyName`、`identity_list_flag_prev_count`、`identity_list_flag_next_count`、`identity_list_unitduty_name_unitDutyName`、`identity_list_unit_unitFlag`、`identity_list_person_personFlag`、`identity_list_like`。

## 保留手写（逐条理由）

### `identity_flag_mockdeletetoget`（1 处，lib.rs 原 L1723 附近）

该函数对 `unitId` 与 `creator` 也用裸 `row.get`（NULL → panic），而其余 22 处对这两列用 `Option<String> + unwrap_or_default`（NULL → `""`）。NULL 语义不同，若强行套 `IdentityRow` 会把「NULL 崩溃」悄悄改成「NULL→空串」，属行为变化。故保留原手写映射，与 `role.rs` 对 `role_flag_mockdeletetoget` 的既有处理一致。契约测试不覆盖此函数。

## 契约测试

`src/dto/identity.rs` 内 3 项 `dto_contract` 测试：

1. serde 键 == 主 SELECT 投影别名：逐个比对 22 个 handler 的函数体，含子查询的函数（`unit_id IN (SELECT id ...)`）只取含 `identity_id` 的六列主投影，跳过子查询单列 `SELECT id`；
2. `from_row` 读的列 == DTO 字段：`row.get` 列名集合锁定为 `create_time/creator/id/identity_id/name/unit_id`；
3. NULL 语义逐字段：锁定 `id`/`name` 保持裸 get（禁止被误改为 Option），其余四列保持 `Option<String> + unwrap_or_default`，并断言默认序列化所有字段输出 `""`。

## 指标

本轮只替换 JSON 构造方式（`Value::Object(Map::from_iter)` → `serde_json::to_value(DTO)`），不改变响应 JSON 形状、键名、键序或字段清单统计口径。字段清单 `--check` 前后应保持一致（无新增序列化键、无 SELECT 列变化）；若快照有变，须 `--write` 并在此说明。

---

# 人员卡行族收敛（t135）

## 选择理由

backlog（2026-12-16-002）与 t89 的说明虽把 organization 标为「已处理」，但 t89 只覆盖了身份行族（`x_org_identity` / `x_org_duty`），人员卡行族（来自 `x_org_person` 的七键映射）从未审计，也无放弃记录——与 t89 发现身份族的情形同构。优先队列里的 control / hotpic / correlation / jpush 各族此前均已收敛（见各自 DTO_CONVERSION_NOTES.md），故本轮选它。

括号平衡解析全 crate `Map::from_iter` 块，人员卡键集（7 键）：`{id, name, mobile, email, unitId, creator, createTime}`，共 11 处，全部在 `src/lib.rs`。逐处核对 SELECT 投影与 NULL 语义：10 处 SELECT 均为 `SELECT id, name, mobile, email, unit_id, creator, create_time::text FROM x_org_person ...`（7 列 = 7 键，投影精确、无冗余列可收窄），NULL 语义逐字一致；1 处 NULL 语义不同（见保留项）。复用高（11 处）、投影精确、语义一致，满足无损收敛三条件。

## 已转换（1 DTO / 10 处）

新建 `src/dto/person_card_row.rs` 定义 `PersonCardRow`（`#[serde(rename_all = "camelCase")]`），`dto/mod.rs` 注册 `pub(crate) mod person_card_row;`，`lib.rs` 增 `use crate::dto::person_card_row::PersonCardRow;`。10 处 `Value::Object(Map::from_iter([...]))` 统一替换为 `serde_json::to_value(PersonCardRow::from_row(row)).expect("PersonCardRow 必须可序列化")`；其中 3 处 handler 的 `row` 是 `query_opt` 取出的 owned `Row`（另 7 处是 `rows.iter()` 的 `&Row`），对应写作 `PersonCardRow::from_row(&row)`。

SELECT 投影已是最小七列（动态 `WHERE`/`ORDER BY`/分页用 `format!`，但投影列固定），无需收窄。`from_row` 逐列严格复刻 legacy NULL 语义：

- `id` / `name`：裸 `row.get`（NULL → panic，与旧代码一致）；
- `mobile` / `email` / `unit_id` / `creator` / `create_time`：`row.get::<_, Option<String>>(...).unwrap_or_default()`（NULL → `""`）。

JSON 键名、键序、值与旧手写完全一致，形状不变。

已转换的 10 个 handler：`organization_assemble_control_person_list_like`、`personcard_listgrouptypes`、`personcard_listpaging_page_page_size_size_mockputtopost`、`personcard_listpagingwithgroup_page_page_size_size_mockputtopost`、`personcard_mylist`、`personcard_flag`、`personcard_listpagingwithgroup_page_page_size_size`、`personcard_listpaging_page_page_size_size`、`personcard_createQR_cardId`、`personcard_createCode_cardId`。

## 保留手写（逐条理由）

### `personcard_flag_mockdeletetoget`（1 处，lib.rs 原 L2357 附近）

该函数对 `mobile` / `email` / `unitId` / `creator` 也用裸 `row.get`（NULL → panic），而其余 10 处对这四列用 `Option<String> + unwrap_or_default`（NULL → `""`）。NULL 语义不同，若强行套 `PersonCardRow` 会把「NULL 崩溃」悄悄改成「NULL→空串」，属行为变化。故保留原手写映射，与 `identity_flag_mockdeletetoget` / `role_flag_mockdeletetoget` 的既有处理一致。契约测试不覆盖此函数，并另有一项断言锁定它必须保持手写。

## 契约测试

`src/dto/person_card_row.rs` 内 4 项 `dto_contract` 测试：

1. serde 键 == 主 SELECT 投影别名：逐个比对 10 个 handler 的函数体（含 `\` 续行的 SQL 先去续行符）；
2. `from_row` 读的列 == DTO 字段：`row.get` 列名集合锁定为 `create_time/creator/email/id/mobile/name/unit_id`；
3. NULL 语义逐字段：锁定 `id`/`name` 保持裸 get（禁止被误改为 Option），其余五列保持 `Option<String> + unwrap_or_default`，并断言默认序列化所有字段输出 `""`；
4. 边界守卫：`lib.rs` 中 `PersonCardRow::from_row(row)` 恰好出现 10 次，且 `personcard_flag_mockdeletetoget` 仍含 `Map::from_iter`、不含 `PersonCardRow`，防止异常函数被误转而改变行为。

## 指标

本轮只替换 JSON 构造方式，不改变响应 JSON 形状、键名、键序或字段清单统计口径。字段清单 `--check` 前后应保持一致（无新增序列化键、无 SELECT 列变化）。

---

# 组行族收敛（t141）

## 选择理由

`x_org_group` 的 18 个端点里有 12 个用完全相同的手写 `Map::from_iter` 映射六键 `{id, name, unitId, type, creator, createTime}`；SELECT 恰好取 `id, name, unit_id, type, creator, create_time::text` 六列，投影已是最小集（无冗余列可收窄）。身份族（t89）、人员卡族（t135）之后，这是本 crate 最后一个高复用（12 处）、形状稳定、NULL 语义一致的裸 SQL 行映射族，故统一到 `GroupRow::from_row`。

## 已转换（1 DTO / 12 处）

新建 `src/dto/group_row.rs` 定义 `GroupRow`（`#[serde(rename_all = "camelCase")]`，`type` 因 Rust 关键字字段名用 `group_type`、`#[serde(rename = "type")]` 保留 serde 键），`dto/mod.rs` 注册模块。12 处 `Value::Object(Map::from_iter)` 统一替换为 `serde_json::to_value(GroupRow::from_row(...))`。

两处 `query_opt` 取出的 owned `Row`（group_flag 类）写作 `from_row(&row)`，其余十处迭代器里的 `&Row` 直接传 `row`。NULL 语义严格复刻 legacy（不做归一）：`id`/`name` 裸 `row.get`（NULL → panic，与旧代码一致），其余四列 `Option<String> + unwrap_or_default`（NULL → `""`）。

## 保留手写（6 处，逐类理由）

- 5 处（`group_list_flag_sub_nested`、`group_list_flag_sup_nested`、`group_list_role_roleFlag`、`group_list_person_personFlag_sup_nested`、`group_list_person_personFlag_sup_direct`）全 OPT：`id`/`name` 也用 `Option + unwrap_or_default`（NULL → `""`），与本 DTO 的裸 get 语义不同，硬转会改变行为。
- 1 处 `group_flag_mockdeletetoget` 的 `unit_id`/`type`/`creator` 用裸 `get`（NULL → panic），与本 DTO 的 NULL → `""` 相反，保留手写。

## 契约测试

`dto_contract_group_row_*` 四项：serde 键 == 主 SELECT 别名（12 函数）、`from_row` 列 == DTO 字段、NULL 语义逐字段（含默认值 `""`）、边界守卫（12 处标准函数已转换，6 个异常函数必须仍含 `Map::from_iter` 且不含 `GroupRow`）。

## 指标

响应 JSON 形状、键名、键序不变；字段清单 `--check` 零漂移（handlers 557 / selects 541 / serialized 81 / unbacked 103 / unused 273 / unparsed 7）。

---

# 导入结果行族收敛（t156）

## 选择理由

`x_org_import_result` 的 3 个读取端点（`inputperson_template`、`inputperson_wipe`、`inputperson_result_flag_flag`）用完全相同的手写 `Map::from_iter` 映射五键 `{id, personId, status, message, createTime}`；SELECT 恰好取 `id, person_id, status, message, create_time::text` 五列，投影已是最小集（无冗余列可收窄），3 处 NULL 语义逐列一致且无 `try_get` 降级变体。属性行族之后，这是本 crate 剩余族里复用数（3 处）与语义一致性都满足无损收敛条件的下一个，故统一到 `ImportResultRow::from_row`。

## 已转换（1 DTO / 3 处）

新建 `src/dto/import_result_row.rs` 定义 `ImportResultRow`（`#[serde(rename_all = "camelCase")]`），`dto/mod.rs` 注册模块。3 处 `Value::Object(Map::from_iter)` 统一替换为 `serde_json::to_value(ImportResultRow::from_row(row))`（三处均为迭代器里的 `&Row`）。

NULL 语义严格复刻 legacy（不做归一）：`id` 裸 `row.get`（NULL → panic，与旧代码一致），其余四列 `Option<String> + unwrap_or_default`（NULL → `""`）。

## 保留手写

无。该五键形状只有这 3 处，全部收敛。

## 契约测试

`dto_contract_import_result_row_*` 四项：serde 键 == 主 SELECT 别名（3 函数）、`from_row` 列 == DTO 字段、NULL 语义逐字段（含默认值 `""`）、边界守卫（恰好 3 处转换）。注入 `status_x` 错误列后两项实测红，恢复后四项全绿。

## 指标

响应 JSON 形状、键名、键序不变；字段清单 `--check` 零漂移（handlers 557 / selects 541 / serialized 81 / unbacked 103 / unused 273 / unparsed 7）。
