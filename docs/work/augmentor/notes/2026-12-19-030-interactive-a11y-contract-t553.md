# t553 交互级 a11y 可执行验证（焦点/键盘/Tab/错误提示）

- 日期：2026-12-19
- 任务：t553（attempt 2，aug-oc2）
- 上游：t547 已修 7 处确定性裸控件（aria-label），本单处理其记为「静态不可判定」的交互级项。

## 1. 目标与边界

把 t547 只能用静态推断的交互级 a11y 项，改成**可执行、可证伪**的测试契约，验证：

- 错误提示是否以 `role="alert"` 被读屏感知；
- 弹窗是否有 `role="dialog" / aria-modal / aria-labelledby` 语义与可访问关闭按钮；
- Esc 是否触发关闭。

只用 augmentor/web 现有工具链（vitest + RTL + antd6 + jsdom）。不重写 antd、不盲改样式。

## 2. 审计清单（只读，先于任何改动）

| 项 | 判定 | 严重度 |
|---|---|---|
| 错误提示 `role="alert"` | antd6 `message.error` 原生将 toast 渲入带 `role="alert"` 的节点；项目 21 个页面动作统一走 `message.error`，无自定义静默通道 | 无缺陷 |
| Modal/Drawer 语义 | 4 处 `<Modal>`（ExportDialog:112、Versions:455/500/581/628、DataManagement:839）均为 antd6 原生 `role="dialog"+aria-modal+aria-labelledby`，关闭按钮原生 `aria-label="Close"` | 无缺陷 |
| Esc 关闭 | antd6 Modal 原生监听 document 的 Escape → 触发 `onCancel`；无自定义拦截 | 无缺陷 |
| 焦点进入 dialog / 焦点陷阱 / 焦点返回 | **jsdom 不可判定**：探针实测打开后 `activeElement` 仍停在 trigger（rc-dialog 依赖真实浏览器 focus 管理），无像素/真实焦点栈 | 未验证（工具链限制） |
| 焦点环 | `index.css` 无 `outline:none`，antd 原生 `:focus-visible` 提供；像素级对比度 jsdom 无法判定 | 未验证（工具链限制） |
| Tab 顺序 | 无自定义 `tabIndex` / `onKeyDown` / `autoFocus`（全项目 grep 为 0），顺序即 DOM 顺序，antd 原生可达 | 无缺陷 |

结论：交互级 a11y 全部由 antd6 原生正确覆盖，**项目代码无确定性缺陷**。按「能自然红的才改」原则，产品代码零净改动。

## 3. 交付物：可执行契约（非永真断言）

新增 `augmentor/web/src/pages/T553.interactiveA11y.contract.test.tsx`，针对真实组件 `ExportDialog`，以 DOM 断言：

1. 导出失败时服务端判决文案出现在 `[role="alert"]` 节点内（`batchExport` reject `{response:{data:{detail}}}`）。
   —— 把 `message.error` 换成 `console.error` 或静默吞掉，此用例必红。
2. 弹窗打开时存在 `[role="dialog"]` + `aria-modal="true"` + `aria-labelledby` + 可访问关闭按钮（`/close/i`）。
3. Esc（`keyDown document`）触发 `onClose`。

对现状跑：**3 passed**（现状本就正确，契约作为回归守卫，防升级/重构静默退化）。

## 4. 注入反证（证明可证伪）

- 基线：`ExportDialog.tsx` SHA256 = `3571E6E9D9E58B26155406472FFF19229F0AD0260597DFB6A3929426E0232F52`，`git diff --quiet` = 0。
- 注入：临时把 `catch` 里的 `message.error(bulkErrorDetail(err, '导出失败'))` 改为静默 `void err`。
- 复跑用例①：**精确变红** —— `expected true to be false`（`alerts.some(el => el.textContent.includes(detail))` 为 false，超时），`Test Files 1 failed / Tests 1 failed | 2 skipped`。
- 还原：字节级写回，`git diff --quiet` = 0，SHA256 前后一致。

产品代码零净改动。

## 5. 门禁（augmentor/web）

见任务更新 commandsRun。

- typecheck / lint / format:check / build:check：全绿（EXIT=0）。
- 本任务定向测试 `T553.interactiveA11y.contract.test.tsx`：3 passed（EXIT=0）。
- 全量 `pnpm test`：**1 failed | 554 passed（48 files / 555 tests）**，唯一失败与本任务无关：
  - `src/schemas/main-schemas.conformance.test.ts:434`：`ConfigResponse 注释行号与现量不符: expected 30 to be 28`。
  - 根因：并行 agent（t546 后端巡检）对 `augmentor/api/routes/config.py` 的未提交改动在顶部新增 `import copy` / `import dataclasses` 两行，把 `ConfigResponse` 类定义从 28 行推到 30 行，而 `web/src/schemas/full-schemas.ts:127` 注释仍记 `config.py:28 → ConfigResponse`。属并行中间态，不在 t553 范围（只改 web 交互 a11y + note），已通知 aug-oc 同步该注释行号。
  - 本任务全程只新增 `T553.interactiveA11y.contract.test.tsx` + 本 note，`ExportDialog.tsx` 注入反证后字节级还原（`git diff --quiet`=0、SHA256 前后一致），未碰任何 schema/config 源码。

## 6. 未验证项（如实记录，不盲改）

- 焦点进入 dialog、焦点陷阱、关闭后焦点返回触发按钮、焦点环像素可见性、暗亮主题对比度：jsdom 无真实 focus 管理与像素渲染，工具链无法判定。若需覆盖，须引入浏览器级测试（playwright），超出本单「只用现有工具链」边界，记为后续可选项。
