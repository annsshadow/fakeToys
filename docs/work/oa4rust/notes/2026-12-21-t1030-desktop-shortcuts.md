# t1030 · desktop 全局快捷键与命令面板审计

日期：2026-12-21 · 任务：t1030（attempt 2 `9d4d5636-b9bd-4596-8758-d24b1c75b3a1`）
范围：`oa4rust/frontend/apps/desktop` 与 `oa4rust/frontend/packages/ui` 的全局快捷键、命令面板、document 级 keydown。

## 结论

- 真缺陷 2 处，已修并各配 1 条真挂载测试：
  1. 命令面板重复打开泄漏焦点陷阱：关闭后 Tab 被永久吞掉（`AppShell.vue`）。
  2. 模态框内 Ctrl/Cmd+K 把焦点抢到背景顶栏搜索框（`globalSearchShortcut.ts`）。
- 其余监听均有打开态守卫与卸载清理；`contactSheetShortcut` 从未安装（死代码），不修。

## 清单（file:line）

| 位置 | 行为 | 卸载 |
|---|---|---|
| `apps/desktop/src/utils/globalSearchShortcut.ts:13-25` | Ctrl/Cmd+K → 聚焦 `input[data-oa-global-search]` | 返回 disposer；`main.ts:343` 不调用（应用生命周期常驻，注释说明） |
| `apps/desktop/src/utils/contactSheetShortcut.ts:41-61` | Ctrl/Cmd+Enter、Alt+←/→ → 多步表单上一步/下一步 | 返回幂等 disposer；**全仓无安装点** |
| `packages/ui/src/components/AppShell.vue:87-89` | 顶栏搜索框 Ctrl/Cmd+K → 打开命令面板；Enter → 全局搜索 | 元素级，随组件 |
| `packages/ui/src/components/AppShell.vue:189-192` | 命令面板 Esc / ↑ / ↓ / Enter | 元素级 |
| `packages/ui/src/components/AppShell.vue:369-373,475,485` | 移动抽屉 Esc 关闭 | `onUnmounted` 移除 |
| `packages/ui/src/components/AppShell.vue:452-454` | 用户菜单 Enter/Space | 元素级 |
| `packages/ui/src/components/focusTrap.ts:30-56` | 每次安装注册 document 捕获级 Tab 陷阱 | `release()` 移除 |
| `packages/ui/src/components/ConfirmDialog.vue:8-11`、`FormDialog.vue:9-12` | document Esc → cancel（仅 open 时） | `onUnmounted` 移除 |
| `apps/desktop/src/utils/modalFocus.ts:180-250` | 手写模态 Esc 关闭、Tab 循环、焦点归还 | dispose 移除 |
| `apps/desktop/src/utils/toast.ts:306-319` | 确认 Toast Esc/Enter/Tab | 关闭时 `:259` 移除 |

## 判定表

| 候选 | 证据 | 判定 |
|---|---|---|
| 命令面板重复打开 | `AppShell.vue` `openCommandPalette()` 无「已打开」守卫；每次 `installFocusTrap` 新句柄覆盖旧句柄，旧 document 监听永不释放。路径：Ctrl+K 打开 → 面板内 Ctrl+K（焦点被全局快捷键抢回背景搜索框）→ 再 Ctrl+K（重复打开）→ Esc（只释放最新一个）→ Tab 被幽灵陷阱 `preventDefault` | **真缺陷（已修）** |
| 模态框内 Ctrl+K | `globalSearchShortcut.ts` 无 input/modal 守卫，焦点从打开的命令面板/确认框逃到背景 | **真缺陷（已修）** |
| 普通输入框内 Ctrl+K | R207 契约明确「from anywhere in the app」，且 Ctrl+K 是全局搜索的通行约定 | 不判缺陷 |
| `contactSheetShortcut` | 全仓无安装点，无运行时影响 | 死代码，记录不修（避免扩大面） |
| 重复注册 / 未清理 | 所有 document 监听都有 open 守卫 + 卸载清理；全局搜索为应用生命周期常驻（`main.ts:343` 注释） | 通过 |
| 与浏览器原生快捷键冲突 | Ctrl+K 覆盖 Chrome 地址栏搜索属 R207 既定产品行为，顶栏有 ⌘K 提示 | 记录 |
| 快捷键提示 | 顶栏 placeholder/title 写死 `⌘K`，Windows 实际为 Ctrl+K | 可发现性小瑕疵，记录（未修） |
| 移动抽屉 Esc / 对话框 Esc | 仅在打开态生效，属模态关闭语义 | 通过 |

## 修复

1. `packages/ui/src/components/AppShell.vue` `openCommandPalette()`：已打开时只把焦点放回命令面板搜索框并 return，不再重复安装焦点陷阱。
2. `apps/desktop/src/utils/globalSearchShortcut.ts`：当 `document.activeElement` 位于打开的
   `[role="dialog"][aria-modal="true"]` 内时直接返回（不 preventDefault、不移动焦点）。

## 证据

- 新测试 `packages/ui/src/components/AppShell.commandShortcutLeak.behavior.test.ts`（真挂载 AppShell + 真 vue-router/pinia）：
  修前 RED `AssertionError: 命令面板关闭后 Tab 不得再被幽灵陷阱拦截: expected true to be false`；修后 GREEN。
- 新测试 `apps/desktop/src/utils/globalSearchShortcut.modalGuard.test.ts`（2 条）：模态框内不抢焦点且不吞默认行为；模态框移除后快捷键恢复。修前 1 failed | 1 passed，修后 2 passed。
- 注入反证 1（去掉 AppShell 守卫）：泄漏测试精确红；`AppShell.vue` SHA256
  `D7C310C76126A0E03354BC3A72963F845200367A8399EE951C326FD5A2CEA9E6` 前后一致。
- 注入反证 2（去掉模态守卫）：仅模态用例红（1 failed | 1 passed）；`globalSearchShortcut.ts` SHA256
  `018D38E898A48289C16E724EF4AF2BB93D1D8F70E887B8B096C6873A1C317FD6` 前后一致。
- 回归：`AppShell.commandShortcutLeak / AppShell.focusTrap.contract / AppShell.aiShell.behavior` = 18 passed；
  `globalSearchShortcut.modalGuard / globalSearchShortcut` = 8 passed。
- 门禁：desktop `pnpm typecheck` EXIT=0；packages/ui `pnpm typecheck` EXIT=0；docs-integrity EXIT=0
  （失效 0，tracked 7833）。
