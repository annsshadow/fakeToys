# t497 — 忙态残留收尾：VersionTimeline rollingBack + DataManagement exportingFormat

- 日期：2026-12-19
- 任务：t497（attempt bd1da6bd-8791-48b4-af6d-80e058a778ba）
- 来源：t495 复核列出的两处同形残留（单字符串忙态被多动作共用）
- 性质：RED→GREEN 可证伪修复 + 注入反证 + 全页面同类扫描

## 1. 缺陷（可证伪形状）

两处均为「单一字符串/布尔忙态被多个独立动作共用，先返回者在 finally 无条件清空，把仍在飞的其他动作的 loading 一起摘掉 ⇒ 按钮提前可点 ⇒ 可重复提交」：

1. `augmentor/web/src/components/VersionTimeline.tsx`（原 :28/:39/:47/:85-86）
   - 原：`rollingBack: string | null` 单值，点第 N 行 setRollingBack(id)，finally 无条件 `setRollingBack(null)`。
   - 两行回滚同时在飞，先回的那行清空状态 ⇒ 另一行按钮 loading 消失、`disabled` 解除 ⇒ 可再点重复回滚。
2. `augmentor/web/src/pages/DataManagement.tsx`（原 :239/:241-251/:739/:749/:759/:769）
   - 原：`exportingFormat: string` 单值，四个格式按钮各自 setExportingFormat(format)，finally 无条件 `setExportingFormat('')`。
   - 两格式导出同时在飞（四按钮各自独立，仅 disabled={noFileSelected}，无互斥），先回的清空 ⇒ 另一格式按钮 loading 消失 ⇒ 可重复导出。

## 2. RED（旧代码精确红）

先写两个可证伪并发用例，不改产品代码，直接跑在旧实现上：

- `augmentor/web/src/components/VersionTimeline.busy.test.tsx`：mock `rollbackVersion` 为可控 Promise；两行先打开 Popconfirm 再依次确定（`确定` 名 `/^回\s*滚$/`，不受行按钮 disabled 约束）；v-3 先 resolve，断言 v-2 按钮仍带 `ant-btn-loading`，且再点不发出第二次调用。
- `augmentor/web/src/pages/DataManagement.exportBusy.test.tsx`：mock `getDataFiles`/`loadData`/`exportData`；点 JSONL 与 Alpaca 两只，断言两次调用参数分别为 `['jsonl']`/`['alpaca']`；alpaca 先 resolve，断言 JSONL 按钮仍带 `ant-btn-loading`，再点不发出第三次。

RED 原文（两个测试文件，各 initial + 1st retry）：

```
AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'
  ❯ src/components/VersionTimeline.busy.test.tsx:99:57
  ❯ src/pages/DataManagement.exportBusy.test.tsx:99:74
 Test Files  2 failed (2)      Tests  2 failed (2)
```

## 3. GREEN（按 t484/t488/t492/t495 既有模式修）

统一模式：`useRef<Set<string>>` 为权威账本 + `useState<ReadonlySet<string>>` 仅渲染派生；以「行/格式:动作」为键 `add`；入口 `if (ref.has(key)) return` 查重；`finally` 只 `delete(key)` 自己那一格；渲染由 `busyActions.has(key)` 派生。

- VersionTimeline：`busyRef`/`busyActions`/`syncBusy`/`rollbackKey(id)＝\`${id}:rollback\``；`disabled` 由 `busyActions.size>0 && !has(自己)` 派生（保留原「只允许一只在飞」语义）。
- DataManagement：`exportingRef`/`exportingActions`/`syncExporting`/`exportKey(fmt)＝\`${fmt}:export\``；四个按钮 `loading={has(exportKey(fmt))}`。**未加 disabled 互斥**——任务明确「四只按钮各自独立、并发窗口真实存在」，修复目标是「先回者不清别人 loading + 入口查重」，不是消灭并发；完整性由 Set 记账保证。

GREEN 结果：

```
✓ VersionTimeline.busy.test.tsx (1 test) 651ms
✓ DataManagement.exportBusy.test.tsx (1 test) 2267ms
 Test Files  2 passed (2)      Tests  2 passed (2)
```

## 4. 注入反证（每处 1 条，字节级还原 SHA 一致）

把两处 finally 的 `delete(key)` 注入为 `clear()`（退化成「先回者清掉全部」的旧缺陷），两个并发用例均精确变红：

```
AssertionError: expected '…' to contain 'ant-btn-loading'
 Test Files  2 failed (2)      Tests  2 failed (2)   (含 VersionTimeline:99 / DataManagement:99)
```

还原 `clear()`→`delete(key)` 后 SHA256 前后一致：

- `VersionTimeline.tsx`：`A4AB0C3247D367BD493F5384FB67CE78E1CF0205D7B340B0C113A83A007E3928`（注入前=还原后；prettier 单行化后取此值，并在此基线上重做注入反证）
- `DataManagement.tsx`：`CC7FDC53C7FDD85C99CFD1077951812397B0D8BE6D44F0AFB3AAE28446BAA5AE`

## 5. augmentor/web 其余页面同类扫描（结论：另有 1 处 S 候选，非本任务范围）

| 页面 | 忙态 | 判定 |
| --- | --- | --- |
| `Analysis.tsx:269` + :343-542 | `loading: boolean` 单值被 11 个 handler（clean/benchmark/visualize/profile/evaluate/search/semantic/impact/stats/features/compare）共用，无入口守卫 `if(loading)`，按钮仅 `loading={loading}` 无互斥 | **同类 S 候选**（留后续单） |
| `DataManagement.tsx:169` `loading` | convert/merge/split/sample/rag 等多 handler 共用，但 :301 有 `if(loading) return` 部分守卫 | 部分防护，非本次范围 |
| `Export.tsx:51` `busy:'preview'\|'batch'` | `if(busy)` 入口守卫 + 请求序号 seq 作废，串行化 | 已有互斥，非同类 |
| `Quality/Security/System/Versions` | 已用 `busyActions`/`opsBusyActions`/`isRowActionBusy` Set 记账（t484/t488/t492/t495 修） | 已修 |
| `Settings/ExportDialog/AugmentForm/DataList/Multimodal` | 每只动作独立布尔忙态（recommending/cfgBusy/previewLoading/exportLoading/submitting 等），无多动作共用 | 非同类 |

## 6. 门禁

命令（均在 `augmentor/web/`）：

- `npx vitest run src/components/VersionTimeline.busy.test.tsx src/pages/DataManagement.exportBusy.test.tsx` → 2 passed（GREEN）
- `npx vitest run`（全量）→ 45 files / 538 tests passed，EXIT=0
- `npx tsc --noEmit`（typecheck）→ EXIT=0
- `npx eslint <4 个改动文件>`（lint 只查新增/改动文件，仓库既有 format 警告不越界修）→ EXIT=0
- `npx prettier --check <4 个改动文件>`（format:check）→ EXIT=0（VersionTimeline 曾因 disabled 多行被 prettier 压成单行，已 --write 该一处并复核 diff 仅动改动行）
- docs-integrity → 见回报

## 7. 边界与未做

- 只改 augmentor/web 的 2 个实现文件 + 2 个新测试文件；未碰 .local.keys；未 git add/commit/push。
- Analysis.tsx 的同类 S 候选未在本任务实施（范围限定 t495 列出的两处），见第 5 节表格，供后续单接手。
