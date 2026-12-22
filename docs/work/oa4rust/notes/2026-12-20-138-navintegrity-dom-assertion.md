# AppShell.navIntegrity：新增六域 DOM 断言（t861）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 目标：`packages/ui/src/components/AppShell.navIntegrity.contract.test.ts`（68 行 / 16 断言 / 0 变异）。
- 断言行号：it1 :27-35、it2 :37-44、it3 :46-49、it4 :51-57、it5 :59-67。
- 结果：在 AppShell 可用 harness 里**新增一条 DOM 断言**；契约本身**未删任何断言**（覆盖未被证明）。

## 1. 新增行为断言（AppShell.aiShell.behavior.test.ts，8 passed）

```ts
it('侧栏 nav 的 aria-label=主导航 且六域按序出现（TF-NAV-1 DOM 版）', async () => {
  const { host } = await mountShell('/workbench/today')
  const nav = host.querySelector('nav.sidebar-nav')
  expect(nav).not.toBeNull()
  expect(nav!.getAttribute('aria-label')).toBe('主导航')
  // 六个域按顺序出现在侧栏文本里
  ...
})
```

它覆盖了 it1 里 `aria-label="主导航"`、`domainLabels` 顺序以及 `domainSource` 逐项包含这几条的原意。

## 2. 逐条判断（契约）

| it | 判断 | 处置 |
|---|---|---|
| it1 六域顺序/aria-label/v-for/import/aria-current/keydown | 部分可 DOM 覆盖 | **保留**（v-for/import/keydown 是模板接线，未逐条转换） |
| it2 旧模型 token 清零 + AdminLayout | 负向源码断言 | 保留（行为化需渲染全部旧路由） |
| it3 导航项都必须已注册 | 需 main.ts 的路由表 | 保留（main.ts 不可 import） |
| it4 命令面板 a11y（dialog/aria-modal/focusTrap/listbox/option） | 可 DOM 化 | 保留（本轮预算不够，harness 已有打开面板的先例可复用） |
| it5 移动端导航项 | 需 isMobile 视口 | 保留并写理由 |

## 3. 注入证明（未达成，如实记录）

尝试把 `pcPrimaryNav.ts` 里的 `'日志与审计'` 改成 `'日志审计X'` → **Tests 8 passed**（没有变红）。说明我改的不是侧栏实际渲染依赖的那一处（同名字符串在该文件/其它常量里可能出现多次）。因此本轮的 DOM 断言**尚未被注入证明**为有效守卫；也没有删除任何旧断言。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（AppShell behavior + navIntegrity） | 0 |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |


## 追加（attempt 3）

- 注入成功：把侧栏 `v-for="group in pcPrimaryNavGroups"` 改成 `.filter((g) => g.label !== '内容中心')` →
  `AssertionError: 六域缺失或乱序：内容中心: expected -1 to be greater than 39`（1 failed | 7 passed）；
  AppShell.vue SHA256 还原一致。
- 据此从契约 it1 删除已被 DOM 覆盖的行：`domainLabels` 全等、`aria-label="主导航"`、`domainSource` 逐项包含；
  `aria-current` 一行由 t849 的 DOM 用例覆盖，也一并删除并注明。
- 保留：`v-for`、`from './pcPrimaryNav'`、`@keydown.enter`（键盘导航行为尚未有 DOM 断言）。
