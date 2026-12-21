# t996 · desktop a11y 续：modalFocus 推广到手写抽屉

日期：2026-12-21 · 任务：t996（attempt 37b6965a-c0b9-461e-9e49-4fb78ab7fb18）

范围：`oa4rust/frontend/apps/desktop/src` 的手写抽屉与弹层。

## 结论

- 把全局 `installViewModalManager()`（`src/utils/modalFocus.ts`）的选择器扩到
  `.o2-drawer-panel`：人员详情、抄送、文档详情/编辑、文件预览抽屉从此统一获得
  「打开聚焦抽屉、Tab 循环、Escape 关闭、关闭还焦点、背景 aria-hidden、aria-modal」。
- Escape 对手写抽屉改为点击它自己的 `.o2-drawer-close`（沿用视图原有 close 逻辑），
  原有 `@click.self` 家族行为不变。
- 修复释放时误删作者自带属性：只在管理器自己添加时才移除 `role` / `aria-modal`。

## 判定表（取证：逐个读组件源码）

| 抽屉 | file:line | role | 可聚焦/Tab 循环/Esc/还焦点（修前） | 修后 |
|---|---|---|---|---|
| 人员详情 | `OrgDirectoryView.vue:104` | `role="dialog" aria-label` | 无 tabindex；Tab 可逃逸；Esc 无效；不还焦点 | 统一管理 |
| 抄送人员 | `StartedWorkView.vue:57` | `role="dialog" aria-label` | 同上 | 统一管理 |
| 文档详情 | `ContentDocumentsView.vue:332` | `role="dialog" aria-label` | 同上 | 统一管理 |
| 文档编辑 | `ContentDocumentsView.vue:350` | `role="dialog" aria-label` | 同上 | 统一管理 |
| 文件预览 | `ContentFilesView.vue:279` | `role="dialog" aria-label` | 同上 | 统一管理 |
| 背景遮罩 | 各视图 `div.o2-drawer-backdrop @click` | 无可聚焦语义 | 仅鼠标可关闭 | 不改（抽屉有关闭按钮） |
| 其它手写模态 | `modalFocus.ts` 原选择器家族 | 管理器已接管 | 通过 | 不回归 |

## 实现

`src/utils/modalFocus.ts`：

1. `OVERLAY_SELECTOR` 增加 `.o2-drawer-panel`。
2. Escape：若 overlay 是 `.o2-drawer-panel` 且有 `.o2-drawer-close`，`click()` 它；否则保持
   原来的 `overlay.dispatchEvent(click)`。
3. `ManagedModal` 记录 `hadRole/hadAriaModal`，`releaseManaged` 只移除管理器添加的属性。

## 证据

- 新测试 `src/utils/modalFocus.drawer.test.ts`（真挂载与视图同构的抽屉宿主 + 真实管理器）：
  ① 打开后焦点进入抽屉；② 末元素 Tab → 首元素；③ Escape 关闭且焦点回触发按钮。
- 对 HEAD `modalFocus.ts` RED：3 failed（焦点未进入 / Tab 未循环 / Esc 未关闭）。
- 注入反证：`record.opener.focus()` → `void record.opener`，仅 ③ 红（1 failed | 2 passed）；
  还原后 SHA256 `A1ACEF2971787B6A058B0793F4E890540DF077022D18463D3730D7907782D4ED` 前后一致。
- 定向回归：`modalFocus.drawer / modalFocus / modalFocus.a11yName.contract /
  modalFocus.overlayFamilies.contract / ContentReviewView.keyboardDrawer` = 5 文件 28 条通过。
- docs-integrity：EXIT=0，失效 0，tracked 7791。
- typecheck：`pnpm typecheck`（apps/desktop）因**并行任务在工作区改动的**
  `packages/apis/src/domainFacades.ts(118,84)`（`AutomationRuleListParams` 的 `enabled: boolean`
  与 `Record<string,string>` 不兼容）而 EXIT=2；本单改动的 `modalFocus.ts` 与测试无类型错误。
