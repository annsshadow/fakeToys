# e2e-live 业务种子（第二批）：待审批任务 + 待审文档

- 日期：2026-12-19（工作树取证时间 2026-12-18）
- 任务：t348（承接 t345 的未闭合项）
- 改动面：`.github/workflows/oa4rust-web.yml`（e2e-live job 的 `Seed E2E organization data` 之后新增 `Seed E2E business data`）+ 本文件。
- 不改 spec：`oa4rust/e2e/r11-five-flows.spec.ts`。

## 1. 解除哪两条 skip

| spec:行 | skip 条件 | 需要的种子 |
|---|---|---|
| `oa4rust/e2e/r11-five-flows.spec.ts:28` | `approval-todo-list` 的 `li` 数为 0 | 登录人可见的 1 条待办任务 |
| `oa4rust/e2e/r11-five-flows.spec.ts:62` | `content-review-row` 数为 0（且 `#review-status` 切 all 后仍为 0） | 1 条待审文档 |

## 2. 表 / 列 / 过滤条件的依据（只读代码与 migrations）

### 待办任务

- 前端：`oa4rust/frontend/apps/desktop/src/views/ApprovalTodo.vue` 调 `approvalTaskService.listTodo()`，
  facade 是 `oa4rust/frontend/packages/apis/src/domainFacades.ts:93`
  `GET ${SURFACE}/task/list/my/paging/1/size/20`。
- 后端：`oa4rust/backend/crates/processplatform_assemble_surface/src/task.rs:300`
  `task_list_my_paging_page_size_size_core`：
  `FROM x_task t WHERE t.deleted_at IS NULL AND t.task_status IN ('active','pending','processing') AND t.person = $3`
  （count 同谓词）。`$3` 是 `sess.person_unique`，而 `Session.person_unique` 来自
  `auth_person.unique_id`（`oa4rust/backend/crates/auth/src/lib.rs:240`）= seed 的 `e2e-admin`。
- 表结构：`x_task` 建在 `oa4rust/backend/migrations/020_create_processplatform_tables.sql:17`，
  后续 migration 追加了可空列。**必填只有 `id`、`work`**（一次性 PG 上 `information_schema` 实查）。

### 待审文档

- 前端：`oa4rust/frontend/apps/desktop/src/views/ContentReviewView.vue` 调
  `contentCenterService.listForReview()`，facade 是 `domainFacades.ts:242`
  `POST /document/filter/list/1/size/50/manager`；视图默认 `selectedStatus='draft'`
  （`status` 为空或 `draft` 时命中），所以种子用 `status='draft'`。
- 后端：`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 的
  `document_filter_paging_manager_u3`：先 `u2_require_admin`（seed 的 `e2e-role` 是 admin，放行），
  再用 `document_filter_where`：**只过滤 `deleted_at IS NULL`**（body `{}` 不加其它条件），
  最后 `list_from_table_filtered_legacy("x_cms_data_document", ...)`。
- 表结构：`x_cms_data_document` 建在 `oa4rust/backend/migrations/023_create_cms_assemble_tables.sql:211`，
  后续 migration 追加列。**必填只有 `id`、`is_top`（有默认值）**（同上实查）。

## 3. 新增的 seed SQL（工作流里同名步骤）

```sql
INSERT INTO x_task (id, title, work, person, task_status, create_time, application_name, activity_name)
VALUES ('e2e-task-pending', 'E2E 待审批任务', 'e2e-work', 'e2e-admin', 'active', NOW(), 'E2E 应用', 'E2E 活动')
ON CONFLICT (id) DO NOTHING;
INSERT INTO x_cms_data_document (id, title, content, status, creator, author_id, create_time)
VALUES ('e2e-document-pending', 'E2E 待审文档', 'E2E 文档内容', 'draft', 'e2e-admin', 'e2e-admin', NOW())
ON CONFLICT (id) DO NOTHING;
```

## 4. 验证证据（真跑过）

在一次性 `postgres:16-alpine` 容器上：先建 `schema_migrations` 最小表，再按文件名序应用
**122 个前向 migration**（跳过 `*_rollback.sql`）→ 全部成功（FAILS=0）。然后：

```
首次执行：INSERT 0 1 / INSERT 0 1  （exit 0）
再次执行：INSERT 0 0 / INSERT 0 0  （exit 0，ON CONFLICT 幂等）
SELECT count(*) FROM x_task WHERE deleted_at IS NULL
  AND task_status IN ('active','pending','processing') AND person='e2e-admin';  -- 1
SELECT count(*) FROM x_cms_data_document WHERE deleted_at IS NULL;                -- 1
```

容器用完即删，未留在本机。

## 5. 未验证项（如实记录）

- **没有实跑 Playwright E2E**：本机没有起前端 dev server + 浏览器 + 后端的组合
  （Windows 上后端二进制因 printpdf 的 GNU ld export ordinal 上限无法链接）。
  因此「补种子后 skip 条件被越过」是从上面的 SQL 谓词等价查询推断的，**不是** E2E 实跑结论。
- 越过 skip 之后，两条用例的后续步骤（办理→详情→提交；审核二次确认→publish）还依赖更多
  业务数据/状态机（如 work、审批活动、文档发布前置）。本轮**只保证列表非空**，
  后续链路是否会因其它数据缺失而失败，未验证。
- 权限层：`live-gui-expanded` 的 403 仍未定案（见 `docs/work/oa4rust/notes/2026-12-19-003-e2e-live-business-seed.md` §2），
  与本批种子无关。
