# C3 `enabled,id,name` 族：9 处取证、聚类与保留判定（T953）

- 日期：2026-12-21
- 性质：只读取证 + 判定。**本轮零产品代码改动**：最大同形簇只有 2 处，按任务要求 4「写明并保留，不硬凑」。
- 口径（captain 已定）：per-crate DTO，不扩大 shared。未 git 操作，未碰 `.local.keys`。

## 1. 9 处逐处取证

扫描口径同 t928/t936：深度感知截取 `Map::from_iter([...])` / `json!({...})` 块，键集恰好 `{enabled, id, name}`。
脚本（只读，未入库）：`C:\Users\user\AppData\Local\Temp\opencode\scan_enabled.py`。共 9 处，分布 6 个 crate。

| # | 位置 | id 来源 | name 来源 | enabled 来源 | enabled 类型 | NULL 语义 |
|---|---|---|---|---|---|---|
| 1 | `cms_assemble_control/src/lib.rs:169` | 行字段 `row.get::<_,Option<String>>("id").unwrap_or_default()` | 行字段 `row.get::<_,Option<String>>("name").unwrap_or_default()` | 行字段 `row.get::<_,Option<bool>>("enabled").unwrap_or(false)` | **bool** | 列 NULL → `""` / `false` |
| 2 | `cms_control/src/lib.rs:74` | 同上 | 同上 | 同上 | **bool** | 同上 |
| 3 | `component_assemble_control/src/lib.rs:99` | 参数 `comp_type.clone()` | 计算：`if comp_type == "system" { "System Components" } else { "Custom Components" }` | 计算：`cnt > 0` | **bool** | 无行读取；`cnt` 是计数，不 NULL |
| 4 | `file_assemble_control/src/lib.rs:135` | 行字段 `row.get_str("id").to_string()` | 行字段 `row.get_str("name").to_string()` | 计算：`text_truthy(&**row, "enabled")` | **bool** | `get_str` 对 NULL 给空串；enabled 由文本真值判定 |
| 5 | `general_assemble_control/src/lib.rs:2097` | 局部：行 `id`（`Option<String>` unwrap） | 局部：payload `name`（`as_str().unwrap_or("")`） | 局部：payload `enabled`（`as_bool().unwrap_or(false)`） | **bool** | 行 id NULL → `""`；payload 缺失 → `""` / `false` |
| 6 | `general_assemble_control/src/lib.rs:2114` | 局部：`Uuid::new_v4()`（插入分支） | 同上 | 同上 | **bool** | 无行读取；payload 缺失 → `""` / `false` |
| 7 | `jpush_assemble_control/src/lib.rs:94` | 参数 `target.clone()` | 参数 `target` | 计算：`cnt > 0` | **bool** | 无行读取；`cnt` 是计数，不 NULL |
| 8 | `jpush_assemble_control/src/lib.rs:504` | 常量 `"all"` | 常量 `"all"` | 常量 `true` | **bool** | 无 NULL |
| 9 | `jpush_assemble_control/src/lib.rs:513` | 常量 `""` | 常量 `""` | 常量 `false` | **bool** | 无 NULL |

结论：`enabled` **9 处全是 bool**，没有 0/1 数字或字符串混用；来源分别是行布尔列 ×2、文本真值 ×1、计数派生 ×2、payload 布尔 ×2、常量 ×2。
`name` 第 3 处是条件计算、第 7 处按约定回显 target（t937 已定并加契约测试），其余为行字段/参数/常量。

## 2. 按「值来源 + enabled 类型」聚类

| 簇 | 成员 | 处数 | 最大同 crate | 判定 |
|---|---|---|---|---|
| A 行字段同形（Option unwrap + bool 列） | cms_assemble_control:169、cms_control:74 | 2 | **1**（分属两个 crate） | 不足 3 |
| B 局部变量同形（payload + 行 id） | general_assemble_control:2097、:2114 | **2** | **2** | 不足 3；是全仓最大同形 |
| C 参数/计算（enabled = cnt > 0） | component_assemble_control:99、jpush_assemble_control:94 | 2 | 1 | id/name 来源不同（comp_type vs target） |
| D 行字段 + 文本真值 | file_assemble_control:135 | 1 | 1 | 独形 |
| E json! 常量 | jpush_assemble_control:504、:513 | 2 | 2 | 值是不同常量，非同一子集；建 DTO 无收益 |

## 3. 判定：不建 DTO

按任务判据「同一 crate 内 ≥3 处逐字相同才建 per-crate DTO」：**没有任何簇满足**。最大同形是 B 簇（general 的 2 处，且分属同一 handler 的更新/插入两个分支），未达门槛。
因此本轮不新建 `IdNameEnabledRow`，9 处全部保留。

任务要求 3（契约 4 支 + 注入反证）以要求 2 收敛出 DTO 为前提；本轮无 DTO，故不适用——按要求 4 写明并保留。
若将来 general 再出现第 3 处同形构造，B 簇是第一个候选；若 cms 的两个 crate 合并口径（共享 DTO），A 簇也可再评。

## 4. 门禁（exit code；本轮无代码改动，仍逐条实跑）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 24.81s` |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)` |
| `python scripts/entity_nullability_audit.py --check` | 0 | 3 条已登记 [A] 项，无新增 |
| `python scripts/row_type_audit.py --check` | 0 | 3 条已登记候选，无新增 |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 0 | 失效 0 |

目标 crate test 不适用：本轮没有改动任何 crate（与 t936 同一处理）。
