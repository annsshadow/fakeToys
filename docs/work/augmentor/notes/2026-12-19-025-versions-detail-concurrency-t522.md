# 忙态与并发守卫收尾：Versions 详情/数据乱序（T522）

- 日期：2026-12-19
- 范围：`augmentor/web/src`；接续 t497 / t501 / t510 / t518 的余项。
- 性质：先盘点余项，只有实测变红的才改；保留项写理由。
- 改动面：`pages/Versions.tsx`、`pages/Versions.test.tsx`。

## 1. 余项盘点与判定

| # | 余项（来源） | 位置 | 可证伪的失败路径 | 判定 |
|---|---|---|---|---|
| 1 | `Export.busy` 是单个字符串（t401 已拆两只动作） | `Export.tsx` 的 `busy: 'preview' \| 'batch'` | A 在飞时 B 可点 ⇒ 旧响应覆盖 | **不是缺陷**：入口有 `if (busy) return` 守卫 + `previewSeq` 作废旧响应 ⇒ 动作被串行化，不是「先回者清空」 |
| 2 | `DataManagement.loading` 被多处绑定（t497 / t488） | `DataManagement.tsx` 写动作 | 一只先回清掉另一只 loading | **不是缺陷**：列表读已拆成 `listLoading`（t488）；8 处写按钮都绑同一只 `loading` ⇒ antd loading 按钮互斥；`handleLoadDemo` 另有 `if (loading) return` |
| 3 | Settings / Dashboard / System 的加载无请求序号（t510 未确证） | 各页 `load*` | 旧响应覆盖新状态 | **保留，不修**：Settings/Dashboard 是挂载时一次加载；System 各面有独立 state 且按钮按各自 loading 互斥，没有可证伪的用户路径 |
| 4 | Multimodal 表单无入口互斥（t510 未确证） | `Multimodal.tsx` | 连发两次 submit ⇒ 两份请求 | **保留，不修**：t510 实测 `@rc-component/form` 的 `validatePromise` 让后一次校验取代前一次 ⇒ 只发 1 次，无可证伪窗口 |
| 5 | `Modal.confirm` 的 async `onOk`（t510 未确证） | 各页确认框 | 双击确认发两次 | **不是缺陷**：antd `ActionButton` 自带 clickedRef + loading |
| 6 | `AugmentForm` 轮询 catch 完全静默（t518） | `components/AugmentForm.tsx` | 进度停住但无提示 | **已修（t518）**，本轮不复做 |
| 7 | 有意静默的 catch（t518 清单） | ExportDialog:85、Augmentation:156/167、DataManagement 多语言开关、Versions 辅助历史 | 吞异常 | **有意保留**：各自有字段级/次要/可达恢复的理由，t518 note 已逐条写明；本轮不重开 |
| 8 | **Versions 详情/数据两路写同一份 detail 状态，无请求序号** | `Versions.tsx` 的 `handleShowDetail` / `handleShowData` | 同一行的「详情」与「数据」两只按钮键不同 ⇒ 忙态不互斥。详情后回时 `setDetail` + `setDetailItems([])` 会把已经拿到的数据条目清掉 | **真缺陷，已修** |

> 为什么不是「两行之间」的竞态：行按钮的 `disabled={busyActions.size > 0 && !rowHasBusy(record.version_id)}`
> 在任一动作在飞时挡住了**别的行**；但同一行的不同动作键（`id:detail` / `id:data`）都算 rowHasBusy，
> 所以两只按钮同时可点 —— 竞态恰好在同一行内。

## 2. RED → GREEN 原文

先写用例（未改产品代码），旧实现上红：

```
FAIL  src/pages/Versions.test.tsx > Versions 详情并发（t522）
      > 同一行的详情与数据乱序返回：后发的数据响应不许被先发的详情响应清掉
Error: expect(received).toBeInTheDocument()
received value must be an HTMLElement or an SVGElement.
Received has type:  Null
Received has value: null
```

修法（最小）：`detailSeq = useRef(0)` 作序号权威；`handleShowDetail` / `handleShowData`
进入时 `const seq = ++detailSeq.current`，每次 `await` 之后只在 `seq === detailSeq.current`
时才写 `detail` / `detailItems` / 打开弹窗；错误提示同样只由最新一次负责。

GREEN：`npx vitest run src/pages/Versions.test.tsx` → **17 passed**。

## 3. 注入反证（还原 SHA 一致）

把 `handleShowDetail` 里 `getVersion` 之后的
`if (seq !== detailSeq.current) return` 注入为不存在 ⇒ 同一条用例精确变红
（同样的 `Error: expect(received).toBeInTheDocument()` / `Received has value: null`）。

还原后 `Versions.tsx` SHA256 前后一致：
`B82C05AFCC60F16CB1D093683EB6CFEA8197555CDC001E0A1BF8EF486C6B1CDD`。

## 4. 门禁

| 命令（`cd augmentor/web`） | 结果 |
|---|---|
| `npx tsc --noEmit` | EXIT=0 |
| `npx vitest run`（全量） | EXIT=0：**545 passed** |
| `npx eslint src/pages/Versions.tsx src/pages/Versions.test.tsx` | EXIT=0 |
| `npm run format:check` | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 5. 未做 / 边界

- 未重开 t518 已定性的静默 catch；未改 Modal.confirm / Multimodal 表单（已核实非缺陷）。
- Settings / Dashboard / System 的加载序号没有可证伪路径，不加守卫（避免为改而改）。
- 未碰 `.local.keys`，未 git add/commit/push。
