# t635：equipment.vue 推荐写入成功后清掉过时 r7ApplyError

日期：2026-12-24
任务：t635（t619-3）；attempt `eb67e344-4cb5-45f0-846e-35070132da7d`
范围：仅 `laiyipao/`

## 1. 背景与问题
`laiyipao/miniapp/src/pages/equipment/equipment.vue:574-598` `r7ConfirmApply()` 失败时写 `r7ApplyError`，成功时置 `r7ApplyDone`，但成功分支未显式清 `r7ApplyError`。若错误态在成功前置未被入口清除，会出现「写入失败」与「已替换为…」同时展示。

## 2. 根因与实测说明
- 按合同要求，成功分支置 `r7ApplyDone` 前补一行 `r7ApplyError.value = ''`（:590）。
- 实测澄清：`HEAD` 的 `r7ConfirmApply` 入口（:578）已有 `r7ApplyError.value = ''`，所以正常 UI「失败→再点确认替换」两连击在旧实现下其实不会复现并存；为了让 RED→GREEN 用例真实区分「是否清错」，测试用变异法临时撤掉入口清错，此时用例必红（`expected true to be false`，`.r7-error` 残留），恢复入口清错并补成功分支清错后转绿。双重清错让成功态不再依赖入口时序。

## 3. 改动（精确路径）
- `laiyipao/miniapp/src/pages/equipment/equipment.vue`：`await store.loadEquipment()` 后、`r7ApplyDone.value = impact.candidateName` 前加 `r7ApplyError.value = ''`（最小一行）。
- `laiyipao/miniapp/src/pages/equipment/equipment.test.ts`（新增，合同 verify 指向此路径，原仓库无此文件）：1 条 RED→GREEN 用例，mock `applyEquipmentImpact` 首次 reject、二次 resolve，断言首次 `.r7-error` 含「写入失败」，二次 `.apply-done` 含「已替换为「母核碎片」」且 `.r7-error` 不存在。

## 4. 验证
- 变异 RED（撤掉入口 :578 清错）：`1 failed (1)`，`src/pages/equipment/equipment.test.ts:142` `expected true to be false`。
- GREEN（恢复入口 + 成功分支清错）：合同两条 verify 命令 exit 0；定向 1 文件 / 1 用例通过；`npm run lint`、`npm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过；全量 `pnpm test`：**334 文件通过 | 1 跳过（335）；2939 用例通过 | 2 跳过（2941）**。
- 分组提交仅 laiyipao/：`test` / `fix` / `docs` 三笔（见任务报告）。

## 5. 遗留风险
- 合同描述的失败→成功两连击在 HEAD 因入口清错已不会复现并存；本次改动是防御性加固 + 变异区分性用例，不改变既有交互语义。
- 验收基于 jsdom 挂载与全量 vitest + 静态门禁，未做真机浏览器走查；其它目录并行改动未触碰。
