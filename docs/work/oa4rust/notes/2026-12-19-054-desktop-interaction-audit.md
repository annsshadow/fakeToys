# oa4rust desktop（Web 构建）交互闭环审计：本轮结果（t505）

- 日期：2026-12-19
- 范围：`oa4rust/frontend/apps/desktop/src/views/**`（30 个 .vue 页面）
- 本文只做静态 + 抽样人工审计；**未确认任何缺陷，因此零代码改动**（任务规则：不确证的写清单、不猜改）。

## 1. 审计方法

对 30 个页面跑一遍七维启发式扫描（脚本可复现）：

1. 有 `useQuery(` 但全文无 `isError|.error.value|onError|catch` → 请求失败无反馈；
2. 有 `api.post|put|delete(` 但全文无 `try {`、`.catch(`、`onError` → 写失败无反馈；
3. 有 `v-for=` 但没有 `v-if` 空态/`<EmptyState>`/`v-else` → 空数据无提示；
4. 有分页（`page.value=`/`setPage`）但从未 `page.value = 1` → 筛选变化时页码残留。

## 2. 结果

- 七维扫描命中 **1 条**：`Settings.vue` 的 `v-for` 无空态。
  **人工复核后判为误报**：`sections`（`Settings.vue:86`）是模块级常量、`toggles`（`:104`）是固定内容的 `ref`，两者都不可能为空，不存在「空数据」状态，无需空态。
- 其余 29 页四维全部通过。

## 3. 抽样人工核对（写操作闭环）

以 `AttendanceApp.vue` 的申诉写路径为例：

- `auditAppealV2`（`:680-692`）、`checkAppeal`（`:693-705`）、`updateAppealStatus`（`:706-720`）、`archiveAppeal`（`:721-...`）：
  `await guardedWrite(...)` → 成功后 `await loadAppeals()` 刷新 + `toast.success`；`catch` 里 `toast.error` 带服务端消息。
- `am = useMutation({ onError: toast.error(...), onSuccess: invalidateQueries ... })`（`:669-675`）。
- `Personal.vue:261` 的改密 `mutationFn` 由 mutation 的 `onError` 统一处理（非静默）。

判定：**闭环**。

## 4. 未确证 / 未逐页人工核对的清单（不猜改，留给下一轮）

- 剩余 27 页只过了静态七维扫描，未逐按钮人工走查；扫描对「状态不一致 / 并发响应乱序 / 409 冲突恢复 / 返回态」这类语义问题天然不敏感。
- 建议下一轮用浏览器 e2e（`oa4rust/e2e` 已有 Playwright 套件）做点击级闭环，而不是继续读源码猜。

## 5. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| `pnpm typecheck` | SKIP | 本轮零代码改动，不可能受影响（如实标注） |
| 定向 vitest | SKIP | 同上（无修复可测） |
| 全量 `pnpm test` | SKIP | 同上 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
