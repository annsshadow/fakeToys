# C3 `createTime/creator/id/name/(type)/unitId` 族：取证与拆分判定（T945）

- 日期：2026-12-21
- 性质：**只读取证 + 判定**。本轮零产品代码改动（6 处实际不同形，见 §3）。
- 未 git 操作，未碰 `.local.keys`。

## 1. 六处逐处取证（organization_assemble_control/src/lib.rs）

| 行 | 表 | 键集 | 值来源（逐字段） |
|---|---|---|---|
| 778 | `x_org_unit`（递归子单位列表） | id,name,unitId,type,creator,createTime | 全部 `row.get::<_, Option<String>>(列).unwrap_or_default()`（lenient） |
| 878 | `x_org_group`（列表） | 同上 | 与 778 **逐字相同**（实测 `778 == 878`） |
| 1067 | `x_org_group`（删除回执） | 同上 | `row.get("id"/"name"/"unit_id"/"type"/"creator")` 直接取 `String`（strict）；`create_time` 仍是 Option + unwrap |
| 1508 | `x_org_permission_setting`（详情） | id,name,unitId,creator,createTime | `id` 直接取；`name/unit_id/creator/create_time` 是 Option + unwrap |
| 1560 | `x_org_permission_setting`（删除回执） | 同上 | `row.get(...)` 直接取；`create_time` 仍是 Option + unwrap |
| 1596 | `x_org_permission_setting`（详情） | 同上 | 与 1508 **逐字相同**（实测 `1508 == 1596`） |

## 2. 不是「只差 type」

派单假设是同一族「带 type / 不带 type」。实测是**两张不同的表**：

- `x_org_group`（+ 778 的 `x_org_unit`）：有 `type` 列；
- `x_org_permission_setting`：**没有** `type` 列。

另外同一张表里还混着两种取值姿势：

- **lenient**：`Option<String>.unwrap_or_default()` ⇒ NULL 变 `""`；
- **strict**：`row.get::<String>()` ⇒ 列值为 NULL 时 **panic**（tokio-postgres 的语义）。

`022_create_org_assemble_tables.sql:35-43` 与 `:65-72` 显示 `unit_id` / `type` / `creator` / `create_time`
都是**可空**列，所以 strict 与 lenient 在真实数据上不是等价的。

## 3. 拆分判定

逐字相同的最大子集：

| 子集 | 成员 | 处数 |
|---|---|---|
| A（lenient，group 形） | 778, 878 | 2 |
| B（混合，permission 详情形） | 1508, 1596 | 2 |
| C（strict，group 删除回执） | 1067 | 1 |
| D（strict，permission 删除回执） | 1560 | 1 |

最大只有 **2 处**，达不到 C3 的 ≥3 收敛门槛；**本轮不建 DTO**。

## 4. 两只 DTO vs 一只带 Option 的 DTO（派单要求给理由）

**建议两只**（若将来收敛）：

- `OrgGroupSummary { id, name, unit_id, type, creator, create_time }`
- `OrgPermissionSettingSummary { id, name, unit_id, creator, create_time }`

一只带 `type: Option<String>` 的 DTO 需要 `#[serde(skip_serializing_if = "Option::is_none")]` 才不会在
permission 回执里多出 `"type": null`；这会把「键集由类型决定」变成「由运行时值决定」，
契约测试和字段清单都更难写，也没有任何复用收益（两张表的字段本来就不同）。

## 5. 需要拍板的口径（阻塞点）

两条路都要有人拍：

- **A. 统一 NULL 口径为 lenient**（NULL → `""`）：把 strict 两处改成 Option + unwrap，然后 3+3 全可用 DTO。
  代价：strict 两处从「NULL 时 500」变成「NULL 时空串」——是行为变更（虽然更稳）。
- **B. 保住 strict 语义**：只给 A/B 两个 2 处子集建 DTO（低于门槛），或者给每张表建两只 DTO（lenient/strict 各一），
  明显增加结构负担。

本单没有自决，按纪律停在判定。

## 6. 门禁（exit code）

| 命令（`oa4rust/backend/`） | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --all -- --check` | **1（外部在途）** | 红在 `attendance_core_entity/src/lib.rs:305` 与 `search/src/lib.rs:849` 的 `IdDeletedRow` 排版——**不是本单的文件**（本单零代码改动），是并行成员正在收敛的另一批 |
| `cargo check --workspace --all-targets` | 0 | `Finished dev profile … in 44.84s` |
| 四份 snapshot --check | 0 | field_inventory OK 无漂移；openapi 2 文件；generated tests 66/1871；generated artifacts 2 组 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

目标 crate test 本轮不需要：没有任何 crate 被改。

## Captain 决定（2026-12-21）

- 选 **B**：不改 NULL 口径（strict 两处保持现状），本族 4 个子集均低于 ≥3 门槛，**本轮不建 DTO**，留作后续。
- 理由：重构任务不改行为；若要把 strict 改 lenient（500→空串），须另立单并以真实 NULL 数据为证据，而不是顺手统一。
- 后续若 A 簇（778/878）或 B 簇（1508/1596）再添第 3 处，优先建 **两只** DTO（OrgGroupSummary 带 type、OrgPermissionSettingSummary 不带），不使用带 Option 的单只 DTO。
