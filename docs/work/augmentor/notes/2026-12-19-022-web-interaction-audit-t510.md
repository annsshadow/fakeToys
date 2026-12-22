# Web 交互审计：按钮 / 表单 / 弹窗（t510）

- 范围：`augmentor/web/src/pages/*` 与 `augmentor/web/src/components/*`（11 个页面 + 5 个组件）
- 判据：每只按钮 / 表单 / 弹窗按七维看——① loading 是否绑定 ② 错误是否可见 ③ 成功是否刷新 ④ 重复提交是否有互斥 ⑤ 空态 ⑥ 返回态 ⑦ 并发乱序（旧响应覆盖新状态）
- 结论：发现并修复 1 个可证伪缺陷（Versions 列表乱序覆盖）；其余页面此前的忙态修复（t484/t488/t492/t495/t497/t501）已覆盖主要互斥面，未再找到可证伪窗口。未确证项见文末清单，未改。

## 盘点表

行号为本轮实测（`Versions.tsx` 行号是修复后的）。

| 页面 / 组件 | 列表加载 | 写操作（handler:line） | 忙态与互斥 | 结论 |
| --- | --- | --- | --- | --- |
| Analysis | loadFiles:291、loadAnalysis:303 | clean:353、benchmark:368、visualize:383、profile:399、evaluate:414、search:431、semantic:452、stats:478、features:503、compare:518、impact:539 | 11 只动作共用 `busyRef` Set，`beginAction` 入口守卫，finally 只删自己；换文件清结果 | 已加固，无新缺陷 |
| Quality | 无列表加载 | run:151（泛型包装） | `busyRef` Set，同键入口守卫；换文件清全部结果 | 无新缺陷 |
| Security | getDataFiles（挂载一次） | run:94（脱敏 / 审计 / 泄漏三键） | `busyRef` Set + token 守卫；换文件清 sanitized/audit | 无新缺陷 |
| Versions | loadVersions:152、loadFiles:186 | create:195、rollback:216、delete:227、diff:238、detail:258、data:270、history:284 | 行内 `busyRef` 按 `versionId:action`；`diffSeq`；**本轮新增 `listSeq`** | **已修：列表乱序** |
| DataManagement | loadFiles:184、loadDataList:202 | export:246、upload:272、demo:298、saveEdit:348、delete:364、convert:403、merge:426、split:441、sample:508、aggregate:544、rag:578、translate:601 | `listLoading` 独立、`listSeq` 守卫、页码回落、`exportingRef` Set；上传成功后刷新列表 | 未确证：变换成功后不刷新（见清单） |
| Augmentation | loadFiles:57、loadCheckpoints:83、loadReport:105 | start:188；断点删除是 Modal.confirm | 轮询用 `runningRef`/`taskIdRef`/`outputFileRef`，终态停止；按钮 `loading={running} disabled={running}` | 无新缺陷 |
| Export | 文件列表 + 预览 | preview:70、batch:115 | `busy` state（'preview'\|'batch'）+ `previewSeq`；批量入口读 state | 无新缺陷 |
| ExportDialog | — | preview:56、export:74 | 预览 / 导出两只独立 loading；open / inputFile 变化清预览 | 无新缺陷 |
| Multimodal | — | process:62、scan:73 | 两只独立 loading；**无入口互斥**，但表单层实测已去重（见清单） | 未确证 |
| Settings | loadConfig:102、loadModels:111、loadFiles:121 | recommend:131、validate:155、save:194 | 各动作独立 state，无请求序号 | 未确证 |
| System | refresh:206、refreshDeps:221、refreshVector:251、refreshBackups:267、refreshLineage:392 | clearCache:237、createBackup:295、restore:315、delete:333、verify:353、cleanup:374、register:417、monitor:449、autoTest:467、migrate:510、stream:530 | 各自 state；备份创建 / 删除后刷新，恢复后不刷新 | 未确证（恢复后不刷新） |
| Dashboard | loadVersions:23 及其余三个加载 | 无写操作 | 只读加载，无请求序号 | 未确证 |
| DataList | 文件列表挂载一次 | — | 预览有 `previewSeq`；换文件清预览 | 无新缺陷 |
| AugmentForm | — | submit:72 | `submitting` state；轮询收表已修（T139/T144） | 无新缺陷 |
| VersionTimeline | — | rollback:42 | `busyRef` 按行；Popconfirm | 无新缺陷 |
| QualityChart | — | — | 纯展示 | 无新缺陷 |

## 缺陷：Versions 列表刷新乱序（已修）

- 位置：`augmentor/web/src/pages/Versions.tsx:152-185`（修复前 :149-178）。
- 形状：`loadVersions` 没有请求序号，每次刷新直接 `setVersions` / `setCurrentVersionId` / `setTableLoading(false)`。回滚、删除、创建成功后都会触发一次**不 await** 的刷新，两次刷新重叠时，先发出的旧请求后返回，会把新列表盖回旧数据；它的 `finally` 还会提前把 `tableLoading` 清掉。
- 可证伪测试：`Versions.test.tsx` 新增 `Versions 列表刷新并发（乱序响应）`。两次回滚产生两个挂起的 `getVersions` 响应 A（旧）、B（新），先 resolve B、再 resolve A，断言表格保持 B 的列表。
- RED 原文（旧实现）：
  `TestingLibraryElementError: Unable to find an element with the text: 新列表. This could be because the text is broken up by multiple elements. ... at Versions.test.tsx:560`
- 修复：新增 `listSeq`（`useRef`），`loadVersions` 开头 `const seq = ++listSeq.current`；`getVersions` 之后、内层 `getVersionHistory` 之后都判 `seq !== listSeq.current` 则返回；错误提示与 `setTableLoading(false)` 只在仍是最后一次请求时执行。
- GREEN：`npx vitest run src/pages/Versions.test.tsx` → 16 passed。
- 注入反证：把 `if (seq !== listSeq.current) return` 改成 `if (false) return`，同一条断言精确变红（同样的「Unable to find ... 新列表」）。还原后 SHA256 前后一致：
  `4C830CAF1B1AAE3D09F4D854E962AD86E3598CBA1A3AC177BA2DE175A6631DF1`

## 未确证清单（有疑点但未修）

- **DataManagement 变换成功后不刷新文件列表**：上传会刷新，7 个变换不会。但 `loadFiles` 成功后会把 `selectedFile` 重置为 `files[0]`，直接刷新会跳选择；怎么刷新是产品口径问题，未擅自改。
- **Multimodal 表单无入口互斥**：对同一个 form 连发两次 submit，实测只发 1 次请求（`@rc-component/form` 的 `Field.validatePromise` 让后一次校验取代前一次），没找到可证伪的重复提交窗口。
- **Settings / Dashboard / System 的加载无请求序号**：理论上可乱序，但没有可证伪的用户路径（多为挂载时一次加载），未改。
- **Modal.confirm 的 async onOk**：antd 的 `ActionButton` 自带 clickedRef + loading，确认框不会双击重复提交，已核实不是缺陷。

## 门禁

- `npx tsc --noEmit` → exit 0
- `npx vitest run`（全量）→ 45 files / 540 tests passed
- `npx eslint src/pages/Versions.tsx src/pages/Versions.test.tsx` → exit 0
- `node scripts/check-docs-integrity.mjs` → 58 份 solutions、失效 0、tracked 7128 文件

## 改动文件

- `augmentor/web/src/pages/Versions.tsx`
- `augmentor/web/src/pages/Versions.test.tsx`
- `docs/work/augmentor/notes/2026-12-19-022-web-interaction-audit-t510.md`
