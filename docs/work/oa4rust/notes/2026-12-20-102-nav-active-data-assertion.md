# navActive：旧路径守卫改数据断言（t755）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 表中 `packages/ui/src/components/navActive.contract.test.ts`（AppShell.vue + pcPrimaryNav.ts，P0，可行为化=是，未处理）。
- 范围：`navActive.contract.test.ts` + 本 note。

## 1. 逐条判断

| it | 断言对象 | 判断 | 处置 |
|---|---|---|---|
| 1 兄弟路由不互亮 / 2 精确命中 / 3 子路由 / 5 至多一个 active | `isNavActive` 纯函数 | 本身就是行为断言 | 保留 |
| 4 `AppShell.vue` 必须 `isNavActive(route.path, path)`、不得回退 `startsWith` | 源码正则 | 可行为化（挂载 AppShell 检查 active 类），但需整页 harness | **保留**，理由：本轮只做零挂载成本的转换；AppShell 的挂载 harness 在 AppShell.aiShell.behavior.test.ts 里，可下一轮扩展 |
| 6 `pcPrimaryNav.ts` 不得含旧路径 | 文件文本 | **可行为化**：直接读导出的导航数据 | **已转换**：`import { pcPrimaryNavGroups } from './pcPrimaryNav'`，对 `JSON.stringify(pcPrimaryNavGroups)` 做同一组 not.toContain |

转换后的用例：

```ts
it('旧路径不得出现在唯一导航源（行为：直接读导出的导航数据）', () => {
  const serialized = JSON.stringify(pcPrimaryNavGroups)
  for (const legacy of ['/dashboard', '/process', '/im', '/bbs', '/meeting', '/queryview', '/fileinfo'])
    expect(serialized, legacy).not.toContain(legacy)
})
```

## 2. 注入证明

在 `pcPrimaryNav.ts` 的第一项前插入 `{ path: '/dashboard' },`：

```
Tests  1 failed | 5 passed (6)      INJECTED=1
（断言原文：Received: "[{...{"path":"/dashboard"}...]"，命中 legacy '/dashboard'）
pcPrimaryNav.ts 还原后 SHA256 一致（restore_equal=True），复跑 6 passed
```

## 3. 格式无关证明

**未产出**：被转换的断言读的是**导出的数据结构**，对源码空白/引号天然不敏感（这正是转换的目的）；而仍格式敏感的是 it4 的正则，它本轮未转换。没有在同一轮里做「改引号 → 旧 needle 红 / 行为绿」的对照，不冒充。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（navActive） | 0（6 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
