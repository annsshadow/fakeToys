# R487 startProcess：34 条源码断言的行为化评估（t677，未完成）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R487.startProcess.contract.test.ts`（97 行，34 条 toContain/toMatch，4 个 it）
- 状态：**未完成**（本会话预算用尽）。文件未改动，工作树保持全绿。

## 1. 现状分类（读代码得出）

| it | 断言形态 | 可行为化程度 |
|---|---|---|
| 1 main.ts 注册 /approval/start + NAV 分组 | `readFileSync(main.ts)`、`readFileSync(pcPrimaryNav.ts)` 后 toMatch/toContain | **可行为化**：直接 import `TARGET_IA_ROUTES` / 导航分组数据断言成员；路由用真实 router 的 `resolve('/approval/start')` 断言组件不是 redirect 壳。StartedWorkView 的 3 条（:41-43）应真挂载空态后断言按钮与点击跳转。 |
| 2 门面五方法 | `FACADE_SRC` 文本 + `fBlock` 切片 | **可部分行为化**：`typeof processStartService.<m> === 'function'`；端点/动词/编码应改为对 mock api 的真调用断言；`processStart: processStartService` 键可改为 `(await import(facades)).processStart` 已定义。 |
| 3 视图经门面取数/提交、无 api 直连、顺序 | 视图源码文本 | **应真挂载**：mock 门面记录调用顺序（startWork 先于 saveWorkData）、断言无 api 直连（mock api 零调用）、附件走 uploadFile、XformRuntime 渲染与 v-model 行为。 |
| 4 四态 + busy + 失败原文 | 文本 | **应真挂载**：分别造 loading/error/empty/list 的 mock 数据，断言 `[role=status]`/`[role=alert]`/空态文案/重试按钮；busy 用延迟响应双击断言只发一次。 |

## 2. 没做完的原因（如实）

本会话上下文预算在完成 R91（note 089）后已耗尽；R487 的 34 条需要逐条读视图、真挂载（多个 mock 场景）并各做注入证明，无法在半途保证工作树不破的情况下完成。

## 3. 建议的下一步

按上表逐个 it 做：先 2（API 面，最便宜），再 1（可 import 数据 + 真实 router.resolve），最后 3/4（真挂载 + 注入）。每步单独提交，保持全量 vitest 绿。

## 4. 门禁（本轮无代码改动）

| 命令 | 结果 |
|---|---|
| `node scripts/check-docs-integrity.mjs` | 0 |
| `pnpm typecheck` | 0（未改动代码） |
| `pnpm exec vitest run` | 0（保持基线全绿） |
