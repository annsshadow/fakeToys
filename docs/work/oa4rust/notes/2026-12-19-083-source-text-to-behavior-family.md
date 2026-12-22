# 源码文本断言族 → 行为断言：消息中心已读闭环（最小一族）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t663（背景：note 083/084 报告的 lint 结构性阻塞）
- 范围：`oa4rust/frontend/apps/desktop/src/views/`
  （`R27.messageCenter.contract.test.ts`、`MessageCenterView.markReadDedup.contract.test.ts`）

## 1. 盘点方法

```bash
grep -n 'readFileSync|readFile(' frontend/apps/desktop/src/**/*.test.ts
```

按「读源码再断言」的文件聚类，前几名（读取次数）：

| 次数 | 文件 | 主题 |
|--:|---|---|
| 11 | `contracts/R143.personDetailEmail.contract.test.ts` | 人员详情邮箱字段 |
| 10 | `views/R80.contentReviewList.contract.test.ts` | 内容审核列表 |
| 7 | `views/R55.logViewer.contract.test.ts` | 日志查看器 |
| 7 | `views/R516.draftBox.contract.test.ts` | 草稿箱 |
| 7 | `views/R515.collectPage.contract.test.ts` | 收藏页 |
| 7 | `views/R91.workbenchPendingContent.contract.test.ts` | 工作台待审内容 |
| 6 | `views/R487.startProcess.contract.test.ts` | 发起流程 |
| 6 | `views/R35.workbenchStarted.contract.test.ts` | 我发起的 |
| 5 | `views/R27.messageCenter.contract.test.ts` | 消息中心 |
| … | 其余同型约 20 份 | — |

## 2. 选中的族：消息中心的「查看 = 就地展开 + 已读闭环」

选它的理由：这一条行为已经有**可用的挂载 harness**（`MessageCenterView.markReadDedup.contract.test.ts`
用 `createApp` + `vi.mock('@oa4rust/sdk')` + `vi.mock('@tanstack/vue-query')` 真挂载组件），
所以是最小且低风险的转换；同时它是用户可见行为（不是内部实现细节）。

原 R27 第 7 条断言的是**源码文本**（`tpl()` 里必须出现 `@click="openDetail(row)"`、
不得出现 `markReadPath`、`<AsyncState v-if="markReadError"` 等）。

## 3. 改动

- `R27.messageCenter.contract.test.ts`：删除第 7 条，留一行注释指向行为测试；
  其余 6 条不动（R27 现在 6 tests）。
- `MessageCenterView.markReadDedup.contract.test.ts`：新增一条行为用例：

  - 点未读行「查看」→ 原位渲染 `.mc-row-detail` 且含消息内容；
  - `window.location.href` 不变（不跳路由）；
  - 行内没有指向未注册详情路由（`/workbench/messages/...`）的 `href`；
  - 恰好发一次 `POST /message/assemble/communicate/message/inbox/read`，body 为 `{conversationId}`。

## 4. 注入反证（改坏行为，不是改格式）

`MessageCenterView.vue:72` 的 `void markRead(row)` 改成 `void 0`：

```
 ❯ MessageCenterView.markReadDedup.contract.test.ts (2 tests | 2 failed)
     × 同一会话在途时连点只发一次；已读行与折叠不触发
     × 查看是就地展开：原位渲染详情、不跳路由、只对未读行发 mark_read
AssertionError: expected "vi.fn()" to be called 1 times, but got 0 times
```

还原后 `restored_sha256=839889F34D3F54DE72227DE02F8A19D311154DE731945634859A3549C35E9BC3 matches_original=True`。

## 5. 格式无关证明（只改引号）

把 `@click="openDetail(row)"` 改成单引号 `@click='openDetail(row)'`（纯格式，行为不变）：

```
before_old_assertion_matches=True
quote_only_changed=True
after_old_assertion_matches=False     ← 旧的源码文本断言会红
 Test Files  1 passed (1)              ← 新行为族仍绿
      Tests  2 passed (2)
```

文件已按字节还原（SHA 同上）。即：同一处改动会让旧断言红、新断言绿。

## 6. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | 0 |
| `pnpm exec vitest run apps/desktop/src/views/R27.messageCenter apps/desktop/src/views/MessageCenterView.markReadDedup` | 0（8 tests） |
| `cd oa4rust && pnpm test`（全量） | 0（357 files / 2660 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

**typecheck:test**：本仓（oa4rust 根 `package.json`）没有这个脚本（只有 `typecheck` 与 `test`，
见 `oa4rust/package.json`），如实说明而不是假装跑过；测试代码的类型检查由 `tsconfig.vitest` 类配置在
别的子项目才有，本仓没有。

## 7. 其余族（留给后续，未动）

R143 personDetailEmail、R80 contentReviewList、R55 logViewer、R516 draftBox、R515 collectPage、
R91 workbenchPendingContent、R487 startProcess、R35 workbenchStarted、R29 approvalCc、
R119 fileUpdateTime、R21 contentDetail、R14 workbenchTodo、C9 designSystemConvergence、
R41 accountManagement、loginVisualFacade、R31 contentChannels、R488 contentWrites、
R51 taskDetail、R27 剩余 1–6 条、swCacheStrategy。

## 8. 限制

- 只做了一族；其它源码文本族仍在，仍会被 biome 的格式化/引号/import 重排打红。
- 行为断言依赖 jsdom 挂载；R27 剩余各条仍读源码（这是任务明确允许的「其余族不动」）。
