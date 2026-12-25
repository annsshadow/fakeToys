# unused_columns=46 终账（t938）

- 日期：2026-12-21
- 数据来源：`oa4rust/backend/scripts/field_inventory.snapshot.json`（surface crate = `processplatform_assemble_surface`，summary `unused_columns=46`，handlers=685 / selects=539 / serialized_keys=81 / unbacked_keys=97 / unparsed=174）。
- 前序：[t920 65 条清单](2026-12-21-oa4rust-t920-4ab220f7-unused-columns.md) → t920 收敛 → t926（63→59）→ t930（59→46，6 处 A 类真无用已收敛）。
- **结论：现存 46 条全部为 B 类假阳性（工具口径造成的假象），无 A 类真无用、无 C 类未确证。本轮不改任何 Rust 代码，仅落终账。**

## 0. 工具口径（为什么会有 B 类）

`field_inventory_snapshot.py` 的判定式：

```
unused_columns = select_columns - (serialized_keys ∪ row_columns ∪ consumed_keys)
```

- `select_columns`：SQL 里出现的投影列（含子查询递归合并的投影列）。
- `serialized_keys`：写进响应 DTO 的键；`row_columns`：本函数内 `row.get("列")` 显式读取的键。
- `consumed_keys`：**只登记 INSERT 消费**，不解析 WHERE / JOIN / 子查询 / 位置读取 / `snap.get` / 跨 helper 读取。

因此凡「SQL 投影了、但消费方式不在上述枚举内」的列都会被误记为 unused。下面 46 条逐条给出真实消费点，全部属 B。工具对无法解析的 handler（174 个）另出 WARN，与本清单无关。

## 1. 46 条逐条定性表

crate 列均为 `processplatform_assemble_surface`（下表省略）。判定：B = 假阳性并给出代码依据；C = 未确证；A = 真无用（本轮为 0）。

### 1.1 COUNT 信封列（15 条，B）

统一机制：`SELECT COUNT(*)::bigint AS count ...` 的结果经 `.get(0)` **位置读取**进入分页/legacy 信封，不是 `row.get("count")`。工具不登记位置读取，故把 `count` 误记为 unused。代表证据：`read.rs:110-115`、`task.rs:330-339`、`work.rs:375-382`、`u2_support.rs:684-692`（u2_att_batch_zip）、`u2_support.rs:993-998`（u2_snap_manage_paging）；其余同构。

| # | handler | 列 | 判定 | 代码依据 |
|---|---|---|---|---|
| 1 | designer_list_flows | count | B | COUNT 位置读取进信封，同上机制 |
| 2 | draft_list_my_paging_page_size_size_core | count | B | 同上 |
| 3 | handover_list_paging_page_size_size_core | count | B | 同上 |
| 4 | read_list_count_application | count | B | `read.rs:110-115` `SELECT COUNT(*) ... .get(0)` |
| 5 | review_u2_v2_search | count | B | 同上机制 |
| 6 | task_list_count_application | count | B | 同上机制 |
| 7 | task_list_my_paging_page_size_size_core | count | B | `task.rs:330-339` `SELECT COUNT(*) ... .get(0)` |
| 8 | taskcompleted_list_count_application | count | B | 同上机制 |
| 9 | taskcompleted_list_my_filter_page_size_size_core | count | B | 同上机制 |
| 10 | taskcompleted_list_my_paging_page_size_size_core | count | B | 同上机制 |
| 11 | u2_att_batch_zip | count | B | `u2_support.rs:684-692` owner_sql COUNT `.get(0)` |
| 12 | u2_snap_manage_paging | count | B | `u2_support.rs:993-998` `SELECT COUNT(*)::bigint` `.get(0)` |
| 13 | work_list_count_application | count | B | 同上机制 |
| 14 | work_list_my_paging_page_size_size_core | count | B | `work.rs:375-382` `SELECT COUNT(*) ... .get(0)` |
| 15 | workcompleted_list_count_application | count | B | 同上机制 |

### 1.2 子查询投影列被外层表达式消费（6 条，B）

工具递归合并子查询的所有投影列，但不把「被外层 COALESCE / 别名消费」登记为 consumed。

| # | handler | 列 | 判定 | 代码依据 |
|---|---|---|---|---|
| 16 | read_list_my_filter_page_size_size_core | name | B | `read.rs:266` `COALESCE((SELECT pd.name FROM x_process_definition pd ...), w.process, '') AS "xprocessName"` |
| 17 | read_list_my_paging_page_size_size_core | name | B | `read.rs:309` 同上 |
| 18 | readcompleted_list_my_filter_page_size_size_core | name | B | `readcompleted.rs:250` 同上 |
| 19 | readcompleted_list_my_paging_page_size_size_core | name | B | `readcompleted.rs:293` 同上 |
| 20 | task_list_my_paging_page_size_size_core | xactivityArrivedTime | B | `task.rs:318` `COALESCE((SELECT w."xactivityArrivedTime" FROM pp_c_work w ORDER BY w."xcreateTime" DESC LIMIT 1), '')::text AS pp_due_time` |
| 21 | work_list_my_paging_page_size_size_core | activity | B | `work.rs:320` `COALESCE((SELECT t.activity FROM x_task t ...), '') AS activity_name` |

### 1.3 派生表内投影列被外层 WHERE 过滤（4 条，B）

| # | handler | 列 | 判定 | 代码依据 |
|---|---|---|---|---|
| 22 | record_list_job_job | xjob | B | `record.rs:39` `... AS rec WHERE rec.xjob = $1` |
| 23 | record_list_job_job_paging_page_size_size | xjob | B | `record.rs:62` `... AS rec WHERE rec.xjob = $1` |
| 24 | record_list_workorworkcompleted_workOrWorkCompleted | xwork | B | `record.rs:88` `... AS rec WHERE rec.xwork = $1` |
| 25 | record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core | xwork | B | `record.rs:113` `... AS rec WHERE rec.xwork = $1` |

（注：t930 已收敛这 4 个 handler 的 xtitle / xjob↔xwork 等 A 类列，保留下来的 xjob/xwork 正是 WHERE 过滤列，不可再删。）

### 1.4 snap 快照整行依赖（18 条，B）

`snap.rs:82` `SELECT {U2_SNAP_COLS}, "xdata" FROM pp_c_snap WHERE id = $1 FOR UPDATE`；`snap.rs:92-101` 用 `snap.get("xjob"/"xtitle"/"xapplication"/"xapplicationName"/"xprocess"/"xprocessName"/"xcreatorPerson"/"xidentity"/"xunit"/"xcreateTime")` 读 10 列进 restore INSERT（`snap.rs:105-108`）；`U2_SNAP_COLS` 定义于 `snap.rs:476-478`。工具不识别 `snap.get` 前缀（只认 `row.get`），故整组被误记 unused。

| # | handler | 列 | 判定 | 代码依据 |
|---|---|---|---|---|
| 26–43 | snap_u2_restore | xactivity, xactivityName, xapplication, xapplicationName, xcreateTime, xcreatorPerson, xdata, xidentity, xjob, xperson, xprocess, xprocessName, xtitle, xtype, xunit, xupdateTime, xwork, xworkCompleted | 全 B | `snap.rs:82/92-101/476-478` 快照整行 + snap.get 消费 |

### 1.5 权限条件 / 跨 helper / 共享常量投影（3 条，B）

| # | handler | 列 | 判定 | 代码依据 |
|---|---|---|---|---|
| 44 | u4_work_read_access | allowed | B | `guards.rs:141` `SELECT (EXISTS(...) OR EXISTS(...)) AS allowed`，`guards.rs:146` `.get::<_, bool>("allowed")` 做 403 判定；工具不登记别名读取 |
| 45 | u2_att_list_work_with_files | creator | B | `u2_support.rs:366` 投影 `creator`，`u2_support.rs:298` helper `u2_att_json_from_file` 内 `("person", s("creator"))` 消费；工具只扫本函数 `row.get`，不跨 helper |
| 46 | u2_snap_manage_cursor | sequence | B | `u2_support.rs:1047` `SELECT {U2_SNAP_MANAGE_COLS} ...` 含 sequence（常量定义 `snap.rs:480-483`）；姊妹端点 `u2_snap_manage_paging` 在 `u2_support.rs:1019` `m.insert("sequence", u2_s(row, "sequence"))` 真正消费，cursor 为同常量投影超集 |

## 2. 总数核对

| 分组 | 条数 |
|---|---|
| 1.1 COUNT 信封列 | 15 |
| 1.2 子查询投影列 | 6 |
| 1.3 派生表 WHERE 过滤列 | 4 |
| 1.4 snap 快照整行列 | 18 |
| 1.5 权限/跨 helper/共享常量 | 3 |
| **合计** | **46** |

与 `field_inventory.snapshot.json` summary `unused_columns=46` 一致。判定分布：**A=0，B=46，C=0**。无剩余 A 类，无需按前几轮流程做契约+注入+快照收敛。

## 3. 门禁

本轮仅新增/编辑 note，未改任何 Rust 代码；按任务要求只跑快照与文档完整性门禁。

| 门禁 | 结果 |
|---|---|
| `python scripts/field_inventory_snapshot.py --check`（cwd `oa4rust/backend`） | EXIT=0，`field-inventory: OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)`，无漂移 |
| `node scripts/check-docs-integrity.mjs`（cwd 仓库根） | EXIT=0，58 份 solutions / 58 份有 module / 校验 67 module 路径 + 51 正文路径 + 18 互链，失效 0；tracked 7689、临时产物 0；规模指标 5 项通过 |

（`field_inventory --check` 的 WARN 行是工具对 174 个 unparsed handler 的常规提示，工具最终判 OK，与本次 note 改动无关。）

## 4. 纪律

- 未碰 `.local.keys` 及任何真值；未做 `git add` / `commit` / `push`。
- 未改任何 Rust 产品代码或快照文件（快照与 HEAD 一致，仅补文档）。
