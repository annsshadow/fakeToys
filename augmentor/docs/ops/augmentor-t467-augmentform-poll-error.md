# t467 AugmentForm 进度轮询失败过期标记与即时重试台账

## 改动
- `augmentor/web/src/components/AugmentForm.tsx`：引入 `useCallback` 与 `ResultError`；新增 `pollError`/`progressAt` 状态；把原内联轮询体抽成 `pollProgress`，成功时清 `pollError`、记 `progressAt(Date.now())` 并重清去重窗口，失败时用 `apiErrorDetail(err, '获取增强进度失败')` 写持久错误态并保留去重 toast；在原进度 Alert 前渲染 `<ResultError title="进度轮询失败" detail={pollError} onRetry={() => { void pollProgress() }} staleAt={progressAt} />`。
- `augmentor/web/src/components/AugmentForm.test.tsx`：新增 describe「AugmentForm 轮询失败过期标记与重试（t467）」，覆盖 RUNNING 50% → 连续两次 500 detail「进度服务炸了」→ 只提示一次 toast、保留「当前进度 50.0%」、出现过期标记「显示的是上次读数」与持久错误面 → 点「重试」恢复终态、错误与过期标记消失。

## 问题依据
- 原 `AugmentForm.tsx:56-80` 的进度轮询 catch 只有 `pollErrorShownRef` 去重 toast，无持久错误态、无过期标记、无重试入口；进度面板继续展示「当前进度 X%」或「上次任务已完成」，用户会把失败后的旧读数误认为仍在进行中。
- 同功能页 `augmentor/web/src/pages/Augmentation.tsx:60-64/143-153/182-191/319-328`（t426/t589）已用 `pollError + progressAt + ResultError` 解决同一段轮询的故障可见性，本组件漏改。

## 参考依据
- `augmentor/web/src/pages/Augmentation.tsx`、`augmentor/web/src/components/ResultError.tsx`、`augmentor/web/src/services/api.ts`（`getProgress`/`apiErrorDetail`）、既有测试 `augmentor/web/src/pages/T589.progressError.test.tsx`。

## 验证
- RED→GREEN：新增用例 RED `1 failed`（旧实现无错误面/过期标记）→ GREEN `1 passed`。
- 定向：`npx vitest run src/components/AugmentForm.test.tsx src/components/AugmentForm.fileOptions.test.tsx` → 2 文件 10 passed；`npx tsc --noEmit` EXIT 0；`npx eslint src/components/AugmentForm.tsx src/components/AugmentForm.test.tsx --max-warnings 0` EXIT 0；`npm run build:check` EXIT 0（入口 47.3 kB ≤ 50、11 页 chunk 齐全、体检通过）。
- 真实浏览器：空间 aug-t467，`http://127.0.0.1:5173/dashboard` Vite 开发服务 + 本地 8000 后端；选中 demo_data.json、填输出文件名并点「启动增强任务」，通过 XHR 故障注入使首拍返回 running 50.0%、随后返回 500 detail「进度服务炸了」→ 仪表盘快速增强卡片出现「进度轮询失败」「显示的是上次读数（23:40:17）」「进度服务炸了」「重 试」，且保留「当前进度 50.0% / 已处理 5 / 10 条」；解除故障后点错误面「重 试」→ 错误面、过期标记与旧进度全部消失。另测连续失败后下一次成功拍也会自动清除错误面。全程未写真实增强产物。

## 实际结果
- 问题已复现并修复；轮询失败不再静默伪装为进行中，过期标记、后端 detail 与即时重试闭环在单测和真实浏览器均通过。

## 遗留风险
- toast 去重仅依赖 `pollErrorShownRef`，与 `Augmentation.tsx` 同口径；成功一拍后重新允许提示。故障注入只覆盖 `/api/augment/progress` 的 500 响应，未覆盖网络断连（同样走 catch 并显示 `apiErrorDetail` 回退文案）。
