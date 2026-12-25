# t466 DataManagement 主表切换文件失败旧行残留修复台账

## 改动
- `augmentor/web/src/pages/DataManagement.tsx`：主分页表读取失败时清空 `data`/`rowIndices`/`total` 并置 `listLoaded=false`，保留 `total` 直到失败发生以免分页控件在成功切换时闪断；以 `apiErrorDetail(err, '加载数据失败')` 在表格后渲染持久 `ResultError`（标题、后端 detail、重试按钮），失败时不再只发瞬时 toast；文件列表重取导致当前文件被清空时同步清除错误态。
- `augmentor/web/src/pages/DataManagement.loadError.test.tsx`：新增 RED→GREEN 用例，覆盖 a.json 成功 → 切 b.jsonl 且读取失败 → 旧行与旧总数清零、持久错误面与后端 detail 出现 → 点错误面「重试」恢复新文件行与总数、错误消失。

## 问题依据
- 切文件失败时主表只弹 `message.error`，`data`/`rowIndices`/`total` 仍保留上一份文件的行和总数，用户看到的是「成功」旧表且无持久错误与重试入口（t453-2）。
- 同页 `ResultError` 已用于其它读口的持久错误与重试，按既有口径对齐；`checkedResponse` 已把后端 `detail` 汇入 `apiErrorDetail`，不再吞异常。

## 参考依据
- `augmentor/web/src/components/ResultError.tsx`、`augmentor/web/src/services/api.ts`（`loadData`/`apiErrorDetail`）、`augmentor/web/src/components/ExportDialog.tsx`（持久错误面既有实践）。

## 验证
- RED→GREEN：新增用例 RED `1 failed`（找不到「加载数据失败」）→ GREEN `1 passed`。
- 定向：`npx vitest run src/pages/DataManagement` → 16 文件 73 passed；`npx tsc --noEmit` EXIT 0；`npx eslint src/pages/DataManagement.tsx src/pages/DataManagement.loadError.test.tsx --max-warnings 0` EXIT 0；`npm run build:check` EXIT 0（47.3 kB ≤ 50、11 页 chunk 齐全、体检通过）。
- 真实浏览器：空间 aug-t466，`http://127.0.0.1:8000/` 真实构建产物。初次选中 aug_probe.json 显示 3 行；注入 `/api/data/load/demo_data.json` 500 + detail「demo_data.json 读取失败」后切到 demo_data.json → 旧行消失、总数归 0、持久「加载数据失败」+ detail +「重 试」按钮；解除故障后点「重 试」→ 错误消失、恢复 5 行「什么是人工智能？」等 demo_data 内容。

## 实际结果
- 问题已复现并修复；切文件读取失败不再残留旧数据，错误与重试闭环可用；定向测试与真实浏览器流程均通过。

## 遗留风险
- 读取失败期间 `listLoaded=false` 且 `total=0`，依赖 `listLoaded` 的写操作会要求先重试，属有意的保守口径；同页下方高风险长文案按既有分工未改动，不在本次范围。
