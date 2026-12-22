# aiDesignTokens 断言收口与注入反证（T908）

- 日期：2026-12-21
- 任务：t908（note 152 下一行；attempt 2 / `a1154f64-4bbb-4c97-85cd-0ba6eca6faef`）
- 选取行：note 152 第 **41** 行 `apps/desktop/src/utils/aiDesignTokens.contract.test.ts`（90 行 / 11 断言 / 0 变异）
- 文件：`oa4rust/frontend/apps/desktop/src/utils/aiDesignTokens.contract.test.ts`
- 范围：只改该测试 + 本 note；不碰 `.local.keys`；不 git 操作。未编辑 note 152。

## 1. 并发与前置

`git status --porcelain`：在途文件只有 laiyipao 的测试与 admin 代码，oa4rust 契约测试无并发改动。

选本行的理由：note 152 里其余行都已有 t8xx 收口任务；本行只有旧的判定 note 109（结论「全部保留」），且它明确写「无注入对象……不是本轮转换的证明」。也就是本行从未做过 ①逐条注入精确红、②格式无关证明。本单不重复判定，只补齐这两项证据，并把解析从「精确字符串 + 首个右花括号」改为容忍空白/引号/嵌套的结构解析。

## 2. 逐条判断（沿用 note 109 的结论，不重复判定）

| 用例 | 判断 |
|---|---|
| it1 `ui/src/index.ts` 导入 ai-tokens.css | 入口接线是静态配置面，行为化需加载 ui 包并观测样式产物 → 保留并写理由 |
| it2 dark/light 主题令牌值（渐变/栅格/玻璃/命令面板） | CSS 变量值，jsdom 不算样式 → 保留并写理由 |
| it3 8px 栅格为 8 的整数倍 | 同上（数值校验在 CSS 文本上） |
| it4 四个 AI 组件类存在 | CSS 规则存在性 → 保留 |
| it5 组件类不写死十六进制色值 | CSS 规则内容 → 保留 |
| it6 骨架屏动画走令牌缓动 + keyframes | CSS 规则内容 → 保留 |

无内存变异元测试（0 变异）。

## 3. 改动（唯一测试文件）

- 抽出 `AI_CLASSES`，it4/it5 共用，避免两处清单漂移。
- 新增 `escapeRegExp`：`cssVar` 的变量名不再直接拼进正则。
- 新增 `blockAfter(source, opener, label)`：用正则定位选择器（容忍空白、单/双引号属性风格），再按花括号配对取块内容（支持嵌套，不再用「第一个 `}`」）。
- `themeBlock` 改为 `\[data-theme=['"]dark['"]\]`；`ruleBlock('.ai-panel')` 改为 `.ai-panel\s*\{`，it5/it6 不再依赖「类名 + 单个空格 + `{`」的精确格式。
- 断言原意一条未改：it1–it6 的期望值与消息保持不变。

## 4. 注入反证（逐条，精确红 + SHA256 还原）

基线 SHA256：
- `packages/ui/src/theme/ai-tokens.css`：`B73103E44A6D2B555D75B3AB928233B2EFAA6341D80D9D42E8013C6D0B53BD4D`
- `packages/ui/src/index.ts`：`0D61AA6C12C88B2267E32009598D3C6043B7EB9585FD3DEF6CAEADDD2303C53F`

| # | 注入 | 结果 | 还原 |
|---|---|---|---|
| A | dark 块 `--ai-grid-unit: 8px` → `7px` | **1 failed / 6 passed**，仅 dark 主题 it 红 | SHA 一致 |
| B | light 块 `--ai-cmd-item-height: 44px` → `43px` | **1 failed / 6 passed**，仅 light 主题 it 红 | SHA 一致 |
| C | `.ai-brand-fill` 规则内加 `color: #ffffff` | **1 failed / 6 passed**，仅「不写死色值」it 红 | SHA 一致 |
| D | 骨架屏 `var(--ai-ease-spring)` → `ease` | **1 failed / 6 passed**，仅骨架屏 it 红 | SHA 一致 |
| E | 从 `ui/src/index.ts` 删 ai-tokens 导入 | **1 failed / 6 passed**，仅入口接线 it 红 | SHA 一致 |

每轮先备份原文件，注入后从备份覆盖还原，再核对 SHA256。

## 5. 格式无关证明

把 `ai-tokens.css` 临时重排：声明冒号后去空格、`{` 前去掉空格、每条声明后追加空行、`[data-theme="dark"]` 改成单引号。重排后定向 vitest **7 passed**。证明解析不依赖空白与属性引号风格（改动前的 `indexOf(cls + ' {')` 在 `.ai-panel{` 下会失败）。随后还原，SHA 一致。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| 定向 `npx vitest run frontend/apps/desktop/src/utils/aiDesignTokens.contract.test.ts` | 7 passed，exit 0 |
| `npm run typecheck`（oa4rust 递归 7 包） | exit 0 |
| `node scripts/check-docs-integrity.mjs` | exit 0 |

## 7. 结论

note 152 第 41 行：6 条意图全部保留（CSS 层守卫，jsdom 不可观测，逐条写理由）；解析改为容忍空白/引号/嵌套；5 组注入各自精确红且 SHA256 还原一致；格式无关证明通过。未删除任何断言。
