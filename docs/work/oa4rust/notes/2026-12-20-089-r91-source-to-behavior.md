# R91 workbenchPendingContent：源码文本断言 → 行为断言（t671 第一段）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R91.workbenchPendingContent.contract.test.ts`
- 状态：**R91 完成；R487（34 条）未做**（见 §4）。

## 1. 逐条判断（R91，原有 14 条 toContain）

| # | 位置 | 原断言 | 意图 | 判断 | 新形式 |
|---|---|---|---|---|---|
| 1 | :84 | `view` 含 `contentCenterService` | 视图真的导入门面 | **冗余**（② 的 `H.calls` 真调用 + 卡片 DOM 已覆盖） | 删除 |
| 2 | :85 | `view` 含 `contentCenterService.listForReview()` | 视图真的调它 | **冗余**（同上） | 删除 |
| 3 | :88 | facade 含 `listForReview: () =>` | 门面方法存在 | **可行为化** | `expect(typeof facades.contentCenterService.listForReview).toBe('function')`（:79 的真实调用已证明端点） |
| 4 | :89 | facade 含 `api.post(` | 动词正确 | **冗余**（:81 断言真实路径，且 mock 只在 post 上记录） | 删除 |
| 5 | :90 | facade 含 `/manager` | 端点正确 | **冗余**（:81 精确断言完整路径） | 删除 |
| 6 | :121 | `view` 含 `'pendingContent'` | 管理员角色含卡片 | **可行为化** | ② 已有 `[data-testid="today-card-pendingContent"]` DOM 断言；本行删除 |
| 7 | :122 | `view` 含 `pendingContent: { title: '待审内容'` | 卡片标题 | **可行为化** | ② 新增 `expect(text).toContain('待审内容')` |
| 8 | :124 | R4 测试文件含三个门面方法名 | 跨测试文件的守卫 | **不可行为化** | 保留（理由：它守的是另一个测试文件的断言存在，本文件里没有可执行行为） |
| 9 | :126 | R35 测试文件含 `started: { title: '我发起的'` | 同上 | **不可行为化** | 保留 |
| 10 | :128 | facade 含四个 `键: 服务` | 门面五键不变 | **可行为化** | 逐个 `import(FACADE)` 后 `expect(svc).toBeDefined()` |
| 11 | :130 | facade 不含 `systemAdmin: systemAdminService` | t384 已删除 | **可行为化且更强** | `expect(facades.systemAdminService).toBeUndefined()` |

## 2. 注入证明（改坏行为必红）

临时把 `WorkbenchToday.vue` 的 `pendingContent` 改成恒 `null`（随后 SHA256 还原一致）：

```
× ②真 DOM：2 draft + 1 published → 卡片显示 2，已发布不计入（旧实现必红）
Tests  1 failed | 3 passed (4)
AssertionError: 待审数应为 2: expected '待审内容—内容中心待审核条目去审核 →' to contain '2'
```

## 3. 格式无关证明

对 `WorkbenchToday.vue` 只做 `biome format --write`（空白/引号变化）后重跑：**4 passed**（视图随后按 SHA256 还原）。

## 4. R487 startProcess：未做

本段只在 R91 上完成。R487（34 条源码断言）需要在同样流程下逐条读、改、注入验证，本轮未执行，留待后续单。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 定向 `vitest run apps/desktop/src/views/R91.workbenchPendingContent.contract.test.ts` | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（358 files / 2672 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |
