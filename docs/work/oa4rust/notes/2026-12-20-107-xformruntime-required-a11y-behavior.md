# XformRuntime 必填语义：源码契约 → 真挂载行为断言（t705）

- 来源：note 088 的 P0 族 `apps/desktop/src/components/XformRuntime.requiredA11y.contract.test.ts`（表格记 5 条，文件实际 6 个 `it`）。
- 真实对象：`oa4rust/frontend/apps/desktop/src/components/XformRuntime.vue`（R225，WCAG 3.3.2 / 4.1.2）。
- Harness：`createApp` + `mount` 到真实 DOM（jsdom），`@vitest-environment jsdom`；组件只依赖 props，不需要 mock 门面或 vue-query。
- 新增：`XformRuntime.requiredA11y.behavior.test.ts`（6 个用例）。

## 断言映射（旧 6 条 → 新 6 条）

| 旧契约 | 新行为断言 |
| --- | --- |
| it1「保留模板锚点，契约不能静默空转」 | 每种 kind 都渲染出真实控件：`textarea`、`select`、`[role=group]`、`input[type=number]`、`.xform-display` 文本；分支被删时 DOM 查询直接失败 |
| it2「装饰星号对读屏隐藏」 | 必填模块的 `span.required` 在 DOM 中恰好 1 个且 `aria-hidden="true"`；可选模块无星号 |
| it3 textarea 必填 | 真 `textarea` 的 `required === true`；可选 textarea 无 `required` 属性 |
| it4 select 必填 | 真 `select` 的 `required === true`；可选 select 无 `required` 属性 |
| it5 普通 input 必填 | 真 `input[type=text]` 的 `required === true`；可选 input 无 `required` 属性（证明 `required || undefined` 不渲染 `required="false"`） |
| it6 复选组 | `[role=group]` 的 `aria-required === "true"`；可选组无 `aria-required` 属性 |

6 条全部可行为化，旧契约文件删除；没有需要保留的不可行为化断言（it1 的锚点意图由真实 DOM 查询覆盖）。

## 注入证明

在 `XformRuntime.vue:38` 把 `:aria-required="module.required ? 'true' : undefined"` 改成 `:aria-required="undefined"`：
只有 it6 红：`AssertionError: expected null to be 'true'`（1 failed | 5 passed）。
还原后 SHA256 `8F65F549D26BA2E642DF2BF5C2C70A3E6B441077A9FF52F4CFB94D7A2F758626` 注入前后一致。

## 格式无关证明

只改格式：`class="required"` → `class='required'`，`:required="module.required || undefined"` → `:required="module.required  ||  undefined"`（仅引号/空白）：
- 旧契约：5 failed | 1 passed（it6 的 needle 未被改动，故仍绿）；
- 新行为：6 passed。
还原后 SHA256 仍为 `8F65F549…8626`。

## 门禁

- 定向：`pnpm exec vitest run src/components/XformRuntime.requiredA11y.behavior.test.ts` → 6 passed。
- `pnpm typecheck` → EXIT 0。
- 全量 `pnpm test` → 370 files / 2713 tests passed，EXIT 0（首次运行有 1 个无关套件 EBUSY：并行成员写入时锁定 LoginScreen.vue，重跑全绿）。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/components/XformRuntime.requiredA11y.behavior.test.ts`（新增）
- `oa4rust/frontend/apps/desktop/src/components/XformRuntime.requiredA11y.contract.test.ts`（删除，6 条全部被行为用例覆盖）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行，标 t705）
- 本 note
