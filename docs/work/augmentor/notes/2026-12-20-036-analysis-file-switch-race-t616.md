# t616 — web 异步竞态推广审计：Analysis 切文件旧响应覆盖新数据

- 任务：t616（attempt 1 `56ebd9b6-cb5c-43bb-ab24-4568e49403bc`）
- 日期：2026-12-20
- 范围：`augmentor/web/src` 异步竞态与卸载后更新审计（t522 推广）。

## 1. 只读取证清单（文件:行 + 判定 + 严重度）

枚举全部 27 处 `useEffect`，发请求且依赖可变（会重发）的有 4 处；其余 23 处为挂载一次（`[]`）或纯 state 计算，无竞态。

| 位置 | 依赖变化是否重发请求 | 守卫 | 判定 | 严重度 |
| --- | --- | --- | --- | --- |
| `DataList.tsx:44` loadData | 是（value/search/previewSize） | `previewSeq` seq | 已有守卫，非缺陷 | — |
| `ExportDialog.tsx:55` | 否（仅 `previewSeq.current+=1` + setPreview(null)） | handlePreview 内 `previewSeq` | 已有守卫，非缺陷 | — |
| `DataManagement.tsx:243` loadDataList | 是（selectedFile/page/pageSize/search） | `listSeq` seq | 已有守卫，非缺陷 | — |
| `Versions.tsx:148` | 否（仅 `diffSeq.current+=1` + 清结果） | handleShowDetail/Data 内 `detailSeq`（t522 修） | 已有守卫，非缺陷 | — |
| **`Analysis.tsx:347` → `loadAnalysis` (:303)** | **是（selectedFile）** | **无** | **真缺陷，已修** | **高** |
| `Augmentation.tsx:194` checkProgress | 2 秒轮询，非依赖切换 | setInterval + cleanup clearInterval；点名 task_id 读法 | t522 已判非缺陷；本轮不复做 | — |
| `AugmentForm.tsx:54` 轮询 | 否（挂载 + polling 开关） | setInterval + cleanup；pollErrorShownRef | 非竞态 | — |
| `Dashboard.tsx:40` / `Settings.tsx:96` / `Multimodal.tsx:66` / `Security.tsx:78` / `Export.tsx:61` / `System.tsx:217/233/263/280/286/413` / `Versions.tsx:139` / `DataManagement.tsx:522` | 否（全 `[]` 挂载一次） | — | t522 note 第 14 行已判「无可证伪路径，保留不修」 | — |

重复提交维度：`Modal.confirm` 的 async onOk 由 antd ActionButton 自带 clickedRef+loading 互斥（t522 第 16 行已证非缺陷）；Multimodal 表单由 `validatePromise` 取代前一次校验（t522 第 15 行）；各页写按钮都有 loading/beginAction/busyRef 门（t497/t488/t510）。本轮未发现新的重复提交缺陷。

卸载后 setState：React 18 已移除该警告，且本轮所有 useEffect 的异步回写都做在挂载组件上、未发现卸载后 message 泄漏路径；判据为「仅告警 → 记录」，无真缺陷。

## 2. 真缺陷与 RED → GREEN 原文

**缺陷**：`Analysis.loadAnalysis`（`Analysis.tsx:303`）在切换文件时由 `useEffect([selectedFile, loadAnalysis])` 重跑 `analyzeData(selectedFile)`，但没有请求序号。快速从 a 切到 b 时，若 a 的响应晚于 b 到达，`setAnalysis(a)` 覆盖 b 的结果 —— 用户看到上一份数据集的分析读数（「总数据量」等统计卡）。t522 修的是 Versions 详情/数据两按钮同键冲突，未覆盖此路径；既有 `Analysis.staleResult.test.tsx`（T148）只测「切文件清空动作结果」，不测异步乱序。

RED（新增 `Analysis.loadRace.test.tsx`，可控 deferred promise 让 a 挂起、b 先落地，再 resolve a）：

```
FAIL  src/pages/Analysis.loadRace.test.tsx > Analysis 切文件异步竞态（t616）
      > 旧文件的迟到分析响应不许覆盖新文件的结果
AssertionError: expected '111' to be '222' // Object.is equality
Expected: "222"
Received: "111"
 ❯ src/pages/Analysis.loadRace.test.tsx:136:26
```

修法（最小，沿用 t522 请求序号模式）：`analysisSeq = useRef(0)`；`loadAnalysis` 进入时 `const seq = ++analysisSeq.current`，`await analyzeData` 之后只在 `seq === analysisSeq.current` 时才 `setAnalysis`；catch/finally 同样只由最新一次写错误态与 loading。

GREEN：`npx vitest run src/pages/Analysis.loadRace.test.tsx src/pages/Analysis.staleResult.test.tsx` → **2 passed**（新用例绿，既有 T148 用例无回归）。

## 3. 注入反证（还原 SHA 一致）

把 `Analysis.tsx` 中 `getVersion` 之后的 `if (seq !== analysisSeq.current) return` 删掉 ⇒ 同一条用例精确变红（同样的 `AssertionError: expected '111' to be '222'`）。还原后 SHA256 前后一致：

`BCCAC903EF810B31F81C9DC86E7FA1BC30F1AAA63665318EC4799FB3E9EF3AB0`

## 4. 门禁

| 命令（`cd augmentor/web`） | 结果 |
| --- | --- |
| `pnpm typecheck` | EXIT=0 |
| `pnpm lint` | EXIT=0 |
| `pnpm format:check` | EXIT=0 |
| `pnpm test`（全量） | EXIT=0：**55 files / 574 passed** |
| `pnpm build:check` | EXIT=0（dist-check 体检通过：入口 43.5 kB ≤ 50、11 页 chunk 齐全且均 ≤ 100 kB、首屏无 echarts、vendor 未超基线） |

stderr 的 `Not implemented: Window's getComputedStyle() with pseudo-elements` 与 antd `rowKey index deprecated` 为既有测试环境噪声，非本轮引入。

## 5. 变更文件

- 修改：`augmentor/web/src/pages/Analysis.tsx`（加 `analysisSeq` 请求序号守卫）。
- 新增：`augmentor/web/src/pages/Analysis.loadRace.test.tsx`（竞态闭环测试）。
- 新增本 note。
- 未碰 `.local.keys`，未 git add/commit/push。
