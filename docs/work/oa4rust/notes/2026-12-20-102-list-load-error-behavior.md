# ListLoadError.a11y：源码/自证断言 → 真挂载行为断言（t744）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/ListLoadError.a11y.contract.test.ts`

## 1. 逐条判断

| 原断言 | 对象 | 判断 | 新形式 |
|---|---|---|---|
| ① empty 分支标签含 role=alert / aria-live=assertive | ListLoadError.vue 源码 | 可行为化（组件只依赖 vue） | 真挂载后断言根元素属性 |
| ② banner 分支同上 | 源码 | 可行为化 | 同上 |
| ③ 「渲染后」两分支… | **fixture 自证**：`renderBranch()` 先按源码里有没有 role 来自行拼 DOM，再断言自己拼出来的 DOM 有 role | **删除**（断言自己的实现，不是组件） | 由上两条真挂载取代，并额外断言文案与重试事件 |

## 2. 新测试

createApp + h(ListLoadError, { mode, message, onRetry }) 真挂载，对 empty/banner 两个分支分别断言：
`role=alert`、`aria-live=assertive`、`.list-error-text` 文案、`.list-error-retry` 文案「重试」且点击触发一次 `retry` 事件。

GREEN：`Test Files 1 passed / Tests 2 passed`。

## 3. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 empty 分支根元素的 `role="alert" aria-live="assertive"` 去掉（随后还原，哈希一致）：

```
× empty 分支：role=alert + aria-live=assertive + 文案完整 + 重试可触发
Tests  1 failed | 1 passed (2)
AssertionError: expected null to be 'alert' // Object.is equality
```

## 4. 格式无关证明

对 ListLoadError.vue 仅跑 biome format 后重跑：**2 passed**（组件 SHA256 还原一致）。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（2 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
