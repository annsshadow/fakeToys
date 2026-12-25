# t243 bag 槽位徽标未知技能 id 崩溃修复

- 日期：2026-12-23
- 范围：`laiyipao/miniapp/src/pages/bag/`

## 问题

t231 期间发现：`bag.vue` 槽位模板先判 `selected[i - 1]`，再用
`skillOf(i - 1)!` 访问 `.element` / `.name`。`selected` 来自服务端
`/me/loadout`，可能是旧存档或已下架技能的 id；此时 `skillOf` 返回
`undefined`，非空断言失效，渲染抛
`TypeError: Cannot read properties of undefined (reading 'element')`，
整个背包页白屏。

## 修复

最小改动，只动槽位徽标分支：

- 图标与技能名改为 `v-if="skillOf(i - 1)"`（先查表，再访问）；
- 新增兜底：`v-else-if="selected[i - 1]"` 渲染「未知技能」；
- 「移除」按钮保持 `v-if="selected[i - 1]"`，未知 id 也能清掉；
- `skillOf` 语义不变（空槽/未知 id 都返回 `undefined`，不伪造技能定义）。

正常路径（id 能查到）渲染结果与之前完全一致。

## 测试

- `bag.test.ts` 新增：`t243 槽位含 allSkills 之外的旧 id → 不崩溃，徽标兜底为「未知技能」`
  （`fetchLoadout` 返回 `[999,0,0,0]`，断言 4 槽正常、首槽显示「未知技能」、
  次槽「空槽」、`skillOf(0)` 仍为 undefined）。
- RED：修复前该用例抛 `TypeError ... reading 'element'`；GREEN：`bag.test.ts` 44/44。
- `vue-tsc --noEmit` 通过；eslint 0 error；`r4SecondaryPages.contract` 14/14。

## 依据

- t231 期间逐页审查发现：`bag.vue` 槽位模板先判 `selected[i - 1]`，再用
  `skillOf(i - 1)!` 访问 `.element` / `.name`。`selected` 来自服务端
  `/me/loadout`，可能是旧存档或已下架技能的 id；此时 `skillOf` 返回
  `undefined`，非空断言失效，渲染抛 `TypeError`，整页白屏。
- 旧 id 反证用例：`bag.test.ts:683`
  「t243 槽位含 allSkills 之外的旧 id → 不崩溃，徽标兜底为「未知技能」」：
  `fetchLoadout` 返回 `[999,0,0,0]`，断言 4 槽正常、首槽「未知技能」、
  次槽「空槽」、`skillOf(0)` 仍为 `undefined`（不伪造技能定义）。

## 结果

本次补台账时实跑（2026-12-23，`laiyipao/miniapp`）：

- `bag.test.ts`：44/44 通过；
- `r4SecondaryPages.contract`：14/14 通过；
- `vue-tsc --noEmit` 与 `eslint`：无报错。

命令：

```powershell
pnpm exec vitest run --config vitest.config.ts src/pages/bag/bag.test.ts src/styles/r4SecondaryPages.contract.test.ts
pnpm run type-check
pnpm run lint
```

## 遗留风险

- 服务端旧/已下架技能 id 未迁移、未清理：前端只做兜底展示「未知技能」，
  可移除但不可使用（不伪造技能定义），真实养成与战斗属性仍以服务端为准。
- 其它页面若也用 id 直接查表 + 非空断言，存在同类白屏风险，需另行排查；
  本轮只修 bag 槽位徽标分支。
- 兜底只覆盖槽位徽标：后续新增使用 `skillOf` 的模板时，应沿用
  「先查表、再访问」的写法，避免同类问题。
