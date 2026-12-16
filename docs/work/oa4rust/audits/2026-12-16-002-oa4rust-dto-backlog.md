# oa4rust 剩余 DTO 收敛 backlog（只读盘点）

- 日期：2026-12-16
- 范围：`oa4rust/backend/crates/**/src`，排除 `tests*`/`security_gate_tests`/既有 `dto/` 模块。
- 方法：扫描每个 `Map::from_iter` 的序列化键集（排序去重），对高频键集抽样核对所在函数的 SELECT 投影列数、是否含 `format!` 动态投影、是否存在异构/计算/包装返回。
- 已完成（不在队列）：`processplatform_assemble_surface`、`file_assemble_control`、`organization_assemble_control`、`cms_assemble_control`、`organization_assemble_personal`、`message_assemble_communicate` 的 5 键 consume 族（t38，10 处）。
- 评分口径：可无损转换点数 × 复用收益（一个 DTO 能覆盖几处）÷ 风险（键集离散度、SELECT 是否精确、异构/动态键）。

## 一、全 backend 键集分布（有 Map 的 crate，按总量）

| crate | Map 数 | 唯一键集 | 最高频键集(n) |
|---|---:|---:|---|
| cms_assemble_control | 191 | 113 | deleted(20) |
| attendance_assemble_control | 169 | 108 | date,id,personId,status(12) |
| organization_assemble_control | 96 | 21 | 6键身份族(23) |
| file_assemble_control | 78 | 44 | deleted,id(11) |
| general_assemble_control | 70 | 41 | deleted,id(6) |
| processplatform_assemble_surface | 66 | 32 | count(22) |
| message_assemble_communicate | 60 | 42 | value(4) |
| processplatform_service_processing | 41 | 32 | id(5) |
| program_center_core_entity | 27 | 9 | count,data(5) |
| control | 24 | 7 | description,disable,id,name(10) |
| organization_core_entity | 21 | 5 | count,data(6) |
| hotpic_assemble_control | 20 | 10 | createTime,creator,id,imageUrl,title(9) |
| cms_core_entity | 17 | 5 | created,id(5) |
| jpush_assemble_control | 16 | 13 | 6键消息族(3) |
| query_service_processing | 8 | 7 | count,id,name,processed,queryType(2) |
| correlation_service_processing | 10 | 9 | 6键关联族(2) |
| organization_assemble_authentication | 2 | 2 | 稀疏(1/1) |

无 `Map::from_iter`：`mcp_server`、`realtime`、`query_assemble_surface`、`query_assemble_designer`（本次指定覆盖，确认不涉及）。

## 二、逐 crate 判定

- **control**（24/7）：3 个高频族均 SELECT 精确投影且无动态/异构——`{description,disable,id,name}`×10（`SELECT id,name,description,disable`，跨 group.rs/role.rs）、`{id,level,name,parentId}`×6、`{email,id,locked,mobile,name,uniqueId}`×4。仅 1 处含邮箱样式动态键的异构映射需跳过。**键集集中、投影精确、低风险。**
- **hotpic_assemble_control**（20/10）：`{createTime,creator,id,imageUrl,title}`×9，`SELECT id,title,image_url,creator,create_time::text AS create_time` 精确 5 列（create_time 有 `::text` cast，NULL 归一需对齐）。其余为 `deleted,id`×3 与配置类异构（cacheEnabled/config/updated），放弃。**低风险。**
- **message_assemble_communicate 剩余**（60/42）：t38 后仍有 2 个精确族——`{consume,consumeTime,content,id,sender}`×4（`SELECT id,consume,content,sender,consume_time`，注意 consumeTime↔consume_time）、`{createTime,id,name,type}`×3（`SELECT id,name,type,create_time`）。`{content,conversationId,id}`×4 为 WIDE（SELECT 6 列仅序列化 3 键），需逐函数确认收窄。整体键集仍散（42）。**中风险。**
- **cms_core_entity**（17/5）：`{created,id}`×5、`{id,saved}`×5、`{deleted,id}`×5 三族，键集很集中；SELECT 未在函数体内直接可见（疑为 entity helper 或常量拼接），需逐处确认 NULL 语义。**中风险。**
- **attendance_assemble_control**（169/108）：最高频 `{date,id,personId,status}`×12 为 WIDE（`SELECT id,person_id,date,status,unit_id`，多取 unit_id）；`{id,status,workDate}`×5 亦 WIDE；`{id,month,status,unitId,year}`×4、`{createTime,creator,id,personId,unitId}`×3 精确。键集极散（108），收窄 SELECT 需逐函数验证。**高风险。**
- **general_assemble_control**（70/41）：多为 WIDE（`{id,name,parentId}`×5 仅序列化 3 键却 SELECT 9 列；`{date,indefined,isHoliday}`/`isWorkday`×4 各 SELECT 5 列），键集散。**高风险。**
- **general_core_entity**（25/7）：键集中（`{application,id,name}`×5、`{dictId,id,name,value}`×5、`{createTime,creator,id,mimeType,name,size}`×4），但 SELECT 不在函数体内可见，需先确认投影。**中风险。**
- **program_center_core_entity**（27/9）：`{count,data}`×5、`{id}`×5 为 ActionResult 包装，非行映射不可转；真实行族 3 处 each 分散在 handlers/{agent,application,invoke}.rs。**中风险、收益有限。**
- **organization_core_entity**（21/5）：`{count,data}`/`{id}` 包装不可转；行族 `{category,id,name,type}`×3、`{id,name,personId,type}`×3、`{fieldName,fieldValue,id,identityId}`×3。**中风险。**
- **jpush_assemble_control**（16/13）、**query_service_processing**（8/7）、**correlation_service_processing**（10/9）、**organization_assemble_authentication**（2/2）：可转点少或多为错误/状态对象（error/processed/queryType），收益低。
- **correlation_core_express**（2/2）：含中文乱码样式键，为状态对象非行映射，放弃。

## 三、优先队列（分数 = 可转点数 × 复用收益 ÷ 风险）

| 序 | crate / 族 | 可转点数 | 复用 | 风险 | 改动范围预估 |
|---:|---|---:|---|---|---|
| 1 | control 三族 | 20 | 3 DTO | 低 | 新建 3 DTO + 契约测试，lib.rs 拆 group.rs/role.rs/unit.rs 替换 20 处；跳过 1 处异构 |
| 2 | hotpic_assemble_control 主族 | 9 | 1 DTO | 低 | 新建 1 DTO + 契约测试，替换 9 处，对齐 create_time::text 的 NULL 语义 |
| 3 | message_assemble_communicate 剩余两族 | 7 | 2 DTO | 中 | 追加 2 DTO + 契约测试，替换 7 处；WIDE 的 conversationId 族另行逐函数确认 |
| 4 | cms_core_entity 三族 | 15 | 3 DTO | 中 | 先确认 SELECT/helper 投影，再建 3 DTO 替换 15 处 |
| 5 | general_core_entity 行族 | 14 | 3 DTO | 中 | 先确认 SELECT 来源，再建 DTO 替换 |
| 6 | organization_core_entity 行族 | 9 | 3 DTO | 中 | 排除 2 个包装族后建 DTO 替换 |
| 7 | attendance_assemble_control 高频族 | 12 | 1-2 DTO | 高 | 逐函数收窄 WIDE SELECT（去 unit_id/appeal_status），仅动已确认的 12+5 处 |
| 8 | general_assemble_control | 10+ | 若干 | 高 | 逐函数收窄 9 列→3 列，键集散收益不确定 |
| 9 | program_center_core_entity / jpush_assemble_control / query_service_processing | <8 | 低 | 中 | 点少且杂，暂缓 |

## 四、Top3 建议

1. **control**（首选）：20 处、3 个高频族 SELECT 全部精确投影，键集最集中、风险最低。建议新建 `dto/{group_role_row,unit_row,person_row,contract}`，`from_row` + 契约测试（serde 键==SELECT 别名、NULL→""），替换 20 处映射；唯一含动态邮箱样式键的异构点保留手写并注明。
2. **hotpic_assemble_control**：单族 9 处、`SELECT ... create_time::text AS create_time` 精确 5 列，一个 DTO 即可覆盖。注意 create_time 的 `::text` cast 与 `imageUrl↔image_url`/`createTime↔create_time` 的 rename，契约测试逐字段锁 NULL 语义。
3. **message_assemble_communicate 剩余**：t38 已验证该 crate 的无损转换路径可行，剩余 `{consume,consumeTime,content,id,sender}`×4 与 `{createTime,id,name,type}`×3 投影精确，复用现有 contract 工具即可低成本追加；`{content,conversationId,id}` 族的 WIDE SELECT 需逐函数确认后再决定是否收窄。

> 本报告为只读盘点，仅新增本文档；未修改任何源码，未 git add/commit/push。临时扫描脚本与中间 JSON 不作为交付物。

## 收尾结论（2026-12-16）

剩余 6 个 crate 逐项核对后**全部低收益**，不满足「复用≥3 + SELECT 可精确收窄 + NULL 语义一致」三个条件：

| crate | Map 总数 | 可收敛 | 原因 |
|---|---|---|---|
| processplatform_service_processing | 41 | 0 | 最高频 `{id}`×4 是删除/上传回显；`get_process` 10 键含嵌套 tasks 数组，异构返回 |
| program_center_core_entity | 27 | 0 | `{count,data}`×5、`{id}`×5 是 ActionResult 包装；create/update 是入参回显 |
| correlation_service_processing | 10 | 0 | 唯一规整 6 键族复用仅 2，其余是增删改回显与状态对象 |
| query_service_processing | 8 | 0 | 全是 results/total/error/processed 状态计算对象 |
| organization_assemble_authentication | 2 | 0 | 两处键集各异，单处 |
| correlation_core_express | 2 | 0 | 状态对象（含中文键），非行映射 |

**决定：DTO 收敛线关闭。** 真正高价值的行族已全部覆盖；继续做属凑数改代码，收益不抵契约测试与回归风险。将来新增 crate 或出现新的宽投影族时再单独评估。
