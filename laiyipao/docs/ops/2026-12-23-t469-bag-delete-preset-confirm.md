# t469：bag 删除已保存预设无二次确认（t465-1）

## 1. 问题

`bag.vue:494-498` 的「删除」伪按钮（click + Enter）直连 `doDeletePreset`（:1400），没有二次确认；预设一经删除不可恢复，误点即丢。同页 `doWash`（t446）与 `doSynthesize` 均已接入 `confirmConsume` 并在弹窗前置共享写守卫，删除预设是唯一遗漏。

## 2. 依据

- `confirmConsume`（`bag.vue:889-901`）：`uni.showModal` 包装，cancel/fail 均解析为 false；`doWash`（:911-933）与 `doSynthesize` 都是「先置 `presetWriteBusy` → await confirmConsume → `if (!ok) return` → 业务写 → finally 复位」。
- `doDeletePreset`（:1400-1412）原本只有 `presetWriteBusy` 在途守卫，无确认弹窗；共享守卫还保护 `doSetCurrent` / `doApplyPreset` 交叉写 `/me/presets`（R276）。

## 3. 改动

- `laiyipao/miniapp/src/pages/bag/bag.vue`：`doDeletePreset` 在 `presetWriteBusy = true` 之后 `await confirmConsume('确认删除预设', '删除预设「${p.name}」？删除后无法恢复。', '删除')`，`if (!ok) return`，确认后才 `api.deletePreset` + `loadPresets()`；`finally` 复位守卫。
- `laiyipao/miniapp/src/pages/bag/bag.test.ts`：新增 t469 用例——点击/Enter 取消均不发请求、弹窗待决期间连点只弹一次、挂起弹窗确认后删除一次且守卫复位。
- `laiyipao/miniapp/src/pages/bag/bag_preset_inflight.test.ts`：`beforeEach` 的 `showModal` 桩默认返回确认，保持 R276 守卫用例原义。

## 4. 验证

- RED（改前）：`pnpm vitest run src/pages/bag/bag.test.ts` → **1 failed | 50 passed (51)**，`AssertionError: expected "vi.fn()" to be called 2 times, but got 0 times`。
- GREEN（改后）：`bag.test.ts` **51 passed**；`bag_preset_inflight.test.ts` 初次全量因默认 showModal 不 resolve 失败 1 例，补桩后两文件 **55 passed**。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **324 文件通过 | 1 跳过（325）；2888 用例通过 | 2 跳过（2890）**。

## 5. 遗留风险

- `confirmConsume` 依赖 `uni.showModal`，在 H5/小程序端样式不同，但文案、取消语义与已上线的洗练/熔炼确认一致。
- 与洗练/熔炼共用 `presetWriteBusy`：确认弹窗弹出期间其它预设写操作会被挡住，属预期串行保护。
