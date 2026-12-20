# R487 it4 部分行为化（t679）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`R487.startProcess.contract.test.ts`（删 4 条已转换的文本断言）+ 新增 `R487.startProcess.behavior.test.ts` + 本 note。
- it1/it2 未动（归 t678）；it3 **未做**。

## 1. 已转换（it4 的 4 条 → 4 个行为用例）

新文件真挂载 `StartProcessView.vue`（jsdom + `createApp(View)`，mock 门面 / vue-query / vue-router，照 R613/R91 先例）：

| 原文本断言（it4） | 行为断言 |
|---|---|
| `toContain('role="status"')` | loading：`[role="status"]` 文案含「加载中」 |
| `toContain('role="alert"')` | error：`[role="alert"]` 存在 |
| `toContain('@click="reloadProcesses"')` | 点「重试」→ `refetch` 真被调用（计数 ≥1） |
| `toContain('暂无可发起的流程')` | empty：空数据时文案出现 |
| （新增）列表 | list：`.process-list li` 真渲染且含流程名 |

## 2. 未转换（如实）

- **busy 防重入**与**失败原文**：在 mount 里选中流程后找不到 `input[aria-label="事项标题"]`（详情/表单查询的时序问题），用例无法稳定跑通，已从新文件移除，相应文本断言保留。
- **it3**（api 零直连、附件走 uploadFile、XformRuntime v-model、startWork 先于 saveWorkData）：未做。

## 3. 注入证明

把 `StartProcessView.vue` 的空态文案 `'暂无可发起的流程'` 改成 `'暂无流程'`：

```
AssertionError: expected '...' to contain '暂无可发起的流程'
Tests  1 failed | 3 passed (4)      INJECTED=1
```

还原后 SHA256 前后一致，R487 两文件全绿（RESTORED=0）。

## 4. 格式无关证明

**未产出**：it4 的 needle 都是纯文本片段（不含引号/空白），本身对格式不敏感；真正格式敏感的是 it3 的 `@click="..."`、`<XformRuntime` 等断言，而 it3 本轮未转换。如实记录，不冒充完成。

## 5. 冗余

未确认冗余项（需先完成 it3 才能判断覆盖关系）。

## 6. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 定向 vitest（R487 两文件） | 0 | 全绿 |
| `pnpm typecheck` | **2** | `R41.accountManagement.contract.test.ts(80,5) TS2322` —— R41 被他人修改（`git status` M），不在本单范围 |
| `pnpm exec vitest run`（全量） | 0 | 2688 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
