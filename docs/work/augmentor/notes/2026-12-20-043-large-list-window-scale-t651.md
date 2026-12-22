# 2026-12-20 大列表渲染窗口的大规模验证（t651）

## 任务与判据

t651 要求：给 DataManagement 主表加大渲染窗口或分页，mock 10 万行（或可复现的 2 万行）断言「一次渲染 DOM 行数 ≤ 窗口上限」并验证首屏可用；旧代码必须红；至少 1 条注入反证并还原 SHA。门禁 typecheck / lint / format:check / 全量 test。

## 只读取证：任务前提已过时（关键发现）

先只读核对当前树，发现 t651 的背景描述「完全信任 items 条数、无渲染窗口、尚未修复」**与现状不符**——修复已在提交 `33cf34b1b t627 web 大列表渲染窗口上限（DataManagement 200 行窗口 + 测试）` 落地，工作区对这两个文件干净：

| 位置 | 现状 | 判定 |
| --- | --- | --- |
| `augmentor/web/src/pages/DataManagement.tsx:146` | `const LIST_RENDER_WINDOW = 200` | t627 已加窗口上限 |
| `augmentor/web/src/pages/DataManagement.tsx:829` | `dataSource={data.slice(0, LIST_RENDER_WINDOW)}` | t627 已做截断 |
| `augmentor/web/src/pages/DataManagement.tsx:231-259` | `loadData(selectedFile, page, pageSize, search)` + `listSeq` 请求序号 | 服务端分页已接（page/pageSize/search），有竞态守卫 |
| `augmentor/web/src/pages/DataManagement.tsx:840-851` | 外部 `<Pagination>`（showSizeChanger/QuickJumper） | 分页交互完整 |
| `augmentor/api/routes/data.py:192-243` | `page_size` clamp 1000，`items[start:end]` + `indices[start:end]` + `total` | 后端分页真实存在 |
| `augmentor/web/src/T627.largeListWindow.test.tsx` | mock 800 行，断言渲染 ≤ 200 | 已有窗口测试，但规模小、无首屏可用断言 |

结论：核心 OOM 缺陷在 t627 已修，且 t651 指定的两条方案（分页 / 渲染窗口）**都已具备**。不改已充分的产品代码，避免重复造轮子；本次只补 t651 验收里 T627 尚未覆盖的「大规模 + 首屏可用」这一真实增量。

## 增量：大规模可证伪测试（新文件）

新增 `augmentor/web/src/T651.largeListWindowScale.test.tsx`：mock `loadData` 返回 2 万行（10 万行在无窗口时会让 vitest worker OOM、无法作为稳定用例，用可复现的 2 万行），断言：

1. 一次渲染的 `.ant-table-tbody tr.ant-table-row` 行数 **等于窗口上限 200**，远小于数据源的 2 万行；
2. **首屏可用**：第一行文本「规模问题 0」可见；
3. **total 如实回显**：分页器显示「共 20000 条」（证明窗口截断只影响 DOM，不影响分页口径）。

有窗口时该用例 ~2s 通过，无 OOM。

## RED→GREEN 原文

注入反证（临时把 `dataSource={data.slice(0, LIST_RENDER_WINDOW)}` 改回 `dataSource={data}`）后，同一用例精确变红——2 万行一次渲染直接打爆堆：

```
FATAL ERROR: Reached heap limit Allocation failed - JavaScript heap out of memory
Error: Worker exited unexpectedly with exit code 134 during started state while running test file D:/WORKSPACE/fakeToys/augmentor/web/src/T651.largeListWindowScale.test.tsx
 Test Files   (1)      Tests   (1)      Errors  1 error
EXIT=1
```

还原 `data.slice(0, LIST_RENDER_WINDOW)` 后：`T651.largeListWindowScale.test.tsx` + `T627.largeListWindow.test.tsx` 均绿（2 passed），EXIT=0。

字节级还原 SHA256 前后一致：
- 修改前 `953B1E1179361A42CC164A13924A946ED93D0AB695382A0412CB86AAA3270D4B`
- 还原后 `953B1E1179361A42CC164A13924A946ED93D0AB695382A0412CB86AAA3270D4B`（MATCH=True）

## 门禁

| 命令 | 结果 |
| --- | --- |
| `pnpm exec vitest run src/T651.largeListWindowScale.test.tsx`（有窗口） | 1 passed，EXIT=0 |
| 注入反证（无窗口） | worker OOM exit 134，EXIT=1（预期红，原文见上） |
| `pnpm exec vitest run src/T651.largeListWindowScale.test.tsx src/T627.largeListWindow.test.tsx`（还原后） | 2 passed，EXIT=0 |
| `pnpm typecheck` | EXIT=0 |
| `pnpm lint` | EXIT=0 |
| `pnpm format:check` | EXIT=0 |
| `pnpm test`（全量） | 59 files / 582 tests passed，EXIT=0 |

## 改动文件

- 新增 `augmentor/web/src/T651.largeListWindowScale.test.tsx`（本任务唯一代码改动）。
- 新增 `docs/work/augmentor/notes/2026-12-20-043-large-list-window-scale-t651.md`（本文件）。

`DataManagement.tsx` 仅作为注入反证临时改动，已字节级还原，未留在最终 diff。未 git add/commit/push，未碰 .local.keys。

## 给 captain 的结论

t651 的核心缺陷（无渲染窗口导致大列表 OOM）确系已在 t627 修复并落地，任务背景的「尚未修复」是过时信息。本次按验收补了大规模（2 万行）+ 首屏可用的可证伪测试，注入反证精确复现 OOM，SHA 还原一致，全部门禁绿。若 captain 的本意是「用 antd Table virtual 替换 slice 窗口」，那是另一项产品口径变更（会改变 rowKey/编辑下标对齐语义），需单独拍板，本任务未越界做该变更。
