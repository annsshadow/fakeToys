# aiDesignTokens：逐条判定（t783）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 P1 的 `apps/desktop/src/utils/aiDesignTokens.contract.test.ts`（index.ts，P1）。
- 结论：**全部保留**。这是 `ai-tokens.css` 令牌层契约，jsdom 不计算 scoped CSS，也不解析 `var(--ai-*)`，所以“令牌是否被消费”只能做源码/文本断言。转换 0 条，删除 0 条。

## 逐条判断

| it（行号） | 断言对象 | 判定 | 理由 |
|---|---|---|---|
| it1（:35-37） | `packages/ui/src/index.ts` 是否 import ai-tokens.css | 保留 | 入口接线是静态配置；行为化需真的加载 ui 包并观测样式产物，超出 jsdom 能力 |
| it2（:39-49，dark/light 两个） | 主题块里的渐变/8px 栅格/玻璃/命令面板令牌值 | 保留 | CSS 变量值，DOM 不可观测 |
| it3（:51-66） | 8px 栅格令牌为 8 的整数倍 | 保留 | 同上（数值校验在 CSS 文本上） |
| it4（:68-72） | 四个 AI 组件类存在 | 保留 | CSS 规则存在性 |
| it5（:74-81） | 组件类不写硬编码色值 | 保留 | CSS 规则内容 |
| it6（:83-89） | 骨架屏动画走令牌缓动 + keyframes | 保留 | CSS 规则内容 |

## 注入反证

无：本轮没有新增行为断言，没有可注入的对象。既有断言仍有牙齿（改 CSS 令牌值即红），但那是源码断言本身的性质，不是本轮转换的证明。

## 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（aiDesignTokens） | 0 |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
