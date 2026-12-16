# jpush_assemble_control Map::from_iter 收敛说明

本轮（oa4rust DTO backlog）对 `src/lib.rs` 的 16 处 `serde_json::Map::from_iter` 逐处判定。

## 已收敛（3 处 → 1 个 DTO）

- `JpushRow`（6 键：id/title/content/target/creator/createTime，新建 `src/dto/jpush_row.rs`）：
  覆盖 `list_jpushs` / `get_jpush` / `device_list_pushType`。三处 SELECT 投影逐字一致
  （`SELECT id, title, content, target, creator, create_time FROM x_jpush ...`），
  序列化键一一对应，6 字段旧代码均为 `get::<_, Option<String>>(..).unwrap_or_default()`（NULL→""）。
  `get_jpush` 的 WHERE 由 `format!` 拼接归属谓词，但投影部分精确，不在动态列之列。
  变换为 `serde_json::to_value(JpushRow::from_row(..))`，JSON 形状完全不变；SELECT 本就 6 列精确，无需收窄。
  契约测试三项（serde 键==SELECT 别名、from_row 列==DTO 字段、逐字段 NULL）全过。

## 保留手写（13 处，逐条理由）

| 函数 | 键集 | 保留理由 |
|---|---|---|
| `get_control_config` | enabled/defaultAppKey/maxPushCount | 配置对象：值由 `COUNT(*)` 阈值比较和常量生成，非数据库行映射，无 row.get 列可对齐。 |
| `update_control_config` | 同上 | 配置回显对象，同上，非行映射。 |
| `list_control_apps` | id/name/enabled | SELECT 含 `GROUP BY target` + `COUNT(*)`，`enabled` 为 `cnt > 0` 计算值，非固定列行映射；强行建 DTO 会把聚合语义藏进 from_row。 |
| `device_config_push_type` | count/pushType | `COUNT(*)`/`MAX(target)` 聚合结果，计算值，非行映射。 |
| `create_jpush` | id（及回显） | 创建结果回显，单处、值来自 payload 而非 SELECT 行，复用=1。 |
| `save_jpush` | id（及回显） | 保存结果回显，单处，同上。 |
| `delete_jpush` | id | 删除结果回显，单键，复用=1。 |
| `device_admin_unbind_all_person` | count 等 | 解绑操作的计数结果对象，非行映射。 |
| `device_check_deviceName_deviceType_pushType` | value | EXISTS 谓词的 bool 结果（`Value::Bool`），非行映射。 |
| `device_unbind_new_deviceName_deviceType_pushType` | count 等 | 解绑计数对象，非行映射。 |
| `device_unbind_deviceName_deviceType` | count 等 | 解绑计数对象，非行映射。 |
| `message_test_send`（外层） | pushed/count/messages | 测试结果聚合对象（bool + 计数 + 子数组），异构值类型，非行映射。 |
| `message_test_send`（messages 元素） | id/title/content/target | 虽是 4 键行映射且 SELECT 精确（5 列含未序列化的 creator），但仅此 1 处、且 `messages` 随即在同函数内被 `msg.get("title"/"content"/"target")` 读取参与 gateway 逻辑；转 DTO 会牵动下游取值方式，复用=1 收益不足，保留手写。 |

说明：上述保留点均不满足「形状稳定 + SELECT 精确 + 复用≥3 + 全 NULL→"" 一致」的同时成立，
按 backlog 的「能无损且高复用才收敛」口径保留，未改变任何响应 JSON 形状。
