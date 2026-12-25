# t688 snap 列表/类型读口 Session 与 work 归属门控

## 元数据（6 项）

- 任务: t688（attempt 2，修 t460 同族读口漏门）
- 日期: 2026-12-25
- 状态: PASS（真库 RED→GREEN，13 读口全覆盖）
- 范围: 仅 `oa4rust/backend/crates/processplatform_assemble_surface/` 与本台账
- 提交: 追加提交（不改写历史提交）
- 关联: t460 `snap_u2_get` / `snap_work_read_access`、t685 巡检

## 依据

`oa4rust/backend/crates/processplatform_assemble_surface/src/snap.rs`
已有 `snap_u2_get`（`:37`）的 `u4_require_session` + `snap_work_read_access` 门控，
但同文件 13 个列表/类型读口无 Session、无归属过滤，任意登录用户可列举或按
work/workCompleted 查询他人 snap 元数据（`U2_SNAP_COLS` 含 title、work、person、
application、process、creatorPerson 等 18 列；不含 `xdata`）。路由见同 crate
`src/routes.rs:779-780,783-787,1146-1151`。`u4_work_read_access`（`src/guards.rs:130-152`）
口径为 admin ∪ `x_work.creator=actor` ∪ `x_task.person=actor`。

## 改动

- `oa4rust/backend/crates/processplatform_assemble_surface/src/snap.rs`：
  13 个读口全部补 `session: Option<Extension<shared::session::Session>>` +
  `u4_require_session`：
  - 6 个游标列表（`snap_u2_list_next_count`、`snap_u2_list_prev_count`、
    `snap_list_id_next_count_application_applicationFlag`、
    `snap_list_id_prev_count_application_applicationFlag`、
    `snap_list_id_next_count_process_processFlag`、
    `snap_list_id_prev_count_process_processFlag`）先经新增
    `snap_anchor_read_access` 校验锚点 `xwork` 归属（锚点缺失或空 `xwork` 非 admin
    fail-closed 403），再经新增 `snap_filter_rows_by_work_access` 按
    `u4_work_read_access` 同口径过滤结果行；admin 全量放行。
  - 2 个 my 列表（`snap_list_my_paging_page_size_size`、
    `snap_list_my_filter_page_size_size`）经 `u2_snap_list_offset` 的
    `Some(("xperson", &session.person_unique))` 仅返回本人行，admin 亦仅本人。
  - 5 个 type 读口（`snap_u2_work_type_snap/abandoned/suspend`、
    `snap_u2_workcompleted_type_snapworkcompleted/abandonedworkcompleted`）
    在 `u2_snap_by_type` 前调用 `u4_work_read_access` 校验路径 work/workCompleted。
- `oa4rust/backend/crates/processplatform_assemble_surface/tests/snap_read_work_access_contract.rs`（新增）：
  真库契约，覆盖 13 个读口 × 匿名/A/B/admin，断言匿名 401、B 403 或不含 A canary、
  A/admin 200 可见自身/全量 canary、my 列表按 `xperson` 过滤。

## 验证

- RED（修复前，真库 `DB_REQUIRED=1`）：匿名 GET
  `/processplatform/assemble/surface/snap/list/t688-anchor/next/10` 返回 200
  且含 `t688-canary-earlier`（期望 401），契约失败。
- GREEN（修复后）：`snap_read_work_access_contract` 1 passed / 0 failed / 0 ignored。
- 定向编译：`cargo check --tests -p processplatform_assemble_surface` 通过。

## 结果

13 个读口全部收口，既有 `snap_u2_get` / `*_manage` / `snap_u2_download` 门未改；
未改 `u2_support.rs` 既有只读助手签名，零路由变更、零前端影响。

## 遗留风险

1. 非 admin 的游标/类型列表对无权限 work 直接返回 403（不做 404 模糊化）；
   前端当前仅调用 `snap/{workId}` 单读，无列表调用方。
2. `xwork` 为空的历史 snap 行非 admin 不可列举，仅 admin 可见，属 fail-closed 口径。
3. 结果行归属过滤在每次请求多一次只读查询返回本人可访问 work 集合，
   单页上限 500 行；若数据量增大可下沉为 SQL 谓词。
