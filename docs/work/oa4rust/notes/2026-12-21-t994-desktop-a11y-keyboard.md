# t994 · desktop 键盘与焦点可访问性审计

日期：2026-12-21 · 任务：t994（attempt 76cd209b-788f-48be-9ab1-110403e57e47）

范围：`oa4rust/frontend/apps/desktop/src` 的弹窗/抽屉/下拉、审批详情、列表、表单。

## 结论

- 已修 3 处：Settings 分组 tab 键盘不可达；内容审核待审行键盘不可达；审核抽屉无焦点陷阱/Esc/焦点归还。
- 全局模态管理器 `src/utils/modalFocus.ts:10-11` 只接管
  `.modal-overlay,.upload-overlay,.paging-overlay,.modal-mask,.preview-overlay,.mo,.detail-drawer`
  —— 手写 `.o2-drawer-panel`（详情/预览/审核/抄送等抽屉）不在其中，是系统性的同类缺口；
  本单只修审核抽屉，其余列入下表待后续。
- 仅图标按钮无 aria-label：全量扫描 0 处。

## 判定表

| 交互 | file:line | 键盘路径 | 判定 | 处理 |
|---|---|---|---|---|
| Settings 分组 tab | `Settings.vue:15` `<li role="tab" @click>` | 无 tabindex，无法聚焦，Enter/空格无效 | **缺陷** | **已修**：`tabindex="0"` + `@keydown.enter/space` 切换分组 |
| 内容审核待审行 | `ContentReviewView.vue:111` `<tr @click>` | 行不可聚焦；行内只有「查看内容」链接，打开审核抽屉只能鼠标 | **缺陷** | **已修**：`tabindex="0"` + Enter/空格 `selectReview(row)` |
| 审核动作抽屉 | `ContentReviewView.vue:124` `section role=dialog` | 打开后焦点留在背景；Tab 可逃逸；Esc 不关闭；关闭不还焦点 | **缺陷** | **已修**：打开聚焦抽屉、Tab 循环、Esc 关闭、关闭还焦点给触发行 |
| 文档详情/编辑抽屉 | `ContentDocumentsView.vue:332,350` | 同上（不在全局管理器选择器内） | 同类缺陷（未修，后续单） | 记录 |
| 文件预览抽屉 | `ContentFilesView.vue:279` | 同上 | 同上 | 记录 |
| 人员详情抽屉 | `OrgDirectoryView.vue:104` | 同上 | 同上 | 记录 |
| 抄送抽屉 | `StartedWorkView.vue:57` | 同上 | 同上 | 记录 |
| 文档/审核行（文档表） | `ContentDocumentsView.vue:313` | 行不可聚焦（行内有操作按钮可达） | 可达性退化，非阻断 | 记录 |
| 抽屉背景遮罩 | `ContentDocumentsView.vue:331` 等 `div @click` | 仅鼠标可点关闭 | 非缺陷（有关闭按钮） | 不改 |
| 图标按钮 aria-label | 全量扫描 | — | 无问题 | — |
| 其它手写模态 | `modalFocus.ts` 管理的类名 | 全局 Esc/Tab 陷阱/焦点归还已覆盖 | 通过 | — |

## 证据

- 新测试：
  - `src/views/Settings.tabKeyboard.test.ts`：tab 有 `tabindex=0`，Enter 与空格切换分组（aria-selected）。
  - `src/views/ContentReviewView.keyboardDrawer.test.ts`：①行可聚焦、Enter 开抽屉；②空格开抽屉后焦点进入抽屉，Esc 关闭且焦点回到触发行。
- 对 HEAD 旧实现 RED（临时 `git show HEAD:...` 还原两文件，跑后按备份还原，SHA 一致）：
  - Settings：`AssertionError: tab 必须可聚焦: expected null to be '0'`
  - ContentReview：3 failed（行无 tabindex / 抽屉打不开）
- 注入反证：把 `if (e.key === 'Escape')` 改成 `'NotEscape'`，仅②红
  （`expected null ... Escape 必须关闭抽屉`）；还原后 `ContentReviewView.vue` SHA256
  `FAFE5EC121DE90AC923A6CF10E8837E7D0F4AA8C79961E482A09B4196AA6BA6B` 前后一致。
- 门禁：定向 8 文件/31 条通过；`pnpm typecheck`（apps/desktop）EXIT=0；
  `node scripts/check-docs-integrity.mjs`（仓库根）EXIT=0，失效 0，tracked 7786。
