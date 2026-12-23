# t241 台账：前端取数结果信封与三态统一（B 模式 3 页 / A 模式 2 面 / Dashboard 四源隔离）

任务：t241（attempt `56454f7c-f3a3-4d38-9ac4-4b64c7ac24bc`）。依据：t240 细化计划（D1→Q1→A1→M1→S1/S2）、
t228 提案扫描，以及 captain 定下的两种模式口径：**B 模式**＝动作结果与输入绑定，失败清空旧结果并给错误面＋重试；
**A 模式**＝只读汇总，失败保留旧读数但必须标「显示的是上次读数（时刻）」并可重试。

> 说明：本台账只写符号名/文件名，不写「文件:行号」形式（行号随重构漂移，a184 会把文档里的行号引用当真代码落点来判）。

## 1. 共享层（本次新增 2 只产品文件）

| 文件 | 作用 |
| --- | --- |
| `web/src/hooks/useAsyncResource.ts` | 单源取数的三态权威：`useAsyncResource(loader, { autoLoad, onError })` 返回 `{ data, loading, error, lastOkAt, stale, run }`；序号守卫并发 `run`；失败保留旧 `data` 并置 `error`，`stale = error && data != null`；`lastOkAt` 只在成功时推进。关键符号：`AsyncResource`、`run` |
| `web/src/components/ResultError.tsx` | 错误面：`Alert type="error"`（`title` 必填、`detail`、可选 `onRetry` 渲染「重试」、`staleAt` 渲染「显示的是上次读数（时刻）」Tag、`extra`）；时刻用 `formatReadingTime`（`zh-CN`、24 小时制） |

守卫（新增）：`web/src/hooks/useAsyncResource.test.tsx`（4 支：romise 解析映射、失败保留旧值置 stale、
并发序号守卫、autoLoad 开关）；`web/src/components/ResultError.test.tsx`（3 支：标题+详情、重试回调、
stale 时刻标记）。

## 2. 六处接线

| 面 | 模式 | 接线点 | 保留的既有行为 |
| --- | --- | --- | --- |
| `Dashboard.tsx`（D1） | A | 四源（服务状态/配置/可用模型/版本快照）各自 `useAsyncResource`；卡片 `loading={loading && !data}`；失败面 `ResultError` + 重试；旧读数据继续渲染并带 stale 标记 | 快速增强表单、时间线回滚、模型列表全量行为零改 |
| `Quality.tsx`（Q1） | B | `actionErrors` 按动作记账 + `retryRef` 存重试闭包；失败时 `clearByAction[action]()` 清该动作结果并显示 `ResultError`；换数据集清错误面 | 10 个动作 handler 的既有成功路径与必填闸零改 |
| `Analysis.tsx`（A1） | B | 同款 `actionErrors`/`retryRef`/`clearActionError`，覆盖 11 个动作；换文件清错误面 | `handleFileChange` 的 stats 清零、可视化的图表清理等既有口径零改 |
| `Multimodal.tsx`（M1） | B | `processError`/`scanError` 两个错误面；失败清 `singleResult`/`scanResult`；重试走 `form.submit()` / `scanForm.submit()` | 上传与表单字段零改 |
| `System.tsx` 向量库（S1） | A | `vectorError`/`vectorLastOkAt`；`ResultError` 标题「向量库状态刷新失败」/「未取到」；重试 `refreshVector` | 首载独立取数、失败只降级本面 |
| `System.tsx` 备份列表（S2） | A | `backupsError`/`backupsLastOkAt`；重试 `refreshBackups` | 校验行清空、逐行动作忙态记账零改 |

两颗刷新按钮补 `aria-label`（「刷新向量库状态」「刷新备份列表」），既便于读屏也钉住测试选择器。

## 3. 每批 RED → GREEN 证据

先改后测（RED 用 `git show HEAD:<file>` 换回旧实现跑新用例，再还原），逐批：

- D1：`Dashboard.test.tsx` 新增 6 支（取数中骨架、单源失败隔离、四源失败循环、真空 0、回滚后刷新失败保留旧读数）。
  RED 旧版：`1 failed`（「模型列表失败」断言，~30 s 超时）；GREEN：`Dashboard.test.tsx 16 passed`。
- Q1：`Quality.test.tsx` 新增 2 支。RED 旧版：2 failed（各 ~30 s 超时）；GREEN：Quality 13 + healthgate 13 passed。
- A1：新建 `Analysis.actionError.test.tsx` 2 支。RED 旧版：2 failed；GREEN：actionError 2 + staleResult 1 + Analysis 43 passed。
- M1：`Multimodal.test.tsx` 新增 2 支。RED 旧版：2 failed；GREEN：8 passed。
- S1/S2：`System.backup.test.tsx` 新增 2 支。RED 旧版：2 failed（找不到 aria-label 按钮）；GREEN：System.backup + System 共 49 passed。

全量 `npx vitest run`：**69 files / 678 passed**。

## 4. 真实浏览器验收（vite dev 3000 → 后端 8000，bcdp/ego）

- D1：四源正常渲染（服务状态正常、可用模型 5、版本快照 10、模型/时间线列表齐全）；配置源当场失败
  （后端进程是旧代码、响应缺 `web` 节 → 前端 schema 校验失败）→ 该卡只显示错误面与「重试」，
  其余四源不受影响（隔离即验收点）；点「重试」再次失败并保持错误面。
- S1：先正常取数，页面内拦断向量库端点后点刷新 → 「向量库状态刷新失败」+「显示的是上次读数（时刻）」
  出现，且全部旧统计（自动建库/磁盘索引/向量条数/维度）原样保留；解除拦断点「重试」→ 标记消失。
- S2：同上，备份表格 11 行在失败后原样保留，重试成功后标记消失。
- 说明：Q1/A1/M1 的错误面在浏览器里没被触发到端到端（本机后端没有可供选择的数据集/多模态素材，
  页面动作起不来）；这三批的行为由上面的换旧实现反证 + 组件级 GREEN 覆盖，此处如实记下，
  不当成浏览器验收。

## 5. 门禁读数

- web：`npx tsc --noEmit` EXIT 0；`npx eslint <改动文件>` EXIT 0；`npx vitest run` 69 files / 678 passed。
- python：本次只动 `web/` 前端，不跑全量 pytest（无后端改动）；本台账不含行号引用，a184/l79/l342 不受影响。

## 6. 提交分组与遗留

- 提交（按精确路径逐批）：`5855276e2`（D1：共享层 + Dashboard）、`80852129f`（Q1）、`9620c3b22`（A1）、
  `83694f7fd`（M1）、`921314e2c`（S1/S2）、本台账单独一批。
- 遗留：① Q1/A1/M1 的真机错误面只能等有可用数据集后再补一次浏览器走查；
  ② 本机 8000 端口上的后端进程是旧代码（响应缺 `web` 节），配置卡在浏览器里因此显示错误面，
  这是进程版本偏斜不是本次改动的回归，重启后端即恢复；
  ③ `Quality.tsx` 健康门禁的说明文字仍偏长，本轮按「保留必要业务规则」不动，如需再压缩另开任务。
