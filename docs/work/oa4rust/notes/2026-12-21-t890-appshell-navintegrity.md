# AppShell.navIntegrity 断言收口（t890）

- 任务：t890（attempt 2，attempt_id `f5521e85-b920-4cdd-a1a5-bfff63c367c1`）
- 选取：note 152 的 M 表第 57 行 `packages/ui/src/components/AppShell.navIntegrity.contract.test.ts`（68 行 / 16 断言 / 0 变异；note 088 第 160 行 P1）。
- 冲突检查（`git status`）：该文件与 `AppShell.vue`、`pcPrimaryNav.ts`、`main.ts` 均无并行修改；只在注入反证时临时改动并全部还原。

## 处置（原 5 个 it）

| 原 it | 处置 | 覆盖者/理由 |
| --- | --- | --- |
| 1 六域顺序/数据源 | 改为真挂载 DOM：对「待我审批」按 Enter 断言路由跳到 `/approval/todo` | `v-for` 与 `from './pcPrimaryNav'` 的接线断言删除：`AppShell.aiShell.behavior.test.ts` 的「TF-NAV-1 DOM 版」已断言六域按序渲染（渲染内容只能来自该数据源）；`aria-current` 由 `AppShell.navLandmarkA11y`（t849）覆盖；`@keydown.enter` 改为真实按键断言 |
| 2 旧版/设计器/双导航已删 | 拆三层：DOM 不渲染旧标签；真实数据 `PC_DOMAINS` 不含「设计器中心」、`navData` 无 `STUDIO_SUBPAGES`；遗留标识符源码守卫保留 | 遗留变量/常量名是死代码，DOM 不可观察；`main.ts` 导入即启动应用，jsdom 不能 import，只能读源码 |
| 3 导航项均已注册 | 保留装配对照，但数据源改为真实 `pcPrimaryNavGroups`，路径提取正则容忍空白与单双引号 | `main.ts` 不可 import（同上的理由） |
| 4 命令面板 a11y | 改为真挂载：Ctrl+K 打开后断言 `role=dialog`、`aria-modal=true`、`role=listbox` 含 `role=option` | `installFocusTrap` 源码断言删除：焦点循环/归还由 `AppShell.focusTrap` 行为测试（t859）覆盖 |
| 5 移动端底部导航 | 改为真挂载（`innerWidth=375`）：点击 4 个 tab，断言访问顺序与 `main.ts` 注册 | 行为产生路径，注册表仍读源码（理由同上） |

`mobileNavItems` 的源码切片（`indexOf`/`slice`）删除：其上一条断言是模板字符串 needle，格式一变即失效；点击 DOM 得到的是同一份路径数据。

## 注入反证（逐条，均只跑对应 it）

| # | 注入 | 结果 | 还原 |
| --- | --- | --- | --- |
| 1 | `AppShell.vue` 侧栏 `@keydown.enter="navigate(item)"` → `() => {}` | Enter 用例 1 failed | SHA256 一致 |
| 2 | `AppShell.vue` script 注入 `const studioVisible = false` | 旧版用例 1 failed | 一致 |
| 3 | `pcPrimaryNav.ts` `/workbench/today` → `/workbench/not-registered` | 注册用例 1 failed | 一致 |
| 4 | `AppShell.vue` `role="option"` → `role="presentation"` | 命令面板用例 1 failed | 一致 |
| 5 | `AppShell.vue` 移动端 `/personal` → `/personal-x` | 移动端用例 1 failed | 一致 |

还原后 SHA256：

- `AppShell.vue` `ACC5F2223354038DC85B325324906C27097602F368C7A3CF648890FD0F93FDCD`
- `pcPrimaryNav.ts` `3BADC5665CDCBACC905B6CEF5FCBC2AC9F0CD98679E99162EA5AE99A4298E7E7`
- `main.ts` `1FB64C83C32B49C17E81DD4F6599D488FE78ABADDD22344F65EDD6B318486A91`

## 格式无关证明

把 `main.ts` 中 `path: '/workbench/today',` 改为 `path:   "/workbench/today",`（多空格 + 双引号）：

- 旧 HEAD 测试（临时副本）：`Tests 2 failed | 3 passed`（「全部导航项都在 main.ts 注册」「移动端底部导航」）。
- 新测试：`Tests 5 passed`。
- `main.ts` SHA256 还原一致。

## 门禁

- 定向 `pnpm exec vitest run src/components/AppShell.navIntegrity.contract.test.ts`（packages/ui）：5 passed。
- `pnpm typecheck`（oa4rust 根，全 workspace）：EXIT=0。
- `node scripts/check-docs-integrity.mjs`：EXIT=0（58 份 solutions，失效 0）。

## 语义

只改该族测试与 note；生产代码语义未变（注入时临时改动全部还原）。
