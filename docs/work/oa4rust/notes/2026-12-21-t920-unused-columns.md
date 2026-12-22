# unused_columns=65 审计（t919）

- 终账见 [2026-12-21-t938-unused-columns-final-ledger.md](2026-12-21-t938-unused-columns-final-ledger.md)：65→46 收敛后 46 条逐条定性，全部 B 类假阳性、无剩余 A 类。
- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 数据来源：`oa4rust/backend/scripts/field_inventory.snapshot.json`（surface crate，summary `unused_columns=65`）。
- 结论：**本轮只完成列名清单与部分定性，未做 C 类修复，也未做 A 类收敛**（上下文不够，如实记录）。

## 1. 65 条明细（handler → 未消费列）

```
data_work_id                                       one
designer_list_flows                                count
draft_list_my_paging_page_size_size_core            count
form_v2_lookup_workorworkcompleted_workOrWorkCompleted   xapplication, xapplicationName, xcreatorPerson, xname
handover_list_paging_page_size_size_core            count
preview_surface                                    category, name
read_list_count_application                        count
read_list_my_filter_page_size_size_core             name
read_list_my_paging_page_size_size_core             name
readcompleted_list_my_filter_page_size_size_core    name
readcompleted_list_my_paging_page_size_size_core    name
record_id_manage                                   xjob, xtitle
record_job_job_manage                              xjob, xtitle
record_list_job_job                                xjob, xtitle, xwork
record_list_job_job_paging_page_size_size           xjob, xtitle, xwork
record_list_workorworkcompleted_workOrWorkCompleted  xjob, xwork
record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core  xjob, xwork
review_u2_v2_search                                count
snap_u2_restore                                    xactivity, xactivityName, xapplication, xapplicationName, xcreateTime,
                                                   xcreatorPerson, xdata, xidentity, xjob, xperson, xprocess, xprocessName,
                                                   xtitle, xtype, xunit, xupdateTime, xwork, xworkCompleted
task_list_count_application                        count
task_list_my_paging_page_size_size_core             count, xactivityArrivedTime
taskcompleted_list_count_application               count
taskcompleted_list_my_filter_page_size_size_core    count
taskcompleted_list_my_paging_page_size_size_core    count
u2_att_batch_zip                                   count
u2_att_list_work_with_files                        creator
u2_snap_manage_cursor                             sequence
u2_snap_manage_paging                              count
u4_work_read_access                               allowed
work_list_count_application                        count
work_list_my_paging_page_size_size_core             activity, count
work_u2_v3_retract                                 id, xid
workcompleted_list_count_application               count
```

## 2. 分类

### B（工具口径限制导致的假阳性）· 16 条 `count`

`count` 来自 `SELECT COUNT(*)`，它的去处是**响应信封的 count 字段**（`ActionResult::legacy_success(data, count, 0)`），不是 `data` 里的键；工具只统计 `data` 的序列化键，所以记成 unused。属 B。

涉及：`designer_list_flows`、`draft_list_my_paging_page_size_size_core`、`handover_list_paging_page_size_size_core`、`read_list_count_application`、`review_u2_v2_search`、`task_list_count_application`、`task_list_my_paging_page_size_size_core`、`taskcompleted_list_count_application`、`taskcompleted_list_my_filter_page_size_size_core`、`taskcompleted_list_my_paging_page_size_size_core`、`u2_att_batch_zip`、`u2_snap_manage_paging`、`work_list_count_application`、`work_list_my_paging_page_size_size_core`、`workcompleted_list_count_application`（15 个 handler；其中 `task_list_my...` 与 `work_list_my...` 还各有一个非 count 列）。

### 待审计（A 或 C，需逐个读 handler）

- `snap_u2_restore`（17 列）：`RETURNING` 了一大片，但响应可能只回一部分 → 若是 A，应收窄 RETURNING；若是 C，说明有字段没回。
- `form_v2_lookup_workorworkcompleted_workOrWorkCompleted`（4 列）。
- `record_*` 族（`xjob/xtitle/xwork`）：列表只展示了部分列？
- `preview_surface`（category/name）、`u2_att_list_work_with_files`（creator）、`u2_snap_manage_cursor`（sequence）、`work_u2_v3_retract`（id/xid）、`u4_work_read_access`（allowed）、`data_work_id`（one）、`read*_list_my...`（name）。

这些必须逐个读 SQL 与响应构造才能定性；本轮没做到。

## 3. 未完成

- C 类修复：未做（还没确认任何 C）。
- A 类单 crate 收敛：未做。
- 注入/测试：未做。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check`、`check --workspace --all-targets`、目标 crate test、三份 snapshot --check | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
