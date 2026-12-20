# AppShell 搜索入口 marker 走 DOM 断言，并删 shortcutMarker ①（t843）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`packages/ui/src/components/AppShell.aiShell.behavior.test.ts`（追加）、`apps/desktop/src/utils/shortcutMarker.contract.test.ts`（删 ①）、本 note。

## 1. 做法

复用了仓库里既有且可用的 AppShell harness（真 memory router + Pinia + 真 SDK 单例，`mountShell(path)`），追加：

```ts
it('搜索入口带 data-oa-global-search 且可聚焦（R207 接线的 DOM 版）', async () => {
  const { host } = await mountShell('/workbench/today')
  const entry = host.querySelector('[data-oa-global-search]') as HTMLElement | null
  expect(entry, '搜索入口缺失').not.toBeNull()
  entry!.focus()
  expect(document.activeElement).toBe(entry)   // 真实语义：可聚焦，而不只是属性字符串
})
```

## 2. 先绿后注入（可证伪）

- 追加后实跑：`AppShell.aiShell.behavior.test.ts (6 tests) 6 passed`。
- 注入：从 `AppShell.vue` 删掉 `data-oa-global-search` →
  `AssertionError: 搜索入口缺失: expected null not to be null`，
  `Tests 3 failed | 3 passed (6)`（另外两条命令面板用例也依赖该输入框）。
- 还原后 SHA256 一致（restore_equal=True），复跑 6 passed。

## 3. shortcutMarker 契约的处理

- ① 删除，注明覆盖者 = 上面的 DOM 断言（`shellSource` 读取随之删除）。
- ② 保留并写理由：`main.ts` 是应用入口、有副作用，不能 import；「先安装快捷键再 mount」只能靠源码断言。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（shortcutMarker + AppShell behavior） | 0（7 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
