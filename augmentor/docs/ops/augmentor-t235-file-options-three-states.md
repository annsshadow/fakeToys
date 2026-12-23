# t235 台账：6 页文件列表三态统一（useFileOptions / FileOptionsStatus）

任务：t235（attempt `135eb412-7ec3-4fd8-8f34-01d9f1e28d43`）。依据 t230 审计（其余 6 个
`getDataFiles` 页面 6/6 同款「无三态」缺陷：`getDataFiles().then(setX).catch(toast)`，
无 loading、无持久错误、无空态指引/刷新；首载失败时 `[]` 与「真的没有数据集」不可区分；
Augmentation 终态刷新失败被静默吞掉）。

> 说明：本台账只写符号名/文件名，不写「文件:行号」形式（行号会随重构漂移，且 a184 会把
> 文档里的行号引用也当真代码落点来判）。具体位置请 grep 符号名。

## 1. 共享层（本次新增 2 只产品文件）

| 文件 | 作用 |
| --- | --- |
| `web/src/hooks/useFileOptions.ts` | 文件列表三态取数唯一权威：`useFileOptions()` 返回 `{ files, names, loading, error, reload }`；序号守卫并发 reload；失败保留旧列表并置 error；`onLoaded` 成功钩子（ref 持有，保持 reload 稳定身份）；`failText` 支持页面级错误文案。关键符号：`useFileOptions`、`reload`（`const result = await getDataFiles()`、成功清错、失败 `setError(apiErrorDetail(...))`） |
| `web/src/components/FileOptionsStatus.tsx` | 三态展示卡：loading → 不渲染；error → 持久 Alert（「加载文件列表失败」+ detail + 重试）；empty → 指引 Alert + 刷新；其余 → 不渲染。关键 props：`onReload`、`emptyText` |

守卫（新增）：`web/src/hooks/useFileOptions.test.tsx`（8 支：取数成功映射 names、失败保留旧
列表、并发 reload 序号守卫、onLoaded 只喂新结果、稳定身份、reload 返回 null/列表、autoLoad
开关、failText 透传）；`web/src/components/FileOptionsStatus.test.tsx`（4 支：loading/error/
empty/全绿不渲染）。

## 2. 六页接线

| 页面 | 接线点 | 保留的既有行为 |
| --- | --- | --- |
| `Augmentation.tsx` | 终态刷新改 `await reloadFiles()` 不再静默吞；Select 挂 `loading` | `checkProgress` / `handleStart` / `loadReport` 零改（R578 守卫 6/7 仍钉死） |
| `Export.tsx` | 批量导出卡加 `<FileOptionsStatus>`；多选 Select `loading` | 单文件导出路径零改 |
| `Security.tsx` | DataList 下方一只 Alert（三个文件 Select 共用）；三 Select `loading` | 脱敏/泄漏/审计三个动作零改 |
| `Versions.tsx` | 建版弹窗加 `<FileOptionsStatus>`；原生 select `disabled={filesLoading}` | `handleCreate` / `handleDiff` / `loadVersions` 零改（R582 守卫 4/7 仍钉死） |
| `Settings.tsx` | 推荐卡加 `<FileOptionsStatus>`；`useFileOptions({ failText: '文件列表加载失败，暂无法按数据推荐配置' })` 保住旧提示整句（`Settings.test.tsx` 两条旧用例原句断言不回归） | 配置表单 / 写鉴权 / 校验卡零改 |
| `DataManagement.tsx` | `const [files, setFiles] = useState(...)` 删除；原 loadFiles 选择维护逻辑收进 `handleFilesLoaded`，经 `useFileOptions({ onLoaded })` 别名 `loadFiles` 保住 8 处既有成功回调；主选择器上方 `<FileOptionsStatus>` | t516 默认选第一份、t121 URL replace 口径、选中文件消失的 warning+清空逻辑逐行保留 |

`DataManagement.tsx` 的 `setRowIndices(result.indices)` 未动（A367 消费点，行号由
`OPTIMIZATION_LOOP_2.md` 的 A367 行按现量重钉）。

## 3. 每页 RED → GREEN 证据

- 每页先写/改三态用例（①失败持久 Alert 带 detail 且重试重取、②真空指引 + 刷新、
  ③挂起两者皆无、④成功路径不回归），改前红：
  - `Augmentation.test.tsx -t t235`：RED `Tests 1 failed | 3 passed | 19 skipped (23)` → GREEN 23 passed
  - `Export.test.tsx -t t235`：RED `Tests 2 failed | 1 passed | 6 skipped (9)` → GREEN 9 passed
  - `Security.test.tsx -t t235`：RED `Tests 2 failed | 1 passed | 5 skipped (8)` → GREEN 8 passed
  - `Versions.test.tsx -t t235`：RED `Tests 2 failed | 1 passed | 17 skipped (20)` → GREEN 20 passed（+urlState 3 = 23）
  - `Settings.test.tsx`：新增 4 支 + 旧「失败可见提示」两支保留 → 与 readonly 共 31 passed
  - `DataManagement.fileOptions.test.tsx`（新）：RED ①② `2 failed | 2 passed` → GREEN 4 passed
- 全量 `npx vitest run`：68 files / 662 passed（含 217 支既有 t3 依赖诊断族）。

## 4. 守卫与行号重钉

- `R578.augmentationLabelA11y.contract.test.ts`（守卫 6）与
  `R582.versionsSelectA11y.contract.test.ts`（守卫 4）原钉「页面内 `loadFiles` 含
  `getDataFiles()`」；t235 后页面只剩稳定 reload 别名，改钉共享层 `useFileOptions.ts` 的
  `await getDataFiles()` / 文件名映射，以及页面侧 `reload: reloadFiles`。业务 handler
  （checkProgress/handleStart/loadReport/handleCreate/handleDiff 等）的钉字未动。
- `OPTIMIZATION_LOOP_2.md` 的 A367 行：`DataManagement.tsx` 引用从 `:206` 重钉到 `:259`
  （`setRowIndices(result.indices)` 所在行）。
- `OPTIMIZATION_LOOP_2.md` 的 L236 段：`DataManagement.tsx` 引用从 `:96` 重钉到 `:214`
  （`setSelectedFile(list[0].name)` 所在行）。
- `DataManagement.transform.test.tsx` 同格注释改为指向 `DataManagement.tsx` 的 `:214`。
- `tests/unit/test_api_endpoint_consumption_l224.py`：产品语料 32 → 34（t235 新增 2 只
  产品文件，注释已补档）。
- `tests/unit/test_data_list_all_files_l251.py`：`getDataFiles(` 调用点 10 → 3
  （共享取数层 1 + `AugmentForm.tsx` + `DataList.tsx` + `Analysis.tsx` 自有 loading
  门暂不迁），docstring 已注明「新增页面走 useFileOptions，不要再加直调点」。

## 5. 门禁读数

- web：`npx tsc --noEmit` EXIT 0；`npx eslint <9 个改动/新增文件>` EXIT 0（含 1 处
  exhaustive-deps warning 已按既有口径加 disable 注释消掉）；`npx vitest run` 68 files /
  662 passed。
- python（augmentor 全量）：`PYTHONIOENCODING=utf-8 python -m pytest tests -q -p no:cacheprovider`
  首跑 **11109 passed / 2 failed / 2 skipped**；2 failed 为两处台账钉子（l224 产品语料
  32→34 / l251 直调点 10→3），按现量重钉并复核八族 **180 passed / 0 failed**；同期
  `test_comment_refs_a184.py` 因本台账初稿写了「文件:行号」引用（落在注释/非代码行）
  被判 dead_line，重写本台账去掉行号后 a184+l79+l342 **66 passed**。最终全量复跑：
  **11111 passed / 2 skipped / 0 failed，EXIT 0（725.83 s）**。

## 6. 提交分组与遗留

- 提交 1：共享层 + 六页接线 + 页面三态用例 + 两处 contract 守卫重钉 +
  `DataManagement.transform.test.tsx` 注释重钉 + 两份 python 台账重钉（l224/l251）+
  `OPTIMIZATION_LOOP_2.md` 两格同行改写。
- 提交 2：本台账。
- 遗留：`Analysis.tsx` 与 `AugmentForm.tsx`、`DataList.tsx` 仍是直调
  `getDataFiles()`（Analysis 保留自有 loading 门；两组件为数据面板/表单内部小选择器）。
  如需收口，开独立任务，勿并入本卡。

## 7. t264 补记：并发用例的变异反证（t252 复核 medium）

- 问题：`useFileOptions.test.tsx` 的并发用例在 `resolveFirst(...)` 之后只 `await first`
  就断言，状态更新还没在 `act` 里冲刷，**删掉序号守卫的变异体仍 8/8 绿**，守卫没有
  用例真正保护。
- 修复：放行旧请求改为 `await act(async () => { resolveFirst(...); await first })`，
  断言改为 `await waitFor(() => expect(names).toEqual(['newer.jsonl']))`（只动用例，
  产品代码零改动）。
- 变异反证 RED → GREEN：临时删除 `useFileOptions.ts` 的序号守卫（`seq !== seqRef.current`
  早返与两处 `seq === seqRef.current` 条件）后定向运行——
  RED `1 failed | 7 passed`（waitFor 超时，旧响应 `older.jsonl` 落地）；
  还原守卫后 GREEN `8 passed`。
- 门禁读数：web 全量 `npx vitest run` **71 files / 685 passed**；
  `npx tsc --noEmit` EXIT 0；`npx eslint src/hooks/useFileOptions.test.tsx` EXIT 0。
