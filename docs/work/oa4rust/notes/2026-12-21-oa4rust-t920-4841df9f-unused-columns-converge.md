# unused_columns=65 定性 + A 类单 crate 收敛（t920 续）

- 日期：2026-12-21
- 前序：`2026-12-21-oa4rust-t920-4ab220f7-unused-columns.md`（只列清单 + 16 条 count 定性，未做修复/收敛）。本轮接着做完整定性与最小收敛。
- 数据来源：`oa4rust/backend/scripts/field_inventory.snapshot.json`（surface crate）。
- 工具口径：`unused_columns = select_columns − (serialized_keys ∪ row_columns)`。`_row_columns_in` 只认接收者变量名为 `row` 的 `row.get()/try_get()`；`RETURNING` 与派生表/子查询投影递归计入外层——这三点制造大量假阳性。

## 1. 定性口径

- **A 真无用**：SELECT 了但从未被读/序列化，可安全删列。
- **B 假阳**：工具口径限制导致误报，代码实际消费了，不改。
- **C 本该返回却丢了**：响应契约要求但没序列化/没 SELECT；需补回。

## 2. 65 条完整定性

### B 假阳（不改）

| 类别 | handler | 原因 |
|---|---|---|
| count（16 条） | `designer_list_flows`、`draft_list_my_*`、`handover_list_*`、`read_list_count_application`、`review_u2_v2_search`、`task_list_count_application`、`task_list_my_*`、`taskcompleted_list_count_application`、`taskcompleted_list_my_filter/paging`、`u2_att_batch_zip`、`u2_snap_manage_paging`、`work_list_count_application`、`work_list_my_*`、`workcompleted_list_count_application` | `SELECT COUNT(*)` 进响应信封 `count` 字段，非 `data` 序列化键 |
| 子查询列名递归（6 条） | `read_list_my_filter/paging`、`readcompleted_list_my_filter/paging` 的 `name` | `COALESCE((SELECT pd.name …), …) AS "xprocessName"`，内层 `name` 被递归计入外层，实际以别名 `xprocessName` 消费 |
| 同上 | `task_list_my_*` 的 `xactivityArrivedTime` | 子查询投影别名 `pp_due_time`，`TaskPagingRow` 读 `pp_due_time` |
| 同上 | `work_list_my_*` 的 `activity` | 子查询投影别名 `activity_name`，`WorkPagingRow` 读 `activity_name` |
| 接收者名非 `row`（19 条） | `snap_u2_restore` 的 18 列 | 源码用 `snap.get()`（接收者名 `snap`）读后 INSERT 到 `pp_c_work`，工具只认 `row.get` |
| 局部闭包键 | `u2_att_list_work_with_files` 的 `creator` | `u2_att_json_from_file` 用 `s("creator")` 映射到响应键 `person` |
| 链式 get | `u4_work_read_access` 的 `allowed` | `.get::<_,bool>("allowed")` 接收者是 `query_one` 结果变量，非 `row` |

### A 真无用（本轮收敛 1 处，其余如实记录未收敛）

| handler | 列 | 判据 | 本轮处理 |
|---|---|---|---|
| `preview_surface` | `category`, `name` | `SurfacePreviewRow::from_row` 只读 `id`/`content`（`creator` 供 `require_actor_opt` 鉴权），二列从不进响应 | **已收敛：SELECT 收窄为 `id, content, creator`** |
| `form_v2_lookup_workorworkcompleted_*` | `xapplication`, `xapplicationName`, `xcreatorPerson`, `xname` | fallback 分支用 `IdTimeRow::from_row` 只读三键 | 未收敛（超出「一个 crate 最小收敛」目标，留后续单） |
| `record_*` 族（6 个 handler） | `xjob`, `xtitle`, `xwork` | 派生表宽投影，外层只读 `IdTimeRow`/`RecordRow` 的键 | 未收敛（同 t201 worklog 已收敛，record 族未，留后续单） |
| `data_work_id` | `one` | `SELECT 1 AS one … UNION ALL` 存在性检查，常量别名不读 | 未收敛 |
| `work_u2_v3_retract` | `id`, `xid` | `SELECT xid, xjob` 只读 `xjob`；`SELECT id` 做 exists 检查 | 未收敛 |

### C 类

本轮**未发现确证的 C**。一个候选：`u2_snap_manage_cursor` 的 `sequence`——`u2_snap_manage_paging` 显式序列化了 `sequence`，cursor 版用 `u2_snap_json`（不含）。但二者同出自提交 `eeb5097d6`，且分页版是 `u2_paged_result(data,total)`、cursor 版是 `legacy_success(data,count,0)`，属两套响应口径；无前端消费证据表明 next/prev 端点期望 `sequence`。按「不确证不猜改」原则不修，记为观察项。

## 3. A 类收敛实施（preview_surface）

- `surface.rs:122`：`SELECT id, name, category, content, creator …` → `SELECT id, content, creator …`。
- `dto/surface.rs`：`SurfacePreviewRow::from_row` 注释同步（说明 name/category 已收敛）。
- 新增可证伪契约测试 `dto_contract_surface_preview_select_is_narrow`：断言 `preview_surface` 的 SELECT 投影恰好是 `[id, content, creator]`。

## 4. 测试（RED → GREEN → 注入反证）

在 `rust:1.100-bookworm` 容器内跑（本机 Windows 宿主因 `printpdf` MinGW 链接上限 `export ordinal too large` 无法 cargo test，非本改动问题；`cargo check` 本机通过）：

| 阶段 | 命令 | 结果 |
|---|---|---|
| RED（SQL 仍 5 列） | `cargo test -p processplatform_assemble_surface dto_contract_surface_preview_select_is_narrow` | FAILED：`left: ["id","name","category","content","creator"] right: ["id","content","creator"]`，EXIT=101 |
| GREEN（收窄后） | `cargo test -p processplatform_assemble_surface dto::surface` | ok，EXIT=0 |
| 全 crate 单测 | `cargo test -p processplatform_assemble_surface`（lib） | 787 passed / 0 failed / 12 ignored |
| 注入反证 | 临时把 SQL 改回宽投影 | 新测试 FAILED，EXIT=101；还原后 `surface.rs` SHA256 前后一致（`8AAB4335…B81B199`），SHA_MATCH=True |

集成测试 `attachment_list_work_gate`（`attachment_list_work_requires_session_and_work_access`）失败原因为 `Connection refused`（容器无 DATABASE_URL 指向的 PG），属环境依赖，与本改动无关；本改动只改 SQL 文本 + DTO 测试，787 个单测已覆盖。

## 5. 三份 snapshot 计数变化

| 快照 | 改前 | 改后 | 结论 |
|---|---|---|---|
| `field_inventory.snapshot.json` | unused_columns=65 | **unused_columns=63** | 删 `preview_surface` 的 `category`/`name` 两列，符合预期；diff 仅 preview_surface 一条 + 并行 teammate t889 新增 `dto/id_row.rs` 纳入 source_files |
| `row_type_audit.snapshot.json` | OK | OK | 不受影响 |
| `entity_nullability_audit.snapshot.json` | OK | OK | 不受影响 |

三份 `--check` 全部 exit 0。

## 6. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo check -p processplatform_assemble_surface --lib`（本机） | 0 |
| `cargo fmt --check`（本机） | 0 |
| `cargo test -p processplatform_assemble_surface`（容器，lib 787 passed） | 0（lib）/ 集成测试因无 PG 失败（环境依赖） |
| `python scripts/field_inventory_snapshot.py --check` | 0 |
| `python scripts/row_type_audit.py --check` | 0 |
| `python scripts/entity_nullability_audit.py --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 7. 变更文件

- `oa4rust/backend/crates/processplatform_assemble_surface/src/surface.rs`
- `oa4rust/backend/crates/processplatform_assemble_surface/src/dto/surface.rs`
- `oa4rust/backend/scripts/field_inventory.snapshot.json`
- 本 note

未 git add/commit/push；未碰 `.local_keys`；未改其他 crate。
