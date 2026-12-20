# loginVisualFacade：逐条判断与行为化（t740）

- 来源：note 088 表行 `oa4rust/frontend/apps/desktop/src/utils/loginVisualFacade.contract.test.ts`（P0）。
- 真实对象：`packages/ui/src/components/LoginScreen.vue`（PC 登录页）、`oa4rust/mobile/src/pages/login/login.vue`、`oa4rust/mobile/src/App.vue`。
- 当前文件共 8 个 `it`，本单逐条判断：8 条 = 3 条已是行为断言（t675 真挂载 `LoginScreen`）+ 5 条不可行为化、已保留并写明理由。本单没有新增可行为化项。

## 逐条判断

| # | 断言对象 | 判定 | 现状 |
| --- | --- | --- | --- |
| 1 | PC 登录页渲染文本不含 emoji | 可行为化 | 已真挂载断言 `textContent` 不含 `\p{Extended_Pictographic}` |
| 2 | PC 登录页源码不含霓虹青 `#00d4ff` / rgb | 不可行为化 | SFC `<style>` 不注入 jsdom，`getComputedStyle` 取不到；保留，已 `norm()` 空白归一 |
| 3 | PC 登录页渲染文本不含旧营销统计文案 | 可行为化 | 已真挂载逐条断言 6 个旧文案 |
| 4 | PC 登录页保留内联 SVG + 三个品牌标签 | 可行为化 | 已真挂载断言 `svg` 数量与三标签文本 |
| 5 | PC 登录按钮背景为主色、无渐变 | 不可行为化 | 同上（CSS 属性）；保留 |
| 6 | 移动登录页不含霓虹青/渐变 | 不可行为化 | mobile 是 uni-app 页面（uni 运行时 + 自定义元素），桌面 vitest 无法挂载；保留 |
| 7 | 移动登录按钮主色、无渐变 | 不可行为化 | 同上；保留 |
| 8 | 移动品牌渐变 `--ai-gradient-brand` 不含青色 | 不可行为化 | `App.vue` 全局 CSS 变量，行为层取不到计算值；保留 |

- 不可行为化 5 条均已在测试注释里写明一行理由（文件 77/103/110/117/124 行附近）。
- 内置 mutate 反证元测试：该文件没有。
- 保留的源码断言已做空白归一化（`norm()`、`ruleBlock` 用正则匹配选择器与花括号），格式化不会造成假红。

## 注入证明

把 `LoginScreen.vue` 的品牌标签 `数据洞察` 改成 `数据看板`：
- 只有「PC 登录页保留极简品牌门面要素」红：`AssertionError: 缺少品牌能力标签 数据洞察: expected '…' to contain '数据洞察'`（1 failed | 7 passed）。
- 还原后 `LoginScreen.vue` SHA256 `EF06CE3F39B71CC33587CE788EEAB693EB0AC0E8FD87C25B5D21D8EF02369DBC` 前后一致。

## 格式无关证明

只改空白：`LoginScreen.vue` 的 `.login-btn {` → `.login-btn{`，`login.vue` 的 `.submit {` → `.submit{`：
- 旧契约（从 `9dc1ebe93^` 取出，临时文件运行）：2 failed（`Error: 缺少规则 .login-btn`、`Error: 缺少规则 .submit`），6 passed；
- 新行为断言：8 passed。
- 还原后 SHA256：`LoginScreen.vue` `EF06CE3F…9DBC`、`login.vue` `DF820B5685AA34AE1153D3A679761D146689BC9096E14F0FC6CA027E5C822246`，均与改前一致。

## 门禁

- 定向：`pnpm exec vitest run src/utils/loginVisualFacade.contract.test.ts` → 8 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
- 全量按任务要求不跑。

## 改动文件

- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该行，标 t740）
- 本 note
- 测试文件本身无需改动（已是行为 + 带理由的保留断言形态）
