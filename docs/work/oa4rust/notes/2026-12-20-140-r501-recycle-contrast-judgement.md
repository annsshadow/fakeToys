# R501.recyclePrimaryContrast：断言收口（t803）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R501.recyclePrimaryContrast.contract.test.ts`（115 行）
- 结论：**4 条断言全部保留**（除 1 处格式无关化），零业务代码改动。

## 1. 断言与判断

| 行号 | 断言 | 对象 | 判断 | 处置 |
|---|---|---|---|---|
| :82-83 | `recycle` 含被锁定的 `.btn-primary{padding:8px 20px;background:var(--brand)` + 原前景可定位 | RecycleApp.vue 被 R97/R474 锁定的一行 | 源码 needle（精确到标点/空白）；行为不可观测（jsdom 不算样式） | 改为**容忍空白的正则**（t803 唯一改动），仍是同一段声明 |
| :88-90 | o2-design.css 里 `.btn-primary` 规则恰好 1 条、带主题前缀与 recycle testid | 解析后的真实 CSS | 已解析结构，不是裸文本 | 保留 |
| :91-93 | 覆盖规则正则含 `color: var(--on-brand)` | 真实 CSS | 容忍空白 | 保留 |
| :96-107 | 亮色对比度 ≥4.5 且旧前景/`#000` 必低于 AA（反证） | **真实 WCAG 计算** | 行为（计算）断言，jsdom 也能跑 | 保留 |
| :109-113 | 暗色不覆盖且原前景 ≥4.5 | 真实计算 | 行为断言 | 保留 |

jsdom 不可断言的部分只有「浏览器实际渲染出的颜色」，本文件用**解析 CSS + 计算对比度**绕过了它，因此不需要 Playwright。

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 o2-design.css 里回收站覆盖规则的 `color: var(--on-brand)` 改成 `color: #000`（随后还原，哈希一致）：

```
× 覆盖层只新增一条回收站规则、带主题前缀，不改全局 .btn-primary
× 亮色：覆盖后前景在品牌实心底上 ≥ 4.5:1，且旧前景必红（反证）
Tests  2 failed | 2 passed (4)
AssertionError: 亮色修复后 #000 on #4f46e5 = 3.34:1: expected 3.3399450482085333 to be greater than or equal to 4.5
```

## 3. 格式无关证明

- :82 已改正则（空白/换行容忍）；
- :91-93 本来就是容忍空白的正则；
- :88-90、:96-113 基于解析后的 CSS 与数值计算，与格式无关。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
