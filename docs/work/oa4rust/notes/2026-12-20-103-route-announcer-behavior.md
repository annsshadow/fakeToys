# R302Announcer：源码正则 → 真行为断言（t747）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/utils/R302Announcer.contract.test.ts`

## 1. 逐条判断

原文件 5 条断言都读 `routeAnnouncer.ts` 源码正则（role/aria-live/aria-atomic/SR_ONLY_STYLE/setAttribute(style)）。
该模块只依赖 DOM（`createRouteAnnouncer(doc: Document = document)`），可以真执行 → 全部行为化：

| 原断言 | 新行为断言 |
|---|---|
| setAttribute('role','status') | 调用后 `#route-announcer` 元素的 role 属性 === 'status' |
| setAttribute('aria-live','polite') | aria-live === 'polite' |
| setAttribute('aria-atomic','true') | aria-atomic === 'true' |
| SR_ONLY_STYLE 含 position/width/height/clip | 同一元素的 style 属性含这些声明 |
| setAttribute('style', SR_ONLY_STYLE) | 同上（真实落盘到 DOM） |

并补了原文件没有的真实行为：`announce(title)` 写入「已切换到：<title>」、把 `#main-content` 设 `tabindex=-1` 并聚焦；无标题用「页面已切换」；`dispose()` 移除 region 且后续 announce 不再重建。

## 2. 结果

GREEN：`Test Files 1 passed / Tests 3 passed`。

## 3. 注入证明（改坏行为 → 精确红 → SHA256 还原）

`region.setAttribute('role', 'status')` → `'log'`（随后还原，哈希一致）：

```
× 创建 live region：status / polite / atomic + sr-only 样式
Tests  1 failed | 2 passed (3)
AssertionError: expected 'log' to be 'status' // Object.is equality
```

## 4. 格式无关证明

对 routeAnnouncer.ts 仅跑 biome format 后重跑：**3 passed**（源码 SHA256 还原一致）。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（3 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
