# augmentor web 错误反馈审计：catch 分支是否吞掉服务端原因（t518）

范围：`augmentor/web/src` 的产品代码（不含 `*.test.*` 与 `src/test/`）。日期：2026-12-19。

## 结论

- 错误收口在 `src/services/api.ts:265` 的 `apiErrorDetail`（以及 `:322` 的 `bulkErrorDetail`）：
  FastAPI 的 `detail` 字符串 / 数组会被取回，401 另加一句去处。页面里的请求失败几乎都走这个漏斗。
- 枚举到的 catch 分支中，除下面「有意静默」列出的几处外，全部把 `err` 交给漏斗并用
  `message.error`（或渲染出来的 Alert）展示；没有 `console.error`-only，也没有固定文案顶替服务端判决。
- 真缺陷 1 处：`components/AugmentForm.tsx` 的进度轮询 catch 完全静默，已修。

## 枚举（当前行号，file: 行）

- `src/components/AugmentForm.tsx`: 43, 70, 96
- `src/components/DataList.tsx`: 41, 59
- `src/components/ExportDialog.tsx`: 67, 85, 93
- `src/components/VersionTimeline.tsx`: 51
- `src/pages/Analysis.tsx`: 296, 309, 361, 376, 392, 407, 424, 445, 471, 496, 511, 532, 554
- `src/pages/Augmentation.tsx`: 61, 76, 88, 115, 156, 167, 212
- `src/pages/Dashboard.tsx`: 37, 43, 46, 49
- `src/pages/DataManagement.tsx`: 210, 228, 271, 295, 329, 373, 390, 437, 453, 481, 525, 547, 593, 609, 648
- `src/pages/Export.tsx`: 64, 67, 84, 130
- `src/pages/Multimodal.tsx`: 59, 66, 77
- `src/pages/Quality.tsx`: 166
- `src/pages/Security.tsx`: 81, 85, 105
- `src/pages/Settings.tsx`: 61*, 106, 116, 125, 141, 149*, 168, 218
- `src/pages/System.tsx`: 210, 225, 244, 255, 273, 289, 307, 325, 340, 365, 382, 397, 405, 441, 458, 480, 521, 549, 1124, 1144
- `src/pages/Versions.tsx`: 174, 179, 190, 209, 222, 233, 249, 265, 279, 290
- `src/services/api.ts`: 249*, 261*, 344*, 347*, 1688*, 1763*（`*` = 注释里出现的 catch，不是分支）
- `src/types/api.ts`: 1616*（注释）

`Analysis.tsx:296/309` 展示在渲染出来的 Alert（`:635-640`）里，其余漏斗分支都是 `message.error(apiErrorDetail(...))`。

## 有意静默（不改，理由）

1. `components/ExportDialog.tsx:85` `catch { return }`：`form.validateFields` 失败时 antd 已把字段级错误画在
   `Form.Item` 上；这里再接一句 toast 是重复信息。
2. `pages/Augmentation.tsx:156`：终态后刷新文件列表失败。进度与完成提示已经展示，注释说明下一次手动刷新
   可恢复；为一个次要刷新弹错反而打扰。
3. `pages/Augmentation.tsx:167`：轮询失败容忍。404 是「任务还没建断点」的正常态（注释 `:168-170`），
   其它错误也继续重试是刻意的：停表会丢掉完成通知，每 2 秒弹一条更糟；任务终态时页面自己收表。
4. `pages/DataManagement.tsx:525`：读 `/api/config` 的多语言开关失败时 fail-open（置 true）。它只决定
   按钮禁用，后端仍会判；为它弹错没有可行动作。
5. `pages/Versions.tsx:174`：旧后端没有 `current` 字段时从操作历史推导当前版本，属辅助信息；
   失败就回 null，删除时后端仍会给出「不能删除当前版本」（注释 `:175-176`）。
6. `src/test/setup.ts:73`：测试基建，不是产品分支。

## 修复

`components/AugmentForm.tsx` 的轮询 catch（旧 `:67`，现 `:70-75`）：

- 旧：`.catch(() => undefined)`
- 新：同一段故障只提示一次
  `message.error(apiErrorDetail(err, '获取增强进度失败'))`；成功一拍后把 `pollErrorShownRef` 重置。
- 理由：进度面板会停在上一次读数，用户会以为任务还在跑；每 5 秒一条又会刷屏，所以按「故障段」去重。

## 测试与反证

- `augmentor/web/src/components/AugmentForm.test.tsx` 新增 describe「AugmentForm 轮询失败不静默（t518）」：
  `getProgress` 一直 reject，推进四拍，断言 `message.error` 恰好 1 次且带服务端 detail。
- RED（整份回退到 HEAD 实现）：`AssertionError: expected "Mock" to be called 1 times, but got 0 times`。
- GREEN：`npx vitest run src/components/AugmentForm.test.tsx` → 5 passed。
- 注入：`if (pollErrorShownRef.current) return` → `if (false) return`，精确红为
  `expected "Mock" to be called 1 times, but got 4 times`；还原后 SHA256
  `8E356C3B30FFE3B067122BA13FD792B8A918FC6395EED882D72C1C728C436A84` 前后一致。
  整份回退那次的 SHA256 也是同一个值。

## 门禁

- `npx tsc --noEmit`：exit 0
- `npx vitest run`（全量）：46 个测试文件，exit 0
- `npx eslint src/components/AugmentForm.tsx src/components/AugmentForm.test.tsx`：exit 0
- `node scripts/check-docs-integrity.mjs`：58 份 solutions、失效 0（tracked 7137）

## 附：finally

全量 77 处 `finally` 都是 loading / 忙态清理（只删自己那一格，t484–t510 已修过的模式），
没有一处清理错误态或吞异常。

## 未改动的设计说明

`apiErrorDetail` 对非 HTTP 错误只回 fallback、不取 `error.message`（`services/api.ts:344-347` 有说明）：
zod 契约漂移错误会显示页面传的那句 fallback。这是既有设计，不在本单改动。
