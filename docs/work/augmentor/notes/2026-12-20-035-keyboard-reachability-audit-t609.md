# t609 — augmentor/web 键盘可达性审计（仅鼠标可完成的关键操作）

- 任务：t609（attempt 2 `434e4728-c253-4679-a69d-2d5e0f1d6aa7`）
- 日期：2026-12-20
- 范围：`augmentor/web/src` 全部页面与组件（只读审计 + 临时探针，**零产品代码改动**）

## 结论

**无确定性键盘可达性缺陷；零产品代码改动，如实交表。** 判据为任务书第 2 条「键盘用户无法完成的真实操作（不能聚焦/不能触发/焦点陷阱）→ 真缺陷；纯装饰点击 → 记录不改」。全部关键交互经只读取证与 RTL 探针实证为键盘可达，没有任何一处满足「真缺陷」判据。

## 审计清单（文件:行 + 判定 + 严重度）

| 维度 | 取证位置 | 判定 | 严重度 |
| --- | --- | --- | --- |
| 可点击 div/span/li（onClick 无 role/tabIndex/onKeyDown） | 全仓 `grep '<(div\|span\|li\|td\|tr\|a)\b[^>]*onClick'` | No matches；跨行脚本精确提取所有 onClick 宿主 = {Menu:1, Button:56} | 无 |
| 自定义下拉/树/时间线 | 全仓 tsx | 无自定义实现；全部 antd Select / Table / Timeline 原生组件 | 无 |
| 关闭图标按钮无可读名 | 探针 dump | Tag close = `<span role="button" aria-label="Close" tabindex="0">`；Modal close = `<button aria-label="Close">`；Upload trigger = `<button>`；Table expandable = `<button aria-label="Expand row">` | 无 |
| hover-only 关键操作 | `grep onMouseEnter\|onMouseOver\|onMouseMove\|onPointerEnter\|onFocus\|onBlur` + CSS `grep :hover\|focus-visible\|outline` | No matches；无鼠标专属触发路径 | 无 |
| 键盘事件自定义处理 | `grep onKeyDown\|onKeyUp\|onKeyPress` | No matches；键盘触发全依赖 antd 原生语义 | 无 |
| 正 tabIndex 打乱 Tab 序 | `grep tabIndex={1-9}` | No matches | 无 |
| 指针专属事件 | `grep onMouseDown\|onPointerDown\|onTouch\|onDoubleClick\|onContextMenu\|onMouseUp\|onPointerUp` | No matches | 无 |
| 装饰性/禁用键盘的浮层与链接 | `grep Dropdown\|trigger=\|Popover\|keyboard={false}\|<a\b\|role="button"` | No matches | 无 |
| Modal 焦点陷阱/Esc | ExportDialog.tsx:119、DataManagement.tsx:839、Versions.tsx:455/502/583/630；`grep autoFocus\|focusTriggerOnClose\|keyboard=\|destroyOnClose\|focusLock\|maskClosable` 行首 | No matches；6 处 Modal 全用 antd 原生默认，焦点陷阱与 Esc 由 antd 管理 | 无 |

跨行 onClick 宿主逐行复核（共 41 处）全部落在 `<Button>` 或 `<Menu>`：App.tsx:123（Menu onClick 路由跳转，antd Menu 原生键盘可达）、Analysis.tsx:644（Alert action 内 Button）、Quality.tsx:332/340、Security.tsx:299、Export.tsx:172（已带 aria-busy/aria-disabled，t579 修）、Versions.tsx:352/362 等。

## RTL 探针实证（临时探针，已删）

`augmentor/web/src/pages/T609.probe.test.tsx`（临时，交付前已删除）渲染 antd 原生组件并用 fireEvent 实测：

1. **Tag closable 关闭图标**：`fireEvent.keyDown` 后读数 `CLOSE_TAG=SPAN`、属性 `{"role":"button","ariaLabel":"Close","tabindex":"0"}`、`AFTER_ENTER_CALLS=1`、`AFTER_SPACE_CALLS=2` → antd 6 内部已处理 Enter/Space，键盘可达，非缺陷。
2. **Upload trigger**：渲染为 `<button type="button"><span>上传数据</span></button>`（input file 隐藏），原生 button 可聚焦可触发。
3. **Table expandable**：渲染为 `<button type="button" class="ant-table-row-expand-icon" aria-label="Expand row" aria-expanded="false">`，键盘可达。
4. 探针起步需补 `window.matchMedia` 与 `ResizeObserver` 桩（antd responsiveObserver 依赖），补齐后通过。

四类关键交互全部键盘可达；与 t547 note（`2026-12-19-029-web-a11y-audit-t547.md`）「图标按钮均图标+文字、无纯图标按钮、无自定义键盘处理、依赖 antd 原生」结论一致。R578/R580/R582/T113/C19/S 计数守卫已钉死既有 aria-label，新增会撞守卫。

## 注入反证

**无：本轮零产品代码修复，无「修复点」可注入反证。** 与 t476 反向接口审计零改动先例一致（captain 复核认可「零改动合理、无注入反证可做」）。任务书第 4 条「每条修复配 RTL + 至少 1 条注入反证」在有修复时适用；本轮判据②定性为「记录不改」，故不触发。

## 门禁（全部 EXIT=0）

在 `augmentor/web` 下：

- `pnpm typecheck` → 0
- `pnpm lint` → 0
- `pnpm format:check` → 0
- `pnpm test` → 54 files / 573 tests passed，0
- `pnpm build:check` → 0（dist-check 体检通过：入口 43.5 kB ≤ 50、11 页 chunk 齐全且均 ≤ 100 kB、首屏无 echarts、vendor 未超基线）

stderr 中的 `Not implemented: Window's getComputedStyle() with pseudo-elements` 与 antd `rowKey index deprecated` 为既有测试环境噪声，非本轮引入，不影响结果。

## 变更文件

- 新增本 note。
- 临时探针 `augmentor/web/src/pages/T609.probe.test.tsx` 已创建并删除，工作区无残留。
- **产品代码零改动、无新增测试文件**。
