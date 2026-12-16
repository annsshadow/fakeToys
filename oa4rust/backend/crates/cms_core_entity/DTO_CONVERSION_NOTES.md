# cms_core_entity 行映射审计与 DTO 收敛说明（t51）

## 审计结论

backlog（2026-12-16-002 第 38/54 行）据键集统计把本 crate 估为「`{created,id}`×5 / `{id,saved}`×5 / `{deleted,id}`×5 三族，SELECT 疑为 entity helper 或常量拼接，中风险」。逐处读源码后确认该猜测不成立：本 crate **没有一处 `Map::from_iter` 是 SELECT 行映射**——全部是写操作结果对象或 create 入参回显，没有 `Row`、没有 `from_row`、没有 NULL→"" 语义。因此契约测试锁定的是「serde 键集/JSON 形状 == 旧手写 + 值来源语义」，而非 SELECT 别名/from_row 列。

## 已转换（1 模块 / 3 DTO / 15 处）

`dto/write_result.rs` 三个最小 DTO，覆盖 5 表族 × (create/save/delete) 的 15 个薄 handler：

| DTO | 键集 | 处数 | 值来源 |
|---|---|---:|---|
| `CmsEntityCreatedRow` | `{id, created}` | 5 | `cms_entity_create` 返回新建 uuid + 固定 `true` |
| `CmsEntitySavedRow` | `{id, saved}` | 5 | `cms_entity_save` 返回 id + UPDATE 影响行数>0 |
| `CmsEntityDeletedRow` | `{id, deleted}` | 5 | `cms_entity_soft_delete` 返回 id + 软删除影响行数>0 |

5 表族：column / column_manager / index / module / note。三族形状稳定、复用=5、无异构/动态键，无损替换；`serde_json::to_value` 与旧 `Value::Object(Map::from_iter)` 字节等价（同一 `serde_json::Map` BTreeMap 排序口径）。契约测试覆盖：三族 JSON 形状/键集、15 个 handler 全部改用 DTO 且无残留手写 Map、值来源语义（create 固定 true / save+delete 透传 ok）。

## 保留手写（逐条理由）

两处 create 回显，键集异构且复用仅 1，不能与写结果 DTO 合并，建新 DTO 无复用收益：

- `category_create`（原 L214–223）：`{id, name, sortOrder}`。`id` 为新建 uuid，`name` 来自写入 payload 回显，`sortOrder` 是 `Value::Number`（非字符串，来自请求体的 i64 或数字串经 `so()` 归一化前的原始值）。值类型异构于 `{id, bool}` 写结果族，且本 crate 仅此 1 处，保留手写。
- `article_create`（原 L389–395）：`{id, title, categoryId}`。`id` 为新建 uuid，`title` 与 `categoryId` 均为写入 payload 字符串回显。键集与上述 category 及写结果族均不同，复用 1 次，保留手写。

## 非 Map::from_iter 的行族（说明，未改动）

`list_cms_entity_table`（L401–454）的 5 个列表 handler 使用 `SELECT ...` 精确投影 + `shared::response::row_to_json` 直接转 JSON，本就不在 `Map::from_iter` 范围，无重复手写映射可收敛，保持原样。

## 指标

字段清单 `--check` 前后对比见任务报告；本轮改动只替换 `ActionResult::success` 内部的 JSON 构造方式（`Value::Object(Map::from_iter)` → `serde_json::to_value(DTO)`），不改变任何响应 JSON 形状、键名或键序。
