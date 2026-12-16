# message_assemble_communicate 行映射收敛说明（t47）

本轮把 3 个形状稳定、`SELECT` 精确投影且复用点 ≥3 的族收敛为强类型 DTO；其余点保留手写，逐条理由如下。判断口径：只转换能被一个 DTO 无损覆盖（相同键集、相同 NULL 语义、投影列即序列化列）的族；`from_row` 严格复刻旧代码——旧代码裸 `get` 的保留裸 `get`，仅当旧代码显式 `get::<_, Option<_>>(...).unwrap_or_default()` 时才做 NULL→""。

## 已转换（3 族 / 10 处）

| DTO | 键集 | 处数 | 函数 | SELECT |
|---|---|---:|---|---|
| `ConsumedMessageRow` | id/consume/content/sender/consumeTime | 4 | `instant_currentperson_consumed`, `..._all`, `instant_list_currentperson_consumed_count_count_asc`, `..._desc` | `SELECT id, consume, content, sender, consume_time` 精确 5 列 |
| `ConversationSimpleRow` | id/name/type/createTime | 3 | `im_conversation_list_with_person`, `im_conversation_update`, `im_conversation_id_single` | `SELECT id, name, type, create_time` 精确 4 列 |
| `MessageRow` | id/conversationId/content/sender/type/createTime | 3 | `im_msg_list_object`, `im_msg_list_page_size_size`, `message_list_paging_page_size_size` | `SELECT id, conversation_id, content, sender, type, create_time` 精确 6 列（第三处仅 WHERE 由常量谓词 `format!` 拼装，投影不变） |

契约测试逐族覆盖：serde 键 == SELECT 别名、`from_row` 读取列 == DTO 字段、逐字段 NULL→"" 语义。10 处转换均未改变响应 JSON 形状（键名与顺序由 serde 结构字段顺序保持）。

## 保留手写（理由）

### A. 单键布尔/状态值族——ActionResult 状态对象，非行映射
这些点只序列化一个计算出的布尔/计数字段，没有对应数据库行投影，套 DTO 无收益且会改变 `Value::Bool`/数值类型语义：
- `value`×4：`consume_type_type_mockputtopost`, `instant_currentperson_consumed_mockputtopost`, `ws_create`, `im_conversation_id_single_delete_virtual`
- `deleted`×2：`im_conversation_id_group_mockdeletetoget`, `im_conversation_id_single_mockdeletetoget`
- `read`×2：`im_conversation_id_read`, `im_conversation_id_read_mockputtopost`
- `topCancelled`×2：`im_conversation_id_top_cancel`, `im_conversation_id_top_cancel_mockputtopost`
- `topSet`×2：`im_conversation_id_top_set`, `im_conversation_id_top_set_mockputtopost`
- 单处：`marked_read`(mark_read), `saved`(consume_id_type_type), `updated`(im_conversation_mockputtopost), `quit`(im_conversation_id_group_quit_self), `cleared`(im_msg_clear), `collected`(im_msg_collection), `removed`(im_msg_collection_remove), `revoked`(im_msg_revoke_id), `count`(ws_count_person)

### B. 计算值 / 入参回显 / 异构包装——不是 SELECT 行的直接投影
键来自请求体、上游返回或聚合计算，没有单一的 `Row` 可复用 `from_row`：
- `message_inbox_unread_count`：`{count, person}` 为聚合计数 + 会话 ID，非行映射。
- `message_inbox_mark_read`：`{person, updated}` 为执行结果 + 请求参数回显。
- `connector_create`：`{instantId, messages, value}` 为上游 connector 返回值包装。
- `ws_list_person`：`{node, personList}` 为 WebSocket 节点 + 人员数组的包装。
- `mass_enable_type`：`{enabled, type}` 为启用状态（计算）+ 入参 type 回显。
- `mass_create`：`{id, targetCount, type}` 中 `targetCount` 为计算值，id/type 为新建回显。
- `mass_id_mockdeletetoget`：`{deleted, id}` 为 DELETE 结果标志 + 入参 id，异构于列表行。

### C. 键集各异、复用 <3 的单处行族——建 DTO 无复用收益
每族仅 1 处且键集与其他族不同，新增 DTO 只增加类型数量而不减少重复代码：
- `send_message` / `im_msg`：`{content, conversationId, id, sender, sent, type}`×2——含 `sent` 发送态计算值，且两处一为 INSERT 回显、一为查询行，语义不同。
- `im_conversation_list_my` / `im_conversation_id`：`{createTime, id, lastMessage, name, type}`×2——含 `lastMessage` 派生列；`im_conversation_id` 另有 `SELECT` 分支，逐函数已确认但复用仅 2。
- `im_manager_config_post` / `im_manager_config`：`{configKey, configValue, createTime, id}`×2——配置族，复用 2。
- `mass_list_id_next_count` / `mass_list_id_prev_count`：`{content, createTime, id, massId, sender}`×2——mass 游标族，复用 2。
- 单处行族：`consume_list_consume_currentperson_count_count`(`{consume, content, createTime, id, readStatus, sender}`，含 readStatus 计算列)、`consume_type_type`(`{consume, content, createTime, id, sender, type}`)、`im_conversation`(`{created, id, name, type}`)、`im_conversation_business_businessId`(`{businessId, createTime, id, name, type}`)、`im_conversation_id_group`(`{conversationId, id, joinTime, personId, role}`)、`im_conversation_id_icon`(`{conversationId, createTime, iconName, iconUrl}`)、`im_msg_download_id_image_width_width_height_height`(`{createTime, fileName, fileUrl, height, id, width}`，含计算宽高)、`im_msg_upload_conversationId_type_type`(`{conversationId, fileName, fileUrl, id, type, uploaded}`，含上传结果布尔)、`mass_id`(`{content, createTime, id, sender, title}`)、`message_custom_create`(`{content, conversationId, created, id, type}`)、`message_inbox_paging_page_size_size`(`{content, conversationId, createTime, id, isRead, sender, type}`，含 per-person `isRead` 派生列)、`im_msg_collection_list_page_size_size`(`{createTime, id, messageId}`)、`instant_currentperson_consumed_put`(`{marked, value}`)。

以上均保留手写映射，未改变任何响应 JSON 形状。
