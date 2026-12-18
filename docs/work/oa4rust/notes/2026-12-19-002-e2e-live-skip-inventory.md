# e2e-live：skip 清单与真实解除条件（定性）

- 日期：2026-12-19（文件名按派单编号；本机时钟为 2026-12-18）
- 来源：`docs/work/cross/audits/2026-12-19-001-evolution-roadmap-round2.md` §3 P1-5
- 证据来源：t313（srv-oc）的逐条实测结论（由 captain 转述）+ 本文件对源码/工作流的核对。
  **本文件只做定性，不补种子、不改 spec、不跑实机 E2E。**

## 0. 「4 个 skip」指哪 4 个

`e2e-live` job（`oa4rust-web.yml:127`）跑的是 `--project=live-chromium`，即全部 `**/*.spec.ts`。
HEAD 上 `e2e/*.spec.ts` 一共有 **18 处 `test.skip(...)`**：

- **数据/权限依赖的 4 条**（任务里说的「4 个 skip」）：`live-gui-expanded.spec.ts:165`、`:169`、`r11-five-flows.spec.ts:28`、`:62`。
- 其余为**缺功能**（页面/控件已裁撤，测试过时）与**缺环境**（部署不可达）。

下表全量列出，避免只盯着 4 条而漏掉同一类问题。

## 1. e2e-live 完整依赖链（`oa4rust-web.yml`，逐行核对）

| 行号 | 步骤 | 作用 / 依赖 |
|---|---|---|
| `:127-130` | `e2e-live:` job | `if: github.event_name == 'workflow_dispatch'`（只在手动触发时跑，不阻塞 PR）、`runs-on: ubuntu-24.04`、`timeout-minutes: 45` |
| `:132` | checkout | 仓库源码 |
| `:133-135` | `uses: ./scripts/postgres-service` | **自起 PG**（composite action，容器名 `ci-postgres-<run>-<job>`） |
| `:136-139` | Install Rust 1.100.1 | 编译后端 |
| `:140-144` | cargo registry cache | 加速 |
| `:145-150` | Apply migrations | `cargo run --bin oa4rust -- --migrate-only`，`DATABASE_URL=postgres://oa4rust:password@localhost:5432/oa4rust` |
| `:151-169` | Seed E2E admin | 运行时随机口令（不入库），写 `auth_person` / `auth_role` / `auth_person_role`；导出 `E2E_USERNAME` / `E2E_PASSWORD` |
| `:170-188` | Start backend | `OA4RUST_BIND_ADDR=127.0.0.1:3000`（回环绑定才过 MCP 门禁），后台跑并等 `:3000` 监听 |
| `:189-192` | Setup Node 22 | |
| `:193-198` | Activate pnpm | `corepack prepare pnpm@11.25.0` |
| `:199-201` | Install frontend deps | `pnpm install --frozen-lockfile` |
| `:202-204` | Install Playwright chromium | `playwright install --with-deps chromium` |
| `:205-214` | Start desktop dev server | `pnpm dev` 后台，等 `http://127.0.0.1:5173/oa4rust/` |
| `:215-228` | E2E preflight | 用 curl 判 `:3000` 与 `:5173/oa4rust/`；任一不可达 → `::warning::E2E 跳过：…` 且 `run=false`（**显式跳过，不假绿**） |
| `:229-231` | Enumerate specs | `pnpm test:e2e:list`（不依赖浏览器与后端，本机实测 `Total: 126 tests in 7 files`，exit 0） |
| `:232-237` | Run Playwright | `BASE_URL=http://127.0.0.1:5173/oa4rust/`、`pnpm exec playwright test --project=live-chromium`（`if: steps.preflight.outputs.run == 'true'`） |
| `:238-246` | Upload artifacts | `playwright-report/`、`test-results/` |

结论：需要的外部输入只有 **PG**（workflow 自起）与 **浏览器**（workflow 自装）；其余是仓库内可复现的。这也是为什么它**不必**进 PR CI，但可以在 dispatch 时真跑。

## 2. 已修的环境缺口：`/oa4rust-api` 代理缺失

- 现象：dev/e2e 下**所有** API 调用 404，登录页显示「请求的资源不存在」。
- 根因：应用 `main.ts` 统一 `api.setBase('/oa4rust-api')`（子路径部署）；生产由 nginx 去掉前缀，dev 没有 nginx，而 `vite.config.ts` 没有对应代理。
- 修复：`oa4rust/frontend/apps/desktop/vite.config.ts` 增加 `/oa4rust-api` 代理并 `rewrite` 去掉前缀（提交 `14578cfd4`，与 t313 的 skip 文案改动同一提交）。当前文件 `:49-61` 可见该代理与既有 `/api`、`/ws`、`/openapi` 并列。
- 意义：在没有这条代理时，任何 live E2E 都会失败在「API 全 404」，**不是**业务缺陷；现在这条噪声已消失，剩下的 skip/失败才具有判读价值。

## 3. skip 清单

分类：**缺种子**（补业务数据即可）、**缺权限**（需账号/角色/数据权限配置）、**缺功能**（页面或控件已不存在，测试过时）、**缺环境**（部署不可达）。
「本机可验证」= 在 Windows 上自起 PG + 后端 + vite 即可复现该 skip 的判定；「仅 CI」= 依赖部署的 `BASE_URL`。

| 文件:行号 | skip 条件原文 | 分类 | 真实解除条件（具体到表名/角色） | 本机 or CI | 归属 |
|---|---|---|---|---|---|
| `live-gui-expanded.spec.ts:165` | `if ((await dept.count()) === 0) test.skip(true, '测试库无部门数据（x_org_unit 为空）：现行通讯录须先选部门才渲染名册')` | 缺种子 | 1 条 `x_org_unit` 行 | 本机可验证 | t313 种子 |
| `live-gui-expanded.spec.ts:169` | `if ((await list.locator('li.person-row').count()) === 0) test.skip(true, '该部门无名册数据：测试库组织人员为空（有数据但账号无权限时实测显示 403「没有权限执行该操作」）')` | **缺种子 + 缺权限** | `x_org_person` 行，**且**账号对人员列表 API 有权限（否则 403） | 本机可验证 | 种子归 t313；权限结论归本文件 |
| `live-gui-expanded.spec.ts:176` | `test.skip(true, '现行通讯录视图无分页控件（t11 重写为部门树+名册渐进浏览）')` | **缺功能（测试过时）** | 无 —— 分页控件已不存在；应删除或重写该用例 | 本机可验证（读代码即可） | 本文件（非种子） |
| `r11-five-flows.spec.ts:28` | `test.skip(true, '当前登录人无待办任务：审批失效链依赖 seed 待办数据')` | 缺种子 | 该账号 1 条待审批任务 | 本机可验证 | t313 种子 |
| `r11-five-flows.spec.ts:62` | `test.skip(true, '内容中心无待审文档：二次确认链依赖 seed 文档数据')` | 缺种子 | 1 条待审文档 | 本机可验证 | t313 种子 |
| `designer-roundtrip.spec.ts:8` | `test.skip(true, '当前桌面端无设计器路由（main.ts 已裁撤流程/表单/查询/门户设计器）')` | 缺功能 | 无（路由已裁撤） | 本机可验证 | 本文件 |
| `meeting-business.spec.ts:26` | `test.skip(true, '当前桌面端无会议管理页（main.ts 已裁撤 /app/meeting；会议能力仅存于日历）')` | 缺功能 | 无 | 本机可验证 | 本文件 |
| `oa-flows-live.spec.ts:17` | `test.skip(true, '当前桌面端无 BBS/论坛页（/app/bbs 已裁撤，main.ts 无对应路由）')` | 缺功能 | 无 | 本机可验证 | 本文件 |
| `oa-flows-live.spec.ts:55` | 同上（BBS） | 缺功能 | 无 | 本机可验证 | 本文件 |
| `oa-flows-live.spec.ts:98` | `test.skip(true, '当前桌面端无程序中心页（/app/program 已裁撤，main.ts 无对应路由）')` | 缺功能 | 无 | 本机可验证 | 本文件 |
| `oa-flows-live.spec.ts:159` | `test.skip(true, '当前桌面端无 IM 会话页（/app/im 已裁撤；消息中心不提供 IM 会话）')` | 缺功能 | 无 | 本机可验证 | 本文件 |
| `oa-flows-live.spec.ts:190` | `test.skip(true, '当前桌面端无工作流运行页（/app/process 已裁撤；审批由 /approval/* 承载，选择器不兼容）')` | 缺功能 | 无 | 本机可验证 | 本文件 |
| `workflow-runtime.spec.ts:11` | 同上（工作流运行页） | 缺功能 | 无 | 本机可验证 | 本文件 |
| `app-coverage.spec.ts:55,69,89,101,113` | `if (!backendAvailable) test.skip(true, '测试服不可达：BASE_URL 下登录页返回 404')` | 缺环境 | 可达的 `BASE_URL/login`（非 404）；§2 的代理修复是其中一环 | 仅 CI / 部署环境 | 本文件 |
| `app-coverage.spec.ts:58` | `if (!route.current) test.skip(true, route.reason ?? '现行桌面端无对应路由')` | 缺功能 | 无（`/app/bbs`、`/app/meeting`、`/app/query`、`/app/portal` 已裁撤） | 本机可验证 | 本文件 |

### 3.1 文案核对结论（只读）

- `live-gui-expanded.spec.ts:165` / `:169`：t313 已按实测改准（提交 `14578cfd4`），**本次不改**。`:169` 保留了「有数据但账号无权限时实测显示 403」，这是关键信息：补种子不足以转绿。
- `:176`：文案「无分页控件（t11 重写为部门树+名册渐进浏览）」与代码一致（该用例的断言本身已过时），**准确，不改**。
- 其余缺功能文案均与 `main.ts` 现路由一致，**准确，不改**。

## 4. 为什么这 4 个 skip 仍未解除

1. **缺种子**（`:165`、`:169` 的一半、`r11:28`、`r11:62`）：e2e-live 只 seed 了一个管理员账号（`oa4rust-web.yml:151-169`），没有 `x_org_unit` / `x_org_person` / 待办任务 / 待审文档等业务数据。解除需要业务种子，归 t313。
2. **缺权限**（`:169`）：t313 实测插入 1 部门 + 1 成员后越过了前两条 skip，但人员列表 API 返回 **403「没有权限执行该操作」**。这是真实的权限配置缺口（账号角色 / 单位数据范围），不是再补一行种子能解决的。
3. **缺功能**（`:176` 及其余 8 条）：页面或控件已被裁撤/重写，测试断言的对象不存在。正确处理是**删除或重写用例**，不是补数据。
4. **缺环境**（`app-coverage`）：依赖部署环境的 `BASE_URL` 可达性；§2 的代理修复解决「API 全 404」这一层，但 preflight 仍会按实际可达性显式跳过。

## 5. 分工边界与限制

- **t313（srv-oc）**：补齐最小种子（`x_org_unit` / `x_org_person` / 待办 / 待审文档）并实测越过 skip。
- **本文件（t317）**：只做定性、分类、解除条件与依赖链；不改 spec、不改 seed、不改 workflow、不改 `vite.config.ts`。
- 限制：上述数据/权限结论来自 t313 实测（captain 转述），本文件没有重跑实机 E2E；「本机可验证」指在具备 PG + 后端 + vite 时可在本机复现，不代表本机已跑过。
- `pnpm test:e2e:list` 实测：`Total: 126 tests in 7 files`，exit 0（本次未改任何 spec，用例数不变）。
