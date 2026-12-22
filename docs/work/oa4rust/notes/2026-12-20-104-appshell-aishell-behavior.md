# AppShell.aiShell 源码断言转行为（t692）

- 日期：2026-12-20
- 任务：t692（attempt 3，`622b4e5f-bad8-44f6-be97-db5ae68e266a`）
- 族：`packages/ui/src/components/AppShell.aiShell.contract.test.ts`（note 088 Top-10 第 3 项，25 条）
- 对象：`packages/ui/src/components/AppShell.vue`
- 结果：18 条转行为（5 个用例），7 条 CSS 令牌保留。

## 做法

- 新增 `packages/ui/src/components/AppShell.aiShell.behavior.test.ts`（jsdom）：
  - 不引入 `@vue/test-utils`（包内无此依赖，也不改 package.json）；
  - 用 `createApp(AppShell)` 真挂载，接真 `createMemoryHistory` 路由与真 Pinia + SDK 单例（`useSession`/`useTheme`）；
  - 用键盘事件/点击驱动，断言 DOM 与路由调用。
- 契约文件只留 CSS 令牌断言，每条在文件头注明「jsdom 不计算 scoped CSS、不解析 var(--ai-*)，只能源码断言」。

## 逐条判断

| 原断言 | 条数 | 判断 | 去向 |
| --- | --- | --- | --- |
| `.logo-icon` / `.nav-item.active` 消费渐变令牌 | 2 | 不可行为化（CSS 自定义属性） | 保留 |
| 面包屑 nav/trail、页签 nav、`workspace-tabs`、命令面板入口 | 5 | 可行为化（DOM） | 行为用例 1 |
| Ctrl+K / meta+K 打开、role=dialog、aria-modal、testid、Esc 关闭 | 6 | 可行为化（键盘事件 + DOM） | 行为用例 2 |
| 方向键下/上移动选中项 | 2 | 可行为化（键盘事件 + class） | 行为用例 3（另含 Enter 打开页面） |
| `--ai-cmd-width`、`--ai-cmd-item-height`、`--ai-cmd-backdrop`、`--ai-shadow-3` | 4 | 不可行为化（CSS 令牌） | 保留 |
| `theme-toggle` 类与 `aria-label="切换主题"` | 1 | 可行为化（DOM） | 行为用例 5 |
| 主题动效令牌 `--ai-motion-fast` + `--ai-ease-spring` | 1 | 不可行为化（CSS 令牌） | 保留 |
| 全局搜索 Enter 跳 `/content/search?q=`、`data-oa-global-search`、Ctrl+K 绑定 | 4 | 可行为化（DOM + 路由调用） | 行为用例 4（Ctrl+K 由用例 2 覆盖） |

## 证明

- 注入反证：`AppShell.vue` 的 `@keydown.esc.prevent="closeCommandPalette"` → `"openCommandPalette"`。
  - 行为用例只红用例 2：`AssertionError: expected <section data-v-2c2a4cbf …(6)>…(4)</section> to be null`；其余 4 条绿。
  - 还原后 SHA256 `B0705829BDAE0BFE2C61FAC0DC2F39303E9A0DCB02C551B98795C3DEA3032C8B` 前后一致，`git status` 干净。
- 格式无关：`AppShell.vue` 的 `.logo-icon { background: var(--ai-gradient-brand); }` → `var( --ai-gradient-brand )`（只加空白）。
  - 契约 `侧栏品牌与激活导航消费 AI 渐变令牌` 红；行为 5/5 绿。
  - 还原后 SHA256 同上，前后一致。

## 发现（未在本单修复）

- `AppShell.vue:39-40` 模板读取 `theme.theme`，但 `useTheme().theme` 是 `Ref`，在模板中已被自动解包为字符串，`theme.theme` 恒为 `undefined`：主题切换按钮的文案/图标始终停在「深色模式」+ moon，不随真实主题变化。
- 证据：点击前后 `textContent` 都是「深色模式」（行为用例初版即因此变红）。
- 本单处理：行为用例改为断言真实可观测的 `document.documentElement[data-theme]` 往返切换；缺陷只记录，交后续单（改产品代码超出「转换」范围）。

## 门禁 exit code

- 定向：`pnpm exec vitest run src/components/AppShell.aiShell.contract.test.ts src/components/AppShell.aiShell.behavior.test.ts` → 7 passed，EXIT 0。
- `pnpm typecheck`（oa4rust 根）→ EXIT 0。
- `pnpm test`（oa4rust 根，全量）→ 368 files / 2708 tests passed，EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。

## 补充：t694 修复主题按钮恒显示深色

- 任务：t694（attempt 2，`b110b610-d8d9-490e-87ad-4e272cea665c`）
- 缺陷：`AppShell.vue:39-40` 模板读 `theme.theme`，而 `useTheme().theme` 是 `Ref`、在模板中已自动解包为字符串，`theme.theme` 恒为 `undefined` → 按钮文案/图标永远停在「深色模式」+ moon。上方「发现」一节的后续单即本单。
- 红测试（先写）：`AppShell.aiShell.behavior.test.ts` 的主题用例在点击后断言 `data-theme` 为 `light`、文案变为「深色模式」、图标 path 变化，再点回 `dark` 时文案/图标复原。旧代码红：`AssertionError: expected '深色模式' not to be '深色模式'`。
- 修复（2 行）：`icon(theme.theme === 'dark' ? …)` → `icon(theme === 'dark' ? …)`，`{{ theme.theme === 'dark' ? … }}` → `{{ theme === 'dark' ? … }}`。
- 注入证明：把两处改回 `theme.theme` → 只有主题用例红（其余 4 条绿），误差同上；还原后 SHA256 `AAF9910A231E70671D0DFB0FD60B66CCF3387688431EB01754EAD1CCEE6B66C6` 前后一致。
- 语义说明：控件文案/图标表示「点击后切到的目标主题」——深色时显示「明亮模式」+ sun，浅色时显示「深色模式」+ moon；本单只修复「不随主题变化」，未改这一语义。
- 门禁（t694）：定向 7 passed，EXIT 0；`pnpm typecheck` EXIT 0；`pnpm test` 368 files / 2708 tests passed，EXIT 0；`node scripts/check-docs-integrity.mjs` EXIT 0。
