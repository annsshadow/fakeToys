# t559 — Export 流程闭环组件测试与缺陷修复（2026-12-19）

> 任务：augmentor/web Export 流程：预览/批量导出/失败恢复 组件闭环。
> 边界：只改 augmentor/web 导出相关代码 + 测试 + 本文档；不引入新依赖；不 git add/commit/push；不碰 .local.keys。

## 1. 只读取证：数据流

先只读通读 `src/pages/Export.tsx`（279 行）与 `src/components/ExportDialog.tsx`（179 行），确认两条导出路径：

- **预览**：Export 页 `handlePreview`（Export.tsx:70-89，已有 `previewSeq` 作废在飞响应）；Dialog `handlePreview`（ExportDialog.tsx:56-72，当时无序号作废）。
- **单数据集导出**：Dialog `handleExport`（ExportDialog.tsx:74-98）→ `batchExport({dataset}, outputDir, [format])`，成功 `message.success` + `onClose()`，失败 `bulkErrorDetail` 提示。
- **批量导出**：Export 页 `handleBatch`（Export.tsx:115-135）→ `batchExport(datasets, outputDir, formats)`，成功 `setBatchResult(result.results)` + 提示，失败当时只提示不清结果。
- **忙态**：Export 页 `busy` 为 `'preview' | 'batch' | null` 分离态；Dialog 用 `previewLoading` / `exportLoading` 两只分离态。
- **错误文案**：`apiErrorDetail` / `bulkErrorDetail`（services/api.ts:265-330）从 `response.data.detail` 提取服务端原因，超时单独文案。
- **结果列表**：Export.tsx:248-273 用 Listy 渲染 `batchResult`，每行是 `jsonl: out/a.jsonl` 形式的 Tag。

## 2. 闭环测试

新增两个测试文件（vitest + @testing-library/react，零新依赖）：

- `src/components/ExportDialog.flow.test.tsx`（5 用例）：成功预览、成功导出、导出失败（服务端原因可见 + 按钮恢复 + 加载期间无重复提交）、取消/关闭、缺陷 A 回归。
- `src/pages/Export.flow.test.tsx`（3 用例）：多文件 + 多格式批量成功（结果列表逐项）、批量被服务端拒绝（原因可见 + 按钮恢复）、缺陷 B 回归。

### RED 原文（旧代码）

首次运行 8 用例中 5 failed | 3 passed。剔除测试断言自身的可靠性问题后（见下），两个真实缺陷用例稳定红：

```
FAIL ExportDialog 缺陷：预览在飞时换数据集 > 旧数据集的预览响应不得回填到新数据集名下
AssertionError: expected <td …(2)></td> to be null      # 旧数据集的转换表行回填

FAIL Export 缺陷：批量失败残留上一轮结果 > 先成功后失败，失败后不得继续显示上一轮的导出结果
AssertionError: expected <span …(1)></span> to be null   # 失败后仍显示上一轮结果 Tag
```

修正测试断言可靠性后重跑， RED 收敛为干净的 **2 failed | 6 passed**（6 个闭环用例全绿，仅两个真实缺陷红）：

```
Test Files  2 failed (2)    Tests  2 failed | 6 passed (8)
```

### GREEN

修复后重跑：**Test Files 2 passed (2) / Tests 8 passed (8)**。

## 3. 确定性缺陷与最小修复

### 缺陷 A（S）— Dialog 预览在飞换数据集，旧响应回填

- **根因**：`ExportDialog.handlePreview` 直接 `setPreview(result)`，换 `inputFile` 时 `useEffect` 只 `setPreview(null)`，但已在飞的旧请求返回后会把旧数据集的转换表回填到新数据集名下。
- **证据**：ExportDialog.tsx:56-72（旧）；Export 页 export.tsx:79-88 已有 `previewSeq` 同族修复，Dialog 漏修。
- **修复**（ExportDialog.tsx）：引入 `useRef` + `previewSeq`；`useEffect([inputFile, open])` 里 `previewSeq.current += 1` 作废在飞请求；`handlePreview` 用 `const seq = ++previewSeq.current`，`setPreview` / `message.error` / `setPreviewLoading(false)` 全部加 `seq === previewSeq.current` 门。

### 缺陷 B（S）— 批量失败残留上一轮结果

- **根因**：Export.tsx `handleBatch` 的 `catch` 只 `message.error`，不清 `batchResult`；先成功后失败时，失败后仍显示上一轮「导出结果」列表，看起来像本次也成功了（与 stale preview 同族）。
- **证据**：Export.tsx:130-131（旧）。
- **修复**（Export.tsx:130-134）：`catch` 里 `message.error` 之前加 `setBatchResult(null)`。

## 4. 注入反证

把缺陷 A 的修复临时回退（`if (seq === previewSeq.current) setPreview(result)` → `setPreview(result)`），重跑 ExportDialog.flow.test.tsx：

- 结果：**1 failed | 4 passed**，仅「旧数据集的预览响应不得回填」用例精确变红（`AssertionError: expected <td …(2)></td> to be null`），其余 4 个闭环用例仍绿——证明该测试非永真断言，确实钉住缺陷 A。
- 随后字节级还原。SHA256 校验（注入后回退态 → 还原态）：`5DC4A6CF75A65C5ED281CFDF90241268008A53BE5B37F3F95202A7CBAF992D51` 前后一致（`SHA MATCH: restored byte-identical`）。

## 5. 测试断言可靠性修正（非产品缺陷）

首次 RED 中另有三类失败是测试自身问题，已修正、不掩盖产品行为：

1. antd Button 加载退出动画会短暂留下 `ant-btn-loading-icon-motion-leave` 节点，断言 `querySelector('.ant-btn-loading-icon') === null` 不可靠；改用项目惯例 `expect(btn).not.toBeDisabled()`。
2. 结果列表 Tag 文本是 `jsonl: out/a.jsonl`，裸 `a.json` 会多重命中 Select 标签 / 下拉选项 / Tag；改用唯一路径文本定位。
3. `vi.clearAllMocks()` 只清调用记录不清实现，上例 `mockReturnValue` 泄漏到本例；`afterEach` 增加 `spies.batchExport.mockReset()` / `spies.previewExport.mockReset()`（保留 `getExportFormats`/`getDataFiles` 在 vi.mock 工厂里的默认值，不 reset 它们）。

## 6. 门禁

| 项 | 命令 | 结果 |
| --- | --- | --- |
| typecheck | `pnpm run typecheck` | EXIT=0 |
| lint | `pnpm run lint` | EXIT=0 |
| format:check | `pnpm run format:check` | EXIT=0 |
| test（定向） | `pnpm exec vitest run src/components/ExportDialog.flow.test.tsx src/pages/Export.flow.test.tsx` | 8 passed，EXIT=0 |
| test（全量） | `pnpm test` | **50 files / 563 tests 全 passed，EXIT=0** |
| build:check | `pnpm run build:check` | EXIT=0，体检通过（index js 43.5 kB ≤ 50，11 页 chunk 齐全） |

全量 `pnpm test` 在 2026-12-20 01:08 完成：Test Files 50 passed (50) / Tests 563 passed (563) / EXIT=0，无任何失败（含此前 t553 期间并行 config.py 行号漂移的 conformance 用例，此时也已全绿）。

## 7. 改动文件

产品代码（2）：`src/components/ExportDialog.tsx`、`src/pages/Export.tsx`
测试（2，新增）：`src/components/ExportDialog.flow.test.tsx`、`src/pages/Export.flow.test.tsx`
文档（1，新增）：本文件。
