# t884 — desktop a11y 门禁（round4 候选 #4）

日期：2026-12-21
任务：把 desktop 零散的 a11y 断言收敛成统一门禁（round4 调研候选 #4）。attempt 2（aug-oc3）因上下文耗尽失败，未改任何文件；本轮 attempt 4 完成。

## 结论

仓库**已有**一套最小可跑的 a11y 门禁（`tests/a11y/pages.a11y.test.ts` + `a11y-exemptions.json`），基于 jsdom + axe-core，无需新增依赖。本轮做的是**扩展覆盖**，不是重建：把扫描页面从 2 页扩到 5 个代表页，补上可复用的最小挂载环境，并验证门禁对新违规确实报红。

## 1. 取证（只读）

- 依赖：`axe-core@^4.14.1` 已在根 `package.json` devDependencies；无 `vitest-axe`、无 `eslint-plugin-vuejs-accessibility`，但 axe-core 原生够用，无需新增。vitest 5.1.2 + jsdom 31 已装。
- 脚本：根 `package.json` 已有 `test:a11y = vitest run tests/a11y`。
- 已有门禁：`tests/a11y/pages.a11y.test.ts`（112 行）——`axe.run(host, { runOnly: tag=['wcag2a','wcag2aa'] })`，只对 `serious`/`critical` 报红，minor/moderate 只打印；豁免基线 `a11y-exemptions.json`（键 `<page>::<rule>`，当前只有 `//` 注释键，零豁免）；带腐尸检查（登记的条目不再出现也红）。
- 原覆盖仅 2 页：`desktop/MessageCenterView`、`desktop/ListLoadError(empty)`。基线 2 页全绿。
- 零散 a11y 契约测试（`src/utils/*.a11y.contract.test.ts` 等十余个）是单点断言，非统一门禁，保持不变。

## 2. 方案

沿用现有 axe-core 门禁框架，不新增依赖。扩展点：

1. 页面 2 → 5：`desktop/LoginScreen`（登录，含密码显隐按钮、OAuth 图标按钮）、`desktop/MessageCenterView`（消息中心）、`desktop/WorkbenchTodo`（审批待办，含筛选表单 + search input + select + 分页）、`desktop/SearchApp`（搜索）、`desktop/ListLoadError(empty)`（错误态）。覆盖输入框、按钮、链接、表单标签、分页等常见控件族。
2. 抽 `baseSetup(app)` 提供共享最小挂载环境：VueQueryPlugin（retry:false）+ `<router-link>` 桩；文件级 `vi.mock('vue-router')` / `vi.mock('@oa4rust/sdk/vue')` 提供 useRoute/useRouter/useSession 桩；beforeEach stub fetch 返回空列表（离线、零网络）。
3. **未纳入 AppShell**：它依赖真 SDK 单例 + pinia + 路由守卫，jsdom 挂载要桩一整套环境，脆弱且与既有契约测试（`AppShell.drawerKeyboard.behavior` / `AppShell.aiShell.behavior`）重复。判定为「不进本门禁」，理由已写入测试文件头注释。

## 3. 现状违规处置

探针阶段对 3 个新增页面（LoginScreen/WorkbenchTodo/SearchApp）单独真挂载跑 axe，`violations=0`；5 页合并门禁全绿。因此**无真实缺陷需要修、无需登记任何豁免**（`a11y-exemptions.json` 保持零条目）。这符合「宁缺毋滥」：不为凑豁免清单而制造条目。

## 4. 注入反证（证明门禁对违规敏感）

- 注入点：`frontend/packages/ui/src/components/LoginScreen.vue:54` 的 `aria-label="显示或隐藏密码"` 删除。此时「显示密码」按钮只剩一个 `aria-hidden="true"` 的 svg，无可访问名。
- 结果：门禁精确变红——仅 `desktop/LoginScreen` 失败，报 `desktop/LoginScreen::button-name [critical] Buttons must have discernible text → .eye-btn`（`1 failed | 4 passed`，EXIT=1），其余 4 页仍绿。
- 还原：`aria-label` 逐字写回，SHA256 前后一致 `CFDDA736FCF0E724EB65EBCAFC26D517150DD12EE3DBC92F3355467898EB94B6`，`git diff --stat` 对该文件为空。产品源码零改动。

## 5. 门禁结果

| 门禁 | 命令 | 结果 |
|---|---|---|
| 定向 a11y 门禁 | `vitest run tests/a11y/pages.a11y.test.ts` | 5 passed，EXIT=0 |
| typecheck | `pnpm typecheck` | 7/8 projects Done，EXIT=0 |
| docs-integrity | `node scripts/check-docs-integrity.mjs` | 失效 0 / tracked 7589 / .tmp 0，EXIT=0 |
| 注入反证 | 删 aria-label 后重跑 | 1 failed | 4 passed，button-name [critical]，EXIT=1（预期红） |
| 全量 vitest | `vitest run` | 375 passed / 2 failed（2574 passed / 2 failed），EXIT=1；2 条为 HEAD 既有稳定红，非本任务引入，详见下节 |
| 还原校验 | SHA256 + git diff | MATCH=True，产品源码零改动 |

### 全量 vitest 的 2 条既有红（非本任务引入）

全量 `vitest run` 有 2 条失败，均与本任务无关，已单独重跑复现为稳定红：

- `R80.contentReviewList.contract.test.ts > ⑤R15 守卫最小同步`：断言内容 `toContain("api.post(`/document/filter...`")` 与当前 R15 测试文件实际文本不匹配。
- `R91.workbenchPendingContent.contract.test.ts > ④守卫零回归`：断言 `workbenchService.listMyTodos` 在被测源码中已找不到。

证据：① 这两个测试文件及其被测源码（`R15.contentReview.contract.test.ts`、`ContentReviewList.vue`、`WorkbenchToday.vue`、`R101...`、`R80...`、`R91...`）在 `git status` 下全部 clean，失败源于 HEAD 已提交代码内部的不一致，非工作区改动；② 本任务只改 `tests/a11y/pages.a11y.test.ts`（+ 本 note），与该两文件无任何依赖；③ 单独重跑两文件稳定红（2 failed | 7 passed），与全量一致。按「全量 vitest 不得**新增**红」判据，本任务未新增红。

## 6. 改动文件

- `oa4rust/tests/a11y/pages.a11y.test.ts` — 门禁从 2 页扩到 5 页 + 共享挂载环境 + vi.mock 桩 + fetch stub；0 违规 0 豁免。
- `docs/work/oa4rust/notes/2026-12-21-t884-desktop-a11y-gate.md` — 本 note。

产品源码零改动；`a11y-exemptions.json` 零改动；临时探针 `__probe_pages.test.ts` 已删除；未 git add/commit/push；未碰 `.local.keys`。
