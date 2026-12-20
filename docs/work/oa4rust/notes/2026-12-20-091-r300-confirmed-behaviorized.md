# R300 AppShell 契约：确认已行为化 + 令牌断言证明（t700）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：只读核对 + 证明；**零产品代码改动**。

## 1. 结论：R300 已经完成转换

当前 `AppShell.aiShell.contract.test.ts` 只有 30 行、2 个 it，文件头明确写着：
「只保留无法从 DOM 行为观测的样式令牌断言。侧栏/顶栏/命令面板/主题/全局搜索的 DOM 与键盘行为已迁移到 AppShell.aiShell.behavior.test.ts（真挂载 AppShell 后驱动交互）」。

行为侧 `AppShell.aiShell.behavior.test.ts`（151 行，5 个用例）实跑：**5 passed**，覆盖
面包屑/页签/命令入口、Ctrl+K 与 meta+K 打开 + Escape 关闭 + 焦点归还、方向键 + Enter、
全局搜索回车带 query 跳转、主题切换真实改 `data-theme` 并更新文案/图标。

## 2. 逐条判断

| R300 断言 | 判断 | 理由 |
|---|---|---|
| `.logo-icon` 背景用 `--ai-gradient-brand`、`.nav-item.active` 用 `--ai-gradient-surface` | **保留（不可行为化）** | jsdom 不计算 scoped CSS，也不解析 `var(--ai-*)` 自定义属性；这是静态样式 |
| 命令面板/主题切换消费 `--ai-cmd-*`、`--ai-shadow-3`、`--ai-motion-fast`、`--ai-ease-spring` | **保留（不可行为化）** | 同上（尺寸/动效令牌） |

没有发现可删的冗余：行为部分已不在契约文件里。

## 3. 注入证明

把 `var(--ai-gradient-brand)` 改成 `var(--ai-gradient-surface)`：契约红（1 failed | 1 passed，exit 1）。

## 4. 格式无关证明

只改空白：`var( --ai-gradient-brand )` →
- 旧 needle（regex `var\(--ai-gradient-brand\)`）红；
- 行为用例绿（Test Files 1 failed | 1 passed；Tests 1 failed | 6 passed）。

两次改动后 `AppShell.vue` 均按原始字节还原，SHA256 前后一致（restore_equal=True），复跑两文件全绿。

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 定向 vitest（R300 + AppShell 行为） | 0 | 7 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2716 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
