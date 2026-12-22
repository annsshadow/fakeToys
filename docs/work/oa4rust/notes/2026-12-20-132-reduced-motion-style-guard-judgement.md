# reducedMotion：逐条判断（t785）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/utils/reducedMotion.contract.test.ts`
- 结论：**6 条断言全部保留**（均为 CSS/主题层守卫，jsdom 不算样式），零改动。

## 1. 逐条判断

| 断言 | 对象 | 判断 |
|---|---|---|
| ① 主题 CSS 含 `@media (prefers-reduced-motion: reduce)` | `packages/ui/src/theme/dark.css` | **保留**：媒体查询与 CSS 声明在 jsdom 里没有样式引擎，无法由 DOM 断言；Playwright 才能验真实效果，本族不引浏览器依赖 |
| ② 守卫块内 animation/transition/scroll 四项 `!important` | 同上 | **保留**：同上（纯 CSS 文本） |
| ③ `ui/src/index.ts` import 主题 CSS | index.ts | **保留**：包入口接线是配置面 |
| ④ `:focus-visible` 焦点环存在 | dark.css | **保留**：伪类样式不可在 jsdom 观测 |
| ⑤ 焦点环选择器与主色变量 | dark.css | **保留**：同上 |
| ⑥ 焦点环 `!important` | dark.css | **保留**：同上 |

所有断言本来就使用 `\s*` 容忍空白的正则，不是精确 needle → 天然格式无关。

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 dark.css 里**两处** `@media (prefers-reduced-motion: reduce)` 全部改成 `no-preference`（随后还原，哈希一致）：

```
× 全局主题文件包含 prefers-reduced-motion 守卫
× 守卫覆盖所有元素并收敛动画/过渡/平滑滚动四项
Tests  2 failed | 4 passed (6)
AssertionError: expected '/**\n * oa4rust 统一设计语言 CSS Variables\…' to match /@media\s*\(prefers-reduced-motion:\s*…/
AssertionError: expected -1 to be greater than -1
```

（第一次只改第一处时测试仍绿——因为文件里有两处守卫；证明必须改全部，已在过程记录。）

## 3. 格式无关证明

断言均为 `\s*` 容忍空白的正则，无精确字符串 needle → 只改空白/引号不影响；无需额外演示。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（6 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
