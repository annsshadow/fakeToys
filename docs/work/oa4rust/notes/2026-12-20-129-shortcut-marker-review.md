# shortcutMarker 契约判断（t842）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 指定行：`oa4rust/frontend/apps/desktop/src/utils/shortcutMarker.contract.test.ts`（31 行 / 2 断言 / 0 变异）。
- 结论：**零改动**。一条可行为化但因 harness 失败未落地，一条不可行为化。

## 1. 断言与行号

| it | 行号 | 断言 |
|---|---|---|
| ① AppShell 顶栏搜索框带 marker | :20-22 | `shellSource` 含 `data-oa-global-search` |
| ② main.ts 先装全局快捷键再 mount | :24-30 | source 含 import；`indexOf('installGlobalSearchShortcut()')` > -1 且小于 `indexOf("app.mount('#o2-app-root')")` |

## 2. 逐条判断

- ①：**可行为化**（挂载 AppShell 后查 `[data-oa-global-search]`）。本轮写了最小挂载 `shortcutMarker.behavior.test.ts`（只 mock `@oa4rust/sdk/vue` 与 `vue-router`），实跑失败：
  `TypeError: Cannot destructure property 'Component' of 'undefined' as it is undefined.`
  —— 与 t698 同一现象：AppShell 需要仓库里那份完整 harness（真 memory router + Pinia + 真 SDK 单例）。失败文件已删除，没有留下红测。
- ②：**不可行为化**：`main.ts` 是应用入口，有副作用，不能 import；安装顺序只能靠源码断言。保留并写理由。
- 无内置变异元测试（0 变异）。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（shortcutMarker.contract） | 0（2 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 4. 下一步

在 AppShell 的完整 harness（AppShell.aiShell.behavior.test.ts）里追加「搜索框带 marker」的 DOM 断言，然后删掉 ①。
