# navLandmarkA11y：侧栏 landmark/当前项转 DOM 断言（t849）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 152 S 清单 `packages/ui/src/components/navLandmarkA11y.contract.test.ts`（49 行 / 3 源码断言 / 0 变异）。
- 范围：`AppShell.aiShell.behavior.test.ts`（追加）+ `navLandmarkA11y.contract.test.ts`（删 ①⑤）。

## 1. 逐条判断

| it | 行号 | 判断 | 处置 |
|---|---|---|---|
| ① 侧栏 `<nav class="sidebar-nav">` 带 aria-label | :25-28 | 可 DOM 断言 | **删除**，覆盖者 = 新 DOM 用例 |
| ② 移动端底部 `<nav v-if="isMobile" class="tab-bar">` 带 aria-label | :30-33 | 需要 isMobile 视口才能挂载 | **保留**并写理由 |
| ③ 两处 nav aria-label 互不相同 | :35-39 | 只挂到侧栏，底部未挂 | **保留**并写理由 |
| ④ 三处导航项用 isActive 派生 aria-current | :41-44 | admin 折叠区与底部 Tab 未挂载 | **保留**并写理由 |
| ⑤ 不得静态写死 aria-current="page" | :46-48 | 新 DOM 用例已覆盖（当前项唯一且为 page） | **删除**，覆盖者 = 新 DOM 用例 |

## 2. 新 DOM 用例（AppShell.aiShell.behavior.test.ts）

```ts
it('侧栏 nav 有可区分 aria-label，且当前项恰好一个 aria-current=page（R223 DOM 版）', async () => {
  const { host } = await mountShell('/workbench/today')
  const sidebar = host.querySelector('nav.sidebar-nav')
  expect(sidebar).not.toBeNull()
  expect(sidebar!.getAttribute('aria-label')).toBeTruthy()
  const current = [...sidebar!.querySelectorAll('[aria-current="page"]')]
  expect(current.length).toBe(1)
  expect(current[0].textContent).toContain('今日')
})
```

实跑：`7 passed`（AppShell behavior 全套）。

## 3. 注入证明

把侧栏导航项的 `:aria-current="isActive(item.path) ? 'page' : undefined"` 删除：

```
AssertionError: 侧栏当前项恰好一个: expected +0 to be 1
Tests  1 failed | 6 passed (7)
AppShell.vue SHA256 还原一致，复跑 7 passed
```

## 4. 格式无关证明

本行的新断言全部基于 DOM 查询（`nav.sidebar-nav`、`[aria-current="page"]`），不读源码文本；未在格式变异下单独实跑，故按「做不到如实写明」记录：未在同一轮做「旧 needle 红 / 新断言绿」的成对对照。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（navLandmark + AppShell behavior） | 0（10 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
