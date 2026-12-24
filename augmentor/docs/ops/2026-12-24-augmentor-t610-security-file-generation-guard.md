# augmentor t610：Security 换文件代际守卫（消除旧响应/错误污染新数据集）

## 1. 问题与依据

t604 台账 §5 指出同族缺陷（t597 候选 2）：`Security.tsx` 的 `handleFileChange` 只清 `sanitized` / `audit`，`run` 在 `await task()` 后与 `catch` 入口没有文件代际检查。用户在 A 数据集上点「隐私脱敏」或「就绪审计」后立刻切到 B，A 的迟到成功结果或失败错误面仍会回填到 B 的页面，并写 `actionDoneAt`，看起来像 B 的结论；上一份数据集已经出现的失败错误面也会挂在 B 上不消失。

参考已修同族范式：`Quality.tsx` 的 `fileGenRef`（t604 / 提交 2da1ae6d1）——`handleFileChange` 递增代际，`run` 捕获代际并在 `await` 后、`catch` 入口校验，过期成功/错误一律丢弃，`finally` 只清本次 action 的 busy 键。

## 2. 改动内容（范围仅 augmentor/）

- `augmentor/web/src/pages/Security.tsx`：
  - 新增 `fileGenRef = useRef(0)`，在 `handleFileChange` 中先递增代际再清 `sanitized` / `audit` 与 `actionErrors`/`actionDoneAt` 里属于 `sanitize`、`audit` 的条目（泄漏检测绑定训练/测试集，不随顶部 `file` 清错误面）。
  - `run` 在入口捕获 `const generation = fileGenRef.current`；`await task()` 后先比对代际，不一致直接 `return`（不写 `onDone`、不写 `actionDoneAt`）；`catch` 入口同样比对，不一致直接 `return`（不写 `actionErrors`）；`finally` 仍只 `delete(token)` 并 `syncBusy()`，保持既有按 action 分账。
- `augmentor/web/src/pages/Security.test.tsx`：
  - `DataList` 替身增加 `pick-file-b` 按钮，支持在单测中从 `a.json` 切到 `b.json`（原 `pick-file` 不变）。
  - 新增「Security 换文件代际守卫（t610）」3 条用例：① 脱敏在飞时切 B，旧请求 resolve 后不显示旧结果，按钮解除 loading 且可对 B 正常发起新脱敏；② 审计在飞时切 B（先切到就绪审计页签保证结果/错误面挂载），旧请求 reject 后不显示旧错误面，且可对 B 正常发起新审计；③ 上一份数据集的失败错误面在换文件时一并清掉。

## 3. 参考依据

- t604 台账 §5 同族缺陷记录与 `Quality.tsx` 的 `fileGenRef` 实现（提交 2da1ae6d1）。
- `Security.tsx` 既有按 action 分账的 `busyRef` / `busyActions` / `syncBusy()`（t369 / t583 同款模式）与 `ResultError` 的 `staleAt` 语义。
- 同族页面代际/序号守卫现状调研（只读，未扩展修改）：`Versions.tsx` 使用 `diffSeq` / `detailSeq` / `listSeq`  guarding 对比、详情与列表；`DataManagement.tsx` 使用 `listSeq` 守数据列表并在写后重取；`Export.tsx` 使用 `previewSeq` 守预览。其余细节见 §5。
- AGENTS.md「先调研再改、定向验证、不吞异常」：不改动后端契约与错误文案。

## 4. 验证方式与实际结果

- 基线 SHA-256（父版 `Security.tsx`，.head 02329c9f4）：`affaaa08cbd990648f2a51c121e02431bfc20cec4281aedef78b2e07514b01d5`。
- RED（反证）：把 `Security.tsx` 临时覆盖回父版（`git show HEAD:augmentor/web/src/pages/Security.tsx`），运行 `npx vitest run src/pages/Security.test.tsx -t 'Security 换文件代际守卫'` → `Test Files 1 failed (1)`、`Tests 3 failed | 14 skipped (17)`，三条新增用例全部失败。
- GREEN（修改版 `Security.tsx` SHA-256：`efac3134ff975614c56fdcf2f0339fb532fb311e2b88184f7da26a644d9fd186`）：还原后 `sha256sum` 与修改版完全一致（`SHA256_MATCH`）；`npx vitest run src/pages/Security.test.tsx src/pages/Security.staleResult.test.tsx` → 2 文件 18 tests passed，EXIT=0。
- 类型与静态检查：`cd augmentor/web && npx tsc --noEmit` EXIT=0；`npx eslint src/pages/Security.tsx src/pages/Security.test.tsx` EXIT=0。
- 分组提交：仅 `git add` 本人改动路径后提交，未暂存未跟踪的 `augmentor/web/pnpm-lock.yaml` 或其他人在途文件。

## 5. 遗留风险与边界

- 未做真实浏览器人工切换数据集截图验收（本任务验收口径为定向 vitest + tsc + eslint + 父版 RED 反证）；真实浏览器流程验收由后续独立验收任务执行。
- 代际守卫按顶部数据集 `file` 递增。泄漏检测的参数是 `trainFile` / `testFile`，与顶部 `file` 独立：切换顶部 `file` 会让在飞泄漏检测响应被保守丢弃且 `finally` 正常清 busy，用户需重新点「检测泄漏」；而直接修改训练/测试集选择器时在飞泄漏检测尚无自己的代际守卫（同族缺口，按任务要求只记录不扩展修改）。
- 同族其他页面核查结论（只读）：`Versions.tsx` 的对比/详情/列表均有 `diffSeq` / `detailSeq` / `listSeq` 守卫，创建表单里的 `selectedFile` 不承载异步结果，无本类缺口；`DataManagement.tsx` 数据列表有 `listSeq` 守卫，写动作成功提示不渲染为数据集结论态、写后重取受 `listSeq` 保护，无本类结果污染；`Export.tsx` 预览有 `previewSeq` 守卫，批量导出面向显式文件清单而非当前选中文件，无本类缺口（但 `handleBatch` 并发无序号、`validateFields` 在 try 外，均属低优先级既有观察）；`Analysis.tsx` / `System.tsx` 等页面未在本任务内扩展核查。
