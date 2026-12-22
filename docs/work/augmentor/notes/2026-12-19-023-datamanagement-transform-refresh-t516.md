# DataManagement 变换成功后刷新列表并保留选择（t516）

日期：2026-12-19 · 范围：`augmentor/web` · 来源：t510 note 022 的未确证项

## 取证

- HEAD 的 `augmentor/web/src/pages/DataManagement.tsx:184-196`：`loadFiles` 在
  `getDataFiles()` 成功后无条件 `setSelectedFile(result.files[0].name)`（:190-192）。
  它被挂载 effect、上传成功（:277）共用，所以任何一次刷新都会把用户选择静默跳回第一份。
- 7 个变换成功分支只写结果态、不刷新文件列表（例如：转换 :413、合并 :433、拆分 :450、
  抽样 :517、RAG :585，另含聚合与翻译）。于是新产物不进「选择数据文件」下拉，用户必须
  手动重进页面才能看到。

## 实现（`augmentor/web/src/pages/DataManagement.tsx`）

- 新增 `selectedFileRef`（:164），由 effect（:165-167）与 `selectedFile` 同步。
- `loadFiles`（:190-213）改为按稳定键（文件名）保留选择：
  - 无选择：沿用旧口径，列表非空时选第一份（:197-200）；
  - 选择仍在列表：保持不动（:203）；
  - 选择已不在列表：`message.warning("选中的文件「X」已不在列表里，已清空选择")`，
    并清空 `selectedFile` / `data` / `rowIndices` / `total`（:205-209），避免表格继续显示
    盘上已不存在的文件。
- 7 个成功分支各调用一次 `loadFiles()`：转换 :436、合并 :452、拆分 :480、抽样 :546、
  聚合 :592、RAG :608、翻译 :647。失败分支不动列表。

## 测试

新文件 `augmentor/web/src/pages/DataManagement.transformRefresh.test.tsx`（mock
`getDataFiles` / `loadData` / `convertDataset`）：

1. 转换成功后 `getDataFiles` 由 1 次变 2 次；
2. 先选 `b.json`，刷新后下拉仍是 `b.json`；
3. 选 `b.json`，第二次列表只回 `a.json`：刷新后转换按钮 disabled，且页面出现「已不在列表里」。

- RED（对 HEAD 旧实现）：3 个用例全红，均为
  `AssertionError: expected "vi.fn()" to be called 2 times, but got 1 times`。
- GREEN：3 passed。
- 用例 3 不直接断言 `select.value === ''`：React 受控 select 在 value 无匹配 option 时
  会视觉回落第一项（jsdom 里 value 读作 `''`），故改用「转换按钮 disabled + 提示文案」
  这类派生读数。

## 注入反证

把「文件仍在列表则保持」的条件 `if (result.files.some((file) => file.name === current)) return`
改成 `if (false) return`：只有用例 2 变红（`expected 'a.json' to be 'b.json'`）。
字节级还原后 `DataManagement.tsx` 的 SHA256 为
`17AEA3E3D22352994177ADE2D9375A287C88F2821F79B44F1BBE5AB5A62B1BDF`，注入前后一致。

## 门禁

- `npx tsc --noEmit`：exit 0
- `npx vitest run`（全量）：46 files / 543 tests passed
- `npx eslint src/pages/DataManagement.tsx src/pages/DataManagement.transformRefresh.test.tsx`：exit 0
- `node scripts/check-docs-integrity.mjs`：58 份 solutions、失效 0、tracked 7135

## 范围说明 / 下一步候选

- 列表刷新只更新下拉与选择，不重载当前预览表格：若变换是就地覆盖（输出=输入），表格里
  仍是变换前的数据，直到用户重新选择或翻页。这是下一步候选，不在本单范围。
