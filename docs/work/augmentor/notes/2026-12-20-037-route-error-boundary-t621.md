# t621 — Web 渲染期异常可恢复性：路由级错误边界

- 日期：2026-12-20
- 任务：t621（attempt 2）
- 范围：`augmentor/web`（仅前端，未改后端）

## 1. 审计（只读）

检查 `src/App.tsx`、`src/main.tsx` 与全仓 `*.tsx`：

- **无任何 ErrorBoundary**：全仓零 `getDerivedStateFromError` / `componentDidCatch` / `errorElement` / `react-error-boundary` 依赖。
- 11 个 lazy 页面在 `AppLayout` 的 `<Suspense>` 内直接渲染（App.tsx:146-160）。`Suspense` 只兜 lazy 加载期的 Promise，不兜渲染期抛错。
- 链路：任一页面渲染期抛错（后端回执 JSON 形状异常 → `.map is not a function`、字段访问 undefined 属性、第三方组件抛错）→ 冒泡到 React 根 → 整棵组件树卸载 → **白屏，侧栏导航一并消失**，用户连返回首页都做不到。

判定：**真缺陷**（用户触发后整站不可用、无提示、无恢复入口）。

## 2. 最小修复

新增 `src/RouteErrorBoundary.tsx`（class 组件，零新依赖）：

- `getDerivedStateFromError` 捕获渲染异常写入 state；`componentDidCatch` 不重复 `console.error`，避免把渲染期异常当成未捕获错误污染全局。
- 兜底 UI 用 antd `Result status="error"`：标题「页面加载失败」+ 副标题 + `Typography.Paragraph` 展示 `error.message`（错误信息不丢）+「重试」「返回首页」两个按钮。
- `ErrorFallback` 函数子组件借 `useNavigate` 实现「返回首页」→ `navigate('/')`（class 组件无法用 hook）。
- 「重试」清空 error 并递增 `retryKey`，以 `<div key={retryKey}>` 强制子树重新挂载（真正重跑渲染，不复用旧 fiber）。

`src/App.tsx`：

- import `RouteErrorBoundary`，在 `<Suspense>` 内、`<Routes>` 外包一层，落在 `Content` 容器内 → 异常收敛到内容区，`Sider` 导航不受影响。
- 加 `key={location.pathname}`：路由变化时重新挂载边界并清空错误态。实测发现若不加 key，用户点侧栏其它菜单仍被卡在错误 UI（GREEN 首跑红在 `返回首页` 断言），补 key 后恢复。

## 3. 可证伪测试

新增 `src/App.errorBoundary.test.tsx`（RTL）：

- 11 个页面用轻量替身，把 `Analysis`（路由 `/analysis`）做成渲染时 `throw new Error('boom: bad json shape')`。
- 单用例断言：① 出现兜底 UI「页面加载失败」② 侧栏「系统状态」菜单仍在（未整站白屏）③ 保留错误信息 `boom: bad json shape` ④ 点「返回首页」→ 路由 `/` 且渲染 `page:data`。

**RED 原文**（无边界时）：

```
Uncaught Exception
Error: boom: bad json shape
  ❯ default src/App.errorBoundary.test.tsx:49:11
Test Files  1 failed (1)
     Tests  1 failed (1)
    Errors  1 error
```

即 React 把整棵树卸载、错误冒泡成 unhandled error = 白屏，旧实现必红。

**GREEN**：`1 passed`（1 文件 / 1 用例）。

## 4. 注入反证

基于最终交付版本（lint 修复后）重做：

- 注入前 SHA256：`RouteErrorBoundary.tsx` = `38FD2687D8F143DFAA2FAF1584414E322ECA9A7D20F651CCA0EBBE63669F0DD9`，`App.tsx` = `8653AA6C7284ED395A5BD1810CD2798223BFA7188672EC26BEF796F5C958AF02`。
- 注入：把 `getDerivedStateFromError` 改为 `return {}`（破坏捕获）→ 测试精确变红（1 failed + 1 unhandled error，白屏复现）。
- 字节还原后 SHA256 前后完全一致（两个文件均 `*_MATCH=True`，长度 64）。

## 5. 门禁（全 EXIT=0）

| 命令 | 结果 |
|---|---|
| `pnpm run typecheck` | 0 |
| `pnpm run lint` | 0（修正 `componentDidCatch` 未用参数后） |
| `pnpm exec prettier --check`（三个改动文件） | 0 |
| `pnpm test` | 56 文件 / 575 passed |
| `pnpm run build:check` | 0（dist-check 全过，11 页 chunk 齐全） |

## 6. 改动文件

- `augmentor/web/src/RouteErrorBoundary.tsx`（新增）
- `augmentor/web/src/App.errorBoundary.test.tsx`（新增）
- `augmentor/web/src/App.tsx`（import + Routes 外包边界 + `key={location.pathname}`）
- `docs/work/augmentor/notes/2026-12-20-037-route-error-boundary-t621.md`（本文件）

未 git add/commit/push，未碰 `.local.keys`。
