# 2026-12-20 大列表渲染窗口上限（t627）

## 任务与判据

web 大列表渲染性能审计：10 万行表格/日志虚拟化。判据——一次渲染 10 万 DOM 节点导致明显卡顿/内存膨胀 → 真缺陷；最小修复用虚拟滚动或分页已足够则不修（记录判据）。每条配测试断言渲染行数受窗口限制，至少 1 条注入反证并还原 SHA。

## 只读取证清单（先只读，不盲改）

| 位置 | 数据流 | 判定 |
| --- | --- | --- |
| `augmentor/web/src/App.tsx` 路由 | 11 页，无「日志/审核队列」页 | 任务点名的那两页不存在，实际承载数据集条目的是 DataManagement |
| `augmentor/web/src/pages/DataManagement.tsx:812-822` | 主表 `pagination={false}` + 外部 `<Pagination>`（:824-836，默认 pageSize 20，showSizeChanger），`dataSource={data}` = 当前页 | **缺陷**：完全信任后端 items 条数，无二次渲染窗口 |
| `augmentor/web/src/components/DataList.tsx:105-113` | 预览 size 3/5，有界 | 非缺陷 |
| `augmentor/web/src/pages/Export.tsx:205-213`、`ExportDialog.tsx:173-181` | 预览 size 5（`api.ts:742-753` 默认 5，后端 `preview.py:170-172` `items[:size]`） | 非缺陷 |
| `augmentor/web/src/pages/Multimodal.tsx:274-281` | pageSize=5 | 非缺陷 |
| `augmentor/web/src/pages/Versions.tsx:639-642` | pageSize=10 | 非缺陷 |
| `augmentor/api/routes/data.py:208` | `require_count("page_size", ..., maximum=1000)` | 后端 clamp 1000，故真实 API 上限 1000 行 |

正常路径靠服务端分页 + 前端 pageSize（UI 上限 100）把一次渲染压在百级。但异常路径（后端 clamp 失效 / 内部直调 / 未来 bug）下 `dataSource` 会一次渲染全部行。

## 缺陷复现（探针，已删）

临时探针 mock `loadData` 返回 10 万行渲染 DataManagement → vitest worker OOM exit 134（4GB 堆耗尽，Mark-Compact 4048→4043MB 反复 allocation failure）。800 行首次渲染约 4 秒。证明「一次渲染全部行 → 不可恢复卡死/内存膨胀」成立，任务判据命中。探针文件 `T627.probe.test.tsx` 已删除，未留仓库。

## 修复（最小，不改正常分页语义）

`augmentor/web/src/pages/DataManagement.tsx`：
- 新增 `const LIST_RENDER_WINDOW = 200`（> UI 可选上限 100，正常分页翻页不受影响）。
- 主表 `dataSource={data.slice(0, LIST_RENDER_WINDOW)}`，超出部分不进 DOM。
- 编辑/删除用的 `rowIndices` 与 `data` 平行，取同一批对象的前 200 项，下标仍对齐。

## RED → GREEN 原文

测试 `augmentor/web/src/T627.largeListWindow.test.tsx`：mock `loadData` 返回 800 行，断言主表 `.ant-table-tbody tr.ant-table-row` 行数 ≤ 200 且 < 800。

踩坑：`vi.mock` factory 被 hoist，不能引用顶层 `ROW_COUNT`（`ReferenceError: Cannot access 'ROW_COUNT' before initialization`）→ 把常量移入 `vi.hoisted()` 返回，factory 内用 `fx.ROW_COUNT`。

- RED（旧代码）：`AssertionError: expected 800 to be less than or equal to 200`（initial + 1st retry 均红，exit 1）。
- GREEN（修复后）：`✓ 后端返回 800 行时，主表渲染行数受窗口上限约束而非等于数据量 1111ms`，1 passed，exit 0。渲染 800→200 行。

## 注入反证（还原 SHA 一致）

临时把 `dataSource={data.slice(0, LIST_RENDER_WINDOW)}` 改回 `dataSource={data}` → 测试精确变红 `expected 800 to be less than or equal to 200`（exit 1）。按字节还原后 SHA256 逐字一致：

- before = after = `953B1E1179361A42CC164A13924A946ED93D0AB695382A0412CB86AAA3270D4B`（MATCH=True）。

## 门禁

- `pnpm typecheck` EXIT=0
- `pnpm lint` EXIT=0
- `pnpm format:check` EXIT=0（首次因新测试文件格式不合规 EXIT=1，`prettier --write` 后复跑通过）
- `pnpm build:check` EXIT=0（11 页 chunk 齐全、体检通过）
- `pnpm test` 全量 EXIT=0：58 files / 581 tests passed（含本任务新增 1 条）。

## 结论

确定性缺陷 1 处（DataManagement 主表无渲染窗口，异常大列表 OOM），已最小修复；其余 8 处数据流有界，非缺陷。未引入新依赖，未触碰 git / .local.keys。
