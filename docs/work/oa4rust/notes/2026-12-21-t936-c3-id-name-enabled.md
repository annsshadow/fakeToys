# C3 `id,name,enabled` 族：7 处取证与拆分判定（T936）

- 日期：2026-12-21
- 性质：只读取证 + 判定。**本轮零产品代码改动**（没有 ≥3 处逐字相同的纯子集）。
- 口径（captain 已定）：per-crate DTO，不扩大 shared。未 git 操作，未碰 `.local.keys`。

## 1. 7 处逐处取证

| # | 位置 | id 来源 | name 来源 | enabled 来源 | enabled 类型 | NULL 语义 |
|---|---|---|---|---|---|---|
| 1 | `cms_assemble_control/src/lib.rs:168` | `row.get::<_,Option<String>>("id").unwrap_or_default()` | 同 id，列 `"name"` | `row.get::<_,Option<bool>>("enabled").unwrap_or(false)` | **bool** | 列 NULL → `""` / `false` |
| 2 | `cms_control/src/lib.rs:74` | 同上 | 同上 | 同上 | **bool** | 同上 |
| 3 | `component_assemble_control/src/lib.rs:99` | `comp_type.clone()`（参数） | 条件表达式（`if comp_type == "system" {…} else {…}`） | `cnt > 0`（**计算值**） | **bool** | 无行读取，无 NULL |
| 4 | `file_assemble_control/src/lib.rs:134` | `row.get_str("id").to_string()` | `row.get_str("name").to_string()` | `text_truthy(&**row, "enabled")`（**计算值**） | **bool** | `get_str` 对 NULL 给空串；enabled 由文本真值判定 |
| 5 | `general_assemble_control/src/lib.rs:2088` | handler 局部 `id` | handler 局部 `name` | handler 局部 `enabled` | **bool** | 无行读取，无 NULL |
| 6 | `general_assemble_control/src/lib.rs:2105` | 同上 | 同上 | 同上 | **bool** | 同上 |
| 7 | `jpush_assemble_control/src/lib.rs:104` | `row.get::<_,Option<String>>("id").unwrap_or_default()` | **`row.get::<_,Option<String>>("id")`（读的是 id 列，不是 name！）** | `row.get::<_, i64>("cnt") > 0`（**计算值**） | **bool** | id NULL → `""`；enabled 由计数派生 |

结论：`enabled` **7 处全是 bool**，没有 0/1 数字混用；`name` 在第 7 处读错列（`id`），这是另一个内容缺陷，不属于本族收敛，已记录。

## 2. 聚类与判定

| 簇 | 成员 | 处数 | 判定 |
|---|---|---|---|
| A 行字段同形 | cms_assemble_control:168、cms_control:74 | 2（**两个 crate 各 1**） | 不足 3，且 per-crate 后各只有 1 处 |
| B 局部变量同形 | general_assemble_control:2088、:2105 | **2（同一 crate）** | 不足 3 |
| C 计算/混合 | component:99、file:134、jpush:104 | 3（**不同 crate、形态各异**） | 不是同形族 |

按任务判据「≥3 处逐字相同才建 per-crate DTO」：**没有满足的簇**，所以本轮不建 `IdNameEnabledRow`，7 处全部保留并在此写明。若将来同一 crate 再出现第 3 处，B 簇（general 的局部变量形）是第一个候选。

## 3. 顺带复查：`id,deleted` 现量按 crate（只列清单）

（数值是当前 `Map::from_iter`/`json!` 里键集恰为 `[id, deleted]` 的构造数；**每处的 value 来源还需逐处确认**才可收敛。）

- ≥3 的 crate：`general_assemble_control` 6、`cms_assemble_control` 5、`processplatform_assemble_surface` 4、`hotpic_assemble_control` 3、`processplatform_service_processing` 3
- 2 处：`attendance_assemble_control`、`attendance_core_entity`、`search`
- 1 处：`cms_core_entity`（DTO 定义）、`component_assemble_control`、`correlation_service_processing`、`file_assemble_control`、`jpush_assemble_control`、`message_assemble_communicate`、`personal_extend`、`program_center_core_entity`

> 说明：与 t924 的 44 处相比，`file_assemble_control` 从 11 降到 1 是因为 t921 已把它那 11 处收敛成 `IdDeleted`；计数器本身只按键集统计，不判值的语义。

## 4. 门禁（exit code；本轮无代码改动，仍逐条实跑）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 22.72s` |
| `python scripts/field_inventory_snapshot.py --check` | 0 | `OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)` |
| `python scripts/check_openapi_up_to_date.py` | 0 | 2 个文件一致 |
| `python scripts/check_generated_tests_up_to_date.py` | 0 | 66 产物 / 1871 tokio 测试一致 |
| `python scripts/check_generated_artifacts_up_to_date.py` | 0 | 2 组一致 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

目标 crate test 本轮不需要：没有改动任何 crate。
