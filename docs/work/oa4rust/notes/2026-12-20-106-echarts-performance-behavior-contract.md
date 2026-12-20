# t703 — EChartsView.performance 源码断言转行为断言（P0）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/components/EChartsView.performance.contract.test.ts`、`docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（仅该族一行）
- 纪律：只改该族相关文件；未碰 .local_keys；无 git 操作；EChartsView.vue 产品代码未改（两次注入均还原，SHA 一致）。

## 判据与对象

note 088 第 19 行标记的 P0 族：`EChartsView.performance.contract.test.ts`（13 条源码断言）→ 对象 `EChartsView.vue`，落点「真挂载视图 + mock（harness 先例 R613/R91、t702 chartA11y）」。原文件 4 个 it、14 条 `expect(source)` 断言，全部读源码字符串，不触发任何真实行为。

## 逐条判定

| 原断言（it） | 判定 | 落点 |
|---|---|---|
| ① ResizeObserver + `.resize()` + `disconnect()` | 可行为化 | mock `ResizeObserver` 捕获实例；挂载后断言 observe 的目标是 `.chart-container`、触发回调使 `resize()` +1、卸载使 `disconnect()` |
| ② `if (!chart) echarts.init` + `setOption(option,true)` + `{immediate,deep}` | 部分可行为化 | 改 props 触发：断言 init 只 1 次（复用）、`setOption` 第二参为 `true`（notMerge）、深层改字段（不改引用）触发重绘。`immediate` 在 setup 阶段执行、此时 ref 未就绪而提前 return，无外部可观测差异 → 保留源码判据 + 理由 |
| ③ `import 'echarts/core'` + `echarts.use([` + `chart?.dispose()` | 部分可行为化 | 模块级装配副作用不从 DOM/请求可观测 → 前两条保留源码判据 + 理由；`dispose()` 可行为化：卸载断言 mock 实例 `dispose()` 调用 1 次 |
| ④ `CHART_PALETTE` + `getComputedStyle` + 无硬编码色值 | 可行为化 | stub `getComputedStyle` 令 `--brand` 返回哨兵 `#123456`；断言下发 option 的 `series[0].itemStyle.color === 哨兵`，且 option 序列化后不含旧硬编码 `#00d4ff/#f59e0b/#ef4444` |

## 实现

沿用 t702 同文件改写方式：`// @vitest-environment jsdom`，`vi.mock` 掉 echarts/core、charts、components、renderers（画布渲染在 jsdom 无意义），`vi.hoisted` 记录 init/setOption/resize/dispose 调用；`createApp` + `reactive` 包装组件真挂载 EChartsView，通过改 `state.data` 触发 watch。4 条行为断言 + 2 条保留源码断言（各带理由注释），共 6 个 it。

注意一个 harness 细节：watch 的 `immediate: true` 在挂载时因 `chartRef.value` 未就绪而提前 return，故每个用例都先 `state.data = [...state.data]` 让实例建立，再断言 resize/dispose/调色板。

## 两条证伪

1. **注入证明（改坏行为 → 精确红 → 还原）**：把 `chart.setOption(option, true)` 改为 `chart.setOption(option, false)` → it② 精确红 `expected false to be true`（`:145`），其余 5 条绿，`INJECT_EXIT=1`；还原后 EChartsView.vue SHA256 前=后=`EA1CD13DDC1BF53C6D89A7A7D6234A275BC55CEDC8C7F9739F632BD7BD60A905`（`SHA_MATCH=True`）。第二条注入把 `itemStyle color: readPalette()[i % 4]` 改为硬编码 `'#00d4ff'` → it④ 精确红 `expected '#00d4ff' to be '#123456'`，`SHA_MATCH=True`。
2. **格式无关证明（只改空白 → 旧 needle 红、行为断言绿）**：把 `chart.setOption(option, true)` 的空格去掉为 `chart.setOption(option,true)`（语义不变）→ 旧 needle 文本 `Contains=False`（源码断言在此会红），但 6/6 行为断言全绿 `FORMAT_TEST_EXIT=0`，`SHA_MATCH=True`。说明行为断言不依赖源码空白/引号，而旧断言依赖。

## 门禁

| 命令 | 退出码 | 结果 |
|---|---|---|
| `npx vitest run EChartsView.performance.contract.test.ts`（定向） | 0 | 6 passed |
| `pnpm typecheck` | 0 | 7 workspace 项目全包通过 |
| `npx vitest run`（全量） | 0 | 371 files / 2723 tests passed，28.52s |
| `node scripts/check-docs-integrity.mjs` | 0 | 58 solutions / 失效 0，.tmp-* 0 |

全量一次通过，无并发瞬态红。输出里的 `HTMLCanvasElement.getContext` 未实现告警为 jsdom 既有告警，非断言失败。

## note 088 同步

`2026-12-20-088-source-assertion-inventory.md` 第 19 行（该族）末尾追加 `—— 已处理（t703）：4 条行为断言覆盖 resize/reuse/dispose/主题令牌，2 条模块装配/immediate 保留（理由见 note 106）`；按纪律只改该行，不重排整表。
