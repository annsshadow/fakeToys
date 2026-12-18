# augmentor web 端逐页交互闭环审计（T401）

- 日期：2026-12-18
- 任务：t401（只改 `augmentor/web/`；本文件是任务要求的 note，编号顺延 006）
- 方法：枚举路由与页面 → 读页面 handler → 机械扫描交互形状 → 对可疑点读源码/测试 → 只修实证缺陷。
- 取证工具都在仓外临时目录，未入仓。

## 1. 页面矩阵（路由表 `augmentor/web/src/App.tsx:147-159`）

| # | 路由 | 页面 | 取数 / 动作入口（代表行） | 反馈面（代表行） |
|---|---|---|---|---|
| 1 | `/dashboard` | `Dashboard.tsx` | `healthCheck/getConfig/getModels/getVersions`（:40-51） | 逐请求 catch + message.error（:37,43,46,49）；回滚经 `onRollback={loadVersions}`（:113） |
| 2 | `/` | `DataManagement.tsx` | 列表/载入/更新/删除/上传/导出/转换/采样/聚合/RAG/翻译（:190-609 各 handler） | 每支 try/catch + message.error；行键用盘上下标 WeakMap（:321-325）；删除 Popconfirm（:648-667） |
| 3 | `/augment` | `Augmentation.tsx` | 文件列表、启动增强、进度轮询、报告、断点删除（:61-212） | 进度刷新失败有注释说明（:156）；断点删除 Modal.confirm（:69） |
| 4 | `/quality` | `Quality.tsx` | 质量报告/基准/清洗/标注/离群/画像/健康闸 | 逐动作 loading + message.error；健康闸专用测试 `Quality.healthgate.test.tsx` |
| 5 | `/security` | `Security.tsx` | PII 模式/脱敏、泄漏检测、审计（:158, :292） | 结果带旧响应防护（`Security.staleResult.test.tsx`） |
| 6 | `/export` | `Export.tsx` | 格式/文件列表（:57-64）、预览（:66-79）、批量导出（:93-109） | 本页本轮发现并修了两处（§3.1、§3.2） |
| 7 | `/analysis` | `Analysis.tsx` | 分析/统计/清洗/基准/图表/语言画像/批量评估/检索/语义检索/字段统计/特征/对比/影响 | 每动作独立 loading + 错误提示；旧结果防护 `Analysis.staleResult.test.tsx` |
| 8 | `/multimodal` | `Multimodal.tsx` | 格式、处理、扫描 | 失败有提示；扫描记录表为展示面 |
| 9 | `/versions` | `Versions.tsx` | 列表（:119-148）、建版/回滚/删除（:159-204）、对比（:206-222）、详情/数据/历史（:226+） | 每支 catch + message.error；写后 `loadVersions()`；对比有请求序号（:212） |
| 10 | `/settings` | `Settings.tsx` | 读配置（:118）、保存（:149）、校验、模型列表 | 读取失败 toast（:133）；保存有 `saving` 防重入（:84,146-152） |
| 11 | `/system` | `System.tsx` | 综合状态、向量库、备份 CRUD/恢复/校验/清理、依赖诊断、血缘、监控、自测、迁移、流式、清缓存 | 逐面独立 loading/error；六份测试（System/backup/lineage/ops…） |

组件面（`augmentor/web/src/components/`）：`AugmentForm`（提交成功提示 :84）、`DataList`（预览竞态测试）、`ExportDialog`（失败提示测试）、`QualityChart`（纯展示）、`VersionTimeline`（回滚 Popconfirm + loading :38-48）。

## 2. 逐维核对（机械 + 人工）

| 维度 | 做法 | 结果 |
|---|---|---|
| 后端路由是否存在（404 路由） | 从 `services/api.ts` 提取 82 个 `api.<verb>('path')`，与 `augmentor/api/routes/*.py` 的 82 条 `@router` 操作按方法+路径（参数归一为 `:p`）对撞 | **0 缺失**。唯一对不上的是 `/health`，它定义在 `api/main.py` 而不是 routes 文件里（非缺陷） |
| 死按钮 / 空 handler | 扫 `onClick={() => {}}`、`TODO/FIXME` | 0 |
| 失败无提示 | 扫每处 `catch` 后 6 行内是否有 message/setError/throw | 0 处静默 |
| 无防重入 | 找出 async handler 绑到 Button 但缺 `loading`/`disabled` | 0 |
| 破坏性操作无确认 | danger Button 的 onClick handler 内含写调用且 handler 内无 confirm/Modal.confirm | 0（其余由 Popconfirm 包裹） |
| 写后不刷新 | 函数体内有写调用但无 load/refresh/reload/refetch/invalidate | 2 处，均为误报：`System.handleRestore`（恢复不改变备份列表）与 `VersionTimeline.handleRollback`（刷新由父组件 `onRollback` 回调做） |
| 表单提交接线 | `<Form onFinish=…>` 附近是否有 `htmlType="submit"` 或同函数 onClick | 0 缺失 |

页面级行覆盖（临时把 coverage 扩到 `src/pages`）：无覆盖的 handler 集中在 Export（本任务修的两处即其中最高价值项）、Quality/Settings/Versions 的展示支。其余页面的写操作 handler 均有测试或已被上面的机械判据覆盖。

## 3. 已修缺陷（3 组，全部有可证伪测试）

### 3.1 Export 预览竞态：换数据集后旧预览仍会画回来

- 机制：`handlePreview` 在请求返回后无条件 `setPreview(result)`；用户在 flight 中换文件只清了当前值，没有作废旧请求 ⇒ 旧文件的结果挂在新选择下。
- RED（旧实现，RTL 渲染级）：
  `tests 2 failed`，原文 `AssertionError: expected <span …(1)></span> to be null`
  （`src/pages/Export.test.tsx` 的「预览在飞时换数据集：旧响应不得覆盖新选择的预览」）。
- 修法：`previewSeq` 请求序号 + 换文件/换格式时 `invalidatePreview()`（序号 +1），响应只在序号仍是最新时落地。
- GREEN：同文件 6 passed，`Export.stalePreview.test.tsx` 2 passed。

### 3.2 Export 两只动作共用一只 loading

- 机制：预览与批量导出都绑同一个 `loading`。预览在飞时批量导出按钮也跟着转圈；任一只先返回就把另一只的 loading 清掉 ⇒ 按钮提前可点，可重复提交。
- RED：原文 `AssertionError: expected <span …(2)>…(1)</span> to be null`
  （「预览在飞时，批量导出按钮不跟着转圈（两只动作各有各的忙态）」）。
- 修法：忙态收成 `busy: 'preview' | 'batch' | null`，两只按钮各绑各的 loading，并在另一只忙时禁用；两个 handler 都加 `if (busy) return` 的入口守卫。
- GREEN：同上。

### 3.3 zod 契约与后端 response_model 漂移（3 处）

- 机制：`main-schemas.conformance.test.ts` 从后端源码实测模型/字段/行号，前端名册没跟上：
  1. `StatusResponse` 新增 `response_cache`（t339）后字段总数 430 → 434；
  2. `ClearResponseCacheResponse`（t344）有 schema 却不在名册 ⇒「新端点漏接线」判据当场红；
  3. `full-schemas.ts` 的 `文件:行号` 注释漂移：`StatusResponse 23 → 37`、`HealthResponse 42 → 60`、
     `ExportFormatsResponse 48 → 56`，以及 `ExportResponse/BatchExportResponse/PreviewResponse`
     的 27/33/39 → 35/41/47。
- RED（旧实现）：`AssertionError: expected 431 to be 430`（后连带 434）、
  `AssertionError: HealthResponse 注释行号与现量不符: expected 60 to be 42`、
  `AssertionError: expected [ 'ClearResponseCacheResponse' ] to deeply equal []`。
- GREEN：`npx vitest run src/schemas/main-schemas.conformance.test.ts` → 105 passed。

## 4. 门禁与退出码

```
cd augmentor/web && npm test
  Test Files  43 passed (43)
  Tests  528 passed (528)
  EXIT=0

cd augmentor/web && npm run typecheck   → EXIT=0
cd augmentor/web && npm run lint        → EXIT=0
cd augmentor/web && npm run format:check → EXIT=0
  （途中发现 Settings.tsx 一处长注释未格式化；纯注释换行，prettier 修复后 Settings 两文件 27 passed）

cd augmentor && python -m pytest tests/unit -q -o addopts="" -k "export or batch or bounds"
  502 passed, 1 skipped, 8823 deselected
  EXIT=0

node scripts/check-docs-integrity.mjs → 失效 0，EXIT=0
```

## 5. 未修 / 不判缺陷（如实记）

- Export 预览失败时保留上一次成功的结果：与 System 依赖面「刷新失败留着上一次读数」同一取舍，未判缺陷。
- `Export.tsx:169`、`Security.tsx:246`、`Versions.tsx:572` 等展示型表格用下标 rowKey：行内无状态、也无稳定业务键，未判缺陷。
- 页面级 auth/后端行为不在本任务面；本轮没有改任何后端文件。
