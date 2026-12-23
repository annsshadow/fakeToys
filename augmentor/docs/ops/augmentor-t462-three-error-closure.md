# t462 台账：Versions 错误面、ExportDialog 旧预览、Augmentation 断点刷新

## 1. 改动

- `augmentor/web/src/pages/Versions.tsx`：
  - 新增 `listError`（string|null）与 `listLastOkAt`（最后一次成功取数时间戳）state。
  - `loadVersions` 成功时 `setListError(null)` 并更新 `listLastOkAt`；失败时把
    `apiErrorDetail` 结果写入 `listError`（不再只发转瞬 toast），保留旧表。
  - 表格下方渲染 `ResultError`（标题「加载版本列表失败」、detail、`onRetry={loadVersions}`、
    `staleAt={listLastOkAt}`）：首载失败显示持久错误面与重试，刷新失败时旧表带「显示的是上次读数」标签。
- `augmentor/web/src/pages/Versions.test.tsx`：新增「Versions 列表加载失败（t462）」两支用例：
  首载失败显示持久错误面与 detail、重试成功后消失；刷新失败时旧表保留并带旧读数标记、重试成功清除。
- `augmentor/web/src/components/ExportDialog.tsx`：
  - 新增 `previewError` state；换文件或开关弹窗的既有清场 effect 一并清掉它。
  - `handlePreview` 开始时清 `previewError`；成功时清 `previewError`；失败时在
    `seq === previewSeq.current` 守卫下 `setPreview(null)` + `setPreviewError(detail)`，
    不再只 toast。表单下方渲染 `ResultError`（标题「预览失败」、detail、`onRetry={handlePreview}`）。
- `augmentor/web/src/components/ExportDialog.flow.test.tsx`：新增「ExportDialog 预览失败清旧表（t462）」
  用例：A 格式预览成功后改选 B 且预览 reject，旧表与条数标签消失、持久错误面与 detail 出现，
  重试/改格式后走同一 `handlePreview`。
- `augmentor/web/src/pages/Augmentation.tsx`：
  - 启动成功分支在 `setPolling(true)` 之后补 `void loadCheckpoints()`，
    让启动后新建的断点立刻出现在断点列表；失败由 `loadCheckpoints` 自己的错误面接住。
- `augmentor/web/src/pages/Augmentation.test.tsx`：在「轮询的停表与重启（L277）」中新增
  「启动成功后刷新断点列表（t462）」用例，断言 `getCheckpoints` 第二次调用。

## 2. 依据

- t456 只读盘点三候选（HEAD 660300496）：
  ① Versions 列表加载失败仅 `message.error`、旧表无「旧读数」标记、无刷新入口；
  ② ExportDialog 预览失败仅 toast，换格式后旧预览转换表冒充新格式结果（既有清场 effect 只看 inputFile/open）；
  ③ Augmentation 启动成功后只 `setPolling(true)`，断点列表停在启动前读数。
- 同仓既有机制：`augmentor/web/src/components/ResultError.tsx` 的 `staleAt` 与 `onRetry`
  正是为「保留旧读数 + 持续错误面 + 可恢复」设计（t241/t414/t415/t425/t426 同款口径）。
- 请求序号守卫（`listSeq`、`previewSeq`）沿用既有防乱序约定，迟到响应不会覆盖新状态。

## 3. 验证

- 逐条 RED→GREEN：
  - ① Versions：新用例先跑 RED → 2 failed（「加载版本列表失败」未出现、旧读数标记未出现）；
    实现后 `npx vitest run src/pages/Versions.test.tsx` → 25 passed（23 既有 + 2 新增）。
  - ② ExportDialog：新用例先跑 RED → 1 failed（「预览失败」持久面未出现）；
    实现后 `npx vitest run src/components/ExportDialog.flow.test.tsx src/components/ExportDialog.test.tsx src/pages/Augmentation.test.tsx` → 35 passed（3 文件）。
  - ③ Augmentation：临时移除 `void loadCheckpoints()` 跑新用例 RED → 1 failed
    （`getCheckpoints` 仅挂载 1 次）；还原实现后 27 passed（26 既有 + 1 新增）。
- 静态检查：`npx tsc --noEmit` EXIT 0；
  `npx eslint src/pages/Versions.tsx src/pages/Versions.test.tsx src/components/ExportDialog.tsx src/components/ExportDialog.flow.test.tsx src/pages/Augmentation.tsx src/pages/Augmentation.test.tsx` EXIT 0。
- 构建：`npm run build:check` EXIT 0（11 个页面 chunk 齐全、入口 47.4 kB ≤ 50、体检通过）。
- 全量前端：`npx vitest run` → 721 passed / 1 failed（Dashboard 统计卡「模型服务 503」偶发，
  与本次 6 文件无关；单独重跑 `npx vitest run src/pages/Dashboard.test.tsx` → 17 passed）。
- 真实浏览器验收（8000 端口真实构建产物，注入一次性 fetch/XHR 故障模拟后端故障，非 Mock 组件）：
  - 版本管理：模拟 `/api/versions` 失败 → 页面出现「加载版本列表失败」+「重试」按钮、表格为空无旧读数；
    关闭故障并点「重试」→ 错误消失、10 行真实版本恢复。
  - 导出中心：打开导出弹窗，JSONL 格式预览出 3 行表；切 Alpaca 并模拟 `/api/export/preview` 失败
    → 旧表与「共 3 条」消失，出现「预览失败」持久错误面与「重试」；关闭故障点「重试」→
    Alpaca 的 3 行预览表恢复正常。
  - 数据增强页：断点列表正常加载，无「加载断点列表失败」。

## 4. 结果

- 按组提交：提交 A（① Versions 源码 + 用例）、提交 B（② ExportDialog 源码 + 用例）、
  提交 C（③ Augmentation 源码 + 用例）、提交 D（本台账）。精确路径 git add，未触碰其它目录。
- 仅 augmentor/ 内改动；共享工作树中其它项目与队友改动未触碰、未暂存。

## 5. 遗留风险

- Versions 列表错误面只在本次 `loadVersions` 失败期间显示；其它写操作（创建/回滚/删除）成功后的刷新失败
  同样走这条路径，但写操作自身的错误提示仍沿用既有 toast 口径。
- ExportDialog 预览失败时只清预览、不阻止「导出」按钮：用户仍可用当前格式直接导出
  （预览失败不等于导出失败；后端会在导出时给出明确错误）。
- Augmentation 启动成功后额外拉一次断点列表；若该请求失败，原有断点列表错误面会显示并允许重试，
  不影响已启动的增强任务与进度轮询。
