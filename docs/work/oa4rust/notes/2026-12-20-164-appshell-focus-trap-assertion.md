# AppShell.focusTrap 断言收口

- 日期：2026-12-20
- 任务：t859（attempt 4，attempt_id `41147c98-e4cf-4d71-939c-2aa5a3190628`）
- 目标文件：`oa4rust/frontend/packages/ui/src/components/AppShell.focusTrap.contract.test.ts`（118 行 / 9 断言 / 0 内存变异）
- 被测源码：`oa4rust/frontend/packages/ui/src/components/AppShell.vue`、`oa4rust/frontend/packages/ui/src/components/focusTrap.ts`

## 一、清单（改前）

| # | 行 | 类型 | 内容 |
| --- | --- | --- | --- |
| ① | 51–58 | 真 DOM 行为 | installFocusTrap 后焦点入面板 |
| ② | 60–69 | 真 DOM 行为 | Tab 从末项回绕到首项 |
| ③ | 71–80 | 真 DOM 行为 | Shift+Tab 从首项回绕到末项 |
| ④ | 82–93 | 真 DOM 行为 | release 归还焦点并移除监听 |
| ⑤ | 95–102 | 真 DOM 行为 | 空面板 tabindex=-1 接焦点 |
| ⑥ | 106–108 | AppShell 源码正则 | import installFocusTrap |
| ⑦ | 109 | 源码字符串 | `ref="commandPaletteRoot"` |
| ⑧ | 110 | 源码字符串 | `commandFocusTrap = installFocusTrap(...)` |
| ⑨ | 111 | 源码字符串 | `commandFocusTrap?.release()` |
| ⑩ | 112 | 源码字符串 | `onUnmounted(() => {` |
| ⑪ | 113 | 源码字符串 | `role="dialog"` |
| ⑫ | 114 | 源码字符串 | `aria-modal="true"` |
| ⑬ | 115 | 源码字符串 | `tabindex="-1"` |
| ⑭ | 116 | 源码字符串 | `data-oa-global-search` |

文件头注释原本就声称「直接执行 focus trap 工具验证行为，而不是源码正则」，⑥–⑭ 与注释不符。
`git ls-files` 确认存在；`git status --porcelain` 对该文件无输出。

## 二、判断表

| # | 判定 | 处理 |
| --- | --- | --- |
| ①–⑤ | 真 DOM 行为 | 原样保留 |
| ⑥⑦⑧⑨⑩ | 接线断言，可由行为覆盖 | 删除；由新集成用例的「打开后焦点入面板」「Tab/Shift+Tab 受限」「Escape 归还焦点」「卸载后不再拦截」覆盖 |
| ⑪⑫⑬ | DOM 属性 | 改为真挂载后读 `role` / `aria-modal` / `tabindex` |
| ⑭ | DOM 属性 + 快捷键 | 改为读顶栏搜索框属性 + Ctrl+K 打开面板 |

结果：8 个 it，全部真 DOM/键盘行为；0 条源码断言；0 个内存变异。
挂载方式与 `AppShell.aiShell.behavior.test.ts` 一致：真 `vue-router`（memory history）+ 真 `pinia` + `AppShell.vue`。

## 三、测试结果

`npx vitest run src/components/AppShell.focusTrap.contract.test.ts` → 8 passed。

## 四、注入反证（对 AppShell.vue）

| 注入 | 结果 |
| --- | --- |
| 不调用 `installFocusTrap` | 集成用例红（焦点未入面板） |
| `closeCommandPalette` 里去掉 `release()` | 集成用例红（焦点未归还）+ 卸载用例红（监听残留） |
| 去掉 `aria-modal="true"` | 集成用例红 |
| 去掉 `data-oa-global-search` | Ctrl+K 用例红 |

四次注入后均还原，SHA256 `ACC5F2223354038DC85B325324906C27097602F368C7A3CF648890FD0F93FDCD` 前后一致。

## 五、格式无关证明

把 `aria-modal="true"` 写成 `aria-modal = "true"`（语义不变）：

- 旧 needle `toContain('aria-modal="true"')` 命中 = False。
- 新行为测试：8 passed。
- 之后已还原。

## 六、门禁

- 定向 vitest：8 passed。
- ui 全量：22 文件 / 96 用例 passed。
- typecheck：`packages/ui` `npx tsc --noEmit` → exit 0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → exit 0（失效 0，tracked 7562）。

## 七、纪律

只改该族测试与本 note；未碰 `.local.keys`；未做任何 git 操作。
