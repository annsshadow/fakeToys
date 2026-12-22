# e2e-live 最小业务种子（t345 attempt 4）：核验与收口

- 日期：2026-12-19
- 任务：t345（P1-5 e2e-live 种子：部门/组织人员/待办/待审文档 + 权限）
- 范围：`.github/workflows/oa4rust-web.yml`、本文件。migrations 只读。不改 spec 断言、不动 git。

## 1. 结论：t345 的四块目标前序任务已全部落地，本轮做核验 + 一处注释订正

captain 指引：t347 已定案 e2e-live 403（CSRF 门的 Origin 校验，非 RBAC），t348 已落地待审批任务与待审文档种子。本轮按当前工作树逐项核验，确认四块目标齐备，并对 workflow 中一处过时注释做了最小订正。

| t345 目标 | 落地位置（工作树） | 由谁落地 | 本轮核验 |
|---|---|---|---|
| 1 条部门 x_org_unit | `oa4rust-web.yml:184-186` Seed E2E organization data | t313/t345 早期 | ✅ 实测插入 + 幂等 |
| 若干组织人员 x_org_person | `oa4rust-web.yml:187-190`（3 人） | t313/t345 早期 | ✅ 实测插入 + 幂等 |
| E2E admin 有人员列表 API 权限 | `oa4rust-web.yml:163-169` Seed E2E admin（e2e-role=admin）+ `:228` APP_PUBLIC_ORIGIN | 账号 t313 早期 / Origin 修复 t347 | ✅ admin 角色谓词命中；Origin 口径见 §3 |
| 1 条待审批任务 x_task | `oa4rust-web.yml:206-208` Seed E2E business data | t348 | ✅ 实测插入 + 幂等 |
| 1 条待审文档 x_cms_data_document | `oa4rust-web.yml:209-211` | t348 | ✅ 实测插入 + 幂等 |

四块与 4 条 skip 条件逐条对应（只读 spec 核实）：

| skip | 条件 | 对应种子 |
|---|---|---|
| `live-gui-expanded.spec.ts:165` | `x_org_unit` 为空 | x_org_unit e2e-unit |
| `live-gui-expanded.spec.ts:169` | 该部门无名册（含 403 情形） | x_org_person e2e-person-1..3 + Origin 修复 |
| `r11-five-flows.spec.ts:28` | 登录人无待办 | x_task e2e-task-pending（person=e2e-admin） |
| `r11-five-flows.spec.ts:62` | 无待审文档 | x_cms_data_document e2e-document-pending |

## 2. 本轮唯一代码改动：订正过时注释

`oa4rust-web.yml` 的 Seed E2E organization data 步骤原注释（旧 175-179 行）写「已知未闭合……拒绝层尚未定案……剩下最可能是 Origin/CSRF 门」。这与 t347 已在真实实例定案并修复的事实矛盾，会误导后续维护者以为 403 仍未解决。改为：

```
# 这解除「无部门 / 无名册」两条 skip。选中部门后人员列表 POST 曾实测
# 403「没有权限执行该操作」，已由 t347 定案：是 CSRF 门要求 Cookie 写请求的
# Origin == APP_PUBLIC_ORIGIN，并非 RBAC（同一会话换 Bearer / 换 Origin 即 200）。
# 已在下面 Start backend 步骤配置 APP_PUBLIC_ORIGIN=http://127.0.0.1:5173 修复。
# 详见 docs/work/oa4rust/notes/2026-12-19-003-e2e-live-business-seed.md §2.2。
```

仅改注释，不改任何 seed SQL、步骤顺序或 spec。

## 3. 403 权限闭环依据（t347，本轮只读复核）

- 403 来自 `shared_http/src/middleware/token.rs:65-115` 的 `csrf_middleware`：Cookie 认证的写请求要求 `Origin == APP_PUBLIC_ORIGIN`；Bearer 不受限。
- workflow 的 `BASE_URL=http://127.0.0.1:5173/oa4rust/`（`:284`），Origin 判定取 scheme+host+port = `http://127.0.0.1:5173`（不含路径）。`APP_PUBLIC_ORIGIN=http://127.0.0.1:5173`（`:228`）与之相等，口径一致。
- 后端绑定 `127.0.0.1:3000`（`:222`），dev server `:5173` 把 `/api` 代理到 `:3000`（`LIVE_E2E_ENVIRONMENT.md:88`），浏览器真实源即 `http://127.0.0.1:5173`。修复后 t347 实测 Cookie+该 Origin → 200。

## 4. 验证证据（本轮真实执行）

### 4.1 YAML 语法

```
python -c "import yaml; d=yaml.safe_load(open('.github/workflows/oa4rust-web.yml')); ..."
→ YAML-OK steps= 20
→ 关键步骤齐全：Seed E2E admin / organization / business / Start backend / preflight
EXIT=0
```

### 4.2 一次性 PG 全量迁移 + 种子 SQL + 幂等（本轮实测）

环境：`postgres:16-alpine`（一次性容器 `oa4rust-t345-pg`，端口 55440，用完即删）。

1. 按文件名序应用 **122 个前向 migration**（跳过 `*_rollback.sql`）：
   - 首次 2 个失败：`037_add_deleted_at.sql`（缺 `schema_migrations` 最小表）、`051_seed_component_test_data.sql`（连锁缺 deleted_at 列）。真实后端 `--migrate-only` 会先建该最小表，手动补建后两者 OK。关键表与列全部就位：`auth_person` / `auth_role` / `auth_person_role` / `x_org_unit` / `x_org_person` / `x_task`（含 `deleted_at`/`task_status`/`person`）/ `x_cms_data_document`。
2. 执行与 workflow 一致的四段种子 SQL（口令哈希为本地占位，真实 workflow 是运行时 `openssl rand` 随机 + `::add-mask`，不入库）：
   - 第一遍：`INSERT 0 1` ×6 + `INSERT 0 3`（名册），`RUN1_EXIT=0`。
   - 第二遍：全部 `INSERT 0 0`（ON CONFLICT 幂等），`RUN2_EXIT=0`。
3. 谓词命中计数（与 spec skip 条件 / API 过滤条件一致）：

```
org_unit=1
org_person=3
todo_task=1     -- deleted_at IS NULL AND task_status IN ('active','pending','processing') AND person='e2e-admin'
review_doc=1    -- deleted_at IS NULL AND status='draft'
admin_role=1    -- auth_person_role JOIN auth_role name='admin' AND disable=false
```

容器已 `docker rm -f`，未留本机。

## 5. 仍未验证（如实记录，不为关门而报完成）

- **没有在 GitHub Actions 上实跑 e2e-live job**：本机无 Actions 环境。上面是不一次性 PG 上对真实 schema 的 SQL 验证 + workflow YAML 静态校验，不是浏览器端到端结论。
- **没有在本机起后端 + 前端 + 浏览器跑 Playwright**：Windows 上后端二进制因 printpdf 的 GNU ld export ordinal 上限无法链接（t348 已记录）；403 的 Origin 修复结论来自 t347 的本地 Linux 容器 + 预构建二进制行为矩阵，本轮只读复核，未重跑。
- 越过 skip 后用例的**后续业务链**（办理→详情→提交；审核二次确认→publish）依赖更多状态机数据，t348 已说明本种子只保证列表非空；本轮未改变这一现状。
- 因此本轮可确认的是：4 条数据/权限 skip 的**前置条件已被种子与 Origin 修复满足**；skip 是否真正在 CI 中转绿，需一次真实 e2e-live 实跑确认。

## 6. 结论回报口径

- 已由前序满足：部门、组织人员、待办、待审文档四类种子；403 权限 Origin 修复。
- 本轮补齐：订正 organization seed 过时的 403 注释；对真实 schema 做全量迁移 + 种子幂等 + 谓词实测，给出可复核证据。
- 仍无法验证：Actions 上的 e2e-live 端到端实跑、本机浏览器链路、skip 转绿后的后续业务链 —— 见 §5。
