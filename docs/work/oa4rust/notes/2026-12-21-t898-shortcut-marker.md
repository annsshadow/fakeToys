# shortcutMarker：接线守卫收口（t898）

- 日期：2026-12-21
- 目标行：note 152 第 **28** 行 `apps/desktop/src/utils/shortcutMarker.contract.test.ts`（31 行 / 2 断言 / 0 变异）
- 结论：② 保留（不可 import main.ts），已改格式无关；① 早在 t843 删除（覆盖者 = AppShell.aiShell.behavior.test.ts 的 DOM 断言）。

## 1. 逐条判断

| 断言 | 行号 | 对象 | 判断 | 处置 |
|---|---|---|---|---|
| ① `[data-oa-global-search]` 存在且可聚焦 | 已删（t843） | AppShell DOM | 行为覆盖 | 无需处理 |
| ② main.ts import installGlobalSearchShortcut、且安装先于 mount | :19-25 | main.ts 源码 | 不可 import（启动副作用），顺序无可观测替代 | 保留，正则容忍空白/引号 |

## 2. 改动

`toContain` 精确串 → `toMatch(/import\s*\{\s*installGlobalSearchShortcut…/)`；`indexOf` 精确 needle → `search(/installGlobalSearchShortcut\(\s*\)/)` 与 `search(/app\.mount\(\s*['"]#o2-app-root['"]\s*\)/)`。

## 3. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `installGlobalSearchShortcut()` 从原位置挪到 `app.mount(...)` 之后（随后还原，哈希一致）：

```
× main.ts installs the global shortcut before mounting the app
Tests  1 failed (1)
AssertionError: expected 11281 to be greater than 11307
```

## 4. 格式无关证明

断言均为 `\s*` 与引号 char class 的正则，只改空白/引号不会红。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（1 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
