# R35 源码文本断言 → 行为断言（t676）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`oa4rust/frontend/apps/desktop/src/views/R35.workbenchStarted.contract.test.ts`（删 4 条已转换的文本断言）+ 新增 `R35.workbenchStarted.behavior.test.ts` + 本 note。
- R29 未做（本轮只完成 R35，理由见 §5）。

## 1. 已转换（4 条 → 3 个行为用例）

新文件复用 R613/R91 的 mount 先例（`createApp(View)` + jsdom + `vi.mock` 门面 / `@tanstack/vue-query` / `vue-router`）：

| 原文本断言（R35 行） | 新行为断言 |
|---|---|
| `:36` `v-for="(w, i) in filteredWorks"` | 列表：门面 `listStarted` 被调用一次、按数据渲染出 2 行 `started-work-row` 且含标题文本 |
| `:37` `w.currentActivity` | 当前节点：已知 token `start` → 「起始环节」，未知 token → 诚实占位「—」 |
| `:38` `@click="urge(w)"` | 点击「催办」按钮 → 催办状态面板出现「催办待确认（服务端未确认）」 |
| `:39` `approvalTaskService.listStarted()` | 同上第一条（门面调用计数由行为用例直接断言） |

被删的 4 行处留了注释，指向新文件。

## 2. 格式无关证明

把 `StartedWorkView.vue` 的 `@click="urge(w)"` 改成单引号 `@click='urge(w)'`：

```
旧 needle: AssertionError: 催办未真消费: expected '<template>...' to contain '@click="urge(w)"'
行为断言:  R35.workbenchStarted.behavior.test.ts (3 tests) ✓ 全绿
```

视图 SHA256 `632D6EA562BCE29D285C983053E97BF939C2369C9F7B1675E45FC548CB821E45` 前后一致。

## 3. 注入证明

把 `StartedWorkView.vue` 的 `'催办待确认（服务端未确认）'` 改成 `'催办已提交'`：

```
AssertionError: expected '...' to contain '催办待确认（服务端未确认）'
Tests  1 failed | 2 passed (3)      INJECTED=1
```

还原后 `git status` 对该文件为空（字节回到 HEAD），R35 两文件全绿。

## 4. 保留的文本断言及理由

- `main.ts` 路由表（`:23-26`、`:55`、`:58`、`:62`）：`main.ts` 有副作用、不可 import；行为化等于自造一份路由表。
- `domainFacades.ts` 源码（`:67-74`）：门面不是可运行组件，其行为已有门面侧测试。

## 5. 未做（R29 与剩余 R35 两条）

- R29（212 行）未逐条读完转换。
- R35 `:35`（真视图锚点）、`:75-76`（`tasks[0]?.id`、催办空结果文案）未转换。
- 原因：单轮预算；已完成的部分均可复跑。

## 6. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 定向 vitest（R35 两个文件） | 0 | 9 tests passed |
| `pnpm typecheck` | **2** | **不是本单引入**：`R41.accountManagement.contract.test.ts(80,5) TS2322`，而该文件在工作树里被别人改过（`git status` 显示 M），本单未碰 R41 |
| `pnpm exec vitest run`（全量） | **1** | 362 文件里只有 `R41.accountManagement.contract.test.ts > ③账号列表四态` 失败（同上，他人未提交改动），其余 2685 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

> 边界说明：任务约束「只改这两个族的测试文件」，R41 不在范围内，故未修；它需要它的 owner 处理。


## 附录（t681：R35 :35 与 :75-76 已转行为断言，追加不覆盖）

新增到 `R35.workbenchStarted.behavior.test.ts`（现 6 个行为用例）：
- **:35 锚点**：挂载后 DOM 必须含 5 个 `data-testid`（`started-work-view/list/row/node/urge`）。
- **:75 `tasks[0]?.id`**：点「催办」→ 确认 → 断言 `listTaskByWork` 收到 work id 且 `urgeTask('task-1')` 被调用。
- **:76 空结果文案**：`listTaskByWork` 回空数组 → 页面显示「未找到可催办的当前任务节点」，不报成功。
对应 3 条文本断言已从 `R35.workbenchStarted.contract.test.ts` 删除并留注释。

**格式无关证明**：把视图的 `data-testid="started-work-view"` 改成单引号 →
旧断言红（`真视图锚点缺失 data-testid="started-work-view"`），行为锚点用例仍绿（1 failed | 11 passed）；视图 SHA256 还原一致。

**注入证明**：把 `tasks[0]?.id` 改成 `tasks[1]?.id` → 催办用例红（`expected [] to deeply equal [ 'task-1' ]`，1 failed | 5 passed）；还原后字节一致，两文件全绿。

**门禁退出码**：定向 vitest = 0；全量 vitest = 0（2691 passed）；docs-integrity = 0。
`pnpm typecheck` = 2，但失败点不是本单文件：先报 `R41.accountManagement.contract.test.ts(80,5) TS2322`，复跑时又变成 `CollectView.behavior.contract.test.ts(114,1) TS1005: '}' expected`（均为他人未提交的改动）。本单改动的 R35 两文件无 typecheck 错误。
