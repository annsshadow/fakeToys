# organization_core_entity 行映射审计与 DTO 收敛说明（t54）

## 选择理由

backlog（2026-12-16-002 优先队列第 6 位）估本 crate「21 处 `Map::from_iter` / 5 键集；`{count,data}`/`{id}` 为 ActionResult 包装不可转；三个行族各 3 处可建 DTO」。逐处读源码确认：本 crate **全部映射来自 SeaORM `Model`（非裸 SQL `Row`）**，没有 `from_row`、没有 SELECT 投影列可收窄；三族字段均为非空 String 直取，仅键名 rename，无 Option/计算值。契约因此锁定「serde 键集/键序 == 旧手写 + 9 handler 全用 DTO + 字段名与 Model 列/rename 一致」，而非 SELECT 别名/from_row 列。

统计（括号平衡解析 21 处，5 种键集）：

| 键集 | 处数 | 判定 |
|---|---:|---|
| `{count,data}` | 6 | ActionResult 列表包装（Number/Array，异构），保留 |
| `{id}` | 6 | delete 结果单键对象，复用>3 但为状态对象非行映射，保留 |
| `{category,id,name,type}` | 3 | → `OrgDefinitionRow`，可转（复用=3） |
| `{id,name,personId,type}` | 3 | → `OrgIdentityRow`，可转（复用=3） |
| `{fieldName,fieldValue,id,identityId}` | 3 | → `OrgCustomRow`，可转（复用=3） |

三个行族值来源均为 `Model`/局部变量非空 String 直取，rename 映射：`type_`→`type`、`person_id`→`personId`、`identity_id`→`identityId`、`field_name`→`fieldName`、`field_value`→`fieldValue`。**无 Option 字段，故无 NULL→"" 语义需要复刻**；原代码不含 `unwrap_or_default`/`option_to_json`，转换后依然不含。

## 已转换（1 模块 / 3 DTO / 9 处）

新建 `src/dto/mod.rs` + `src/dto/row_dto.rs`，`lib.rs` 增 `pub mod dto;` 与 3 个 DTO 的 `use`。逐处把 `Value::Object(Map::from_iter([...]))` 改为 `serde_json::to_value(DTO{...}).expect(...)`，所有值表达式原样保留，故 JSON 字节等价、形状不变。契约测试三项：① 三族 serde 键集/键序（rename 生效）；② 9 个 handler 全部改用 DTO、list 仅保留 count/data 包装；③ 字段与 Model 投影列一致、非空 String 直取语义未变。

## 保留手写（逐条理由）

### 1. `{count,data}` ActionResult 包装 ×6

`definition_list`/`group_list`/`identity_list`/`person_list`/`custom_list`/`bind_list` 末尾的 `Map::from_iter([("count", Number(len)), ("data", Array(data))])` 是 `ActionResult::success` 的通用列表包装（值类型 Number/Array，与行 DTO 的 String 异构），并非行映射。保留手写。

### 2. `{id}` delete 结果 ×6

`definition_delete`/`group_delete`/`identity_delete`/`person_delete`/`custom_delete`/`bind_delete` 的 `Map::from_iter([("id", Value::String(id))])` 是写操作成功后的单键状态对象（id 来自请求路径参数，非行映射），形状与任何行 DTO 都不同。虽复用=6，但为单键状态对象、强行建 DTO 收益极低且违背「行映射 DTO」语义，保留手写。

### 3. `group_list` / `person_list` 的行映射

两族的 list 映射分别含动态 `parent_id`（`option_to_json(m.parent_id...)`，NULL 时省略键）与计算/多字段组合，复用各仅 1 次，键集为 3/4 键且含可选键，不符合「形状稳定 × 复用≥3」门槛，保留手写。

## 指标

字段清单 `--check` 前后对比见任务报告；本轮改动只替换 JSON 构造方式（`Value::Object(Map::from_iter)` → `serde_json::to_value(DTO)`），不改变任何响应 JSON 形状、键名、键序或字段清单统计口径。
