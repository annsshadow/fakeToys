# correlation_service_processing 行映射收敛说明

本 crate 共 10 处 `serde_json::Map::from_iter`，逐一审计如下。

## 已收敛（1 个族，2 处）

- `CorrelationRow`（`dto.rs`）：`list_correlations` / `get_correlation` 两处，形状完全同构的六键行
  `{id, personId, targetId, type, creator, createTime}`。两处 SELECT 投影精确为
  `id, person_id, target_id, "type", creator, create_time`（6 列，无多余列、无 DISTINCT/GROUP BY/UNION、
  无动态拼接），复用 2 处且形状稳定，满足无损收敛条件。
  - NULL 语义：`id` 旧代码用裸 `row.get("id")`，`from_row` 保持裸 get（不套 Option）；
    其余五列旧代码用 `row.get::<_, Option<String>>(..).unwrap_or_default()`，`from_row` 逐列复刻。
  - SELECT 投影无需收窄：原本就只取这 6 列。

## 保留（8 处，逐条理由）

| 函数 | 键 | 保留理由 |
| --- | --- | --- |
| `link_service` (lib.rs:63) | `linked, source_type, source_id, target_type, target_id` | 写/链接操作的回显对象；`linked` 是 `row.is_some()` 计算出的布尔值，键名 snake_case（非 legacy 驼峰行），不是稳定行族。 |
| `get_link` (lib.rs:90) | `sourceType, sourceId, targetType, targetId` | 4 键里 2 键来自路径入参、2 键来自行读取（单处）；形状是"链接查询回显"而非整行投影，复用仅 1。 |
| `create_correlation` (lib.rs:288) | `id, personId, targetId, type` | 创建回显：`id` 是新生成的 UUID，其余来自请求体，未读库行（INSERT 后直接回显），非行映射。 |
| `save_correlation` (lib.rs:322) | `id, saved, targetId, type` | 保存回显：`id`/入参、`saved` 是执行结果布尔值、其余入参；含计算值，非行映射。 |
| `delete_correlation` (lib.rs:351) | `id, deleted` | 删除回显：入参 + 执行影响行数布尔值，单处，非行映射。 |
| `unlink_service` (lib.rs:386) | `unlinked, sourceType, sourceId, targetType, targetId` | 解除链接回显：4 键来自路径入参 + 1 个布尔计算值，单处，非行映射。 |
| `correlation_type_cms_document_document` (lib.rs:516) | `id, document` | GET 单条关联扩展：`id` 来自 `SELECT id`（裸 get），`document` 来自路径入参；2 键含入参混合，单处，复用不足。 |
| `correlation_type_processplatform_job_job` (lib.rs:544) | `id, job` | 同上，`id` 来自行、`job` 来自路径入参，单处，复用不足。 |

上述 8 处均为「增删改回显 / 状态布尔 / 入参与行混合」，没有出现 3 处以上同构的纯行投影，
强行套用 `CorrelationRow` 会改变 JSON 形状（丢键或引入多余键），违反行为对齐要求，故保留。
