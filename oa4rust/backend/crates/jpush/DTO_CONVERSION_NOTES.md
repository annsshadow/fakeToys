# jpush DTO 转换说明

## 已收敛（4 处，2 个 DTO）

- `DeviceRow`（`{id, userId, platform, token}`）：`device_list`、`device_get`。
- `TemplateRow`（`{id, name, title, content}`）：`template_list`、`template_get`。

两族 SELECT 投影恰好等于序列化键集（4 列），无冗余列可收窄；NULL 语义全部为裸
`row.get`（NULL → panic），`from_row` 逐列复刻，未做归一。

## 保留手写（不硬转）

- `device_create`：INSERT 成功后用**入参**回显四键（`id` 是运行时 `Uuid::new_v4()`，
  `user_id` 取自会话，`platform`/`token` 取自请求体）。该分支没有 `Row`，
  `DeviceRow::from_row` 无法复用；它属于「入参回显」而非「行映射」，保留手写映射，
  否则需要凭空构造 Row 才能套 DTO，得不偿失。

## express（本轮未改，理由备查）

`crates/express/src/batch_query.rs` 的行映射使用 `map.insert` 逐键条件写入
（`mobile`/`email`/`icon`/`job`/`department`/`unit`/`position` 等 PII 与可选列按
`if let Some` 动态决定是否进 JSON），并含中文样式键与 `emit_in_input_order` 顺序敏感
输出。键集随列是否为空而变（动态键），不构成形状稳定的单一 DTO，硬转会改变响应
JSON 形状，故保留手写，不在本轮收敛范围。
